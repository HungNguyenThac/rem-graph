//! The store's searchable chunks as a [`ChunkSource`] for semantic search,
//! and what a server or read-only CLI keeps of them (design AD-2):
//!
//! - a sharing process (the project daemon, an HTTP server) builds and maps
//!   the root's immutable shared base segment (`vectors/root-<epoch>-<rev>.seg`,
//!   see `segment_cache.rs`) for both single-layer and layered stores, layering
//!   bounded root/child deltas on top until compaction; if segments are
//!   unavailable it falls back to holding embeddings on the heap;
//! - a non-sharing process (in-process / sandboxed CLI) maps an existing valid
//!   segment read-only when its pending delta is within the cap (zero disk
//!   writes, zero static caches), otherwise streams SQLite per query.
//!
//! Every path gives the lens's scan and postings to the bit.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use rem_graph_embed::bm25::Posting;
use rem_graph_embed::search::{
    ChunkMeta, ChunkSource, Corpus, SourceChunk, TopK, cosine, cosine_with_norm, norm,
};
use rem_graph_store::{ChunkLocation, ChunkRevision, ChunkView, Store};

use super::lru::BoundedLruMap;
use super::or_empty;
use super::segment_cache::{
    Fallback, LayerView, layer_view, read_only_layer_view, release_held_views, vectors,
};
use super::single_flight::{
    FlightSlot, SingleFlight, mark_cold_semantic_loaded, reset_cold_semantic_gate,
};

/// Whether this process keeps a project's embeddings between queries.
static SHARE_EMBEDDINGS: AtomicBool = AtomicBool::new(false);

/// Maximum number of `(db_path, layer)` stores retained in the heap-fallback
/// embeddings cache.
const MAX_HELD_EMBEDDING_STORES: usize = 4;

/// Soft byte budget across cached heap-fallback stores (`256 MiB`). The most
/// recently inserted store is always retained even when it alone exceeds this
/// budget so single large repos preserve existing behavior.
const MAX_HELD_EMBEDDINGS_BYTES: usize = 256 * 1024 * 1024;

struct HeldEntry {
    embeddings: Arc<Embeddings>,
    bytes: usize,
}

/// Byte- and count-bounded exact-LRU heap fallback cache for stores when their
/// shared vector segment cannot be used.
///
/// `state` is locked only briefly to read/update `entries` or handle
/// [`release_held_vectors`]; SQLite reads, incremental advances, and byte-size
/// accounting run outside `state` under the keyed `flights` single-flight
/// coordinator so concurrent callers for the same `(db_path, layer)` coalesce
/// to one SQLite read while distinct keys and memory-pressure releases never
/// block.
struct HeldEmbeddingsState {
    entries: BoundedLruMap<(PathBuf, i64), HeldEntry>,
    total_bytes: usize,
    max_bytes: usize,
    /// Incremented by [`HeldEmbeddingsCache::release`] so an in-flight load
    /// started before a release still serves its caller without repopulating
    /// `entries`.
    generation: u64,
}

impl HeldEmbeddingsState {
    fn new(max_stores: usize, max_bytes: usize) -> Self {
        Self {
            entries: BoundedLruMap::new(max_stores),
            total_bytes: 0,
            max_bytes,
            generation: 0,
        }
    }

    fn get_matching(
        &mut self,
        key: &(PathBuf, i64),
        revision: &ChunkRevision,
    ) -> Option<Arc<Embeddings>> {
        self.entries
            .get_if(key, |entry| entry.embeddings.revision == *revision)
            .map(|entry| Arc::clone(&entry.embeddings))
    }

    fn take_for_upgrade(
        &mut self,
        key: &(PathBuf, i64),
        revision: &ChunkRevision,
    ) -> Option<Arc<Embeddings>> {
        let can_upgrade = self
            .entries
            .peek(key)
            .is_some_and(|existing| !existing.embeddings.revision.is_newer_than(revision));
        if !can_upgrade {
            return None;
        }
        let removed = self.entries.remove(key)?;
        self.total_bytes = self.total_bytes.saturating_sub(removed.bytes);
        Some(removed.embeddings)
    }

    /// Insert `embeddings` under `key`, enforcing both store-count and byte
    /// bounds while always retaining at least this newest entry. Returns all
    /// displaced entries so the caller drops heavy `Arc<Embeddings>` outside
    /// `HeldEmbeddingsCache::state`.
    #[must_use = "drop displaced embeddings outside the HELD_EMBEDDINGS mutex"]
    fn insert(
        &mut self,
        key: (PathBuf, i64),
        embeddings: Arc<Embeddings>,
        bytes: usize,
    ) -> Vec<HeldEntry> {
        debug_assert_eq!(embeddings.db, key.0);
        debug_assert_eq!(embeddings.layer, key.1);
        let mut displaced = Vec::new();
        if let Some(prev) = self.entries.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(prev.bytes);
            displaced.push(prev);
        }
        while !self.entries.is_empty()
            && (self.entries.len() >= self.entries.max_entries()
                || self.total_bytes.saturating_add(bytes) > self.max_bytes)
        {
            if let Some((_, evicted)) = self.entries.evict_lru() {
                self.total_bytes = self.total_bytes.saturating_sub(evicted.bytes);
                displaced.push(evicted);
            } else {
                break;
            }
        }
        let res = self.entries.insert(key, HeldEntry { embeddings, bytes });
        debug_assert!(res.replaced.is_none(), "existing key already removed above");
        debug_assert!(res.evicted.is_none(), "capacity already enforced above");
        self.total_bytes = self.total_bytes.saturating_add(bytes);
        displaced
    }

    #[must_use = "drop drained embeddings outside the HELD_EMBEDDINGS mutex"]
    fn clear(&mut self) -> Vec<HeldEntry> {
        self.total_bytes = 0;
        self.generation = self.generation.wrapping_add(1);
        self.entries.drain_values()
    }
}

/// Maximum single-flight follower coalescing rounds when a leader exits
/// without a matching revision (error, panic, or concurrent revision advance).
/// After this bound, the caller reads SQLite directly so retries never loop
/// without bound.
const MAX_HOLD_FLIGHT_ATTEMPTS: usize = 2;

struct HeldEmbeddingsCache {
    state: Mutex<HeldEmbeddingsState>,
    flights: SingleFlight<(PathBuf, i64), Arc<Embeddings>>,
}

impl HeldEmbeddingsCache {
    fn new() -> Self {
        Self::with_limits(MAX_HELD_EMBEDDING_STORES, MAX_HELD_EMBEDDINGS_BYTES)
    }

    fn with_limits(max_stores: usize, max_bytes: usize) -> Self {
        Self {
            state: Mutex::new(HeldEmbeddingsState::new(max_stores, max_bytes)),
            flights: SingleFlight::new(),
        }
    }

    fn release(&self) {
        let dropped = self
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        drop(dropped);
    }

    #[cfg(test)]
    fn cached(&self) -> Option<Arc<Embeddings>> {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entries
            .most_recent()
            .map(|entry| Arc::clone(&entry.embeddings))
    }

    #[cfg(test)]
    fn cached_for(&self, db: &std::path::Path, layer: i64) -> Option<Arc<Embeddings>> {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entries
            .peek(&(db.to_path_buf(), layer))
            .map(|entry| Arc::clone(&entry.embeddings))
    }

    #[cfg(test)]
    fn cached_len(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entries
            .len()
    }

