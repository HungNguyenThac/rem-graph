//! Which items a bare Rust name can mean (upstream #2124, #2214; W4-RS-01).
//!
//! A bare name reaches what is in scope: an item of its own file, one a
//! `use` binds or a glob over its module brings in, or the prelude's. A name
//! the file imports from outside the project (`use std::task::{Context,
//! Poll}`, `use futures::Stream`) is that outside item, and a path names its
//! module (`io::Result` under `use std::io` is std's; `crate::error::Result`
//! is the `error` module's). The crates that are the project's and the ones
//! its manifests depend on are read from every `Cargo.toml` at or above an
//! indexed `.rs` file.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use rem_graph_core::types::{EdgeKind, Language, Node, NodeKind};
use serde::Deserialize;

use crate::pathutil;
use crate::types::{RefView, ResolutionContext, ResolvedRef};

/// Standard-library and compiler-builtin Rust crate roots that must never be
/// registered as workspace cross-crate targets in [`RustCrates::crate_roots`].
pub(crate) const RUST_OUT_OF_REPO_ROOTS: [&str; 4] = ["std", "core", "alloc", "proc_macro"];

/// Where a project/workspace Rust library crate's module root lives (project-relative POSIX).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RustCrateRoot {
    /// Directory containing the crate's root module tree (e.g. `crates/sculta-core/src`,
    /// or `""` for a top-level `lib.rs`).
    pub src_dir: String,
    /// Project-relative POSIX path to the library root file (e.g. `crates/sculta-core/src/lib.rs`).
    pub lib_file: String,
}

/// The project's own crates and the ones its manifests depend on, by the
/// name code writes them (`futures_util`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RustCrates {
    /// `[package] name` and `[lib] name` of each manifest.
    pub project: BTreeSet<String>,
    /// Every `[dependencies]`, `[dev-dependencies]`, `[build-dependencies]`
    /// and per-target dependency, less the project's own crates.
    pub dependencies: BTreeSet<String>,
    /// Normalized library crate name -> its resolved library root (`None` marks
    /// ambiguity across multiple manifests and fails closed). Stored in a
    /// `HashMap` for `O(1)` hot-path lookup during cross-crate path resolution;
    /// excludes stdlib roots ([`RUST_OUT_OF_REPO_ROOTS`]) and
    /// test/fixture/example manifests.
    pub crate_roots: HashMap<String, Option<RustCrateRoot>>,
}

impl RustCrates {
    /// Deterministic text summary of [`Self::crate_roots`] plus any indexed
    /// local `.rs` module files whose module stem matches a workspace crate
    /// name (so adding/removing a local shadow module without touching
    /// `Cargo.toml` still moves `ControlKind::Rust` for clean-vs-incremental
    /// convergence).
    pub fn crate_roots_digest_for_files(&self, rs_paths: &[String]) -> String {
        if self.crate_roots.is_empty() {
            return String::new();
        }
        let mut entries: Vec<(&str, &Option<RustCrateRoot>)> = self
            .crate_roots
            .iter()
            .map(|(k, v)| (k.as_str(), v))
            .collect();
        entries.sort_unstable_by_key(|(name, _)| *name);
        let mut shadows: Vec<Cow<'_, str>> = Vec::new();
        for raw in rs_paths {
            let norm: Cow<'_, str> = if raw.contains('\\') {
                Cow::Owned(raw.replace('\\', "/"))
            } else {
                Cow::Borrowed(raw.as_str())
            };
            if let Some(stem) = rust_shadow_module_stem(norm.as_ref())
                && self.crate_roots.contains_key(stem)
            {
                shadows.push(norm);
            }
        }
        shadows.sort_unstable();
        shadows.dedup();
        let mut out = String::with_capacity(entries.len() * 48 + shadows.len() * 32);
        for (name, root) in entries {
            out.push_str(name);
            out.push('=');
            match root {
                Some(r) => {
                    out.push_str(&r.src_dir);
                    out.push('|');
                    out.push_str(&r.lib_file);
                }
                None => out.push_str("<ambiguous>"),
            }
            out.push('\n');
        }
        for shadow in shadows {
            out.push_str("shadow=");
            out.push_str(&shadow);
            out.push('\n');
        }
        out
    }
}

/// Module stem of a local Rust submodule file (`a/foo.rs` -> `"foo"`,
/// `a/foo/mod.rs` -> `"foo"`), excluding crate roots (`lib.rs`, `main.rs`).
fn rust_shadow_module_stem(path: &str) -> Option<&str> {
    let (dir, file) = match path.rsplit_once('/') {
        Some((d, f)) => (d, f),
        None => ("", path),
    };
    if file == "mod.rs" {
        let stem = dir.rsplit('/').next().unwrap_or("");
        (!stem.is_empty()).then_some(stem)
    } else if matches!(file, "lib.rs" | "main.rs") {
        None
    } else {
        file.strip_suffix(".rs").filter(|s| !s.is_empty())
    }
}

/// The project-relative `Cargo.toml` paths [`load_rust_crates`] reads for
/// `files`: the root's, and one in every directory at or above an indexed
/// `.rs` file, a missing one included, sorted (W5-06 compares them).
pub fn rust_manifest_inputs(files: &[String]) -> Vec<String> {
    let mut dirs: BTreeSet<String> = BTreeSet::from([String::new()]);
    for file in files {
        if !file.ends_with(".rs") {
            continue;
        }
        let norm: Cow<'_, str> = if file.contains('\\') {
            Cow::Owned(file.replace('\\', "/"))
        } else {
            Cow::Borrowed(file.as_str())
        };
        if norm.starts_with('/') || norm.split('/').any(|segment| segment == "..") {
            continue;
        }
        let mut dir = norm.rsplit_once('/').map_or("", |(d, _)| d);
        while !dir.is_empty() {
            if !dirs.insert(dir.to_string()) {
                // Every ancestor of an already-recorded directory is already in `dirs`.
                break;
            }
            dir = dir.rsplit_once('/').map_or("", |(parent, _)| parent);
        }
    }
    dirs.into_iter()
        .map(|dir| {
            if dir.is_empty() {
                "Cargo.toml".to_string()
            } else {
                format!("{dir}/Cargo.toml")
            }
        })
        .collect()
}

