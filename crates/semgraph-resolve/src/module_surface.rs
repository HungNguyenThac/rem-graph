//! A JavaScript-family module's surface: what other files read from its own
//! text when they resolve against it, which no node records (W4a-F3).
//!
//! Import resolution reads a module's re-exports and export aliases (as
//! `get_re_exports` reads a barrel), its CommonJS default (`module.exports =
//! …`) and whether it has an `export default` statement. Name matching reads
//! the names its export lists give and whether it is a sealed module
//! (upstream #2162), and a component's `<script>` blocks (upstream #2227).
//! The text is gone once the file changes on disk, so an index keeps a digest
//! of the surface per file in `project_metadata`, with the specifiers the
//! module forwards and what they resolved to: a sync that sees the digest
//! move refreshes the files that resolve through the module, and the barrels
//! that forward a changed module are found from the rows alone.
//!
//! Resolution also reads into the declarations an import can reach: a
//! value's constructed or annotated type, its object literal's keys and the
//! imports they bind, the name a bare alias forwards to, and the return type
//! awaiting a function yields. Those targets live in other files, so no edge
//! into this one says to resolve its importers again: the digest holds the
//! same facts, computed by the functions resolution calls, and the
//! specifiers of the imports they go through are recorded as `uses`.
//! Resolution follows no declaration into another's, so a change to those
//! facts alone passes up the barrels that forward the module, not the modules
//! that only use it.
//!
//! The facts are also digested per name a file can reach them by. Reading a
//! declaration's facts takes writing such a name (`import { X }`, `X as y`,
//! `ns.X`, a reference matched by name), or taking a `default`; so a change
//! to declaration facts alone reaches only the dependents whose text holds one
//! of the names that moved ([`mentions`], [`may_take_default`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

use semgraph_core::node_id::hash_content;
use semgraph_core::types::{Language, Node, NodeKind};
use serde::{Deserialize, Serialize};

use crate::alias_binding::alias_target_name;
use crate::import_resolver::{self, CommonJsDefault, InFile, Want};
use crate::name_matcher::{
    cjs_export_marker, is_object_literal_language, js_export_marker, js_import_marker,
};
use crate::source_facts::SourceFacts;
use crate::types::{ImportMapping, ReExport, ResolutionContext};

/// `project_metadata` key prefix of a file's surface row.
pub const ROW_KEY_PREFIX: &str = "js_module_surface:";
/// `project_metadata` key holding the row format every row of the index was
/// written in. An index without it (built before the rows existed) holds no
/// rows to trust.
pub const VERSION_KEY: &str = "js_module_surface_version";
/// The row format this build writes. 2: `targets` is the union over the
/// JavaScript-family resolution languages (W4a-F4). 3: the digest holds what
/// resolution reads of importable declarations. 4: the module part has a
/// digest of its own, and the specifiers declarations go through are `uses`.
/// 5: a digest per name of the declaration facts.
pub const VERSION: &str = "5";

/// The canonical encoding of the default surface: an ES module none of whose
/// text another file's resolution reads. No row records it.
const DEFAULT_CANONICAL: &str = "surface/1\n";

/// The `project_metadata` key of `file_path`'s row.
pub fn row_key(file_path: &str) -> String {
    format!("{ROW_KEY_PREFIX}{file_path}")
}

/// A module's surface as computed from its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleSurface {
    /// The sha256 of the canonical encoding of every fact.
    pub digest: String,
    /// The sha256 of every fact but the declarations': what moves which
    /// module another file reaches through this one.
    pub module: String,
    /// The specifiers it forwards (`export * from`, `export * as … from`,
    /// `export { … } from`, `module.exports = require(…)`), in order of first
    /// appearance.
    pub sources: Vec<String>,
    /// The specifiers of the imports its importable declarations resolve
    /// through, in order of first appearance.
    pub uses: Vec<String>,
    /// The sha256 of the declaration facts reached by each name: a
    /// declaration's own and every name it is exported under. `None` when no
    /// name tells who reads them (a file not read, no ES module, or assigning
    /// CommonJS exports).
    pub names: Option<BTreeMap<String, String>>,
}

/// [`ModuleSurface::module`] of the default surface, which no row records.
pub fn default_module_digest() -> String {
    hash_content(DEFAULT_CANONICAL)
}

/// A surface as its row stores it: with every project file its sources
/// resolved to when the row was written, so a barrel that forwarded a file
/// still names it once the file is gone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceRow {
    pub digest: String,
    pub module: String,
    pub sources: Vec<String>,
    /// [`resolve_targets`] of `sources`: sorted, each file once.
    pub targets: Vec<String>,
    pub uses: Vec<String>,
    /// [`resolve_targets`] of `uses`.
    pub use_targets: Vec<String>,
    pub names: Option<BTreeMap<String, String>>,
}

