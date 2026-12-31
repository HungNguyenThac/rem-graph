//! Shared memory-mapped vector segments, LSM-style root delta masking, bounded
//! compaction, and per-layer views (design AD-2).
//!
//! Both single-layer and layered stores share one immutable base segment file
//! (`vectors/root-<epoch>-<rev16>.seg`) built by a sharing process (daemon or
//! HTTP server). Small root syncs layer their changes as an incremental delta
//! on top of the base segment without rewriting the full file until
//! [`should_compact_segment`] triggers compaction. Non-sharing processes
//! (in-process / sandboxed CLI) map an existing valid segment read-only via
//! [`read_only_layer_view`] with bounded delta memory and zero disk writes.
//!
//! Lock-ordering invariant (strictly acyclic):
//! `VIEW_FLIGHTS` → `SEGMENT_FLIGHTS` → `VECTORS`.
//! Neither `VECTORS` nor any SQLite/filesystem I/O is ever held while entering
//! or waiting on a `SingleFlight`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use rem_graph_core::index_paths::VECTORS_DIR;
use rem_graph_embed::bm25::Posting;
use rem_graph_embed::search::{Corpus, TopK, cosine_with_norm, norm};
use rem_graph_embed::segment::{self, Segment, SegmentMeta, SegmentWriter};
use rem_graph_store::{ChunkView, Store, VectorViewKey};

use super::lru::BoundedLruMap;
use super::single_flight::{FlightSlot, SingleFlight};
use super::source::{Rows, gallop_search, workers};

/// Compaction thresholds for reusing an older base segment with root delta
/// rows instead of rewriting the full segment file after every small sync.
pub(super) const COMPACT_MIN_DELTA_ROWS: usize = 256;
pub(super) const COMPACT_MAX_DELTA_ROWS: usize = 4_096;
const COMPACT_RATIO_DENOM: usize = 10;

/// Layer views a process keeps at most; one evicted is built again by its
/// layer's next query.
pub(super) const HELD_VIEWS: usize = 64;

/// Mapped base segments a process keeps at most; evicting the LRU directory
/// drops the cache's `Arc<Segment>` while any active reader's clone stays valid
/// until that query finishes.
pub(super) const HELD_SEGMENTS: usize = 64;

/// Recent failed-build cooldown entries a process tracks at most. Expired
/// entries (`>= BUILD_WAIT`) are pruned before LRU eviction.
pub(super) const HELD_REFUSED: usize = 64;

/// Distinct `(store, reason)` fallback warnings remembered to prevent log spam.
pub(super) const MAX_WARNED_ENTRIES: usize = HELD_SEGMENTS * 4;

/// Per-directory invalidation generations tracked individually before evicting
/// into the monotonic [`Vectors::floor_generation`] fail-closed watermark.
pub(super) const MAX_TRACKED_GENERATIONS: usize = 256;

/// Maximum `SingleFlight` coalescing rounds in [`layer_view_with_hooks`] and
/// [`root_segment`] before failing closed instead of looping without bound
/// under sustained concurrent build failures or eviction churn.
const MAX_CACHE_FLIGHT_ATTEMPTS: usize = 3;

/// Heavy values displaced by [`Vectors::insert_segment`] so callers always drop
/// `Arc<Segment>` (`munmap`) and `Arc<LayerView>` (`delta: Arc<Rows>`) outside
/// the global `VECTORS` mutex.
#[must_use = "drop evicted segments and views outside the VECTORS mutex"]
pub(super) struct EvictedSegment {
    _replaced: Option<Arc<Segment>>,
    _evicted: Option<Arc<Segment>>,
    _views: Vec<Arc<LayerView>>,
}

/// How long a process waits for another one building the segment it needs.
const BUILD_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

/// Whether a base segment with `base_rows` rows should be compacted once
/// `delta_rows` root rows have been added or removed since its epoch.
pub(super) fn should_compact_segment(base_rows: usize, delta_rows: usize) -> bool {
    let threshold =
        (base_rows / COMPACT_RATIO_DENOM).clamp(COMPACT_MIN_DELTA_ROWS, COMPACT_MAX_DELTA_ROWS);
    delta_rows >= threshold
}

/// Which base-segment rows died or were hard-deleted in `(seg_epoch, up_to_epoch]`,
/// computed once and shared between compaction checks and [`LayerView::build`].
enum BaseDeaths {
    /// A descendant currently pins `root` at `seg_epoch`, so zero base rows
    /// could have been hard-deleted by a sync or by `gc_dead_rows`. `rids`
    /// (from `idx_chunks_nonbase`) is exact in O(Δ).
    SoftRids(Vec<i64>),
    /// No pin at `seg_epoch` (single-layer store or post-GC): `path_alive[i]`
    /// is true iff `segment.paths()[i]` still holds its base row
    /// (`born <= seg_epoch` and live at `up_to_epoch`). Computed once with
    /// zero heap `String` allocations.
    PathAlive(Vec<bool>),
}

impl BaseDeaths {
    fn compute(
        segment: &Segment,
        up_to_epoch: i64,
        root_epoch: i64,
        view: &ChunkView<'_>,
    ) -> anyhow::Result<Self> {
        let seg_epoch = segment.meta().epoch;
        if seg_epoch >= up_to_epoch {
            return Ok(Self::SoftRids(Vec::new()));
        }
        if view.root_has_pin_at(seg_epoch)? {
            return Ok(Self::SoftRids(
                view.root_deaths_since(seg_epoch, up_to_epoch)?,
            ));
        }
        let paths = segment.paths();
        let path_to_idx: HashMap<&str, usize> = paths
            .iter()
            .enumerate()
            .map(|(i, p)| (p.as_ref(), i))
            .collect();
        let mut path_alive = vec![false; paths.len()];
        if up_to_epoch == root_epoch {
            // Covering-index walk of `u_l_chunk_files` (`died IS NULL`, zero
            // main-table seeks) minus files rewritten in `(seg_epoch, root_epoch]`
            // (`idx_chunk_files_root_born`, O(Δ_files)).
            view.visit_root_live_chunk_files(|path| {
                if let Some(&idx) = path_to_idx.get(path) {
                    path_alive[idx] = true;
                }
            })?;
            view.visit_root_born_chunk_files(seg_epoch, up_to_epoch, |path| {
                if let Some(&idx) = path_to_idx.get(path) {
                    path_alive[idx] = false;
                }
            })?;
        } else {
            view.visit_root_live_base_paths(seg_epoch, up_to_epoch, |path| {
                if let Some(&idx) = path_to_idx.get(path) {
                    path_alive[idx] = true;
                }
            })?;
        }
        Ok(Self::PathAlive(path_alive))
    }

    /// Number of base rows that were live at `seg_epoch` and have left by
    /// `up_to_epoch`.
    fn dead_base_rows(&self, segment: &Segment) -> usize {
        match self {
            Self::SoftRids(rids) => rids.len(),
            Self::PathAlive(path_alive) => segment
                .died()
                .iter()
                .zip(segment.files())
                .filter(|&(&died, &file)| died == 0 && !path_alive[file as usize])
                .count(),
        }
    }

    /// Mark every dead or hard-deleted base row hidden in a [`LayerView`] mask.
    fn apply_mask(&self, segment: &Segment, hide: &mut impl FnMut(usize)) {
        match self {
            Self::SoftRids(rids) => {
                let ids = segment.ids();
                for &rid in rids {
                    if let Ok(i) = ids.binary_search(&rid) {
                        hide(i);
                    }
                }
            }
            Self::PathAlive(path_alive) => {
                for (i, &file) in segment.files().iter().enumerate() {
                    if !path_alive[file as usize] {
                        hide(i);
                    }
                }
            }
        }
    }
}

/// One layer's chunks over the root's shared segment (design AD-2, 3.5): the
/// segment's rows less a mask, plus any root delta rows born in
/// `(seg_epoch, root_pin]` and the rows the other layers of its chain wrote.
/// Valid while its [`VectorViewKey`] is the layer's; never used for another
/// layer.
pub(super) struct LayerView {
    pub(super) key: VectorViewKey,
    /// Root epoch at which `segment` was last verified as below compaction
    /// threshold for this view's store.
    checked_root_epoch: i64,
    pub(super) segment: Arc<Segment>,
    /// Bit `i` set: the layer does not see segment row `i`.
    mask: Vec<u64>,
    /// Rows not served from `segment`: root delta rows in `(seg_epoch, root_pin]`
    /// merged with the non-root chain's rows, strictly ascending by `rid`.
    pub(super) delta: Arc<Rows>,
}

