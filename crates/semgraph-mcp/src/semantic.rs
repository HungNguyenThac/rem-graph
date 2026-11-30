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
//! BM25 and Semble's ranking alone. With `SEMGRAPH_SEMANTIC=0` or without
//! chunks, no seed is produced and explore answers exactly as the graph-only
//! build did.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use semgraph_core::file_class::is_test_file;
use semgraph_core::types::{EdgeKind, Node, NodeKind};
use semgraph_embed::bm25::Posting;
use semgraph_embed::search::{
    ChunkMeta, ChunkSource, Corpus, Retrieval, SourceChunk, cosine, cosine_with_norm, norm,
};
use semgraph_store::{ChunkLocation, ChunkRevision, ChunkView, Store};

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
/// Graph neighbors of the named symbols one `semgraph_semantic` answer lists.
const RELATED_CAP: usize = 5;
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

/// Whether this process keeps a project's embeddings between queries.
static SHARE_EMBEDDINGS: AtomicBool = AtomicBool::new(false);

/// The embeddings this process holds: those of the project searched last.
// ponytail: one project per process, read whole again when another project
// is searched. Hold more projects if a server searches several.
static HELD_EMBEDDINGS: Mutex<Option<Arc<Embeddings>>> = Mutex::new(None);

/// Keep a project's embeddings in memory between this process's queries, about
/// 1 KB a chunk. For the one server that sessions share (the project daemon,
/// an HTTP server): there one copy serves every session. A process that serves
/// a single session never calls this and reads the store for every query, so
/// several of them do not each hold a copy.
pub fn share_embeddings_in_memory() {
    SHARE_EMBEDDINGS.store(true, Ordering::Relaxed);
}

/// Every chunk row of one database at one revision, in scan order, with the
/// embeddings decoded and their norms taken once.
#[derive(Clone)]
struct Embeddings {
    db: PathBuf,
    revision: ChunkRevision,
    ids: Vec<i64>,
    token_counts: Vec<u32>,
    /// Each chunk's file, an index into `paths`.
    files: Vec<u32>,
    paths: Vec<String>,
    /// The content hash each chunked file's chunks were cut from, by path.
    hashes: HashMap<String, String>,
    /// Each chunk's row in `vecs` and `norms`; `None` for one cut without a
    /// model.
    embedded: Vec<Option<u32>>,
    vecs: Vec<f32>,
    norms: Vec<f64>,
}

