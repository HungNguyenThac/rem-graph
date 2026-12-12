//! Semantic seeding for `explore` (design R-AUTO, D16).
//!
//! A query is classified first. A bag of names the index defines takes the
//! graph path unchanged. Anything else (natural language, or names mixed with
//! prose) is located by Semble's hybrid search over the stored chunks, and the
//! symbols those chunks cover become the roots the graph path traces from.
//! The names the query spells exactly fill only the slots the chunks leave.
//!
//! A query reads the store on demand: one pass over the embeddings, the
//! postings of its own terms and the locations of its candidates, read once
//! even when the search goes deeper, so every query sees what the last sync
//! committed. Only the server sessions share (the project daemon, an HTTP
//! server) keeps anything between queries: the embeddings, brought up to
//! date when the stored chunks move ([`share_embeddings_in_memory`]) by
//! reading the chunks written since. Postings and
//! locations are never held. Without a model the search runs on
//! BM25 and Semble's ranking alone. With `REM_GRAPH_SEMANTIC=0` or without
//! chunks, no seed is produced and explore answers exactly as the graph-only
//! build did.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::Path;

use rem_graph_core::file_class::is_test_file;
use rem_graph_core::types::{EdgeKind, Node, NodeKind};
use rem_graph_embed::search::{ChunkMeta, Retrieval, SourceChunk};
use rem_graph_store::Store;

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
/// Chunks asked of the hybrid search: a few beyond [`SEED_LIMIT`], so a chunk
/// that maps to an already chosen symbol does not leave a slot empty.
const SEARCH_CHUNKS: usize = 10;
/// Roots one spelled name may claim. Names fill the slots the chunks leave.
const EXACT_PER_NAME: usize = 2;
/// Symbols one chunk may seed when no single symbol contains it.
const OVERLAP_CAP: usize = 3;
/// How much deeper the search goes when the best [`SEARCH_CHUNKS`] chunks name
/// too few symbols (chunks of docs or config files seed nothing).
const BACKFILL_DEPTH: usize = 4;
/// Graph neighbors of the named symbols one `rem_graph_semantic` answer lists.
const RELATED_CAP: usize = 5;
const ROUTING_LOG: &str = "routing.jsonl";
const ROUTING_LOG_MAX_BYTES: u64 = 1 << 20;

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

mod lru;
mod segment_cache;
mod single_flight;
mod source;

pub use segment_cache::{VectorStatus, VectorStatusInput, vector_status, vector_status_from_input};
pub(crate) use single_flight::{enter_cold_semantic_gate, release_cold_semantic_flight};
pub(crate) use source::chunk_source;
pub use source::{release_held_vectors, share_embeddings_in_memory};

/// Warm the process-global embedding model before taking `IndexLease` when
/// `tool_name` may run semantic search, so cold ONNX initialization never
/// holds a shared index lease past `LONG_SHARED_HOLD`.
pub(crate) fn warm_model_before_lease(tool_name: &str, semantic_root: bool) {
    let uses_semantic =
        tool_name == "rem_graph_semantic" || (tool_name == "rem_graph_explore" && semantic_root);
    if uses_semantic && rem_graph_watch::chunks::semantic_enabled() {
        let _ = rem_graph_watch::chunks::semantic_model();
    }
}

fn or_empty<T, E: std::fmt::Display>(read: Result<Vec<T>, E>, what: &str) -> Vec<T> {
    read.unwrap_or_else(|error| {
        tracing::warn!(%error, "semantic search: cannot read {what}");
        Vec::new()
    })
}

/// One seed with where it came from, for the routing log.
#[derive(Debug, Clone)]
pub(crate) struct Seed {
    pub node: Node,
    /// 1-based rank among the seeds.
    pub rank: usize,
}

/// The symbols a chunk covers, among the definitions explore treats as
/// meaningful roots (`is_meaningful_kind`). A file with no such definition
/// falls back to its scopes with a body (module, namespace), so a located file
/// never drops out while it has code; a one-line declaration such as Kotlin's
/// `package` is no scope and never seeds. Both tiers place the same way: see
/// [`place`].
pub(crate) fn chunk_nodes(chunk: &ChunkMeta, in_file: &[Node]) -> Vec<Node> {
    let found = place(chunk, in_file, &|n| {
        crate::engine::is_meaningful_kind(n.kind)
    });
    if !found.is_empty() {
        return found;
    }
    place(chunk, in_file, &|n| {
        matches!(n.kind, NodeKind::Module | NodeKind::Namespace) && n.end_line > n.start_line
    })
}

