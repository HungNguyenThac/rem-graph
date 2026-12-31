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
use rem_graph_embed::search::{ChunkMeta, ChunkSource, Retrieval, SourceChunk};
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
pub(crate) use source::{StoreSource, chunk_source};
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
    // One read of the store serves both depths below, capped at the deepest
    // backfill depth so dense/sparse retrieval avoids sorting the whole corpus.
    let mut retrieval = Retrieval::new_capped(
        &source,
        query,
        &encode(query),
        SEARCH_CHUNKS * BACKFILL_DEPTH,
    );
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
        let missing_paths: Vec<&str> = chunks
            .iter()
            .map(|(found, _)| found.meta.file_path.as_str())
            .filter(|path| !by_file.contains_key(*path))
            .collect();
        if !missing_paths.is_empty() {
            let fetched = store
                .nodes_by_file_paths(&missing_paths)
                .unwrap_or_default();
            for path in missing_paths {
                by_file
                    .entry(path.to_owned())
                    .or_insert_with(|| fetched.get(path).cloned().unwrap_or_default());
            }
        }
        let mut per_chunk: Vec<Vec<Node>> = Vec::with_capacity(chunks.len());
        for (found, _) in chunks {
            let chunk = &found.meta;
            let in_file = by_file.get(&chunk.file_path).map_or(&[][..], Vec::as_slice);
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
    if out.len() < SEED_LIMIT && !names.is_empty() {
        let by_name = store
            .nodes_by_names(crate::flows::wanted_names(names.iter().map(String::as_str)))
            .unwrap_or_default();
        for name in names {
            if out.len() >= SEED_LIMIT {
                break;
            }
            for node in exact_nodes_from(candidates(&by_name, name), name) {
                push(node, &mut out);
            }
        }
    }
    out.into_iter()
        .enumerate()
        .map(|(i, node)| Seed { node, rank: i + 1 })
        .collect()
}

/// The nodes `name` may stand for, of those read by [`crate::flows::wanted_names`]:
/// the ones its last segment names, and the definitions named with the dots
/// themselves. Files and imports carry dots in their names too, by the
/// thousand, and define nothing.
fn candidates(by_name: &HashMap<String, Vec<Node>>, name: &str) -> Vec<Node> {
    let short = lookup_name(name);
    let whole = (short != name).then(|| by_name.get(name)).flatten();
    by_name
        .get(short)
        .into_iter()
        .flatten()
        .chain(
            whole
                .into_iter()
                .flatten()
                .filter(|n| !crate::engine::is_ambient_bookkeeping_kind(n.kind)),
        )
        .cloned()
        .collect()
}

/// The definitions of a name the query spells: at most [`EXACT_PER_NAME`], one
/// outside test files before one in them. A qualifier that fits some of them
/// rules out the others; one that fits none (a module, a file or a variable is
/// in no qualified name) rules out nothing.
fn exact_nodes_from(mut exact: Vec<Node>, name: &str) -> Vec<Node> {
    let fits = |n: &Node| crate::flows::names(name, n);
    if exact.iter().any(fits) {
        exact.retain(fits);
    }
    let cmp = |a: &Node, b: &Node| {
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
    };
    if exact.len() > EXACT_PER_NAME {
        exact.select_nth_unstable_by(EXACT_PER_NAME, cmp);
        exact.truncate(EXACT_PER_NAME);
    }
    exact.sort_by(cmp);
    exact
}

#[cfg(test)]
fn exact_nodes(store: &Store, name: &str) -> Vec<Node> {
    exact_nodes_from(
        store.nodes_by_name(lookup_name(name)).unwrap_or_default(),
        name,
    )
}