/// No crates, for a context that reads no manifests.
pub fn no_rust_crates() -> Arc<RustCrates> {
    static EMPTY: std::sync::OnceLock<Arc<RustCrates>> = std::sync::OnceLock::new();
    Arc::clone(EMPTY.get_or_init(|| Arc::new(RustCrates::default())))
}

/// Build [`RustCrates`] from `files` and a caller-supplied manifest reader,
/// avoiding redundant disk reads when callers (such as `control_inputs`)
/// already read every `Cargo.toml` for digesting.
///
/// Only `.rs` entries from `files` are indexed into the `HashSet` (zero clones
/// on POSIX paths, zero set allocations on non-Rust repos).
pub fn load_rust_crates_with_reader<F>(files: &[String], mut read_manifest: F) -> RustCrates
where
    F: FnMut(&str) -> Option<String>,
{
    let mut crates = RustCrates::default();
    let indexed_rs_files: HashSet<Cow<'_, str>> = files
        .iter()
        .filter(|f| f.ends_with(".rs"))
        .map(|f| {
            if f.contains('\\') {
                Cow::Owned(f.replace('\\', "/"))
            } else {
                Cow::Borrowed(f.as_str())
            }
        })
        .filter(|f| !f.starts_with('/') && !f.split('/').any(|seg| seg == ".."))
        .collect();
    for relative in rust_manifest_inputs(files) {
        let Some(text) = read_manifest(&relative) else {
            continue;
        };
        let Some(mut parsed) = parse_cargo_manifest(&text) else {
            continue;
        };
        crates.project.extend(parsed.own_names());
        crates
            .dependencies
            .extend(std::mem::take(&mut parsed.dependencies));

        if indexed_rs_files.is_empty() || is_non_workspace_manifest(&relative) {
            continue;
        }
        let Some(lib_crate) = parsed.lib_crate_name() else {
            continue;
        };
        if RUST_OUT_OF_REPO_ROOTS.contains(&lib_crate) {
            continue;
        }
        let manifest_dir = pathutil::dirname(&relative);
        let lib_file = match parsed.lib_path.as_deref() {
            Some(explicit) => resolve_explicit_lib_path(explicit, &manifest_dir)
                .filter(|candidate| indexed_rs_files.contains(candidate.as_str())),
            None => {
                let src_lib = join_manifest_rel(&manifest_dir, "src/lib.rs");
                if indexed_rs_files.contains(src_lib.as_str()) {
                    Some(src_lib)
                } else {
                    let direct_lib = join_manifest_rel(&manifest_dir, "lib.rs");
                    indexed_rs_files
                        .contains(direct_lib.as_str())
                        .then_some(direct_lib)
                }
            }
        };
        if let Some(lib_file) = lib_file {
            let entry = RustCrateRoot {
                src_dir: pathutil::dirname(&lib_file),
                lib_file,
            };
            match crates.crate_roots.get_mut(lib_crate) {
                None => {
                    crates
                        .crate_roots
                        .insert(lib_crate.to_string(), Some(entry));
                }
                Some(existing) => {
                    if existing.as_ref() != Some(&entry) {
                        // Ambiguous across multiple manifests: fail closed.
                        *existing = None;
                    }
                }
            }
        }
    }
    crates
        .dependencies
        .retain(|dependency| !crates.project.contains(dependency));
    crates
}

/// The crates of every `Cargo.toml` at or above an indexed `.rs` file, the
/// root's included (upstream `rustProjectCrates` / `rustDependencyCrates`,
/// which read the root manifest and its workspace members). Only a directory
/// of a project-relative path is probed, and each manifest is read as a source
/// file is: a regular file within the size limit, stat first.
pub fn load_rust_crates(project_root: &str, files: &[String]) -> RustCrates {
    let root = std::path::Path::new(project_root);
    load_rust_crates_with_reader(files, |relative| {
        crate::context::read_source_file(
            &root.join(relative),
            relative,
            rem_graph_core::config::DEFAULT_MAX_FILE_SIZE,
        )
    })
}

#[derive(Debug, Default)]
struct ParsedManifest {
    package_name: Option<String>,
    lib_name: Option<String>,
    lib_path: Option<String>,
    dependencies: Vec<String>,
}

impl ParsedManifest {
    fn own_names(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(pkg) = &self.package_name {
            out.push(pkg.clone());
        }
        if let Some(lib) = &self.lib_name
            && !out.contains(lib)
        {
            out.push(lib.clone());
        }
        out
    }

    /// Effective Rust library crate identifier: `[lib] name` overrides `[package] name`.
    fn lib_crate_name(&self) -> Option<&str> {
        self.lib_name.as_deref().or(self.package_name.as_deref())
    }
}

fn is_non_workspace_manifest(relative: &str) -> bool {
    rem_graph_core::file_class::is_test_file(relative)
        || relative
            .split('/')
            .any(|seg| matches!(seg, "fixtures" | "testdata" | "examples"))
}

fn join_manifest_rel(manifest_dir: &str, rel: &str) -> String {
    if manifest_dir.is_empty() {
        rel.to_string()
    } else {
        format!("{manifest_dir}/{rel}")
    }
}