impl SurfaceRow {
    /// `surface` with its sources resolved in the project `context` sees.
    pub fn resolved(
        file_path: &str,
        surface: &ModuleSurface,
        context: &dyn ResolutionContext,
    ) -> Self {
        Self {
            digest: surface.digest.clone(),
            module: surface.module.clone(),
            sources: surface.sources.clone(),
            targets: resolve_targets(file_path, &surface.sources, context),
            uses: surface.uses.clone(),
            use_targets: resolve_targets(file_path, &surface.uses, context),
            names: surface.names.clone(),
        }
    }

    /// The row's `project_metadata` value.
    pub fn encode(&self) -> String {
        serde_json::to_string(self).expect("a surface row is plain JSON")
    }

    /// A row read back; `None` for a value this build does not understand.
    pub fn decode(value: &str) -> Option<Self> {
        serde_json::from_str::<Self>(value).ok()
    }
}

/// Whether a file of this path and language can have a surface: a JS-family
/// path, or a file in a language whose modules another file imports.
pub fn has_module_surface(file_path: &str, language: Language) -> bool {
    crate::context::is_js_family_path_pub(file_path)
        || matches!(
            language,
            Language::TypeScript
                | Language::JavaScript
                | Language::Tsx
                | Language::Jsx
                | Language::ArkTs
                | Language::Vue
                | Language::Svelte
                | Language::Astro
        )
}

/// The surface of `file_path` read from `text` and the `nodes` extracted from
/// it, or `None` when it is the default one. `text` is `None` when the file
/// was not read (over the size limit, or no source), which the resolver reads
/// as no facts at all.
pub fn module_surface(
    file_path: &str,
    language: Language,
    text: Option<&str>,
    nodes: &[Node],
) -> Option<ModuleSurface> {
    if !has_module_surface(file_path, language) {
        return None;
    }
    let Some(text) = text else {
        let unread = hash_content("surface/1\nunread\n");
        return Some(ModuleSurface {
            digest: unread.clone(),
            module: unread,
            sources: Vec::new(),
            uses: Vec::new(),
            names: None,
        });
    };
    let Canonical {
        module,
        declarations,
        sources,
        uses,
        names,
    } = canonical_surface(file_path, language, text, nodes);
    (module != DEFAULT_CANONICAL || !declarations.is_empty()).then(|| ModuleSurface {
        digest: hash_content(&format!("{module}{declarations}")),
        module: hash_content(&module),
        sources,
        uses,
        names,
    })
}

/// The languages a barrel's sources can be resolved in: `find_exported_symbol`
/// follows a re-export with the language of the import it resolves, and each
/// orders extensions its own way (`./inner` is `inner.ts` from TypeScript,
/// `inner.js` from JavaScript).
const RESOLUTION_LANGUAGES: [Language; 8] = [
    Language::TypeScript,
    Language::Tsx,
    Language::JavaScript,
    Language::Jsx,
    Language::Vue,
    Language::Svelte,
    Language::Astro,
    Language::ArkTs,
];

/// Every project file one of `sources`, forwarded by `file_path`, resolves to
/// in the project `context` sees, in any language an import following it can
/// be written in: sorted, each file once.
pub fn resolve_targets(
    file_path: &str,
    sources: &[String],
    context: &dyn ResolutionContext,
) -> Vec<String> {
    let mut targets = BTreeSet::new();
    for source in sources {
        for language in RESOLUTION_LANGUAGES {
            targets.extend(import_resolver::resolve_import_path(
                source, file_path, language, context,
            ));
        }
    }
    targets.into_iter().collect()
}

/// The canonical encoding of every fact, the module's apart from its
/// declarations', with the specifiers each goes through.
struct Canonical {
    module: String,
    declarations: String,
    sources: Vec<String>,
    uses: Vec<String>,
    names: Option<BTreeMap<String, String>>,
}

