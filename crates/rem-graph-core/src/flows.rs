//! The project's flows: business flows declared once, one JSON file each,
//! naming the symbols and files that take part and the role of each.
//!
//! Nothing here is stored in the index: the files are read on every call, so
//! an edit needs no sync. A step is kept by name, kind and file, never by line
//! or node ID, and is looked up when it is read.

mod filter;
pub use filter::{
    FLOW_QUERY_MAX_BYTES, MULTI_WORD_PHRASE_MIN_WORDS, ScoredFlow, active_filter_query,
    is_clear_top_flow,
};

use crate::config::FlowsConfig;
use crate::terms::{SaveError, contained_metadata, read_regular, revision, words, write_atomic};
use crate::types::NodeKind;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The directory's name in the index directory, unless `[flows] dir` or
/// `--dir` says otherwise.
pub const DIR_NAME: &str = "flows";

/// The roles flows share, so that two flows can be compared step by step.
/// Another role is accepted with a warning.
pub const ROLES: [&str; 9] = [
    "entry", "guard", "logic", "storage", "event", "job", "ui", "config", "test",
];

/// Pre-tokenized word sequences for [`Flow::phrases`]: `exact` is populated
/// once during parse/construction (reusing the mandatory phrase validation
/// pass), while `folded` is computed lazily on first diacritic-insensitive
/// [`Flows::asked_about`] call and shares `exact` with zero extra allocations
/// whenever every phrase is ASCII. Excluded from serde and equality so [`Flow`]
/// serialization and equality reflect only the declared JSON fields.
#[derive(Debug, Clone, Default)]
struct PreTokenizedPhrases {
    exact: Vec<Vec<String>>,
    /// `None` inside [`OnceLock`] means every phrase is ASCII so `exact` is
    /// already identically folded (`0` extra allocations).
    folded: OnceLock<Option<Vec<Vec<String>>>>,
}

impl PartialEq for PreTokenizedPhrases {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for PreTokenizedPhrases {}

impl PreTokenizedPhrases {
    fn from_phrases(phrases: &[String]) -> Self {
        let exact = phrases.iter().map(|p| words(p, false)).collect();
        Self {
            exact,
            folded: OnceLock::new(),
        }
    }

    fn from_exact(exact: Vec<Vec<String>>) -> Self {
        Self {
            exact,
            folded: OnceLock::new(),
        }
    }

    fn get(&self, phrases: &[String], ignore_diacritics: bool) -> &[Vec<String>] {
        if !ignore_diacritics {
            debug_assert_eq!(self.exact.len(), phrases.len());
            return self.exact.as_slice();
        }
        let folded = self.folded.get_or_init(|| {
            if phrases.iter().all(|p| p.is_ascii()) {
                None
            } else {
                Some(
                    phrases
                        .iter()
                        .zip(&self.exact)
                        .map(|(phrase, exact_words)| {
                            if phrase.is_ascii() {
                                exact_words.clone()
                            } else {
                                words(phrase, true)
                            }
                        })
                        .collect(),
                )
            }
        });
        let cached = folded.as_deref().unwrap_or(self.exact.as_slice());
        debug_assert_eq!(cached.len(), phrases.len());
        cached
    }
}

/// Maximum directory entries inspected by [`Flows::has_declared`] before
/// failing closed to `false`. Bounds handshake latency on polluted directories.
const HAS_DECLARED_MAX_DIR_ENTRIES: usize = 1_024;

/// Maximum candidate `*.json` files opened and parsed by [`Flows::has_declared`]
/// before failing closed to `false`. Bounds synchronous I/O and CPU on
/// directories containing many invalid JSON files.
const HAS_DECLARED_MAX_PROBES: usize = 64;

/// Wire representation for deserializing [`Flow`] with strict unknown-field
/// rejection before constructing the synchronized pre-tokenized cache.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FlowWire {
    id: String,
    title: String,
    description: String,
    #[serde(default)]
    phrases: Vec<String>,
    #[serde(default)]
    related: Vec<String>,
    steps: Vec<Step>,
}

impl From<FlowWire> for Flow {
    fn from(wire: FlowWire) -> Self {
        Self::new(
            wire.id,
            wire.title,
            wire.description,
            wire.phrases,
            wire.related,
            wire.steps,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "FlowWire")]
pub struct Flow {
    /// The stable name, also the file's name.
    pub id: String,
    pub title: String,
    pub description: String,
    /// Business wording that makes a question suggest this flow. Kept private
    /// so every mutation updates `phrase_tokens` atomically.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    phrases: Vec<String>,
    /// Variant and sibling flows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub related: Vec<String>,
    /// What takes part, in the order it runs.
    pub steps: Vec<Step>,
    /// Pre-tokenized `(exact, folded)` words for `phrases`.
    #[serde(skip)]
    phrase_tokens: PreTokenizedPhrases,
}

impl Flow {
    /// Construct a [`Flow`] and pre-tokenize its `phrases` in both exact and
    /// diacritic-folded forms.
    pub fn new(
        id: String,
        title: String,
        description: String,
        phrases: Vec<String>,
        related: Vec<String>,
        steps: Vec<Step>,
    ) -> Self {
        let phrase_tokens = PreTokenizedPhrases::from_phrases(&phrases);
        Self {
            id,
            title,
            description,
            phrases,
            related,
            steps,
            phrase_tokens,
        }
    }