impl Embeddings {
    fn read(db: &Path, view: &ChunkView<'_>) -> anyhow::Result<Self> {
        let dim = semgraph_embed::DIM;
        let (mut ids, mut token_counts, mut files) = (Vec::new(), Vec::new(), Vec::new());
        let (mut paths, mut embedded) = (Vec::<String>::new(), Vec::new());
        let (mut vecs, mut norms) = (Vec::new(), Vec::new());
        let mut file_of: HashMap<String, u32> = HashMap::new();
        let snapshot = view.snapshot(|id, path, token_count, bytes| {
            let file = match file_of.get(path) {
                Some(file) => *file,
                None => {
                    paths.push(path.to_string());
                    let file = (paths.len() - 1) as u32;
                    file_of.insert(path.to_string(), file);
                    file
                }
            };
            ids.push(id);
            token_counts.push(token_count);
            files.push(file);
            embedded.push((bytes.len() == dim * 4).then(|| {
                let row = norms.len();
                vecs.extend(
                    bytes
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|b| f32::from_le_bytes(*b)),
                );
                norms.push(norm(&vecs[row * dim..]));
                row as u32
            }));
        })?;
        Ok(Self {
            db: db.to_path_buf(),
            revision: snapshot.revision,
            ids,
            token_counts,
            files,
            paths,
            hashes: snapshot.files,
            embedded,
            vecs,
            norms,
        })
    }

    /// These rows brought to the store's current revision, reading only the
    /// chunks written since: element for element what [`Self::read`] gives
    /// now. `None` when the store is another build of the index (see
    /// [`ChunkView::snapshot_since`]), or when most rows left: the caller
    /// reads everything.
    ///
    /// A file's chunks leave together and its new ones come after every row
    /// held, so the rows kept close up in place, in their order, and the new
    /// ones follow: no second copy of the embeddings is made.
    fn advanced(mut self, view: &ChunkView<'_>) -> anyhow::Result<Option<Self>> {
        let dim = semgraph_embed::DIM;
        let started = std::time::Instant::now();
        let mut new: Vec<(i64, String, u32, Vec<f32>)> = Vec::new();
        let changes = view.snapshot_since(&self.revision, |id, path, token_count, bytes| {
            let vec = if bytes.len() == dim * 4 {
                let floats = bytes.as_chunks::<4>().0;
                floats.iter().map(|b| f32::from_le_bytes(*b)).collect()
            } else {
                Vec::new()
            };
            new.push((id, path.to_string(), token_count, vec));
        })?;
        let Some(changes) = changes else {
            return Ok(None);
        };
        tracing::debug!(
            read_ms = started.elapsed().as_millis() as u64,
            written = new.len(),
            "semantic search: chunks written since the held embeddings read"
        );
        // The files whose held chunks are gone: cut again, or chunked no more.
        let rewritten: std::collections::HashSet<&str> =
            new.iter().map(|(_, path, ..)| path.as_str()).collect();
        let mut remap: Vec<Option<u32>> = Vec::with_capacity(self.paths.len());
        let mut paths = Vec::with_capacity(self.paths.len());
        for path in std::mem::take(&mut self.paths) {
            if rewritten.contains(path.as_str())
                || changes.files.get(&path) != self.hashes.get(&path)
            {
                remap.push(None);
            } else {
                remap.push(Some(paths.len() as u32));
                paths.push(path);
            }
        }
        drop(rewritten);
        let (mut kept, mut rows) = (0, 0);
        for chunk in 0..self.ids.len() {
            let Some(file) = remap[self.files[chunk] as usize] else {
                continue;
            };
            self.ids[kept] = self.ids[chunk];
            self.token_counts[kept] = self.token_counts[chunk];
            self.files[kept] = file;
            self.embedded[kept] = self.embedded[chunk].map(|row| {
                let row = row as usize;
                self.vecs
                    .copy_within(row * dim..(row + 1) * dim, rows * dim);
                self.norms[rows] = self.norms[row];
                rows += 1;
                (rows - 1) as u32
            });
            kept += 1;
        }
        if kept < self.ids.len() / 2 {
            return Ok(None);
        }
        self.ids.truncate(kept);
        self.token_counts.truncate(kept);
        self.files.truncate(kept);
        self.embedded.truncate(kept);
        self.vecs.truncate(rows * dim);
        self.norms.truncate(rows);
        let mut file_of: HashMap<String, u32> = HashMap::new();
        for (id, path, token_count, vec) in new {
            let file = match file_of.get(&path) {
                Some(file) => *file,
                None => {
                    paths.push(path.clone());
                    let file = (paths.len() - 1) as u32;
                    file_of.insert(path, file);
                    file
                }
            };
            self.ids.push(id);
            self.token_counts.push(token_count);
            self.files.push(file);
            self.embedded.push((!vec.is_empty()).then(|| {
                self.norms.push(norm(&vec));
                self.vecs.extend(vec);
                (self.norms.len() - 1) as u32
            }));
        }
        self.paths = paths;
        self.hashes = changes.files;
        self.revision = changes.revision;
        Ok(Some(self))
    }

    /// What [`ChunkView::scan`] and the store source's arithmetic give for
    /// the same rows, to the bit: the chunks of fresh files, each embedded
    /// one scored by the same sum over its own elements.
    fn scan(&self, view: &ChunkView<'_>, query_vec: &[f32]) -> (Vec<(i64, f64)>, Corpus) {
        let dim = semgraph_embed::DIM;
        let fresh: Vec<bool> = self.paths.iter().map(|path| !view.is_stale(path)).collect();
        let width_ok = query_vec.len() == dim;
        let mut corpus = Corpus::default();
        let mut scored: Vec<(i64, usize)> = Vec::new();
        for (chunk, file) in self.files.iter().enumerate() {
            if !fresh[*file as usize] {
                continue;
            }
            corpus.docs += 1;
            corpus.total_len += u64::from(self.token_counts[chunk]);
            if let Some(row) = self.embedded[chunk].filter(|_| width_ok) {
                scored.push((self.ids[chunk], row as usize));
            }
        }
        let qn = norm(query_vec);
        let mut dense = vec![(0, 0.0); scored.len()];
        let workers = std::thread::available_parallelism().map_or(1, usize::from);
        let share = scored.len().div_ceil(workers).max(1);
        // One chunk's score never reads another's, so splitting the chunks
        // across threads changes no value and no order.
        std::thread::scope(|scope| {
            for (rows, out) in scored.chunks(share).zip(dense.chunks_mut(share)) {
                scope.spawn(move || {
                    for (&(id, row), slot) in rows.iter().zip(out) {
                        let vec = &self.vecs[row * dim..(row + 1) * dim];
                        *slot = (id, cosine_with_norm(query_vec, qn, vec, self.norms[row]));
                    }
                });
            }
        });
        (dense, corpus)
    }
}

