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
use semgraph_core::index_paths::VECTORS_DIR;
use semgraph_core::types::{EdgeKind, Node, NodeKind};
use semgraph_embed::bm25::Posting;
use semgraph_embed::search::{
    ChunkMeta, ChunkSource, Corpus, Retrieval, SourceChunk, cosine, cosine_with_norm, norm,
};
use semgraph_embed::segment::{self, Segment, SegmentMeta, SegmentWriter};
use semgraph_store::{ChunkLocation, ChunkRevision, ChunkView, Store, VectorViewKey};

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

/// The embeddings this process holds for a store without child layers, or
/// when a layered store's segment cannot be used: those of the project
/// searched last.
// ponytail: one project per process, read whole again when another project
// is searched. Hold more projects if a server searches several.
static HELD_EMBEDDINGS: Mutex<Option<Arc<Embeddings>>> = Mutex::new(None);

/// Keep a project's embeddings in memory between this process's queries, about
/// 1 KB a chunk. For the one server that sessions share (the project daemon,
/// an HTTP server): there one copy serves every session. A process that serves
/// a single session never calls this and reads the store for every query, so
/// several of them do not each hold a copy.
///
/// In a store with child layers the root's chunks are not held but mapped
/// from a shared segment (design AD-2), which every such process maps once
/// for all: see [`LayerView`].
pub fn share_embeddings_in_memory() {
    SHARE_EMBEDDINGS.store(true, Ordering::Relaxed);
}

/// Chunk rows held in memory, in ascending id, with the embeddings decoded
/// and their norms taken once.
#[derive(Clone, Default)]
struct Rows {
    ids: Vec<i64>,
    token_counts: Vec<u32>,
    /// Each chunk's file, an index into `paths`.
    files: Vec<u32>,
    paths: Vec<String>,
    /// Each chunk's row in `vecs` and `norms`; `None` for one cut without a
    /// model.
    embedded: Vec<Option<u32>>,
    vecs: Vec<f32>,
    norms: Vec<f64>,
}

impl Rows {
    /// Append one chunk row as [`ChunkView::scan`] reads it; `file_of`
    /// finds the index of a path already pushed.
    fn push(
        &mut self,
        file_of: &mut HashMap<String, u32>,
        id: i64,
        path: &str,
        token_count: u32,
        bytes: &[u8],
    ) {
        let dim = semgraph_embed::DIM;
        let file = match file_of.get(path) {
            Some(file) => *file,
            None => {
                self.paths.push(path.to_string());
                let file = (self.paths.len() - 1) as u32;
                file_of.insert(path.to_string(), file);
                file
            }
        };
        self.ids.push(id);
        self.token_counts.push(token_count);
        self.files.push(file);
        self.embedded.push((bytes.len() == dim * 4).then(|| {
            let row = self.norms.len();
            self.vecs.extend(
                bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| f32::from_le_bytes(*b)),
            );
            self.norms.push(norm(&self.vecs[row * dim..]));
            row as u32
        }));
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
        let share = scored.len().div_ceil(workers()).max(1);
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

    /// The posting of chunk `id` with term frequency `tf`, when it is one of
    /// these rows and its file is fresh: `(id, tf, token count)`.
    fn posting(&self, view: &ChunkView<'_>, id: i64, tf: u32) -> Option<Posting> {
        let chunk = self.ids.binary_search(&id).ok()?;
        let path = &self.paths[self.files[chunk] as usize];
        (!view.is_stale(path)).then(|| (id, tf, self.token_counts[chunk]))
    }

    /// What [`ChunkView::postings`] gives for the same term: of `rows` (a
    /// term's `(id, tf)`), the held chunks of fresh files, each with its
    /// token count. `ids` must be ascending, as a walk of the table reads
    /// them.
    fn postings(&self, view: &ChunkView<'_>, rows: Vec<(i64, u32)>) -> Vec<Posting> {
        rows.into_iter()
            .filter_map(|(id, tf)| self.posting(view, id, tf))
            .collect()
    }
}

fn workers() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// Every chunk row of one database at one revision, in scan order.
#[derive(Clone)]
struct Embeddings {
    db: PathBuf,
    revision: ChunkRevision,
    /// The content hash each chunked file's chunks were cut from, by path.
    hashes: HashMap<String, String>,
    rows: Rows,
}