/// Each fact is computed by the function resolution itself calls, so whatever
/// it reads differently moves the encoding.
fn canonical_surface(file_path: &str, language: Language, text: &str, nodes: &[Node]) -> Canonical {
    let mut out = String::from(DEFAULT_CANONICAL);
    let mut sources: Vec<String> = Vec::new();
    // `get_re_exports` reads a JS-family barrel with the TypeScript rules,
    // and any other file with the importer's: TypeScript is the superset.
    let re_exports = import_resolver::extract_re_exports(text, Language::TypeScript);
    for re_export in &re_exports {
        let _ = match re_export {
            ReExport::Wildcard { source } => {
                forward(source, &mut sources);
                writeln!(out, "wildcard\t{source}")
            }
            ReExport::Namespace {
                exported_name,
                source,
            } => {
                forward(source, &mut sources);
                writeln!(out, "namespace\t{exported_name}\t{source}")
            }
            ReExport::Named {
                exported_name,
                original_name,
                source,
            } => {
                forward(source, &mut sources);
                writeln!(out, "named\t{exported_name}\t{original_name}\t{source}")
            }
            ReExport::LocalAlias {
                exported_name,
                original_name,
            } => writeln!(out, "local\t{exported_name}\t{original_name}"),
            ReExport::CommonJsAlias {
                exported_name,
                original_name,
            } => writeln!(out, "commonjs\t{exported_name}\t{original_name}"),
        };
    }
    if import_resolver::is_js_family_file(file_path) {
        let _ = match import_resolver::commonjs_default_of(text) {
            Some(CommonJsDefault::Forward(source)) => {
                forward(&source, &mut sources);
                writeln!(out, "commonjs-forward\t{source}")
            }
            Some(CommonJsDefault::Binding(name)) => writeln!(out, "commonjs-default\t{name}"),
            None => Ok(()),
        };
        if import_resolver::has_esm_default_statement(text) {
            out.push_str("export-default\n");
        }
    }
    let facts = SourceFacts::new(Arc::from(text));
    match crate::name_matcher::read_module_exports(&facts) {
        None => out.push_str("no-module\n"),
        Some(names) => {
            let mut names: Vec<String> = names.into_iter().collect();
            names.sort_unstable();
            for name in names {
                let _ = writeln!(out, "exports\t{name}");
            }
        }
    }
    if crate::name_matcher::is_sealed_by_text(&facts) {
        out.push_str("sealed\n");
    }
    let svelte = file_path.ends_with(".svelte");
    if svelte || file_path.ends_with(".vue") {
        for block in crate::sfc_scripts::read_script_blocks(&facts, svelte) {
            let _ = writeln!(
                out,
                "script\t{}\t{}\t{}",
                block.start, block.end, block.exported
            );
        }
    }
    let mut uses = Vec::new();
    let (declared, whole) =
        declaration_facts(file_path, language, &facts, &re_exports, nodes, &mut uses);
    let mut lines: Vec<&str> = Vec::new();
    let mut by_name: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for declaration in &declared {
        for line in &declaration.lines {
            lines.push(line);
        }
        for name in &declaration.names {
            by_name
                .entry(name)
                .or_default()
                .extend(declaration.lines.iter().map(String::as_str));
        }
    }
    lines.sort_unstable();
    let mut declarations = String::new();
    for line in &lines {
        declarations.push_str(line);
        declarations.push('\n');
    }
    if whole && !lines.is_empty() {
        out.push_str("whole\n");
    }
    let names = (!whole).then(|| {
        by_name
            .into_iter()
            .map(|(name, mut lines)| {
                lines.sort_unstable();
                (name.to_string(), hash_content(&lines.join("\n")))
            })
            .collect()
    });
    Canonical {
        module: out,
        declarations,
        sources,
        uses,
        names,
    }
}

fn forward(source: &str, sources: &mut Vec<String>) {
    if !sources.iter().any(|known| known == source) {
        sources.push(source.to_string());
    }
}

/// What resolution reads of one declaration, and the names it is reached by.
struct Declared {
    names: BTreeSet<String>,
    lines: Vec<String>,
}

