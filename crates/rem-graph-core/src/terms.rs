//! The project's `terms` table: phrases people type, mapped to names in code.
//!
//! A query that contains a phrase gets that phrase's names appended before it
//! is searched. The table is read on every call, so an edit needs no sync.

use crate::config::TermsConfig;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// The table's file name in the index directory, unless `[terms] file` says
/// otherwise.
pub const FILE_NAME: &str = "terms.json";
const MAX_FILE_BYTES: u64 = 1 << 20;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TermsFile {
    terms: Phrases,
}

/// `terms` in file order with every key kept, so a key written twice reaches
/// the duplicate check instead of being merged away by a map.
struct Phrases(Vec<(String, Names)>);

impl<'de> Deserialize<'de> for Phrases {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = Phrases;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object of phrases")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Phrases, A::Error> {
                let mut out = Vec::with_capacity(map.size_hint().unwrap_or(0));
                while let Some(pair) = map.next_entry()? {
                    out.push(pair);
                }
                Ok(Phrases(out))
            }
        }
        deserializer.deserialize_map(Visitor)
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Names {
    One(String),
    Many(Vec<String>),
}

struct Entry {
    words: Vec<String>,
    phrase: String,
    names: Vec<String>,
}

/// A loaded table.
#[derive(Default)]
pub struct Terms {
    entries: Vec<Entry>,
    /// Every phrase as written, applied or not, with whether it applies.
    declared: Vec<(String, Vec<String>, bool)>,
    /// Of the file as read ([`revision`]); a save names it, so it cannot
    /// overwrite an edit made since.
    pub revision: String,
    ignore_diacritics: bool,
    /// `[terms] explore_note`: whether `explore` says which terms it applied.
    pub explore_note: bool,
    /// What was left out of a table that otherwise applies, one line each.
    pub warnings: Vec<String>,
    /// How many sets of phrases read the same, so that none of them applies.
    /// Each is also in [`Terms::warnings`].
    pub clashes: usize,
}

/// A phrase the query contains and the names it stands for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Match {
    pub phrase: String,
    pub names: Vec<String>,
}

/// What a table adds to one query.
#[derive(Debug, Default)]
pub struct Expansion {
    /// Applied phrases, in the order the query reaches them.
    pub matched: Vec<Match>,
    /// Their names the query does not already spell, each once.
    pub added: Vec<String>,
}

impl Expansion {
    /// The names a search treats as spelled by the query: `recognized` (those
    /// the query writes in a form read as a name), then every name of the
    /// applied phrases. A name the query already writes is not in `added`, so
    /// `added` alone would drop it.
    pub fn spelled_names(&self, recognized: &[String]) -> Vec<String> {
        let mut names = recognized.to_vec();
        for name in self.matched.iter().flat_map(|m| &m.names) {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        names
    }

    /// The text to search for.
    pub fn apply<'a>(&self, query: &'a str) -> Cow<'a, str> {
        if self.added.is_empty() {
            Cow::Borrowed(query)
        } else {
            Cow::Owned(format!("{query} {}", self.added.join(" ")))
        }
    }
}

/// Why a declaration could not be saved.
#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    /// The declaration is not valid.
    #[error("{0:#}")]
    Invalid(anyhow::Error),
    /// A file of that name is already there.
    #[error("{} exists; pass --force to replace it", .0.display())]
    Exists(PathBuf),
    /// The file is not what the caller read: someone changed or removed it.
    #[error("{0} changed on disk since it was read; reload it before saving")]
    Changed(String),
    #[error("{0:#}")]
    Io(anyhow::Error),
}

