//! The project's `terms` table: phrases people type, mapped to names in code.
//!
//! A query that contains a phrase leads to that phrase's names: `explore`
//! searches for them too, `search` and `semantic` show where they are defined.
//! The table is read on every call, so an edit needs no sync.

use crate::config::TermsConfig;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use unicode_normalization::UnicodeNormalization;
pub use unicode_normalization::char::is_combining_mark;

/// The table's file name in the index directory, unless `[terms] file` says
/// otherwise.
pub const FILE_NAME: &str = "terms.json";
const MAX_FILE_BYTES: u64 = 1 << 20;

/// How many parsed tables [`Terms::load_cached`] keeps. A process rarely serves
/// more projects than this, and each holds its text (at most
/// [`MAX_FILE_BYTES`]) next to the parsed table.
const MAX_CACHED_TABLES: usize = 8;

/// Maximum byte-length delta between two words [`form`] can equate:
/// `is_ing_or_ed` doubles a trailing consonant and appends `"ing"` (`+4`),
/// while non-ASCII words only match exact equality (`0`).
const MAX_FORM_LEN_DELTA: u16 = 4;

#[derive(Clone, PartialEq, Eq)]
struct CacheKey {
    path: PathBuf,
    ignore_diacritics: bool,
    explore_note: bool,
}

/// Parsed tables, the last used one last. An entry answers only for the very
/// text it was parsed from: a file's times and size can stay the same across
/// an edit (a coarse clock, a copy that keeps them), and reading the file costs
/// far less than parsing it.
#[derive(Default)]
struct TermsCache(Vec<(CacheKey, String, Arc<Terms>)>);

impl TermsCache {
    fn get(&mut self, key: &CacheKey, json: &str) -> Option<Arc<Terms>> {
        let at = self
            .0
            .iter()
            .position(|(k, text, _)| k == key && text == json)?;
        self.0[at..].rotate_left(1);
        self.0.last().map(|(_, _, terms)| Arc::clone(terms))
    }

    fn put(&mut self, key: CacheKey, json: String, terms: Arc<Terms>) {
        self.forget(&key);
        if self.0.len() == MAX_CACHED_TABLES {
            self.0.remove(0);
        }
        self.0.push((key, json, terms));
    }

    fn forget(&mut self, key: &CacheKey) {
        self.0.retain(|(k, _, _)| k != key);
    }
}

static TERMS_CACHE: Mutex<TermsCache> = Mutex::new(TermsCache(Vec::new()));

/// No panic can leave the list half changed, so a poisoned lock still serves.
fn terms_cache() -> MutexGuard<'static, TermsCache> {
    TERMS_CACHE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn word_len_u16(word: &str) -> u16 {
    word.len().min(u16::MAX as usize) as u16
}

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

/// The first two characters of a word. Words [`form`] equates share them: every
/// rule there keeps at least two leading characters. So a query word only has
/// to be compared with the phrases whose first word has its key.
type Key = [char; 2];

fn key(word: &str) -> Key {
    let mut chars = word.chars();
    std::array::from_fn(|_| chars.next().unwrap_or_default())
}

impl Entry {
    /// Where a match of this phrase starting at `at` ends, and the loosest
    /// spelling it needed.
    fn read_at(&self, asked: &[&str], filler: &[bool], at: usize) -> Option<(usize, Form)> {
        let mut next = at;
        let mut loosest = Form::Same;
        for (index, declared) in self.words.iter().enumerate() {
            let mut skipped = 0;
            loop {
                let word = *asked.get(next)?;
                next += 1;
                // One word has no neighbor to hold its meaning in place:
                // "stage" must not read "staging".
                if let Some(form) =
                    form(declared, word).filter(|&form| form != Form::Verb || self.words.len() > 1)
                {
                    loosest = loosest.max(form);
                    break;
                }
                if index == 0 || skipped == MAX_FILLERS || !filler[next - 1] {
                    return None;
                }
                skipped += 1;
            }
        }
        Some((next, loosest))
    }
}