    /// Business wording that makes a question suggest this flow.
    pub fn phrases(&self) -> &[String] {
        &self.phrases
    }

    /// Replace `phrases` and refresh the pre-tokenized cache.
    pub fn set_phrases(&mut self, phrases: Vec<String>) {
        self.phrase_tokens = PreTokenizedPhrases::from_phrases(&phrases);
        self.phrases = phrases;
    }

    /// Pre-tokenized phrase words (guaranteed in sync with `self.phrases`).
    fn pretokenized(&self, ignore_diacritics: bool) -> &[Vec<String>] {
        self.phrase_tokens.get(&self.phrases, ignore_diacritics)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub role: String,
    /// As the index defines it, bare or qualified. Absent: the step is `file`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// Project-relative; tells apart same-named symbols.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Tells apart same-named symbols of different kinds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<NodeKind>,
    /// How the step is reached when the graph sees no call.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A flow a question names, by the longest of its phrases the question holds.
#[derive(Debug, Clone, Copy)]
pub struct Asked<'a> {
    pub flow: &'a Flow,
    pub phrase: &'a str,
    /// How many words the phrase has.
    pub words: usize,
}

impl Asked<'_> {
    /// `matches` must be the complete `asked_about` result for the same folding mode.
    /// Any phrase contained in this hit also occurs in the original question.
    pub fn uniquely_names_flow(&self, matches: &[Asked<'_>], ignore_diacritics: bool) -> bool {
        let tokens = words(self.phrase, ignore_diacritics);
        !matches.iter().any(|other| {
            other.words >= MULTI_WORD_PHRASE_MIN_WORDS
                && !std::ptr::eq(other.flow, self.flow)
                && other
                    .flow
                    .pretokenized(ignore_diacritics)
                    .iter()
                    .any(|phrase| {
                        phrase.len() >= MULTI_WORD_PHRASE_MIN_WORDS
                            && tokens.windows(phrase.len()).any(|window| window == phrase)
                    })
        })
    }
}

/// A declaration left out because it cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub file: String,
    pub message: String,
}

/// The declarations of one project.
#[derive(Debug, Default)]
pub struct Flows {
    /// The directory read.
    pub dir: PathBuf,
    /// Sorted by id.
    pub flows: Vec<Flow>,
    pub problems: Vec<Problem>,
    /// What applies all the same but deserves a look, one line each.
    pub warnings: Vec<String>,
    /// Of each flow's file as read, by id ([`Flows::save`] checks it).
    pub revisions: std::collections::BTreeMap<String, String>,
}

/// What a save may replace.
#[derive(Debug, Clone, Copy)]
pub enum Base<'a> {
    /// Nothing: the id must be new.
    Create,
    /// The file as read, by its revision.
    Replace(&'a str),
    /// Whatever is there.
    Force,
}

impl Flows {
    /// Check `json` and save it as `<id>.json` in `dir` (see [`directory`]),
    /// renamed into place. Returns the flow and the file's new revision. The
    /// text is written as given.
    pub fn save(dir: &Path, json: &str, base: Base<'_>) -> Result<(Flow, String), SaveError> {
        let flow = declaration(json).map_err(SaveError::Invalid)?;
        let name = format!("{}.json", flow.id);
        let target = dir.join(&name);
        match base {
            Base::Create if target.symlink_metadata().is_ok() => {
                return Err(SaveError::Exists(target));
            }
            Base::Replace(base) => {
                let current = read_regular(&target).map_err(SaveError::Io)?;
                if current.as_deref().map(revision).as_deref() != Some(base) {
                    return Err(SaveError::Changed(name));
                }
            }
            _ => {}
        }
        write_atomic(dir, &name, json).map_err(SaveError::Io)?;
        Ok((flow, revision(json)))
    }

    /// Remove `<id>.json` from `dir`, if it is still `base`.
    pub fn remove(dir: &Path, id: &str, base: &str) -> Result<(), SaveError> {
        if !is_id(id) {
            return Err(SaveError::Invalid(anyhow::anyhow!(
                "{id:?} is not a flow id"
            )));
        }
        let name = format!("{id}.json");
        let target = dir.join(&name);
        let current = read_regular(&target).map_err(SaveError::Io)?;
        if current.as_deref().map(revision).as_deref() != Some(base) {
            return Err(SaveError::Changed(name));
        }
        std::fs::remove_file(&target)
            .map_err(|e| SaveError::Io(anyhow::Error::new(e).context(format!("remove {name}"))))
    }