/// A short digest of a file's text, to tell whether it is still what was read.
/// A file that does not exist reads as empty.
pub fn revision(source: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(source.as_bytes())
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// `text` as `dir/name`, renamed into place so a reader never sees half a file
/// and a link at the target is replaced, not written through.
pub(crate) fn write_atomic(dir: &Path, name: &str, text: &str) -> Result<()> {
    use std::io::Write as _;
    std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    let target = dir.join(name);
    let partial = dir.join(format!(".{name}.partial"));
    let _ = std::fs::remove_file(&partial);
    File::options()
        .write(true)
        .create_new(true)
        .open(&partial)
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .and_then(|()| std::fs::rename(&partial, &target))
        .with_context(|| format!("write {}", target.display()))
}

fn config(section: Option<&toml::Value>) -> Result<TermsConfig> {
    match section {
        Some(value) => value.clone().try_into().context("reading [terms]"),
        None => Ok(TermsConfig::default()),
    }
}

/// Where this project's table is, whether or not it exists yet.
pub fn path(
    section: Option<&toml::Value>,
    project_root: &Path,
    index_dir: &Path,
) -> Result<PathBuf> {
    Ok(match &config(section)?.file {
        Some(file) => contained(project_root, file, "[terms] file")?,
        None => index_dir.join(FILE_NAME),
    })
}

/// The table as `terms.json` text: phrases in the order given (the earlier of
/// two equally long matches wins, so order is meaning), a lone name as a string.
fn render(table: &[(String, Vec<String>)]) -> String {
    let rows: Vec<String> = table
        .iter()
        .map(|(phrase, names)| {
            let value = match names.as_slice() {
                [one] => serde_json::to_string(one),
                many => serde_json::to_string(many),
            };
            format!(
                "    {}: {}",
                serde_json::to_string(phrase).unwrap_or_default(),
                value.unwrap_or_default()
            )
        })
        .collect();
    format!("{{\n  \"terms\": {{\n{}\n  }}\n}}\n", rows.join(",\n"))
}

impl Terms {
    /// Replace the project's table with `table`, if the file is still `base`
    /// (a [`Terms::revision`]). Checked as `load` checks it: a name with a
    /// space, a phrase with no word and the like are refused and nothing is
    /// written. Phrases that read the same are saved all the same; they show
    /// in [`Terms::clashes`] when the table is read again. Returns the new
    /// revision.
    pub fn save(
        section: Option<&toml::Value>,
        project_root: &Path,
        index_dir: &Path,
        table: &[(String, Vec<String>)],
        base: &str,
    ) -> Result<String, SaveError> {
        let config = config(section).map_err(SaveError::Invalid)?;
        let path = path(section, project_root, index_dir).map_err(SaveError::Invalid)?;
        let text = render(table);
        Self::parse(&text, &config).map_err(SaveError::Invalid)?;
        let current = read_regular(&path)
            .map_err(SaveError::Io)?
            .unwrap_or_default();
        if revision(&current) != base {
            return Err(SaveError::Changed(path.file_name().map_or_else(
                || FILE_NAME.into(),
                |n| n.to_string_lossy().into_owned(),
            )));
        }
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(SaveError::Io(anyhow::anyhow!(
                "{} has no parent",
                path.display()
            )));
        };
        write_atomic(dir, &name.to_string_lossy(), &text).map_err(SaveError::Io)?;
        Ok(revision(&text))
    }

    /// Every phrase as written: `(phrase, names, applies)`. Unlike
    /// [`Terms::entries`] it keeps phrases that read the same as another, which
    /// is what an editor has to show to let them be fixed.
    pub fn declared(&self) -> impl Iterator<Item = (&str, &[String], bool)> {
        self.declared
            .iter()
            .map(|(phrase, names, applies)| (phrase.as_str(), names.as_slice(), *applies))
    }

    /// Read the table of one project. `section` is `[terms]` as written. A
    /// project with no `terms.json` and no `file` setting has an empty table.
    pub fn load(
        section: Option<&toml::Value>,
        project_root: &Path,
        index_dir: &Path,
    ) -> Result<Self> {
        let config = config(section)?;
        let path = path(section, project_root, index_dir)?;
        let mut terms =
            match read_regular(&path).with_context(|| format!("reading {}", path.display()))? {
                Some(json) => {
                    let mut terms = Self::parse(&json, &config)
                        .with_context(|| format!("parsing {}", path.display()))?;
                    terms.revision = revision(&json);
                    terms
                }
                // Only the default file may be absent: one named by `file` is meant
                // to exist, and a typo there must not silently turn terms off.
                None if config.file.is_none() => Self {
                    revision: revision(""),
                    ..Self::default()
                },
                None => bail!("{} does not exist", path.display()),
            };
        // Also without a table: a misspelt `file` leaves exactly that.
        terms.warnings.extend(
            config
                .unknown
                .keys()
                .map(|key| format!("[terms] {key} is not read by this version; ignored")),
        );
        Ok(terms)
    }

    fn parse(json: &str, config: &TermsConfig) -> Result<Self> {
        // Windows editors save UTF-8 with a mark JSON does not allow.
        let file: TermsFile = serde_json::from_str(json.strip_prefix('\u{feff}').unwrap_or(json))?;
        let ignore_diacritics = config.ignore_diacritics;
        let mut entries = Vec::with_capacity(file.terms.0.len());
        let mut declared = Vec::with_capacity(file.terms.0.len());
        let mut phrases: BTreeMap<Vec<String>, String> = BTreeMap::new();
        let mut clashing: BTreeSet<Vec<String>> = BTreeSet::new();
        let mut warnings = Vec::new();
        for (phrase, names) in file.terms.0 {
            let words = words(&phrase, ignore_diacritics);
            if words.is_empty() {
                bail!("phrase {phrase:?} has no word");
            }
            // Phrases that read the same once folded would race for one span,
            // and which one wins must not depend on how keys sort.
            if let Some(other) = phrases.insert(words.clone(), phrase.clone()) {
                warnings.push(format!(
                    "phrases {other:?} and {phrase:?} match the same words; neither is applied"
                ));
                clashing.insert(words.clone());
            }
            let names = match names {
                Names::One(name) => vec![name],
                Names::Many(names) => names,
            };
            if names.is_empty()
                || names
                    .iter()
                    .any(|n| n.is_empty() || n.contains(char::is_whitespace))
            {
                bail!("phrase {phrase:?} needs names without spaces");
            }
            declared.push((phrase.clone(), names.clone(), words.clone()));
            entries.push(Entry {
                words,
                phrase,
                names,
            });
        }
        entries.retain(|entry: &Entry| !clashing.contains(&entry.words));
        let declared = declared
            .into_iter()
            .map(|(phrase, names, words)| (phrase, names, !clashing.contains(&words)))
            .collect();
        Ok(Self {
            entries,
            declared,
            revision: String::new(),
            clashes: clashing.len(),
            ignore_diacritics,
            explore_note: config.explore_note,
            warnings,
        })
    }

    /// The phrases that apply, with their names, in the table's order.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &[String])> {
        self.entries
            .iter()
            .map(|entry| (entry.phrase.as_str(), entry.names.as_slice()))
    }

    /// The phrases `query` contains as whole, adjacent words. Of matches that
    /// overlap, even partly, the longest wins (the earlier one on a tie).
    // ponytail: linear scan of the table, and words are split on
    // non-alphanumerics, so scripts written without spaces never match.
    pub fn expand(&self, query: &str) -> Expansion {
        let asked = words(query, self.ignore_diacritics);
        let mut found: Vec<(usize, &Entry)> = Vec::new();
        for entry in &self.entries {
            for (at, window) in asked.windows(entry.words.len()).enumerate() {
                if window == entry.words {
                    found.push((at, entry));
                }
            }
        }
        found.sort_by_key(|(at, entry)| (Reverse(entry.words.len()), *at));
        let mut covered = vec![false; asked.len()];
        found.retain(|(at, entry)| {
            let span = &mut covered[*at..*at + entry.words.len()];
            let free = !span.contains(&true);
            if free {
                span.fill(true);
            }
            free
        });
        found.sort_by_key(|(at, _)| *at);
        let mut seen: HashSet<&str> = query
            .split_whitespace()
            .map(|t| t.trim_matches(|c: char| !(c.is_alphanumeric() || c == '_')))
            .collect();
        let mut out = Expansion::default();
        for (_, entry) in found {
            // A phrase the query repeats is applied once.
            if out.matched.iter().any(|m| m.phrase == entry.phrase) {
                continue;
            }
            for name in &entry.names {
                if seen.insert(name) {
                    out.added.push(name.clone());
                }
            }
            out.matched.push(Match {
                phrase: entry.phrase.clone(),
                names: entry.names.clone(),
            });
        }
        out
    }
}