/// Of the nodes `eligible` admits: the smallest one containing all the
/// chunk's lines, or else the first few that start inside it, or else the
/// nearest one in its file (a doc comment or top-level code still locates the
/// file).
fn place(chunk: &ChunkMeta, in_file: &[Node], eligible: &dyn Fn(&Node) -> bool) -> Vec<Node> {
    let (start, end) = (chunk.start_line as i64, chunk.end_line as i64);
    let candidates = || in_file.iter().filter(|n| eligible(n));
    let containing = candidates()
        .filter(|n| n.start_line <= start && n.end_line >= end)
        .min_by_key(|n| (n.end_line - n.start_line, n.start_line, n.id.as_str()));
    if let Some(n) = containing {
        return vec![n.clone()];
    }
    let mut inside: Vec<&Node> = candidates()
        .filter(|n| n.start_line >= start && n.start_line <= end)
        .collect();
    inside.sort_by_key(|n| (n.start_line, n.start_column, n.id.as_str()));
    if !inside.is_empty() {
        return inside.into_iter().take(OVERLAP_CAP).cloned().collect();
    }
    // Nearest by line gap; a symbol after the chunk wins a tie, since a
    // comment usually documents what follows it.
    candidates()
        .min_by_key(|n| {
            let before = n.end_line < start;
            let gap = if before {
                start - n.end_line
            } else {
                n.start_line - end
            };
            (gap, before, n.start_line, n.id.as_str())
        })
        .cloned()
        .into_iter()
        .collect()
}

/// Roots for an nl/mixed query: the symbols of the best chunks, one per chunk
/// in rank order before any chunk gets a second; when they name too few (chunks
/// of docs or config files name none), a search [`BACKFILL_DEPTH`] times deeper
/// fills the rest the same way, leaving the best chunks' order and slots
/// unchanged; then the exact names in the slots left. Deduplicated, at most
/// [`SEED_LIMIT`]. The hybrid ranking already lifts the definition of a name the
/// query spells (G0, design T6). Empty when there is nothing to search with, so
/// the caller keeps the graph path.
pub(crate) fn seeds(
    store: &Store,
    query: &str,
    names: &[String],
    encode: &dyn Fn(&str) -> Vec<f32>,
    content: &dyn Fn(&str, usize, usize) -> Option<String>,
) -> Vec<Seed> {
    let Some(source) = chunk_source(store) else {
        return Vec::new();
    };
    // One read of the store serves both depths below.
    let mut retrieval = Retrieval::new(&source, query, &encode(query));
    let mut search = |top_k| {
        retrieval.top(top_k, &|c| {
            content(&c.meta.file_path, c.meta.start_line, c.meta.end_line)
        })
    };
    let ranked = search(SEARCH_CHUNKS);
    if ranked.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<Node> = Vec::new();
    let push = |node: Node, out: &mut Vec<Node>| {
        if out.len() < SEED_LIMIT && !out.iter().any(|n| n.id == node.id) {
            out.push(node);
        }
    };
    let mut by_file: HashMap<String, Vec<Node>> = HashMap::new();
    let mut seed_from = |chunks: &[(SourceChunk, f64)], out: &mut Vec<Node>| {
        let mut per_chunk: Vec<Vec<Node>> = Vec::new();
        for (found, _) in chunks {
            let chunk = &found.meta;
            let in_file = by_file.entry(chunk.file_path.clone()).or_insert_with(|| {
                store
                    .nodes_by_file_path(&chunk.file_path)
                    .unwrap_or_default()
            });
            per_chunk.push(chunk_nodes(chunk, in_file));
        }
        for node in round_robin(per_chunk) {
            push(node, out);
        }
    };
    seed_from(&ranked, &mut out);
    if out.len() < SEED_LIMIT && ranked.len() == SEARCH_CHUNKS {
        // The chunks already seeded come back too and add nothing: every
        // symbol of theirs is a root by now.
        seed_from(&search(SEARCH_CHUNKS * BACKFILL_DEPTH), &mut out);
    }
    for name in names {
        for node in exact_nodes(store, name) {
            push(node, &mut out);
        }
    }
    out.into_iter()
        .enumerate()
        .map(|(i, node)| Seed { node, rank: i + 1 })
        .collect()
}