impl Embeddings {
    /// What [`ChunkView::postings`] gives for the same term: of `rows` (a
    /// term's `(id, tf)`), the held chunks of fresh files, each with its
    /// token count. `ids` must be ascending, as a walk of the table reads
    /// them.
    fn postings(&self, view: &ChunkView<'_>, rows: Vec<(i64, u32)>) -> Vec<Posting> {
        let fresh: Vec<bool> = self.paths.iter().map(|path| !view.is_stale(path)).collect();
        rows.into_iter()
            .filter_map(|(id, tf)| {
                let chunk = self.ids.binary_search(&id).ok()?;
                fresh[self.files[chunk] as usize].then(|| (id, tf, self.token_counts[chunk]))
            })
            .collect()
    }
}

/// The held embeddings of `store` at its current revision. `None` unless
/// this process shares them, or when they cannot be read: the query then
/// reads the store as any other.
fn held_embeddings(store: &Store, view: &ChunkView<'_>) -> Option<Arc<Embeddings>> {
    if !SHARE_EMBEDDINGS.load(Ordering::Relaxed) {
        return None;
    }
    hold_embeddings(&HELD_EMBEDDINGS, store, view)
        .inspect_err(|error| tracing::warn!(%error, "semantic search: cannot hold embeddings"))
        .ok()
}

/// The embeddings `held` keeps when they are `store`'s at its current
/// revision. An older revision's are brought to it by the chunks written
/// since ([`Embeddings::advanced`]); otherwise (it held none, another
/// project's, or ones that cannot be brought forward) they are read now and
/// kept in their place.
fn hold_embeddings(
    held: &Mutex<Option<Arc<Embeddings>>>,
    store: &Store,
    view: &ChunkView<'_>,
) -> anyhow::Result<Arc<Embeddings>> {
    let revision = view.revision()?;
    let mut held = held.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(current) = held.as_ref()
        && current.db == store.path()
        && current.revision == revision
    {
        return Ok(Arc::clone(current));
    }
    // Taken out before anything is read, so two revisions are not held at
    // once. A query still scanning the older one keeps it until it is done:
    // only then is a copy brought forward, in place of the rows themselves.
    let started = std::time::Instant::now();
    let mut copied = false;
    let advanced = match held.take().filter(|older| older.db == store.path()) {
        Some(older) => Arc::try_unwrap(older)
            .unwrap_or_else(|shared| {
                copied = true;
                (*shared).clone()
            })
            .advanced(view)?,
        None => None,
    };
    let brought_forward = advanced.is_some();
    let current = Arc::new(match advanced {
        Some(current) => current,
        None => Embeddings::read(store.path(), view)?,
    });
    tracing::debug!(
        brought_forward,
        copied,
        chunks = current.ids.len(),
        ms = started.elapsed().as_millis() as u64,
        "semantic search: held embeddings follow the stored chunks"
    );
    *held = Some(Arc::clone(&current));
    Ok(current)
}