/// The definitions a `rem_graph_semantic` answer shows for the applied terms,
/// with the chunk each one starts in. A question that found something gives up
/// one result at most, its last, and none when `top_k` is 1; one that found
/// nothing is answered by definitions alone. In declared order, a name counts
/// only when the index defines it in one place, in a file the results that stay
/// do not show. When the last result already shows that file, nothing moves.
///
/// Files are read one at a time, until the room is filled.
pub(crate) fn term_definitions(
    source: &dyn ChunkSource,
    applied: &[(&str, crate::flows::Resolution)],
    ranked: &[(ChunkMeta, f64)],
    top_k: usize,
) -> Vec<(Node, ChunkMeta)> {
    let room = match (ranked.is_empty(), top_k) {
        (true, _) => top_k,
        (false, 0 | 1) => 0,
        (false, _) => 1,
    };
    if room == 0 || applied.is_empty() {
        return Vec::new();
    }
    let stay = &ranked[..ranked.len().min(top_k.saturating_sub(1))];
    let stay_files: HashSet<&str> = stay.iter().map(|(c, _)| c.file_path.as_str()).collect();
    let dropped_files: HashSet<&str> = ranked[stay.len()..]
        .iter()
        .map(|(c, _)| c.file_path.as_str())
        .collect();
    let mut chosen_files: HashSet<&str> = HashSet::with_capacity(room.min(applied.len()));
    let mut out: Vec<(Node, ChunkMeta)> = Vec::with_capacity(room.min(applied.len()));
    for (_, found) in applied {
        if out.len() == room {
            break;
        }
        if found.status != crate::flows::Status::Ok {
            continue;
        }
        // Of overloads, the longest is the implementation.
        let Some(node) = found.nodes.iter().min_by_key(|n| {
            let lines = std::cmp::Reverse(n.end_line.saturating_sub(n.start_line));
            (lines, n.start_line, n.id.as_str())
        }) else {
            continue;
        };
        let path = node.file_path.as_str();
        if stay_files.contains(path) || chosen_files.contains(path) {
            continue;
        }
        if dropped_files.contains(path) {
            break;
        }
        if let Some(chunk) = opening_chunk(source, node) {
            chosen_files.insert(path);
            out.push((node.clone(), chunk));
        }
    }
    out
}