/// Words a query may put between two words of a phrase. Only articles and
/// "to be": "and", "not" or "of" change what a phrase says.
const FILLERS: [&str; 10] = [
    "the", "a", "an", "is", "are", "was", "were", "be", "been", "being",
];

/// The most fillers between two words. It bounds the work a query can ask for:
/// without it a phrase starting with a filler rescans a run of them from every
/// position.
const MAX_FILLERS: usize = 3;

/// How a query word spells a phrase word, closest first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Form {
    Same,
    Plural,
    Verb,
}

/// Whether two lowercase words are the same, or one is the English plural or
/// `-ing`/`-ed` form of the other. The pair is compared, never cut to a stem:
/// a stem would also equate words neither of which is a form of the other.
fn form(declared: &str, asked: &str) -> Option<Form> {
    if declared == asked {
        return Some(Form::Same);
    }
    let english = |w: &str| w.bytes().all(|b| b.is_ascii_lowercase());
    if !english(declared) || !english(asked) {
        return None;
    }
    if is_plural(declared, asked) || is_plural(asked, declared) {
        Some(Form::Plural)
    } else if is_ing_or_ed(declared, asked) || is_ing_or_ed(asked, declared) {
        Some(Form::Verb)
    } else {
        None
    }
}

fn is_vowel(letter: u8) -> bool {
    matches!(letter, b'a' | b'e' | b'i' | b'o' | b'u')
}

/// `base` without its `y`, where a consonant precedes it ("policy", "apply").
fn before_y(base: &str) -> Option<&str> {
    base.strip_suffix('y')
        .filter(|stem| stem.len() > 1 && !is_vowel(stem.as_bytes()[stem.len() - 1]))
}

/// Irregular plurals ("indices") are not known: they are declared as phrases.
fn is_plural(base: &str, plural: &str) -> bool {
    if base.len() < 3 {
        return false;
    }
    match plural.strip_prefix(base) {
        Some("s") => true,
        Some("es") => ["s", "x", "z", "ch", "sh"]
            .iter()
            .any(|end| base.ends_with(end)),
        _ => before_y(base).and_then(|stem| plural.strip_prefix(stem)) == Some("ies"),
    }
}

/// English spelling rules for `base` + `-ing`/`-ed`. Irregular forms ("built")
/// are not known.
// ponytail: stress is not known, so "quit"/"quitting" and "die"/"dying" are
// missed and "visit" would also take "visitting"; add a word list if it matters.
fn is_ing_or_ed(base: &str, inflected: &str) -> bool {
    let b = base.as_bytes();
    let n = b.len();
    // Without a vowel it is no verb stem: "str" is not the base of "string".
    let has_vowel = |w: &[u8]| w.iter().any(|&c| is_vowel(c) || c == b'y');
    if n < 3 || !has_vowel(b) {
        return false;
    }
    let ending = |stem: &str| {
        inflected
            .strip_prefix(stem)
            .filter(|end| matches!(*end, "ing" | "ed"))
    };
    if base.ends_with("ee") {
        // "agreed", but not "fee"/"feed".
        return inflected.strip_prefix(base) == Some("ing")
            || (n > 3 && inflected.strip_prefix(base) == Some("d"));
    }
    if let Some(stem) = base.strip_suffix('e') {
        return inflected.strip_prefix(base) == Some("d")
            || (has_vowel(stem.as_bytes()) && inflected.strip_prefix(stem) == Some("ing"));
    }
    // Consonant, vowel, consonant: the last one may double ("submitted"), and
    // must where it is the only vowel ("planned"; "planed" is from "plane").
    let doubles = !is_vowel(b[n - 1])
        && !matches!(b[n - 1], b'w' | b'x' | b'y')
        && is_vowel(b[n - 2])
        && !is_vowel(b[n - 3]);
    let must_double = doubles && b.iter().filter(|&&c| is_vowel(c)).count() == 1;
    (!must_double && ending(base).is_some())
        || (doubles
            && inflected
                .strip_prefix(base)
                .and_then(|rest| rest.strip_prefix(char::from(b[n - 1])))
                .is_some_and(|end| matches!(end, "ing" | "ed")))
        || before_y(base).and_then(|stem| inflected.strip_prefix(stem)) == Some("ied")
}