/// What resolution reads of the declarations of `file_path` an import can
/// reach: no line numbers, no bodies, so editing a body or moving a
/// declaration keeps the digest. `true` when every declaration counts
/// ([`importable_declarations`]).
fn declaration_facts(
    file_path: &str,
    language: Language,
    facts: &SourceFacts,
    re_exports: &[ReExport],
    nodes: &[Node],
    uses: &mut Vec<String>,
) -> (Vec<Declared>, bool) {
    let (declarations, whole) = importable_declarations(file_path, facts, re_exports, nodes);
    if declarations.is_empty() {
        return (Vec::new(), whole);
    }
    let lines = import_resolver::source_lines(facts.source());
    let mappings = std::cell::OnceCell::new();
    let mut declared = Vec::new();
    // A name this file imports is followed through the import: record where
    // it goes, and its specifier.
    let mut through_import = |name: &str, out: &mut Vec<String>| {
        let mappings: &Vec<ImportMapping> = mappings
            .get_or_init(|| import_resolver::extract_import_mappings(facts.source(), language));
        for import in mappings.iter().filter(|import| import.local_name == name) {
            out.push(format!(
                "import\t{name}\t{}\t{}\t{}\t{}",
                import.source, import.exported_name, import.is_default, import.is_namespace
            ));
            forward(&import.source, uses);
        }
    };
    for (node, names) in declarations {
        let name = node.name.as_str();
        let mut out = Vec::new();
        let mut keep = |lines: Vec<String>| {
            if !lines.is_empty() {
                declared.push(Declared {
                    names: names.clone(),
                    lines,
                });
            }
        };
        if node.kind == NodeKind::Function {
            if let Some(returned) = node
                .signature
                .as_deref()
                .and_then(crate::awaited::annotated_return_type)
            {
                out.push(format!("returns\t{name}\t{returned}"));
                through_import(returned, &mut out);
            }
            keep(out);
            continue;
        }
        if let Some(target) = alias_target_name(node.signature.as_deref(), None)
            && target != node.name
        {
            out.push(format!("alias\t{name}\t{target}"));
            through_import(&target, &mut out);
        }
        let Some(slice) = import_resolver::declaration_slice(&lines, node) else {
            keep(out);
            continue;
        };
        if might_declare_type(&slice, name) {
            let types: Vec<String> =
                import_resolver::declared_value_types(node.language, name, &slice).collect();
            if !types.is_empty() {
                out.push(format!("types\t{name}\t{}", types.join("\t")));
            }
        }
        if is_object_literal_language(node.language) && slice.contains('{') {
            // A binding of this file needs no line: the edge to it points
            // into this file.
            for (key, binding) in crate::object_literal::literal_properties(facts, node) {
                out.push(format!("key\t{name}\t{key}"));
                if let Some(binding) = binding {
                    let before = out.len();
                    through_import(&binding, &mut out);
                    if out.len() > before {
                        out.push(format!("binds\t{name}\t{key}\t{binding}"));
                    }
                }
            }
        }
        keep(out);
    }
    (declared, whole)
}