/// The definitions of a name the query spells: at most [`EXACT_PER_NAME`], one
/// outside test files before one in them.
fn exact_nodes(store: &Store, name: &str) -> Vec<Node> {
    let mut exact = store.nodes_by_name(lookup_name(name)).unwrap_or_default();
    exact.sort_by(|a, b| {
        (
            is_test_file(&a.file_path),
            a.file_path.as_str(),
            a.start_line,
            a.id.as_str(),
        )
            .cmp(&(
                is_test_file(&b.file_path),
                b.file_path.as_str(),
                b.start_line,
                b.id.as_str(),
            ))
    });
    exact.truncate(EXACT_PER_NAME);
    exact
}

/// A symbol the graph ties to a name the query spells.
#[derive(Debug, Clone)]
pub(crate) struct Related {
    pub node: Node,
    /// The spelled name it is tied to.
    pub of: String,
}

/// What the graph adds to a located answer: the definitions one edge away
/// (any kind but `contains`, either direction) from the symbols the query
/// names, which a chunk ranking does not reach from the name alone. Most
/// edges to the named symbol first, then its own file, then position; without
/// those a `shown` chunk already holds, at most [`RELATED_CAP`]. Empty for a
/// query that names nothing.
pub(crate) fn related(store: &Store, names: &[String], shown: &[ChunkMeta]) -> Vec<Related> {
    let mut found: Vec<(std::cmp::Reverse<usize>, bool, Related)> = Vec::new();
    for name in names {
        let named = exact_nodes(store, name);
        let ids: Vec<String> = named.iter().map(|n| n.id.clone()).collect();
        let mut edges: HashMap<String, usize> = HashMap::new();
        let ends = or_empty(
            store.outgoing_edges_from(&ids, &[]),
            "edges of a named symbol",
        )
        .into_iter()
        .map(|e| (e.kind, e.target))
        .chain(
            or_empty(
                store.incoming_edges_to(&ids, &[]),
                "edges to a named symbol",
            )
            .into_iter()
            .map(|e| (e.kind, e.source)),
        );
        for (kind, other) in ends {
            if kind != EdgeKind::Contains && !ids.contains(&other) {
                *edges.entry(other).or_default() += 1;
            }
        }
        let others: Vec<String> = edges.keys().cloned().collect();
        for (id, node) in store.nodes_by_ids(&others).unwrap_or_default() {
            if crate::engine::is_meaningful_kind(node.kind) {
                let away = !named.iter().any(|n| n.file_path == node.file_path);
                let of = name.clone();
                found.push((std::cmp::Reverse(edges[&id]), away, Related { node, of }));
            }
        }
    }
    found.sort_by(|a, b| {
        let place = |r: &Related| {
            (
                r.node.file_path.clone(),
                r.node.start_line,
                r.node.id.clone(),
            )
        };
        (a.0, a.1, place(&a.2)).cmp(&(b.0, b.1, place(&b.2)))
    });
    let mut out: Vec<Related> = Vec::new();
    for (_, _, related) in found {
        let node = &related.node;
        let held = shown.iter().any(|c| {
            c.file_path == node.file_path
                && c.start_line as i64 <= node.start_line
                && node.start_line <= c.end_line as i64
        });
        if !held && out.len() < RELATED_CAP && !out.iter().any(|r| r.node.id == node.id) {
            out.push(related);
        }
    }
    out
}

