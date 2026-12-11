//! The store's searchable chunks as a [`ChunkSource`] for semantic search,
//! and what a server process keeps of them between queries (design AD-2):
//!
//! - a single-session process reads the store through its lens per query;
//! - a sharing process (the project daemon, an HTTP server) holds the rows
//!   of a store without child layers on its heap, one layer at a time;
//! - in a store with child layers, it maps the root's immutable shared
//!   segment and keeps, per layer, a view over it: a mask of the root rows
//!   the layer does not see and the rows the rest of its chain wrote.
//!
//! Every path gives the lens's scan and postings to the bit.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use rem_graph_core::index_paths::VECTORS_DIR;
use rem_graph_embed::bm25::Posting;
use rem_graph_embed::search::{
    ChunkMeta, ChunkSource, Corpus, SourceChunk, cosine, cosine_with_norm, norm,
};
use rem_graph_embed::segment::{self, Segment, SegmentMeta, SegmentWriter};
use rem_graph_store::{ChunkLocation, ChunkRevision, ChunkView, Store, VectorViewKey};

use super::or_empty;
use super::single_flight::{
    FlightSlot, SingleFlight, mark_cold_semantic_loaded, reset_cold_semantic_gate,
};

/// Whether this process keeps a project's embeddings between queries.
static SHARE_EMBEDDINGS: AtomicBool = AtomicBool::new(false);

/// The embeddings this process holds for a store without child layers, or
/// when a layered store's segment cannot be used: those of the project
/// searched last.
///
/// `state` is locked only briefly to read/update `entry` or handle
/// [`release_held_vectors`]; SQLite reads and incremental advances run outside
/// `state` under the keyed `flights` single-flight coordinator so concurrent
/// callers for the same `(db_path, layer)` coalesce to one SQLite read while
/// distinct keys and memory-pressure releases never block.
// ponytail: one cached project per process, read whole again when another
// project is searched. Hold more projects if a server searches several.
#[derive(Default)]
struct HeldEmbeddingsState {
    entry: Option<Arc<Embeddings>>,
    /// Incremented by [`HeldEmbeddingsCache::release`] so an in-flight load
    /// started before a release still serves its caller without repopulating
    /// `entry`.
    generation: u64,
}

struct HeldEmbeddingsCache {
    state: Mutex<HeldEmbeddingsState>,
    flights: SingleFlight<(PathBuf, i64)>,
}

impl HeldEmbeddingsCache {
    fn new() -> Self {
        Self {
            state: Mutex::new(HeldEmbeddingsState::default()),
            flights: SingleFlight::new(),
        }
    }

    fn release(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.entry = None;
        state.generation = state.generation.wrapping_add(1);
    }

    #[cfg(test)]
    fn cached(&self) -> Option<Arc<Embeddings>> {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry
            .as_ref()
            .map(Arc::clone)
    }
}

static HELD_EMBEDDINGS: LazyLock<HeldEmbeddingsCache> = LazyLock::new(HeldEmbeddingsCache::new);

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

pub(super) fn embeddings_shared_in_memory() -> bool {
    SHARE_EMBEDDINGS.load(Ordering::Relaxed)
}