/// The values and functions of `file_path` another file's import can reach,
/// by the lookup import resolution itself does. A file that is no ES module
/// (neither imports nor exports), or assigns CommonJS exports, can hand out
/// any of them in ways the lookup does not read: all of them count.
fn importable_declarations<'n>(
    file_path: &str,
    facts: &SourceFacts,
    re_exports: &[ReExport],
    nodes: &'n [Node],
) -> (Vec<(&'n Node, BTreeSet<String>)>, bool) {
    // The store's order, and only what extraction itself yields: a framework
    // adds components and signature-less hooks later, which a bootstrap would
    // read back and an index would not.
    let mut own: Vec<&Node> = nodes
        .iter()
        .filter(|node| {
            node.file_path == file_path
                && match node.kind {
                    NodeKind::Constant | NodeKind::Variable | NodeKind::Class => true,
                    NodeKind::Function => node.signature.is_some(),
                    _ => false,
                }
        })
        .collect();
    own.sort_by_key(|node| node.start_line);
    let holds_facts = |node: &&Node| node.kind != NodeKind::Class;
    let own_name = |node: &&'n Node| (*node, BTreeSet::from([node.name.clone()]));
    let es_module = own.iter().any(|node| node.is_exported)
        || facts.with_ts_blanked(|code| {
            js_import_marker().is_match(code) || js_export_marker().is_match(code)
        });
    if !es_module || cjs_export_marker().is_match(facts.source()) {
        let every = own.iter().copied().filter(holds_facts);
        return (every.map(|node| own_name(&node)).collect(), true);
    }

    let mut names: BTreeSet<&str> = own.iter().copied().map(|node| node.name.as_str()).collect();
    names.extend(re_exports.iter().filter_map(|re_export| match re_export {
        ReExport::LocalAlias { exported_name, .. } => Some(exported_name.as_str()),
        _ => None,
    }));
    names.insert("default");
    let text: Arc<str> = Arc::from(facts.source());
    let text = || Some(Arc::clone(&text));
    // Each reached declaration, with the names that reach it.
    let mut reached: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    // ponytail: one lookup per name, each walking the file's declarations;
    // index by name if a generated module with thousands of them shows up.
    for name in names {
        for is_default in [false, true] {
            if is_default && name != "default" {
                continue;
            }
            let want = Want {
                is_default,
                is_namespace: false,
                exported_name: name.to_string(),
                member_name: None,
            };
            if let InFile::Hit(node) = import_resolver::exported_in_file(
                file_path,
                &want,
                Language::TypeScript,
                0,
                &own,
                re_exports,
                &text,
            ) {
                reached
                    .entry(node.id.clone())
                    .or_default()
                    .insert(want.exported_name.clone());
            }
        }
    }
    let reached = own
        .into_iter()
        .filter(holds_facts)
        .filter_map(|node| {
            let mut names = reached.remove(&node.id)?;
            names.insert(node.name.clone());
            Some((node, names))
        })
        .collect();
    (reached, false)
}

/// Whether `text` holds any of `names` other than `default`, anywhere: as a
/// substring, not a token. A superset on purpose: a name in a comment or a
/// string only costs re-resolving one file, while `ns["X"]` and every other
/// spelling that reaches a declaration still has its characters.
pub fn mentions(text: &str, names: &BTreeSet<String>) -> bool {
    names
        .iter()
        .any(|name| name != "default" && text.contains(name.as_str()))
}

/// Whether the file of `text` can read a module's `default` export, which it
/// does under a name of its own: a default or namespace import, or a
/// `require` or dynamic `import(`.
pub fn may_take_default(text: &str, language: Language) -> bool {
    text.contains("require(")
        || text.contains("import(")
        || import_resolver::extract_import_mappings(text, language)
            .iter()
            .any(|import| {
                import.is_default || import.is_namespace || import.exported_name == "default"
            })
}

/// `names` with what `re_exports` renames them to on the way through.
pub fn renamed(re_exports: &[ReExport], names: &BTreeSet<String>) -> BTreeSet<String> {
    let mut out = names.clone();
    for re_export in re_exports {
        let (exported, original) = match re_export {
            ReExport::Named {
                exported_name,
                original_name,
                ..
            }
            | ReExport::LocalAlias {
                exported_name,
                original_name,
            }
            | ReExport::CommonJsAlias {
                exported_name,
                original_name,
            } => (exported_name, original_name),
            ReExport::Wildcard { .. } | ReExport::Namespace { .. } => continue,
        };
        if names.contains(original) {
            out.insert(exported.clone());
        }
    }
    out
}

/// The names under which `file_path` hands on a value made from one of
/// `names`: those of each importable value whose declaration holds one, and
/// of each function whose signature does, repeated until no declaration is
/// added. Resolution follows no declaration into another's today; this keeps
/// the search right if it comes to.
pub fn derived_names(
    file_path: &str,
    text: &str,
    nodes: &[Node],
    names: &BTreeSet<String>,
) -> BTreeSet<String> {
    let facts = SourceFacts::new(Arc::from(text));
    let re_exports = import_resolver::extract_re_exports(text, Language::TypeScript);
    let (declarations, _) = importable_declarations(file_path, &facts, &re_exports, nodes);
    let lines = import_resolver::source_lines(text);
    let mut search = names.clone();
    let mut derived = BTreeSet::new();
    loop {
        let before = derived.len();
        for (node, reached_by) in &declarations {
            let written = if node.kind == NodeKind::Function {
                node.signature.clone()
            } else {
                // The initializer and annotation, without the declared name.
                import_resolver::declaration_slice(&lines, node)
                    .map(|slice| slice.replacen(node.name.as_str(), "", 1))
            };
            if written.is_some_and(|written| mentions(&written, &search)) {
                derived.extend(reached_by.iter().cloned());
                search.extend(reached_by.iter().cloned());
            }
        }
        if derived.len() == before {
            return derived;
        }
    }
}

/// Whether `slice` writes `name` where a receiver-type pattern can match it:
/// followed by `:` and a capital, or by `= new`. Never false where a pattern
/// matches; it spares compiling two regexes for every other value.
fn might_declare_type(slice: &str, name: &str) -> bool {
    let Some(first) = name.chars().next() else {
        return false;
    };
    let mut from = 0;
    // Occurrences can overlap, which `match_indices` would skip.
    while let Some(found) = slice[from..].find(name) {
        let at = from + found;
        let rest = slice[at + name.len()..].trim_start();
        if rest.strip_prefix(':').is_some_and(|rest| {
            rest.trim_start()
                .starts_with(|c: char| c.is_ascii_uppercase())
        }) || rest
            .strip_prefix('=')
            .is_some_and(|rest| rest.trim_start().starts_with("new"))
        {
            return true;
        }
        from = at + first.len_utf8();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The surface of `text` with the nodes extraction gives it.
    fn surface(path: &str, language: Language, text: &str) -> Option<ModuleSurface> {
        let source = semgraph_core::source_file::SourceText::Text(text.to_string());
        let options = semgraph_extract::engine::ExtractOptions::default();
        let nodes = semgraph_extract::engine::extraction_of(path, &source, &options, |_| {}).nodes;
        module_surface(path, language, Some(text), &nodes)
    }

    fn digest(path: &str, text: &str) -> Option<String> {
        surface(path, Language::TypeScript, text).map(|surface| surface.digest)
    }

    #[test]
    fn a_module_exporting_at_its_declarations_has_the_default_surface() {
        assert_eq!(
            digest("src/a.ts", "export function f() {\n  return 1;\n}\n"),
            None
        );
        assert_eq!(
            digest(
                "src/a.ts",
                "import { x } from './x';\nexport const y = x + 1;\n// export * from './z';\n"
            ),
            None
        );
        assert_eq!(
            surface("src/main.py", Language::Python, "export * from './x'"),
            None
        );
    }

    #[test]
    fn comments_and_bodies_leave_the_digest_alone() {
        let before = "export * from './a';\nexport function f() {\n  return 1;\n}\n";
        let after = "// the barrel\nexport * from './a';\nexport function f() {\n  return 2;\n}\n";
        assert!(digest("src/i.ts", before).is_some());
        assert_eq!(digest("src/i.ts", before), digest("src/i.ts", after));
    }

    #[test]
    fn every_kind_of_fact_moves_the_digest() {
        let base = "import { q } from './q';\nexport { q };\nexport function f() {}\n";
        let variants = [
            "import { q } from './q';\nexport { q };\nexport function f() {}\nexport * from './a';\n",
            "import { q } from './q';\nexport { q };\nexport function f() {}\nexport * as ns from './a';\n",
            "import { q } from './q';\nexport { q };\nexport function f() {}\nexport { a as b } from './a';\n",
            "import { q } from './q';\nexport { q as r };\nexport function f() {}\n",
            "import { q } from './q';\nexport { q };\nexport function f() {}\nexport default q;\n",
            "import { q } from './q';\nexport function f() {}\n",
            "import { q } from './q';\nfunction f() {}\n",
            "function f() {}\n",
        ];
        let base_digest = digest("src/m.ts", base);
        assert!(base_digest.is_some());
        let mut seen = vec![base_digest.clone()];
        for variant in variants {
            let moved = digest("src/m.ts", variant);
            assert!(
                !seen.contains(&moved),
                "{variant:?} kept a digest: {moved:?}"
            );
            seen.push(moved);
        }
        let cjs = |text: &str| surface("src/c.js", Language::JavaScript, text);
        let forward_a = cjs("module.exports = require('./a');\n").expect("a forward");
        assert_eq!(forward_a.sources, ["./a"]);
        let forward_b = cjs("module.exports = require('./b');\n").expect("a forward");
        assert_ne!(forward_a.digest, forward_b.digest);
        assert_ne!(
            cjs("module.exports = parse;\n").map(|s| s.digest),
            cjs("module.exports = format;\n").map(|s| s.digest)
        );
    }

    #[test]
    fn sources_are_the_forwarded_specifiers_in_order() {
        let surface = surface(
            "src/index.ts",
            Language::TypeScript,
            "export * from './b';\nexport { x } from './a';\nexport * as ns from './b';\n",
        )
        .expect("a barrel");
        assert_eq!(surface.sources, ["./b", "./a"]);
    }

    #[test]
    fn a_component_script_block_moving_moves_the_digest() {
        let digest =
            |text: &str| surface("src/App.svelte", Language::Svelte, text).map(|s| s.digest);
        let instance = "<script>\n  export let a = 1;\n</script>\n";
        let module = "<script context=\"module\">\n  export let a = 1;\n</script>\n";
        assert_ne!(digest(instance), digest(module));
    }

    #[test]
    fn an_unread_file_has_a_surface_of_its_own() {
        let unread = module_surface("src/big.ts", Language::TypeScript, None, &[]).expect("unread");
        assert!(unread.sources.is_empty());
        assert_ne!(
            Some(unread.digest),
            digest("src/big.ts", "export * from './a';\n")
        );
    }

    #[test]
    fn a_row_round_trips_and_rejects_another_format() {
        let row = SurfaceRow {
            digest: "d".into(),
            module: "m".into(),
            sources: vec!["./a".into(), "pkg".into()],
            targets: vec!["src/a.js".into(), "src/a.ts".into()],
            uses: vec!["./b".into()],
            use_targets: vec!["src/b.ts".into()],
            names: Some(BTreeMap::from([("x".into(), "h".into())])),
        };
        assert_eq!(SurfaceRow::decode(&row.encode()), Some(row));
        // Format 1 aligned a nullable target with each source.
        assert_eq!(
            SurfaceRow::decode(r#"{"digest":"d","sources":["./a"],"targets":[null]}"#),
            None
        );
        assert_eq!(SurfaceRow::decode("not json"), None);
    }

    /// The digest of `text` as a TypeScript module.
    fn ts(text: &str) -> Option<String> {
        digest("src/m.ts", text)
    }

    #[test]
    fn what_resolution_reads_of_an_importable_declaration_moves_the_digest() {
        let imports = "import { A, B, f, g } from './x';\n";
        for (before, after) in [
            ("export const c = new A();", "export const c = new B();"),
            ("export const c: A = make();", "export const c: B = make();"),
            // The annotation is tried when the constructed type has no member.
            (
                "export const c: A = new Empty();",
                "export const c: B = new Empty();",
            ),
            (
                "export const api = { rename: f };",
                "export const api = { rename: g };",
            ),
            ("export const api = { f };", "export const api = { g };"),
            (
                "export const api = { rename: f };",
                "export const api = { rename: f, ...more };",
            ),
            ("export const api = {};", "export const api = { save: 1 };"),
            ("export const run: H = f;", "export const run: H = g;"),
            ("export let run = f as H;", "export let run = g as H;"),
            ("export const run: H =\n  f;", "export const run: H =\n  g;"),
            (
                "const run = f;\nexport default run;",
                "const run = g;\nexport default run;",
            ),
            (
                "const run = f;\nexport { run as default };",
                "const run = g;\nexport { run as default };",
            ),
            (
                "export async function make(): Promise<A> {}",
                "export async function make(): Promise<B> {}",
            ),
            (
                "async function make(): A {}\nexport { make as build };",
                "async function make(): B {}\nexport { make as build };",
            ),
        ] {
            assert_ne!(
                ts(&format!("{imports}{before}\n")),
                ts(&format!("{imports}{after}\n")),
                "{before:?} -> {after:?}"
            );
        }
    }

    #[test]
    fn an_imported_binding_records_its_import_and_is_a_source() {
        let text = "import { a as impl } from './users';\nexport const api = { rename: impl };\n";
        let found = surface("src/api.ts", Language::TypeScript, text).expect("facts");
        assert_eq!(found.uses, ["./users"]);
        assert!(found.sources.is_empty());
        assert_eq!(found.module, default_module_digest());
        for moved in [
            text.replace("'./users'", "'./users2'"),
            text.replace("a as impl", "b as impl"),
        ] {
            assert_ne!(ts(&moved), ts(text), "{moved}");
        }
    }

    #[test]
    fn bodies_lines_and_unimported_declarations_leave_the_digest_alone() {
        for (before, after) in [
            (
                "export const Foo = (a: Props) => {\n  return a.one;\n};\n",
                "export const Foo = (a: Props) => {\n  return a.two;\n};\n",
            ),
            (
                "export const c = new A();\nexport const api = { save: local };\n",
                "\n\nexport const c = new A({ retries: 2 });\nexport const api = { save: other };\n",
            ),
            // A module that imports and exports nothing hands out nothing.
            (
                "import { a } from './x';\nconst api = { a };\n",
                "import { a } from './x';\nconst api = { a, b: 2 };\n",
            ),
            // Private: no import reaches it.
            (
                "const styles = { a: 1 };\nexport function f() {}\n",
                "const styles = { a: 1, b: 2 };\nexport function f() {}\n",
            ),
            (
                "const theme = new A();\nexport { theme };\n",
                "const theme = new B();\nexport { theme };\n",
            ),
        ] {
            assert_eq!(ts(before), ts(after), "{before:?} -> {after:?}");
        }
    }

    #[test]
    fn a_file_that_is_no_es_module_or_assigns_commonjs_exports_hands_out_everything() {
        for (before, after) in [
            ("const api = { a: 1 };\n", "const api = { a: 1, b: 2 };\n"),
            (
                "const api = { a: 1 };\nmodule.exports = build(api);\n",
                "const api = { a: 1, b: 2 };\nmodule.exports = build(api);\n",
            ),
        ] {
            assert_ne!(
                digest("src/m.js", before),
                digest("src/m.js", after),
                "{before:?}"
            );
        }
    }

    #[test]
    fn the_cheap_filter_never_refuses_what_a_receiver_pattern_matches() {
        let slices = [
            "const client = new Api()",
            "const client=new Api()",
            "const client\n  =\n  new\n  Api()",
            "const client: Api = make()",
            "const client\u{a0}:\u{2028}Api",
            "const client: api = make()",
            "const client = newish",
            "const client = make()",
            "const clientB = new Api()",
            "const client = clientclient: Api",
            "const my$client = new Api()",
            "const $client = new Api()",
            "const client$ = new Api()",
            "{ client : Api }",
            "client == new Api()",
            "a.client.client = new Api()",
        ];
        let names = ["client", "clientB", "my$client", "$client", "client$", "aa"];
        let overlapping = ["aaa: Api", "aaaa = new Api()"];
        for slice in slices.into_iter().chain(overlapping) {
            for name in names {
                let matched = crate::name_matcher::local_receiver_type_patterns(
                    Language::TypeScript,
                    &crate::name_matcher::regex_escape(name),
                )
                .iter()
                .any(|(pattern, _)| pattern.is_match(slice));
                assert!(
                    !matched || might_declare_type(slice, name),
                    "{name:?} in {slice:?}"
                );
            }
        }
        assert!(might_declare_type("const client\n=\nnew Api()", "client"));
        assert!(might_declare_type("const my$client: Api", "my$client"));
        assert!(!might_declare_type("const client = make()", "client"));
        assert!(!might_declare_type("const clientB = new Api()", "client"));
    }

    fn names(text: &str) -> BTreeMap<String, String> {
        surface("src/m.ts", Language::TypeScript, text)
            .expect("facts")
            .names
            .expect("an ES module is narrowable")
    }

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn only_the_names_whose_declaration_moved_change_their_digest() {
        let before = "export const a = { x: 1 };\nexport const b = new B();\nconst c = new C();\nexport default c;\nexport { c as other };\n";
        let after = before.replace("{ x: 1 }", "{ x: 1, y: 2 }");
        let (before, after) = (names(before), names(&after));
        assert_ne!(before["a"], after["a"]);
        assert_eq!(before["b"], after["b"]);
        // A declaration is reached by its own name and each it is exported as.
        assert_eq!(
            before.keys().map(String::as_str).collect::<Vec<_>>(),
            ["a", "b", "c", "default"]
        );
        // No name tells who reads a CommonJS module's declarations.
        let cjs = surface(
            "src/c.js",
            Language::JavaScript,
            "const a = { x: 1 };\nmodule.exports = a;\n",
        )
        .expect("facts");
        assert_eq!(cjs.names, None);
    }

    #[test]
    fn a_mention_is_any_substring_but_default() {
        let wanted = set(&["api", "default"]);
        for text in [
            "ns[\"api\"]",
            "// the api",
            "apiClient.x()",
            "import { api as y }",
        ] {
            assert!(mentions(text, &wanted), "{text}");
        }
        assert!(!mentions("export default other;", &wanted));
        for text in [
            "import x from './a';",
            "import * as ns from './a';",
            "import { default as x } from './a';",
            "const x = require('./a');",
            "const x = await import('./a');",
        ] {
            assert!(may_take_default(text, Language::TypeScript), "{text}");
        }
        assert!(!may_take_default(
            "import { x } from './a';\nswitch (x) { default: break; }\n",
            Language::TypeScript
        ));
    }

    #[test]
    fn a_value_made_from_a_moved_name_is_searched_for_too() {
        let text = "import { api, make } from './a';\nexport const one = api;\nexport const two = { sub: one };\nexport const three = new two.Thing();\nexport const four = make();\nexport function five(): Promise<api> {}\nexport function six() { return api; }\nexport const apiary = 1;\n";
        let source = semgraph_core::source_file::SourceText::Text(text.to_string());
        let nodes = semgraph_extract::engine::extraction_of(
            "src/m.ts",
            &source,
            &semgraph_extract::engine::ExtractOptions::default(),
            |_| {},
        )
        .nodes;
        assert_eq!(
            derived_names("src/m.ts", text, &nodes, &set(&["api"])),
            // `five`, the first exported function, is also the default guess.
            set(&["one", "two", "three", "five", "default"])
        );
        assert_eq!(
            derived_names("src/m.ts", text, &nodes, &set(&["make"])),
            set(&["four"])
        );
    }

    #[test]
    fn names_are_carried_through_a_renaming_re_export() {
        let re_exports = import_resolver::extract_re_exports(
            "export { api as svc, other as o } from './a';\nexport { default as def } from './b';\n",
            Language::TypeScript,
        );
        assert_eq!(
            renamed(&re_exports, &set(&["api", "default"])),
            set(&["api", "default", "svc", "def"])
        );
    }
}