/// Strictly validate an explicit `[lib] path = "..."` relative to `manifest_dir`.
/// Rejects absolute paths, NUL bytes, Windows drive prefixes, and `..` traversal.
fn resolve_explicit_lib_path(raw: &str, manifest_dir: &str) -> Option<String> {
    if raw.is_empty() || raw.contains('\0') || raw.starts_with('/') || raw.starts_with('\\') {
        return None;
    }
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return None;
    }
    let mut parts = Vec::new();
    for seg in raw.split(['/', '\\']) {
        if seg == ".." {
            return None;
        }
        if seg.is_empty() || seg == "." {
            continue;
        }
        parts.push(seg);
    }
    if parts.is_empty() {
        return None;
    }
    let rel = parts.join("/");
    Some(join_manifest_rel(manifest_dir, &rel))
}

fn normalize_crate_ident(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.replace('-', "_"))
}

#[derive(Deserialize, Default)]
struct RawPackage {
    #[serde(default)]
    name: Option<toml::Value>,
}

#[derive(Deserialize, Default)]
struct RawLib {
    #[serde(default)]
    name: Option<toml::Value>,
    #[serde(default)]
    path: Option<toml::Value>,
}

#[derive(Deserialize, Default)]
struct RawDepTables {
    #[serde(default)]
    dependencies: HashMap<String, serde::de::IgnoredAny>,
    #[serde(default, rename = "dev-dependencies")]
    dev_dependencies: HashMap<String, serde::de::IgnoredAny>,
    #[serde(default, rename = "build-dependencies")]
    build_dependencies: HashMap<String, serde::de::IgnoredAny>,
}

impl RawDepTables {
    fn collect_into(self, out: &mut Vec<String>) {
        for map in [
            self.dependencies,
            self.dev_dependencies,
            self.build_dependencies,
        ] {
            for name in map.into_keys() {
                if let Some(norm) = normalize_crate_ident(&name) {
                    out.push(norm);
                }
            }
        }
    }
}

#[derive(Deserialize, Default)]
struct RawCargoManifest {
    #[serde(default)]
    package: Option<RawPackage>,
    #[serde(default)]
    lib: Option<RawLib>,
    #[serde(default)]
    dependencies: HashMap<String, serde::de::IgnoredAny>,
    #[serde(default, rename = "dev-dependencies")]
    dev_dependencies: HashMap<String, serde::de::IgnoredAny>,
    #[serde(default, rename = "build-dependencies")]
    build_dependencies: HashMap<String, serde::de::IgnoredAny>,
    #[serde(default)]
    workspace: Option<RawDepTables>,
    #[serde(default)]
    target: HashMap<String, RawDepTables>,
}

/// Parse a `Cargo.toml` directly into a minimal typed structure via `serde` +
/// `IgnoredAny` (zero allocations for `[features]`, `[profile.*]`, `[[bench]]`,
/// and dependency values). Fails closed (`None`) on invalid TOML.
fn parse_cargo_manifest(text: &str) -> Option<ParsedManifest> {
    let raw: RawCargoManifest = toml::from_str(text).ok()?;
    let mut parsed = ParsedManifest::default();

    if let Some(pkg) = raw.package
        && let Some(name) = pkg.name.as_ref().and_then(toml::Value::as_str)
    {
        parsed.package_name = normalize_crate_ident(name);
    }
    if let Some(lib) = raw.lib {
        if let Some(name) = lib.name.as_ref().and_then(toml::Value::as_str) {
            parsed.lib_name = normalize_crate_ident(name);
        }
        if let Some(path_val) = lib.path {
            // Presence of `path` always takes precedence (fail closed on non-string).
            parsed.lib_path = Some(path_val.as_str().unwrap_or_default().to_string());
        }
    }

    RawDepTables {
        dependencies: raw.dependencies,
        dev_dependencies: raw.dev_dependencies,
        build_dependencies: raw.build_dependencies,
    }
    .collect_into(&mut parsed.dependencies);
    if let Some(ws) = raw.workspace {
        ws.collect_into(&mut parsed.dependencies);
    }
    for cfg_table in raw.target.into_values() {
        cfg_table.collect_into(&mut parsed.dependencies);
    }
    Some(parsed)
}

/// What a Rust file's `use` items bring in (upstream `RustUses`).
#[derive(Debug, Default)]
pub(crate) struct RustUses {
    /// Every identifier in the file's project `use` trees — not the ones of
    /// `std` / `core` / `alloc` or a dependency.
    names: HashSet<String>,
    /// The module of each project `use …::X::*` (`super` for `use super::*`).
    globs: HashSet<String>,
    /// The names the file imports from outside the project.
    external: HashSet<String>,
    /// The items the file's project `use`s bind: their leaves (an alias for
    /// an `as`), never the paths they walk.
    bound: HashSet<String>,
}

impl RustUses {
    /// Read from the file's `use` items (comments and strings left out).
    pub(crate) fn read(scopes: &crate::rust_lexical::RustUseScopes, crates: &RustCrates) -> Self {
        let mut uses = Self::default();
        for (leaves, tree) in scopes.items() {
            let root = tree.root.as_str();
            let outside = matches!(root, "std" | "core" | "alloc")
                || (!root.is_empty() && crates.dependencies.contains(root));
            if outside {
                uses.external.extend(leaves.iter().cloned());
                continue;
            }
            uses.bound.extend(leaves.iter().cloned());
            uses.names.extend(tree.idents.iter().cloned());
            uses.globs.extend(tree.glob_modules.iter().cloned());
        }
        uses
    }
}

/// Names the Rust prelude puts in every module; a project item of the same
/// name needs a `use` to shadow one (upstream `RUST_PRELUDE`).
const RUST_PRELUDE: [&str; 33] = [
    "Ok",
    "Err",
    "Some",
    "None",
    "Result",
    "Option",
    "Box",
    "Vec",
    "String",
    "Default",
    "Drop",
    "Iterator",
    "IntoIterator",
    "From",
    "Into",
    "Clone",
    "Copy",
    "Send",
    "Sync",
    "Sized",
    "ToString",
    "ToOwned",
    "PartialEq",
    "Eq",
    "PartialOrd",
    "Ord",
    "AsRef",
    "AsMut",
    "Fn",
    "FnMut",
    "FnOnce",
    "Extend",
    "drop",
];