    /// Read every `*.json` of the flows directory. `section` is `[flows]` as
    /// written; `dir` overrides it, for a machine with no `config.toml`. A
    /// bad declaration is reported in [`Flows::problems`] and the rest load.
    pub fn load(
        section: Option<&toml::Value>,
        project_root: &Path,
        index_dir: &Path,
        dir: Option<&Path>,
    ) -> Result<Self> {
        let config = config(section)?;
        let named = dir.or(config.dir.as_deref());
        Self::read_directory(
            &config,
            project_root,
            index_dir,
            named,
            named.is_some(),
            None,
        )
    }

    /// Discover declarations without requiring a configured directory to exist.
    /// Invalid paths and failures reading an existing directory remain errors.
    pub fn load_optional(
        section: Option<&toml::Value>,
        project_root: &Path,
        index_dir: &Path,
    ) -> Result<Self> {
        Self::load_for_lookup(section, project_root, index_dir, None)
    }

    /// With an exact ID, return only that declaration on success. On a miss,
    /// return the full catalog and diagnostics, as for an unfiltered request.
    pub fn load_for_lookup(
        section: Option<&toml::Value>,
        project_root: &Path,
        index_dir: &Path,
        id: Option<&str>,
    ) -> Result<Self> {
        let config = config(section)?;
        Self::read_directory(
            &config,
            project_root,
            index_dir,
            config.dir.as_deref(),
            false,
            id,
        )
    }

    fn read_directory(
        config: &FlowsConfig,
        root: &Path,
        index: &Path,
        named: Option<&Path>,
        required: bool,
        id: Option<&str>,
    ) -> Result<Self> {
        let (path, metadata) = resolve_directory(root, index, named)?;
        let mut out = Self {
            warnings: config
                .unknown
                .keys()
                .map(|key| format!("[flows] {key} is not read by this version; ignored"))
                .collect(),
            ..Self::default()
        };
        match metadata {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => bail!("{} is not a directory", path.display()),
            Err(e) if e.kind() == ErrorKind::NotFound && !required => {
                // The default directory may be absent. A configured one is
                // more likely misspelled, so say which.
                if let Some(dir) = named {
                    out.warnings
                        .push(format!("[flows] dir {} does not exist", dir.display()));
                }
                out.dir = path;
                return Ok(out);
            }
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        }
        out.dir = path;
        let mut names = Vec::new();
        let mut target = None;
        for entry in
            std::fs::read_dir(&out.dir).with_context(|| format!("reading {}", out.dir.display()))?
        {
            let name = entry?.file_name();
            if let Some(stem) = name.to_string_lossy().strip_suffix(".json") {
                if Some(stem) == id && name.to_str().is_some() {
                    target = Some(name);
                } else {
                    names.push(name);
                }
            }
        }
        // Use only actual entries, never join user input to a filesystem path.
        if let Some(name) = target {
            out.read_entry(name);
            if !out.flows.is_empty() {
                return Ok(out);
            }
        }
        for name in names {
            out.read_entry(name);
        }
        out.problems.sort_unstable_by(|a, b| a.file.cmp(&b.file));
        out.flows.sort_by(|a, b| a.id.cmp(&b.id));
        out.warn();
        Ok(out)
    }

    fn read_entry(&mut self, name: std::ffi::OsString) {
        match read_flow(&self.dir.join(&name)) {
            Ok((flow, rev)) => {
                self.revisions.insert(flow.id.clone(), rev);
                self.flows.push(flow);
            }
            Err(error) => self.problems.push(Problem {
                file: name.to_string_lossy().into_owned(),
                message: format!("{error:#}"),
            }),
        }
    }

    /// Short-circuit existence check: whether the project declares at least
    /// one valid flow file (`*.json`). Does zero SQLite I/O and stops at the
    /// first valid declaration (`O(1)` fast path: a single `lstat` returns
    /// `false` when the flows directory does not exist). Bounded to at most
    /// [`HAS_DECLARED_MAX_DIR_ENTRIES`] directory entries and
    /// [`HAS_DECLARED_MAX_PROBES`] candidate JSON probes; fails closed to
    /// `false` on invalid config, uncontained paths, symlinks, I/O errors, or
    /// exceeded bounds.
    pub fn has_declared(
        section: Option<&toml::Value>,
        project_root: &Path,
        index_dir: &Path,
    ) -> bool {
        let Ok(config) = config(section) else {
            return false;
        };
        let Ok((path, Ok(meta))) =
            resolve_directory(project_root, index_dir, config.dir.as_deref())
        else {
            return false;
        };
        meta.is_dir()
            && has_declared_in_dir(&path, HAS_DECLARED_MAX_DIR_ENTRIES, HAS_DECLARED_MAX_PROBES).0
    }

    pub fn get(&self, id: &str) -> Option<&Flow> {
        let i = self.flows.partition_point(|flow| flow.id.as_str() < id);
        self.flows.get(i).filter(|flow| flow.id == id).or_else(|| {
            // Hand-built catalogs may not follow the loader's sort order.
            self.flows.iter().find(|flow| flow.id == id)
        })
    }