impl Embeddings {
    fn read(db: &Path, view: &ChunkView<'_>) -> anyhow::Result<Self> {
        let mut rows = Rows::default();
        let mut file_of: HashMap<String, u32> = HashMap::new();
        let snapshot = view.snapshot(|id, path, token_count, bytes| {
            rows.push(&mut file_of, id, path, token_count, bytes);
        })?;
        Ok(Self {
            db: db.to_path_buf(),
            revision: snapshot.revision,
            hashes: snapshot.files,
            rows,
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
        let mut new: Vec<(i64, String, u32, Vec<u8>)> = Vec::new();
        let changes = view.snapshot_since(&self.revision, |id, path, token_count, bytes| {
            new.push((id, path.to_string(), token_count, bytes.to_vec()));
        })?;
        let Some(changes) = changes else {
            return Ok(None);
        };
        tracing::debug!(
            read_ms = started.elapsed().as_millis() as u64,
            written = new.len(),
            "semantic search: chunks written since the held embeddings read"
        );
        let held = &mut self.rows;
        // The files whose held chunks are gone: cut again, or chunked no more.
        let rewritten: std::collections::HashSet<&str> =
            new.iter().map(|(_, path, ..)| path.as_str()).collect();
        let mut remap: Vec<Option<u32>> = Vec::with_capacity(held.paths.len());
        let mut paths = Vec::with_capacity(held.paths.len());
        for path in std::mem::take(&mut held.paths) {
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
        for chunk in 0..held.ids.len() {
            let Some(file) = remap[held.files[chunk] as usize] else {
                continue;
            };
            held.ids[kept] = held.ids[chunk];
            held.token_counts[kept] = held.token_counts[chunk];
            held.files[kept] = file;
            held.embedded[kept] = held.embedded[chunk].map(|row| {
                let row = row as usize;
                held.vecs
                    .copy_within(row * dim..(row + 1) * dim, rows * dim);
                held.norms[rows] = held.norms[row];
                rows += 1;
                (rows - 1) as u32
            });
            kept += 1;
        }
        if kept < held.ids.len() / 2 {
            return Ok(None);
        }
        held.ids.truncate(kept);
        held.token_counts.truncate(kept);
        held.files.truncate(kept);
        held.embedded.truncate(kept);
        held.vecs.truncate(rows * dim);
        held.norms.truncate(rows);
        held.paths = paths;
        let mut file_of: HashMap<String, u32> = held
            .paths
            .iter()
            .enumerate()
            .map(|(file, path)| (path.clone(), file as u32))
            .collect();
        for (id, path, token_count, bytes) in new {
            held.push(&mut file_of, id, &path, token_count, &bytes);
        }
        self.hashes = changes.files;
        self.revision = changes.revision;
        Ok(Some(self))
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
        chunks = current.rows.ids.len(),
        ms = started.elapsed().as_millis() as u64,
        "semantic search: held embeddings follow the stored chunks"
    );
    *held = Some(Arc::clone(&current));
    Ok(current)
}

/// One layer's chunks over the root's shared segment (design AD-2, 3.5): the
/// segment's rows less a mask, plus the rows the other layers of its chain
/// wrote. Valid while its [`VectorViewKey`] is the layer's; never used for
/// another layer.
struct LayerView {
    key: VectorViewKey,
    segment: Arc<Segment>,
    /// Bit `i` set: the layer does not see segment row `i`.
    mask: Vec<u64>,
    /// The rows of the layers of its chain other than the root.
    delta: Rows,
}

impl LayerView {
    /// The view of the layer `key` names over `segment`, which must be of an
    /// epoch at or above the layer's pin on the root and built under pins no
    /// higher than it. The mask is the lens's own exclusions among the root's
    /// rows, plus the rows outside the pin: born after it or dead at it,
    /// which covers rows collected from the store since the segment was made.
    fn build(
        key: VectorViewKey,
        segment: Arc<Segment>,
        view: &ChunkView<'_>,
    ) -> anyhow::Result<Self> {
        let ids = segment.ids();
        let mut mask = vec![0u64; ids.len().div_ceil(64)];
        let mut hide = |i: usize| mask[i / 64] |= 1 << (i % 64);
        for rid in view.root_exclusions()? {
            if let Ok(i) = ids.binary_search(&rid) {
                hide(i);
            }
        }
        let pin = key.root_pin;
        for (i, (born, died)) in segment.born().iter().zip(segment.died()).enumerate() {
            if i64::from(*born) > pin || (*died != 0 && i64::from(*died) <= pin) {
                hide(i);
            }
        }
        let mut delta = Rows::default();
        let mut file_of = HashMap::new();
        view.layer_rows(|id, path, token_count, bytes| {
            delta.push(&mut file_of, id, path, token_count, bytes);
        })?;
        Ok(Self {
            key,
            segment,
            mask,
            delta,
        })
    }

    fn hidden(&self, i: usize) -> bool {
        self.mask[i / 64] & (1 << (i % 64)) != 0
    }

    /// What [`ChunkView::scan`] gives for the layer, to the bit and in its
    /// order (ascending id): the segment's rows the layer sees, then its
    /// chain's rows, merged by id.
    fn scan(&self, view: &ChunkView<'_>, query_vec: &[f32]) -> (Vec<(i64, f64)>, Corpus) {
        let seg = &*self.segment;
        let fresh: Vec<bool> = seg
            .paths()
            .iter()
            .map(|path| !view.is_stale(path))
            .collect();
        let width_ok = query_vec.len() == semgraph_embed::DIM;
        let qn = norm(query_vec);
        let (ids, files, tokens) = (seg.ids(), seg.files(), seg.tokens());
        let share = ids.len().div_ceil(workers()).max(1);
        // Contiguous bands of rows, one per thread, joined in band order: the
        // same values in the same order as one pass.
        let bands: Vec<(Vec<(i64, f64)>, Corpus)> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..ids.len())
                .step_by(share)
                .map(|from| {
                    let fresh = &fresh;
                    scope.spawn(move || {
                        let mut dense = Vec::new();
                        let mut corpus = Corpus::default();
                        for i in from..(from + share).min(ids.len()) {
                            if self.hidden(i) || !fresh[files[i] as usize] {
                                continue;
                            }
                            corpus.docs += 1;
                            corpus.total_len += u64::from(tokens[i]);
                            if width_ok && let Some((vec, vn)) = seg.embedding(i) {
                                dense.push((ids[i], cosine_with_norm(query_vec, qn, vec, vn)));
                            }
                        }
                        (dense, corpus)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("a scan band panicked"))
                .collect()
        });
        let (delta, delta_corpus) = self.delta.scan(view, query_vec);
        let mut corpus = delta_corpus;
        let mut root = Vec::with_capacity(bands.iter().map(|b| b.0.len()).sum());
        for (dense, part) in bands {
            root.extend(dense);
            corpus.docs += part.docs;
            corpus.total_len += part.total_len;
        }
        (merge_by_id(root, delta), corpus)
    }

    /// What [`ChunkView::postings`] gives for the layer: of a term's
    /// `(id, tf)`, the chunks the layer sees in fresh files. An id of
    /// neither the segment's visible rows nor the chain's is another
    /// layer's chunk.
    fn postings(&self, view: &ChunkView<'_>, rows: Vec<(i64, u32)>) -> Vec<Posting> {
        let seg = &*self.segment;
        rows.into_iter()
            .filter_map(|(id, tf)| match seg.ids().binary_search(&id) {
                Ok(i) => {
                    let path = &seg.paths()[seg.files()[i] as usize];
                    (!self.hidden(i) && !view.is_stale(path)).then(|| (id, tf, seg.tokens()[i]))
                }
                Err(_) => self.delta.posting(view, id, tf),
            })
            .collect()
    }
}

/// Two lists ascending by distinct ids, as one ascending list.
fn merge_by_id(a: Vec<(i64, f64)>, b: Vec<(i64, f64)>) -> Vec<(i64, f64)> {
    if b.is_empty() {
        return a;
    }
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut a, mut b) = (a.into_iter().peekable(), b.into_iter().peekable());
    loop {
        let next = match (a.peek(), b.peek()) {
            (Some(x), Some(y)) if x.0 <= y.0 => a.next(),
            (Some(_), Some(_)) | (None, Some(_)) => b.next(),
            (Some(_), None) => a.next(),
            (None, None) => break,
        };
        out.extend(next);
    }
    out
}

/// Layer views a process keeps at most; one evicted is built again by its
/// layer's next query.
const HELD_VIEWS: usize = 64;
/// How long a process waits for another one building the segment it needs.
const BUILD_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

/// What this process keeps of layered stores' vectors: the segment it maps
/// for each store, the layer views over them, and the segments it could not
/// build or use, not tried again by this process.
#[derive(Default)]
struct Vectors {
    /// By vectors directory.
    segments: HashMap<PathBuf, Arc<Segment>>,
    /// By `(database, layer)`, least recently used first.
    views: Vec<((PathBuf, i64), Arc<LayerView>)>,
    /// Segment path → why it is not used.
    refused: HashMap<PathBuf, String>,
    /// `(store, reason)` pairs already logged, so a fallback warns once.
    warned: std::collections::HashSet<(PathBuf, String)>,
}

static VECTORS: std::sync::LazyLock<Mutex<Vectors>> = std::sync::LazyLock::new(Mutex::default);

fn vectors() -> std::sync::MutexGuard<'static, Vectors> {
    VECTORS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where a layered store keeps its vector segments: `vectors/` next to the
/// database, under the store's index root (invariant 5).
pub(crate) fn vectors_dir(store: &Store) -> PathBuf {
    store
        .path()
        .parent()
        .unwrap_or(Path::new("."))
        .join(VECTORS_DIR)
}

/// How a query of a sharing process reads the chunk vectors.
enum Held {
    /// Read the store for this query, as a single-session process does.
    None,
    /// The whole store held in memory (no child layers, or a fallback).
    Heap(Arc<Embeddings>),
    /// The layer's view over the shared segment.
    Layer(Arc<LayerView>),
}

/// Why a layered store's query does not use the shared segment: the
/// reasons `status --json` reports as `vectorFallbackReason`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fallback {
    NoChildLayers,
    /// The root's last sync did not finish; its rows may be moving.
    RootMidSync,
    /// No rebuild ever finished on the store: chunk ids are not tied to one
    /// build.
    NoBuildStamp,
    /// The segment could not be built: the directory is not writable, the
    /// disk is full, or reading the rows failed.
    BuildFailed,
    /// Another process held the build lock past [`BUILD_WAIT`].
    BuildTimeout,
    /// The segment failed a check; the step that failed.
    Invalid(&'static str),
}

impl std::fmt::Display for Fallback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fallback::NoChildLayers => f.write_str("no-child-layers"),
            Fallback::RootMidSync => f.write_str("root-mid-sync"),
            Fallback::NoBuildStamp => f.write_str("no-build-stamp"),
            Fallback::BuildFailed => f.write_str("build-failed"),
            Fallback::BuildTimeout => f.write_str("build-timeout"),
            Fallback::Invalid(step) => write!(f, "invalid:{step}"),
        }
    }
}