/// The store's searchable chunks as a [`ChunkSource`], read on demand: a
/// query reads the embeddings once, its own terms' postings and its
/// candidates' locations, so every query sees what the last sync committed.
/// In a process that shares embeddings the pass over them reads memory
/// instead ([`share_embeddings_in_memory`]), with the same result.
pub(crate) struct StoreSource<'a> {
    view: ChunkView<'a>,
    held: Option<Arc<Embeddings>>,
}

/// `None` before any chunk was written, or when the chunks cannot be read.
pub(crate) fn chunk_source(store: &Store) -> Option<StoreSource<'_>> {
    match store.chunk_view(semgraph_embed::DIM) {
        Ok(view) => view.map(|view| StoreSource {
            held: held_embeddings(store, &view),
            view,
        }),
        Err(error) => {
            tracing::warn!(%error, "semantic search skipped: cannot read chunks");
            None
        }
    }
}

fn or_empty<T, E: std::fmt::Display>(read: Result<Vec<T>, E>, what: &str) -> Vec<T> {
    read.unwrap_or_else(|error| {
        tracing::warn!(%error, "semantic search: cannot read {what}");
        Vec::new()
    })
}

fn source_chunks(locations: Vec<ChunkLocation>) -> Vec<SourceChunk> {
    locations
        .into_iter()
        .map(|(id, file_path, start_line, end_line)| SourceChunk {
            id,
            order: (file_path.clone(), start_line, id),
            meta: ChunkMeta {
                file_path,
                start_line,
                end_line,
            },
        })
        .collect()
}