fn is_identifier(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Whether `reference` is a Rust reference by a bare identifier — the ones
/// [`is_rust_name_in_scope`] judges.
pub(crate) fn is_rust_bare_identifier(reference: &RefView) -> bool {
    reference.language == Language::Rust && is_identifier(&reference.reference_name)
}

/// The module a Rust file is: `src/glob.rs` → `glob`, `src/walk/mod.rs` →
/// `walk` (upstream `rustModuleName`).
fn rust_module_name(file_path: &str) -> &str {
    let mut parts = file_path.rsplit('/');
    let base = parts.next().unwrap_or(file_path);
    let base = base.strip_suffix(".rs").unwrap_or(base);
    if matches!(base, "mod" | "lib" | "main") {
        parts.next().unwrap_or(base)
    } else {
        base
    }
}

/// Whether one of the file's globs brings in `candidate`'s module (or, for
/// `use super::*`, its parent's; upstream `rustGlobCovers`).
fn rust_glob_covers(uses: &RustUses, candidate: &Node, reference: &RefView) -> bool {
    if uses.globs.contains(rust_module_name(&candidate.file_path)) {
        return true;
    }
    if !uses.globs.contains("super") {
        return false;
    }
    let dir = |path: &str| path.rsplit_once('/').map_or("", |(dir, _)| dir).to_string();
    let candidate_dir = dir(&candidate.file_path);
    let reference_dir = dir(&reference.file_path);
    candidate_dir == reference_dir || candidate_dir == dir(&reference_dir)
}

/// The path a Rust name is written through on its line, as `(root, seg,
/// single)` — `("crate", "error", false)` for `crate::error::Result`,
/// `("io", "io", true)` for `io::Result` — at the reference's column, or else
/// the line's first `seg::name` when the line writes the name nowhere bare
/// (upstream's two `pathed` patterns). `seg` is empty for a `::name` written
/// from the root; `single` says the path names one segment (upstream's empty
/// first group).
fn written_path(line: &str, column: usize, name: &str) -> Option<(String, String, bool)> {
    let bytes = line.as_bytes();
    let at_column = line
        .get(column..)
        .is_some_and(|rest| rest.starts_with(name))
        && line[..column].trim_end().ends_with("::");
    if at_column {
        return Some(path_before(line, column));
    }
    // `(?<![\w$:])name\b` anywhere on the line: written bare there.
    let occurrences: Vec<usize> = line
        .match_indices(name)
        .map(|(at, _)| at)
        .filter(|&at| {
            bytes
                .get(at + name.len())
                .is_none_or(|byte| !is_word_byte(*byte))
        })
        .collect();
    let bare = occurrences.iter().any(|&at| {
        at == 0 || !(is_word_byte(bytes[at - 1]) || matches!(bytes[at - 1], b'$' | b':'))
    });
    if bare {
        return None;
    }
    occurrences.into_iter().find_map(|at| {
        let (root, seg, single) = path_before(line, at);
        (!seg.is_empty()).then_some((root, seg, single))
    })
}

/// The `root::…::seg::` path that ends right before `end` (after optional
/// spaces): its first segment, its last one, and whether it names one
/// segment at most.
fn path_before(line: &str, end: usize) -> (String, String, bool) {
    let bytes = line.as_bytes();
    let mut segments: Vec<&str> = Vec::new();
    let mut at = end;
    loop {
        let mut p = at;
        while p > 0 && bytes[p - 1].is_ascii_whitespace() {
            p -= 1;
        }
        if p < 2 || &line[p - 2..p] != "::" {
            break;
        }
        p -= 2;
        while p > 0 && bytes[p - 1].is_ascii_whitespace() {
            p -= 1;
        }
        let ident_end = p;
        while p > 0 && is_word_byte(bytes[p - 1]) {
            p -= 1;
        }
        if p == ident_end
            || !bytes
                .get(p)
                .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        {
            // `::name` from the root: no segment before it.
            segments.push("");
            break;
        }
        segments.push(&line[p..ident_end]);
        at = p;
    }
    let seg = segments.first().copied().unwrap_or_default().to_string();
    let root = segments
        .iter()
        .rev()
        .find(|segment| !segment.is_empty())
        .copied()
        .unwrap_or_default()
        .to_string();
    let single = segments
        .iter()
        .filter(|segment| !segment.is_empty())
        .count()
        <= 1;
    (root, seg, single)
}

/// Whether the bare Rust name `reference` writes can mean `candidate`
/// (upstream `isRustNameInScope`, #2124 and #2214).
///
/// Through a path on its line, the path's module decides: `std::` / `core::`
/// / `alloc::` are the standard library's; `crate::`, `self::`, `super::`,
/// `Self::` and a project crate's name (`clap::Command`, re-exported) look it
/// up as before; a path through an outside import (`io::` under `use
/// std::io`) reaches nothing; else the candidate's module, directory or
/// qualified name holds the segment. An enum variant is in scope only through
/// a `use` of it and its enum, or a glob over the enum, and never names a
/// type. Another file's type or function is in scope only through a `use`
/// that binds it or a glob over its module; one the file imports from
/// outside the project is that outside item; a prelude name reaches a project
/// item only through a project `use` that spells it or a glob over its
/// module. A member (reached through a value), an import and a file or
/// module target are not judged here.
pub(crate) fn is_rust_name_in_scope(
    candidate: &Node,
    reference: &RefView,
    context: &dyn ResolutionContext,
) -> bool {
    let name = reference.reference_name.as_str();
    // Unknown source keeps the binding, as the prelude variants' rule does.
    let Some(facts) = context.source_facts(&reference.file_path) else {
        return true;
    };
    let line = usize::try_from(reference.line)
        .ok()
        .and_then(|line| line.checked_sub(1))
        .and_then(|index| facts.raw_line(index));
    let column = usize::try_from(reference.column.max(0)).unwrap_or(0);
    let crates = context.get_rust_crates();
    let uses = facts.rust_uses(&crates);
    // A variant path — `Mode::A`, `mode::Mode::B`, a `Mode::C(x)` pattern, or
    // `Self::A` in an impl, where the reference names the impl's type — reads
    // the enum that declares that variant, and nothing else (upstream #2354):
    // ripgrep's `Match::None` is `ignore`'s enum, not the matcher's `struct
    // Match`. An associated const or function read the same way
    // (`Limits::MAX`, `Mode::ALL`) is no variant, so it references no type.
    let at = line.and_then(|line| line.get(column..)).unwrap_or_default();
    let type_read =
        reference.reference_kind == EdgeKind::References && name.bytes().all(is_word_byte);
    let via_self = type_read && name != "Self" && self_path_at(at);
    let names_variant = via_self
        || (at.starts_with(name)
            && !at
                .as_bytes()
                .get(name.len())
                .is_some_and(|byte| is_word_byte(*byte)));
    if type_read
        && names_variant
        && let Some(variant) = variant_after(at)
        && !declares_rust_variant(candidate, variant, context)
    {
        return false;
    }
    // `Self::A` names the impl's type, not whatever path the line writes
    // elsewhere.
    let pathed = if via_self {
        None
    } else {
        line.and_then(|line| written_path(line, column, name))
    };
    if let Some((root, seg, single)) = pathed {
        // `Self::Error` in a signature is the enclosing impl's (or trait's)
        // own associated type, and `V::Value` an associated type of a
        // generic's bound — never a struct of that name: serde's 334
        // `Self::Error`s went to `de::value::Error` (upstream #2231).
        if reference.reference_kind == EdgeKind::References && single {
            if seg == "Self" {
                return candidate.kind == NodeKind::TypeAlias
                    && is_in_enclosing_rust_impl(candidate, reference, &facts);
            }
            if is_rust_generic_param(&seg, reference, &facts) {
                return false;
            }
        }
        if matches!(root.as_str(), "std" | "core" | "alloc")
            && candidate.file_path != reference.file_path
        {
            return false;
        }
        if matches!(seg.as_str(), "" | "crate" | "self" | "super" | "Self")
            || candidate.file_path == reference.file_path
            || crates.project.contains(&seg)
        {
            return true;
        }
        // `io::Error` under `use std::io;` is std's, whatever `io/` directory
        // the project has.
        if uses.external.contains(&seg) && !uses.bound.contains(&seg) {
            return false;
        }
        return rust_module_name(&candidate.file_path) == seg
            || candidate.file_path.contains(&format!("/{seg}/"))
            || candidate.qualified_name.split("::").any(|part| part == seg);
    }
    if candidate.kind == NodeKind::EnumMember {
        if reference.reference_kind == EdgeKind::References {
            return false;
        }
        let owner = candidate
            .qualified_name
            .rsplit_once("::")
            .map(|(owner, _)| owner.rsplit("::").next().unwrap_or(owner))
            .unwrap_or_default();
        return (!owner.is_empty() && uses.globs.contains(owner))
            || (uses.names.contains(name) && uses.names.contains(owner));
    }
    if candidate.file_path == reference.file_path {
        return true;
    }
    // `use std::task::{Context, Poll}`: the file's `Context` is std's. A
    // method call `.env(…)` is no imported name, and a name not on its line
    // is a later link of a chain written across lines.
    if uses.external.contains(name)
        && !uses.bound.contains(name)
        && let Some(line) = line
        && let Some(rest) = line.get(column..)
    {
        let bytes = line.as_bytes();
        // Read from the column on, as upstream's sliced line: the column's
        // own byte has nothing before it.
        let spelled = rest
            .match_indices(name)
            .map(|(at, _)| column + at)
            .find(|&at| {
                (at == column || !(is_word_byte(bytes[at - 1]) || bytes[at - 1] == b'$'))
                    && bytes
                        .get(at + name.len())
                        .is_none_or(|byte| !is_word_byte(*byte))
            });
        if spelled.is_some_and(|at| !line[..at].trim_end().ends_with('.')) {
            return false;
        }
    }
    if !RUST_PRELUDE.contains(&name) {
        // A method is reached through a value, never a `use`.
        if matches!(
            candidate.kind,
            NodeKind::Method
                | NodeKind::Property
                | NodeKind::Field
                | NodeKind::EnumMember
                | NodeKind::File
                | NodeKind::Module
                | NodeKind::Namespace
        ) || reference.reference_kind == EdgeKind::Imports
        {
            return true;
        }
        return uses.bound.contains(name) || rust_glob_covers(&uses, candidate, reference);
    }
    uses.names.contains(name) || rust_glob_covers(&uses, candidate, reference)
}

/// The 1-based line of the `impl` / `trait` header at or above `reference`'s
/// line, 0 for none (upstream `rustEnclosingImplLine`).
fn rust_enclosing_impl_line(
    reference: &RefView,
    facts: &crate::source_facts::SourceFacts,
) -> usize {
    let last = usize::try_from(reference.line)
        .unwrap_or(0)
        .min(facts.line_count());
    (0..last)
        .rev()
        .find(|&index| opens_impl_or_trait(facts.line(index)))
        .map_or(0, |index| index + 1)
}

/// Whether `line` opens an `impl` or `trait` (upstream
/// `/^\s*(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?(?:impl|trait)\b/`).
fn opens_impl_or_trait(line: &str) -> bool {
    let mut rest = line.trim_start();
    if let Some(after) = rest.strip_prefix("pub") {
        let after = match after.strip_prefix('(') {
            Some(inner) => match inner.find(')') {
                Some(close) => &inner[close + 1..],
                None => after,
            },
            None => after,
        };
        if after.starts_with(char::is_whitespace) {
            rest = after.trim_start();
        }
    }
    if let Some(after) = rest.strip_prefix("unsafe")
        && after.starts_with(char::is_whitespace)
    {
        rest = after.trim_start();
    }
    ["impl", "trait"].iter().any(|keyword| {
        rest.strip_prefix(keyword)
            .is_some_and(|after| !after.as_bytes().first().is_some_and(|b| is_word_byte(*b)))
    })
}

/// Whether `candidate` is declared in the `impl` / `trait` block around
/// `reference`, above it (upstream `isInEnclosingRustImpl`).
fn is_in_enclosing_rust_impl(
    candidate: &Node,
    reference: &RefView,
    facts: &crate::source_facts::SourceFacts,
) -> bool {
    let header = i64::try_from(rust_enclosing_impl_line(reference, facts)).unwrap_or(0);
    header > 0
        && candidate.file_path == reference.file_path
        && candidate.start_line >= header
        && candidate.start_line <= reference.line
}

/// Whether `name` is a generic type parameter of the function or impl around
/// `reference` (`fn f<V: Visitor>`, `impl<'de, E>`; upstream
/// `isRustGenericParam`): written inside an angle-bracket list, one nested
/// list allowed before it, and followed by `:`, `,`, `>` or `=`, between the
/// enclosing impl's header (the file's start without one) and the
/// reference's line.
fn is_rust_generic_param(
    name: &str,
    reference: &RefView,
    facts: &crate::source_facts::SourceFacts,
) -> bool {
    if !name.starts_with(|c: char| c.is_ascii_uppercase()) || !name.bytes().all(is_word_byte) {
        return false;
    }
    let from = rust_enclosing_impl_line(reference, facts).saturating_sub(1);
    let through = usize::try_from(reference.line).unwrap_or(0);
    let lines = facts.lines();
    let (Some(start), Some(source)) = (lines.raw_line_start(from), Some(facts.source())) else {
        return false;
    };
    let end = lines
        .raw_line_start(through)
        .map_or(source.len(), |next| next.saturating_sub(1));
    let text = source
        .get(start..end.max(start))
        .unwrap_or_default()
        .as_bytes();
    let name = name.as_bytes();
    (0..text.len()).filter(|&at| text[at] == b'<').any(|open| {
        // Walk the list `open` starts: depth 1 is the list itself, depth 2 one
        // nested list; a deeper one, or the list's close before the name,
        // ends the walk.
        let mut depth = 1;
        let mut at = open + 1;
        while at < text.len() {
            match text[at] {
                b'<' if depth == 1 => depth = 2,
                b'<' => return false,
                b'>' if depth == 2 => depth = 1,
                b'>' => return false,
                _ if depth == 1
                    && text[at..].starts_with(name)
                    && (at == 0 || !is_word_byte(text[at - 1]))
                    && !text.get(at + name.len()).is_some_and(|b| is_word_byte(*b)) =>
                {
                    let after = text[at + name.len()..]
                        .iter()
                        .find(|b| !b.is_ascii_whitespace());
                    if after.is_some_and(|b| matches!(b, b':' | b',' | b'>' | b'=')) {
                        return true;
                    }
                }
                _ => {}
            }
            at += 1;
        }
        false
    })
}

/// Whether `at` opens with `Self ::` (upstream `/^Self\s*::/`).
fn self_path_at(at: &str) -> bool {
    at.strip_prefix("Self")
        .is_some_and(|rest| rest.trim_start().starts_with("::"))
}

/// The capitalized member after the word `at` opens with and a `::`
/// (upstream `/^\w+\s*::\s*([A-Z]\w*)/`): `A` of `Mode::A(x)`.
fn variant_after(at: &str) -> Option<&str> {
    let bytes = at.as_bytes();
    let word = bytes.iter().take_while(|byte| is_word_byte(**byte)).count();
    if word == 0 {
        return None;
    }
    let rest = at[word..].trim_start().strip_prefix("::")?.trim_start();
    if !rest.starts_with(|c: char| c.is_ascii_uppercase()) {
        return None;
    }
    let end = rest.bytes().take_while(|byte| is_word_byte(*byte)).count();
    Some(&rest[..end])
}

/// Whether `candidate` is a Rust enum that declares `variant` (upstream
/// `declaresRustVariant`, #2354).
fn declares_rust_variant(candidate: &Node, variant: &str, context: &dyn ResolutionContext) -> bool {
    if candidate.kind != NodeKind::Enum {
        return false;
    }
    let qualified = format!("{}::{variant}", candidate.qualified_name);
    context
        .get_nodes_in_file_shared(&candidate.file_path)
        .iter()
        .any(|node| node.kind == NodeKind::EnumMember && node.qualified_name == qualified)
}

/// A bare Rust name reaches only what is in scope, whichever strategy chose
/// the target (upstream #2214 `gateRustScope`).
pub(crate) fn gate_rust_scope(
    resolved: Option<ResolvedRef>,
    reference: &RefView,
    context: &dyn ResolutionContext,
) -> Option<ResolvedRef> {
    let result = resolved?;
    if !is_rust_bare_identifier(reference) {
        return Some(result);
    }
    match context.get_node_by_id_shared(&result.target_node_id) {
        Some(target) if !is_rust_name_in_scope(&target, reference, context) => None,
        _ => Some(result),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_manifest_inputs_are_the_root_and_each_folder_up_from_a_rust_file() {
        let files = [
            "crates/core/src/lib.rs".to_string(),
            "tools/gen.py".to_string(),
        ];
        assert_eq!(
            rust_manifest_inputs(&files),
            [
                "Cargo.toml",
                "crates/Cargo.toml",
                "crates/core/Cargo.toml",
                "crates/core/src/Cargo.toml",
            ]
        );
        assert_eq!(rust_manifest_inputs(&[]), ["Cargo.toml"]);
    }

    #[test]
    fn a_manifest_names_its_package_and_dependencies() {
        let text = "[package]\nname = \"my-app\"\n\n[dependencies]\nfutures = \"0.3\"\nserde_json = { version = \"1\" } # json\n\n[dependencies.tokio-util]\nversion = \"0.7\"\n\n[target.'cfg(unix)'.dev-dependencies]\nnix = \"0.27\"\n\n[features]\ndefault = []\n";
        let parsed = parse_cargo_manifest(text).expect("valid toml");
        let mut dependencies = parsed.dependencies.clone();
        dependencies.sort();
        assert_eq!(parsed.own_names(), ["my_app"]);
        assert_eq!(dependencies, ["futures", "nix", "serde_json", "tokio_util"]);
    }

    #[test]
    fn a_manifest_renamed_library_dotted_keys_and_array_tables() {
        let text = "[package]\nname = \"my-app\"\n\n[lib]\nname = \"myapp\"\n\n[dev-dependencies]\ncriterion = \"0.5\"\nserde.version = \"1\"\nserde.features = [\"derive\"]\n\n[[bench]]\nname = \"throughput\"\nharness = false\n";
        let parsed = parse_cargo_manifest(text).expect("valid toml");
        let mut dependencies = parsed.dependencies.clone();
        dependencies.sort();
        dependencies.dedup();
        assert_eq!(parsed.own_names(), ["my_app", "myapp"]);
        assert_eq!(parsed.lib_crate_name(), Some("myapp"));
        assert_eq!(dependencies, ["criterion", "serde"]);
    }

    #[test]
    fn crates_come_from_the_manifests_at_or_above_indexed_rust_files() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("cg-rust-crates-{nanos}"));
        std::fs::create_dir_all(root.join("crates/core/src")).unwrap();
        std::fs::create_dir_all(root.join("tools")).unwrap();
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"app\"\n\n[dependencies]\ncore-lib = { path = \"crates/core\" }\nanyhow = \"1\"\n",
        )
        .unwrap();
        std::fs::write(
            root.join("crates/core/Cargo.toml"),
            "[package]\nname = \"core-lib\"\n\n[dependencies]\nserde = \"1\"\n",
        )
        .unwrap();
        // No indexed `.rs` file under `tools/`: its manifest is not read.
        std::fs::write(
            root.join("tools/Cargo.toml"),
            "[package]\nname = \"tool\"\n\n[dependencies]\nclap = \"4\"\n",
        )
        .unwrap();
        let files = [
            "src/main.rs",
            "crates/core/src/lib.rs",
            "tools/readme.md",
            "/abs/x.rs",
            "../outside/y.rs",
        ]
        .map(String::from);
        let crates = load_rust_crates(root.to_str().unwrap(), &files);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(
            crates
                .project
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["app", "core_lib"]
        );
        assert_eq!(
            crates
                .dependencies
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["anyhow", "serde"]
        );
        // Binary-only `app` (only src/main.rs) has no crate_roots entry; `core_lib` does.
        assert_eq!(crates.crate_roots.get("app"), None);
        assert_eq!(
            crates.crate_roots.get("core_lib"),
            Some(&Some(RustCrateRoot {
                src_dir: "crates/core/src".into(),
                lib_file: "crates/core/src/lib.rs".into(),
            }))
        );
    }

    #[test]
    fn crate_roots_enforce_lib_override_fail_closed_paths_stdlib_and_ambiguity() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("cg-rust-crate-roots-{nanos}"));
        for dir in [
            "crates/renamed/src",
            "crates/custom-path/lib_src",
            "crates/bad-path/src",
            "crates/stdlib-core/src",
            "crates/dup-a/src",
            "crates/dup-b/src",
            "tests/fixtures/fake-core/src",
        ] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        // `[lib] name` overrides `[package] name` — only `renamed_lib` is registered.
        std::fs::write(
            root.join("crates/renamed/Cargo.toml"),
            "[package]\nname = \"renamed-pkg\"\n\n[lib]\nname = \"renamed_lib\"\n",
        )
        .unwrap();
        // Valid custom `[lib] path`.
        std::fs::write(
            root.join("crates/custom-path/Cargo.toml"),
            "[package]\nname = \"custom-path\"\n\n[lib]\npath = \"lib_src/entry.rs\"\n",
        )
        .unwrap();
        // Escaping `[lib] path` fails closed even when `src/lib.rs` is indexed.
        std::fs::write(
            root.join("crates/bad-path/Cargo.toml"),
            "[package]\nname = \"bad-path\"\n\n[lib]\npath = \"../outside/lib.rs\"\n",
        )
        .unwrap();
        // Crate named `core` must not hijack stdlib.
        std::fs::write(
            root.join("crates/stdlib-core/Cargo.toml"),
            "[package]\nname = \"core\"\n",
        )
        .unwrap();
        // Duplicate crate names across two manifests mark the entry ambiguous (`None`).
        std::fs::write(
            root.join("crates/dup-a/Cargo.toml"),
            "[package]\nname = \"dup-crate\"\n",
        )
        .unwrap();
        std::fs::write(
            root.join("crates/dup-b/Cargo.toml"),
            "[package]\nname = \"dup-crate\"\n",
        )
        .unwrap();
        // Test fixture manifest with the same name as a real crate must not pollute `crate_roots`.
        std::fs::write(
            root.join("tests/fixtures/fake-core/Cargo.toml"),
            "[package]\nname = \"renamed_lib\"\n",
        )
        .unwrap();

        let files = [
            "crates/renamed/src/lib.rs",
            "crates/custom-path/lib_src/entry.rs",
            "crates/bad-path/src/lib.rs",
            "crates/stdlib-core/src/lib.rs",
            "crates/dup-a/src/lib.rs",
            "crates/dup-b/src/lib.rs",
            "tests/fixtures/fake-core/src/lib.rs",
        ]
        .map(String::from);
        let crates = load_rust_crates(root.to_str().unwrap(), &files);
        std::fs::remove_dir_all(&root).unwrap();

        assert_eq!(crates.crate_roots.get("renamed_pkg"), None);
        assert_eq!(
            crates.crate_roots.get("renamed_lib"),
            Some(&Some(RustCrateRoot {
                src_dir: "crates/renamed/src".into(),
                lib_file: "crates/renamed/src/lib.rs".into(),
            }))
        );
        assert_eq!(
            crates.crate_roots.get("custom_path"),
            Some(&Some(RustCrateRoot {
                src_dir: "crates/custom-path/lib_src".into(),
                lib_file: "crates/custom-path/lib_src/entry.rs".into(),
            }))
        );
        assert_eq!(crates.crate_roots.get("bad_path"), None);
        assert_eq!(crates.crate_roots.get("core"), None);
        assert_eq!(crates.crate_roots.get("dup_crate"), Some(&None));
    }

    #[test]
    fn a_path_is_read_at_the_column_or_from_the_line() {
        let line = "pub fn load() -> crate::error::Result<u8> {";
        let column = line.find("Result").unwrap();
        assert_eq!(
            written_path(line, column, "Result"),
            Some(("crate".into(), "error".into(), false))
        );
        let line = "pub fn poll_ready(cx: &mut Context<'_>) -> Poll<io::Result<()>> {";
        assert_eq!(
            written_path(line, 0, "Result"),
            Some(("io".into(), "io".into(), true))
        );
        // Written bare somewhere on the line: no path.
        assert_eq!(
            written_path("fn f(r: Result) -> io::Result", 0, "Result"),
            None
        );
        assert_eq!(
            written_path("let x = ::serde::Serialize;", 15, "Serialize"),
            Some(("serde".into(), "serde".into(), true))
        );
    }

    #[test]
    fn an_impl_or_trait_header_and_a_generic_parameter_are_read_around_a_reference() {
        assert!(opens_impl_or_trait("impl<'de, E> Deserializer for X<E> {"));
        assert!(opens_impl_or_trait("    pub(crate) unsafe trait Visit {"));
        assert!(opens_impl_or_trait("unsafe impl Send for X {}"));
        assert!(!opens_impl_or_trait("implement();"));
        assert!(!opens_impl_or_trait("// impl Foo"));
        let source = "pub struct X;\n\nimpl<E> Deserializer for X<E> {\n    type Error = E;\n\n    fn any<V: Visitor, W>(v: V) -> Result<V::Value, Self::Error> {\n        todo!()\n    }\n}\n";
        let facts = crate::source_facts::SourceFacts::new(std::sync::Arc::from(source));
        let reference = RefView {
            row_id: None,
            from_node_id: "function:any".into(),
            reference_name: "Value".into(),
            reference_kind: EdgeKind::References,
            line: 6,
            column: 40,
            file_path: "src/x.rs".into(),
            language: Language::Rust,
            is_function_ref: false,
            reference_subkind: None,
        };
        assert_eq!(rust_enclosing_impl_line(&reference, &facts), 3);
        for parameter in ["E", "V", "W"] {
            assert!(
                is_rust_generic_param(parameter, &reference, &facts),
                "{parameter}"
            );
        }
        // Upstream's pattern reads any name in a list followed by `:`, `,`,
        // `>` or `=`, a bound before a comma included (`V: Visitor, W`); a
        // name outside every list is none.
        assert!(is_rust_generic_param("Visitor", &reference, &facts));
        for name in ["X", "Deserializer", "Unit"] {
            assert!(!is_rust_generic_param(name, &reference, &facts), "{name}");
        }
    }

    #[test]
    fn a_variant_path_names_its_member() {
        assert_eq!(variant_after("Mode::A => 1,"), Some("A"));
        assert_eq!(variant_after("Mode :: C(x) =>"), Some("C"));
        assert_eq!(variant_after("Self::Ready"), Some("Ready"));
        assert_eq!(variant_after("Mode::new()"), None);
        assert_eq!(variant_after("Mode) {}"), None);
        assert_eq!(variant_after("::A"), None);
        assert!(self_path_at("Self ::A"));
        assert!(!self_path_at("SelfType::A"));
    }

    #[test]
    fn a_module_is_named_after_its_file_or_directory() {
        assert_eq!(rust_module_name("src/glob.rs"), "glob");
        assert_eq!(rust_module_name("src/walk/mod.rs"), "walk");
        assert_eq!(rust_module_name("crates/core/src/lib.rs"), "src");
    }

    #[test]
    fn rust_manifest_inputs_skips_non_rs_and_deduplicates_ancestor_dirs() {
        let files = vec![
            "docs/readme.md".to_string(),
            "web/src/app.ts".to_string(),
            "crates/core/src/a.rs".to_string(),
            "crates/core/src/b.rs".to_string(),
            "crates/core/src/sub/c.rs".to_string(),
        ];
        let inputs = rust_manifest_inputs(&files);
        assert!(inputs.contains(&"Cargo.toml".to_string()));
        assert!(inputs.contains(&"crates/core/Cargo.toml".to_string()));
        assert!(inputs.contains(&"crates/core/src/Cargo.toml".to_string()));
        assert!(inputs.contains(&"crates/core/src/sub/Cargo.toml".to_string()));
        assert!(
            !inputs
                .iter()
                .any(|p| p.contains("web") || p.contains("docs"))
        );
        // Deduplicated and sorted.
        let mut deduped = inputs.clone();
        deduped.sort();
        deduped.dedup();
        assert_eq!(inputs, deduped);
    }
}