/// How this process's query of `store` reads the vectors. Not sharing:
/// [`Held::None`]. A layer mid-sync is read through its lens. A store with
/// child layers uses the layer's view over the shared segment, built on
/// demand ([`layer_view`]); otherwise, or when that fails, the whole store
/// is held, and the reason is logged once.
fn held_for(store: &Store, view: &ChunkView<'_>) -> Held {
    if !SHARE_EMBEDDINGS.load(Ordering::Relaxed) {
        return Held::None;
    }
    match layer_view(store, view) {
        Ok(Some(layer)) => return Held::Layer(layer),
        Ok(None) => return Held::None,
        Err(fallback) => {
            if fallback == Fallback::NoChildLayers {
                drop_leftover_segments(store);
            } else if vectors()
                .warned
                .insert((store.path().to_path_buf(), fallback.to_string()))
            {
                tracing::warn!(
                    reason = %fallback,
                    "semantic search: the shared vector segment is not used; holding the \
                     embeddings in this process instead"
                );
            }
        }
    }
    held_embeddings(store, view).map_or(Held::None, Held::Heap)
}

/// The view of `store`'s layer over the root's shared segment, from this
/// process's views when its key still holds, else built now (the segment
/// too, when missing). `Ok(None)` when the layer or a layer of its chain is
/// mid-sync: the query reads the lens.
fn layer_view(store: &Store, view: &ChunkView<'_>) -> Result<Option<Arc<LayerView>>, Fallback> {
    let failed = |error: &dyn std::fmt::Display| {
        tracing::warn!(%error, "semantic search: cannot read the layer's vector state");
        Fallback::BuildFailed
    };
    let root = store.root_vectors().map_err(|e| failed(&e))?;
    if !root.children {
        return Err(Fallback::NoChildLayers);
    }
    let key = store.vector_view_key().map_err(|e| failed(&e))?;
    if key.mid_sync {
        tracing::debug!(
            layer = key.layer,
            "semantic search: the layer or a layer of its chain is mid-sync; reading its lens"
        );
        return Ok(None);
    }
    let at = (store.path().to_path_buf(), key.layer);
    {
        let mut held = vectors();
        if let Some(found) = held.views.iter().position(|(k, _)| *k == at) {
            let (k, layer) = held.views.remove(found);
            if layer.key == key {
                held.views.push((k, Arc::clone(&layer)));
                return Ok(Some(layer));
            }
        }
    }
    if root.mid_sync {
        return Err(Fallback::RootMidSync);
    }
    let built = root.built.ok_or(Fallback::NoBuildStamp)?;
    let meta = SegmentMeta {
        dim: semgraph_embed::DIM as u32,
        epoch: root.epoch,
        oldest_pin: root.oldest_pin,
        built,
    };
    let segment = root_segment(store, view, meta)?;
    let made = segment.meta();
    if made.oldest_pin > key.root_pin || made.epoch < key.root_pin {
        return Err(Fallback::Invalid("pin"));
    }
    let started = std::time::Instant::now();
    let layer = Arc::new(LayerView::build(key, segment, view).map_err(|e| failed(&e))?);
    tracing::debug!(
        layer = at.1,
        delta = layer.delta.ids.len(),
        ms = started.elapsed().as_millis() as u64,
        "semantic search: built a layer's view over the shared vector segment"
    );
    let mut held = vectors();
    held.views.retain(|(k, _)| *k != at);
    if held.views.len() >= HELD_VIEWS {
        held.views.remove(0);
    }
    held.views.push((at, Arc::clone(&layer)));
    Ok(Some(layer))
}