/// The chunk holding `node`'s first line. Two may share that line, one ending
/// on it: the one with more of the definition.
fn opening_chunk(source: &dyn ChunkSource, node: &Node) -> Option<ChunkMeta> {
    let start = usize::try_from(node.start_line).ok()?;
    let end = usize::try_from(node.end_line.max(node.start_line)).ok()?;
    source
        .chunks_in(std::slice::from_ref(&node.file_path))
        .into_iter()
        .filter(|c| c.meta.start_line <= start && start <= c.meta.end_line)
        .min_by(|a, b| {
            let last = |c: &SourceChunk| c.meta.end_line.min(end);
            last(b).cmp(&last(a)).then_with(|| a.order.cmp(&b.order))
        })
        .map(|c| c.meta)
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
#[cfg(test)]
pub(crate) fn related(store: &Store, names: &[String], shown: &[ChunkMeta]) -> Vec<Related> {
    related_with_names(store, names, shown, None)
}

/// Batched implementation of [`related`]: reuses `preloaded` [`Names`] for any
/// name already resolved from the terms table, and issues at most one batched
/// lookup each for remaining names, outgoing edges, incoming edges, and
/// neighbor nodes (`O(1)` SQL round-trips instead of `O(names.len())`).
pub(crate) fn related_with_names(
    store: &Store,
    names: &[String],
    shown: &[ChunkMeta],
    preloaded: Option<(&crate::flows::Names, &HashSet<&str>)>,
) -> Vec<Related> {
    if names.is_empty() {
        return Vec::new();
    }
    let extra_names: Vec<&str> = names
        .iter()
        .map(String::as_str)
        .filter(|name| !preloaded.is_some_and(|(_, covered)| covered.contains(name)))
        .collect();
    let extra = if extra_names.is_empty() {
        HashMap::new()
    } else {
        store
            .nodes_by_names(crate::flows::wanted_names(extra_names))
            .unwrap_or_default()
    };

    let mut named_per_name: Vec<Vec<Node>> = Vec::with_capacity(names.len());
    for name in names {
        let by_name = match preloaded {
            Some((read, covered)) if covered.contains(name.as_str()) => read.by_name(),
            _ => &extra,
        };
        named_per_name.push(exact_nodes_from(candidates(by_name, name), name));
    }

    let mut all_ids: Vec<String> = Vec::new();
    let mut id_owners: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut named_ids: Vec<HashSet<&str>> = Vec::with_capacity(names.len());
    let mut named_files: Vec<HashSet<&str>> = Vec::with_capacity(names.len());
    for (idx, named) in named_per_name.iter().enumerate() {
        let mut ids_set = HashSet::with_capacity(named.len());
        let mut files_set = HashSet::with_capacity(named.len());
        for node in named {
            ids_set.insert(node.id.as_str());
            files_set.insert(node.file_path.as_str());
            let owners = id_owners.entry(node.id.as_str()).or_default();
            if owners.is_empty() {
                all_ids.push(node.id.clone());
            }
            owners.push(idx);
        }
        named_ids.push(ids_set);
        named_files.push(files_set);
    }
    if all_ids.is_empty() {
        return Vec::new();
    }

    let mut edges_per_name: Vec<HashMap<String, usize>> =
        (0..names.len()).map(|_| HashMap::new()).collect();
    for edge in or_empty(
        store.outgoing_edges_from(&all_ids, &[]),
        "edges of a named symbol",
    ) {
        if edge.kind == EdgeKind::Contains {
            continue;
        }
        if let Some(owners) = id_owners.get(edge.source.as_str()) {
            for &idx in owners {
                if !named_ids[idx].contains(edge.target.as_str()) {
                    *edges_per_name[idx].entry(edge.target.clone()).or_default() += 1;
                }
            }
        }
    }
    for edge in or_empty(
        store.incoming_edges_to(&all_ids, &[]),
        "edges to a named symbol",
    ) {
        if edge.kind == EdgeKind::Contains {
            continue;
        }
        if let Some(owners) = id_owners.get(edge.target.as_str()) {
            for &idx in owners {
                if !named_ids[idx].contains(edge.source.as_str()) {
                    *edges_per_name[idx].entry(edge.source.clone()).or_default() += 1;
                }
            }
        }
    }

    let mut all_others: Vec<String> = Vec::new();
    let mut seen_other: HashSet<&str> = HashSet::new();
    for edges in &edges_per_name {
        for other in edges.keys() {
            if seen_other.insert(other.as_str()) {
                all_others.push(other.clone());
            }
        }
    }
    if all_others.is_empty() {
        return Vec::new();
    }

    let neighbor_nodes = store.nodes_by_ids(&all_others).unwrap_or_default();
    let mut found: Vec<(std::cmp::Reverse<usize>, bool, Related)> = Vec::new();
    for (idx, edges) in edges_per_name.into_iter().enumerate() {
        for (id, count) in edges {
            if let Some(node) = neighbor_nodes.get(&id)
                && crate::engine::is_meaningful_kind(node.kind)
            {
                let away = !named_files[idx].contains(node.file_path.as_str());
                found.push((
                    std::cmp::Reverse(count),
                    away,
                    Related {
                        node: node.clone(),
                        of: names[idx].clone(),
                    },
                ));
            }
        }
    }
    found.sort_by(|a, b| {
        (
            a.0,
            a.1,
            a.2.node.file_path.as_str(),
            a.2.node.start_line,
            a.2.node.id.as_str(),
        )
            .cmp(&(
                b.0,
                b.1,
                b.2.node.file_path.as_str(),
                b.2.node.start_line,
                b.2.node.id.as_str(),
            ))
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
    fn a_qualified_name_means_the_definition_its_qualifier_fits() {
        let mut db = db("qualified");
        let mut nodes = Vec::new();
        for (path, owner) in [("a.rs", "ClassB"), ("b.rs", "ClassC"), ("c.rs", "ClassA")] {
            db.store.upsert_file(&record(path, "h")).unwrap();
            let mut method = node("issue", path, 5, 9, NodeKind::Method);
            method.qualified_name = format!("{owner}::issue");
            nodes.push(method);
        }
        db.store.upsert_nodes(&nodes).unwrap();
        let files = |store: &Store, name: &str| -> Vec<String> {
            exact_nodes(store, name)
                .into_iter()
                .map(|n| n.file_path)
                .collect()
        };
        // Its own definition, though two others come first by path.
        assert_eq!(files(&db.store, "ClassA.issue"), ["c.rs"]);
        assert_eq!(files(&db.store, "ClassA::issue"), ["c.rs"]);
        // A module or a variable is in no qualified name: the last segment
        // still locates something.
        assert_eq!(files(&db.store, "billing.issue"), ["a.rs", "b.rs"]);
        assert_eq!(files(&db.store, "issue"), ["a.rs", "b.rs"]);
        // More than `EXACT_PER_NAME` matches for a qualifier: production files
        // win over test files, deterministically in `O(N)` selection.
        let mut extra = Vec::new();
        for path in ["tests/a_test.rs", "d.rs", "e.rs"] {
            db.store.upsert_file(&record(path, "h")).unwrap();
            let mut method = node("issue", path, 5, 9, NodeKind::Method);
            method.qualified_name = "ClassA::issue".into();
            extra.push(method);
        }
        db.store.upsert_nodes(&extra).unwrap();
        assert_eq!(files(&db.store, "ClassA.issue"), ["c.rs", "d.rs"]);
    }

    #[test]
    fn related_with_preloaded_names_matches_uncached_multi_name_related() {
        let mut db = db("related-preloaded");
        for path in ["a.rs", "b.rs", "c.rs"] {
            db.store.upsert_file(&record(path, "h")).unwrap();
        }
        let mut a = node("issue", "a.rs", 10, 20, NodeKind::Method);
        a.qualified_name = "ClassA::issue".into();
        let mut b = node("issue", "b.rs", 10, 20, NodeKind::Method);
        b.qualified_name = "ClassB::issue".into();
        let shared_caller = node("dispatch", "c.rs", 1, 10, NodeKind::Function);
        let a_helper = node("helperA", "a.rs", 30, 40, NodeKind::Function);
        let b_helper = node("helperB", "b.rs", 30, 40, NodeKind::Function);
        db.store
            .upsert_nodes(&[
                a.clone(),
                b.clone(),
                shared_caller.clone(),
                a_helper.clone(),
                b_helper.clone(),
            ])
            .unwrap();
        let edge = |source: &Node, target: &Node, line| rem_graph_core::types::Edge {
            id: None,
            source: source.id.clone(),
            target: target.id.clone(),
            kind: EdgeKind::Calls,
            metadata: None,
            line: Some(line),
            col: None,
            provenance: None,
        };
        db.store
            .insert_edges(&[
                edge(&shared_caller, &a, 3),
                edge(&shared_caller, &b, 4),
                edge(&a, &a_helper, 15),
                edge(&b, &b_helper, 15),
                edge(&b, &b_helper, 16),
            ])
            .unwrap();
        let query = vec!["ClassA.issue".to_string(), "ClassB.issue".to_string()];
        let uncached = related(&db.store, &query, &[]);
        let (preloaded, _) =
            crate::declarations::resolve_terms(&db.store, ["ClassA.issue"]).unwrap();
        let covered: HashSet<&str> = HashSet::from(["ClassA.issue"]);
        let cached = related_with_names(&db.store, &query, &[], Some((&preloaded, &covered)));
        let fmt = |items: Vec<Related>| -> Vec<String> {
            items
                .into_iter()
                .map(|r| format!("{}<{}", r.node.name, r.of))
                .collect()
        };
        assert_eq!(fmt(cached), fmt(uncached));
        // `b_helper` has 2 edges to `ClassB.issue`; `dispatch` ties at 1 edge
        // each so the earlier name `ClassA.issue` wins its `of`.
        assert_eq!(
            fmt(related(&db.store, &query, &[])),
            [
                "helperB<ClassB.issue",
                "helperA<ClassA.issue",
                "dispatch<ClassA.issue",
            ]
        );
    }

    /// What the terms add to `shown`, as `name path:start-end`, over an index of
    /// these chunks.
    fn added(
        chunks: &[(&str, usize, usize)],
        applied: &[(crate::flows::Status, &[Node])],
        shown: &[(&str, usize, usize)],
        top_k: usize,
    ) -> Vec<String> {
        let meta = |&(path, start_line, end_line): &(&str, usize, usize)| ChunkMeta {
            file_path: path.into(),
            start_line,
            end_line,
        };
        let mut index = rem_graph_embed::search::SearchIndex::default();
        for chunk in chunks {
            index.push(meta(chunk), &[1.0], 1, &[]);
        }
        let applied: Vec<_> = applied
            .iter()
            .map(|&(status, nodes)| {
                let nodes = nodes.to_vec();
                ("declared", crate::flows::Resolution { status, nodes })
            })
            .collect();
        let ranked: Vec<_> = shown.iter().map(|c| (meta(c), 1.0)).collect();
        term_definitions(&index, &applied, &ranked, top_k)
            .into_iter()
            .map(|(n, c)| format!("{} {}:{}-{}", n.name, c.file_path, c.start_line, c.end_line))
            .collect()
    }

    #[test]
    fn a_name_with_a_dot_of_its_own_is_a_definition_too() {
        let mut db = db("dotted");
        let nodes = [
            node("app.init", "a.rs", 1, 9, NodeKind::Function),
            node("run", "b.rs", 1, 9, NodeKind::Function),
            // A file and an import are named with dots, and define nothing.
            node("app.init", "c.rs", 1, 9, NodeKind::File),
            node("app.init", "d.rs", 1, 1, NodeKind::Import),
        ];
        db.store.upsert_nodes(&nodes).unwrap();
        db.store
            .insert_edges(&[rem_graph_core::types::Edge {
                id: None,
                source: nodes[1].id.clone(),
                target: nodes[0].id.clone(),
                kind: EdgeKind::Calls,
                metadata: None,
                line: Some(2),
                col: None,
                provenance: None,
            }])
            .unwrap();
        let name = "app.init".to_string();
        let preloaded = crate::flows::Names::read(&db.store, [name.as_str()]).unwrap();
        let covered = HashSet::from([name.as_str()]);
        for preloaded in [None, Some((&preloaded, &covered))] {
            let found = related_with_names(&db.store, std::slice::from_ref(&name), &[], preloaded);
            let found: Vec<_> = found.iter().map(|r| r.node.name.as_str()).collect();
            assert_eq!(found, ["run"], "preloaded: {}", preloaded.is_some());
        }
    }

    #[test]
    fn a_term_takes_one_result_for_the_first_definition_not_shown() {
        use crate::flows::Status::{Ambiguous, Missing, Ok};
        let f = |name: &str, file: &str| [node(name, file, 12, 20, NodeKind::Function)];
        let (a, b, c, bare) = (
            f("a", "a.rs"),
            f("b", "b.rs"),
            f("c", "c.rs"),
            f("d", "d.rs"),
        );
        let chunks = [
            ("a.rs", 1, 9),
            ("a.rs", 10, 30),
            ("b.rs", 1, 30),
            ("c.rs", 1, 30),
        ];
        let (x, y, z) = (("x.rs", 1, 5), ("y.rs", 1, 5), ("z.rs", 1, 5));
        // Declared order, one only, whether or not the results are full.
        let both: [(_, &[Node]); 2] = [(Ok, &b), (Ok, &a)];
        assert_eq!(added(&chunks, &both, &[x, y, z], 3), ["b b.rs:1-30"]);
        assert_eq!(added(&chunks, &both, &[x], 3), ["b b.rs:1-30"]);
        // A name is passed over when it is ambiguous, lost, in a file without
        // chunks, or in a file a result that stays shows, by any chunk of it.
        let passed: [(_, &[Node]); 5] = [
            (Ambiguous, &b),
            (Missing, &[]),
            (Ok, &bare),
            (Ok, &a),
            (Ok, &c),
        ];
        let shown = [("a.rs", 1, 9), y, z];
        assert_eq!(added(&chunks, &passed, &shown, 3), ["c c.rs:1-30"]);
        assert!(added(&chunks, &passed[..4], &shown, 3).is_empty());
        // The last result shows the file: it keeps its place, and no later
        // name takes it.
        let last = [x, y, ("a.rs", 1, 9)];
        assert!(added(&chunks, &[(Ok, &a), (Ok, &c)], &last, 3).is_empty());
        // One result is the question's.
        assert!(added(&chunks, &both, &[x], 1).is_empty());
        assert!(added(&chunks, &both, &[x], 0).is_empty());
        // A question that found nothing gets them all, a file once.
        let twice = f("again", "b.rs");
        let all: [(_, &[Node]); 4] = [(Ok, &b), (Ok, &twice), (Ok, &a), (Ok, &c)];
        assert_eq!(
            added(&chunks, &all, &[], 2),
            ["b b.rs:1-30", "a a.rs:10-30"]
        );
        assert_eq!(added(&chunks, &all, &[], 1), ["b b.rs:1-30"]);
    }

    #[test]
    fn a_definition_is_shown_by_the_chunk_with_most_of_it() {
        use crate::flows::Status::Ok;
        // Line 10 ends the first chunk and begins the second.
        let chunks = [("a.rs", 1, 10), ("a.rs", 10, 30), ("a.rs", 31, 60)];
        let long = node("run", "a.rs", 10, 55, NodeKind::Method);
        let x = [("x.rs", 1, 5)];
        let one: [(_, &[Node]); 1] = [(Ok, std::slice::from_ref(&long))];
        assert_eq!(added(&chunks, &one, &x, 5), ["run a.rs:10-30"]);
        // Overload signatures: the body, in whatever order they are read.
        let signature = node("run", "a.rs", 3, 3, NodeKind::Method);
        for nodes in [[signature.clone(), long.clone()], [long, signature]] {
            assert_eq!(added(&chunks, &[(Ok, &nodes)], &x, 5), ["run a.rs:10-30"]);
        }
        // Equal overlap on a one-line node at a chunk boundary: tie-break by
        // `SourceChunk.order` regardless of insertion order.
        let mut db = db("opening-tie");
        db.store.upsert_file(&record("a.rs", "h")).unwrap();
        let vec = vec![0.0; rem_graph_embed::DIM];
        db.store
            .replace_file_chunks(
                "a.rs",
                "h",
                &[
                    ChunkRow {
                        start_line: 10,
                        end_line: 30,
                        vec: vec.clone(),
                        token_count: 1,
                        terms: vec![],
                    },
                    ChunkRow {
                        start_line: 1,
                        end_line: 10,
                        vec,
                        token_count: 1,
                        terms: vec![],
                    },
                ],
            )
            .unwrap();
        let source = chunk_source(&db.store).unwrap();
        let boundary = node("edge", "a.rs", 10, 10, NodeKind::Function);
        let picked = opening_chunk(&source, &boundary).unwrap();
        assert_eq!((picked.start_line, picked.end_line), (1, 10));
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