/// Each chunk's first symbol in chunk order, then each one's second, and so
/// on, so one wide chunk cannot take the slots of the chunks ranked after it.
fn round_robin(per_chunk: Vec<Vec<Node>>) -> impl Iterator<Item = Node> {
    let rounds = per_chunk.iter().map(Vec::len).max().unwrap_or(0);
    let mut columns: Vec<_> = per_chunk.into_iter().map(Vec::into_iter).collect();
    (0..rounds).flat_map(move |_| {
        columns
            .iter_mut()
            .filter_map(Iterator::next)
            .collect::<Vec<_>>()
    })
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

/// The query's BM25 terms (deduplicated, in query order) that the chunk's
/// sparse text holds, as the index tokenized it: the content plus its path.
/// Empty means the hit came from the embedding and the ranking boosts alone.
pub(crate) fn matched_terms(query_terms: &[String], content: &str, file_path: &str) -> Vec<String> {
    use rem_graph_embed::bm25::{enrich_for_bm25, tokenize};
    let held: HashSet<String> = tokenize(&enrich_for_bm25(content, file_path))
        .into_iter()
        .collect();
    query_terms
        .iter()
        .filter(|t| held.contains(*t))
        .cloned()
        .collect()
}

/// Append one routing record to `<index dir>/routing.jsonl`, never sent
/// anywhere. The file rotates to `routing.jsonl.1` past 1 MiB. Failures are
/// ignored: the log must never fail a query.
pub(crate) fn log_route(
    index_dir: &Path,
    route: Route,
    tokens: usize,
    name_ratio: f64,
    seeds: usize,
) {
    let path = index_dir.join(ROUTING_LOG);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > ROUTING_LOG_MAX_BYTES) {
        let _ = std::fs::rename(&path, index_dir.join(format!("{ROUTING_LOG}.1")));
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let record = serde_json::json!({
        "ts": ts,
        "route": match route { Route::Symbol => "symbol", Route::Nl => "nl" },
        "tokens": tokens,
        "nameRatio": name_ratio,
        "seeds": seeds,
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
    use std::path::PathBuf;

    fn classify_with(query: &str, defined: &[&str]) -> Classified {
        classify(query, &|name| defined.contains(&name))
    }

    #[test]
    fn matched_terms_are_the_query_terms_the_chunk_holds() {
        let query: Vec<String> = rem_graph_embed::bm25::tokenize("MAP-REG-01 registry duplicate")
            .into_iter()
            .collect();
        let content = "it('MAP-REG-01 rejects duplicate keys', () => {});";
        assert_eq!(
            matched_terms(
                &query,
                content,
                "apps/x/__tests__/lesson-renderer-registry.spec.ts"
            ),
            ["map", "reg", "registry", "duplicate", "map-reg-01"],
            "content terms, the path's `registry`, and the whole code"
        );
        assert!(matched_terms(&query, "const unrelated = 1;", "a/b.ts").is_empty());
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

    use rem_graph_core::types::{FileRecord, Language};
    use rem_graph_store::ChunkRow;

    /// A store in a file of its own, removed on drop; shared with the
    /// tests of [`super::source`].
    pub(super) struct Db {
        pub(super) store: Store,
        pub(super) path: PathBuf,
    }

    impl Drop for Db {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    pub(super) fn db(name: &str) -> Db {
        let path = std::env::temp_dir().join(format!(
            "rem-graph-seeds-{name}-{}-{:?}.db",
            std::process::id(),
            std::time::SystemTime::now()
        ));
        let store = Store::open(&path).unwrap();
        // As a finished rebuild stamps it: held embeddings are brought
        // forward only within one build.
        store
            .set_project_metadata(rem_graph_store::EXTRACTION_VERSION_KEY, "1")
            .unwrap();
        Db { store, path }
    }

    pub(super) fn record(path: &str, hash: &str) -> FileRecord {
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

    pub(super) fn node(name: &str, file: &str, start: i64, end: i64, kind: NodeKind) -> Node {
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
        let mut vec = vec![0.0; rem_graph_embed::DIM];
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
            let mut v = vec![0.0; rem_graph_embed::DIM];
            v[0] = 1.0;
            v
        };
        seeds(&db.store, query, &[], &encode, &|_, _, _| None)
            .into_iter()
            .map(|s| s.node.name)
            .collect()
    }

    #[test]
    fn related_lists_the_graph_neighbors_of_a_spelled_name() {
        let mut db = db("related");
        for path in ["a.rs", "b.rs"] {
            db.store.upsert_file(&record(path, "h")).unwrap();
        }
        let named = node("runJob", "a.rs", 10, 20, NodeKind::Function);
        let inner = node("local", "a.rs", 12, 12, NodeKind::Variable);
        let twice = node("farTwice", "b.rs", 1, 5, NodeKind::Function);
        let near = node("nearOnce", "a.rs", 30, 40, NodeKind::Function);
        let caller = node("callsIt", "b.rs", 50, 60, NodeKind::Function);
        let shown = node("alreadyShown", "b.rs", 70, 80, NodeKind::Function);
        let nodes = [&named, &inner, &twice, &near, &caller, &shown];
        db.store.upsert_nodes(&nodes.map(|n| n.clone())).unwrap();
        let edge = |source: &Node, target: &Node, kind, line| rem_graph_core::types::Edge {
            id: None,
            source: source.id.clone(),
            target: target.id.clone(),
            kind,
            metadata: None,
            line: Some(line),
            col: None,
            provenance: None,
        };
        db.store
            .insert_edges(&[
                edge(&named, &inner, EdgeKind::Contains, 12),
                edge(&named, &twice, EdgeKind::Calls, 13),
                edge(&named, &twice, EdgeKind::Calls, 14),
                edge(&named, &near, EdgeKind::References, 15),
                edge(&caller, &named, EdgeKind::Calls, 55),
                edge(&named, &shown, EdgeKind::Calls, 16),
            ])
            .unwrap();
        let chunk = ChunkMeta {
            file_path: "b.rs".into(),
            start_line: 65,
            end_line: 75,
        };
        let names = |query: &[&str]| -> Vec<String> {
            let query: Vec<String> = query.iter().map(|n| (*n).to_string()).collect();
            related(&db.store, &query, std::slice::from_ref(&chunk))
                .into_iter()
                .map(|r| format!("{}<{}", r.node.name, r.of))
                .collect()
        };
        // Most edges first, then the named symbol's own file, then position;
        // never what it contains, nor what a returned chunk already holds.
        assert_eq!(
            names(&["runJob"]),
            ["farTwice<runJob", "nearOnce<runJob", "callsIt<runJob"]
        );
        assert!(names(&[]).is_empty());
        assert!(names(&["noSuchName"]).is_empty());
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
        // G0 (T6): a chunk with no symbol of its own (a doc comment, a module
        // docstring, top-level code) still locates its file, through the
        // nearest symbol; the file node never seeds.
        assert_eq!(names(chunk(55, 58)), ["Outer"]);
        let doc_then_fn = [
            node("b.rs", "b.rs", 1, 40, NodeKind::File),
            node("after", "b.rs", 20, 30, NodeKind::Function),
        ];
        let lead = ChunkMeta {
            file_path: "b.rs".into(),
            start_line: 1,
            end_line: 5,
        };
        let got: Vec<_> = chunk_nodes(&lead, &doc_then_fn)
            .into_iter()
            .map(|n| n.name)
            .collect();
        assert_eq!(got, ["after"]);
        // Equally near on both sides: the symbol after the chunk, which a
        // comment usually documents.
        let between = [
            node("above", "d.rs", 5, 7, NodeKind::Function),
            node("below", "d.rs", 15, 20, NodeKind::Function),
        ];
        let gap = ChunkMeta {
            file_path: "d.rs".into(),
            start_line: 10,
            end_line: 12,
        };
        let got: Vec<_> = chunk_nodes(&gap, &between)
            .into_iter()
            .map(|n| n.name)
            .collect();
        assert_eq!(got, ["below"]);
        let only_file = [node("c.rs", "c.rs", 1, 40, NodeKind::File)];
        assert!(
            chunk_nodes(&lead, &only_file).is_empty(),
            "the file node never seeds"
        );
    }

    /// A seed is a root the agent reads and the graph traces, so it is one of
    /// the kinds explore treats as a meaningful root (`is_meaningful_kind`):
    /// never a package/namespace line, a module, a parameter or an enum member.
    /// OkHttp's `ConnectInterceptor.kt` chunk opens on `package …` (a one-line
    /// namespace node) before the object it is about.
    #[test]
    fn only_meaningful_symbols_seed() {
        let kt = [
            node(
                "okhttp3.internal.connection",
                "C.kt",
                17,
                17,
                NodeKind::Namespace,
            ),
            node("chain", "C.kt", 31, 31, NodeKind::Parameter),
            node("ConnectInterceptor", "C.kt", 30, 60, NodeKind::Class),
            node("m", "C.kt", 1, 90, NodeKind::Module),
        ];
        let chunk = ChunkMeta {
            file_path: "C.kt".into(),
            start_line: 17,
            end_line: 36,
        };
        let got: Vec<_> = chunk_nodes(&chunk, &kt)
            .into_iter()
            .map(|n| n.name)
            .collect();
        assert_eq!(got, ["ConnectInterceptor"]);
        let only_scaffolding = [
            node("pkg", "D.kt", 1, 1, NodeKind::Namespace),
            node("RED", "D.kt", 3, 3, NodeKind::EnumMember),
        ];
        let head = ChunkMeta {
            file_path: "D.kt".into(),
            start_line: 1,
            end_line: 5,
        };
        assert!(chunk_nodes(&head, &only_scaffolding).is_empty());
    }

    /// A file whose only definitions are scopes with a body (Rails'
    /// `rails/rack.rb`: `module Rails; module Rack; autoload …`) keeps its
    /// place among the roots through its scopes, placed by the same rule as
    /// definitions; a file with a real definition never seeds a scope.
    #[test]
    fn a_file_of_scopes_alone_seeds_its_scopes() {
        // As indexed (G0, T6): the chunk is the whole file, opening on a
        // magic comment, so no scope contains it.
        let rb = [
            node("rack.rb", "rack.rb", 1, 9, NodeKind::File),
            node("Rails", "rack.rb", 3, 8, NodeKind::Module),
            node("Rack", "rack.rb", 4, 7, NodeKind::Module),
        ];
        let names = |start, end| -> Vec<String> {
            let chunk = ChunkMeta {
                file_path: "rack.rb".into(),
                start_line: start,
                end_line: end,
            };
            chunk_nodes(&chunk, &rb)
                .into_iter()
                .map(|n| n.name)
                .collect()
        };
        assert_eq!(names(1, 8), ["Rails", "Rack"]);
        assert_eq!(names(5, 6), ["Rack"], "the smallest scope holding it");
    }

    #[test]
    fn every_located_chunk_gets_a_root_before_any_gets_a_second() {
        let n = |name: &str| node(name, "a.rs", 1, 1, NodeKind::Function);
        let per_chunk = vec![
            vec![n("a1"), n("a2"), n("a3")],
            vec![n("b1")],
            vec![n("c1"), n("c2")],
        ];
        let got: Vec<_> = round_robin(per_chunk).map(|n| n.name).collect();
        assert_eq!(got, ["a1", "b1", "c1", "a2", "c2", "a3"]);
    }

    #[test]
    fn exact_names_in_test_files_come_last() {
        let mut db = db("tests-last");
        for path in ["a_test.rs", "tests/b.rs", "src/z.rs"] {
            db.store.upsert_file(&record(path, "h")).unwrap();
            db.store
                .upsert_nodes(&[node("shared", path, 1, 3, NodeKind::Function)])
                .unwrap();
        }
        add_file(&mut db, "y.rs", "h", "evictCache", "evict");
        let encode = |_: &str| vec![0.0; rem_graph_embed::DIM];
        let got = seeds(
            &db.store,
            "evict shared_x",
            &["shared".to_string()],
            &encode,
            &|_, _, _| None,
        );
        let first_shared = got.iter().find(|s| s.node.name == "shared").unwrap();
        assert_eq!(first_shared.node.file_path, "src/z.rs", "{got:?}");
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
    fn seeds_are_capped_and_ranked_from_one() {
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
        let encode = |_: &str| vec![0.0; rem_graph_embed::DIM];
        let got = seeds(
            &db.store,
            "evict f11_x",
            &["f11".to_string()],
            &encode,
            &|_, _, _| None,
        );
        assert_eq!(got.len(), SEED_LIMIT);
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
        let encode = |_: &str| vec![0.0; rem_graph_embed::DIM];
        let got = seeds(
            &db.store,
            "evict shared_x",
            &["shared".to_string()],
            &encode,
            &|_, _, _| None,
        );
        let names: Vec<_> = got.iter().map(|s| s.node.name.as_str()).collect();
        // G0 (T6): the hybrid ranking already lifts a named symbol's
        // definition; spelled names only fill the slots the chunks leave.
        assert_eq!(names[0], "evictCache", "{names:?}");
        assert_eq!(
            names.iter().filter(|n| **n == "shared").count(),
            EXACT_PER_NAME
        );
        assert!(names.contains(&"evictCache"), "{names:?}");
    }

    #[test]
    fn chunks_that_name_no_symbol_leave_room_for_deeper_ones() {
        let mut db = db("backfill");
        // Ten doc files fill the first search (equal scores, earlier paths)
        // and hold no symbol; only the deeper search reaches the chunk that
        // names a function.
        for i in 0..SEARCH_CHUNKS {
            let path = format!("doc{i}.md");
            db.store.upsert_file(&record(&path, "h")).unwrap();
            let mut vec = vec![0.0; rem_graph_embed::DIM];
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

    #[test]
    fn no_chunks_means_no_seeds() {
        let db = db("empty");
        assert!(seed_names(&db, "evict").is_empty());
    }

    #[test]
    fn the_routing_log_contains_no_prompt() {
        let dir = std::env::temp_dir().join(format!("rem-graph-routing-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        log_route(&dir, Route::Nl, 2, 0.0, 0);
        let line = std::fs::read_to_string(dir.join(ROUTING_LOG)).unwrap();
        let record: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
        assert!(record.get("query").is_none());
        assert!(line.len() < 1_000, "{} bytes", line.len());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn line_spans_are_inclusive_and_one_based() {
        assert_eq!(line_span("a\nb\nc\nd", 2, 3), "b\nc");
        assert_eq!(line_span("a\nb", 2, 9), "b");
    }
}