/// A loaded table.
#[derive(Default)]
pub struct Terms {
    entries: Vec<Entry>,
    /// `(key of the first word, byte length of the first word, position in entries)`,
    /// sorted: one allocation, binary-searched on `(key, [len-4, len+4])`.
    index: Vec<(Key, u16, usize)>,
    /// Every phrase as written, applied or not, with whether it applies.
    /// Populated by [`Terms::load`] for editors; left empty by query-mode
    /// [`Terms::load_cached`].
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

    /// Read the table of one project for query paths, parsing it only when its
    /// text differs from the last time ([`TermsCache`]).
    ///
    /// The file is read on every call, so an edit takes effect on the next one
    /// with no `sync`, and symlinks, containment violations, non-regular files
    /// and files over 1 MiB fail closed as in [`Self::load`]. A table that is
    /// gone or broken is not kept. Skips the editor-only `declared` copies and
    /// the `revision`.
    pub fn load_cached(
        section: Option<&toml::Value>,
        project_root: &Path,
        index_dir: &Path,
    ) -> Result<Arc<Self>> {
        let config = config(section)?;
        // Unknown `[terms]` keys emit warnings; rare enough to take the full path.
        if !config.unknown.is_empty() {
            return Self::load(section, project_root, index_dir).map(Arc::new);
        }
        let path = path(section, project_root, index_dir)?;
        let key = CacheKey {
            path,
            ignore_diacritics: config.ignore_diacritics,
            explore_note: config.explore_note,
        };
        let path = &key.path;
        let read = read_regular(path).with_context(|| format!("reading {}", path.display()));
        let Ok(Some(json)) = read else {
            terms_cache().forget(&key);
            return match read? {
                None if config.file.is_some() => bail!("{} does not exist", path.display()),
                _ => Ok(Arc::new(Self {
                    ignore_diacritics: config.ignore_diacritics,
                    explore_note: config.explore_note,
                    ..Self::default()
                })),
            };
        };
        if let Some(terms) = terms_cache().get(&key, &json) {
            return Ok(terms);
        }
        // Parsed outside the lock: another project's table does not wait.
        let parsed = Self::parse_inner(&json, &config, false)
            .with_context(|| format!("parsing {}", path.display()));
        match parsed {
            Ok(terms) => {
                let terms = Arc::new(terms);
                terms_cache().put(key, json, Arc::clone(&terms));
                Ok(terms)
            }
            Err(e) => {
                terms_cache().forget(&key);
                Err(e)
            }
        }
    }

    fn parse(json: &str, config: &TermsConfig) -> Result<Self> {
        Self::parse_inner(json, config, true)
    }