impl LayerView {
    /// The view of the layer `key` names over `segment`, which must satisfy
    /// `oldest_pin <= key.root_pin` and `seg_epoch <= root_epoch`.
    ///
    /// When `seg_epoch < key.root_pin`, rows that died or were hard-deleted in
    /// `(seg_epoch, key.root_pin]` are masked out (reusing `precomputed_deaths`
    /// when `key.root_pin == checked_root_epoch`) and root rows born in
    /// `(seg_epoch, key.root_pin]` are merged with `layer_rows` into `delta`.
    ///
    /// `delta` may be reused from an earlier view under the same key only when
    /// both the earlier and new segments have `seg_epoch >= key.root_pin` (so
    /// `delta` holds only the chain's non-root rows).
    fn build(
        key: VectorViewKey,
        checked_root_epoch: i64,
        segment: Arc<Segment>,
        view: &ChunkView<'_>,
        delta: Option<Arc<Rows>>,
        precomputed_deaths: Option<&BaseDeaths>,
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
        let seg_epoch = segment.meta().epoch;
        for (i, (born, died)) in segment.born().iter().zip(segment.died()).enumerate() {
            if i64::from(*born) > pin || (*died != 0 && i64::from(*died) <= pin) {
                hide(i);
            }
        }
        if seg_epoch < pin {
            match precomputed_deaths {
                Some(deaths) => deaths.apply_mask(&segment, &mut hide),
                None => {
                    let deaths = BaseDeaths::compute(&segment, pin, checked_root_epoch, view)?;
                    deaths.apply_mask(&segment, &mut hide);
                }
            }
        }
        let delta = match delta {
            Some(delta) => delta,
            None => build_delta_rows(
                seg_epoch < pin,
                key.layer != rem_graph_core::index_paths::ROOT_LAYER,
                seg_epoch,
                pin,
                view,
            )?,
        };
        Ok(Self {
            key,
            checked_root_epoch,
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
    /// delta rows, merged by id.
    pub(super) fn scan(
        &self,
        view: &ChunkView<'_>,
        query_vec: &[f32],
    ) -> (Vec<(i64, f64)>, Corpus) {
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

    /// Bounded top-`max_k` equivalent of [`Self::scan`]: each thread streams
    /// cosine scores into a local [`TopK`] heap (preserving all ties at the
    /// `max_k`-th score), avoiding multi-megabyte full-corpus score vectors and
    /// `merge_by_id` on 200k+ chunks.
    pub(super) fn scan_top(
        &self,
        view: &ChunkView<'_>,
        query_vec: &[f32],
        max_k: usize,
    ) -> (Vec<(i64, f64)>, Corpus) {
        let seg = &*self.segment;
        let has_stale = view.has_stale();
        let fresh: Vec<bool> = if has_stale {
            seg.paths()
                .iter()
                .map(|path| !view.is_stale(path))
                .collect()
        } else {
            Vec::new()
        };
        let width_ok = query_vec.len() == rem_graph_embed::DIM;
        let qn = norm(query_vec);
        let (ids, files, tokens) = (seg.ids(), seg.files(), seg.tokens());
        let share = ids.len().div_ceil(workers()).max(1);
        let bands: Vec<(Vec<(i64, f64)>, Corpus)> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..ids.len())
                .step_by(share)
                .map(|from| {
                    let fresh = &fresh;
                    scope.spawn(move || {
                        let mut top = TopK::new(max_k);
                        let mut corpus = Corpus::default();
                        for i in from..(from + share).min(ids.len()) {
                            if self.hidden(i) || (has_stale && !fresh[files[i] as usize]) {
                                continue;
                            }
                            corpus.docs += 1;
                            corpus.total_len += u64::from(tokens[i]);
                            if width_ok
                                && max_k > 0
                                && let Some((vec, vn)) = seg.embedding(i)
                            {
                                top.push(ids[i], cosine_with_norm(query_vec, qn, vec, vn));
                            }
                        }
                        (top.into_vec(), corpus)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("a scan band panicked"))
                .collect()
        });
        let (delta, delta_corpus) = self.delta.scan_top(view, query_vec, max_k);
        let mut corpus = delta_corpus;
        let mut merged = TopK::new(max_k);
        for (dense, part) in bands {
            merged.merge_from(dense);
            corpus.docs += part.docs;
            corpus.total_len += part.total_len;
        }
        merged.merge_from(delta);
        (merged.into_vec(), corpus)
    }

    /// What [`ChunkView::postings`] gives for the layer: of a term's
    /// `(id, tf)`, the chunks the layer sees in fresh files. An id of
    /// neither the segment's visible rows nor the delta is another layer's
    /// chunk.
    pub(super) fn postings(&self, view: &ChunkView<'_>, rows: Vec<(i64, u32)>) -> Vec<Posting> {
        let seg = &*self.segment;
        let seg_ids = seg.ids();
        let seg_files = seg.files();
        let seg_tokens = seg.tokens();
        let has_stale = view.has_stale();
        let fresh: Vec<bool> = if has_stale {
            seg.paths()
                .iter()
                .map(|path| !view.is_stale(path))
                .collect()
        } else {
            Vec::new()
        };
        let mut out = Vec::with_capacity(rows.len());
        let mut cursor = 0usize;
        for (id, tf) in rows {
            match gallop_search(seg_ids, cursor, id) {
                Ok(i) => {
                    cursor = i + 1;
                    if !self.hidden(i) && (!has_stale || fresh[seg_files[i] as usize]) {
                        out.push((id, tf, seg_tokens[i]));
                    }
                }
                Err(next) => {
                    cursor = next;
                    if let Some(posting) = self.delta.posting(view, id, tf) {
                        out.push(posting);
                    }
                }
            }
        }
        out
    }
}

/// Build the ascending-`rid` delta [`Rows`] for a layer view. Streams directly
/// into `Rows` with zero intermediate buffering whenever only one source (root
/// delta OR child rows) is present — the common case for both single-layer
/// stores and child layers over a current base segment.
fn build_delta_rows(
    has_root_delta: bool,
    has_child_rows: bool,
    seg_epoch: i64,
    pin: i64,
    view: &ChunkView<'_>,
) -> anyhow::Result<Arc<Rows>> {
    let mut merged = Rows::default();
    let mut file_of = HashMap::new();
    match (has_root_delta, has_child_rows) {
        (false, false) => {}
        (true, false) => {
            view.root_delta_since(seg_epoch, pin, |id, path, token_count, bytes| {
                merged.push(&mut file_of, id, path, token_count, bytes);
            })?;
        }
        (false, true) => {
            view.layer_rows(|id, path, token_count, bytes| {
                merged.push(&mut file_of, id, path, token_count, bytes);
            })?;
        }
        (true, true) => {
            let mut root_delta_rows: Vec<(i64, String, u32, Vec<u8>)> = Vec::new();
            view.root_delta_since(seg_epoch, pin, |id, path, token_count, bytes| {
                root_delta_rows.push((id, path.to_string(), token_count, bytes.to_vec()));
            })?;
            let mut child_rows: Vec<(i64, String, u32, Vec<u8>)> = Vec::new();
            view.layer_rows(|id, path, token_count, bytes| {
                child_rows.push((id, path.to_string(), token_count, bytes.to_vec()));
            })?;
            let (mut r_iter, mut c_iter) = (
                root_delta_rows.into_iter().peekable(),
                child_rows.into_iter().peekable(),
            );
            loop {
                let next = match (r_iter.peek(), c_iter.peek()) {
                    (Some(r), Some(c)) => match r.0.cmp(&c.0) {
                        std::cmp::Ordering::Less => r_iter.next(),
                        std::cmp::Ordering::Greater => c_iter.next(),
                        std::cmp::Ordering::Equal => {
                            let _ = c_iter.next();
                            r_iter.next()
                        }
                    },
                    (Some(_), None) => r_iter.next(),
                    (None, Some(_)) => c_iter.next(),
                    (None, None) => break,
                };
                let Some((id, path, token_count, bytes)) = next else {
                    break;
                };
                merged.push(&mut file_of, id, &path, token_count, &bytes);
            }
        }
    }
    Ok(Arc::new(merged))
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

/// This process's bounded exact-LRU segments, cached layer views, failed build
/// throttles, warning deduplication, and invalidation fences.
/// A failed build is retried after a short cooldown; an existing valid file is
/// always opened first, so a peer can repair the store without restarting us.
pub(super) struct Vectors {
    /// By vectors directory, bounded exact-LRU (`HELD_SEGMENTS`).
    pub(super) segments: BoundedLruMap<PathBuf, Arc<Segment>>,
    /// By `(database, layer)`, bounded exact-LRU (`HELD_VIEWS`).
    pub(super) views: BoundedLruMap<(PathBuf, i64), Arc<LayerView>>,
    /// Last failed build per store. Throttle builds, never opening a peer's file.
    pub(super) refused: BoundedLruMap<PathBuf, (PathBuf, std::time::Instant, Fallback)>,
    /// `(store, reason)` pairs already logged, so a fallback warns once.
    warned: BoundedLruMap<(PathBuf, String), ()>,
    /// Invalidations published while requests build outside the mutex.
    /// Requests may finish with local `Arc`s, but cannot repopulate the cache.
    generations: BoundedLruMap<PathBuf, u64>,
    /// Monotonic fail-closed watermark absorbing the max of any evicted
    /// `generations` entry so snapshot fences never weaken back to `0`.
    floor_generation: u64,
    /// Bumped by [`release_held_views`] so an in-flight view build started
    /// before memory-pressure release still serves its caller without
    /// repopulating `views`.
    views_generation: u64,
    #[cfg(test)]
    store_views_generations: HashMap<PathBuf, u64>,
}

impl Default for Vectors {
    fn default() -> Self {
        Self::new()
    }
}

static VECTORS: LazyLock<Mutex<Vectors>> = LazyLock::new(Mutex::default);
/// Coalesces concurrent [`layer_view`] rebuilds for the same `(db_path, layer)`.
static VIEW_FLIGHTS: LazyLock<SingleFlight<(PathBuf, i64)>> = LazyLock::new(SingleFlight::new);
/// Coalesces concurrent [`root_segment`] open/compaction/build work per `vectors/` dir.
static SEGMENT_FLIGHTS: LazyLock<SingleFlight<PathBuf>> = LazyLock::new(SingleFlight::new);

pub(super) fn vectors() -> MutexGuard<'static, Vectors> {
    VECTORS.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Vectors {
    fn new() -> Self {
        Self {
            segments: BoundedLruMap::new(HELD_SEGMENTS),
            views: BoundedLruMap::new(HELD_VIEWS),
            refused: BoundedLruMap::new(HELD_REFUSED),
            warned: BoundedLruMap::new(MAX_WARNED_ENTRIES),
            generations: BoundedLruMap::new(MAX_TRACKED_GENERATIONS),
            floor_generation: 0,
            views_generation: 0,
            #[cfg(test)]
            store_views_generations: HashMap::new(),
        }
    }

    fn generation(&self, dir: &Path) -> u64 {
        self.generations
            .peek(dir)
            .copied()
            .unwrap_or(self.floor_generation)
    }

    #[cfg(test)]
    fn explicit_generation(&self, dir: &Path) -> u64 {
        self.generations.peek(dir).copied().unwrap_or(0)
    }

    fn check_snapshot(&self, dir: &Path, snapshot_generation: u64) -> Result<u64, Fallback> {
        let generation = self.generation(dir);
        if snapshot_generation < generation {
            Err(Fallback::OlderSnapshot)
        } else {
            Ok(generation)
        }
    }

    #[cfg(test)]
    fn record_generation(&mut self, dir: PathBuf, fence: u64) {
        let effective = fence.max(self.generation(&dir));
        if let Some((_, evicted_gen)) = self.generations.insert(dir, effective).evicted {
            self.floor_generation = self.floor_generation.max(evicted_gen);
        }
    }

    #[cfg(test)]
    fn invalidate_dir(
        &mut self,
        dir: &Path,
        db: &Path,
        snapshot_generation: u64,
        next_fence: impl FnOnce() -> u64,
    ) -> EvictedSegment {
        // Only skip when THIS directory has an explicit newer invalidation
        // fence. Never skip based on global `floor_generation`, which may have
        // been advanced by unrelated directories while `dir` still has stale
        // cached segments/views.
        if snapshot_generation < self.explicit_generation(dir) {
            return EvictedSegment {
                _replaced: None,
                _evicted: None,
                _views: Vec::new(),
            };
        }
        let fence = next_fence();
        self.record_generation(dir.to_path_buf(), fence);
        let views = self
            .views
            .retain_collect(|(path, _), _| path != db)
            .into_iter()
            .map(|(_, view)| view)
            .collect();
        let evicted = self.segments.remove(dir);
        self.refused.remove(dir);
        EvictedSegment {
            _replaced: None,
            _evicted: evicted,
            _views: views,
        }
    }

    fn insert_segment(&mut self, dir: PathBuf, segment: Arc<Segment>) -> EvictedSegment {
        let res = self.segments.insert(dir, segment);
        let (evicted, views) = if let Some((evicted_dir, evicted_seg)) = res.evicted {
            self.refused.remove(&evicted_dir);
            self.warned
                .retain(|(db, _), _| !db_belongs_to_vectors_dir(db, &evicted_dir));
            let views = self
                .views
                .retain_collect(|(db, _), _| !db_belongs_to_vectors_dir(db, &evicted_dir))
                .into_iter()
                .map(|(_, view)| view)
                .collect();
            (Some(evicted_seg), views)
        } else {
            (None, Vec::new())
        };
        EvictedSegment {
            _replaced: res.replaced,
            _evicted: evicted,
            _views: views,
        }
    }

    fn record_refused(
        &mut self,
        dir: PathBuf,
        path: PathBuf,
        now: std::time::Instant,
        reason: Fallback,
    ) {
        if !self.refused.contains_key(&dir) && self.refused.len() >= self.refused.max_entries() {
            self.refused
                .retain(|_, (_, since, _)| now.saturating_duration_since(*since) < BUILD_WAIT);
        }
        let _ = self.refused.insert(dir, (path, now, reason));
    }

    fn check_refused(
        &mut self,
        dir: &Path,
        path: &Path,
        now: std::time::Instant,
    ) -> Option<Fallback> {
        let expired = match self.refused.peek(dir) {
            Some((_, since, _)) => now.saturating_duration_since(*since) >= BUILD_WAIT,
            None => return None,
        };
        if expired {
            self.refused.remove(dir);
            return None;
        }
        self.refused
            .get_if(dir, |(failed, _, _)| failed == path)
            .map(|(_, _, reason)| reason.clone())
    }

    /// Record `(db, reason)` as warned, returning `true` if this is the first
    /// time (caller should log) and `false` if already warned (promotes LRU).
    pub(super) fn record_warned(&mut self, db: PathBuf, reason: String) -> bool {
        let key = (db, reason);
        if self.warned.touch(&key) {
            return false;
        }
        let _ = self.warned.insert(key, ());
        true
    }

    fn views_fence(&self, db: &Path) -> (u64, u64) {
        #[cfg(test)]
        let store_gen = self
            .store_views_generations
            .get(db)
            .copied()
            .unwrap_or_default();
        #[cfg(not(test))]
        let store_gen = {
            let _ = db;
            0
        };
        (self.views_generation, store_gen)
    }
}

/// Drop all cached per-layer views under memory pressure while keeping shared
/// mmap segments, and bump the views generation fence so in-flight view builds
/// do not repopulate `views`.
pub(super) fn release_held_views() {
    let evicted = {
        let mut held = vectors();
        held.views_generation = held.views_generation.wrapping_add(1);
        held.views.drain_values()
    };
    drop(evicted);
}

#[cfg(test)]
pub(super) fn release_held_views_for_store(db: &Path) {
    let evicted = {
        let mut held = vectors();
        let entry = held
            .store_views_generations
            .entry(db.to_path_buf())
            .or_default();
        *entry = entry.wrapping_add(1);
        held.views.retain_collect(|(path, _), _| path != db)
    };
    drop(evicted);
}

fn db_belongs_to_vectors_dir(db: &Path, dir: &Path) -> bool {
    dir.file_name() == Some(std::ffi::OsStr::new(VECTORS_DIR))
        && db.parent().unwrap_or(Path::new(".")) == dir.parent().unwrap_or(Path::new("."))
}

fn vectors_dir_for_db(db: &Path) -> PathBuf {
    db.parent().unwrap_or(Path::new(".")).join(VECTORS_DIR)
}

/// Where a store keeps its vector segments: `vectors/` next to the database,
/// under the store's index root (invariant 5).
pub(crate) fn vectors_dir(store: &Store) -> PathBuf {
    vectors_dir_for_db(store.path())
}

/// Why a store's query does not use the shared segment: the reasons
/// `status --json` reports as `vectorFallbackReason`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fallback {
    OlderSnapshot,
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
            Fallback::NoBuildStamp => f.write_str("no-build-stamp"),
            Fallback::BuildFailed => f.write_str("build-failed"),
            Fallback::BuildTimeout => f.write_str("build-timeout"),
            Fallback::Invalid(step) => write!(f, "invalid:{step}"),
        }
    }
}

/// Strictly read-only path for non-sharing processes (e.g. CLI in-process /
/// sandboxed execution): peeks the newest matching `.seg` header first, checks
/// that the pending root delta stays within `max_delta_rows` BEFORE paying the
/// full SHA-256 verification cost of [`Segment::open`], then maps read-only
/// without creating directories, lockfiles, segments, or mutating static
/// caches (`VECTORS` / `HELD_EMBEDDINGS`). Fails closed to `None` on any
/// missing, overly stale, or corrupt segment.
pub(super) fn read_only_layer_view(store: &Store, view: &ChunkView<'_>) -> Option<Arc<LayerView>> {
    read_only_layer_view_with_cap(store, view, COMPACT_MAX_DELTA_ROWS)
}

fn read_only_layer_view_with_cap(
    store: &Store,
    view: &ChunkView<'_>,
    max_delta_rows: usize,
) -> Option<Arc<LayerView>> {
    let root = store.root_vectors().ok()?;
    let built = root.built?;
    let key = store.vector_view_key().ok()?;
    let dir = vectors_dir(store);
    let dim = rem_graph_embed::DIM as u32;
    let candidates = segment::list_candidates(&dir, dim, root.epoch, built).ok()?;
    let mut chosen = None;
    for (epoch, path) in candidates {
        match Segment::peek(&path, dim, epoch, built) {
            Ok((oldest_pin, _)) if oldest_pin <= key.root_pin => {
                chosen = Some((epoch, path));
                break;
            }
            Ok(_) => continue,
            Err(invalid) => {
                // Fail closed: never silently fall back to an older segment
                // behind a corrupt newer candidate.
                tracing::warn!(
                    path = %path.display(),
                    step = invalid.step(),
                    "semantic search: read-only CLI refusing corrupt vector segment"
                );
                return None;
            }
        }
    }
    let (epoch, path) = chosen?;
    // Bound CLI delta heap BEFORE paying full Segment::open SHA-256 I/O:
    // if too many root rows were born since `epoch`, streaming `Held::None`
    // uses O(1) vector RAM and avoids verifying a stale segment.
    if epoch < key.root_pin && view.root_born_count(epoch, key.root_pin).ok()? >= max_delta_rows {
        tracing::debug!(
            seg_epoch = epoch,
            root_pin = key.root_pin,
            cap = max_delta_rows,
            "semantic search: read-only CLI skipping stale segment above delta cap"
        );
        return None;
    }
    let segment = Segment::open(&path, dim, epoch, built)
        .inspect_err(|invalid| {
            tracing::warn!(
                path = %path.display(),
                step = invalid.step(),
                "semantic search: read-only CLI refusing segment failing integrity check"
            );
        })
        .ok()?;
    if segment.meta().oldest_pin > key.root_pin {
        return None;
    }
    LayerView::build(key, root.epoch, Arc::new(segment), view, None, None)
        .ok()
        .map(Arc::new)
}

/// The view of `store`'s layer over the root's shared segment, from this
/// process's views when its key still holds, else built now under keyed
/// single-flight coordination (the segment too, when missing or above
/// compaction threshold).
pub(super) fn layer_view(store: &Store, view: &ChunkView<'_>) -> Result<Arc<LayerView>, Fallback> {
    layer_view_with_hooks(store, view, || {}, || {})
}

#[cfg(test)]
pub(super) fn layer_view_before_publish(
    store: &Store,
    view: &ChunkView<'_>,
    before_publish: impl FnOnce(),
) -> Result<Arc<LayerView>, Fallback> {
    layer_view_with_hooks(store, view, before_publish, || {})
}

fn layer_view_with_hooks(
    store: &Store,
    view: &ChunkView<'_>,
    before_publish: impl FnOnce(),
    on_segment_build: impl Fn(),
) -> Result<Arc<LayerView>, Fallback> {
    let failed = |error: &dyn std::fmt::Display| {
        tracing::warn!(%error, "semantic search: cannot read the layer's vector state");
        Fallback::BuildFailed
    };
    let dir = vectors_dir(store);
    let root = store.root_vectors().map_err(|e| failed(&e))?;
    let key = store.vector_view_key().map_err(|e| failed(&e))?;
    let at = (store.path().to_path_buf(), key.layer);
    let mut before_publish = Some(before_publish);

    for _ in 0..MAX_CACHE_FLIGHT_ATTEMPTS {
        // Fast path: single lock acquisition checks snapshot fence, O(1) view
        // hit, and promotes both view and segment recency together so hot repos
        // never have their segment evicted while serving view hits.
        {
            let mut held = vectors();
            let _ = held.check_snapshot(&dir, store.snapshot_generation())?;
            let Vectors {
                segments,
                views,
                generations,
                ..
            } = &mut *held;
            let mapped = segments.peek(&dir);
            if let Some(layer) = views
                .get_if(&at, |layer| {
                    layer.key == key
                        && layer.checked_root_epoch == root.epoch
                        && mapped.is_some_and(|seg| Arc::ptr_eq(seg, &layer.segment))
                })
                .map(Arc::clone)
            {
                segments.touch(&dir);
                generations.touch(&dir);
                return Ok(layer);
            }
        }

        // Coalesce concurrent rebuilds for the same `(db, layer)` so warm
        // parallel queries never run duplicate compaction/mask/delta work.
        let view_flight = match VIEW_FLIGHTS.enter_or_wait(at.clone()) {
            FlightSlot::Shared(()) | FlightSlot::Aborted => continue,
            FlightSlot::Leader(guard) => guard,
        };

        // Re-check cache after claiming leadership in case a previous leader
        // just published a fresh view for this exact `(key, root.epoch)`.
        let hit_or_state = {
            let mut held = vectors();
            let generation = held.check_snapshot(&dir, store.snapshot_generation())?;
            let views_gen = held.views_fence(store.path());
            let Vectors {
                segments,
                views,
                generations,
                ..
            } = &mut *held;
            let mapped = segments.peek(&dir);
            if let Some(layer) = views
                .get_if(&at, |layer| {
                    layer.key == key
                        && layer.checked_root_epoch == root.epoch
                        && mapped.is_some_and(|seg| Arc::ptr_eq(seg, &layer.segment))
                })
                .map(Arc::clone)
            {
                segments.touch(&dir);
                generations.touch(&dir);
                Ok(layer)
            } else {
                let cached = views
                    .peek(&at)
                    .filter(|layer| layer.key == key)
                    .map(Arc::clone);
                Err((generation, views_gen, cached))
            }
        };
        let (generation, views_gen, cached) = match hit_or_state {
            Ok(layer) => {
                view_flight.complete(());
                return Ok(layer);
            }
            Err(state) => state,
        };

        // Past here the view is missing, stale, or root has moved since the
        // last compaction check. A cached one that cannot move (the current
        // segment is not available) still reads exactly its lens: keep it
        // rather than fall back.
        let keep_cached = |fallback: Fallback| match &cached {
            Some(layer) => {
                let mut held = vectors();
                if held.views.peek(&at).is_some_and(|v| Arc::ptr_eq(v, layer)) {
                    held.views.touch(&at);
                    held.segments.touch(&dir);
                }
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
        let (segment, root_deaths) = match root_segment(
            &dir,
            generation,
            view,
            meta,
            key.root_pin,
            &on_segment_build,
        ) {
            Ok(res) => res,
            Err(fallback) => return keep_cached(fallback),
        };
        let made = segment.meta();
        if made.oldest_pin > key.root_pin || made.epoch > root.epoch {
            return keep_cached(Fallback::Invalid("pin"));
        }
        let started = std::time::Instant::now();
        let moved = cached.is_some();
        let layer = if let Some(prev) = cached
            .as_ref()
            .filter(|prev| Arc::ptr_eq(&prev.segment, &segment))
        {
            Arc::new(LayerView {
                key: prev.key.clone(),
                checked_root_epoch: root.epoch,
                segment: Arc::clone(&prev.segment),
                mask: prev.mask.clone(),
                delta: Arc::clone(&prev.delta),
            })
        } else {
            let reuse_delta = cached
                .as_ref()
                .filter(|prev| {
                    prev.segment.meta().epoch >= key.root_pin && made.epoch >= key.root_pin
                })
                .map(|prev| Arc::clone(&prev.delta));
            // Reuse `BaseDeaths` computed by `root_segment` when this view
            // reads root at `root.epoch` (all single-layer & root queries),
            // eliminating a second pass over `l_chunk_files` / `idx_chunks_nonbase`.
            let precomputed = (key.root_pin == root.epoch)
                .then_some(root_deaths.as_ref())
                .flatten();
            Arc::new(
                LayerView::build(key, root.epoch, segment, view, reuse_delta, precomputed)
                    .map_err(|e| failed(&e))?,
            )
        };
        tracing::debug!(
            layer = at.1,
            moved,
            seg_epoch = made.epoch,
            delta = layer.delta.ids.len(),
            ms = started.elapsed().as_millis() as u64,
            "semantic search: built a layer's view over the shared vector segment"
        );
        if let Some(hook) = before_publish.take() {
            hook();
        }
        let displaced = {
            let mut held = vectors();
            // Enforce both invalidation fences AND `views ⊆ segments` so an
            // in-flight view build whose segment was evicted or superseded
            // outside the mutex never pins an untracked mmap in `views`.
            if held.generation(&dir) != generation
                || held.views_fence(store.path()) != views_gen
                || !held
                    .segments
                    .peek(&dir)
                    .is_some_and(|seg| Arc::ptr_eq(seg, &layer.segment))
            {
                return Ok(layer);
            }
            let displaced = held.views.insert(at, Arc::clone(&layer));
            held.segments.touch(&dir);
            displaced
        };
        drop(displaced);
        view_flight.complete(());
        return Ok(layer);
    }

    // Final fast-path check after exhausting bounded flight coalescing rounds;
    // fail closed to `BuildFailed` so `held_for_in` falls back cleanly to heap.
    let mut held = vectors();
    let _ = held.check_snapshot(&dir, store.snapshot_generation())?;
    let Vectors {
        segments,
        views,
        generations,
        ..
    } = &mut *held;
    let mapped = segments.peek(&dir);
    if let Some(layer) = views
        .get_if(&at, |layer| {
            layer.key == key
                && layer.checked_root_epoch == root.epoch
                && mapped.is_some_and(|seg| Arc::ptr_eq(seg, &layer.segment))
        })
        .map(Arc::clone)
    {
        segments.touch(&dir);
        generations.touch(&dir);
        return Ok(layer);
    }
    Err(Fallback::BuildFailed)
}

/// Open the highest-epoch valid segment already present on disk in `dir` that
/// matches `(dim, built)` with `min_epoch <= epoch <= max_epoch` and
/// `oldest_pin <= root_pin`, verified fail-closed by [`Segment::open`].
/// Performs zero disk writes and creates no directory or lockfile.
///
/// Fails closed immediately (with a `tracing::warn!`) if the newest matching
/// candidate fails an integrity check rather than silently serving an older
/// epoch segment behind a corrupted one; only skips candidates whose
/// `oldest_pin > root_pin`.
fn open_existing_segment(
    dir: &Path,
    dim: u32,
    min_epoch: i64,
    max_epoch: i64,
    built: i64,
    root_pin: i64,
) -> Result<Option<Segment>, Fallback> {
    let candidates = segment::list_candidates(dir, dim, max_epoch, built)
        .map_err(|_| Fallback::Invalid("io"))?;
    let mut pin_err = false;
    for (epoch, path) in candidates {
        if epoch < min_epoch {
            break;
        }
        match Segment::open(&path, dim, epoch, built) {
            Ok(seg) if seg.meta().oldest_pin <= root_pin => return Ok(Some(seg)),
            Ok(_) => pin_err = true,
            Err(invalid) => {
                tracing::warn!(
                    path = %path.display(),
                    step = invalid.step(),
                    "semantic search: vector segment candidate failed integrity check"
                );
                return Err(Fallback::Invalid(invalid.step()));
            }
        }
    }
    if pin_err {
        Err(Fallback::Invalid("pin"))
    } else {
        Ok(None)
    }
}

/// Evaluate whether `seg` can be reused at `root_epoch` without compaction,
/// returning `(below_compaction, Option<BaseDeaths>)` in a single pass.
fn evaluate_segment_reuse(
    seg: &Segment,
    root_epoch: i64,
    view: &ChunkView<'_>,
) -> Result<(bool, Option<BaseDeaths>), Fallback> {
    let seg_epoch = seg.meta().epoch;
    if seg_epoch == root_epoch {
        return Ok((true, None));
    }
    let born = view
        .root_born_count(seg_epoch, root_epoch)
        .map_err(|error| {
            tracing::warn!(%error, "semantic search: cannot count root segment delta");
            Fallback::BuildFailed
        })?;
    let deaths = BaseDeaths::compute(seg, root_epoch, root_epoch, view).map_err(|error| {
        tracing::warn!(%error, "semantic search: cannot compute root segment base deaths");
        Fallback::BuildFailed
    })?;
    let delta_rows = born + deaths.dead_base_rows(seg);
    Ok((
        !should_compact_segment(seg.ids().len(), delta_rows),
        Some(deaths),
    ))
}

/// The root's segment for `meta`: the one this process already maps (if still
/// below the compaction threshold), a *newer* valid file already on disk in
/// `dir` (below the compaction threshold), or one built/compacted now at
/// `meta.epoch` under `SEGMENT_FLIGHTS` + the cross-process `build.lock`
/// (design 3.3). After a build, every other segment and leftover temporary
/// file goes (3.4).
fn root_segment(
    dir: &Path,
    generation: u64,
    view: &ChunkView<'_>,
    meta: SegmentMeta,
    root_pin: i64,
    on_segment_build: &dyn Fn(),
) -> Result<(Arc<Segment>, Option<BaseDeaths>), Fallback> {
    let valid_for_pin = |seg: &Segment| {
        let m = seg.meta();
        m.dim == meta.dim
            && m.built == meta.built
            && m.epoch <= meta.epoch
            && m.oldest_pin <= root_pin
    };

    // Fast path: already mapped at the exact current root epoch (zero I/O,
    // zero SingleFlight contention).
    {
        let mut held = vectors();
        if let Some(seg) = held
            .segments
            .get_if(dir, |s| valid_for_pin(s) && s.meta().epoch == meta.epoch)
            .map(Arc::clone)
        {
            return Ok((seg, None));
        }
    }

    // Coalesce concurrent compaction/open/build across layers of the same
    // store so only one leader verifies or builds the segment file at a time.
    for _ in 0..MAX_CACHE_FLIGHT_ATTEMPTS {
        let seg_flight = match SEGMENT_FLIGHTS.enter_or_wait(dir.to_path_buf()) {
            FlightSlot::Shared(()) | FlightSlot::Aborted => {
                let mut held = vectors();
                if let Some(seg) = held
                    .segments
                    .get_if(dir, |s| valid_for_pin(s) && s.meta().epoch == meta.epoch)
                    .map(Arc::clone)
                {
                    return Ok((seg, None));
                }
                continue;
            }
            FlightSlot::Leader(guard) => guard,
        };

        let mut fallback_existing: Option<(Arc<Segment>, Option<BaseDeaths>)> = None;
        let mut min_disk_epoch = 1;
        let cached = {
            let mut held = vectors();
            held.segments.get(dir).map(Arc::clone)
        };
        if let Some(seg) = cached.filter(|s| valid_for_pin(s)) {
            let (reusable, deaths) = evaluate_segment_reuse(&seg, meta.epoch, view)?;
            if reusable {
                seg_flight.complete(());
                return Ok((seg, deaths));
            }
            // Never re-open / re-SHA256 the exact segment we already hold in
            // memory; only check disk for a *newer* epoch built by a peer.
            min_disk_epoch = seg.meta().epoch.saturating_add(1);
            fallback_existing = Some((seg, deaths));
        }

        let mut disk_invalid: Option<Fallback> = None;
        match open_existing_segment(
            dir,
            meta.dim,
            min_disk_epoch,
            meta.epoch,
            meta.built,
            root_pin,
        ) {
            Ok(Some(seg)) => {
                let seg = Arc::new(seg);
                let (reusable, deaths) = evaluate_segment_reuse(&seg, meta.epoch, view)?;
                if reusable {
                    let evicted = {
                        let mut held = vectors();
                        if held.generation(dir) == generation {
                            held.refused.remove(dir);
                            Some(held.insert_segment(dir.to_owned(), Arc::clone(&seg)))
                        } else {
                            None
                        }
                    };
                    drop(evicted);
                    seg_flight.complete(());
                    return Ok((seg, deaths));
                }
                fallback_existing = Some((seg, deaths));
            }
            Ok(None) => {}
            Err(invalid) => {
                // Keep the integrity failure reason so if repairing via
                // `build_segment` also fails (e.g. read-only `vectors/`), we
                // report the true `invalid:<step>` cause instead of
                // `build-failed`.
                disk_invalid = Some(invalid);
            }
        }

        let path = dir.join(meta.file_name());
        let open = || Segment::open(&path, meta.dim, meta.epoch, meta.built);
        let segment = match build_segment(dir, generation, view, meta, &open, on_segment_build) {
            Ok(segment) => Arc::new(segment),
            Err(Fallback::OlderSnapshot) => return Err(Fallback::OlderSnapshot),
            Err(err) => {
                if let Some((existing, deaths)) = fallback_existing {
                    let evicted = {
                        let mut held = vectors();
                        if held.generation(dir) == generation {
                            Some(held.insert_segment(dir.to_owned(), Arc::clone(&existing)))
                        } else {
                            None
                        }
                    };
                    drop(evicted);
                    seg_flight.complete(());
                    return Ok((existing, deaths));
                }
                return Err(disk_invalid.unwrap_or(err));
            }
        };
        let evicted = {
            let mut held = vectors();
            if held.generation(dir) != generation {
                drop(held);
                seg_flight.complete(());
                return Ok((segment, None));
            }
            held.refused.remove(dir);
            held.insert_segment(dir.to_owned(), Arc::clone(&segment))
        };
        drop(evicted);
        seg_flight.complete(());
        return Ok((segment, None));
    }

    // Bounded coalescing rounds exhausted without claiming leadership; check
    // once whether a valid cached segment is reusable before failing closed.
    let cached = {
        let mut held = vectors();
        held.segments.get(dir).map(Arc::clone)
    };
    if let Some(seg) = cached.filter(|s| valid_for_pin(s)) {
        let (reusable, deaths) = evaluate_segment_reuse(&seg, meta.epoch, view)?;
        if reusable {
            return Ok((seg, deaths));
        }
    }
    Err(Fallback::BuildFailed)
}

fn refuse(dir: &Path, meta: &SegmentMeta, reason: &Fallback) {
    vectors().record_refused(
        dir.to_owned(),
        dir.join(meta.file_name()),
        std::time::Instant::now(),
        reason.clone(),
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
    on_segment_build: &dyn Fn(),
) -> Result<Segment, Fallback> {
    let build_failed = |error: &dyn std::fmt::Display| {
        tracing::warn!(%error, dir = %dir.display(), "semantic search: cannot build the shared vector segment");
        refuse(dir, &meta, &Fallback::BuildFailed);
        Fallback::BuildFailed
    };
    let target_path = dir.join(meta.file_name());
    if let Some(reason) = vectors().check_refused(dir, &target_path, std::time::Instant::now()) {
        return Err(reason);
    }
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
    if let Some(reason) = vectors().check_refused(dir, &target_path, std::time::Instant::now()) {
        return Err(reason);
    }
    on_segment_build();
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

#[cfg(test)]
pub(super) fn invalidate_store_vectors(store: &Store) {
    let dir = vectors_dir(store);
    let evicted = {
        let mut held = vectors();
        held.invalidate_dir(
            &dir,
            store.path(),
            store.snapshot_generation(),
            Store::advance_snapshot_generation,
        )
    };
    drop(evicted);
}

/// What `status --json` reports of how a server or read-only CLI reads a
/// store's chunk vectors (design 5).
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

/// Minimal store metadata needed to inspect vector segment files on disk after
/// releasing the shared index lease.
pub enum VectorStatusInput {
    Disabled,
    NoBuildStamp,
    Ready {
        dir: PathBuf,
        epoch: i64,
        built: i64,
        pin: i64,
    },
}

impl VectorStatusInput {
    /// Read only the store metadata required by [`vector_status_from_input`]
    /// (zero vector-directory or segment-file I/O).
    pub fn read(store: &Store, semantic_on: bool) -> anyhow::Result<Self> {
        if !semantic_on {
            return Ok(Self::Disabled);
        }
        let root = store.root_vectors()?;
        let Some(built) = root.built else {
            return Ok(Self::NoBuildStamp);
        };
        let pin = store.vector_view_key()?.root_pin;
        Ok(Self::Ready {
            dir: vectors_dir(store),
            epoch: root.epoch,
            built,
            pin,
        })
    }
}

/// What `rem-graph status` reports about a store's shared vector segment.
/// Inspects the vector directory on disk by the rules a sharing process
/// follows, with header checks only (no digest): a separate process cannot see
/// another's memory. A build that failed for a reason other than a directory
/// it cannot write, or timed out, shows as `not-built` here and in the
/// server's log.
pub fn vector_status(store: &Store, semantic_on: bool) -> anyhow::Result<VectorStatus> {
    Ok(vector_status_from_input(VectorStatusInput::read(
        store,
        semantic_on,
    )?))
}

/// Evaluate [`vector_status`] from pre-read [`VectorStatusInput`] without
/// holding a `Store` or its shared index lease.
pub fn vector_status_from_input(input: VectorStatusInput) -> VectorStatus {
    let heap = |reason: String| VectorStatus {
        source: "heap",
        reason: Some(reason),
        segment: None,
    };
    let (dir, epoch, built, pin) = match input {
        VectorStatusInput::Disabled => {
            return VectorStatus {
                source: "none",
                reason: None,
                segment: None,
            };
        }
        VectorStatusInput::NoBuildStamp => return heap(Fallback::NoBuildStamp.to_string()),
        VectorStatusInput::Ready {
            dir,
            epoch,
            built,
            pin,
        } => (dir, epoch, built, pin),
    };
    let dim = rem_graph_embed::DIM as u32;
    let candidates = match segment::list_candidates(&dir, dim, epoch, built) {
        Ok(candidates) => candidates,
        Err(_) => return heap(Fallback::Invalid("io").to_string()),
    };
    if candidates.is_empty() {
        // The nearest directory a build would write in.
        let writable = [dir.as_path(), dir.parent().unwrap_or(Path::new("."))]
            .into_iter()
            .find(|d| d.is_dir())
            .and_then(|d| std::fs::metadata(d).ok())
            .is_some_and(|m| !m.permissions().readonly());
        return heap(if writable {
            "not-built".to_string()
        } else {
            Fallback::BuildFailed.to_string()
        });
    }
    let mut pin_err = false;
    for (epoch, path) in candidates {
        match Segment::peek(&path, dim, epoch, built) {
            Ok((oldest_pin, bytes)) => {
                if oldest_pin > pin {
                    pin_err = true;
                    continue;
                }
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_string();
                return VectorStatus {
                    source: "segment",
                    reason: None,
                    segment: Some((name, epoch, bytes)),
                };
            }
            Err(invalid) => {
                tracing::warn!(
                    path = %path.display(),
                    step = invalid.step(),
                    "semantic status: vector segment candidate failed header check"
                );
                return heap(Fallback::Invalid(invalid.step()).to_string());
            }
        }
    }
    heap(
        if pin_err {
            Fallback::Invalid("pin")
        } else {
            Fallback::BuildFailed
        }
        .to_string(),
    )
}

#[cfg(test)]
pub(super) fn layer_view_counting_builds(
    store: &Store,
    view: &ChunkView<'_>,
    on_segment_build: impl Fn(),
) -> Result<Arc<LayerView>, Fallback> {
    layer_view_with_hooks(store, view, || {}, on_segment_build)
}

#[cfg(test)]
pub(super) fn read_only_layer_view_capped(
    store: &Store,
    view: &ChunkView<'_>,
    max_delta_rows: usize,
) -> Option<Arc<LayerView>> {
    read_only_layer_view_with_cap(store, view, max_delta_rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn test_segment(tag: &str, id: i64) -> (tempfile::TempDir, Arc<Segment>) {
        let dir = tempfile::tempdir().expect("tempdir for test segment");
        let meta = SegmentMeta {
            dim: rem_graph_embed::DIM as u32,
            epoch: 1,
            oldest_pin: 1,
            built: 1,
        };
        let mut writer = SegmentWriter::create(dir.path(), meta).expect("segment writer");
        let vec = vec![0.0f32; rem_graph_embed::DIM];
        let bytes: Vec<u8> = vec.iter().flat_map(|x| x.to_le_bytes()).collect();
        writer
            .push(id, &format!("{tag}.rs"), 4, 1, None, &bytes)
            .expect("push row");
        let path = writer.finish().expect("finish segment");
        let seg = Segment::open(&path, meta.dim, meta.epoch, meta.built).expect("open segment");
        (dir, Arc::new(seg))
    }

    fn test_layer_view(seg: Arc<Segment>, layer: i64) -> Arc<LayerView> {
        Arc::new(LayerView {
            key: VectorViewKey {
                layer,
                epoch: 1,
                pins: Vec::new(),
                root_pin: 1,
            },
            checked_root_epoch: 1,
            segment: seg,
            mask: vec![0u64],
            delta: Arc::new(Rows::default()),
        })
    }

    #[test]
    fn vectors_bounds_all_maps_across_many_repos_keeps_readers_safe_and_cleans_evicted_dir() {
        let (_tmp, base_seg) = test_segment("shared", 7);
        let mut state = Vectors::new();
        let now = Instant::now();

        let repo_root = |i: usize| PathBuf::from(format!("/tmp/rem-graph-bound-repo-{i}"));
        let repo_db = |i: usize| repo_root(i).join("rem-graph.db");
        let repo_dir = |i: usize| repo_root(i).join(VECTORS_DIR);

        // Insert repo 0 with associated refused/warned/view state and clone an
        // active reader's `Arc<Segment>`.
        let dir0 = repo_dir(0);
        let db0 = repo_db(0);
        let seg0 = Arc::clone(&base_seg);
        let _ = state.insert_segment(dir0.clone(), Arc::clone(&seg0));
        let _ = state
            .views
            .insert((db0.clone(), 1), test_layer_view(Arc::clone(&seg0), 1));
        state.record_refused(
            dir0.clone(),
            dir0.join("root-1-0000000000000001.seg"),
            now,
            Fallback::BuildFailed,
        );
        assert!(state.record_warned(db0.clone(), "build-failed".to_string()));

        // Insert repo 1 and keep it hot by touching it later.
        let dir1 = repo_dir(1);
        let _ = state.insert_segment(dir1.clone(), Arc::clone(&base_seg));

        // Sweep across 300 distinct repos (> MAX_TRACKED_GENERATIONS = 256 and
        // > HELD_SEGMENTS = 64), periodically touching hot repo 1.
        for i in 2..300 {
            if i % 32 == 0 {
                assert!(state.segments.touch(&dir1), "hot repo 1 stays cached");
            }
            let dir = repo_dir(i);
            let db = repo_db(i);
            let _ = state.insert_segment(dir.clone(), Arc::clone(&base_seg));
            let _ = state
                .views
                .insert((db.clone(), 1), test_layer_view(Arc::clone(&base_seg), 1));
            state.record_refused(
                dir.clone(),
                dir.join("root-1-0000000000000001.seg"),
                now,
                Fallback::BuildFailed,
            );
            let _ = state.record_warned(db, "build-failed".to_string());
            state.record_generation(dir, (i as u64) + 1);
        }

        // Every collection respects its hard ceiling.
        assert!(state.segments.len() <= HELD_SEGMENTS);
        assert!(state.views.len() <= HELD_VIEWS);
        assert!(state.refused.len() <= HELD_REFUSED);
        assert!(state.warned.len() <= MAX_WARNED_ENTRIES);
        assert!(state.generations.len() <= MAX_TRACKED_GENERATIONS);

        // Hot repo 1 survived; cold repo 0 was evicted along with its refused,
        // warned, and view entries.
        assert!(state.segments.contains_key(&dir1));
        assert!(!state.segments.contains_key(&dir0));
        assert!(!state.refused.contains_key(&dir0));
        assert!(
            !state.views.iter().any(|((db, _), _)| *db == db0),
            "evicting a segment clears its cached views so no stale mmap lingers"
        );
        assert!(
            state.record_warned(db0, "build-failed".to_string()),
            "warned entry for evicted repo 0 was cleaned on segment eviction"
        );

        // Active reader holding `seg0` still reads safely after eviction.
        assert_eq!(seg0.ids(), &[7]);
    }

    #[test]
    fn vectors_refused_prunes_expired_entries_before_lru_eviction() {
        let mut state = Vectors::new();
        let now = Instant::now();
        let expired_at = now
            .checked_sub(BUILD_WAIT + Duration::from_secs(1))
            .unwrap_or(now);
        // Only run expired-timestamp assertion if platform Instant supports
        // subtracting `BUILD_WAIT + 1s`; otherwise advance `future_now` instead.
        let (stale_time, fresh_time, check_now) =
            if now.saturating_duration_since(expired_at) >= BUILD_WAIT {
                (expired_at, now, now)
            } else {
                (
                    now,
                    now + BUILD_WAIT + Duration::from_secs(1),
                    now + BUILD_WAIT + Duration::from_secs(1),
                )
            };

        let dir_of = |i: usize| PathBuf::from(format!("/tmp/rem-graph-refused-{i}/vectors"));
        let path_of = |i: usize| dir_of(i).join("root-1-0000000000000001.seg");

        // Fill to cap: 2 expired entries + (HELD_REFUSED - 2) fresh entries.
        for i in 0..2 {
            state.record_refused(dir_of(i), path_of(i), stale_time, Fallback::BuildFailed);
        }
        for i in 2..HELD_REFUSED {
            state.record_refused(dir_of(i), path_of(i), fresh_time, Fallback::BuildFailed);
        }
        assert_eq!(state.refused.len(), HELD_REFUSED);

        // Inserting one more fresh entry at `check_now` must prune the 2 expired
        // entries first and evict ZERO fresh entries.
        state.record_refused(
            dir_of(HELD_REFUSED),
            path_of(HELD_REFUSED),
            check_now,
            Fallback::BuildFailed,
        );
        assert_eq!(state.refused.len(), HELD_REFUSED - 1);
        assert!(!state.refused.contains_key(&dir_of(0)));
        assert!(!state.refused.contains_key(&dir_of(1)));
        for i in 2..=HELD_REFUSED {
            assert!(
                state.refused.contains_key(&dir_of(i)),
                "fresh refused entry {i} must survive expired-first pruning"
            );
        }

        // Fill the remaining slot, touch entry 2 via `check_refused` so entry 3
        // becomes the LRU fresh entry, then overflow by 1.
        state.record_refused(
            dir_of(HELD_REFUSED + 1),
            path_of(HELD_REFUSED + 1),
            check_now,
            Fallback::BuildFailed,
        );
        assert_eq!(state.refused.len(), HELD_REFUSED);
        assert_eq!(
            state.check_refused(&dir_of(2), &path_of(2), check_now),
            Some(Fallback::BuildFailed)
        );
        state.record_refused(
            dir_of(HELD_REFUSED + 2),
            path_of(HELD_REFUSED + 2),
            check_now,
            Fallback::BuildFailed,
        );
        assert_eq!(state.refused.len(), HELD_REFUSED);
        assert!(
            state.refused.contains_key(&dir_of(2)),
            "recently checked refused entry 2 stays hot"
        );
        assert!(
            !state.refused.contains_key(&dir_of(3)),
            "LRU fresh refused entry 3 evicted once full"
        );
    }

    #[test]
    fn vectors_warned_bounds_entries_and_retains_hot_warnings() {
        let mut state = Vectors::new();
        let db_of = |i: usize| PathBuf::from(format!("/tmp/rem-graph-warned-{i}/rem-graph.db"));

        for i in 0..MAX_WARNED_ENTRIES {
            assert!(state.record_warned(db_of(i), "build-failed".to_string()));
        }
        assert_eq!(state.warned.len(), MAX_WARNED_ENTRIES);

        // Repeat warning for repo 0 suppresses log AND promotes its LRU tick.
        assert!(!state.record_warned(db_of(0), "build-failed".to_string()));

        // Overflow by 1: repo 1 (LRU) is evicted, hot repo 0 stays suppressed.
        assert!(state.record_warned(db_of(MAX_WARNED_ENTRIES), "build-failed".to_string()));
        assert_eq!(state.warned.len(), MAX_WARNED_ENTRIES);
        assert!(
            !state.record_warned(db_of(0), "build-failed".to_string()),
            "hot warning 0 must stay deduplicated"
        );
        assert!(
            state.record_warned(db_of(1), "build-failed".to_string()),
            "evicted LRU warning 1 logs again if encountered later"
        );
    }

    #[test]
    fn vectors_floor_generation_fails_closed_after_generations_eviction() {
        let mut state = Vectors::new();
        let dir_of = |i: usize| PathBuf::from(format!("/tmp/rem-graph-gen-{i}/vectors"));

        // Record generations 1..=256 (fills map to cap, floor_generation still 0).
        for i in 0..MAX_TRACKED_GENERATIONS {
            state.record_generation(dir_of(i), (i as u64) + 1);
        }
        assert_eq!(state.generations.len(), MAX_TRACKED_GENERATIONS);
        assert_eq!(state.floor_generation, 0);

        // Promote dir 10 (generation 11) so it stays explicitly tracked while
        // older entries 0..10 and 11..44 are evicted.
        assert!(state.generations.touch(&dir_of(10)));

        // Insert 44 more directories (generations 257..=300), evicting 44 LRU
        // entries whose max generation is 45 (index 44 -> gen 45, skipping 10).
        for i in MAX_TRACKED_GENERATIONS..300 {
            state.record_generation(dir_of(i), (i as u64) + 1);
        }
        assert_eq!(state.generations.len(), MAX_TRACKED_GENERATIONS);
        assert_eq!(state.floor_generation, 45);

        // Evicted dir 5 (originally gen 6) must NEVER weaken back to 0: its
        // effective generation is >= 6 (now `floor_generation = 45`), rejecting
        // any pre-invalidation snapshot fail-closed.
        assert!(!state.generations.contains_key(&dir_of(5)));
        assert_eq!(state.generation(&dir_of(5)), 45);
        assert_eq!(
            state.check_snapshot(&dir_of(5), 5),
            Err(Fallback::OlderSnapshot)
        );
        assert_eq!(
            state.check_snapshot(&dir_of(5), 44),
            Err(Fallback::OlderSnapshot)
        );
        assert_eq!(state.check_snapshot(&dir_of(5), 45), Ok(45));

        // Evicted dir 0 (gen 1) also fails closed against generation 0.
        assert_eq!(
            state.check_snapshot(&dir_of(0), 0),
            Err(Fallback::OlderSnapshot)
        );

        // Hot tracked dir 10 retains its exact individual generation (11).
        assert!(state.generations.contains_key(&dir_of(10)));
        assert_eq!(state.generation(&dir_of(10)), 11);
        assert_eq!(
            state.check_snapshot(&dir_of(10), 10),
            Err(Fallback::OlderSnapshot)
        );
        assert_eq!(state.check_snapshot(&dir_of(10), 11), Ok(11));

        // Recording a smaller fence for an evicted or tracked dir must NEVER
        // weaken its effective generation below `floor_generation` or its
        // existing generation (monotonicity invariant).
        state.record_generation(dir_of(5), 10);
        assert_eq!(
            state.generation(&dir_of(5)),
            45,
            "re-recording evicted dir with lower fence must clamp to floor_generation"
        );
        assert_eq!(
            state.check_snapshot(&dir_of(5), 44),
            Err(Fallback::OlderSnapshot)
        );
        state.record_generation(dir_of(10), 3);
        assert_eq!(
            state.generation(&dir_of(10)),
            11,
            "recording lower fence for tracked dir must not lower its generation"
        );

        // An untracked directory has `explicit_generation == 0` even while
        // `floor_generation > 0`, so invalidation never falsely skips it.
        let never_invalidated = PathBuf::from("/tmp/rem-graph-gen-fresh/vectors");
        assert_eq!(state.explicit_generation(&never_invalidated), 0);
        assert_eq!(state.generation(&never_invalidated), state.floor_generation);
    }

    #[test]
    fn invalidate_dir_clears_untracked_repo_even_after_floor_generation_advances() {
        let (_tmp, base_seg) = test_segment("floor-invalidate", 11);
        let mut state = Vectors::new();

        // Repo A caches its segment and view while `floor_generation == 0`
        // (opened at `snapshot_generation = 5`, never invalidated yet).
        let db_a = PathBuf::from("/tmp/rem-graph-floor-a/rem-graph.db");
        let dir_a = vectors_dir_for_db(&db_a);
        let _ = state.insert_segment(dir_a.clone(), Arc::clone(&base_seg));
        let _ = state
            .views
            .insert((db_a.clone(), 1), test_layer_view(Arc::clone(&base_seg), 1));

        // 260 unrelated directories invalidate, pushing `floor_generation` to 40
        // (> Repo A's `snapshot_generation = 5`).
        for i in 0..(MAX_TRACKED_GENERATIONS + 40) {
            let dir = PathBuf::from(format!("/tmp/rem-graph-floor-other-{i}/vectors"));
            state.record_generation(dir, (i as u64) + 1);
        }
        assert!(state.floor_generation > 5);
        assert!(state.segments.contains_key(&dir_a));
        assert!(state.views.contains_key(&(db_a.clone(), 1)));

        // Invalidating Repo A with its older `snapshot_generation = 5` MUST NOT
        // silently skip because `dir_a` has no explicit invalidation fence yet.
        let evicted = state.invalidate_dir(&dir_a, &db_a, 5, || 500);
        assert_eq!(evicted._views.len(), 1);
        assert!(evicted._evicted.is_some());
        assert!(!state.segments.contains_key(&dir_a));
        assert!(!state.views.contains_key(&(db_a.clone(), 1)));
        assert_eq!(state.generation(&dir_a), 500);

        // Now that Repo A HAS an explicit fence of 500, an older snapshot (400)
        // must be skipped as already invalidated.
        let mut called = false;
        let skipped = state.invalidate_dir(&dir_a, &db_a, 400, || {
            called = true;
            501
        });
        assert!(!called);
        assert!(skipped._views.is_empty());
        assert!(skipped._evicted.is_none());
        assert_eq!(state.generation(&dir_a), 500);
    }

    #[test]
    fn vector_status_from_input_handles_disabled_no_stamp_and_ready_segment() {
        let disabled = vector_status_from_input(VectorStatusInput::Disabled);
        assert_eq!(disabled.source, "none");
        assert_eq!(disabled.reason, None);
        assert_eq!(disabled.segment, None);

        let no_stamp = vector_status_from_input(VectorStatusInput::NoBuildStamp);
        assert_eq!(no_stamp.source, "heap");
        assert_eq!(no_stamp.reason.as_deref(), Some("no-build-stamp"));

        let (dir, _seg) = test_segment("status-ready", 1);
        let ready = vector_status_from_input(VectorStatusInput::Ready {
            dir: dir.path().to_path_buf(),
            epoch: 1,
            built: 1,
            pin: 1,
        });
        assert_eq!(ready.source, "segment");
        assert_eq!(ready.reason, None);
        let (name, epoch, bytes) = ready.segment.expect("ready segment metadata");
        assert!(name.ends_with(".seg"), "{name}");
        assert_eq!(epoch, 1);
        assert!(bytes > 0);
    }
}