impl ChunkSource for StoreSource<'_> {
    fn scan(&self, query_vec: &[f32]) -> (Vec<(i64, f64)>, Corpus) {
        if let Some(held) = &self.held {
            return held.scan(&self.view, query_vec);
        }
        let qn = norm(query_vec);
        let width_ok = query_vec.len() == semgraph_embed::DIM;
        let mut dense = Vec::new();
        let mut corpus = Corpus::default();
        let mut vec = vec![0.0f32; semgraph_embed::DIM];
        let read = self.view.scan(|id, len, bytes| {
            corpus.docs += 1;
            corpus.total_len += u64::from(len);
            // A chunk cut without a model has no embedding: BM25 alone sees it.
            if width_ok && bytes.len() == semgraph_embed::DIM * 4 {
                for (x, b) in vec.iter_mut().zip(bytes.as_chunks::<4>().0) {
                    *x = f32::from_le_bytes(*b);
                }
                dense.push((id, cosine(query_vec, qn, &vec)));
            }
        });
        match read {
            Ok(()) => (dense, corpus),
            Err(error) => {
                tracing::warn!(%error, "semantic search skipped: cannot scan chunks");
                (Vec::new(), Corpus::default())
            }
        }
    }

    fn postings(&self, term: &str) -> Vec<Posting> {
        // The held rows already know each chunk's length and file, so the
        // term index alone answers: the store's own read looks every chunk's
        // row up, which costs most of a query on a large index.
        if let Some(held) = self.held.as_ref().filter(|held| held.ids.is_sorted()) {
            return held.postings(&self.view, or_empty(self.view.term_rows(term), "postings"));
        }
        or_empty(self.view.postings(term), "postings")
    }

    fn chunks(&self, ids: &[i64]) -> Vec<SourceChunk> {
        source_chunks(or_empty(self.view.locations(ids), "chunk locations"))
    }

    fn file_paths(&self) -> Vec<String> {
        or_empty(self.view.paths(), "chunked paths")
    }

    fn chunks_in(&self, paths: &[String]) -> Vec<SourceChunk> {
        source_chunks(or_empty(self.view.in_paths(paths), "chunks of paths"))
    }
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
    use semgraph_embed::bm25::{enrich_for_bm25, tokenize};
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
    use std::path::PathBuf;

    fn classify_with(query: &str, defined: &[&str]) -> Classified {
        classify(query, &|name| defined.contains(&name))
    }

    #[test]
    fn matched_terms_are_the_query_terms_the_chunk_holds() {
        let query: Vec<String> = semgraph_embed::bm25::tokenize("MAP-REG-01 registry duplicate")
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
        let store = Store::open(&path).unwrap();
        // As a finished rebuild stamps it: held embeddings are brought
        // forward only within one build.
        store
            .set_project_metadata(semgraph_store::EXTRACTION_VERSION_KEY, "1")
            .unwrap();
        Db { store, path }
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
        let edge = |source: &Node, target: &Node, kind, line| semgraph_core::types::Edge {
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
        let encode = |_: &str| vec![0.0; semgraph_embed::DIM];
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
        let encode = |_: &str| vec![0.0; semgraph_embed::DIM];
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
        let encode = |_: &str| vec![0.0; semgraph_embed::DIM];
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

    /// The store-backed source is the one explore searches, so it is pinned
    /// to the in-memory reference: same chunks, same scores, and ties in
    /// `(path, start line, id)` order whatever order the rows were written in
    /// (Semble breaks ties in its insertion order, which is path order).
    #[test]
    fn the_store_source_ranks_exactly_as_the_in_memory_index() {
        use semgraph_embed::bm25::{enrich_for_bm25, tokenize};
        use semgraph_embed::search::{SearchIndex, search_source};

        const EVICT: &str = "def evict(entry):\n    return entry";
        const CALL: &str = "kept = purgeItems(items)";
        // `(path, [(start line, text, hot axis)])`, written out of path order
        // and, within a file, out of line order. Seven chunks tie on `evict`
        // and six on `purgeItems`, more than the five each channel keeps for
        // `top_k = 1`, so the cut itself depends on the tie order.
        /// `(start line, text, hot embedding axis)`.
        type Cut = (usize, &'static str, usize);
        let files: &[(&str, &[Cut])] = &[
            ("src/zeta/cache.py", &[(1, EVICT, 0)]),
            (
                "src/mid/cache.py",
                &[
                    (9, EVICT, 0),
                    (1, "class LruCache:\n    def get(self, key): pass", 1),
                ],
            ),
            ("src/f.py", &[(1, CALL, 2)]),
            ("src/e.py", &[(1, CALL, 2)]),
            ("src/d.py", &[(1, CALL, 2)]),
            ("src/c.py", &[(1, CALL, 2)]),
            ("src/b.py", &[(1, CALL, 2)]),
            ("src/a.py", &[(1, CALL, 2)]),
            ("src/beta/cache.py", &[(30, EVICT, 0), (1, EVICT, 0)]),
            ("src/alpha/cache.py", &[(20, EVICT, 0), (1, EVICT, 0)]),
            (
                "src/lru_cache.py",
                &[(3, "class LruCache:\n    size = 0", 1)],
            ),
            (
                "lib/p_urgeitems.py",
                &[(
                    7,
                    "# notes notes notes notes notes notes notes notes\ndef purgeItems(items):\n    return []",
                    3,
                )],
            ),
            ("lib/evict.py", &[(4, EVICT, 0)]),
        ];
        let hot = |axis: usize| {
            let mut v = vec![0.0f32; semgraph_embed::DIM];
            v[axis] = 1.0;
            v
        };
        let terms = |text: &str, path: &str| -> (usize, Vec<(String, u32)>) {
            let tokens = tokenize(&enrich_for_bm25(text, path));
            let mut counts: Vec<(String, u32)> = Vec::new();
            for t in &tokens {
                match counts.iter_mut().find(|(k, _)| k == t) {
                    Some((_, n)) => *n += 1,
                    None => counts.push((t.clone(), 1)),
                }
            }
            (tokens.len(), counts)
        };
        let end = |start: usize, text: &str| start + text.lines().count() - 1;

        let mut db = db("parity");
        for (path, chunks) in files {
            db.store.upsert_file(&record(path, "h")).unwrap();
            let rows: Vec<ChunkRow> = chunks
                .iter()
                .map(|&(start, text, axis)| {
                    let (token_count, terms) = terms(text, path);
                    ChunkRow {
                        start_line: start,
                        end_line: end(start, text),
                        vec: hot(axis),
                        token_count,
                        terms,
                    }
                })
                .collect();
            db.store.replace_file_chunks(path, "h", &rows).unwrap();
        }
        // The reference holds the same chunks pushed in path, then line order.
        let mut sorted: Vec<(&str, usize, &str, usize)> = files
            .iter()
            .flat_map(|(path, chunks)| chunks.iter().map(|&(s, t, a)| (*path, s, t, a)))
            .collect();
        sorted.sort();
        let mut index = SearchIndex::default();
        for &(path, start, text, axis) in &sorted {
            let (token_count, terms) = terms(text, path);
            let meta = ChunkMeta {
                file_path: path.into(),
                start_line: start,
                end_line: end(start, text),
            };
            index.push(meta, &hot(axis), token_count as u32, &terms);
        }
        let text_at = |path: &str, start: usize| -> Option<String> {
            sorted
                .iter()
                .find(|c| c.0 == path && c.1 == start)
                .map(|c| c.2.to_string())
        };

        let source = chunk_source(&db.store).unwrap();
        for (query, axis) in [
            ("evict", 0),
            ("LruCache", 1),
            ("purgeItems", 2),
            ("where does LruCache evict entries", 0),
            ("unrelated words only", 3),
        ] {
            for top_k in [1, 2, 8] {
                let got: Vec<(ChunkMeta, f64)> =
                    search_source(&source, query, &hot(axis), top_k, &|c| {
                        text_at(&c.meta.file_path, c.meta.start_line)
                    })
                    .into_iter()
                    .map(|(c, score)| (c.meta, score))
                    .collect();
                let want: Vec<(ChunkMeta, f64)> = index
                    .search(query, &hot(axis), top_k, &|i| {
                        text_at(sorted[i].0, sorted[i].1)
                    })
                    .into_iter()
                    .map(|(i, score)| (index.chunks[i].clone(), score))
                    .collect();
                assert!(!want.is_empty(), "{query:?} finds something");
                assert_eq!(got, want, "{query:?} top_k={top_k}");
            }
        }
    }

    /// Held embeddings score as a read of the store does, to the bit; they
    /// leave a stale file out without being read again, and are read again
    /// exactly when the stored chunks move.
    #[test]
    fn held_embeddings_scan_as_the_store_does_and_follow_its_chunks() {
        let mut db = db("held");
        let vec_of = |seed: usize| -> Vec<f32> {
            (0..semgraph_embed::DIM)
                .map(|i| ((i * 31 + seed * 17) % 23) as f32 / 7.0 - 1.5)
                .collect()
        };
        let chunk = |start: usize, vec: Vec<f32>, token_count: usize| ChunkRow {
            start_line: start,
            end_line: start + 2,
            vec,
            token_count,
            terms: vec![("word".into(), 1)],
        };
        let write = |db: &mut Db, path: &str, hash: &str, rows: &[ChunkRow]| {
            db.store.upsert_file(&record(path, hash)).unwrap();
            db.store.replace_file_chunks(path, hash, rows).unwrap();
        };
        // Written out of path order; `b.rs` holds a chunk cut without a model.
        write(&mut db, "c.rs", "h", &[chunk(1, vec_of(1), 5)]);
        write(
            &mut db,
            "a.rs",
            "h",
            &[chunk(1, vec_of(2), 7), chunk(9, vec_of(3), 4)],
        );
        write(
            &mut db,
            "b.rs",
            "h",
            &[chunk(1, vec_of(4), 3), chunk(9, Vec::new(), 6)],
        );
        let held = Mutex::new(None);
        // Both passes for one query; the embeddings the second one read from.
        let compare = |db: &Db, context: &str| -> (Arc<Embeddings>, Corpus, usize) {
            let view = || db.store.chunk_view(semgraph_embed::DIM).unwrap().unwrap();
            let from_store = StoreSource {
                view: view(),
                held: None,
            };
            let kept = hold_embeddings(&held, &db.store, &view()).unwrap();
            let from_memory = StoreSource {
                view: view(),
                held: Some(Arc::clone(&kept)),
            };
            let query = vec_of(9);
            let want = from_store.scan(&query);
            assert_eq!(from_memory.scan(&query), want, "{context}");
            // A term's postings too, whichever order each pass reads them in.
            let postings = |source: &StoreSource<'_>| {
                let mut postings = source.postings("word");
                postings.sort_unstable();
                postings
            };
            assert_eq!(postings(&from_memory), postings(&from_store), "{context}");
            assert_eq!(postings(&from_store).len(), want.1.docs, "{context}");
            // A query of another width has no dense scores on either pass.
            assert_eq!(
                from_memory.scan(&[1.0]),
                from_store.scan(&[1.0]),
                "{context}"
            );
            (kept, want.1, want.0.len())
        };

        let (first, corpus, scored) = compare(&db, "as written");
        assert_eq!((corpus.docs, corpus.total_len, scored), (5, 25, 4));
        let (again, ..) = compare(&db, "unchanged");
        assert!(Arc::ptr_eq(&first, &again), "the same revision is kept");

        // A record that moved on makes the file stale: left out, not re-read.
        db.store.upsert_file(&record("b.rs", "h2")).unwrap();
        let (stale, corpus, scored) = compare(&db, "b.rs stale");
        assert!(Arc::ptr_eq(&first, &stale));
        assert_eq!((corpus.docs, scored), (3, 3));

        // Its chunks rewritten, then a file gone: each moves the revision.
        write(&mut db, "b.rs", "h2", &[chunk(1, vec_of(5), 2)]);
        let (rewritten, corpus, scored) = compare(&db, "b.rs rewritten");
        assert!(!Arc::ptr_eq(&first, &rewritten));
        assert_eq!((corpus.docs, scored), (4, 4));
        db.store.delete_file_record("c.rs").unwrap();
        let (removed, corpus, _) = compare(&db, "c.rs removed");
        assert!(!Arc::ptr_eq(&rewritten, &removed));
        assert_eq!(corpus.docs, 3);
    }

    /// Held embeddings brought forward by what a sync wrote are, element for
    /// element and bit for bit, what reading every chunk gives; and when that
    /// cannot be told from what was written, they are not brought forward.
    #[test]
    fn held_embeddings_are_brought_forward_to_exactly_what_a_full_read_gives() {
        let mut db = db("advance");
        let vec_of = |seed: usize| -> Vec<f32> {
            (0..semgraph_embed::DIM)
                .map(|i| ((i * 29 + seed * 13) % 31) as f32 / 9.0 - 1.25)
                .collect()
        };
        // `seeds`: one chunk each, `0` for one cut without a model.
        let write = |db: &mut Db, path: &str, hash: &str, seeds: &[usize]| {
            let rows: Vec<ChunkRow> = seeds
                .iter()
                .enumerate()
                .map(|(at, &seed)| ChunkRow {
                    start_line: at * 10 + 1,
                    end_line: at * 10 + 4,
                    vec: if seed == 0 { Vec::new() } else { vec_of(seed) },
                    token_count: seed + at + 1,
                    terms: vec![("word".into(), 1)],
                })
                .collect();
            db.store.upsert_file(&record(path, hash)).unwrap();
            db.store.replace_file_chunks(path, hash, &rows).unwrap();
        };
        let read = |db: &Db| {
            let view = db.store.chunk_view(semgraph_embed::DIM).unwrap().unwrap();
            Embeddings::read(&db.path, &view).unwrap()
        };
        let advance = |db: &Db, held: Embeddings| {
            let view = db.store.chunk_view(semgraph_embed::DIM).unwrap().unwrap();
            held.advanced(&view).unwrap()
        };
        fn same(got: &Embeddings, want: &Embeddings, context: &str) {
            assert_eq!(got.db, want.db, "{context}");
            assert_eq!(got.revision, want.revision, "{context}");
            assert_eq!(got.ids, want.ids, "{context}");
            assert_eq!(got.token_counts, want.token_counts, "{context}");
            assert_eq!(got.files, want.files, "{context}");
            assert_eq!(got.paths, want.paths, "{context}");
            assert_eq!(got.hashes, want.hashes, "{context}");
            assert_eq!(got.embedded, want.embedded, "{context}");
            let bits = |vecs: &[f32]| vecs.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&got.vecs), bits(&want.vecs), "{context}");
            let bits = |norms: &[f64]| norms.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&got.norms), bits(&want.norms), "{context}");
        }

        // Written out of path order, some chunks cut without a model.
        for (at, path) in [
            "m.rs", "c.rs", "x.rs", "a.rs", "k.rs", "b.rs", "t.rs", "e.rs",
        ]
        .into_iter()
        .enumerate()
        {
            write(
                &mut db,
                path,
                "h",
                &[at * 2 + 1, if at == 5 { 0 } else { at * 2 + 2 }],
            );
        }
        let mut held = read(&db);
        assert_eq!(held.ids.len(), 16);
        let step = |db: &Db, held: &mut Embeddings, context: &str| {
            let forward = advance(db, held.clone()).unwrap_or_else(|| panic!("{context}"));
            same(&forward, &read(db), context);
            *held = forward;
        };

        step(&db, &mut held, "nothing written");
        // A file in the middle of the scan order, cut again into more chunks.
        write(&mut db, "x.rs", "h2", &[40, 0, 41]);
        step(&db, &mut held, "a file edited");
        write(&mut db, "0.rs", "h", &[50]);
        write(&mut db, "z.rs", "h", &[51, 52]);
        step(&db, &mut held, "files added");
        db.store.delete_file_record("c.rs").unwrap();
        step(&db, &mut held, "a file removed");
        // A model installed since: the same content, embedded now.
        write(&mut db, "b.rs", "h", &[11, 60]);
        step(&db, &mut held, "a file embedded");
        // One sync's worth, the first and the last file of the scan among it;
        // a record that moved on changes no chunk.
        write(&mut db, "m.rs", "h3", &[70]);
        db.store.delete_file_record("z.rs").unwrap();
        write(&mut db, "n.rs", "h", &[71, 72]);
        write(&mut db, "a.rs", "h4", &[73, 74]);
        db.store.upsert_file(&record("k.rs", "moved-on")).unwrap();
        step(&db, &mut held, "several files at once");

        // The process holding them brings them forward too, for the queries
        // to come; a query still reading the older rows keeps them as read.
        let mutex = Mutex::new(None);
        let view = || db.store.chunk_view(semgraph_embed::DIM).unwrap().unwrap();
        let older = hold_embeddings(&mutex, &db.store, &view()).unwrap();
        same(&older, &held, "held by the process");
        write(&mut db, "t.rs", "h5", &[80]);
        let view = || db.store.chunk_view(semgraph_embed::DIM).unwrap().unwrap();
        let newer = hold_embeddings(&mutex, &db.store, &view()).unwrap();
        same(&older, &held, "the rows a query was reading");
        same(&newer, &read(&db), "held by the process, a file edited");
        drop((older, newer));
        write(&mut db, "t.rs", "h6", &[81, 82]);
        let view = || db.store.chunk_view(semgraph_embed::DIM).unwrap().unwrap();
        let alone = hold_embeddings(&mutex, &db.store, &view()).unwrap();
        same(&alone, &read(&db), "held by the process alone");
        let mut held = read(&db);

        // A file cut again into no chunks writes none to find it by.
        write(&mut db, "e.rs", "h7", &[]);
        step(&db, &mut held, "a file left empty");
        // Most rows gone: reading the rest costs no more than keeping them.
        for path in ["0.rs", "a.rs", "b.rs", "k.rs", "m.rs", "n.rs"] {
            db.store.delete_file_record(path).unwrap();
        }
        assert!(advance(&db, held).is_none(), "most files removed");
        let held = read(&db);
        // Another build of the index may give the same ids to other chunks.
        db.store
            .connection()
            .execute(
                "UPDATE project_metadata SET updated_at = updated_at + 1 WHERE key = ?1",
                [semgraph_store::EXTRACTION_VERSION_KEY],
            )
            .unwrap();
        assert!(advance(&db, held).is_none(), "the index rebuilt");
        db.store
            .delete_project_metadata(semgraph_store::EXTRACTION_VERSION_KEY)
            .unwrap();
        assert!(
            advance(&db, read(&db)).is_none(),
            "an index no rebuild finished"
        );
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