    /// The flows whose phrases `question` contains as whole, adjacent words,
    /// each with the longest such phrase; longest first, then by id. Unlike
    /// terms, one flow's phrase never hides another's.
    pub fn asked_about(&self, question: &str, ignore_diacritics: bool) -> Vec<Asked<'_>> {
        let asked = words(question, ignore_diacritics);
        if asked.is_empty() {
            return Vec::new();
        }
        let mut found: Vec<Asked<'_>> = self
            .flows
            .iter()
            .filter_map(|flow| {
                let pre = flow.pretokenized(ignore_diacritics);
                let mut best: Option<Asked<'_>> = None;
                for (phrase, wanted) in flow.phrases.iter().zip(pre) {
                    let wlen = wanted.len();
                    // Early-skip empty phrases, phrases longer than the
                    // question, and phrases strictly shorter than a match we
                    // already have (keeping `>=` preserves last-wins tie-break).
                    if wlen == 0
                        || wlen > asked.len()
                        || best.is_some_and(|matched| wlen < matched.words)
                    {
                        continue;
                    }
                    if asked.windows(wlen).any(|window| window == wanted) {
                        best = Some(Asked {
                            flow,
                            phrase,
                            words: wlen,
                        });
                    }
                }
                best
            })
            .collect();
        found.sort_by_key(|asked| (std::cmp::Reverse(asked.words), &asked.flow.id));
        found
    }

    fn warn(&mut self) {
        for flow in &self.flows {
            for step in &flow.steps {
                if !ROLES.contains(&step.role.as_str()) {
                    self.warnings.push(format!(
                        "{}: role {:?} is not one of {}",
                        flow.id,
                        step.role,
                        ROLES.join(", ")
                    ));
                }
            }
            for related in &flow.related {
                if !self.revisions.contains_key(related) {
                    self.warnings
                        .push(format!("{}: related flow {related:?} not found", flow.id));
                }
            }
        }
    }
}

fn config(section: Option<&toml::Value>) -> Result<FlowsConfig> {
    match section {
        Some(value) => value.clone().try_into().context("reading [flows]"),
        None => Ok(FlowsConfig::default()),
    }
}

/// Where this project's declarations are, whether or not it exists yet.
pub fn directory(
    section: Option<&toml::Value>,
    project_root: &Path,
    index_dir: &Path,
    dir: Option<&Path>,
) -> Result<PathBuf> {
    let (path, _) = resolve_directory(
        project_root,
        index_dir,
        dir.or(config(section)?.dir.as_deref()),
    )?;
    Ok(path)
}

fn resolve_directory(
    project_root: &Path,
    index_dir: &Path,
    dir: Option<&Path>,
) -> Result<(PathBuf, std::io::Result<std::fs::Metadata>)> {
    match dir {
        Some(dir) => contained_metadata(project_root, dir, "the flows directory"),
        None => {
            let path = index_dir.join(DIR_NAME);
            let metadata = path.symlink_metadata();
            Ok((path, metadata))
        }
    }
}

/// Bounded directory probe shared by [`Flows::has_declared`] and unit tests.
/// Returns `(found_valid_flow, json_files_probed)`.
fn has_declared_in_dir(path: &Path, max_entries: usize, max_probes: usize) -> (bool, usize) {
    let Ok(entries) = std::fs::read_dir(path) else {
        return (false, 0);
    };
    let mut probes = 0usize;
    for entry in entries.take(max_entries).flatten() {
        let file_name = entry.file_name();
        let Some(stem) = flow_file_stem(&file_name) else {
            continue;
        };
        // `DirEntry::file_type()` never follows symlinks; skip dirs and
        // symlinks before touching the file. `read_regular` still performs
        // the authoritative TOCTOU-safe metadata check when opening.
        if entry.file_type().is_ok_and(|ft| !ft.is_file()) {
            continue;
        }
        if probes >= max_probes {
            return (false, probes);
        }
        probes += 1;
        if is_valid_flow_file(&entry.path(), stem) {
            return (true, probes);
        }
    }
    (false, probes)
}

/// Extract a valid flow stem from a `<id>.json` directory entry name with zero
/// filesystem I/O (rejecting non-UTF8 names, dotfiles, and invalid flow IDs).
fn flow_file_stem(file_name: &std::ffi::OsStr) -> Option<&str> {
    file_name
        .to_str()
        .and_then(|name| name.strip_suffix(".json"))
        .filter(|stem| is_id(stem))
}

/// Whether `id` can name a flow, and so its file.
fn is_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('.')
        && id
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn read_flow(path: &Path) -> Result<(Flow, String)> {
    let Some(json) = read_regular(path)? else {
        bail!("removed while being read");
    };
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    Ok((parse(&json, stem)?, revision(&json)))
}