/// Drop the vectors this process holds in its own memory, the heap copy of
/// a store and every layer view, so a daemon over its memory limit gives them
/// back before it would restart (ARCHITECT 4.4). Mapped segments stay: their
/// pages are shared, not the process's own. The next query of each layer
/// builds what it needs again; one running now keeps what it holds until it
/// ends.
pub fn release_held_vectors() {
    HELD_EMBEDDINGS.release();
    vectors().views.clear();
    reset_cold_semantic_gate();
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
        let dim = rem_graph_embed::DIM;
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
        let dim = rem_graph_embed::DIM;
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

/// Every chunk row one layer of one database sees at one revision, in scan
/// order. A layered store's layers share the database, so the layer is part
/// of what the rows belong to: never served to, nor brought forward for,
/// another layer.
#[derive(Clone)]
struct Embeddings {
    db: PathBuf,
    layer: i64,
    revision: ChunkRevision,
    /// The content hash each chunked file's chunks were cut from, by path.
    hashes: HashMap<String, String>,
    rows: Rows,
}

impl Embeddings {
    fn read(store: &Store, view: &ChunkView<'_>) -> anyhow::Result<Self> {
        let mut rows = Rows::default();
        let mut file_of: HashMap<String, u32> = HashMap::new();
        let snapshot = view.snapshot(|id, path, token_count, bytes| {
            rows.push(&mut file_of, id, path, token_count, bytes);
        })?;
        Ok(Self {
            db: store.path().to_path_buf(),
            layer: store.layer(),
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
        let dim = rem_graph_embed::DIM;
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
fn held_embeddings_in(
    store: &Store,
    view: &ChunkView<'_>,
    share_embeddings: bool,
    cache: &HeldEmbeddingsCache,
) -> Option<Arc<Embeddings>> {
    if !share_embeddings {
        return None;
    }
    hold_embeddings(cache, store, view)
        .inspect_err(|error| tracing::warn!(%error, "semantic search: cannot hold embeddings"))
        .ok()
}

/// The embeddings `cache` keeps when they are `store`'s at its current
/// revision. An older revision's are brought to it by the chunks written
/// since ([`Embeddings::advanced`]); otherwise (it held none, another
/// project's, or ones that cannot be brought forward) they are read now and
/// kept in their place.
fn hold_embeddings(
    cache: &HeldEmbeddingsCache,
    store: &Store,
    view: &ChunkView<'_>,
) -> anyhow::Result<Arc<Embeddings>> {
    hold_embeddings_with_hook(cache, store, view, || Ok(())).map(|(embeddings, _)| embeddings)
}

fn hold_embeddings_with_hook(
    cache: &HeldEmbeddingsCache,
    store: &Store,
    view: &ChunkView<'_>,
    mut before_load: impl FnMut() -> anyhow::Result<()>,
) -> anyhow::Result<(Arc<Embeddings>, bool)> {
    enum CacheSlot {
        Hit(Arc<Embeddings>),
        Load {
            start_gen: u64,
            older: Option<Arc<Embeddings>>,
        },
    }

    let revision = view.revision()?;
    let key = (store.path().to_path_buf(), store.layer());
    let matches_key = |held: &Embeddings| held.db == key.0 && held.layer == key.1;
    loop {
        {
            let state = cache.state.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(current) = state.entry.as_ref()
                && matches_key(current)
                && current.revision == revision
            {
                return Ok((Arc::clone(current), false));
            }
        }
        let guard = match cache.flights.enter_or_wait(key.clone()) {
            FlightSlot::Waited => continue,
            FlightSlot::Leader(guard) => guard,
        };
        let slot = {
            let mut state = cache.state.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(current) = state.entry.as_ref()
                && matches_key(current)
                && current.revision == revision
            {
                CacheSlot::Hit(Arc::clone(current))
            } else {
                // Taken out before SQLite I/O so two full projects or two
                // revisions are not held on the heap at once (intentional
                // 1-slot RAM cap) and `Arc::try_unwrap` can upgrade in place
                // when no reader still scans the older revision. Only this
                // layer's own rows are brought forward: another layer's differ
                // in files cut on one side only, which no revision of this one
                // names.
                let older = state.entry.take().filter(|older| matches_key(older));
                CacheSlot::Load {
                    start_gen: state.generation,
                    older,
                }
            }
        };
        let (start_gen, older) = match slot {
            CacheSlot::Hit(hit) => {
                drop(guard);
                return Ok((hit, false));
            }
            CacheSlot::Load { start_gen, older } => (start_gen, older),
        };
        // All SQLite I/O runs outside `cache.state` so fast-path hits, other
        // `(db, layer)` keys, and `release_held_vectors()` never block on I/O.
        let started = std::time::Instant::now();
        before_load()?;
        let mut copied = false;
        let advanced = match older {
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
            None => Embeddings::read(store, view)?,
        });
        tracing::debug!(
            brought_forward,
            copied,
            chunks = current.rows.ids.len(),
            ms = started.elapsed().as_millis() as u64,
            "semantic search: held embeddings follow the stored chunks"
        );
        {
            let mut state = cache.state.lock().unwrap_or_else(PoisonError::into_inner);
            // Respect the `release_held_vectors()` fence: the caller still gets
            // its own `Arc`, but a load started before release cannot
            // repopulate the cache.
            if state.generation == start_gen {
                state.entry = Some(Arc::clone(&current));
            }
        }
        drop(guard);
        return Ok((current, copied));
    }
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
    /// The rows of the layers of its chain other than the root: they depend
    /// on the key alone, so a view moved to a newer segment keeps them.
    delta: Arc<Rows>,
}

impl LayerView {
    /// The view of the layer `key` names over `segment`, which must be of an
    /// epoch at or above the layer's pin on the root and built under pins no
    /// higher than it. The mask is the lens's own exclusions among the root's
    /// rows, plus the rows outside the pin: born after it or dead at it,
    /// which covers rows collected from the store since the segment was made.
    ///
    /// `delta` is the chain's rows of an earlier view under the same key,
    /// read again when `None`.
    fn build(
        key: VectorViewKey,
        segment: Arc<Segment>,
        view: &ChunkView<'_>,
        delta: Option<Arc<Rows>>,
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
        let delta = match delta {
            Some(delta) => delta,
            None => {
                let mut delta = Rows::default();
                let mut file_of = HashMap::new();
                view.layer_rows(|id, path, token_count, bytes| {
                    delta.push(&mut file_of, id, path, token_count, bytes);
                })?;
                Arc::new(delta)
            }
        };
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
        let width_ok = query_vec.len() == rem_graph_embed::DIM;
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
pub(super) const HELD_VIEWS: usize = 64;
/// How long a process waits for another one building the segment it needs.
const BUILD_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

/// This process's segments, cached layer views and failed builds.
/// A failed build is retried after a short cooldown; an existing valid file is
/// always opened first, so a peer can repair the store without restarting us.
#[derive(Default)]
struct Vectors {
    /// By vectors directory.
    segments: HashMap<PathBuf, Arc<Segment>>,
    /// By `(database, layer)`, least recently used first.
    views: Vec<((PathBuf, i64), Arc<LayerView>)>,
    /// Last failed build per store. Throttle builds, never opening a peer's file.
    refused: HashMap<PathBuf, (PathBuf, std::time::Instant, Fallback)>,
    /// `(store, reason)` pairs already logged, so a fallback warns once.
    warned: std::collections::HashSet<(PathBuf, String)>,
    /// Vectors directories of stores without child layers this process
    /// emptied: not looked at again until it maps a segment there.
    emptied: std::collections::HashSet<PathBuf>,
    /// Invalidations published while requests build outside the mutex.
    /// Requests may finish with local `Arc`s, but cannot repopulate the cache.
    generations: HashMap<PathBuf, u64>,
}

static VECTORS: std::sync::LazyLock<Mutex<Vectors>> = std::sync::LazyLock::new(Mutex::default);

fn vectors() -> std::sync::MutexGuard<'static, Vectors> {
    VECTORS.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Vectors {
    fn generation(&self, dir: &Path) -> u64 {
        self.generations.get(dir).copied().unwrap_or_default()
    }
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
    OlderSnapshot,
    NoChildLayers,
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
            Fallback::OlderSnapshot => f.write_str("older-snapshot"),
            Fallback::NoChildLayers => f.write_str("no-child-layers"),
            Fallback::NoBuildStamp => f.write_str("no-build-stamp"),
            Fallback::BuildFailed => f.write_str("build-failed"),
            Fallback::BuildTimeout => f.write_str("build-timeout"),
            Fallback::Invalid(step) => write!(f, "invalid:{step}"),
        }
    }
}

/// How this process's query of `store` reads the vectors. Not sharing:
/// [`Held::None`]. A store with
/// child layers uses the layer's view over the shared segment, built on
/// demand ([`layer_view`]); otherwise, or when that fails, the whole store
/// is held, and the reason is logged once.
fn held_for_in(
    store: &Store,
    view: &ChunkView<'_>,
    share_embeddings: bool,
    cache: &HeldEmbeddingsCache,
) -> Held {
    if !share_embeddings {
        return Held::None;
    }
    match layer_view(store, view) {
        Ok(layer) => return Held::Layer(layer),
        Err(Fallback::OlderSnapshot) => return Held::None,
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
    held_embeddings_in(store, view, share_embeddings, cache).map_or(Held::None, Held::Heap)
}

/// The view of `store`'s layer over the root's shared segment, from this
/// process's views when its key still holds, else built now (the segment
/// too, when missing).
fn layer_view(store: &Store, view: &ChunkView<'_>) -> Result<Arc<LayerView>, Fallback> {
    layer_view_before_publish(store, view, || {})
}

fn layer_view_before_publish(
    store: &Store,
    view: &ChunkView<'_>,
    before_publish: impl FnOnce(),
) -> Result<Arc<LayerView>, Fallback> {
    let failed = |error: &dyn std::fmt::Display| {
        tracing::warn!(%error, "semantic search: cannot read the layer's vector state");
        Fallback::BuildFailed
    };
    let dir = vectors_dir(store);
    let generation = vectors().generation(&dir);
    if store.snapshot_generation() < generation {
        return Err(Fallback::OlderSnapshot);
    }
    let root = store.root_vectors().map_err(|e| failed(&e))?;
    if !root.children {
        return Err(Fallback::NoChildLayers);
    }
    let key = store.vector_view_key().map_err(|e| failed(&e))?;
    let at = (store.path().to_path_buf(), key.layer);
    // A view whose key still holds sees the right rows over any segment of
    // an epoch at or above its pin. It stays on the segment it was built
    // over only while that is the root's current one: otherwise it moves to
    // the current segment, so a removed segment is unmapped and every
    // process converges on one copy (design 3.4). The move masks again and
    // keeps the chain's rows.
    let cached = {
        let held = vectors();
        held.views
            .iter()
            .find(|(k, layer)| *k == at && layer.key == key)
            .map(|(_, layer)| Arc::clone(layer))
    };
    let current = |layer: &LayerView| layer.segment.meta().epoch == root.epoch;
    if let Some(layer) = cached.as_ref().filter(|layer| current(layer)) {
        touch_view(&at, layer);
        return Ok(Arc::clone(layer));
    }
    // Past here the view is missing, stale, or on an older segment. A
    // cached one that cannot move (the current segment is not available)
    // still reads exactly its lens: keep it rather than fall back.
    let keep_cached = |fallback: Fallback| match &cached {
        Some(layer) => {
            touch_view(&at, layer);
            Ok(Arc::clone(layer))
        }
        None => Err(fallback),
    };
    let Some(built) = root.built else {
        return keep_cached(Fallback::NoBuildStamp);
    };
    let meta = SegmentMeta {
        dim: rem_graph_embed::DIM as u32,
        epoch: root.epoch,
        oldest_pin: root.oldest_pin,
        built,
    };
    let segment = match root_segment(&dir, generation, view, meta) {
        Ok(segment) => segment,
        Err(fallback) => return keep_cached(fallback),
    };
    let made = segment.meta();
    if made.oldest_pin > key.root_pin || made.epoch < key.root_pin {
        return keep_cached(Fallback::Invalid("pin"));
    }
    let started = std::time::Instant::now();
    let moved = cached.is_some();
    let delta = cached.map(|layer| Arc::clone(&layer.delta));
    let layer = Arc::new(LayerView::build(key, segment, view, delta).map_err(|e| failed(&e))?);
    tracing::debug!(
        layer = at.1,
        moved,
        delta = layer.delta.ids.len(),
        ms = started.elapsed().as_millis() as u64,
        "semantic search: built a layer's view over the shared vector segment"
    );
    before_publish();
    let mut held = vectors();
    if held.generation(&dir) != generation {
        return Ok(layer);
    }
    held.views.retain(|(k, _)| *k != at);
    if held.views.len() >= HELD_VIEWS {
        held.views.remove(0);
    }
    held.views.push((at, Arc::clone(&layer)));
    Ok(layer)
}

/// Mark `layer`'s view the most recently used, unless another thread
/// replaced it meanwhile.
fn touch_view(at: &(PathBuf, i64), layer: &Arc<LayerView>) {
    let mut held = vectors();
    if let Some(found) = held
        .views
        .iter()
        .position(|(k, v)| k == at && Arc::ptr_eq(v, layer))
    {
        let entry = held.views.remove(found);
        held.views.push(entry);
    }
}

/// The root's segment for `meta`: the one this process maps, the file
/// another process built, or one built now under the build lock (design
/// 3.3). After a build, every other segment and leftover temporary file
/// goes (3.4).
fn root_segment(
    dir: &Path,
    generation: u64,
    view: &ChunkView<'_>,
    meta: SegmentMeta,
) -> Result<Arc<Segment>, Fallback> {
    let path = dir.join(meta.file_name());
    {
        let held = vectors();
        if let Some(segment) = held.segments.get(dir).filter(|s| s.path() == path) {
            return Ok(Arc::clone(segment));
        }
    }
    let open = || Segment::open(&path, meta.dim, meta.epoch, meta.built);
    let segment = build_segment(dir, generation, view, meta, &open)?;
    let segment = Arc::new(segment);
    let mut held = vectors();
    if held.generation(dir) != generation {
        return Ok(segment);
    }
    held.emptied.remove(dir);
    held.refused.remove(dir);
    held.segments.insert(dir.to_owned(), Arc::clone(&segment));
    Ok(segment)
}

fn refuse(dir: &Path, meta: &SegmentMeta, reason: &Fallback) {
    vectors().refused.insert(
        dir.to_owned(),
        (
            dir.join(meta.file_name()),
            std::time::Instant::now(),
            reason.clone(),
        ),
    );
}

/// Build the segment `meta` names under the build lock, unless another
/// process built it while this one waited, and clean the directory after.
fn build_segment(
    dir: &Path,
    generation: u64,
    view: &ChunkView<'_>,
    meta: SegmentMeta,
    open: &dyn Fn() -> Result<Segment, rem_graph_embed::segment::Invalid>,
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
    if vectors().generation(dir) != generation {
        return Err(Fallback::OlderSnapshot);
    }
    if let Ok(segment) = open() {
        return Ok(segment);
    }
    if let Some((failed, since, reason)) = vectors().refused.get(dir)
        && *failed == dir.join(meta.file_name())
        && since.elapsed() < BUILD_WAIT
    {
        return Err(reason.clone());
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
/// building (it holds the lock; the next query tries again). Once emptied,
/// the directory is not looked at again by this process's queries, so a
/// store without child layers costs no file system call per query.
fn drop_leftover_segments(store: &Store) {
    drop_before_disk_cleanup(store, || {});
}

fn drop_before_disk_cleanup(store: &Store, before_disk: impl FnOnce()) {
    let dir = vectors_dir(store);
    let fence = {
        let mut held = vectors();
        if held.emptied.contains(&dir) || store.snapshot_generation() < held.generation(&dir) {
            return;
        }
        let fence = Store::advance_snapshot_generation();
        held.generations.insert(dir.clone(), fence);
        held.views.retain(|((db, _), _)| db != store.path());
        held.segments.remove(&dir);
        held.refused.remove(&dir);
        fence
    };
    before_disk();
    let mark_empty = || {
        let mut held = vectors();
        if held.generation(&dir) == fence && !held.segments.contains_key(&dir) {
            held.emptied.insert(dir.clone());
        }
    };
    if !dir.is_dir() {
        mark_empty();
        return;
    }
    if let Ok(Some(_lock)) = segment::lock_build(&dir, std::time::Duration::ZERO) {
        // A peer may have published a child since the triggering snapshot.
        // Never unlink its file; builders must acquire this lock to replace it.
        if !matches!(store.has_current_child_layers(), Ok(false)) {
            return;
        }
        match segment::remove_others(&dir, None) {
            Ok(removed) => {
                mark_empty();
                if removed > 0 {
                    tracing::info!(
                        removed,
                        "semantic search: removed the vector segments of a store without child layers"
                    );
                }
            }
            Err(error) => tracing::warn!(%error, "semantic search: cannot remove vector segments"),
        }
    }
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
    let Some(built) = root.built else {
        return Ok(heap(Fallback::NoBuildStamp.to_string()));
    };
    let meta = SegmentMeta {
        dim: rem_graph_embed::DIM as u32,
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
    chunk_source_with(
        store,
        SHARE_EMBEDDINGS.load(Ordering::Relaxed),
        &HELD_EMBEDDINGS,
        mark_cold_semantic_loaded,
    )
}

fn chunk_source_with<'a>(
    store: &'a Store,
    share_embeddings: bool,
    cache: &HeldEmbeddingsCache,
    on_cold_loaded: impl FnOnce(),
) -> Option<StoreSource<'a>> {
    match store.chunk_view(rem_graph_embed::DIM) {
        Ok(Some(view)) => {
            let held = held_for_in(store, &view, share_embeddings, cache);
            if !matches!(held, Held::None) {
                on_cold_loaded();
            }
            Some(StoreSource { held, view })
        }
        Ok(None) => {
            // Mark warm even when no chunks exist yet so repos without chunks
            // do not serialize every semantic/explore call forever; if chunks
            // are written later, `HELD_EMBEDDINGS.flights` still coalesces
            // concurrent SQLite reads.
            if share_embeddings {
                on_cold_loaded();
            }
            None
        }
        Err(error) => {
            tracing::warn!(%error, "semantic search skipped: cannot read chunks");
            None
        }
    }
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
        let width_ok = query_vec.len() == rem_graph_embed::DIM;
        let mut dense = Vec::new();
        let mut corpus = Corpus::default();
        let mut vec = vec![0.0f32; rem_graph_embed::DIM];
        let read = self.view.scan(|id, len, bytes| {
            corpus.docs += 1;
            corpus.total_len += u64::from(len);
            // A chunk cut without a model has no embedding: BM25 alone sees it.
            if width_ok && bytes.len() == rem_graph_embed::DIM * 4 {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantic::tests::{Db, db, node, record};
    use rem_graph_core::types::NodeKind;
    use rem_graph_store::ChunkRow;

    /// The store-backed source is the one explore searches, so it is pinned
    /// to the in-memory reference: same chunks, same scores, and ties in
    /// `(path, start line, id)` order whatever order the rows were written in
    /// (Semble breaks ties in its insertion order, which is path order).
    #[test]
    fn the_store_source_ranks_exactly_as_the_in_memory_index() {
        use rem_graph_embed::bm25::{enrich_for_bm25, tokenize};
        use rem_graph_embed::search::{SearchIndex, search_source};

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
            let mut v = vec![0.0f32; rem_graph_embed::DIM];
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
            (0..rem_graph_embed::DIM)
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
        let held = HeldEmbeddingsCache::new();
        // Both passes for one query; the embeddings the second one read from.
        let compare = |db: &Db, context: &str| -> (Arc<Embeddings>, Corpus, usize) {
            let view = || db.store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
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
            (0..rem_graph_embed::DIM)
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
            let view = db.store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
            Embeddings::read(&db.store, &view).unwrap()
        };
        let advance = |db: &Db, held: Embeddings| {
            let view = db.store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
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
        let cache = HeldEmbeddingsCache::new();
        let view = || db.store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
        let older = hold_embeddings(&cache, &db.store, &view()).unwrap();
        same(&older, &held, "held by the process");
        write(&mut db, "t.rs", "h5", &[80]);
        let view = || db.store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
        let (newer, copied_while_shared) =
            hold_embeddings_with_hook(&cache, &db.store, &view(), || Ok(())).unwrap();
        assert!(
            copied_while_shared,
            "an active reader forces a copy instead of mutating its Arc"
        );
        same(&older, &held, "the rows a query was reading");
        same(&newer, &read(&db), "held by the process, a file edited");
        drop((older, newer));
        write(&mut db, "t.rs", "h6", &[81, 82]);
        let view = || db.store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
        let (alone, copied_when_alone) =
            hold_embeddings_with_hook(&cache, &db.store, &view(), || Ok(())).unwrap();
        assert!(
            !copied_when_alone,
            "upgrading without external readers must mutate in place without copying"
        );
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
                [rem_graph_store::EXTRACTION_VERSION_KEY],
            )
            .unwrap();
        assert!(advance(&db, held).is_none(), "the index rebuilt");
        db.store
            .delete_project_metadata(rem_graph_store::EXTRACTION_VERSION_KEY)
            .unwrap();
        assert!(
            advance(&db, read(&db)).is_none(),
            "an index no rebuild finished"
        );
    }

    /// A layered store in its own directory (segments live next to the
    /// database), stamped as a finished rebuild stamps it.
    struct Layered {
        _dir: tempfile::TempDir,
        db: PathBuf,
    }

    fn layered(tag: &str) -> Layered {
        let dir = tempfile::Builder::new().prefix(tag).tempdir().unwrap();
        let db = dir.path().join(".rem-graph").join("rem-graph.db");
        let store = Store::open(&db).unwrap();
        store
            .set_project_metadata(rem_graph_store::EXTRACTION_VERSION_KEY, "1")
            .unwrap();
        Layered { _dir: dir, db }
    }

    impl Layered {
        fn open(&self, layer: i64, mode: rem_graph_store::LensMode) -> Store {
            Store::open_layer(&self.db, layer, mode).unwrap()
        }

        /// One sync of `layer` that changes it.
        fn sync(&self, layer: i64, write: impl FnOnce(&mut Store)) {
            let mut store = self.open(layer, rem_graph_store::LensMode::Sync);
            write(&mut store);
            assert!(store.finish_epoch(None).unwrap(), "layer {layer} changed");
        }

        fn child(&self, branch: &str, parent: i64) -> i64 {
            let store = self.open(1, rem_graph_store::LensMode::Read);
            rem_graph_store::test_support::add_child_layer(&store, branch, parent).unwrap()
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
            held.emptied.remove(&dir);
        }
    }

    fn vec_of(seed: usize) -> Vec<f32> {
        (0..rem_graph_embed::DIM)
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
        let store = l.open(layer, rem_graph_store::LensMode::Read);
        let view = || store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
        let lens = StoreSource {
            view: view(),
            held: Held::None,
        };
        let held = layer_view(&store, &view()).unwrap();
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
    /// Invariant 2 on the heap path: the embeddings held for one layer are
    /// never served to, nor brought forward for, a sibling layer of the same
    /// database. Ticket `a` cut `a.rs` again; ticket `b` still reads the
    /// root's rows for it.
    #[test]
    fn held_embeddings_are_never_another_layers() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("heap-layers");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1), (5, 2)]);
            put(&mut root, "b.rs", "h1", &[(1, 3)]);
        }
        let a = l.child("refs/heads/ticket/x/a", 1);
        let b = l.child("refs/heads/ticket/x/b", 1);
        l.sync(a, |s| put(s, "a.rs", "h2", &[(2, 4)]));
        let slot = HeldEmbeddingsCache::new();
        for layer in [a, b, a] {
            let store = l.open(layer, Read);
            let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
            let held = hold_embeddings(&slot, &store, &view).unwrap();
            let mut lens = Vec::new();
            view.scan(|id, _, _| lens.push(id)).unwrap();
            assert_eq!(held.rows.ids, lens, "layer {layer}");
            assert_eq!(held.layer, layer);
        }
    }

    #[test]
    fn a_layer_view_over_the_segment_reads_exactly_as_its_lens() {
        use rem_graph_store::LensMode::{Read, Write};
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
        let ticket_b_is_stale = || {
            let store = l.open(ticket, Read);
            store
                .chunk_view(rem_graph_embed::DIM)
                .unwrap()
                .unwrap()
                .is_stale("b.rs")
        };
        assert!(ticket_b_is_stale());
        let ticket_before = assert_layer_matches_lens(&l, ticket, "kept");

        // The root moves on twice while both children pin epoch 1.
        l.sync(1, |s| put(s, "b.rs", "h2", &[(1, 5)]));
        l.sync(1, |s| {
            s.delete_file_record("a.rs").unwrap();
            put(s, "f.rs", "h1", &[(1, 6)]);
        });
        // The ticket's key holds, but its view moves to the current
        // segment, keeping its chain's rows.
        let moved = assert_layer_matches_lens(&l, ticket, "root moved, view moved");
        assert_eq!(moved.key, ticket_before.key);
        assert_eq!(moved.segment.meta().epoch, 3, "on the current segment");
        assert!(
            Arc::ptr_eq(&moved.delta, &ticket_before.delta),
            "the chain's rows are not read again"
        );
        for layer in [1, buffer] {
            assert_layer_matches_lens(&l, layer, "root moved");
        }
        // Design 3.4: once each layer queried again, nothing of this process
        // maps the removed segment but the test's own handle.
        assert_eq!(Arc::strong_count(&ticket_before.segment), 1);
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
        l.sync(ticket, |s| put(s, "b.rs", "h9", &[(1, 2)]));
        assert!(!ticket_b_is_stale());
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
        use rem_graph_store::LensMode::{Read, Write};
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
            let view = || store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
            let sources = [
                Held::None,
                Held::Layer(layer_view(&store, &view()).unwrap()),
                Held::Heap(Arc::new(Embeddings::read(&store, &view()).unwrap())),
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
        use rem_graph_store::LensMode::Write;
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
            let store = l.open(ticket, rem_graph_store::LensMode::Read);
            let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
            assert_eq!(layer_view(&store, &view).err(), Some(Fallback::BuildFailed));
            // A rebuild would succeed now; only the cooldown can stop it.
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(
                layer_view(&store, &view).err(),
                Some(Fallback::BuildFailed),
                "not tried again"
            );
            // What the fallback holds reads as the lens does.
            let lens = StoreSource {
                view: store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap(),
                held: Held::None,
            };
            let heap = StoreSource {
                view: store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap(),
                held: Held::Heap(Arc::new(Embeddings::read(&store, &view).unwrap())),
            };
            assert_eq!(bits(heap.scan(&vec_of(4))), bits(lens.scan(&vec_of(4))));
            assert!(l.segments().is_empty(), "{:?}", l.segments());
            // A peer publishes the repaired segment at the same epoch.
            std::fs::write(&path, &original).unwrap();
            assert_layer_matches_lens(&l, ticket, "peer repaired segment");
        }
    }

    #[test]
    fn superseded_cleanup_preserves_the_new_childs_file_and_cache() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("superseded-cleanup");
        put(&mut l.open(1, Write), "a.rs", "h1", &[(1, 1)]);
        let root = l.open(1, Read);
        assert!(!root.root_vectors().unwrap().children);
        let mut child = 0;
        drop_before_disk_cleanup(&root, || {
            child = l.child("refs/heads/new", 1);
            assert_layer_matches_lens(&l, child, "new child");
        });
        assert_eq!(l.segments().len(), 1);
        let request = assert_layer_matches_lens(&l, child, "after old cleanup");
        let weak = Arc::downgrade(&request.segment);
        l.open(1, Write)
            .connection()
            .execute_batch(&format!(
                "DELETE FROM layer_lens WHERE layer={child}; DELETE FROM layers WHERE id={child};"
            ))
            .unwrap();
        drop_leftover_segments(&l.open(1, Read));
        drop(request);
        assert!(weak.upgrade().is_none());
        assert!(l.segments().is_empty());
    }

    #[test]
    fn pinned_snapshot_cannot_rebuild_after_last_child_cleanup() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("late-snapshot");
        put(&mut l.open(1, Write), "a.rs", "h1", &[(1, 1)]);
        let child = l.child("refs/heads/ticket/old", 1);
        let old = l.open(child, Read);
        old.connection().execute_batch("BEGIN DEFERRED").unwrap();
        assert!(old.root_vectors().unwrap().children); // pin the WAL snapshot
        let segment = Arc::downgrade(&assert_layer_matches_lens(&l, child, "old").segment);
        l.open(1, Write)
            .connection()
            .execute_batch(&format!(
                "DELETE FROM layer_lens WHERE layer={child}; DELETE FROM layers WHERE id={child};"
            ))
            .unwrap();
        let root = l.open(1, Read);
        assert!(!root.root_vectors().unwrap().children);
        drop_leftover_segments(&root);
        assert!(segment.upgrade().is_none());
        assert!(old.root_vectors().unwrap().children);
        let view = old.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
        assert_eq!(layer_view(&old, &view).err(), Some(Fallback::OlderSnapshot));
        assert!(l.segments().is_empty());
        let next = l.child("refs/heads/ticket/new", 1);
        let fresh = assert_layer_matches_lens(&l, next, "new child");
        assert_eq!(layer_view(&old, &view).err(), Some(Fallback::OlderSnapshot));
        assert!(Arc::ptr_eq(
            &fresh,
            &assert_layer_matches_lens(&l, next, "cached")
        ));
    }

    #[test]
    fn cleanup_during_view_build_does_not_repopulate_cache() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("late-view");
        put(&mut l.open(1, Write), "a.rs", "h1", &[(1, 1)]);
        let ticket = l.child("refs/heads/ticket/late", 1);
        let (ready, built) = std::sync::mpsc::channel();
        let (resume, cleaned) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let fixture = &l;
            let reader = scope.spawn(move || {
                let store = fixture.open(ticket, Read);
                let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
                let query = vec_of(1);
                let want = bits(
                    StoreSource {
                        view: store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap(),
                        held: Held::None,
                    }
                    .scan(&query),
                );
                let layer = layer_view_before_publish(&store, &view, || {
                    ready.send(()).unwrap();
                    cleaned.recv().unwrap();
                })
                .unwrap();
                assert_eq!(bits(layer.scan(&view, &query)), want);
                Arc::downgrade(&layer.segment)
            });
            built.recv().unwrap();
            l.open(1, Write).connection().execute_batch(&format!(
                "DELETE FROM layer_lens WHERE layer={ticket}; DELETE FROM layers WHERE id={ticket};"
            )).unwrap();
            let root = l.open(1, Read);
            assert!(!root.root_vectors().unwrap().children);
            drop_leftover_segments(&root);
            resume.send(()).unwrap();
            assert!(reader.join().unwrap().upgrade().is_none());
        });
    }

    #[test]
    fn the_last_child_releases_its_cached_view_after_inflight_reads() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("release-last");
        put(&mut l.open(1, Write), "a.rs", "h1", &[(1, 1)]);
        let branch = "refs/heads/ticket/x/1";
        let ticket = l.child(branch, 1);
        let request = assert_layer_matches_lens(&l, ticket, "before removal");
        let segment = Arc::downgrade(&request.segment);
        // Standalone fixture stores have no daemon lease. Remove the leaf and
        // its pin directly; it has no own facts to collect.
        l.open(1, Write)
            .connection()
            .execute_batch(&format!(
                "DELETE FROM layer_lens WHERE layer={ticket}; DELETE FROM layers WHERE id={ticket};"
            ))
            .unwrap();
        let root = l.open(1, Read);
        assert!(!root.root_vectors().unwrap().children);
        drop_leftover_segments(&root);
        assert!(segment.upgrade().is_some());
        drop(request);
        assert!(segment.upgrade().is_none());
    }

    /// A store without child layers keeps no segment: none is built, and one
    /// left from when it had children is removed. A root without chunks of
    /// its own maps an empty segment.
    #[test]
    fn segments_exist_only_while_the_store_has_child_layers() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("children");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1)]);
        }
        let store = l.open(1, Read);
        let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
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
    fn hold_embeddings_coalesces_concurrent_same_revision_loads_outside_mutex() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("hold-coalesce");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1), (5, 2)]);
        }
        let cache = Arc::new(HeldEmbeddingsCache::new());
        // Seed revision 1, then advance the store to revision 2 so the
        // concurrent reload exercises the `advanced()` path.
        {
            let store = l.open(1, Read);
            let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
            let first = hold_embeddings(&cache, &store, &view).unwrap();
            assert_eq!(first.rows.ids.len(), 2);
        }
        l.sync(1, |s| put(s, "b.rs", "h1", &[(1, 3)]));

        let loads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (proceed_tx, proceed_rx) = std::sync::mpsc::channel();

        let (e1, e2) = std::thread::scope(|scope| {
            let db = &l;
            let cache_1 = Arc::clone(&cache);
            let loads_1 = Arc::clone(&loads);
            let t1 = scope.spawn(move || {
                let store = db.open(1, Read);
                let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
                hold_embeddings_with_hook(&cache_1, &store, &view, || {
                    loads_1.fetch_add(1, Ordering::SeqCst);
                    entered_tx.send(()).unwrap();
                    proceed_rx.recv().unwrap();
                    Ok(())
                })
                .unwrap()
            });

            entered_rx.recv().unwrap();
            // `HELD_EMBEDDINGS` state mutex must NOT be held during SQLite I/O.
            assert!(
                cache.state.try_lock().is_ok(),
                "HELD_EMBEDDINGS mutex must stay unlocked during SQLite I/O"
            );

            let cache_2 = Arc::clone(&cache);
            let loads_2 = Arc::clone(&loads);
            let (t2_done_tx, t2_done_rx) = std::sync::mpsc::channel();
            let t2 = scope.spawn(move || {
                let store = db.open(1, Read);
                let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
                let res = hold_embeddings_with_hook(&cache_2, &store, &view, || {
                    loads_2.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
                .unwrap();
                t2_done_tx.send(()).unwrap();
                res
            });

            // Follower waits on SingleFlight while leader is reading SQLite.
            assert!(
                t2_done_rx
                    .recv_timeout(std::time::Duration::from_millis(30))
                    .is_err(),
                "follower must coalesce behind the in-flight leader for the same (db, layer)"
            );
            proceed_tx.send(()).unwrap();
            (t1.join().unwrap(), t2.join().unwrap())
        });

        assert_eq!(
            loads.load(Ordering::SeqCst),
            1,
            "concurrent loads of the same (db, layer) revision must read SQLite exactly once"
        );
        assert!(
            Arc::ptr_eq(&e1.0, &e2.0),
            "follower must reuse the leader's Arc<Embeddings>"
        );
        assert!(!e1.1, "unshared upgrade must run in place without copying");
        assert_eq!(e1.0.rows.ids.len(), 3);
        assert_eq!(cache.flights.in_flight_len(), 0);
    }

    #[test]
    fn hold_embeddings_release_during_load_does_not_repopulate_cache() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("hold-release-fence");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1), (5, 2)]);
        }
        let cache = Arc::new(HeldEmbeddingsCache::new());
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (proceed_tx, proceed_rx) = std::sync::mpsc::channel();

        let loaded = std::thread::scope(|scope| {
            let db = &l;
            let cache_1 = Arc::clone(&cache);
            let reader = scope.spawn(move || {
                let store = db.open(1, Read);
                let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
                hold_embeddings_with_hook(&cache_1, &store, &view, || {
                    entered_tx.send(()).unwrap();
                    proceed_rx.recv().unwrap();
                    Ok(())
                })
                .unwrap()
                .0
            });

            entered_rx.recv().unwrap();
            // `release()` runs immediately without blocking on the in-flight SQLite read.
            cache.release();
            proceed_tx.send(()).unwrap();
            reader.join().unwrap()
        });

        assert_eq!(
            loaded.rows.ids.len(),
            2,
            "in-flight caller still receives the embeddings it loaded"
        );
        assert!(
            cache.cached().is_none(),
            "release_held_vectors() mid-load must prevent stale repopulation"
        );
        assert_eq!(cache.flights.in_flight_len(), 0);
    }

    #[test]
    fn hold_embeddings_distinct_keys_load_in_parallel() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("hold-parallel-layers");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1)]);
        }
        let layer_a = l.child("refs/heads/ticket/x/a", 1);
        let layer_b = l.child("refs/heads/ticket/x/b", 1);
        l.sync(layer_a, |s| put(s, "a.rs", "h2", &[(1, 2)]));
        l.sync(layer_b, |s| put(s, "b.rs", "h1", &[(1, 3)]));

        let cache = Arc::new(HeldEmbeddingsCache::new());
        let (a_entered_tx, a_entered_rx) = std::sync::mpsc::channel();
        let (a_proceed_tx, a_proceed_rx) = std::sync::mpsc::channel();

        std::thread::scope(|scope| {
            let db = &l;
            let cache_a = Arc::clone(&cache);
            let thread_a = scope.spawn(move || {
                let store = db.open(layer_a, Read);
                let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
                hold_embeddings_with_hook(&cache_a, &store, &view, || {
                    a_entered_tx.send(()).unwrap();
                    a_proceed_rx.recv().unwrap();
                    Ok(())
                })
                .unwrap()
                .0
            });

            a_entered_rx.recv().unwrap();
            // Layer B must complete immediately while layer A is paused in SQLite I/O.
            let (b_done_tx, b_done_rx) = std::sync::mpsc::channel();
            let cache_b = Arc::clone(&cache);
            let thread_b = scope.spawn(move || {
                let store = db.open(layer_b, Read);
                let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
                let res = hold_embeddings(&cache_b, &store, &view).unwrap();
                b_done_tx.send(res.layer).unwrap();
            });

            assert_eq!(
                b_done_rx
                    .recv_timeout(std::time::Duration::from_secs(2))
                    .expect("distinct (db, layer) must not block behind layer A"),
                layer_b
            );
            thread_b.join().unwrap();

            a_proceed_tx.send(()).unwrap();
            assert_eq!(thread_a.join().unwrap().layer, layer_a);
        });
        assert_eq!(cache.flights.in_flight_len(), 0);
    }

    #[test]
    fn hold_embeddings_error_during_load_releases_waiter_and_cleans_flight() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("hold-error-recovery");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1), (5, 2)]);
        }
        let cache = Arc::new(HeldEmbeddingsCache::new());
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (fail_tx, fail_rx) = std::sync::mpsc::channel();

        let recovered = std::thread::scope(|scope| {
            let db = &l;
            let cache_1 = Arc::clone(&cache);
            let leader = scope.spawn(move || {
                let store = db.open(1, Read);
                let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
                hold_embeddings_with_hook(&cache_1, &store, &view, || {
                    entered_tx.send(()).unwrap();
                    fail_rx.recv().unwrap();
                    anyhow::bail!("simulated sqlite error")
                })
            });

            entered_rx.recv().unwrap();

            let cache_2 = Arc::clone(&cache);
            let (follower_done_tx, follower_done_rx) = std::sync::mpsc::channel();
            let follower = scope.spawn(move || {
                let store = db.open(1, Read);
                let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
                let res = hold_embeddings(&cache_2, &store, &view).unwrap();
                follower_done_tx.send(()).unwrap();
                res
            });

            assert!(
                follower_done_rx
                    .recv_timeout(std::time::Duration::from_millis(30))
                    .is_err(),
                "follower waits while failing leader is in flight"
            );
            fail_tx.send(()).unwrap();
            assert!(leader.join().unwrap().is_err(), "leader surfaces error");

            follower_done_rx
                .recv_timeout(std::time::Duration::from_secs(2))
                .expect("follower must wake up and take over after leader error");
            follower.join().unwrap()
        });

        assert_eq!(recovered.rows.ids.len(), 2);
        assert!(cache.cached().is_some(), "follower populated cache");
        assert_eq!(cache.flights.in_flight_len(), 0);
    }

    #[test]
    fn chunk_source_warms_active_cold_gate_only_when_embeddings_are_held() {
        use super::super::single_flight::{
            enter_cold_semantic_gate_on, mark_cold_semantic_loaded_on,
        };
        let mut d = db("chunk-source-cold-gate");
        let project = d.store.path().parent().unwrap().to_path_buf();

        // Empty-chunk store: marks warm iff sharing is enabled.
        let gate_empty: SingleFlight<PathBuf> = SingleFlight::new();
        let cache_empty = HeldEmbeddingsCache::new();
        {
            let _guard = enter_cold_semantic_gate_on(
                &gate_empty,
                true,
                true,
                &project,
                "rem_graph_semantic",
                true,
            )
            .expect("cold leader");
            assert!(
                chunk_source_with(&d.store, false, &cache_empty, || {
                    mark_cold_semantic_loaded_on(&gate_empty)
                })
                .is_none()
            );
        }
        assert!(
            enter_cold_semantic_gate_on(
                &gate_empty,
                true,
                true,
                &project,
                "rem_graph_semantic",
                true,
            )
            .is_some(),
            "Ok(None) with share_embeddings=false must not warm the gate"
        );
        {
            let _guard = enter_cold_semantic_gate_on(
                &gate_empty,
                true,
                true,
                &project,
                "rem_graph_semantic",
                true,
            )
            .expect("cold leader");
            assert!(
                chunk_source_with(&d.store, true, &cache_empty, || {
                    mark_cold_semantic_loaded_on(&gate_empty)
                })
                .is_none()
            );
        }
        assert!(
            enter_cold_semantic_gate_on(
                &gate_empty,
                true,
                true,
                &project,
                "rem_graph_semantic",
                true,
            )
            .is_none(),
            "Ok(None) with share_embeddings=true warms the gate so chunkless repos do not serialize"
        );

        // Populated store: share_embeddings=false yields Held::None -> stays cold.
        d.store.upsert_file(&record("a.rs", "h1")).unwrap();
        d.store
            .replace_file_chunks(
                "a.rs",
                "h1",
                &[ChunkRow {
                    start_line: 1,
                    end_line: 3,
                    vec: vec![1.0; rem_graph_embed::DIM],
                    token_count: 5,
                    terms: vec![("alpha".into(), 1)],
                }],
            )
            .unwrap();

        let gate_non_sharing: SingleFlight<PathBuf> = SingleFlight::new();
        let cache = HeldEmbeddingsCache::new();
        {
            let _guard = enter_cold_semantic_gate_on(
                &gate_non_sharing,
                true,
                true,
                &project,
                "rem_graph_semantic",
                true,
            )
            .expect("cold leader");
            let source = chunk_source_with(&d.store, false, &cache, || {
                mark_cold_semantic_loaded_on(&gate_non_sharing)
            })
            .expect("store has chunks");
            assert!(matches!(source.held, Held::None));
        }
        assert!(
            enter_cold_semantic_gate_on(
                &gate_non_sharing,
                true,
                true,
                &project,
                "rem_graph_semantic",
                true,
            )
            .is_some(),
            "Held::None must NOT mark the cold gate warm"
        );
        assert_eq!(gate_non_sharing.in_flight_len(), 0);

        // Populated store with share_embeddings=true yields Held::Heap -> warms gate.
        let gate_sharing: SingleFlight<PathBuf> = SingleFlight::new();
        {
            let _guard = enter_cold_semantic_gate_on(
                &gate_sharing,
                true,
                true,
                &project,
                "rem_graph_semantic",
                true,
            )
            .expect("cold leader");
            let source = chunk_source_with(&d.store, true, &cache, || {
                mark_cold_semantic_loaded_on(&gate_sharing)
            })
            .expect("store has chunks");
            assert!(matches!(source.held, Held::Heap(_)));
            assert_eq!(
                gate_sharing.in_flight_len(),
                0,
                "mark_cold_semantic_loaded releases waiters immediately after load"
            );
        }
        assert!(
            enter_cold_semantic_gate_on(
                &gate_sharing,
                true,
                true,
                &project,
                "rem_graph_semantic",
                true,
            )
            .is_none(),
            "Held::Heap must mark the cold gate warm"
        );
    }
}