/// The root's segment for `meta`: the one this process maps, the file
/// another process built, or one built now under the build lock (design
/// 3.3). After a build, every other segment and leftover temporary file
/// goes (3.4).
fn root_segment(
    store: &Store,
    view: &ChunkView<'_>,
    meta: SegmentMeta,
) -> Result<Arc<Segment>, Fallback> {
    let dir = vectors_dir(store);
    let path = dir.join(meta.file_name());
    {
        let held = vectors();
        if let Some(segment) = held.segments.get(&dir).filter(|s| s.path() == path) {
            return Ok(Arc::clone(segment));
        }
        if let Some(reason) = held.refused.get(&path) {
            return Err(refused_reason(reason));
        }
    }
    let open = || Segment::open(&path, meta.dim, meta.epoch, meta.built);
    let segment = match open() {
        Ok(segment) => segment,
        Err(_) => build_segment(&dir, view, meta, &open)?,
    };
    let segment = Arc::new(segment);
    vectors().segments.insert(dir, Arc::clone(&segment));
    Ok(segment)
}

fn refused_reason(reason: &str) -> Fallback {
    match reason.strip_prefix("invalid:") {
        Some(step) => Fallback::Invalid(invalid_step(step)),
        None => Fallback::BuildFailed,
    }
}

/// The static name of a check's step, for [`Fallback::Invalid`].
fn invalid_step(step: &str) -> &'static str {
    [
        "io", "magic", "version", "dim", "identity", "size", "layout", "digest", "pin",
    ]
    .into_iter()
    .find(|known| *known == step)
    .unwrap_or("unknown")
}

fn refuse(dir: &Path, meta: &SegmentMeta, reason: &Fallback) {
    vectors()
        .refused
        .insert(dir.join(meta.file_name()), reason.to_string());
}

/// Build the segment `meta` names under the build lock, unless another
/// process built it while this one waited, and clean the directory after.
fn build_segment(
    dir: &Path,
    view: &ChunkView<'_>,
    meta: SegmentMeta,
    open: &dyn Fn() -> Result<Segment, semgraph_embed::segment::Invalid>,
) -> Result<Segment, Fallback> {
    let build_failed = |error: &dyn std::fmt::Display| {
        tracing::warn!(%error, dir = %dir.display(), "semantic search: cannot build the shared vector segment");
        refuse(dir, &meta, &Fallback::BuildFailed);
        Fallback::BuildFailed
    };
    std::fs::create_dir_all(dir).map_err(|e| build_failed(&e))?;
    let Some(_lock) = segment::lock_build(dir, BUILD_WAIT).map_err(|e| build_failed(&e))? else {
        return Err(Fallback::BuildTimeout);
    };
    if let Ok(segment) = open() {
        return Ok(segment);
    }
    let started = std::time::Instant::now();
    let mut writer = SegmentWriter::create(dir, meta).map_err(|e| build_failed(&e))?;
    let mut write = Ok(());
    view.root_rows(|row| {
        if write.is_ok() {
            write = writer.push(
                row.id,
                row.path,
                row.token_count,
                row.born,
                row.died,
                row.vec,
            );
        }
    })
    .map_err(|e| build_failed(&e))?;
    write.map_err(|e| build_failed(&e))?;
    let read_ms = started.elapsed().as_millis() as u64;
    let path = writer.finish().map_err(|e| build_failed(&e))?;
    let segment = open().map_err(|invalid| {
        let reason = Fallback::Invalid(invalid.step());
        refuse(dir, &meta, &reason);
        reason
    })?;
    tracing::info!(
        segment = %path.display(),
        bytes = segment.len_bytes(),
        rows = segment.ids().len(),
        read_ms,
        total_ms = started.elapsed().as_millis() as u64,
        "semantic search: built the shared vector segment"
    );
    if let Err(error) = segment::remove_others(dir, Some(&path)) {
        tracing::warn!(%error, "semantic search: cannot remove older vector segments");
    }
    Ok(segment)
}