    #[cfg(test)]
    fn cached_bytes(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .total_bytes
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
    release_held_views();
    reset_cold_semantic_gate();
}

/// Chunk rows held in memory, in ascending id, with the embeddings decoded
/// and their norms taken once.
#[derive(Clone, Default)]
pub(super) struct Rows {
    pub(super) ids: Vec<i64>,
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
    pub(super) fn push(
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
    pub(super) fn scan(
        &self,
        view: &ChunkView<'_>,
        query_vec: &[f32],
    ) -> (Vec<(i64, f64)>, Corpus) {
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

    /// Bounded top-`max_k` equivalent of [`Self::scan`]: each worker thread
    /// streams scores directly into a local [`TopK`] heap (preserving all ties
    /// at the `max_k`-th score), avoiding the full-corpus score vector.
    pub(super) fn scan_top(
        &self,
        view: &ChunkView<'_>,
        query_vec: &[f32],
        max_k: usize,
    ) -> (Vec<(i64, f64)>, Corpus) {
        let dim = rem_graph_embed::DIM;
        let has_stale = view.has_stale();
        let fresh: Vec<bool> = if has_stale {
            self.paths.iter().map(|path| !view.is_stale(path)).collect()
        } else {
            Vec::new()
        };
        let width_ok = query_vec.len() == dim;
        let mut corpus = Corpus::default();
        let mut scored: Vec<(i64, usize)> = Vec::new();
        for (chunk, file) in self.files.iter().enumerate() {
            if has_stale && !fresh[*file as usize] {
                continue;
            }
            corpus.docs += 1;
            corpus.total_len += u64::from(self.token_counts[chunk]);
            if width_ok && let Some(row) = self.embedded[chunk] {
                scored.push((self.ids[chunk], row as usize));
            }
        }
        if scored.is_empty() || max_k == 0 {
            return (Vec::new(), corpus);
        }
        let qn = norm(query_vec);
        let share = scored.len().div_ceil(workers()).max(1);
        let partials: Vec<Vec<(i64, f64)>> = std::thread::scope(|scope| {
            let handles: Vec<_> = scored
                .chunks(share)
                .map(|rows| {
                    scope.spawn(move || {
                        let mut top = TopK::new(max_k);
                        for &(id, row) in rows {
                            let vec = &self.vecs[row * dim..(row + 1) * dim];
                            top.push(id, cosine_with_norm(query_vec, qn, vec, self.norms[row]));
                        }
                        top.into_vec()
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("a scan band panicked"))
                .collect()
        });
        let mut merged = TopK::new(max_k);
        for part in partials {
            merged.merge_from(part);
        }
        (merged.into_vec(), corpus)
    }

    /// The posting of chunk `id` with term frequency `tf`, when it is one of
    /// these rows and its file is fresh: `(id, tf, token count)`.
    pub(super) fn posting(&self, view: &ChunkView<'_>, id: i64, tf: u32) -> Option<Posting> {
        let chunk = self.ids.binary_search(&id).ok()?;
        let fresh = !view.has_stale() || !view.is_stale(&self.paths[self.files[chunk] as usize]);
        fresh.then(|| (id, tf, self.token_counts[chunk]))
    }

    /// What [`ChunkView::postings`] gives for the same term: of `rows` (a
    /// term's `(id, tf)`), the held chunks of fresh files, each with its
    /// token count. `ids` must be ascending, as a walk of the table reads
    /// them.
    fn postings(&self, view: &ChunkView<'_>, rows: Vec<(i64, u32)>) -> Vec<Posting> {
        let has_stale = view.has_stale();
        let fresh: Vec<bool> = if has_stale {
            self.paths.iter().map(|path| !view.is_stale(path)).collect()
        } else {
            Vec::new()
        };
        let mut out = Vec::with_capacity(rows.len());
        let mut cursor = 0usize;
        for (id, tf) in rows {
            match gallop_search(&self.ids, cursor, id) {
                Ok(chunk) => {
                    cursor = chunk + 1;
                    if !has_stale || fresh[self.files[chunk] as usize] {
                        out.push((id, tf, self.token_counts[chunk]));
                    }
                }
                Err(next) => cursor = next,
            }
        }
        out
    }

    fn estimated_bytes(&self) -> usize {
        use std::mem::size_of;
        let paths_bytes = self
            .paths
            .iter()
            .fold(0usize, |acc, p| acc.saturating_add(p.capacity()));
        self.ids
            .capacity()
            .saturating_mul(size_of::<i64>())
            .saturating_add(
                self.token_counts
                    .capacity()
                    .saturating_mul(size_of::<u32>()),
            )
            .saturating_add(self.files.capacity().saturating_mul(size_of::<u32>()))
            .saturating_add(
                self.embedded
                    .capacity()
                    .saturating_mul(size_of::<Option<u32>>()),
            )
            .saturating_add(self.vecs.capacity().saturating_mul(size_of::<f32>()))
            .saturating_add(self.norms.capacity().saturating_mul(size_of::<f64>()))
            .saturating_add(self.paths.capacity().saturating_mul(size_of::<String>()))
            .saturating_add(paths_bytes)
    }
}

/// Galloping (exponential) search on a sorted slice starting at `from`.
/// Falls back to binary search on `[..from]` if `target < ids[from]`, so it is
/// total even on unsorted input while running in `O(log(delta))` on ascending
/// posting lists from `idx_chunk_terms_term`.
pub(super) fn gallop_search(ids: &[i64], from: usize, target: i64) -> Result<usize, usize> {
    let n = ids.len();
    if from >= n {
        // Past the end stays past the end: every posting of a layer's delta
        // follows the segment's last id.
        if ids.last().is_none_or(|last| *last < target) {
            return Err(n);
        }
        return ids.binary_search(&target);
    }
    match ids[from].cmp(&target) {
        std::cmp::Ordering::Equal => return Ok(from),
        std::cmp::Ordering::Greater => return ids[..from].binary_search(&target),
        std::cmp::Ordering::Less => {}
    }
    let mut step = 1usize;
    let mut lo = from + 1;
    while lo < n && ids[lo] < target {
        let next = lo.saturating_add(step);
        if next >= n {
            return ids[lo..]
                .binary_search(&target)
                .map(|i| lo + i)
                .map_err(|i| lo + i);
        }
        if ids[next] >= target {
            return ids[lo..=next]
                .binary_search(&target)
                .map(|i| lo + i)
                .map_err(|i| lo + i);
        }
        lo = next;
        step = step.saturating_mul(2);
    }
    if lo < n && ids[lo] == target {
        Ok(lo)
    } else {
        Err(lo)
    }
}

pub(super) fn workers() -> usize {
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

    fn estimated_bytes(&self) -> usize {
        use std::mem::size_of;
        let hashes_bytes = self.hashes.iter().fold(0usize, |acc, (k, v)| {
            acc.saturating_add(k.capacity())
                .saturating_add(v.capacity())
        });
        size_of::<Self>()
            .saturating_add(self.db.as_os_str().len())
            .saturating_add(
                self.hashes
                    .capacity()
                    .saturating_mul(size_of::<String>() * 2 + 1),
            )
            .saturating_add(hashes_bytes)
            .saturating_add(self.rows.estimated_bytes())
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
    for _ in 0..MAX_HOLD_FLIGHT_ATTEMPTS {
        {
            let mut state = cache.state.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(current) = state.get_matching(&key, &revision) {
                return Ok((current, false));
            }
        }
        let guard = match cache.flights.enter_or_wait(key.clone()) {
            FlightSlot::Shared(shared) if shared.revision == revision => {
                // Direct O(1) result handoff from the leader: survives
                // concurrent eviction by another key or `release_held_vectors`.
                return Ok((shared, false));
            }
            FlightSlot::Shared(_) | FlightSlot::Aborted => continue,
            FlightSlot::Leader(guard) => guard,
        };
        let slot = {
            let mut state = cache.state.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(current) = state.get_matching(&key, &revision) {
                CacheSlot::Hit(current)
            } else {
                // Only take the existing entry for this exact `(db, layer)` key
                // when it is not strictly newer than our snapshot: enables
                // in-place `Arc::try_unwrap` upgrade without disturbing other
                // cached stores or evicting a newer revision for an older WAL
                // reader.
                let older = state.take_for_upgrade(&key, &revision);
                CacheSlot::Load {
                    start_gen: state.generation,
                    older,
                }
            }
        };
        let (start_gen, older) = match slot {
            CacheSlot::Hit(hit) => {
                guard.complete(Arc::clone(&hit));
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
        let bytes = current.estimated_bytes();
        tracing::debug!(
            brought_forward,
            copied,
            chunks = current.rows.ids.len(),
            bytes,
            ms = started.elapsed().as_millis() as u64,
            "semantic search: held embeddings follow the stored chunks"
        );
        let displaced = {
            let mut state = cache.state.lock().unwrap_or_else(PoisonError::into_inner);
            // Respect the `release_held_vectors()` fence and never let an older
            // WAL snapshot downgrade a newer cached revision of the same key.
            let would_downgrade = state.entries.peek(&key).is_some_and(|existing| {
                existing
                    .embeddings
                    .revision
                    .is_newer_than(&current.revision)
            });
            if state.generation == start_gen && !would_downgrade {
                state.insert(key, Arc::clone(&current), bytes)
            } else {
                Vec::new()
            }
        };
        drop(displaced);
        guard.complete(Arc::clone(&current));
        return Ok((current, copied));
    }

    before_load()?;
    Ok((Arc::new(Embeddings::read(store, view)?), false))
}

/// How a query reads the chunk vectors.
enum Held {
    /// Stream the store for this query, as a single-session process does when
    /// no valid segment within the delta cap is available.
    None,
    /// The whole store held in memory (fallback when the shared segment cannot
    /// be used).
    Heap(Arc<Embeddings>),
    /// The layer's view over the shared memory-mapped segment.
    Layer(Arc<LayerView>),
}

/// How this process's query of `store` reads the vectors. Not sharing: tries a
/// strictly read-only mmap of an existing valid `.seg` on disk (zero disk
/// writes, zero static cache), falling back to [`Held::None`]. Sharing: uses
/// the layer's view over the shared segment, built/compacted on demand
/// ([`layer_view`]); when that fails, falls back to [`Held::Heap`] and logs
/// the reason once.
fn held_for_in(
    store: &Store,
    view: &ChunkView<'_>,
    share_embeddings: bool,
    cache: &HeldEmbeddingsCache,
) -> Held {
    if !share_embeddings {
        return read_only_layer_view(store, view).map_or(Held::None, Held::Layer);
    }
    match layer_view(store, view) {
        Ok(layer) => return Held::Layer(layer),
        Err(Fallback::OlderSnapshot) => return Held::None,
        Err(fallback) => {
            if vectors().record_warned(store.path().to_path_buf(), fallback.to_string()) {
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
            if share_embeddings && !matches!(held, Held::None) {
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

    fn scan_top(&self, query_vec: &[f32], max_k: usize) -> (Vec<(i64, f64)>, Corpus) {
        match &self.held {
            Held::Heap(held) => return held.rows.scan_top(&self.view, query_vec, max_k),
            Held::Layer(layer) => return layer.scan_top(&self.view, query_vec, max_k),
            Held::None => {}
        }
        let qn = norm(query_vec);
        let width_ok = query_vec.len() == rem_graph_embed::DIM;
        let mut top = TopK::new(max_k);
        let mut corpus = Corpus::default();
        let mut vec = vec![0.0f32; rem_graph_embed::DIM];
        let read = self.view.scan(|id, len, bytes| {
            corpus.docs += 1;
            corpus.total_len += u64::from(len);
            if width_ok && max_k > 0 && bytes.len() == rem_graph_embed::DIM * 4 {
                for (x, b) in vec.iter_mut().zip(bytes.as_chunks::<4>().0) {
                    *x = f32::from_le_bytes(*b);
                }
                top.push(id, cosine(query_vec, qn, &vec));
            }
        });
        match read {
            Ok(()) => (top.into_vec(), corpus),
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
    use super::super::segment_cache::{
        COMPACT_MIN_DELTA_ROWS, invalidate_store_vectors, layer_view_before_publish,
        layer_view_counting_builds, read_only_layer_view_capped, release_held_views_for_store,
        should_compact_segment, vector_status,
    };
    use super::*;
    use crate::semantic::tests::{Db, db, node, record};
    use rem_graph_core::index_paths::VECTORS_DIR;
    use rem_graph_core::types::NodeKind;
    use rem_graph_embed::segment;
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
            held.views.retain(|(db, _), _| *db != self.db);
            held.refused.retain(|path, _| !path.starts_with(&dir));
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
        // With only a few rows changed (< COMPACT_MIN_DELTA_ROWS), the base
        // segment at epoch 1 is reused with root delta (0 bytes rewritten).
        l.sync(1, |s| put(s, "b.rs", "h2", &[(1, 5)]));
        l.sync(1, |s| {
            s.delete_file_record("a.rs").unwrap();
            put(s, "f.rs", "h1", &[(1, 6)]);
        });
        for layer in [1, buffer, ticket] {
            let v = assert_layer_matches_lens(&l, layer, "root moved below compaction");
            assert_eq!(
                v.segment.meta().epoch,
                1,
                "stays on base segment at epoch 1"
            );
        }
        assert_eq!(l.segments(), first, "no segment rewrite below threshold");

        // Now cross the compaction floor (256 rows): the root compacts to
        // epoch 4, removing the epoch-1 segment, and the ticket's view moves
        // onto the epoch-4 segment while keeping its chain's rows.
        let bulk: Vec<(usize, usize)> = (0..COMPACT_MIN_DELTA_ROWS)
            .map(|i| (i * 4 + 1, (i % 7) + 1))
            .collect();
        l.sync(1, |s| put(s, "bulk.rs", "h1", &bulk));
        let moved = assert_layer_matches_lens(&l, ticket, "root compacted, view moved");
        assert_eq!(moved.key, ticket_before.key);
        assert_eq!(moved.segment.meta().epoch, 4, "on the compacted segment");
        assert!(
            Arc::ptr_eq(&moved.delta, &ticket_before.delta),
            "the chain's rows are not read again"
        );
        for layer in [1, buffer] {
            assert_layer_matches_lens(&l, layer, "root compacted");
        }
        // Design 3.4: once each layer queried again, nothing of this process
        // maps the removed segment but the test's own handle.
        assert_eq!(Arc::strong_count(&ticket_before.segment), 1);
        assert_eq!(l.segments().len(), 1, "{:?}", l.segments());
        assert!(l.segments()[0].starts_with("root-4-"), "{:?}", l.segments());
        // Built afresh, the ticket's view reads the epoch-4 segment, which
        // holds rows born after its pin and rows dead at it.
        l.forget();
        let fresh = assert_layer_matches_lens(&l, ticket, "root compacted, view rebuilt");
        let seg = &fresh.segment;
        assert_eq!(seg.meta().epoch, 4);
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
    fn pinned_snapshot_cannot_repopulate_after_invalidation_fence() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("late-snapshot");
        put(&mut l.open(1, Write), "a.rs", "h1", &[(1, 1)]);
        let child = l.child("refs/heads/ticket/old", 1);
        let old = l.open(child, Read);
        old.connection().execute_batch("BEGIN DEFERRED").unwrap();
        assert_eq!(old.root_vectors().unwrap().epoch, 1); // pin the WAL snapshot
        let segment = Arc::downgrade(&assert_layer_matches_lens(&l, child, "old").segment);
        let root = l.open(1, Read);
        invalidate_store_vectors(&root);
        assert!(segment.upgrade().is_none());
        let view = old.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
        assert_eq!(layer_view(&old, &view).err(), Some(Fallback::OlderSnapshot));
        let next = l.child("refs/heads/ticket/new", 1);
        let fresh = assert_layer_matches_lens(&l, next, "new child");
        assert_eq!(layer_view(&old, &view).err(), Some(Fallback::OlderSnapshot));
        assert!(Arc::ptr_eq(
            &fresh,
            &assert_layer_matches_lens(&l, next, "cached")
        ));
    }

    #[test]
    fn invalidation_during_view_build_does_not_repopulate_cache() {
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
            let root = l.open(1, Read);
            invalidate_store_vectors(&root);
            resume.send(()).unwrap();
            assert!(reader.join().unwrap().upgrade().is_none());
        });
    }

    #[test]
    fn invalidation_releases_cached_view_after_inflight_reads() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("release-last");
        put(&mut l.open(1, Write), "a.rs", "h1", &[(1, 1)]);
        let branch = "refs/heads/ticket/x/1";
        let ticket = l.child(branch, 1);
        let request = assert_layer_matches_lens(&l, ticket, "before invalidation");
        let segment = Arc::downgrade(&request.segment);
        let root = l.open(1, Read);
        invalidate_store_vectors(&root);
        assert!(segment.upgrade().is_some());
        drop(request);
        assert!(segment.upgrade().is_none());
    }

    #[test]
    fn should_compact_segment_respects_floor_ratio_and_ceiling() {
        // Floor: small repos (base_rows <= 2_560) use COMPACT_MIN_DELTA_ROWS = 256.
        assert!(!should_compact_segment(0, 255));
        assert!(should_compact_segment(0, 256));
        assert!(!should_compact_segment(1_000, 255));
        assert!(should_compact_segment(1_000, 256));
        assert!(!should_compact_segment(2_560, 255));
        assert!(should_compact_segment(2_560, 256));

        // Ratio: medium repos (2_560..=40_960) use 10% of base_rows.
        assert!(!should_compact_segment(10_000, 999));
        assert!(should_compact_segment(10_000, 1_000));
        assert!(!should_compact_segment(25_000, 2_499));
        assert!(should_compact_segment(25_000, 2_500));

        // Ceiling: large repos (>= 40_960) cap at COMPACT_MAX_DELTA_ROWS = 4_096.
        assert!(!should_compact_segment(40_960, 4_095));
        assert!(should_compact_segment(40_960, 4_096));
        assert!(!should_compact_segment(300_000, 4_095));
        assert!(should_compact_segment(300_000, 4_096));
    }

    #[test]
    fn single_layer_segment_reuses_base_across_small_edits_and_compacts_at_threshold() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("single-layer-delta");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1), (5, 2)]);
            put(&mut root, "b.rs", "h1", &[(1, 3), (4, 0)]);
            put(&mut root, "c.rs", "h1", &[(1, 4)]);
            put(&mut root, "d.rs", "h1", &[(1, 5)]);
        }
        let dir = l.db.parent().unwrap().join(VECTORS_DIR);
        let initial = assert_layer_matches_lens(&l, 1, "initial single-layer build");
        assert_eq!(initial.segment.meta().epoch, 1);
        let segs_before = l.segments();
        assert_eq!(segs_before.len(), 1, "{segs_before:?}");
        assert!(segs_before[0].starts_with("root-1-"), "{segs_before:?}");
        let seg_path = dir.join(&segs_before[0]);
        let mtime_before = std::fs::metadata(&seg_path).unwrap().modified().unwrap();

        // 1-file edit under threshold: .seg filename and mtime stay identical
        // (0 bytes rewritten), while scan/postings see the new content immediately.
        l.sync(1, |s| {
            s.upsert_file(&record("a.rs", "h2")).unwrap();
            s.replace_file_chunks(
                "a.rs",
                "h2",
                &[ChunkRow {
                    start_line: 1,
                    end_line: 3,
                    vec: vec_of(11),
                    token_count: 9,
                    terms: vec![("fresh_edit".into(), 2), ("word".into(), 1)],
                }],
            )
            .unwrap();
        });
        let after_edit = assert_layer_matches_lens(&l, 1, "after 1-file edit");
        assert_eq!(after_edit.segment.meta().epoch, 1);
        assert_eq!(l.segments(), segs_before);
        assert_eq!(
            std::fs::metadata(&seg_path).unwrap().modified().unwrap(),
            mtime_before,
            "single-file edit below threshold must not rewrite .seg"
        );
        {
            let store = l.open(1, Read);
            let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
            let src = StoreSource {
                view,
                held: Held::Layer(Arc::clone(&after_edit)),
            };
            assert_eq!(src.postings("fresh_edit").len(), 1);
        }

        // Delete a file, add a new file (with bare chunk), and mark d.rs stale.
        l.sync(1, |s| {
            s.delete_file_record("c.rs").unwrap();
            put(s, "e.rs", "h1", &[(1, 6), (2, 0)]);
            s.upsert_file(&record("d.rs", "h-stale")).unwrap();
        });
        let after_mix = assert_layer_matches_lens(&l, 1, "after delete + add + stale");
        assert_eq!(after_mix.segment.meta().epoch, 1);
        assert_eq!(l.segments(), segs_before);
        assert_eq!(
            std::fs::metadata(&seg_path).unwrap().modified().unwrap(),
            mtime_before
        );

        // Simulate memory-pressure release (views dropped, segment kept) and
        // daemon restart (`forget`: both views and segment cache cleared):
        // must reopen the existing root-1-*.seg from disk with 0 rewrites.
        vectors().views.retain(|(db, _), _| *db != l.db);
        let after_view_drop = assert_layer_matches_lens(&l, 1, "after view release");
        assert_eq!(after_view_drop.segment.meta().epoch, 1);
        l.forget();
        let after_restart = assert_layer_matches_lens(&l, 1, "after restart");
        assert_eq!(after_restart.segment.meta().epoch, 1);
        assert_eq!(l.segments(), segs_before);
        assert_eq!(
            std::fs::metadata(&seg_path).unwrap().modified().unwrap(),
            mtime_before
        );

        // Exceed the compaction floor (256 rows): builds a new .seg at epoch 4
        // and removes the old root-1-*.seg.
        let bulk: Vec<(usize, usize)> = (0..COMPACT_MIN_DELTA_ROWS)
            .map(|i| (i * 3 + 1, (i % 9) + 1))
            .collect();
        l.sync(1, |s| put(s, "bulk.rs", "h1", &bulk));
        let compacted = assert_layer_matches_lens(&l, 1, "after compaction");
        assert_eq!(compacted.segment.meta().epoch, 4);
        assert!(compacted.delta.ids.is_empty());
        let segs_after = l.segments();
        assert_eq!(segs_after.len(), 1, "{segs_after:?}");
        assert!(segs_after[0].starts_with("root-4-"), "{segs_after:?}");
        assert_ne!(segs_after, segs_before);
    }

    #[test]
    fn layered_store_with_root_delta_and_child_delta_matches_lens_bit_for_bit() {
        use rem_graph_store::LensMode::Write;
        let l = layered("layered-root-plus-child-delta");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1), (5, 2)]);
            put(&mut root, "b.rs", "h1", &[(1, 3)]);
            put(&mut root, "c.rs", "h1", &[(1, 4)]);
        }
        // Build base segment at epoch 1.
        let base = assert_layer_matches_lens(&l, 1, "base at epoch 1");
        assert_eq!(base.segment.meta().epoch, 1);

        // Root moves to epoch 2 below compaction threshold.
        l.sync(1, |s| {
            put(s, "a.rs", "h2", &[(2, 5)]);
            put(s, "d.rs", "h1", &[(1, 6), (2, 0)]);
        });

        // Child pins root at epoch 2 (`seg_epoch = 1 < root_pin = 2`), overrides
        // d.rs (born in root delta!) and adds child.rs.
        let child = l.child("refs/heads/ticket/delta/1", 1);
        l.sync(child, |s| {
            put(s, "d.rs", "h-child", &[(3, 7)]);
            put(s, "child.rs", "h1", &[(1, 8), (4, 0)]);
            s.upsert_file(&record("b.rs", "h-stale")).unwrap();
        });

        // Root moves to epoch 3 (deletes c.rs, edits a.rs again) — still below threshold.
        l.sync(1, |s| {
            s.delete_file_record("c.rs").unwrap();
            put(s, "a.rs", "h3", &[(1, 9)]);
            put(s, "e.rs", "h1", &[(1, 10)]);
        });

        // Both child (pinned at 2: base @ 1 + root_delta (1..=2] + child_delta)
        // and root (at 3: base @ 1 + root_delta (1..=3]) stay on base @ 1 and
        // match their lenses to the bit.
        let child_view = assert_layer_matches_lens(&l, child, "child over base+root_delta+child");
        assert_eq!(child_view.segment.meta().epoch, 1);
        assert!(child_view.delta.ids.is_sorted());
        let root_view = assert_layer_matches_lens(&l, 1, "root over base+root_delta");
        assert_eq!(root_view.segment.meta().epoch, 1);
        assert!(root_view.delta.ids.is_sorted());
        assert_eq!(l.segments().len(), 1);
        assert!(l.segments()[0].starts_with("root-1-"));
    }

    /// Both single-layer and layered stores build, keep, and report vector
    /// segments in `vector_status` (including while serving root delta on top
    /// of an older base segment); a root without chunks maps an empty segment.
    #[test]
    fn single_layer_and_layered_stores_use_vector_segments_and_report_status() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("single-and-layered-status");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1)]);
        }
        let dir = l.db.parent().unwrap().join(VECTORS_DIR);
        let status = |s: &Store| vector_status(s, true).unwrap();

        // Single-layer store before first build: heap / not-built (never no-child-layers).
        let store = l.open(1, Read);
        assert_eq!(vector_status(&store, false).unwrap().source, "none");
        let before = status(&store);
        assert_eq!(before.source, "heap", "{before:?}");
        assert_eq!(before.reason.as_deref(), Some("not-built"));
        assert!(before.segment.is_none());

        // After first build on single-layer store: source = "segment".
        assert_layer_matches_lens(&l, 1, "single-layer built");
        let after = status(&store);
        assert_eq!(after.source, "segment", "{after:?}");
        assert_eq!(after.reason, None);
        let (name, epoch, bytes) = after.segment.unwrap();
        assert_eq!((name.as_str(), epoch), (l.segments()[0].as_str(), 1));
        assert_eq!(bytes, std::fs::metadata(dir.join(&name)).unwrap().len());

        // After a small sync (root.epoch = 2 > seg_epoch = 1, using delta):
        // status still reports source = "segment" with base segment's epoch 1.
        l.sync(1, |s| put(s, "b.rs", "h1", &[(1, 2)]));
        let root_e2 = l.open(1, Read);
        assert_eq!(root_e2.root_vectors().unwrap().epoch, 2);
        let with_delta = status(&root_e2);
        assert_eq!(with_delta.source, "segment", "{with_delta:?}");
        assert_eq!(with_delta.segment, Some((name.clone(), 1, bytes)));

        // Adding a child layer reuses the same segment and reports source = "segment".
        let ticket = l.child("refs/heads/ticket/x/1", 1);
        let child = l.open(ticket, Read);
        let child_seen = status(&child);
        assert_eq!(child_seen.source, "segment", "{child_seen:?}");
        assert_eq!(child_seen.segment, Some((name.clone(), 1, bytes)));

        // Corrupting the segment fails closed in status.
        let mut cut = std::fs::read(dir.join(&name)).unwrap();
        cut.pop();
        std::fs::write(dir.join(&name), cut).unwrap();
        assert_eq!(status(&child).reason.as_deref(), Some("invalid:size"));
        assert_eq!(status(&root_e2).reason.as_deref(), Some("invalid:size"));

        // A root without chunks of its own maps an empty segment.
        let empty = layered("empty-root");
        let ticket = empty.child("refs/heads/ticket/x/1", 1);
        empty.sync(ticket, |s| put(s, "a.rs", "h1", &[(1, 1), (2, 0)]));
        let view = assert_layer_matches_lens(&empty, ticket, "an empty root");
        assert!(view.segment.ids().is_empty());
    }

    #[test]
    fn non_sharing_mode_maps_existing_segment_read_only_without_mutating_disk_or_cache() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("readonly-cli-mmap");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1), (5, 2)]);
            put(&mut root, "b.rs", "h1", &[(1, 3), (4, 0)]);
        }
        let dir = l.db.parent().unwrap().join(VECTORS_DIR);
        let cache = HeldEmbeddingsCache::new();

        // 1. No .seg on disk yet: non-sharing mode returns Held::None and
        // creates neither `vectors/` nor `build.lock` nor static cache entries.
        {
            let store = l.open(1, Read);
            let source = chunk_source_with(&store, false, &cache, || {}).unwrap();
            assert!(matches!(source.held, Held::None));
            assert!(!dir.exists(), "non-sharing must never create vectors/");
            assert!(cache.cached().is_none());
            assert!(!vectors().segments.contains_key(&dir));
        }

        // 2. Build a base segment via sharing mode, then edit 1 file so root
        // delta is active on top of base segment @ epoch 1.
        assert_layer_matches_lens(&l, 1, "build base segment");
        let seg_name = l.segments()[0].clone();
        let seg_path = dir.join(&seg_name);
        let original_bytes = std::fs::read(&seg_path).unwrap();
        let _ = std::fs::remove_file(dir.join(segment::BUILD_LOCK));
        l.sync(1, |s| {
            put(s, "a.rs", "h2", &[(1, 7)]);
            put(s, "c.rs", "h1", &[(1, 8)]);
        });
        l.forget();

        // 3. Make `vectors/` strictly read-only on Unix: non-sharing mode must
        // map the existing `.seg` read-only (+ root delta), return Held::Layer,
        // match Held::None bit-for-bit, write nothing, and leave VECTORS empty.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        }
        let entries_before: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        {
            let store = l.open(1, Read);
            let source = chunk_source_with(&store, false, &cache, || {}).unwrap();
            assert!(
                matches!(source.held, Held::Layer(_)),
                "non-sharing mode should mmap existing valid .seg read-only"
            );
            assert!(
                !vectors().segments.contains_key(&dir),
                "non-sharing mode must not populate static VECTORS.segments"
            );
            assert!(
                !vectors().views.iter().any(|((db, _), _)| *db == l.db),
                "non-sharing mode must not populate static VECTORS.views"
            );
            assert!(cache.cached().is_none());

            let lens = StoreSource {
                view: store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap(),
                held: Held::None,
            };
            for query in [vec_of(1), vec_of(7), vec_of(8)] {
                assert_eq!(bits(source.scan(&query)), bits(lens.scan(&query)));
            }
            for term in ["word", "odd", "absent"] {
                let mut got = source.postings(term);
                got.sort_unstable();
                let mut want = lens.postings(term);
                want.sort_unstable();
                assert_eq!(got, want, "term={term}");
            }
        }
        let entries_after: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(entries_after, entries_before, "no files or locks created");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        // 4. Corrupt the digest: non-sharing mode fails closed to Held::None
        // without modifying or rebuilding the file on disk.
        let mut corrupt = original_bytes;
        *corrupt.last_mut().unwrap() ^= 1;
        std::fs::write(&seg_path, &corrupt).unwrap();
        {
            let store = l.open(1, Read);
            let source = chunk_source_with(&store, false, &cache, || {}).unwrap();
            assert!(
                matches!(source.held, Held::None),
                "corrupt .seg must fail closed to Held::None in non-sharing mode"
            );
            assert_eq!(
                std::fs::read(&seg_path).unwrap(),
                corrupt,
                "non-sharing mode must never overwrite a corrupt .seg"
            );
        }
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
            ColdGate, enter_cold_semantic_gate_on, mark_cold_semantic_loaded_on,
        };
        let l = layered("chunk-source-cold-gate");
        let project = l.db.parent().unwrap().to_path_buf();
        let store_empty = l.open(1, rem_graph_store::LensMode::Read);

        // Empty-chunk store: marks warm iff sharing is enabled.
        let gate_empty: ColdGate<PathBuf> = ColdGate::new();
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
                chunk_source_with(&store_empty, false, &cache_empty, || {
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
                chunk_source_with(&store_empty, true, &cache_empty, || {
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
        drop(store_empty);

        // Populated store: share_embeddings=false yields Held::None (no .seg yet) -> stays cold.
        {
            let mut root = l.open(1, rem_graph_store::LensMode::Write);
            root.upsert_file(&record("a.rs", "h1")).unwrap();
            root.replace_file_chunks(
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
        }
        let store = l.open(1, rem_graph_store::LensMode::Read);

        let gate_non_sharing: ColdGate<PathBuf> = ColdGate::new();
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
            let source = chunk_source_with(&store, false, &cache, || {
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

        // Populated store with share_embeddings=true builds/maps the segment (Held::Layer) -> warms gate.
        let gate_sharing: ColdGate<PathBuf> = ColdGate::new();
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
            let source = chunk_source_with(&store, true, &cache, || {
                mark_cold_semantic_loaded_on(&gate_sharing)
            })
            .expect("store has chunks");
            assert!(matches!(source.held, Held::Layer(_)));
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
            "Held::Layer must mark the cold gate warm"
        );
    }

    #[test]
    fn single_layer_hard_delete_compacts_at_threshold_with_zero_new_rows() {
        use rem_graph_store::LensMode::Write;
        let l = layered("hard-delete-compact");
        let bulk: Vec<(usize, usize)> = (0..COMPACT_MIN_DELTA_ROWS)
            .map(|i| (i * 3 + 1, (i % 7) + 1))
            .collect();
        {
            let mut root = l.open(1, Write);
            put(&mut root, "keep.rs", "h1", &[(1, 1), (5, 2)]);
            put(&mut root, "drop.rs", "h1", &bulk);
        }
        let initial = assert_layer_matches_lens(&l, 1, "initial bulk base");
        assert_eq!(initial.segment.meta().epoch, 1);

        // Hard-delete `drop.rs` (256 rows removed, 0 new rows born): must still
        // trigger compaction to epoch 2 and match the lens bit-for-bit.
        l.sync(1, |s| {
            s.delete_file_record("drop.rs").unwrap();
        });
        let after = assert_layer_matches_lens(&l, 1, "after 256 hard deletes");
        assert_eq!(
            after.segment.meta().epoch,
            2,
            "hard-deleting >= COMPACT_MIN_DELTA_ROWS must compact the segment"
        );
        assert!(after.delta.ids.is_empty());
        assert_eq!(l.segments().len(), 1);
        assert!(l.segments()[0].starts_with("root-2-"), "{:?}", l.segments());
    }

    #[test]
    fn concurrent_warm_compaction_coalesces_to_one_segment_build_via_single_flight() {
        use rem_graph_store::LensMode::{Read, Write};
        use std::sync::Barrier;
        use std::sync::atomic::AtomicUsize;

        let l = layered("concurrent-compact");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1), (5, 2)]);
        }
        let child = l.child("refs/heads/ticket/sf/1", 1);
        l.sync(child, |s| put(s, "child.rs", "h1", &[(1, 3)]));

        // Warm both root and child at epoch 1.
        let _ = assert_layer_matches_lens(&l, 1, "warm root");
        let _ = assert_layer_matches_lens(&l, child, "warm child");

        // Cross compaction threshold on root (epoch 2).
        let bulk: Vec<(usize, usize)> = (0..COMPACT_MIN_DELTA_ROWS)
            .map(|i| (i * 3 + 1, (i % 7) + 1))
            .collect();
        l.sync(1, |s| put(s, "bulk.rs", "h1", &bulk));

        // 3 root threads (same `(db, layer)` -> VIEW_FLIGHTS) + 1 child thread
        // (different layer, same `dir` -> SEGMENT_FLIGHTS) all hit epoch 2
        // simultaneously: exactly 1 segment build must occur.
        let builds = AtomicUsize::new(0);
        let barrier = Barrier::new(4);
        let results: Vec<(i64, Arc<LayerView>)> = std::thread::scope(|scope| {
            let layers = [1, 1, 1, child];
            let handles: Vec<_> = layers
                .into_iter()
                .map(|layer| {
                    let l = &l;
                    let builds = &builds;
                    let barrier = &barrier;
                    scope.spawn(move || {
                        let store = l.open(layer, Read);
                        let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
                        barrier.wait();
                        let lv = layer_view_counting_builds(&store, &view, || {
                            builds.fetch_add(1, Ordering::SeqCst);
                            std::thread::sleep(std::time::Duration::from_millis(30));
                        })
                        .unwrap();
                        (layer, lv)
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });

        assert_eq!(
            builds.load(Ordering::SeqCst),
            1,
            "concurrent compaction across same and distinct layers must build the segment once"
        );
        let first_seg = &results[0].1.segment;
        assert_eq!(first_seg.meta().epoch, 2);
        for (layer, lv) in &results {
            assert!(
                Arc::ptr_eq(&lv.segment, first_seg),
                "layer {layer} must share the exact compacted Arc<Segment>"
            );
        }
        // All 3 root callers coalesce to the same Arc<LayerView>.
        assert!(Arc::ptr_eq(&results[0].1, &results[1].1));
        assert!(Arc::ptr_eq(&results[0].1, &results[2].1));
    }

    #[test]
    fn read_only_cli_skips_stale_segment_above_delta_cap() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("readonly-delta-cap");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1)]);
        }
        assert_layer_matches_lens(&l, 1, "base epoch 1");
        // Add 3 new chunks (born = 3).
        l.sync(1, |s| {
            put(s, "b.rs", "h1", &[(1, 2), (4, 3), (7, 4)]);
        });

        let store = l.open(1, Read);
        let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
        // Below cap (3 < 4): maps existing `.seg` read-only.
        let mapped = read_only_layer_view_capped(&store, &view, 4);
        assert!(mapped.is_some(), "delta below cap should map .seg");
        // At/above cap (3 >= 3): skips `.seg` so CLI falls back to streaming Held::None.
        let skipped = read_only_layer_view_capped(&store, &view, 3);
        assert!(
            skipped.is_none(),
            "delta at/above cap must skip stale .seg before loading unbounded delta"
        );
    }

    #[test]
    fn corrupt_newer_segment_fails_closed_without_falling_back_to_older_epoch() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("corrupt-newer-seg");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1)]);
        }
        assert_layer_matches_lens(&l, 1, "epoch 1 base");
        let dir = l.db.parent().unwrap().join(VECTORS_DIR);
        let seg1_name = l.segments()[0].clone();
        let seg1_bytes = std::fs::read(dir.join(&seg1_name)).unwrap();

        // Advance root to epoch 2 and plant a truncated `root-2-*.seg` next to
        // the valid `root-1-*.seg`.
        l.sync(1, |s| put(s, "b.rs", "h1", &[(1, 2)]));
        let store = l.open(1, Read);
        let root = store.root_vectors().unwrap();
        let meta2 = rem_graph_embed::segment::SegmentMeta {
            dim: rem_graph_embed::DIM as u32,
            epoch: root.epoch,
            oldest_pin: root.oldest_pin,
            built: root.built.unwrap(),
        };
        let seg2_path = dir.join(meta2.file_name());
        std::fs::write(&seg2_path, &seg1_bytes[..16]).unwrap();
        l.forget();

        // `vector_status` must fail closed on the corrupt epoch-2 file, not
        // silently serve epoch 1.
        let status = vector_status(&store, true).unwrap();
        assert_eq!(status.source, "heap", "{status:?}");
        assert_eq!(
            status.reason.as_deref(),
            Some("invalid:magic"),
            "{status:?}"
        );

        // Read-only CLI path must also fail closed to `None` (`Held::None`).
        let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
        assert!(
            read_only_layer_view_capped(&store, &view, 4_096).is_none(),
            "read-only CLI must not silently serve an older segment behind a corrupt newer one"
        );

        // When `vectors/` is read-only so the daemon cannot repair the corrupt
        // file, `layer_view` must preserve `Invalid("size")` instead of hiding
        // it behind `BuildFailed`.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
            let err = layer_view(&store, &view).err();
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(
                err,
                Some(Fallback::Invalid("magic")),
                "unwritable repair must preserve the underlying integrity error"
            );
        }
    }

    #[test]
    fn release_held_vectors_during_layer_view_build_prevents_cache_repopulation() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("release-view-fence");
        put(&mut l.open(1, Write), "a.rs", "h1", &[(1, 1)]);
        let (built_tx, built_rx) = std::sync::mpsc::channel();
        let (resume_tx, resume_rx) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let l = &l;
            let reader = scope.spawn(move || {
                let store = l.open(1, Read);
                let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
                layer_view_before_publish(&store, &view, || {
                    built_tx.send(()).unwrap();
                    resume_rx.recv().unwrap();
                })
                .unwrap()
            });
            built_rx.recv().unwrap();
            release_held_views_for_store(&l.db);
            resume_tx.send(()).unwrap();
            let served = reader.join().unwrap();
            assert_eq!(served.segment.meta().epoch, 1);
        });
        assert!(
            !vectors().views.iter().any(|((db, _), _)| *db == l.db),
            "in-flight layer_view started before release_held_vectors must not repopulate views"
        );
        // Subsequent query populates views normally.
        let fresh = assert_layer_matches_lens(&l, 1, "rebuilt after release");
        assert!(
            vectors()
                .views
                .iter()
                .any(|((db, _), v)| *db == l.db && Arc::ptr_eq(v, &fresh))
        );
    }

    #[test]
    fn hold_embeddings_preserves_unrelated_cached_key_during_io_and_on_error() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("hold-preserve-unrelated");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1)]);
        }
        let layer_a = l.child("refs/heads/ticket/keep/a", 1);
        let layer_b = l.child("refs/heads/ticket/keep/b", 1);
        l.sync(layer_a, |s| put(s, "a.rs", "h2", &[(1, 2)]));
        l.sync(layer_b, |s| put(s, "b.rs", "h1", &[(1, 3)]));

        let cache = Arc::new(HeldEmbeddingsCache::new());
        let cached_a = {
            let store_a = l.open(layer_a, Read);
            let view_a = store_a.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
            hold_embeddings(&cache, &store_a, &view_a).unwrap()
        };

        // Start loading unrelated layer B and fail before completion: layer A
        // must remain cached both during B's I/O and after B's error.
        let store_b = l.open(layer_b, Read);
        let view_b = store_b.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
        let err = hold_embeddings_with_hook(&cache, &store_b, &view_b, || {
            let mid = cache
                .cached()
                .expect("unrelated key A must remain cached during B's SQLite I/O");
            assert!(Arc::ptr_eq(&mid, &cached_a));
            anyhow::bail!("simulated B failure")
        });
        assert!(err.is_err());
        let after = cache
            .cached()
            .expect("unrelated key A must survive B's load failure");
        assert!(Arc::ptr_eq(&after, &cached_a));
    }

    #[test]
    fn hold_embeddings_follower_gets_leader_arc_directly_even_after_release() {
        use rem_graph_store::LensMode::{Read, Write};
        use std::sync::atomic::AtomicUsize;

        let l = layered("hold-direct-handoff");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1), (5, 2)]);
        }
        let cache = Arc::new(HeldEmbeddingsCache::new());
        let loads = Arc::new(AtomicUsize::new(0));
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (proceed_tx, proceed_rx) = std::sync::mpsc::channel();

        let (e1, e2) = std::thread::scope(|scope| {
            let db = &l;
            let c1 = Arc::clone(&cache);
            let l1 = Arc::clone(&loads);
            let t1 = scope.spawn(move || {
                let store = db.open(1, Read);
                let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
                hold_embeddings_with_hook(&c1, &store, &view, || {
                    l1.fetch_add(1, Ordering::SeqCst);
                    entered_tx.send(()).unwrap();
                    proceed_rx.recv().unwrap();
                    Ok(())
                })
                .unwrap()
                .0
            });

            entered_rx.recv().unwrap();

            let c2 = Arc::clone(&cache);
            let l2 = Arc::clone(&loads);
            let (t2_done_tx, t2_done_rx) = std::sync::mpsc::channel();
            let t2 = scope.spawn(move || {
                let store = db.open(1, Read);
                let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
                let res = hold_embeddings_with_hook(&c2, &store, &view, || {
                    l2.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
                .unwrap()
                .0;
                t2_done_tx.send(()).unwrap();
                res
            });

            // Deterministically wait until follower `t2` is registered on `t1`'s
            // `SingleFlight` `Condvar` (avoids sleep-based timing races under
            // heavy parallel test load).
            let key = (l.db.clone(), 1);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while cache.flights.waiter_count(&key) == 0 {
                assert!(
                    std::time::Instant::now() < deadline,
                    "timed out waiting for follower to enter SingleFlight"
                );
                std::thread::yield_now();
            }
            assert!(
                t2_done_rx.try_recv().is_err(),
                "follower must still be waiting on SingleFlight before leader finishes"
            );
            // Release mid-flight so `state.entries` stays empty after leader finishes.
            cache.release();
            proceed_tx.send(()).unwrap();
            (t1.join().unwrap(), t2.join().unwrap())
        });

        assert_eq!(
            loads.load(Ordering::SeqCst),
            1,
            "follower must receive leader's Arc directly without a second SQLite read"
        );
        assert!(Arc::ptr_eq(&e1, &e2));
        assert!(
            cache.cached().is_none(),
            "release fence kept cache empty while both in-flight callers were served"
        );
    }

    #[test]
    fn hold_embeddings_older_snapshot_does_not_downgrade_newer_cached_revision() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("hold-no-downgrade");
        {
            let mut root = l.open(1, Write);
            put(&mut root, "a.rs", "h1", &[(1, 1)]);
        }
        // Pin an open SQLite WAL read snapshot at revision 1 BEFORE revision 2 commits.
        let store_rev1 = l.open(1, Read);
        store_rev1
            .connection()
            .execute_batch("BEGIN DEFERRED")
            .unwrap();
        let view_rev1 = store_rev1
            .chunk_view(rem_graph_embed::DIM)
            .unwrap()
            .unwrap();
        let rev1 = view_rev1.revision().unwrap();

        l.sync(1, |s| put(s, "b.rs", "h1", &[(1, 2), (5, 3)]));
        let store_rev2 = l.open(1, Read);
        let view_rev2 = store_rev2
            .chunk_view(rem_graph_embed::DIM)
            .unwrap()
            .unwrap();
        let rev2 = view_rev2.revision().unwrap();
        assert!(
            rev2.is_newer_than(&rev1),
            "rev2 must be strictly newer than rev1 within the same build"
        );

        let cache = HeldEmbeddingsCache::new();
        let newer = hold_embeddings(&cache, &store_rev2, &view_rev2).unwrap();
        assert_eq!(newer.rows.ids.len(), 3);

        // Older WAL snapshot must still receive its own rev1 rows, without
        // evicting or downgrading the newer rev2 entry in `cache`.
        let older = hold_embeddings(&cache, &store_rev1, &view_rev1).unwrap();
        assert_eq!(older.rows.ids.len(), 1);
        store_rev1.connection().execute_batch("COMMIT").unwrap();
        let cached = cache.cached().expect("rev2 must remain cached");
        assert!(
            Arc::ptr_eq(&cached, &newer),
            "older snapshot must never downgrade a newer cached revision"
        );
    }

    #[test]
    fn explore_symbol_route_releases_active_cold_semantic_flight_before_guard_drop() {
        use super::super::single_flight::{enter_cold_semantic_gate_on, global_cold_gate};
        use rem_graph_core::types::NodeKind;

        let project = std::env::temp_dir().join(format!(
            "rem-graph-symbol-flight-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let index_dir = project.join(".rem-graph");
        std::fs::create_dir_all(&index_dir).unwrap();
        std::fs::write(
            project.join("lib.rs"),
            "pub fn UniqueSymbolRouteTarget() {}\n",
        )
        .unwrap();

        {
            let mut store = Store::open(&index_dir.join("rem-graph.db")).unwrap();
            store.upsert_file(&record("lib.rs", "h1")).unwrap();
            store
                .upsert_nodes(&[super::super::tests::node(
                    "UniqueSymbolRouteTarget",
                    "lib.rs",
                    1,
                    1,
                    NodeKind::Function,
                )])
                .unwrap();
        }
        let paths = rem_graph_core::IndexPaths::resolve(&project, None).unwrap();
        rem_graph_store::test_support::finalize_current_test_fixture(&paths).unwrap();

        let gate = global_cold_gate();
        let canonical = std::fs::canonicalize(&project).unwrap();
        let guard =
            enter_cold_semantic_gate_on(gate, true, true, &project, "rem_graph_explore", true)
                .expect("cold explore leader claims flight");
        assert!(
            gate.is_key_in_flight(&canonical),
            "key must be in flight before explore runs"
        );

        let mut engine = crate::RemGraphEngine::open(&project).unwrap();
        engine.set_semantic_root(true);
        let result = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({ "query": "UniqueSymbolRouteTarget" }),
        );
        assert_ne!(result.is_error, Some(true));

        // Checked BEFORE dropping `guard`: `RemGraphEngine::semantic_seeds`
        // must have called `release_cold_semantic_flight()` on `Route::Symbol`
        // without marking the project warm.
        assert!(
            !gate.is_key_in_flight(&canonical),
            "symbol-route explore must release the active cold flight before guard drop"
        );
        assert!(
            !gate.is_warm(&canonical),
            "symbol-route explore must NOT mark the project warm"
        );

        drop(guard);
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn hold_embeddings_caches_multiple_stores_without_rereading_sqlite() {
        let mut dbs: Vec<Db> = (0..5)
            .map(|i| {
                let mut d = db(&format!("multi-store-{i}"));
                put(&mut d.store, &format!("f{i}.rs"), "h1", &[(1, i + 1)]);
                d
            })
            .collect();
        let cache = HeldEmbeddingsCache::new();

        // Populate 4 distinct stores (exact capacity `MAX_HELD_EMBEDDING_STORES`).
        let mut held_arcs = Vec::new();
        for d in dbs.iter().take(MAX_HELD_EMBEDDING_STORES) {
            let view = d.store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
            let arc = hold_embeddings(&cache, &d.store, &view).unwrap();
            held_arcs.push(arc);
        }
        assert_eq!(cache.cached_len(), MAX_HELD_EMBEDDING_STORES);

        // Interleaved queries across all 4 stores must hit cache with 0 SQLite
        // re-reads. Touch store 0 last so store 1 is the true LRU entry.
        for idx in [2, 3, 1, 0, 2, 3, 0] {
            let d = &dbs[idx];
            let view = d.store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
            let (got, copied) = hold_embeddings_with_hook(&cache, &d.store, &view, || {
                anyhow::bail!("cached store {idx} must not re-read SQLite")
            })
            .unwrap();
            assert!(!copied);
            assert!(Arc::ptr_eq(&got, &held_arcs[idx]));
        }

        // Loading a 5th store evicts LRU store 1 while keeping hot stores 0, 2, 3, 4.
        {
            let d4 = &dbs[4];
            let view4 = d4.store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
            let arc4 = hold_embeddings(&cache, &d4.store, &view4).unwrap();
            held_arcs.push(arc4);
        }
        assert_eq!(cache.cached_len(), MAX_HELD_EMBEDDING_STORES);
        assert!(
            cache
                .cached_for(&dbs[1].path, dbs[1].store.layer())
                .is_none(),
            "least-recently-used store 1 must be evicted"
        );
        for idx in [0, 2, 3, 4] {
            let d = &dbs[idx];
            let view = d.store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
            let (got, _) = hold_embeddings_with_hook(&cache, &d.store, &view, || {
                anyhow::bail!("hot store {idx} must remain cached")
            })
            .unwrap();
            assert!(Arc::ptr_eq(&got, &held_arcs[idx]));
        }
        // Keep dbs mutable reference silence clean if needed.
        dbs.clear();
    }

    #[test]
    fn hold_embeddings_enforces_byte_budget_with_lru_and_keeps_single_oversized_store() {
        let make_db = |name: &str, chunks: usize| {
            let mut d = db(name);
            let spec: Vec<(usize, usize)> = (0..chunks).map(|i| (i * 4 + 1, (i % 7) + 1)).collect();
            put(&mut d.store, "main.rs", "h1", &spec);
            d
        };

        let db_a = make_db("byte-cap-a", 4);
        let db_b = make_db("byte-cap-b", 4);
        let db_c = make_db("byte-cap-c", 4);
        let db_big = make_db("byte-cap-big", 40);

        // Measure one small store's exact estimated footprint, then pick a byte
        // budget that fits 2 small stores comfortably but NOT 3, and is strictly
        // smaller than `db_big`.
        let probe_cache = HeldEmbeddingsCache::new();
        let small_bytes = {
            let view = db_a
                .store
                .chunk_view(rem_graph_embed::DIM)
                .unwrap()
                .unwrap();
            hold_embeddings(&probe_cache, &db_a.store, &view)
                .unwrap()
                .estimated_bytes()
        };
        let big_bytes = {
            let view = db_big
                .store
                .chunk_view(rem_graph_embed::DIM)
                .unwrap()
                .unwrap();
            hold_embeddings(&probe_cache, &db_big.store, &view)
                .unwrap()
                .estimated_bytes()
        };
        let budget = small_bytes * 2 + small_bytes / 2;
        assert!(
            big_bytes > budget,
            "oversized fixture ({big_bytes} B) must exceed budget ({budget} B)"
        );

        let cache = HeldEmbeddingsCache::with_limits(MAX_HELD_EMBEDDING_STORES, budget);
        let arc_a = {
            let view = db_a
                .store
                .chunk_view(rem_graph_embed::DIM)
                .unwrap()
                .unwrap();
            hold_embeddings(&cache, &db_a.store, &view).unwrap()
        };
        let _arc_b = {
            let view = db_b
                .store
                .chunk_view(rem_graph_embed::DIM)
                .unwrap()
                .unwrap();
            hold_embeddings(&cache, &db_b.store, &view).unwrap()
        };
        assert_eq!(cache.cached_len(), 2);
        assert!(cache.cached_bytes() <= budget);

        // Touch store A so store B becomes the LRU entry.
        {
            let view = db_a
                .store
                .chunk_view(rem_graph_embed::DIM)
                .unwrap()
                .unwrap();
            let (hit, _) = hold_embeddings_with_hook(&cache, &db_a.store, &view, || {
                anyhow::bail!("store A must hit cache")
            })
            .unwrap();
            assert!(Arc::ptr_eq(&hit, &arc_a));
        }

        // Loading store C exceeds byte cap (3 * small > 2.5 * small): evicts LRU B,
        // keeps hot A and newly loaded C within budget.
        let arc_c = {
            let view = db_c
                .store
                .chunk_view(rem_graph_embed::DIM)
                .unwrap()
                .unwrap();
            hold_embeddings(&cache, &db_c.store, &view).unwrap()
        };
        assert_eq!(cache.cached_len(), 2);
        assert!(cache.cached_bytes() <= budget);
        assert!(cache.cached_for(&db_b.path, db_b.store.layer()).is_none());
        assert!(Arc::ptr_eq(
            &cache.cached_for(&db_a.path, db_a.store.layer()).unwrap(),
            &arc_a
        ));
        assert!(Arc::ptr_eq(
            &cache.cached_for(&db_c.path, db_c.store.layer()).unwrap(),
            &arc_c
        ));

        // Loading a single store larger than `budget` evicts all older entries
        // and retains itself as the sole cached entry so single large repos
        // never regress.
        let arc_big = {
            let view = db_big
                .store
                .chunk_view(rem_graph_embed::DIM)
                .unwrap()
                .unwrap();
            hold_embeddings(&cache, &db_big.store, &view).unwrap()
        };
        assert_eq!(cache.cached_len(), 1);
        assert_eq!(cache.cached_bytes(), big_bytes);
        let (big_hit, _) = {
            let view = db_big
                .store
                .chunk_view(rem_graph_embed::DIM)
                .unwrap()
                .unwrap();
            hold_embeddings_with_hook(&cache, &db_big.store, &view, || {
                anyhow::bail!("oversized sole store must hit cache")
            })
            .unwrap()
        };
        assert!(Arc::ptr_eq(&big_hit, &arc_big));
    }

    #[test]
    fn hold_embeddings_in_place_upgrade_and_release_fence_in_multi_store_cache() {
        let mut db_a = db("multi-upgrade-a");
        put(&mut db_a.store, "a.rs", "h1", &[(1, 1), (5, 2)]);
        let mut db_b = db("multi-upgrade-b");
        put(&mut db_b.store, "b.rs", "h1", &[(1, 3)]);

        let cache = HeldEmbeddingsCache::new();
        {
            let view_a = db_a
                .store
                .chunk_view(rem_graph_embed::DIM)
                .unwrap()
                .unwrap();
            let _ = hold_embeddings(&cache, &db_a.store, &view_a).unwrap();
        }
        let arc_b = {
            let view_b = db_b
                .store
                .chunk_view(rem_graph_embed::DIM)
                .unwrap()
                .unwrap();
            hold_embeddings(&cache, &db_b.store, &view_b).unwrap()
        };
        assert_eq!(cache.cached_len(), 2);

        // Advance store A with no external Arc holder: upgrades in-place
        // (`copied == false`) without evicting or disturbing store B.
        put(&mut db_a.store, "a2.rs", "h1", &[(1, 4)]);
        let (upgraded_a, copied) = {
            let view_a = db_a
                .store
                .chunk_view(rem_graph_embed::DIM)
                .unwrap()
                .unwrap();
            hold_embeddings_with_hook(&cache, &db_a.store, &view_a, || Ok(())).unwrap()
        };
        assert!(!copied, "sole-owned store A must upgrade in place");
        assert_eq!(upgraded_a.rows.ids.len(), 3);
        assert_eq!(cache.cached_len(), 2);
        assert!(Arc::ptr_eq(
            &cache.cached_for(&db_b.path, db_b.store.layer()).unwrap(),
            &arc_b
        ));

        // Calling `release()` mid-load empties all stores, resets byte count to
        // 0, and blocks the in-flight load from repopulating the cache.
        let mut db_c = db("multi-upgrade-c");
        put(&mut db_c.store, "c.rs", "h1", &[(1, 5)]);
        let view_c = db_c
            .store
            .chunk_view(rem_graph_embed::DIM)
            .unwrap()
            .unwrap();
        let (loaded_c, _) = hold_embeddings_with_hook(&cache, &db_c.store, &view_c, || {
            cache.release();
            Ok(())
        })
        .unwrap();
        assert_eq!(loaded_c.rows.ids.len(), 1);
        assert_eq!(cache.cached_len(), 0);
        assert_eq!(cache.cached_bytes(), 0);
    }

    #[test]
    fn layer_view_publish_skips_orphan_view_after_segment_eviction() {
        use rem_graph_store::LensMode::{Read, Write};
        let l = layered("publish-race-orphan");
        put(&mut l.open(1, Write), "a.rs", "h1", &[(1, 1), (5, 2)]);
        let dir = l.db.parent().unwrap().join(VECTORS_DIR);

        let store = l.open(1, Read);
        let view = store.chunk_view(rem_graph_embed::DIM).unwrap().unwrap();
        let served = layer_view_before_publish(&store, &view, || {
            // Simulate another repo evicting this directory from `VECTORS.segments`
            // while `LayerView::build` was running outside the mutex.
            let evicted = vectors().segments.remove(&dir);
            assert!(
                evicted.is_some(),
                "segment must be present before simulated eviction"
            );
        })
        .unwrap();

        assert_eq!(served.segment.meta().epoch, 1);
        assert!(
            !vectors().views.contains_key(&(l.db.clone(), 1)),
            "publish after segment eviction must not leave an orphan view in VECTORS.views"
        );
        assert_eq!(
            Arc::strong_count(&served.segment),
            1,
            "caller holds the only remaining Arc<Segment> after eviction"
        );
    }

    #[test]
    fn gallop_search_matches_binary_search_for_ascending_and_random_probes() {
        let ids: Vec<i64> = (0..250).map(|i| i * 3 + 1).collect();
        let mut cursor = 0usize;
        for probe in -5..760 {
            let got = gallop_search(&ids, cursor, probe);
            assert_eq!(got, ids.binary_search(&probe), "ascending probe {probe}");
            cursor = match got {
                Ok(i) => i + 1,
                Err(i) => i,
            };
        }
        // Unsorted / backward jumps and out-of-bounds `from` also match.
        for &from in &[0, 1, 50, 249, 250, 999] {
            for &probe in &[-10, 1, 2, 148, 151, 748, 800] {
                assert_eq!(
                    gallop_search(&ids, from, probe),
                    ids.binary_search(&probe),
                    "from={from} probe={probe}"
                );
            }
        }
        assert_eq!(gallop_search(&[], 0, 1), Err(0));
    }
}