/// `[terms] ignore_diacritics`: how this project's people type, which flow
/// phrases are matched by too.
pub fn ignore_diacritics(section: Option<&toml::Value>) -> bool {
    section
        .and_then(|value| value.clone().try_into::<TermsConfig>().ok())
        .is_some_and(|config| config.ignore_diacritics)
}

/// The contents of `path` if it is a regular file of at most
/// [`MAX_FILE_BYTES`], `None` if it does not exist. The file read is the one
/// checked: a symlink, or a swap between the check and the open, is refused.
pub(crate) fn read_regular(path: &Path) -> Result<Option<String>> {
    let before = match path.symlink_metadata() {
        Ok(meta) => meta,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if !before.is_file() {
        bail!("not a regular file");
    }
    let file = open_no_follow(path)?;
    let opened = file.metadata()?;
    if !opened.is_file() || !same_file(&before, &opened) {
        bail!("changed while being read");
    }
    if opened.len() > MAX_FILE_BYTES {
        bail!("larger than 1 MiB");
    }
    let mut json = String::new();
    file.take(MAX_FILE_BYTES + 1).read_to_string(&mut json)?;
    if json.len() as u64 > MAX_FILE_BYTES {
        bail!("larger than 1 MiB");
    }
    Ok(Some(json))
}

#[cfg(windows)]
fn open_no_follow(path: &Path) -> std::io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt as _;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

#[cfg(not(windows))]
fn open_no_follow(path: &Path) -> std::io::Result<File> {
    // A symlink swapped in after the check is followed here, but then names
    // another file, which `same_file` refuses.
    File::open(path)
}

#[cfg(unix)]
fn same_file(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    a.dev() == b.dev() && a.ino() == b.ino()
}

#[cfg(not(unix))]
fn same_file(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    // Windows opened the link itself, never its target; a reparse point is
    // not a regular file and fails `is_file`.
    a.len() == b.len() && a.modified().ok() == b.modified().ok()
}

/// Lowercase words of `text`, composed (NFC) so that precomposed and
/// decomposed Vietnamese compare equal. An identifier (`load_user`,
/// `UserService.save`, `Store::put`) is one word, so a phrase never matches a
/// part of a name the query writes.
pub(crate) fn words(text: &str, strip_diacritics: bool) -> Vec<String> {
    let folded: String = if strip_diacritics {
        text.nfd().filter(|c| !is_combining_mark(*c)).collect()
    } else {
        text.nfc().collect()
    };
    let mut folded = folded.to_lowercase();
    if strip_diacritics {
        // `đ` is a letter of its own, with no mark to decompose.
        folded = folded.replace('đ', "d");
    }
    folded
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.' | ':')))
        // A sentence's period or a label's colon is not part of the word.
        .map(|w| w.trim_matches(['.', ':']))
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .map(str::to_owned)
        .collect()
}

/// `file` under `root`, called `what` in errors, refusing anything that could name a path outside it:
/// absolute paths, `..`, and symlinks on the way. The last component is
/// checked again when it is opened (see [`read_regular`]).
pub(crate) fn contained(root: &Path, file: &Path, what: &str) -> Result<PathBuf> {
    let mut path = root.to_path_buf();
    for part in file.components() {
        match part {
            Component::Normal(name) => path.push(name),
            Component::CurDir => continue,
            _ => bail!("{what} must be a path inside the project"),
        }
        if path.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
            bail!("{what} must not go through a symlink");
        }
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = r#"{"terms": {
        "học viên": ["StudentService", "enrollStudent"],
        "viên": "EmployeeService",
        "quyền": "AccessPolicy",
        "thanh toán": "PaymentService"
    }}"#;

    fn table(ignore_diacritics: bool) -> Terms {
        let config = TermsConfig {
            ignore_diacritics,
            ..TermsConfig::default()
        };
        Terms::parse(TABLE, &config).unwrap()
    }

    #[test]
    fn whole_adjacent_words_match_in_query_order() {
        let expansion = table(false).expand("Quyền của HỌC VIÊN? StudentService");
        let phrases: Vec<_> = expansion.matched.iter().map(|m| &m.phrase).collect();
        assert_eq!(phrases, ["quyền", "học viên"]);
        // The name the query already spells is not appended again.
        assert_eq!(expansion.added, ["AccessPolicy", "enrollStudent"]);
        // The words of a phrase must be adjacent: only "viên" matches here.
        assert_eq!(
            table(false).expand("học sinh viên").added,
            ["EmployeeService"]
        );
        assert_eq!(table(false).expand("nothing").apply("nothing"), "nothing");
    }

    #[test]
    fn only_a_name_spelled_exactly_is_not_appended_again() {
        let json = r#"{"terms": {"lưu": ["UserService.save", "Store::put", "Payment"]}}"#;
        let terms = Terms::parse(json, &TermsConfig::default()).unwrap();
        // Another case is another name: the exact spelling still has to be added.
        let expansion = terms.expand("lưu (UserService.save), Store::put? payment");
        assert_eq!(expansion.added, ["Payment"]);
    }

    #[test]
    fn a_phrase_never_matches_inside_an_identifier() {
        let json = r#"{"terms": {"save": "Gateway", "user": "Account", "node.js": "Runtime"}}"#;
        let terms = Terms::parse(json, &TermsConfig::default()).unwrap();
        let query = "UserService.save load_user user_id Store::save";
        assert!(terms.expand(query).matched.is_empty());
        // Punctuation around a word is still not part of it.
        let expansion = terms.expand("user: (save). Node.js?");
        assert_eq!(expansion.added, ["Account", "Gateway", "Runtime"]);
    }

    #[test]
    fn a_name_the_query_writes_still_counts_as_spelled() {
        let json = r#"{"terms": {"thanh toán": ["Payment", "Gateway.charge"]}}"#;
        let terms = Terms::parse(json, &TermsConfig::default()).unwrap();
        let expansion = terms.expand("thanh toán Payment");
        assert_eq!(expansion.added, ["Gateway.charge"]);
        assert_eq!(
            expansion.spelled_names(&["Gateway.charge".to_string()]),
            ["Gateway.charge", "Payment"]
        );
    }

    #[test]
    fn a_byte_order_mark_does_not_turn_the_table_off() {
        let json = format!("\u{feff}{TABLE}");
        let terms = Terms::parse(&json, &TermsConfig::default()).unwrap();
        assert_eq!(terms.entries.len(), 4);
    }

    #[test]
    fn the_longest_overlapping_phrase_wins() {
        let expansion = table(false).expand("ghi danh học viên");
        assert_eq!(expansion.added, ["StudentService", "enrollStudent"]);
        // Outside a longer match the short phrase still applies, once.
        let expansion = table(false).expand("viên, học viên, viên");
        let phrases: Vec<_> = expansion.matched.iter().map(|m| &m.phrase).collect();
        assert_eq!(phrases, ["viên", "học viên"]);
        // A partial overlap of equal lengths goes to the earlier one.
        let json = r#"{"terms": {"danh sách": "List", "ghi danh": "Enroll"}}"#;
        let terms = Terms::parse(json, &TermsConfig::default()).unwrap();
        assert_eq!(terms.expand("ghi danh sách").added, ["Enroll"]);
    }

    #[test]
    fn decomposed_input_matches_and_diacritics_are_optional() {
        let decomposed: String = "thanh toán".nfd().collect();
        assert_eq!(table(false).expand(&decomposed).added, ["PaymentService"]);
        assert!(table(false).expand("hoc vien").added.is_empty());
        assert_eq!(table(true).expand("hoc vien").added.len(), 2);
    }

    #[test]
    fn phrases_that_read_the_same_are_left_out_alone() {
        // Differing in case and spacing, and one key written twice.
        let json = r#"{"terms": {"Học viên": "A", "học  viên": "B",
            "quyền": "C", "quyền": "D", "thanh toán": "E"}}"#;
        let terms = Terms::parse(json, &TermsConfig::default()).unwrap();
        assert_eq!(terms.expand("học viên quyền thanh toán").added, ["E"]);
        assert_eq!(terms.warnings.len(), 2, "{:?}", terms.warnings);
        // Two words that only differ by their marks clash once marks are off.
        let json = r#"{"terms": {"bán": "Sale", "bạn": "Friend", "mua": "Buy"}}"#;
        let folded = TermsConfig {
            ignore_diacritics: true,
            ..TermsConfig::default()
        };
        let terms = Terms::parse(json, &folded).unwrap();
        assert_eq!(terms.expand("ban mua").added, ["Buy"]);
        assert_eq!(terms.warnings.len(), 1);
    }

    #[test]
    fn malformed_tables_are_refused() {
        let config = TermsConfig::default();
        for json in [
            r#"{"term": {}}"#,
            r#"{"terms": {" ? ": "A"}}"#,
            r#"{"terms": {"a": []}}"#,
            r#"{"terms": {"a": "Two Words"}}"#,
        ] {
            assert!(Terms::parse(json, &config).is_err(), "{json}");
        }
    }

    #[test]
    fn loading_stays_inside_the_project() {
        let root = std::env::temp_dir().join(format!("cg-terms-{}", std::process::id()));
        let index = root.join(".rem-graph");
        std::fs::create_dir_all(&index).unwrap();
        let path = index.join(FILE_NAME);
        let load = |section: &str| {
            let section: toml::Value = toml::Value::Table(toml::from_str(section).unwrap());
            Terms::load(Some(&section), &root, &index)
        };
        assert!(Terms::load(None, &root, &index).unwrap().entries.is_empty());
        assert_eq!(load("fil = \"x.json\"").unwrap().warnings.len(), 1);
        std::fs::write(&path, TABLE).unwrap();
        assert_eq!(Terms::load(None, &root, &index).unwrap().entries.len(), 4);
        // A key this version does not read never turns the table off.
        let terms = load("explore_note = true\nmax_names_per_phrase = 5").unwrap();
        assert_eq!((terms.entries.len(), terms.explore_note), (4, true));
        assert_eq!(terms.warnings.len(), 1, "{:?}", terms.warnings);
        assert!(load("file = \"../terms.json\"").is_err());
        assert!(load("file = \"/etc/hosts\"").is_err());
        assert!(load("file = \"absent.json\"").is_err());
        assert!(load("ignore_diacritics = \"yes\"").is_err());
        #[cfg(unix)]
        {
            let outside = root.join("outside.json");
            std::fs::write(&outside, TABLE).unwrap();
            std::fs::remove_file(&path).unwrap();
            std::os::unix::fs::symlink(&outside, &path).unwrap();
            assert!(Terms::load(None, &root, &index).is_err());
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