/// A store whose child layers are gone keeps no segment: the first query of
/// a sharing process that finds one removes them, unless another process is
/// building (it holds the lock; the next query tries again).
fn drop_leftover_segments(store: &Store) {
    let dir = vectors_dir(store);
    if !dir.is_dir() {
        return;
    }
    if let Ok(Some(_lock)) = segment::lock_build(&dir, std::time::Duration::ZERO) {
        match segment::remove_others(&dir, None) {
            Ok(0) => {}
            Ok(removed) => {
                tracing::info!(
                    removed,
                    "semantic search: removed the vector segments of a store without child layers"
                );
            }
            Err(error) => tracing::warn!(%error, "semantic search: cannot remove vector segments"),
        }
    }
    vectors().segments.remove(&dir);
}

/// What `status --json` reports of how a server sharing embeddings reads
/// a layered store's chunk vectors (design 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VectorStatus {
    /// `segment`, `heap`, or `none` (semantic search is off).
    pub source: &'static str,
    /// Why not `segment`, when the source is `heap`: a [`Fallback`], or
    /// `not-built` before the first query of a sharing process builds it.
    pub reason: Option<String>,
    /// The segment in use: its file name, the root epoch it holds, its size.
    pub segment: Option<(String, i64, u64)>,
}

/// [`VectorStatus`] of `store`, read from the store and the segment files on
/// disk by the rules a sharing process follows ([`held_for`]), with the
/// header checks only (no digest): a separate process cannot see another's
/// memory. A build that failed for a reason other than a directory it
/// cannot write, or timed out, shows as `not-built` here and in the
/// server's log.
pub fn vector_status(store: &Store, semantic_on: bool) -> anyhow::Result<VectorStatus> {
    let heap = |reason: String| VectorStatus {
        source: "heap",
        reason: Some(reason),
        segment: None,
    };
    if !semantic_on {
        return Ok(VectorStatus {
            source: "none",
            reason: None,
            segment: None,
        });
    }
    let root = store.root_vectors()?;
    if !root.children {
        return Ok(heap(Fallback::NoChildLayers.to_string()));
    }
    if root.mid_sync {
        return Ok(heap(Fallback::RootMidSync.to_string()));
    }
    let Some(built) = root.built else {
        return Ok(heap(Fallback::NoBuildStamp.to_string()));
    };
    let meta = SegmentMeta {
        dim: semgraph_embed::DIM as u32,
        epoch: root.epoch,
        oldest_pin: root.oldest_pin,
        built,
    };
    let dir = vectors_dir(store);
    let name = meta.file_name();
    let path = dir.join(&name);
    if !path.exists() {
        // The nearest directory a build would write in.
        let writable = [dir.as_path(), dir.parent().unwrap_or(Path::new("."))]
            .into_iter()
            .find(|d| d.is_dir())
            .and_then(|d| std::fs::metadata(d).ok())
            .is_some_and(|m| !m.permissions().readonly());
        return Ok(heap(if writable {
            "not-built".to_string()
        } else {
            Fallback::BuildFailed.to_string()
        }));
    }
    match Segment::peek(&path, meta.dim, meta.epoch, built) {
        Ok((oldest_pin, bytes)) => {
            let pin = store.vector_view_key()?.root_pin;
            if oldest_pin > pin {
                return Ok(heap(Fallback::Invalid("pin").to_string()));
            }
            Ok(VectorStatus {
                source: "segment",
                reason: None,
                segment: Some((name, root.epoch, bytes)),
            })
        }
        Err(invalid) => Ok(heap(Fallback::Invalid(invalid.step()).to_string())),
    }
}

/// The store's searchable chunks as a [`ChunkSource`], read on demand: a
/// query reads the embeddings once, its own terms' postings and its
/// candidates' locations, so every query sees what the last sync committed.
/// In a process that shares embeddings the pass over them reads memory
/// instead ([`share_embeddings_in_memory`]), with the same result.
pub(crate) struct StoreSource<'a> {
    view: ChunkView<'a>,
    held: Held,
}