/// Lightweight validation for [`Flows::has_declared`]: validates the exact same
/// schema and file-stem rules as [`read_flow`] without computing SHA-256
/// `revision` or building dual `(exact, folded)` pre-tokenized caches.
fn is_valid_flow_file(path: &Path, stem: &str) -> bool {
    let Ok(Some(json)) = read_regular(path) else {
        return false;
    };
    let Ok(wire) = serde_json::from_str::<FlowWire>(json.strip_prefix('\u{feff}').unwrap_or(&json))
    else {
        return false;
    };
    if wire.id != stem || validate_wire(&wire).is_err() {
        return false;
    }
    wire.phrases.iter().all(|p| !words(p, false).is_empty())
}

fn validate_wire(wire: &FlowWire) -> Result<()> {
    if !is_id(&wire.id) {
        bail!(
            "id {:?} may hold letters, digits, `-`, `_` and `.` only",
            wire.id
        );
    }
    if wire.title.trim().is_empty() {
        bail!("title is empty");
    }
    if wire.steps.is_empty() {
        bail!("steps is empty");
    }
    for (number, step) in (1..).zip(&wire.steps) {
        let blank = |value: &Option<String>| value.as_deref().is_some_and(|v| v.trim().is_empty());
        if step.role.trim().is_empty() {
            bail!("step {number} has an empty role");
        }
        if blank(&step.symbol) || blank(&step.file) {
            bail!("step {number} has an empty symbol or file");
        }
        if step.symbol.is_none() && step.file.is_none() {
            bail!("step {number} needs a symbol or a file");
        }
    }
    Ok(())
}

/// One declaration, as read from `<id>.json`.
pub fn parse(json: &str, id: &str) -> Result<Flow> {
    let flow = declaration(json)?;
    if flow.id != id {
        bail!("id {:?} differs from the file name {id:?}", flow.id);
    }
    Ok(flow)
}

