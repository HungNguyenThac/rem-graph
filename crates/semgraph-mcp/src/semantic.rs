//! Semantic seeding for `explore` (design R-AUTO, D16).
//!
//! A query is classified first. A bag of names the index defines takes the
//! graph path unchanged. Anything else (natural language, or names mixed with
//! prose) is located by Semble's hybrid search over the stored chunks, and the
//! symbols those chunks cover become the roots the graph path traces from.
//! The names the query spells exactly stay roots ahead of them.
//!
//! The chunk index is held once per process per database and brought up to
//! date when the store's chunk revision moves, so a sync or a chunk pass is
//! seen by the next query. Only the files whose chunks changed are read again;
//! the rest are copied from the index already held, in the order a full load
//! uses, so the result searches exactly as a full load would. With `SEMGRAPH_SEMANTIC=0`, without a model, or without chunks, no
//! seed is produced and explore answers exactly as the graph-only build did.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use semgraph_core::types::{Node, NodeKind};
use semgraph_embed::search::{ChunkMeta, SearchIndex, Slot};
use semgraph_store::{ChunkRevision, ChunkSnapshot, FreshChunkFile, Store};

/// Stopwords dropped before classification (Semble `boosting.py`).
const STOPWORDS: [&str; 33] = [
    "a", "an", "and", "are", "as", "at", "be", "by", "do", "does", "for", "from", "has", "have",
    "how", "if", "in", "is", "it", "not", "of", "on", "or", "the", "to", "was", "what", "when",
    "where", "which", "who", "why", "with",
];
/// Same cap as the graph search's query terms.
const MAX_QUERY_TERMS: usize = 128;
/// Chunks asked of the hybrid search, and roots handed to the graph path (the
/// graph path's own search limit).
pub(crate) const SEED_LIMIT: usize = 8;
/// Roots one spelled name may claim, and all names together: a name defined in
/// many files must not take every slot before a located chunk gets one.
const EXACT_PER_NAME: usize = 2;
const EXACT_TOTAL: usize = SEED_LIMIT / 2;
/// Symbols one chunk may seed when no single symbol contains it.
const OVERLAP_CAP: usize = 3;
/// How much deeper the search goes when the best [`SEED_LIMIT`] chunks name
/// too few symbols (chunks of docs or config files seed nothing).
const BACKFILL_DEPTH: usize = 4;
const ROUTING_LOG: &str = "routing.jsonl";
const ROUTING_LOG_MAX_BYTES: u64 = 1 << 20;
/// Characters of the query the routing log keeps: the prompt hook passes the
/// user's whole prompt as the query, and the log is for routing, not a record
/// of what was asked.
const ROUTING_LOG_QUERY_CHARS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Route {
    /// Names only: the graph path, untouched.
    Symbol,
    /// Natural language or mixed: hybrid search seeds the graph path.
    Nl,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Classified {
    pub route: Route,
    /// Tokens that name a symbol the index defines, in query order.
    pub names: Vec<String>,
    pub tokens: usize,
    pub name_ratio: f64,
}

/// Identifier-shaped: an uppercase letter after the first character, `_`, a
/// digit, `.` or `::`. A plain lowercase word never counts as a name.
fn identifier_shaped(token: &str) -> bool {
    token.chars().skip(1).any(char::is_uppercase)
        || token.contains(['_', '.'])
        || token.contains("::")
        || token.chars().any(|c| c.is_ascii_digit())
}

/// The token without surrounding punctuation (quotes, backticks, `()`, `?`).
fn trim_token(token: &str) -> &str {
    token.trim_matches(|c: char| !(c.is_alphanumeric() || c == '_'))
}

/// The name a token is looked up by: the last segment of a qualified name.
fn lookup_name(token: &str) -> &str {
    token
        .rsplit(['.', ':'])
        .find(|s| !s.is_empty())
        .unwrap_or(token)
}

/// Route a query. `defines(name)` tells whether a node has exactly this name
/// (case-sensitive). At least half the non-stopword tokens being names makes
/// the query a name bag; a query with no token left also stays on the graph
/// path, which owns its own empty-query behavior.
pub(crate) fn classify(query: &str, defines: &dyn Fn(&str) -> bool) -> Classified {
    let tokens: Vec<&str> = query
        .split_whitespace()
        .map(trim_token)
        .filter(|t| !t.is_empty() && !STOPWORDS.contains(&t.to_lowercase().as_str()))
        .take(MAX_QUERY_TERMS)
        .collect();
    let mut names: Vec<String> = Vec::new();
    for t in &tokens {
        if identifier_shaped(t) && defines(lookup_name(t)) && !names.iter().any(|n| n == t) {
            names.push((*t).to_string());
        }
    }
    let named = tokens
        .iter()
        .filter(|t| names.iter().any(|n| n == *t))
        .count();
    let name_ratio = if tokens.is_empty() {
        0.0
    } else {
        named as f64 / tokens.len() as f64
    };
    Classified {
        route: if tokens.is_empty() || name_ratio >= 0.5 {
            Route::Symbol
        } else {
            Route::Nl
        },
        names,
        tokens: tokens.len(),
        name_ratio,
    }
}

/// One chunk index, as loaded at one store revision.
pub(crate) struct Loaded {
    revision: ChunkRevision,
    pub(crate) index: SearchIndex,
    /// The fresh files it holds, by path, each with its chunks in `index`.
    files: Vec<(FreshChunkFile, Range<usize>)>,
}

/// The chunk index for `db`, brought up to date when the store's chunk
/// revision moved. `None` when no chunk was ever written.
pub(crate) fn chunk_index(db: &Path, store: &Store) -> Option<Arc<Loaded>> {
    // ponytail: one index per database for the life of the process; only the
    // server's root project reaches this, so that is one in practice. Evict
    // if a long-lived process ever seeds many projects.
    static CACHE: Mutex<Option<HashMap<PathBuf, Arc<Loaded>>>> = Mutex::new(None);
    let revision = match store.chunk_revision() {
        Ok(Some(r)) => r,
        Ok(None) => return None,
        Err(error) => {
            tracing::warn!(%error, "semantic search skipped: cannot read chunk revision");
            return None;
        }
    };
    let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    let cache = cache.get_or_insert_with(HashMap::new);
    let held = cache.get(db).cloned();
    if let Some(loaded) = &held
        && loaded.revision == revision
    {
        return Some(Arc::clone(loaded));
    }
    let held_files: HashMap<&str, &(FreshChunkFile, Range<usize>)> = held
        .iter()
        .flat_map(|loaded| &loaded.files)
        .map(|entry| (entry.0.path.as_str(), entry))
        .collect();
    let is_held = |f: &FreshChunkFile| held_files.get(f.path.as_str()).is_some_and(|(h, _)| h == f);
    let snapshot = match store.fresh_chunk_update(&is_held) {
        Ok(Some(snapshot)) => snapshot,
        Ok(None) => return None,
        Err(error) => {
            tracing::warn!(%error, "semantic search skipped: cannot load chunks");
            return None;
        }
    };
    let empty = SearchIndex::default();
    let base = held.as_ref().map_or(&empty, |loaded| &loaded.index);
    let loaded = Arc::new(update(base, &held_files, snapshot));
    cache.insert(db.to_path_buf(), Arc::clone(&loaded));
    Some(loaded)
}

/// The index `snapshot` describes: held files copied from `base`, the others
/// from the rows the snapshot read, in the snapshot's (path) order.
fn update(
    base: &SearchIndex,
    held: &HashMap<&str, &(FreshChunkFile, Range<usize>)>,
    snapshot: ChunkSnapshot,
) -> Loaded {
    let ChunkSnapshot {
        revision,
        files: manifest,
        chunks,
    } = snapshot;
    let mut read: HashMap<&str, Vec<&semgraph_store::StoredChunk>> = HashMap::new();
    for c in &chunks {
        if c.vec.len() == semgraph_embed::DIM {
            read.entry(c.file_path.as_str()).or_default().push(c);
        }
    }
    let mut slots = Vec::new();
    let mut files = Vec::with_capacity(manifest.len());
    for file in manifest {
        let start = slots.len();
        match held.get(file.path.as_str()) {
            Some((h, range)) if *h == file => slots.extend(range.clone().map(Slot::Old)),
            _ => slots.extend(read.get(file.path.as_str()).into_iter().flatten().map(|c| {
                Slot::New {
                    meta: ChunkMeta {
                        file_path: c.file_path.clone(),
                        start_line: c.start_line,
                        end_line: c.end_line,
                    },
                    vec: &c.vec,
                    doc_len: c.token_count as u32,
                    terms: &c.terms,
                }
            })),
        }
        files.push((file, start..slots.len()));
    }
    Loaded {
        revision,
        index: base.rebuilt(slots),
        files,
    }
}

/// One seed with where it came from, for the routing log.
#[derive(Debug, Clone)]
pub(crate) struct Seed {
    pub node: Node,
    /// 1-based rank among the seeds.
    pub rank: usize,
}

/// The symbols a chunk covers: the smallest one containing all its lines, or
/// else the first few that start inside it.
fn chunk_nodes(chunk: &ChunkMeta, in_file: &[Node]) -> Vec<Node> {
    let seedable =
        |n: &&Node| !matches!(n.kind, NodeKind::File | NodeKind::Import | NodeKind::Export);
    let (start, end) = (chunk.start_line as i64, chunk.end_line as i64);
    let containing = in_file
        .iter()
        .filter(seedable)
        .filter(|n| n.start_line <= start && n.end_line >= end)
        .min_by_key(|n| (n.end_line - n.start_line, n.start_line, n.id.as_str()));
    if let Some(n) = containing {
        return vec![n.clone()];
    }
    let mut inside: Vec<&Node> = in_file
        .iter()
        .filter(seedable)
        .filter(|n| n.start_line >= start && n.start_line <= end)
        .collect();
    inside.sort_by_key(|n| (n.start_line, n.start_column, n.id.as_str()));
    inside.into_iter().take(OVERLAP_CAP).cloned().collect()
}

/// Roots for an nl/mixed query: the exact names first, then the symbols of
/// the best chunks, deduplicated, at most [`SEED_LIMIT`]. Empty when there is
/// nothing to search with, so the caller keeps the graph path.
pub(crate) fn seeds(
    store: &Store,
    db: &Path,
    query: &str,
    names: &[String],
    encode: &dyn Fn(&str) -> Vec<f32>,
    content: &dyn Fn(&str, usize, usize) -> Option<String>,
) -> Vec<Seed> {
    let Some(loaded) = chunk_index(db, store) else {
        return Vec::new();
    };
    if loaded.index.is_empty() {
        return Vec::new();
    }
    let index = &loaded.index;
    let query_vec = encode(query);
    let search = |top_k| {
        index.search(query, &query_vec, top_k, &|i| {
            let c = &index.chunks[i];
            content(&c.file_path, c.start_line, c.end_line)
        })
    };
    let ranked = search(SEED_LIMIT);
    if ranked.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<Node> = Vec::new();
    let push = |node: Node, out: &mut Vec<Node>| {
        if out.len() < SEED_LIMIT && !out.iter().any(|n| n.id == node.id) {
            out.push(node);
        }
    };
    for name in names {
        let mut exact = store.nodes_by_name(lookup_name(name)).unwrap_or_default();
        exact.sort_by(|a, b| {
            (a.file_path.as_str(), a.start_line, a.id.as_str()).cmp(&(
                b.file_path.as_str(),
                b.start_line,
                b.id.as_str(),
            ))
        });
        for node in exact.into_iter().take(EXACT_PER_NAME) {
            if out.len() < EXACT_TOTAL {
                push(node, &mut out);
            }
        }
    }
    let mut by_file: HashMap<&str, Vec<Node>> = HashMap::new();
    let mut seed_from = |chunks: &[(usize, f64)], out: &mut Vec<Node>| {
        for &(i, _) in chunks {
            let chunk = &index.chunks[i];
            let in_file = by_file.entry(chunk.file_path.as_str()).or_insert_with(|| {
                store
                    .nodes_by_file_path(&chunk.file_path)
                    .unwrap_or_default()
            });
            for node in chunk_nodes(chunk, in_file) {
                push(node, out);
            }
        }
    };
    seed_from(&ranked, &mut out);
    // The best chunks keep their order and their slots; only when they name
    // too few symbols does a deeper search fill the rest, skipping them.
    if out.len() < SEED_LIMIT && ranked.len() == SEED_LIMIT {
        let seen: HashSet<usize> = ranked.iter().map(|&(i, _)| i).collect();
        let deeper: Vec<(usize, f64)> = search(SEED_LIMIT * BACKFILL_DEPTH)
            .into_iter()
            .filter(|(i, _)| !seen.contains(i))
            .collect();
        seed_from(&deeper, &mut out);
    }
    out.into_iter()
        .enumerate()
        .map(|(i, node)| Seed { node, rank: i + 1 })
        .collect()
}

/// Lines `start..=end` (1-based) of `text`.
pub(crate) fn line_span(text: &str, start: usize, end: usize) -> String {
    // ponytail: Semble defines a chunk by byte span; the store keeps lines, so
    // the definition boosts see whole first/last lines. Store byte offsets if
    // that ever changes a ranking.
    text.lines()
        .skip(start.saturating_sub(1))
        .take(end + 1 - start.max(1))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Append one routing record to `<index dir>/routing.jsonl`, never sent
/// anywhere. The query is cut to [`ROUTING_LOG_QUERY_CHARS`] characters, so a
/// record stays small. The file rotates to `routing.jsonl.1` past 1 MiB. Failures are
/// ignored: the log must never fail a query.
pub(crate) fn log_route(index_dir: &Path, query: &str, classified: &Classified, seeds: usize) {
    let path = index_dir.join(ROUTING_LOG);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > ROUTING_LOG_MAX_BYTES) {
        let _ = std::fs::rename(&path, index_dir.join(format!("{ROUTING_LOG}.1")));
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let record = serde_json::json!({
        "ts": ts,
        "route": match classified.route { Route::Symbol => "symbol", Route::Nl => "nl" },
        "tokens": classified.tokens,
        "nameRatio": classified.name_ratio,
        "seeds": seeds,
        "query": query.chars().take(ROUTING_LOG_QUERY_CHARS).collect::<String>(),
    });
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(file, "{record}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classify_with(query: &str, defined: &[&str]) -> Classified {
        classify(query, &|name| defined.contains(&name))
    }

    #[test]
    fn plain_words_are_never_names_even_when_defined() {
        let c = classify_with("skip unchanged files", &["skip", "files"]);
        assert_eq!(c.route, Route::Nl);
        assert!(c.names.is_empty());
        assert_eq!(c.tokens, 3);
    }

    #[test]
    fn a_bag_of_defined_names_takes_the_graph_path() {
        let c = classify_with(
            "getGitChangedFiles getChangedFiles",
            &["getGitChangedFiles", "getChangedFiles"],
        );
        assert_eq!(c.route, Route::Symbol);
        assert_eq!(c.name_ratio, 1.0);
    }

    #[test]
    fn names_must_exist_with_the_same_case() {
        let c = classify_with("getChangedFiles", &["getchangedfiles"]);
        assert_eq!(c.route, Route::Nl);
    }

    #[test]
    fn half_names_is_a_bag_and_less_is_mixed() {
        let defined = ["runLegacy"];
        let bag = classify_with("where is `runLegacy()` called from?", &defined);
        assert_eq!(bag.route, Route::Symbol, "{bag:?}");
        assert_eq!(bag.names, ["runLegacy"]);
        let mixed = classify_with("how does runLegacy pick its target file", &defined);
        assert_eq!(mixed.route, Route::Nl);
        assert_eq!(mixed.names, ["runLegacy"]);
    }

    #[test]
    fn qualified_names_are_looked_up_by_their_last_segment() {
        let c = classify_with("Phoenix.Router", &["Router"]);
        assert_eq!(c.route, Route::Symbol);
        assert_eq!(c.names, ["Phoenix.Router"]);
    }

    #[test]
    fn a_query_of_stopwords_stays_on_the_graph_path() {
        assert_eq!(classify_with("how is it", &[]).route, Route::Symbol);
        assert_eq!(classify_with("", &[]).tokens, 0);
    }

    use semgraph_core::types::{FileRecord, Language};
    use semgraph_store::ChunkRow;

    struct Db {
        store: Store,
        path: PathBuf,
    }

    impl Drop for Db {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    fn db(name: &str) -> Db {
        let path = std::env::temp_dir().join(format!(
            "semgraph-seeds-{name}-{}-{:?}.db",
            std::process::id(),
            std::time::SystemTime::now()
        ));
        Db {
            store: Store::open(&path).unwrap(),
            path,
        }
    }

    fn record(path: &str, hash: &str) -> FileRecord {
        FileRecord {
            path: path.into(),
            content_hash: hash.into(),
            language: Language::Rust,
            size: 1,
            modified_at: 0,
            indexed_at: 0,
            node_count: 1,
            errors: vec![],
            generated: false,
        }
    }

    fn node(name: &str, file: &str, start: i64, end: i64, kind: NodeKind) -> Node {
        Node {
            id: format!("{kind:?}:{file}:{name}:{start}"),
            kind,
            name: name.into(),
            qualified_name: name.into(),
            file_path: file.into(),
            language: Language::Rust,
            start_line: start,
            end_line: end,
            start_column: 0,
            end_column: 0,
            docstring: None,
            signature: None,
            visibility: None,
            is_exported: false,
            is_async: false,
            is_static: false,
            is_abstract: false,
            decorators: Vec::new(),
            type_parameters: Vec::new(),
            return_type: None,
            updated_at: 0,
        }
    }

    /// A one-chunk file whose BM25 text is `word`, with one function over it.
    fn add_file(db: &mut Db, path: &str, hash: &str, func: &str, word: &str) {
        db.store.upsert_file(&record(path, hash)).unwrap();
        db.store
            .upsert_nodes(&[node(func, path, 1, 9, NodeKind::Function)])
            .unwrap();
        let mut vec = vec![0.0; semgraph_embed::DIM];
        vec[0] = 1.0;
        db.store
            .replace_file_chunks(
                path,
                hash,
                &[ChunkRow {
                    start_line: 2,
                    end_line: 4,
                    vec,
                    token_count: 1,
                    terms: vec![(word.into(), 1)],
                }],
            )
            .unwrap();
    }

    fn seed_names(db: &Db, query: &str) -> Vec<String> {
        let encode = |_: &str| {
            let mut v = vec![0.0; semgraph_embed::DIM];
            v[0] = 1.0;
            v
        };
        seeds(&db.store, &db.path, query, &[], &encode, &|_, _, _| None)
            .into_iter()
            .map(|s| s.node.name)
            .collect()
    }

    #[test]
    fn a_chunk_seeds_the_smallest_symbol_that_contains_it() {
        let file = [
            node("Outer", "a.rs", 1, 50, NodeKind::Class),
            node("inner", "a.rs", 10, 20, NodeKind::Method),
            node("a.rs", "a.rs", 1, 60, NodeKind::File),
            node("x", "a.rs", 30, 30, NodeKind::Variable),
            node("y", "a.rs", 31, 31, NodeKind::Variable),
        ];
        let chunk = |s, e| ChunkMeta {
            file_path: "a.rs".into(),
            start_line: s,
            end_line: e,
        };
        let names =
            |c| -> Vec<String> { chunk_nodes(&c, &file).into_iter().map(|n| n.name).collect() };
        assert_eq!(names(chunk(12, 18)), ["inner"]);
        assert_eq!(names(chunk(25, 35)), ["Outer"]);
        assert_eq!(names(chunk(25, 70)), ["x", "y"], "no symbol contains it");
        assert!(names(chunk(55, 58)).is_empty(), "the file node never seeds");
    }

    #[test]
    fn a_sync_committed_before_the_query_is_seen() {
        let mut db = db("before");
        add_file(&mut db, "a.rs", "h1", "evictCache", "evict");
        assert_eq!(seed_names(&db, "evict"), ["evictCache"]);
        // The sync and its chunk pass commit; the next query reloads.
        add_file(&mut db, "b.rs", "h1", "pruneEntries", "prune");
        assert_eq!(seed_names(&db, "prune")[0], "pruneEntries");
    }

    #[test]
    fn a_file_changed_before_its_chunk_pass_seeds_nothing_until_it_runs() {
        let mut db = db("orphan");
        add_file(&mut db, "a.rs", "h1", "evictCache", "evict");
        add_file(&mut db, "b.rs", "h1", "pruneEntries", "prune");
        assert!(seed_names(&db, "evict").contains(&"evictCache".to_string()));
        // The graph commits a.rs's new content; its old chunks no longer
        // describe the file and must not seed it.
        db.store.upsert_file(&record("a.rs", "h2")).unwrap();
        assert!(!seed_names(&db, "evict").contains(&"evictCache".to_string()));
        // Its chunk pass commits: the next query sees it again.
        add_file(&mut db, "a.rs", "h2", "evictCache", "evict");
        assert!(seed_names(&db, "evict").contains(&"evictCache".to_string()));
    }

    #[test]
    fn exact_names_lead_and_seeds_are_capped() {
        let mut db = db("names");
        for i in 0..12 {
            add_file(
                &mut db,
                &format!("f{i:02}.rs"),
                "h",
                &format!("f{i}"),
                "evict",
            );
        }
        let encode = |_: &str| vec![0.0; semgraph_embed::DIM];
        let got = seeds(
            &db.store,
            &db.path,
            "evict f11_x",
            &["f11".to_string()],
            &encode,
            &|_, _, _| None,
        );
        assert_eq!(got.len(), SEED_LIMIT);
        assert_eq!(got[0].node.name, "f11");
        assert_eq!(
            got.iter().map(|s| s.rank).collect::<Vec<_>>(),
            (1..=SEED_LIMIT).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_name_defined_everywhere_leaves_room_for_the_located_chunks() {
        let mut db = db("crowd");
        // `shared` is defined in 10 files; `evictCache` is the only chunk hit.
        for i in 0..10 {
            let path = format!("a{i}.rs");
            db.store.upsert_file(&record(&path, "h")).unwrap();
            db.store
                .upsert_nodes(&[node("shared", &path, 1, 3, NodeKind::Function)])
                .unwrap();
        }
        add_file(&mut db, "z.rs", "h", "evictCache", "evict");
        let encode = |_: &str| vec![0.0; semgraph_embed::DIM];
        let got = seeds(
            &db.store,
            &db.path,
            "evict shared_x",
            &["shared".to_string()],
            &encode,
            &|_, _, _| None,
        );
        let names: Vec<_> = got.iter().map(|s| s.node.name.as_str()).collect();
        assert_eq!(
            names.iter().filter(|n| **n == "shared").count(),
            EXACT_PER_NAME
        );
        assert!(names.contains(&"evictCache"), "{names:?}");
    }

    #[test]
    fn chunks_that_name_no_symbol_leave_room_for_deeper_ones() {
        let mut db = db("backfill");
        // Eight doc files rank first (equal scores, earlier paths) and hold
        // no symbol; the ninth chunk is the one that names a function.
        for i in 0..SEED_LIMIT {
            let path = format!("doc{i}.md");
            db.store.upsert_file(&record(&path, "h")).unwrap();
            let mut vec = vec![0.0; semgraph_embed::DIM];
            vec[0] = 1.0;
            db.store
                .replace_file_chunks(
                    &path,
                    "h",
                    &[ChunkRow {
                        start_line: 2,
                        end_line: 4,
                        vec,
                        token_count: 1,
                        terms: vec![("evict".into(), 1)],
                    }],
                )
                .unwrap();
        }
        add_file(&mut db, "z.rs", "h", "evictCache", "evict");
        assert_eq!(seed_names(&db, "evict"), ["evictCache"]);
    }

    /// `loaded` holds what a load from scratch would, and searches the same.
    fn assert_same_as_full_load(db: &Db, loaded: &Loaded) {
        let full = update(
            &SearchIndex::default(),
            &HashMap::new(),
            db.store.fresh_chunk_update(&|_| false).unwrap().unwrap(),
        );
        assert_eq!(loaded.files, full.files);
        assert_eq!(loaded.index.chunks, full.index.chunks);
        let mut v = vec![0.0; semgraph_embed::DIM];
        v[0] = 1.0;
        for q in ["evict", "prune", "trim", "flush prune", "nothing"] {
            assert_eq!(
                loaded.index.search(q, &v, 3, &|_| None),
                full.index.search(q, &v, 3, &|_| None),
                "{q}"
            );
        }
    }

    #[test]
    fn an_updated_index_matches_a_full_load() {
        let mut db = db("update");
        add_file(&mut db, "a.rs", "h1", "evictCache", "evict");
        add_file(&mut db, "b.rs", "h1", "pruneEntries", "prune");
        let first = chunk_index(&db.path, &db.store).unwrap();
        add_file(&mut db, "c.rs", "h1", "flushQueue", "flush");
        db.store.upsert_file(&record("a.rs", "h2")).unwrap();
        let updated = chunk_index(&db.path, &db.store).unwrap();
        let paths = |l: &Loaded| -> Vec<String> {
            l.index.chunks.iter().map(|c| c.file_path.clone()).collect()
        };
        assert_eq!(paths(&first), ["a.rs", "b.rs"]);
        assert_eq!(
            paths(&updated),
            ["b.rs", "c.rs"],
            "stale a.rs dropped, c.rs added"
        );
        assert_same_as_full_load(&db, &updated);
        assert_eq!(
            seed_names(&db, "prune flush"),
            ["pruneEntries", "flushQueue"]
        );
        // A held file whose chunks were replaced is read again, not copied.
        add_file(&mut db, "b.rs", "h2", "pruneEntries", "trim");
        assert_same_as_full_load(&db, &chunk_index(&db.path, &db.store).unwrap());
    }

    #[test]
    fn no_chunks_means_no_seeds() {
        let db = db("empty");
        assert!(seed_names(&db, "evict").is_empty());
    }

    #[test]
    fn the_routing_log_keeps_only_the_start_of_a_long_query() {
        let dir = std::env::temp_dir().join(format!("semgraph-routing-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let query = "é".repeat(5_000);
        log_route(&dir, &query, &classify_with(&query, &[]), 0);
        let line = std::fs::read_to_string(dir.join(ROUTING_LOG)).unwrap();
        let record: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
        assert_eq!(
            record["query"].as_str().unwrap().chars().count(),
            ROUTING_LOG_QUERY_CHARS
        );
        assert!(line.len() < 1_000, "{} bytes", line.len());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn line_spans_are_inclusive_and_one_based() {
        assert_eq!(line_span("a\nb\nc\nd", 2, 3), "b\nc");
        assert_eq!(line_span("a\nb", 2, 9), "b");
    }
}