    fn parse_inner(json: &str, config: &TermsConfig, include_declared: bool) -> Result<Self> {
        // Windows editors save UTF-8 with a mark JSON does not allow.
        let file: TermsFile = serde_json::from_str(json.strip_prefix('\u{feff}').unwrap_or(json))?;
        let ignore_diacritics = config.ignore_diacritics;
        let mut raw: Vec<Entry> = Vec::with_capacity(file.terms.0.len());
        for (phrase, names) in file.terms.0 {
            let words = words(&phrase, ignore_diacritics);
            if words.is_empty() {
                bail!("phrase {phrase:?} has no word");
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
            raw.push(Entry {
                words,
                phrase,
                names,
            });
        }
        // Phrases that read the same once folded would race for one span,
        // and which one wins must not depend on how keys sort.
        let mut seen: HashMap<&[String], usize> = HashMap::with_capacity(raw.len());
        let mut clashing = vec![false; raw.len()];
        let mut clashes = 0usize;
        let mut warnings = Vec::new();
        for (idx, entry) in raw.iter().enumerate() {
            if let Some(prev) = seen.insert(entry.words.as_slice(), idx) {
                if !clashing[prev] {
                    clashing[prev] = true;
                    clashes += 1;
                }
                clashing[idx] = true;
                warnings.push(format!(
                    "phrases {:?} and {:?} match the same words; neither is applied",
                    raw[prev].phrase, entry.phrase
                ));
            }
        }
        drop(seen);
        let declared = if include_declared {
            raw.iter()
                .enumerate()
                .map(|(idx, entry)| (entry.phrase.clone(), entry.names.clone(), !clashing[idx]))
                .collect()
        } else {
            Vec::new()
        };
        let entries: Vec<Entry> = raw
            .into_iter()
            .enumerate()
            .filter_map(|(idx, entry)| (!clashing[idx]).then_some(entry))
            .collect();
        let mut index: Vec<(Key, u16, usize)> = entries
            .iter()
            .enumerate()
            .map(|(at, entry)| (key(&entry.words[0]), word_len_u16(&entry.words[0]), at))
            .collect();
        index.sort_unstable();
        Ok(Self {
            entries,
            index,
            declared,
            revision: String::new(),
            clashes,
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

    /// The phrases whose first word may be spelled `word`, filtered by both
    /// leading two-char key and the [`MAX_FORM_LEN_DELTA`] byte-length window.
    fn starting_like<'a>(&'a self, word: &str) -> impl Iterator<Item = (usize, &'a Entry)> {
        let wanted = key(word);
        let wlen = word_len_u16(word);
        let lo = wlen.saturating_sub(MAX_FORM_LEN_DELTA);
        let hi = wlen.saturating_add(MAX_FORM_LEN_DELTA);
        let from = self
            .index
            .partition_point(|&(held, len, _)| (held, len) < (wanted, lo));
        self.index[from..]
            .iter()
            .take_while(move |&&(held, len, _)| held == wanted && len <= hi)
            .map(|&(_, _, at)| (at, &self.entries[at]))
    }

    /// The phrases `query` contains, in the phrase's order. A word may be
    /// written in the plural or with `-ing`/`-ed` (see [`form`]), and
    /// [`FILLERS`] may stand between two words of a phrase. Of matches that
    /// overlap, even partly, the phrase with more words wins, then the closer
    /// spelling, then the earlier one.
    // Each query word costs a binary search and the phrases sharing its key
    // within `±MAX_FORM_LEN_DELTA` bytes.
    // ponytail: words are split on non-alphanumerics, so scripts written
    // without spaces never match.
    pub fn expand(&self, query: &str) -> Expansion {
        if self.entries.is_empty() {
            return Expansion::default();
        }
        let folded = fold_text(query, self.ignore_diacritics);
        let asked: Vec<&str> = split_folded_words(&folded).collect();
        if asked.is_empty() {
            return Expansion::default();
        }
        // Fillers are judged as written: folded, "thể" would read as "the".
        let written_buf = self.ignore_diacritics.then(|| fold_text(query, false));
        let filler: Vec<bool> = match &written_buf {
            Some(buf) => {
                let written: Vec<&str> = split_folded_words(buf).collect();
                if written.len() == asked.len() {
                    written
                        .iter()
                        // "an" is also a Vietnamese word, so it stays one where the
                        // project's people type without marks.
                        .map(|&w| w != "an" && FILLERS.contains(&w))
                        .collect()
                } else {
                    vec![false; asked.len()]
                }
            }
            None => asked.iter().map(|&w| FILLERS.contains(&w)).collect(),
        };
        let mut found: Vec<(usize, usize, Form, usize, &Entry)> = Vec::new();
        for (at, &word) in asked.iter().enumerate() {
            for (entry_idx, entry) in self.starting_like(word) {
                if let Some((end, form)) = entry.read_at(&asked, &filler, at) {
                    found.push((at, end, form, entry_idx, entry));
                }
            }
        }
        if found.is_empty() {
            return Expansion::default();
        }
        if found.len() > 1 {
            found.sort_by_key(|&(at, _, form, entry_idx, entry)| {
                (Reverse(entry.words.len()), form, at, entry_idx)
            });
            if asked.len() <= 128 {
                let mut covered: u128 = 0;
                found.retain(|&(at, end, ..)| {
                    let span_mask = (!0u128 >> (128 - (end - at))) << at;
                    let free = (covered & span_mask) == 0;
                    if free {
                        covered |= span_mask;
                    }
                    free
                });
            } else {
                let mut covered = vec![false; asked.len()];
                found.retain(|&(at, end, ..)| {
                    let span = &mut covered[at..end];
                    let free = !span.contains(&true);
                    if free {
                        span.fill(true);
                    }
                    free
                });
            }
            found.sort_by_key(|&(at, ..)| at);
        }
        let mut seen: HashSet<&str> = query
            .split_whitespace()
            .map(|t| t.trim_matches(|c: char| !(c.is_alphanumeric() || c == '_')))
            .collect();
        let mut out = Expansion::default();
        let mut said = HashSet::new();
        for (.., entry) in found {
            // A phrase the query repeats is applied once.
            if !said.insert(entry.phrase.as_str()) {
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

/// Fold `text` for word matching: lowercase plus NFC (exact) or NFD with
/// combining marks stripped and `đ` folded to `d` (`strip_diacritics`).
/// ASCII inputs take a single-allocation fast path.
pub(crate) fn fold_text(text: &str, strip_diacritics: bool) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let mut normalized = String::with_capacity(text.len());
    if strip_diacritics {
        normalized.extend(text.nfd().filter(|c| !is_combining_mark(*c)));
    } else {
        normalized.extend(text.nfc());
    }
    let mut folded = normalized.to_lowercase();
    if strip_diacritics && folded.contains('đ') {
        // `đ` is a letter of its own, with no mark to decompose.
        folded = folded.replace('đ', "d");
    }
    folded
}

/// Lowercase words of `text`, composed (NFC) so that precomposed and
/// decomposed Vietnamese compare equal. An identifier (`load_user`,
/// `UserService.save`, `Store::put`) is one word, so a phrase never matches a
/// part of a name the query writes.
pub(crate) fn words(text: &str, strip_diacritics: bool) -> Vec<String> {
    words_capped(text, strip_diacritics, usize::MAX)
}

/// Split an already-folded string into borrowed words without per-word heap
/// allocations.
fn split_folded_words(folded: &str) -> impl Iterator<Item = &str> {
    folded
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.' | ':')))
        // A sentence's period or a label's colon is not part of the word.
        .map(|w| w.trim_matches(['.', ':']))
        .filter(|w| w.chars().any(char::is_alphanumeric))
}

/// Same as [`words`], allocating at most `max_words` tokens.
pub(crate) fn words_capped(text: &str, strip_diacritics: bool, max_words: usize) -> Vec<String> {
    let folded = fold_text(text, strip_diacritics);
    split_folded_words(&folded)
        .take(max_words)
        .map(str::to_owned)
        .collect()
}

/// `file` under `root`, called `what` in errors, refusing anything that could name a path outside it:
/// absolute paths, `..`, and symlinks on the way. The last component is
/// checked again when it is opened (see [`read_regular`]).
pub(crate) fn contained(root: &Path, file: &Path, what: &str) -> Result<PathBuf> {
    Ok(contained_metadata(root, file, what)?.0)
}

/// Preserve the final lstat result so directory readers need not probe twice.
pub(crate) fn contained_metadata(
    root: &Path,
    file: &Path,
    what: &str,
) -> Result<(PathBuf, std::io::Result<std::fs::Metadata>)> {
    let mut path = root.to_path_buf();
    let mut last: Option<std::io::Result<std::fs::Metadata>> = None;
    for part in file.components() {
        match part {
            Component::Normal(name) => path.push(name),
            Component::CurDir => continue,
            _ => bail!("{what} must be a path inside the project"),
        }
        // Windows reports a path below a file as missing, which would pass for
        // an absent directory; Unix says it is not a directory.
        let below_file = match &last {
            Some(Ok(parent)) => !parent.is_dir(),
            Some(Err(e)) => e.kind() == ErrorKind::NotADirectory,
            None => false,
        };
        let metadata = if below_file {
            Err(ErrorKind::NotADirectory.into())
        } else {
            path.symlink_metadata()
        };
        if metadata.as_ref().is_ok_and(|m| m.is_symlink()) {
            bail!("{what} must not go through a symlink");
        }
        last = Some(metadata);
    }
    Ok((path, last.unwrap_or_else(|| root.symlink_metadata())))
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

    fn english(json: &str, ignore_diacritics: bool) -> Terms {
        let config = TermsConfig {
            ignore_diacritics,
            ..TermsConfig::default()
        };
        Terms::parse(json, &config).unwrap()
    }

    fn applied(terms: &Terms, query: &str) -> Vec<String> {
        let expansion = terms.expand(query);
        expansion.matched.into_iter().map(|m| m.phrase).collect()
    }

    /// Whether the phrase `<declared> x` applies to a query saying `<asked> x`.
    fn reads_as(declared: &str, asked: &str) -> bool {
        let json = format!(r#"{{"terms": {{"{declared} x": "A"}}}}"#);
        !applied(&english(&json, false), &format!("{asked} x")).is_empty()
    }

    #[test]
    fn plurals_and_ing_ed_forms_read_as_the_word() {
        for pair in [
            "node nodes",
            "class classes",
            "status statuses",
            "box boxes",
            "batch batches",
            "branch branches",
            "policy policies",
            "cache caches",
            "build building",
            "render rendered",
            "approve approved",
            "approve approving",
            "use using",
            "plan planned",
            "run running",
            "set setting",
            "submit submitting",
            "visit visited",
            "open opening",
            "sync syncing",
            "fix fixed",
            "view viewing",
            "apply applied",
            "apply applying",
            "agree agreed",
            "see seeing",
            "cancel canceled",
            "cancel cancelled",
        ] {
            let (base, form) = pair.split_once(' ').unwrap();
            assert!(reads_as(base, form), "{pair}");
            assert!(reads_as(form, base), "{form} {base}");
        }
    }

    #[test]
    fn words_read_as_each_other_always_share_an_index_key() {
        // Every spelling the rules can build, for stems short enough to break it.
        let bases = [
            "use", "see", "tie", "die", "dry", "fly", "ape", "add", "ask", "run", "set", "box",
            "apply", "policy", "agree", "class", "status", "branch", "submit", "approve",
        ];
        let mut words: Vec<String> = Vec::new();
        for base in bases {
            let (cut, last) = base.split_at(base.len() - 1);
            for end in ["", "s", "es", "d", "ed", "ing"] {
                words.push(format!("{base}{end}"));
            }
            for end in ["ing", "ies", "ied"] {
                words.push(format!("{cut}{end}"));
            }
            for end in ["ed", "ing"] {
                words.push(format!("{base}{last}{end}"));
            }
        }
        let mut equated = 0;
        for a in &words {
            for b in &words {
                if form(a, b).is_some() {
                    equated += 1;
                    assert_eq!(key(a), key(b), "{a} {b}");
                }
            }
        }
        // Not vacuous: more than each word equal to itself.
        assert!(equated > words.len() + 50, "{equated}");
    }

    #[test]
    fn words_that_only_look_inflected_stay_apart() {
        for pair in [
            "str string",
            "plan planed",
            "hop hoping",
            "rat rating",
            "cod coded",
            "car caring",
            "fee feed",
            "see seed",
            "the thing",
            "br bring",
            "a as",
            "node nodees",
            // Irregular forms are declared as phrases of their own.
            "index indices",
            "child children",
            "build built",
            "send sent",
            // Neither is the other's base.
            "approved approving",
            // An identifier is a name, not an English word.
            "load_user load_users",
        ] {
            let (declared, asked) = pair.split_once(' ').unwrap();
            assert!(!reads_as(declared, asked), "{pair}");
        }
    }

    #[test]
    fn a_one_word_phrase_takes_plurals_but_not_ing_or_ed() {
        let terms = english(r#"{"terms": {"stage": "Stage"}}"#, false);
        assert_eq!(applied(&terms, "the stages"), ["stage"]);
        assert!(applied(&terms, "staging server").is_empty());
        assert!(applied(&terms, "staged rows").is_empty());
    }

    #[test]
    fn fillers_are_skipped_only_between_the_words_of_a_phrase() {
        let terms = english(r#"{"terms": {"refund order": "R", "sign in": "S"}}"#, false);
        for query in [
            "refund the orders",
            "refunded an order",
            "refund is being order",
        ] {
            assert_eq!(applied(&terms, query), ["refund order"], "{query}");
        }
        // Order is meaning, and a word that carries meaning is never skipped.
        for query in [
            "order is refunded",
            "refund and order",
            "refund not order",
            "refund of order",
        ] {
            assert!(applied(&terms, query).is_empty(), "{query}");
        }
        // At most MAX_FILLERS in a row.
        assert_eq!(applied(&terms, "refund is being the order").len(), 1);
        assert!(applied(&terms, "refund is being the a order").is_empty());
        // A phrase keeps its own words: "in" is not a filler.
        assert!(applied(&terms, "sign the form").is_empty());
        // A filler a phrase writes is still required.
        let terms = english(r#"{"terms": {"state of the art": "A"}}"#, false);
        assert_eq!(applied(&terms, "state of the art").len(), 1);
        assert!(applied(&terms, "state of art").is_empty());
    }

    #[test]
    fn folded_marks_never_turn_a_vietnamese_word_into_a_filler() {
        let json = r#"{"terms": {"khóa học": "Course"}}"#;
        let terms = english(json, true);
        // "thể" folds to "the", but it was not written as "the".
        assert!(applied(&terms, "khóa thể học").is_empty());
        assert_eq!(applied(&terms, "khoa the hoc"), ["khóa học"]);
        // "an" is a Vietnamese word, kept where marks are optional.
        assert!(applied(&terms, "khoa an hoc").is_empty());
        assert_eq!(applied(&english(json, false), "khóa an học"), ["khóa học"]);
    }

    #[test]
    fn the_closer_spelling_wins_between_equally_long_phrases() {
        let json = r#"{"terms": {"approve lesson": "Approve", "lesson script": "Script"}}"#;
        // The plural match starts earlier, the exact one still wins the overlap.
        let terms = english(json, false);
        assert_eq!(applied(&terms, "approves lesson script"), ["lesson script"]);
        // A state declared on its own beats the verb it would read as.
        let json = r#"{"terms": {"approve lesson": "Do", "approved lesson": "State"}}"#;
        let terms = english(json, false);
        assert_eq!(applied(&terms, "approved lesson"), ["approved lesson"]);
        assert_eq!(applied(&terms, "approving lesson"), ["approve lesson"]);
        // A plural beats an -ing or -ed form.
        let json = r#"{"terms": {"sync nodes": "Plural", "synced node": "Verb"}}"#;
        let terms = english(json, false);
        assert_eq!(applied(&terms, "sync node"), ["sync nodes"]);
        // A longer phrase still beats a closer, shorter one.
        let json = r#"{"terms": {"widget": "Short", "widget node": "Long"}}"#;
        let terms = english(json, false);
        assert_eq!(applied(&terms, "widget nodes"), ["widget node"]);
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

    #[test]
    fn load_cached_reuses_arc_and_invalidates_on_edit_delete_and_symlink() {
        let root = std::env::temp_dir().join(format!(
            "cg-terms-cached-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let index = root.join(".rem-graph");
        std::fs::create_dir_all(&index).unwrap();
        let path = index.join(FILE_NAME);
        std::fs::write(&path, TABLE).unwrap();

        let first = Terms::load_cached(None, &root, &index).unwrap();
        let second = Terms::load_cached(None, &root, &index).unwrap();
        assert!(Arc::ptr_eq(&first, &second), "unchanged table hits cache");
        assert!(
            first.revision.is_empty() && first.declared.is_empty(),
            "query cache skips editor-only revision and declared clones"
        );
        assert_eq!(first.expand("thanh toán").added, ["PaymentService"]);

        // Atomic replace changes inode/len/mtime and takes effect immediately.
        write_atomic(
            &index,
            FILE_NAME,
            r#"{"terms": {"thanh toán": "NewBilling"}}"#,
        )
        .unwrap();
        let third = Terms::load_cached(None, &root, &index).unwrap();
        assert!(!Arc::ptr_eq(&first, &third));
        assert_eq!(third.expand("thanh toán").added, ["NewBilling"]);

        // An edit that keeps the file, its length and its time.
        let written = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::fs::write(&path, r#"{"terms": {"thanh toán": "OldBilling"}}"#).unwrap();
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(written)
            .unwrap();
        let edited = Terms::load_cached(None, &root, &index).unwrap();
        assert_eq!(edited.expand("thanh toán").added, ["OldBilling"]);

        // A broken table fails every time, and works again once it is fixed.
        std::fs::write(&path, "{").unwrap();
        assert!(Terms::load_cached(None, &root, &index).is_err());
        assert!(Terms::load_cached(None, &root, &index).is_err());
        std::fs::write(&path, TABLE).unwrap();
        let fixed = Terms::load_cached(None, &root, &index).unwrap();
        assert_eq!(fixed.expand("thanh toán").added, ["PaymentService"]);

        // Removing the default table yields an empty table immediately.
        std::fs::remove_file(&path).unwrap();
        let empty = Terms::load_cached(None, &root, &index).unwrap();
        assert!(empty.entries.is_empty());

        // Swapping in a symlink must still fail closed even after a prior hit.
        #[cfg(unix)]
        {
            let outside = root.join("outside.json");
            std::fs::write(&outside, TABLE).unwrap();
            std::os::unix::fs::symlink(&outside, &path).unwrap();
            assert!(Terms::load_cached(None, &root, &index).is_err());
        }

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_table_cache_drops_the_least_recently_used() {
        let key = |n: usize| CacheKey {
            path: PathBuf::from(format!("{n}")),
            ignore_diacritics: false,
            explore_note: false,
        };
        let mut cache = TermsCache::default();
        for n in 0..MAX_CACHED_TABLES {
            cache.put(key(n), "{}".into(), Arc::default());
        }
        assert!(cache.get(&key(0), "{}").is_some());
        cache.put(key(MAX_CACHED_TABLES), "{}".into(), Arc::default());
        assert_eq!(cache.0.len(), MAX_CACHED_TABLES);
        assert!(cache.get(&key(0), "{}").is_some(), "used last, kept");
        assert!(cache.get(&key(1), "{}").is_none(), "used least, dropped");
        // The same table again replaces its entry; other text is no hit.
        cache.put(key(0), "{ }".into(), Arc::default());
        assert_eq!(cache.0.len(), MAX_CACHED_TABLES);
        assert!(cache.get(&key(0), "{}").is_none());
        cache.forget(&key(0));
        assert_eq!(cache.0.len(), MAX_CACHED_TABLES - 1);
    }

    #[test]
    fn expand_preserves_table_order_tie_break_across_word0_length_buckets() {
        // Both phrases match "plan order" with Form::Verb at position 0 and
        // same word count (2), while word 0 lengths differ ("planning"=8 vs
        // "planned"=7, so "planned" sorts earlier in the `(key, len)` index).
        // The earlier entry in table order must still win.
        let json = r#"{"terms": {"planning order": "First", "planned order": "Second"}}"#;
        let terms = Terms::parse(json, &TermsConfig::default()).unwrap();
        assert_eq!(terms.expand("plan order").added, ["First"]);
    }

    #[test]
    fn expand_handles_queries_over_128_words_and_three_way_clashes() {
        let json = r#"{"terms": {"Sign Up": "A", "sign  up": "B", "sign-up": "C", "target phrase": "Hit"}}"#;
        let terms = Terms::parse(json, &TermsConfig::default()).unwrap();
        assert_eq!(terms.clashes, 1);
        assert_eq!(terms.warnings.len(), 2);
        assert!(terms.expand("sign up").matched.is_empty());

        let mut long_query = "filler ".repeat(140);
        long_query.push_str("target phrase tail");
        assert_eq!(terms.expand(&long_query).added, ["Hit"]);
    }
}