/// One declaration, wherever it comes from.
pub fn declaration(json: &str) -> Result<Flow> {
    let wire: FlowWire = serde_json::from_str(json.strip_prefix('\u{feff}').unwrap_or(json))?;
    validate_wire(&wire)?;
    let mut exact = Vec::with_capacity(wire.phrases.len());
    for phrase in &wire.phrases {
        let w_exact = words(phrase, false);
        if w_exact.is_empty() {
            bail!("phrase {phrase:?} has no word");
        }
        exact.push(w_exact);
    }
    Ok(Flow {
        id: wire.id,
        title: wire.title,
        description: wire.description,
        phrases: wire.phrases,
        related: wire.related,
        steps: wire.steps,
        phrase_tokens: PreTokenizedPhrases::from_exact(exact),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENROLL: &str = r#"{
        "id": "enroll", "title": "Enroll", "description": "A student enrolls.",
        "phrases": ["ghi danh"], "related": ["group"],
        "steps": [
            {"role": "entry", "symbol": "Controller.create", "kind": "method"},
            {"role": "mailer", "file": "src/mail.ts", "via": "queue"}
        ]
    }"#;

    #[test]
    fn a_declaration_is_checked_strictly() {
        let flow = parse(ENROLL, "enroll").unwrap();
        assert_eq!(flow.steps[0].kind, Some(NodeKind::Method));
        assert!(parse(ENROLL, "other").is_err(), "id differs from the file");
        for id in ["../escape", "a/b", ".hidden", ""] {
            let json = ENROLL.replace(r#""id": "enroll""#, &format!(r#""id": "{id}""#));
            assert!(declaration(&json).is_err(), "{id}");
        }
        for (from, to) in [
            (r#""title": "Enroll""#, r#""title": " ""#),
            (r#""role": "entry""#, r#""rol": "entry""#),
            (r#""symbol": "Controller.create", "#, ""),
            (r#""kind": "method""#, r#""kind": "procedure""#),
            (r#""file": "src/mail.ts""#, r#""file": """#),
        ] {
            let json = ENROLL.replace(from, to);
            assert_ne!(json, ENROLL, "{from}");
            assert!(parse(&json, "enroll").is_err(), "{to}");
        }
    }

    #[test]
    fn flow_phrase_uniqueness_checks_shorter_aliases_of_other_matches() {
        let mut a = parse(ENROLL, "enroll").unwrap();
        a.set_phrases(vec!["đăng ký học".into(), "ký học".into()]);
        let mut b = a.clone();
        b.id = "other".into();
        b.set_phrases(vec![
            "dang ky".into(),
            "học".into(),
            "pay tuition fees now".into(),
        ]);
        let flows = Flows {
            flows: vec![a, b],
            ..Flows::default()
        };
        for bare in [false, true] {
            let hits = flows.asked_about("đăng ký học and pay tuition fees now", bare);
            assert_eq!(hits[0].phrase, "pay tuition fees now");
            assert!(hits[0].uniquely_names_flow(&hits, bare));
            assert_eq!(hits[1].uniquely_names_flow(&hits, bare), !bare);
        }
    }

    #[test]
    fn every_flow_a_question_names_is_found() {
        let flow = |id: &str, phrases: &[&str]| {
            let mut flow = parse(ENROLL, "enroll").unwrap();
            flow.id = id.to_string();
            flow.set_phrases(phrases.iter().map(|p| p.to_string()).collect());
            flow
        };
        let flows = Flows {
            flows: vec![
                flow("a", &["đăng ký"]),
                flow("b", &["đăng ký học", "enroll"]),
                flow("c", &["đăng ký"]),
                flow("d", &["học phí"]),
            ],
            ..Flows::default()
        };
        let found = |question: &str, bare: bool| -> Vec<(&str, &str)> {
            flows
                .asked_about(question, bare)
                .into_iter()
                .map(|asked| (asked.flow.id.as_str(), asked.phrase))
                .collect()
        };
        // A longer phrase of one flow does not hide the others.
        assert_eq!(
            found("Đăng ký học thế nào?", false),
            [("b", "đăng ký học"), ("a", "đăng ký"), ("c", "đăng ký")]
        );
        assert_eq!(found("dang ky", true), [("a", "đăng ký"), ("c", "đăng ký")]);
        let words: Vec<usize> = flows
            .asked_about("Đăng ký học, enroll", false)
            .iter()
            .map(|asked| asked.words)
            .collect();
        assert_eq!(words, [3, 2, 2], "the longest phrase of each flow");
        assert!(found("dang ky", false).is_empty());
        // Not inside an identifier.
        assert!(found("call enroll_student", false).is_empty());
        assert!(parse(&ENROLL.replace("ghi danh", "?"), "enroll").is_err());
    }

    #[test]
    fn flow_lookup_reloads_exact_ids_and_preserves_miss_diagnostics() {
        let root = std::env::temp_dir().join(format!("cg-lookup-{}", std::process::id()));
        let dir = root.join(DIR_NAME);
        std::fs::create_dir_all(&dir).unwrap();
        let lookup = |id| Flows::load_for_lookup(None, &root, &root, Some(id)).unwrap();
        std::fs::write(dir.join("enroll.json"), ENROLL).unwrap();
        std::fs::write(
            dir.join("enroll-a.json"),
            ENROLL.replace("enroll", "enroll-a"),
        )
        .unwrap();
        std::fs::write(dir.join("zzz.json"), "{").unwrap();
        std::fs::write(dir.join("aaa.json"), ENROLL).unwrap();
        let one = lookup("enroll");
        assert_eq!(one.flows.len(), 1);
        assert!(one.problems.is_empty());
        assert_eq!(one.get("enroll").unwrap().title, "Enroll");
        for id in ["aaa", "zzz", "ENROLL", "../enroll"] {
            let mut all = lookup(id);
            assert_eq!(all.flows.len(), 2);
            assert_eq!(all.flows[0].id, "enroll");
            assert_eq!(all.flows[1].id, "enroll-a");
            assert!(all.get(id).is_none());
            assert_eq!(
                all.problems
                    .iter()
                    .map(|p| p.file.as_str())
                    .collect::<Vec<_>>(),
                ["aaa.json", "zzz.json"]
            );
            all.flows.reverse();
            assert!(all.get("enroll").is_some());
        }
        std::fs::write(dir.join("enroll.json"), "{").unwrap();
        let changed = lookup("enroll");
        assert!(changed.get("enroll").is_none());
        assert!(changed.get("enroll-a").is_some());
        assert_eq!(changed.problems.len(), 3);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_bad_file_leaves_the_others_loaded() {
        let root = std::env::temp_dir().join(format!("cg-flows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let index = root.join(".rem-graph");
        let load = |dir: Option<&str>| Flows::load(None, &root, &index, dir.map(Path::new));
        std::fs::create_dir_all(&index).unwrap();
        // No directory at all is a project without flows.
        assert!(load(None).unwrap().flows.is_empty());
        assert!(load(Some("docs/flows")).is_err(), "a named one must exist");
        assert!(load(Some("../flows")).is_err());

        let section: toml::Value =
            toml::Value::Table(toml::from_str("dir = 'docs/flows'").unwrap());
        let dir = root.join("docs/flows");
        assert!(Flows::load(Some(&section), &root, &index, None).is_err());
        let optional = || Flows::load_optional(Some(&section), &root, &index);
        let missing = optional().unwrap();
        assert!(missing.flows.is_empty());
        assert_eq!(missing.warnings, ["[flows] dir docs/flows does not exist"]);
        let default = Flows::load_optional(None, &root, &index).unwrap();
        assert!(default.warnings.is_empty(), "{:?}", default.warnings);
        assert!(!dir.exists());
        std::fs::write(root.join("docs"), "not a directory").unwrap();
        assert!(optional().is_err());
        std::fs::remove_file(root.join("docs")).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("enroll.json"), ENROLL).unwrap();
        std::fs::write(dir.join("broken.json"), "{").unwrap();
        std::fs::write(dir.join("README.md"), "not a flow").unwrap();
        let flows = load(Some("docs/flows")).unwrap();
        assert_eq!(flows.flows.len(), 1);
        assert_eq!(flows.problems.len(), 1);
        assert_eq!(flows.problems[0].file, "broken.json");
        // The unknown role and the missing related flow.
        assert_eq!(flows.warnings.len(), 2, "{:?}", flows.warnings);

        let flows = Flows::load(Some(&section), &root, &index, None).unwrap();
        assert!(flows.get("enroll").is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn has_declared_short_circuits_and_fails_closed() {
        let root = std::env::temp_dir().join(format!(
            "cg-flows-has-declared-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let index = root.join(".rem-graph");
        std::fs::create_dir_all(&index).unwrap();

        // Missing directory → false (single lstat).
        assert!(!Flows::has_declared(None, &root, &index));

        // Empty directory → false.
        let flows_dir = index.join(DIR_NAME);
        std::fs::create_dir_all(&flows_dir).unwrap();
        assert!(!Flows::has_declared(None, &root, &index));

        // Non-JSON and broken/mismatched JSON → still false.
        std::fs::write(flows_dir.join("README.md"), "not a flow").unwrap();
        std::fs::write(flows_dir.join("broken.json"), "{").unwrap();
        std::fs::write(flows_dir.join("wrong_id.json"), ENROLL).unwrap();
        assert!(!Flows::has_declared(None, &root, &index));

        // First valid JSON flow → true (even alongside broken files).
        std::fs::write(flows_dir.join("enroll.json"), ENROLL).unwrap();
        assert!(Flows::has_declared(None, &root, &index));

        // Custom `[flows] dir` outside project root fails closed to false.
        let escaped: toml::Value =
            toml::Value::Table(toml::from_str("dir = '../outside'").unwrap());
        assert!(!Flows::has_declared(Some(&escaped), &root, &index));

        // Custom `[flows] dir` inside project root is honored.
        let custom_dir = root.join("docs/flows");
        std::fs::create_dir_all(&custom_dir).unwrap();
        let custom_sec: toml::Value =
            toml::Value::Table(toml::from_str("dir = 'docs/flows'").unwrap());
        assert!(!Flows::has_declared(Some(&custom_sec), &root, &index));
        std::fs::write(custom_dir.join("enroll.json"), ENROLL).unwrap();
        assert!(Flows::has_declared(Some(&custom_sec), &root, &index));

        // Regular file where flows dir is expected fails closed to false.
        let _ = std::fs::remove_dir_all(&flows_dir);
        std::fs::write(&flows_dir, "not a dir").unwrap();
        assert!(!Flows::has_declared(None, &root, &index));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn parse_pretokenizes_exact_and_lazily_folds_non_ascii_phrases() {
        let json = r#"{
            "id": "dang-ky",
            "title": "Đăng ký học",
            "description": "Quy trình đăng ký.",
            "phrases": ["Đăng ký học", "ghi danh"],
            "steps": [{"role": "entry", "symbol": "Enroll.run"}]
        }"#;
        let flow = parse(json, "dang-ky").unwrap();
        assert_eq!(flow.phrase_tokens.exact.len(), 2);
        assert_eq!(flow.phrase_tokens.exact[0], vec!["đăng", "ký", "học"]);
        // Folded cache starts empty until diacritic-insensitive lookup runs.
        assert!(flow.phrase_tokens.folded.get().is_none());

        let flows = Flows {
            flows: vec![flow],
            ..Flows::default()
        };
        assert_eq!(flows.asked_about("Đăng ký học", false).len(), 1);
        assert!(flows.asked_about("dang ky hoc", false).is_empty());
        assert!(
            flows.flows[0].phrase_tokens.folded.get().is_none(),
            "exact queries must not materialize folded cache"
        );
        assert_eq!(flows.asked_about("dang ky hoc", true).len(), 1);
        assert_eq!(
            flows.flows[0]
                .phrase_tokens
                .folded
                .get()
                .and_then(|v| v.as_deref())
                .expect("non-ASCII flow populates folded cache on demand")[0],
            vec!["dang", "ky", "hoc"]
        );
        assert!(flows.asked_about("???", false).is_empty());

        // ASCII-only flows share `exact` with zero duplicate folded Vec allocation.
        let ascii_json = r#"{
            "id": "checkout",
            "title": "Checkout",
            "description": "Order checkout.",
            "phrases": ["place order"],
            "steps": [{"role": "entry", "symbol": "Checkout.run"}]
        }"#;
        let ascii_flows = Flows {
            flows: vec![parse(ascii_json, "checkout").unwrap()],
            ..Flows::default()
        };
        assert_eq!(ascii_flows.asked_about("Place Order", true).len(), 1);
        assert_eq!(
            ascii_flows.flows[0].phrase_tokens.folded.get(),
            Some(&None),
            "ASCII-only flow must reuse exact tokens instead of duplicating folded Vec"
        );
    }

    #[test]
    fn flow_serde_equality_and_set_phrases_keep_tokens_in_sync() {
        let json = r#"{
            "id": "dang-ky",
            "title": "Đăng ký học",
            "description": "Quy trình đăng ký.",
            "phrases": ["ghi danh"],
            "steps": [{"role": "entry", "symbol": "Enroll.run"}]
        }"#;
        let parsed = parse(json, "dang-ky").unwrap();
        let deserialized: Flow = serde_json::from_str(json).unwrap();
        let constructed = Flow::new(
            "dang-ky".to_string(),
            "Đăng ký học".to_string(),
            "Quy trình đăng ký.".to_string(),
            vec!["ghi danh".to_string()],
            Vec::new(),
            parsed.steps.clone(),
        );
        assert_eq!(parsed, deserialized);
        assert_eq!(parsed, constructed);
        assert_eq!(deserialized.phrases(), &["ghi danh"]);

        // Serialize must never leak `phrase_tokens`, and deny_unknown_fields rejects it.
        let serialized = serde_json::to_string(&constructed).unwrap();
        assert!(!serialized.contains("phrase_tokens"));
        let with_unknown = json.replace(
            r#""phrases": ["ghi danh"],"#,
            r#""phrases": ["ghi danh"], "phrase_tokens": {},"#,
        );
        assert!(serde_json::from_str::<Flow>(&with_unknown).is_err());

        // Same-length replacement via `set_phrases` must refresh both caches immediately.
        let mut updated = parsed;
        updated.set_phrases(vec!["thanh toán".to_string()]);
        let flows = Flows {
            flows: vec![updated],
            ..Flows::default()
        };
        assert!(
            flows.asked_about("ghi danh", false).is_empty(),
            "stale cached phrase must never match after set_phrases"
        );
        assert_eq!(flows.asked_about("thanh toán", false).len(), 1);
        assert_eq!(flows.asked_about("thanh toan", true).len(), 1);
        assert!(flows.asked_about("thanh toan", false).is_empty());
    }

    #[test]
    fn has_declared_rejects_symlinks_oversized_invalid_names_and_bounds_probes() {
        let root = std::env::temp_dir().join(format!(
            "cg-flows-has-declared-sec-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let index = root.join(".rem-graph");
        let outside = root.join("outside");
        std::fs::create_dir_all(&index).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("enroll.json"), ENROLL).unwrap();

        let flows_dir = index.join(DIR_NAME);

        // Symlinked flows directory fails closed.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside, &flows_dir).unwrap();
            assert!(!Flows::has_declared(None, &root, &index));
            std::fs::remove_file(&flows_dir).unwrap();
        }

        std::fs::create_dir_all(&flows_dir).unwrap();

        // Symlinked flow file inside flows/ fails closed.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(outside.join("enroll.json"), flows_dir.join("enroll.json"))
                .unwrap();
            assert!(!Flows::has_declared(None, &root, &index));
            std::fs::remove_file(flows_dir.join("enroll.json")).unwrap();
        }

        // Non-UTF8 filename, dotfile, invalid stem, directory named *.json, and >1MiB file fail closed.
        #[cfg(unix)]
        {
            use std::ffi::OsStr;
            use std::os::unix::ffi::OsStrExt;
            let raw = OsStr::from_bytes(b"\xff.json");
            assert!(flow_file_stem(raw).is_none());
            // APFS rejects non-UTF8 filenames with EILSEQ; Linux ext4 creates it.
            let _ = std::fs::write(flows_dir.join(raw), ENROLL);
        }
        std::fs::write(flows_dir.join(".hidden.json"), ENROLL).unwrap();
        std::fs::write(flows_dir.join("has space.json"), ENROLL).unwrap();
        std::fs::create_dir_all(flows_dir.join("dir.json")).unwrap();
        std::fs::write(flows_dir.join("huge.json"), vec![b' '; (1 << 20) + 16]).unwrap();
        assert!(!Flows::has_declared(None, &root, &index));

        // Probe & dir-entry caps strictly bound work on directories full of
        // invalid JSON files regardless of filesystem `read_dir` order.
        let flooded = root.join("flooded");
        std::fs::create_dir_all(&flooded).unwrap();
        for i in 0..(HAS_DECLARED_MAX_PROBES + 8) {
            std::fs::write(flooded.join(format!("bad-{i:03}.json")), "{").unwrap();
        }
        let flooded_sec: toml::Value =
            toml::Value::Table(toml::from_str("dir = 'flooded'").unwrap());
        assert!(!Flows::has_declared(Some(&flooded_sec), &root, &index));
        assert_eq!(
            has_declared_in_dir(
                &flooded,
                HAS_DECLARED_MAX_DIR_ENTRIES,
                HAS_DECLARED_MAX_PROBES
            ),
            (false, HAS_DECLARED_MAX_PROBES),
            "has_declared must stop at HAS_DECLARED_MAX_PROBES instead of scanning all invalid files"
        );
        assert_eq!(
            has_declared_in_dir(&flooded, 10, HAS_DECLARED_MAX_PROBES),
            (false, 10),
            "has_declared must honor max_entries directory cap"
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