/// `None` before any chunk was written, or when the chunks cannot be read.
pub(crate) fn chunk_source(store: &Store) -> Option<StoreSource<'_>> {
    match store.chunk_view(semgraph_embed::DIM) {
        Ok(view) => view.map(|view| StoreSource {
            held: held_for(store, &view),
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
        match &self.held {
            Held::Heap(held) => return held.rows.scan(&self.view, query_vec),
            Held::Layer(layer) => return layer.scan(&self.view, query_vec),
            Held::None => {}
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
        match &self.held {
            Held::Heap(held) if held.rows.ids.is_sorted() => {
                return held
                    .rows
                    .postings(&self.view, or_empty(self.view.term_rows(term), "postings"));
            }
            Held::Layer(layer) => {
                return layer.postings(&self.view, or_empty(self.view.term_rows(term), "postings"));
            }
            Held::Heap(_) | Held::None => {}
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
                held: Held::None,
            };
            let kept = hold_embeddings(&held, &db.store, &view()).unwrap();
            let from_memory = StoreSource {
                view: view(),
                held: Held::Heap(Arc::clone(&kept)),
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
            assert_eq!(got.rows.ids, want.rows.ids, "{context}");
            assert_eq!(got.rows.token_counts, want.rows.token_counts, "{context}");
            assert_eq!(got.rows.files, want.rows.files, "{context}");
            assert_eq!(got.rows.paths, want.rows.paths, "{context}");
            assert_eq!(got.hashes, want.hashes, "{context}");
            assert_eq!(got.rows.embedded, want.rows.embedded, "{context}");
            let bits = |vecs: &[f32]| vecs.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&got.rows.vecs), bits(&want.rows.vecs), "{context}");
            let bits = |norms: &[f64]| norms.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&got.rows.norms), bits(&want.rows.norms), "{context}");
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
        assert_eq!(held.rows.ids.len(), 16);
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

    /// A layered store in its own directory (segments live next to the
    /// database), stamped as a finished rebuild stamps it.
    struct Layered {
        dir: PathBuf,
        db: PathBuf,
    }

    impl Drop for Layered {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn layered(tag: &str) -> Layered {
        let dir = std::env::temp_dir().join(format!(
            "semgraph-vectors-{tag}-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
        ));
        let db = dir.join(".semgraph").join("semgraph.db");
        let store = Store::open(&db).unwrap();
        store
            .set_project_metadata(semgraph_store::EXTRACTION_VERSION_KEY, "1")
            .unwrap();
        Layered { dir, db }
    }

    impl Layered {
        fn open(&self, layer: i64, mode: semgraph_store::LensMode) -> Store {
            Store::open_layer(&self.db, layer, mode).unwrap()
        }

        /// One sync of `layer` that changes it.
        fn sync(&self, layer: i64, write: impl FnOnce(&mut Store)) {
            let mut store = self.open(layer, semgraph_store::LensMode::Sync);
            write(&mut store);
            assert!(store.finish_epoch(None).unwrap(), "layer {layer} changed");
        }

        fn child(&self, branch: &str, parent: i64) -> i64 {
            let store = self.open(1, semgraph_store::LensMode::Read);
            semgraph_store::test_support::add_child_layer(&store, branch, parent).unwrap()
        }

        fn segments(&self) -> Vec<String> {
            let dir = self.db.parent().unwrap().join(VECTORS_DIR);
            let mut names: Vec<String> = std::fs::read_dir(dir)
                .map(|entries| {
                    entries
                        .map(|e| e.unwrap().file_name().into_string().unwrap())
                        .filter(|n| n != segment::BUILD_LOCK)
                        .collect()
                })
                .unwrap_or_default();
            names.sort();
            names
        }

        /// Forget what this process holds of the store: the next query maps
        /// or builds the segment again, and builds its layer's view again.
        fn forget(&self) {
            let mut held = vectors();
            let dir = self.db.parent().unwrap().join(VECTORS_DIR);
            held.segments.remove(&dir);
            held.views.retain(|((db, _), _)| *db != self.db);
            held.refused.retain(|path, _| !path.starts_with(&dir));
        }
    }

    fn vec_of(seed: usize) -> Vec<f32> {
        (0..semgraph_embed::DIM)
            .map(|i| ((i * 37 + seed * 11) % 29) as f32 / 8.0 - 1.75)
            .collect()
    }

    /// `(start line, embedding seed, 0 for none)`; every chunk holds `word`,
    /// odd lines `odd` too.
    fn put(store: &mut Store, path: &str, hash: &str, chunks: &[(usize, usize)]) {
        let rows: Vec<ChunkRow> = chunks
            .iter()
            .map(|&(start, seed)| ChunkRow {
                start_line: start,
                end_line: start + 2,
                vec: if seed == 0 { Vec::new() } else { vec_of(seed) },
                token_count: start + seed + 1,
                terms: if start % 2 == 1 {
                    vec![("word".into(), 2), ("odd".into(), 1)]
                } else {
                    vec![("word".into(), 1)]
                },
            })
            .collect();
        store.upsert_file(&record(path, hash)).unwrap();
        store.replace_file_chunks(path, hash, &rows).unwrap();
    }

    type Scan = (Vec<(i64, u64)>, Corpus);

    fn bits((dense, corpus): (Vec<(i64, f64)>, Corpus)) -> Scan {
        (
            dense.into_iter().map(|(id, s)| (id, s.to_bits())).collect(),
            corpus,
        )
    }

    /// The layer's scan and postings over its view of the segment are, to
    /// the bit and in order, what its lens gives. Returns the view.
    fn assert_layer_matches_lens(l: &Layered, layer: i64, context: &str) -> Arc<LayerView> {
        let store = l.open(layer, semgraph_store::LensMode::Read);
        let view = || store.chunk_view(semgraph_embed::DIM).unwrap().unwrap();
        let lens = StoreSource {
            view: view(),
            held: Held::None,
        };
        let held = layer_view(&store, &view()).unwrap().unwrap();
        let mapped = StoreSource {
            view: view(),
            held: Held::Layer(Arc::clone(&held)),
        };
        for query in [vec_of(1), vec_of(4), vec_of(9), vec![1.0]] {
            let want = bits(lens.scan(&query));
            assert!(want.0.is_sorted_by_key(|s| s.0), "{context}");
            assert_eq!(bits(mapped.scan(&query)), want, "layer {layer}, {context}");
        }
        for term in ["word", "odd", "absent"] {
            let sorted = |source: &StoreSource<'_>| {
                let mut postings = source.postings(term);
                postings.sort_unstable();
                postings
            };
            assert_eq!(
                sorted(&mapped),
                sorted(&lens),
                "layer {layer}, {term}, {context}"
            );
        }
        held
    }

    /// Design S6 gate "giống từng phần tử": on a root, a buffer and a ticket,
    /// the view over the shared segment scans and posts exactly as each
    /// layer's lens, with a score tied between a root and a delta chunk,
    /// chunks without an embedding on both sides and a stale file; and
    /// still after the root moves on twice under their pins, served by a
    /// segment of the new epoch holding rows born after and dead at the
    /// ticket's pin. One segment is left; a ticket's sync renames nothing.
    #[test]
    fn a_layer_view_over_the_segment_reads_exactly_as_its_lens() {
        use semgraph_store::LensMode::{Read, Write};
        let l = layered("chain");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1), (5, 2)]);
            put(&mut root, "b.rs", "h1", &[(1, 3), (4, 0)]);
            put(&mut root, "c.rs", "h1", &[(1, 7)]);
        }
        let buffer = l.child("refs/heads/buffer/x", 1);
        // The buffer cuts a.rs again; d.rs ties c.rs's score exactly.
        l.sync(buffer, |s| {
            put(s, "a.rs", "h2", &[(2, 4)]);
            put(s, "d.rs", "h1", &[(1, 7), (3, 0)]);
        });
        let ticket = l.child("refs/heads/ticket/x/1", buffer);
        // The ticket adds e.rs, deletes c.rs, and changes b.rs without
        // cutting it again: b.rs is stale for it.
        l.sync(ticket, |s| {
            put(s, "e.rs", "h1", &[(1, 9), (2, 0)]);
            s.delete_file_record("c.rs").unwrap();
            s.upsert_file(&record("b.rs", "h9")).unwrap();
        });
        for layer in [1, buffer, ticket] {
            assert_layer_matches_lens(&l, layer, "as written");
        }
        let first = l.segments();
        assert_eq!(first.len(), 1, "{first:?}");
        assert!(first[0].starts_with("root-1-"), "{first:?}");

        // The root moves on twice while both children pin epoch 1.
        l.sync(1, |s| put(s, "b.rs", "h2", &[(1, 5)]));
        l.sync(1, |s| {
            s.delete_file_record("a.rs").unwrap();
            put(s, "f.rs", "h1", &[(1, 6)]);
        });
        let cached = assert_layer_matches_lens(&l, ticket, "root moved, view kept");
        assert!(
            cached.segment.meta().epoch == 1,
            "the ticket's view did not move"
        );
        for layer in [1, buffer] {
            assert_layer_matches_lens(&l, layer, "root moved");
        }
        assert_eq!(l.segments().len(), 1, "{:?}", l.segments());
        assert!(l.segments()[0].starts_with("root-3-"), "{:?}", l.segments());
        // Built afresh, the ticket's view reads the epoch-3 segment, which
        // holds rows born after its pin and rows dead at it.
        l.forget();
        let fresh = assert_layer_matches_lens(&l, ticket, "root moved, view rebuilt");
        let seg = &fresh.segment;
        assert_eq!(seg.meta().epoch, 3);
        assert_eq!(seg.meta().oldest_pin, 1);
        assert!(seg.born().iter().any(|b| *b > 1), "rows born after the pin");
        assert!(
            seg.died().iter().any(|d| *d != 0),
            "rows dead since the pin"
        );

        // A ticket's sync moves neither the segment nor another view's key.
        let names = l.segments();
        let buffer_view = assert_layer_matches_lens(&l, buffer, "before the ticket syncs");
        l.sync(ticket, |s| put(s, "g.rs", "h1", &[(1, 2)]));
        assert_layer_matches_lens(&l, ticket, "the ticket synced");
        let again = assert_layer_matches_lens(&l, buffer, "the ticket synced");
        assert!(
            Arc::ptr_eq(&buffer_view, &again),
            "the buffer's view is kept"
        );
        assert_layer_matches_lens(&l, 1, "the ticket synced");
        assert_eq!(l.segments(), names);
        drop(l.open(1, Read));
    }

    /// Design S6 gate "FTS": of two tickets on one root, what one writes (a
    /// node's name, a chunk's term) is found by FTS, the FTS existence check
    /// and BM25 postings in that ticket only, through the lens, the segment
    /// and the held embeddings alike; the root finds none of it.
    #[test]
    fn a_layer_never_finds_what_a_sibling_wrote() {
        use semgraph_store::LensMode::{Read, Write};
        let l = layered("siblings");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1)]);
        }
        let one = l.child("refs/heads/ticket/x/1", 1);
        let two = l.child("refs/heads/ticket/x/2", 1);
        l.sync(one, |s| {
            s.upsert_file(&record("z.rs", "h1")).unwrap();
            s.replace_file_chunks(
                "z.rs",
                "h1",
                &[ChunkRow {
                    start_line: 1,
                    end_line: 3,
                    vec: vec_of(5),
                    token_count: 2,
                    terms: vec![("zebra".into(), 1), ("word".into(), 1)],
                }],
            )
            .unwrap();
            s.upsert_nodes(&[node("zebraOnly", "z.rs", 1, 3, NodeKind::Function)])
                .unwrap();
        });
        l.sync(two, |s| put(s, "b.rs", "h1", &[(2, 2)]));
        for layer in [1, one, two] {
            let sees = layer == one;
            let store = l.open(layer, Read);
            assert_eq!(
                store.fts_any_column_has_prefix("zebra").unwrap(),
                sees,
                "layer {layer}"
            );
            assert_eq!(
                !store
                    .fts_name_prefix_names(&["zebra".into()], 10)
                    .unwrap()
                    .is_empty(),
                sees,
                "layer {layer}"
            );
            assert_eq!(
                !store
                    .search_nodes_fts("zebraOnly", 10, 0)
                    .unwrap()
                    .is_empty(),
                sees,
                "layer {layer}"
            );
            let view = || store.chunk_view(semgraph_embed::DIM).unwrap().unwrap();
            let sources = [
                Held::None,
                Held::Layer(layer_view(&store, &view()).unwrap().unwrap()),
                Held::Heap(Arc::new(Embeddings::read(&l.db, &view()).unwrap())),
            ];
            for held in sources {
                let source = StoreSource { view: view(), held };
                assert_eq!(!source.postings("zebra").is_empty(), sees, "layer {layer}");
                let mut word: Vec<i64> = source.postings("word").iter().map(|p| p.0).collect();
                word.sort_unstable();
                let mut want: Vec<i64> = Vec::new();
                view().scan(|id, _, _| want.push(id)).unwrap();
                want.sort_unstable();
                assert_eq!(word, want, "layer {layer}: only its own chunks");
            }
        }
    }

    /// Design 3.7: a segment missing, cut short, of another digest or of
    /// another width is never used as is; it is built again and the layer
    /// reads exactly as its lens. A directory that cannot be written leaves
    /// the query on the held embeddings, with the same result.
    #[test]
    fn a_broken_or_missing_segment_is_built_again_and_an_unwritable_one_falls_back() {
        use semgraph_store::LensMode::Write;
        let l = layered("broken");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1), (2, 0)]);
            put(&mut root, "b.rs", "h1", &[(1, 3)]);
        }
        let ticket = l.child("refs/heads/ticket/x/1", 1);
        l.sync(ticket, |s| put(s, "a.rs", "h2", &[(1, 4)]));
        assert_layer_matches_lens(&l, ticket, "built");
        let dir = l.db.parent().unwrap().join(VECTORS_DIR);
        let path = dir.join(&l.segments()[0]);
        let original = std::fs::read(&path).unwrap();
        type Break<'a> = (&'a str, &'a dyn Fn(&mut Vec<u8>));
        let breaks: [Break<'_>; 4] = [
            ("missing", &|_| {}),
            ("cut short", &|b| b.truncate(b.len() - 9)),
            ("another digest", &|b| *b.last_mut().unwrap() ^= 1),
            ("another width", &|b| b[12] ^= 1),
        ];
        for (context, edit) in breaks {
            l.forget();
            if context == "missing" {
                std::fs::remove_file(&path).unwrap();
            } else {
                let mut bytes = original.clone();
                edit(&mut bytes);
                std::fs::write(&path, bytes).unwrap();
            }
            assert_layer_matches_lens(&l, ticket, context);
            assert_eq!(
                std::fs::read(&path).unwrap(),
                original,
                "{context}: rebuilt whole"
            );
        }

        // The directory cannot be written: the build fails, once.
        l.forget();
        std::fs::remove_file(&path).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
            let store = l.open(ticket, semgraph_store::LensMode::Read);
            let view = store.chunk_view(semgraph_embed::DIM).unwrap().unwrap();
            assert_eq!(layer_view(&store, &view).err(), Some(Fallback::BuildFailed));
            assert_eq!(
                layer_view(&store, &view).err(),
                Some(Fallback::BuildFailed),
                "not tried again"
            );
            // What the fallback holds reads as the lens does.
            let lens = StoreSource {
                view: store.chunk_view(semgraph_embed::DIM).unwrap().unwrap(),
                held: Held::None,
            };
            let heap = StoreSource {
                view: store.chunk_view(semgraph_embed::DIM).unwrap().unwrap(),
                held: Held::Heap(Arc::new(Embeddings::read(&l.db, &view).unwrap())),
            };
            assert_eq!(bits(heap.scan(&vec_of(4))), bits(lens.scan(&vec_of(4))));
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
            assert!(l.segments().is_empty(), "{:?}", l.segments());
        }
    }

    /// A store without child layers keeps no segment: none is built, and one
    /// left from when it had children is removed. A root without chunks of
    /// its own maps an empty segment.
    #[test]
    fn segments_exist_only_while_the_store_has_child_layers() {
        use semgraph_store::LensMode::{Read, Write};
        let l = layered("children");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1)]);
        }
        let store = l.open(1, Read);
        let view = store.chunk_view(semgraph_embed::DIM).unwrap().unwrap();
        assert_eq!(
            layer_view(&store, &view).err(),
            Some(Fallback::NoChildLayers)
        );
        assert!(l.segments().is_empty());
        let dir = l.db.parent().unwrap().join(VECTORS_DIR);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("root-1-0000000000000000.seg"), b"left").unwrap();
        drop_leftover_segments(&store);
        assert!(l.segments().is_empty(), "{:?}", l.segments());

        let status = |s: &Store| vector_status(s, true).unwrap();
        assert_eq!(status(&store).reason.as_deref(), Some("no-child-layers"));
        assert_eq!(vector_status(&store, false).unwrap().source, "none");
        let ticket = l.child("refs/heads/ticket/x/1", 1);
        let child = l.open(ticket, Read);
        assert_eq!(status(&child).reason.as_deref(), Some("not-built"));
        assert_layer_matches_lens(&l, ticket, "status");
        let seen = status(&child);
        assert_eq!(seen.source, "segment", "{seen:?}");
        let (name, epoch, bytes) = seen.segment.unwrap();
        assert_eq!((name.as_str(), epoch), (l.segments()[0].as_str(), 1));
        assert_eq!(bytes, std::fs::metadata(dir.join(&name)).unwrap().len());
        let mut cut = std::fs::read(dir.join(&name)).unwrap();
        cut.pop();
        std::fs::write(dir.join(&name), cut).unwrap();
        assert_eq!(status(&child).reason.as_deref(), Some("invalid:size"));

        let empty = layered("empty-root");
        let ticket = empty.child("refs/heads/ticket/x/1", 1);
        empty.sync(ticket, |s| put(s, "a.rs", "h1", &[(1, 1), (2, 0)]));
        let view = assert_layer_matches_lens(&empty, ticket, "an empty root");
        assert!(view.segment.ids().is_empty());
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
