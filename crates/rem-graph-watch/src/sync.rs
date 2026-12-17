use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use rayon::prelude::*;
use rem_graph_core::IndexPaths;
use rem_graph_core::config::Config;
use rem_graph_core::generated_header::{detect_generated_file, is_minifiable_script};
use rem_graph_core::node_id::hash_content;
use rem_graph_core::types::{FileRecord, Language, Node, NodeKind};
use rem_graph_extract::{
    ExtensionOverrides, ExtractOptions, SourceText, detect_language_of, extract_file_with_options,
    is_source_file, read_source_file,
};
use rem_graph_resolve::ReferenceResolver;
use rem_graph_resolve::framework::FrameworkExtractionContext;
use rem_graph_resolve::frameworks::godot_dsl_config::GodotDslConfig;
use rem_graph_store::queries::{FileReferenceSite, ReferenceSite, ResolutionReplacement};
use rem_graph_store::{
    ExtractionStatus, IndexLease, StatePhase, Store, StoreWriteOpen, StoreWritePurpose, classify,
};

use crate::git_pending::{GitIndexCapture, PendingSource};
use crate::link_state::{RehashUnder, record_followed_links};
use crate::policy::WatchPolicy;

/// Bounded wall-clock budget for acquiring the ONE outer exclusive lease a sync
/// owns. Never a blocking wait: `IndexLease` polls `try_lock` against this
/// monotonic deadline, so a sync behind another writer fails with a typed
/// timeout instead of hanging.
const SYNC_LEASE_TIMEOUT: Duration = Duration::from_secs(30);

/// Cooperative cancellation for a sync's bounded lease loop.
///
/// Frozen plan lines 598-601: `uninit --force` signals cancellation to queued and
/// running watcher lock loops and drains only after every cancellation-aware
/// lease loop has exited. Without this, a watcher sync queued behind uninit's
/// exclusive lease would spin its full [`SYNC_LEASE_TIMEOUT`] before the daemon
/// could finish draining. Cancellation is observed by `IndexLease`'s bounded
/// acquisition loop, so a cancelled sync returns a typed error and mutates
/// nothing.
///
/// It is also the turn order of the syncs that share it (ARCHITECT 4.5): a
/// region daemon gives one to every watcher and catch-up it runs, so their
/// syncs take turns, first come first served, instead of each waiting out the
/// store's exclusive lease against the others and retrying. A watcher issues
/// one sync at a time and its later events join its next one, so the queue is
/// never longer than the number of worktrees syncing, and one that just synced
/// queues behind those already waiting (round robin).
#[derive(Clone, Debug, Default)]
pub struct SyncCancellation {
    cancelled: Arc<std::sync::atomic::AtomicBool>,
    /// The cancellation this one is a [`child`](SyncCancellation::child) of:
    /// cancelling it cancels this one too.
    parent: Option<Arc<std::sync::atomic::AtomicBool>>,
    running: Arc<std::sync::atomic::AtomicUsize>,
    turns: Arc<SyncTurns>,
}

/// The syncs of one [`SyncCancellation`] in arrival order: the first holds
/// the turn, the rest wait for it.
#[derive(Debug, Default)]
struct SyncTurns {
    queue: std::sync::Mutex<std::collections::VecDeque<(u64, Instant)>>,
    next: std::sync::atomic::AtomicU64,
    turn: std::sync::Condvar,
}

impl SyncCancellation {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Refuse every queued lease loop and interrupt every running one.
    pub fn cancel(&self) {
        self.cancelled
            .store(true, std::sync::atomic::Ordering::SeqCst);
        // Synchronize with `enter()`'s condition check under the turns mutex so
        // no waiter can miss the wakeup edge and park forever.
        let _queue = self.turns.lock();
        self.turns.turn.notify_all();
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        let set =
            |flag: &std::sync::atomic::AtomicBool| flag.load(std::sync::atomic::Ordering::SeqCst);
        set(&self.cancelled) || self.parent.as_deref().is_some_and(set)
    }

    /// A cancellation of its own that shares this one's turns and count of
    /// running syncs: cancelling the child (one worktree's watcher stopping)
    /// leaves this one and its other children running; cancelling this one
    /// cancels every child.
    #[must_use]
    pub fn child(&self) -> Self {
        Self {
            cancelled: Arc::default(),
            parent: Some(Arc::clone(&self.cancelled)),
            running: Arc::clone(&self.running),
            turns: Arc::clone(&self.turns),
        }
    }

    /// How many cancellation-aware lease loops are currently inside a sync,
    /// waiting for their turn included. A drain waits for this to reach zero
    /// after [`cancel`](Self::cancel).
    #[must_use]
    pub fn active_syncs(&self) -> usize {
        self.running.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// The syncs waiting for their turn, and how long the oldest of them has
    /// waited.
    #[must_use]
    pub fn queued(&self) -> (usize, Option<Duration>) {
        let queue = self.turns.lock();
        let waiting = queue.iter().skip(1);
        (
            waiting.len(),
            waiting.map(|(_, since)| since.elapsed()).max(),
        )
    }

    /// Count this sync in, and wait for its turn in FIFO arrival order; a
    /// cancellation ends the wait at once (the sync then stops before taking
    /// any lease).
    #[must_use]
    pub fn acquire_turn(&self) -> SyncTurnGuard<'_> {
        self.enter()
    }

    /// Count this sync in, and wait for its turn; a cancellation ends the
    /// wait at once (the sync then stops before taking any lease).
    fn enter(&self) -> SyncTurnGuard<'_> {
        self.running
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let ticket = self
            .turns
            .next
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let mut queue = self.turns.lock();
        queue.push_back((ticket, Instant::now()));
        while queue.front().map(|(front, _)| *front) != Some(ticket) && !self.is_cancelled() {
            queue = self
                .turns
                .turn
                .wait(queue)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        // From here the entry times the sync itself, not its wait.
        if let Some((front, since)) = queue.front_mut()
            && *front == ticket
        {
            *since = Instant::now();
        }
        SyncTurnGuard(self, ticket)
    }

    /// How long the sync that holds the turn has been running; `None` when
    /// no sync is. A watchdog reads it to report a sync that does not end.
    #[must_use]
    pub fn running_for(&self) -> Option<Duration> {
        self.turns.lock().front().map(|(_, since)| since.elapsed())
    }
}

impl SyncTurns {
    fn lock(&self) -> std::sync::MutexGuard<'_, std::collections::VecDeque<(u64, Instant)>> {
        self.queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// RAII proof that a caller holds the active FIFO turn of a [`SyncCancellation`].
/// Dropping it passes the turn to the next waiter and decrements `active_syncs`.
#[derive(Debug)]
pub struct SyncTurnGuard<'a>(&'a SyncCancellation, u64);

impl SyncTurnGuard<'_> {
    /// Whether this turn belongs to `cancel`'s shared FIFO turn queue.
    #[must_use]
    pub fn belongs_to(&self, cancel: &SyncCancellation) -> bool {
        Arc::ptr_eq(&self.0.turns, &cancel.turns)
    }
}

impl Drop for SyncTurnGuard<'_> {
    fn drop(&mut self) {
        let ticket = self.1;
        // Leave the queue wherever this sync is in it: the turn passes on when
        // it held it, and a cancelled waiter simply drops out.
        self.0.turns.lock().retain(|(queued, _)| *queued != ticket);
        self.0.turns.turn.notify_all();
        self.0
            .running
            .fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SyncOutcome {
    pub files_checked: usize,
    pub files_reindexed: usize,
    pub files_skipped_unchanged: usize,
    pub files_removed: usize,
    pub files_ignored: usize,
    pub duration_ms: u128,
    /// Reindexed or removed paths this sync, root-relative and SORTED — the
    /// source set is a `HashSet`, so sorting is required for a stable log line.
    pub changed_paths: Vec<String>,
    /// Root-relative paths that triggered a watcher sync, sorted and deduplicated
    /// by the watcher. Empty for direct/full sync callers. Unlike `changed_paths`,
    /// this remains populated when another writer (for example startup catch-up)
    /// indexed the same event first and this sync consequently skips it unchanged.
    pub trigger_paths: Vec<String>,
    /// References the orphan sweep attempted, resolved and left unresolved
    /// when it ran (upstream #1360), so a sync that healed an interrupted index
    /// does not read as a no-op. Zero on a healthy index.
    pub pending_refs_processed: usize,
    pub pending_refs_resolved: usize,
    pub pending_refs_unresolved: usize,
    /// The control inputs the index records once this sync is done, by
    /// project path (W5-06): the watcher hands their events to the next sync,
    /// though they are no source files. `None` when the sync did not read
    /// them.
    pub control_paths: Option<crate::control_inputs::RecordedInputs>,
    /// Each of `changed_paths` with its file row as this sync left it (`None`
    /// for a removed file), read by the writer before it returned, so a caller
    /// reports on the sync without opening the index again (W5-09d). `None`
    /// when the outcome did not come from a sync that read them.
    pub changed_records: Option<Vec<(String, Option<FileRecord>)>>,
}

/// Read-only difference between the current project scope and the persisted
/// file inventory. Paths are root-relative, sorted, and mutually exclusive.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PendingChanges {
    pub added: Vec<String>,
    pub modified: Vec<String>,
    pub removed: Vec<String>,
}

impl PendingChanges {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.modified.is_empty() && self.removed.is_empty()
    }

    #[must_use]
    pub fn total(&self) -> usize {
        self.added.len() + self.modified.len() + self.removed.len()
    }
}

/// Compute the same whole-project candidate delta an ordinary full `sync` would
/// inspect, without acquiring a writer lease or mutating any index byte (#1829).
///
/// This intentionally uses the correctness-first full scan instead of Git's
/// working-tree status: a committed change is absent from `git status`, history
/// can be rebased/shallow, and RemGraph also supports non-Git projects. The
/// scan reuses the addressed project's include/exclude/custom-extension policy.
/// Existing files use sync's `(size, mtime) -> content hash` decision, so the
/// reported counts match the work the next whole-tree sync will perform.
pub fn pending_project_changes(
    project_root: impl AsRef<Path>,
    store: &Store,
) -> Result<PendingChanges> {
    Ok(pending_project_changes_detailed(project_root, store)?.0)
}

/// [`pending_project_changes`], and which computation answered: the git fast
/// path when git can see every change since the index was built (#1878),
/// otherwise the full inventory.
pub fn pending_project_changes_detailed(
    project_root: impl AsRef<Path>,
    store: &Store,
) -> Result<(PendingChanges, PendingSource)> {
    let project_root = project_root.as_ref();
    let paths = index_paths(project_root)?;
    let scope = ProjectScope::load(project_root, &paths)?;
    if let Some(fast) = crate::git_pending::git_fast_pending(project_root, store, &scope.options)? {
        return Ok((fast, PendingSource::GitFastPath));
    }
    Ok((
        full_inventory(project_root, store, &scope)?,
        PendingSource::FullInventory,
    ))
}

fn ensure_sorted_files(files: &mut [FileRecord]) {
    if !files.is_sorted_by(|a, b| a.path <= b.path) {
        files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    }
}

/// Read-only store snapshot needed to compute [`PendingChanges`] without
/// holding the `Store` (or its shared index lease) across `git` subprocesses
/// and filesystem walks.
pub struct PendingSnapshot {
    pub(crate) git_pending: Option<String>,
    followed_links: Option<String>,
    pub(crate) shopify_themes: Option<BTreeSet<String>>,
    files: Vec<FileRecord>,
}

impl PendingSnapshot {
    /// Capture the persisted inventory and git-pending metadata from `store`.
    pub fn read(store: &Store) -> Result<Self> {
        let mut files = store.all_files()?;
        ensure_sorted_files(&mut files);
        Ok(Self {
            git_pending: store.get_project_metadata(crate::GIT_PENDING_KEY)?,
            followed_links: store.get_project_metadata(crate::FOLLOWED_LINKS_KEY)?,
            shopify_themes: crate::shopify_themes::read_row(store)?,
            files,
        })
    }

    /// Indexed files captured in this snapshot, sorted by path.
    #[must_use]
    pub fn files(&self) -> &[FileRecord] {
        &self.files
    }

    pub(crate) fn file_by_path(&self, path: &str) -> Option<&FileRecord> {
        self.files
            .binary_search_by(|file| file.path.as_str().cmp(path))
            .ok()
            .map(|idx| &self.files[idx])
    }
}

/// [`pending_project_changes`] evaluated against a [`PendingSnapshot`] after
/// releasing the store's shared index lease.
pub fn pending_project_changes_from_snapshot(
    project_root: impl AsRef<Path>,
    snapshot: &PendingSnapshot,
) -> Result<PendingChanges> {
    Ok(pending_project_changes_detailed_from_snapshot(project_root, snapshot)?.0)
}

/// [`pending_project_changes_detailed`] evaluated against a [`PendingSnapshot`].
pub fn pending_project_changes_detailed_from_snapshot(
    project_root: impl AsRef<Path>,
    snapshot: &PendingSnapshot,
) -> Result<(PendingChanges, PendingSource)> {
    let project_root = project_root.as_ref();
    let paths = index_paths(project_root)?;
    let scope = ProjectScope::load(project_root, &paths)?;
    if let Some(fast) =
        crate::git_pending::git_fast_pending_from_snapshot(project_root, snapshot, &scope.options)?
    {
        return Ok((fast, PendingSource::GitFastPath));
    }
    Ok((
        full_inventory_from_snapshot(project_root, snapshot, &scope)?,
        PendingSource::FullInventory,
    ))
}

/// Compute pending changes with minimal, short-lived shared leases and zero
/// full-table `files` reads when git's fast path answers cleanly.
///
/// `open_store` opens a read-only `Store` on demand; returning `None` (e.g.
/// when a writer holds the lease or the index is not current) skips the probe
/// and returns `Ok(None)`.
pub fn pending_project_changes_with_reader(
    project_root: impl AsRef<Path>,
    open_store: impl FnMut() -> Option<Store>,
) -> Result<Option<PendingChanges>> {
    Ok(
        pending_project_changes_detailed_with_reader(project_root, open_store)?
            .map(|(pending, _)| pending),
    )
}

/// Maximum git-candidate count fetched with individual `file_by_path` point
/// lookups under Lease #2. Above this threshold (e.g., after a large branch
/// switch or merge), a single sequential `all_files()` scan followed by an
/// `O(N + K)` two-pointer merge outside the lease avoids holding a shared
/// lease across thousands of B-tree seeks.
const GIT_FAST_POINT_LOOKUP_LIMIT: usize = 512;

/// [`pending_project_changes_with_reader`] reusing a [`crate::GitPendingMeta`]
/// already captured under the caller's first short lease, avoiding a duplicate
/// store open on the clean git fast path.
pub fn pending_project_changes_from_meta_with_reader(
    project_root: impl AsRef<Path>,
    meta: crate::GitPendingMeta,
    open_store: impl FnMut() -> Option<Store>,
) -> Result<Option<PendingChanges>> {
    Ok(
        pending_project_changes_detailed_from_meta_with_reader(project_root, meta, open_store)?
            .map(|(pending, _)| pending),
    )
}

/// [`pending_project_changes_from_meta_with_reader`] together with the
/// [`PendingSource`] that answered.
pub fn pending_project_changes_detailed_from_meta_with_reader(
    project_root: impl AsRef<Path>,
    meta: crate::GitPendingMeta,
    open_store: impl FnMut() -> Option<Store>,
) -> Result<Option<(PendingChanges, PendingSource)>> {
    pending_project_changes_detailed_from_meta_with_reader_limit(
        project_root.as_ref(),
        meta,
        open_store,
        GIT_FAST_POINT_LOOKUP_LIMIT,
    )
}

/// [`pending_project_changes_with_reader`] together with the [`PendingSource`]
/// that answered.
pub fn pending_project_changes_detailed_with_reader(
    project_root: impl AsRef<Path>,
    open_store: impl FnMut() -> Option<Store>,
) -> Result<Option<(PendingChanges, PendingSource)>> {
    pending_project_changes_detailed_with_reader_limit(
        project_root.as_ref(),
        open_store,
        GIT_FAST_POINT_LOOKUP_LIMIT,
    )
}

fn pending_project_changes_detailed_with_reader_limit(
    project_root: &Path,
    mut open_store: impl FnMut() -> Option<Store>,
    point_lookup_limit: usize,
) -> Result<Option<(PendingChanges, PendingSource)>> {
    // Lease #1: read ONLY the 2 metadata rows needed to run git's fast path,
    // then drop the store immediately before spawning any git subprocess.
    let meta = {
        let Some(store) = open_store() else {
            return Ok(None);
        };
        crate::git_pending::GitPendingMeta::read(&store)?
    };
    pending_project_changes_detailed_from_meta_with_reader_limit(
        project_root,
        meta,
        open_store,
        point_lookup_limit,
    )
}

fn pending_project_changes_detailed_from_meta_with_reader_limit(
    project_root: &Path,
    meta: crate::git_pending::GitPendingMeta,
    mut open_store: impl FnMut() -> Option<Store>,
    point_lookup_limit: usize,
) -> Result<Option<(PendingChanges, PendingSource)>> {
    let paths = index_paths(project_root)?;
    let scope = ProjectScope::load(project_root, &paths)?;

    if let Some(candidates) = crate::git_pending::collect_git_candidates(
        project_root,
        meta.git_pending.as_deref(),
        &scope.options,
        || {
            Ok(crate::shopify_themes::recorded_roots_lost_marker(
                meta.shopify_themes.as_ref(),
                project_root,
            ))
        },
    )? {
        if candidates.is_empty() {
            return Ok(Some((
                PendingChanges::default(),
                PendingSource::GitFastPath,
            )));
        }
        // Lease #2 (dirty fast path only): verify metadata did not change while
        // git ran (preventing a torn snapshot across a concurrent sync/rebuild),
        // then fetch either K point lookups (small K) or a single sequential
        // `all_files()` scan (large K) before dropping the lease.
        enum LookupRows {
            Consistent(Vec<Option<FileRecord>>),
            AllFiles(Vec<FileRecord>),
            Stale,
        }
        let rows = {
            let Some(store) = open_store() else {
                return Ok(None);
            };
            if crate::git_pending::GitPendingMeta::read(&store)? != meta {
                LookupRows::Stale
            } else if candidates.len() <= point_lookup_limit {
                let matched = candidates
                    .iter()
                    .map(|candidate| store.file_by_path(&candidate.path).map_err(Into::into))
                    .collect::<Result<Vec<_>>>()?;
                LookupRows::Consistent(matched)
            } else {
                let mut files = store.all_files()?;
                ensure_sorted_files(&mut files);
                LookupRows::AllFiles(files)
            }
        };
        let pending = match rows {
            LookupRows::Stale => return Ok(None),
            LookupRows::Consistent(stored_rows) => {
                let mut stored_iter = stored_rows.into_iter();
                crate::git_pending::classify_git_candidates(
                    project_root,
                    candidates,
                    &scope.options,
                    |_| Ok(stored_iter.next().flatten()),
                )?
            }
            LookupRows::AllFiles(files) => {
                // O(N + K) two-pointer merge over sorted `candidates` and `files`.
                let mut file_idx = 0usize;
                crate::git_pending::classify_git_candidates(
                    project_root,
                    candidates,
                    &scope.options,
                    |relative| {
                        while let Some(file) = files.get(file_idx) {
                            match file.path.as_str().cmp(relative) {
                                std::cmp::Ordering::Less => file_idx += 1,
                                std::cmp::Ordering::Equal => {
                                    file_idx += 1;
                                    return Ok(Some(file.clone()));
                                }
                                std::cmp::Ordering::Greater => return Ok(None),
                            }
                        }
                        Ok(None)
                    },
                )?
            }
        };
        return Ok(Some((pending, PendingSource::GitFastPath)));
    }

    // Fallback: git declined, so snapshot `files` under a short lease and run
    // the O(N) two-pointer merge outside the lease.
    let snapshot = {
        let Some(store) = open_store() else {
            return Ok(None);
        };
        PendingSnapshot::read(&store)?
    };
    let pending = full_inventory_from_snapshot(project_root, &snapshot, &scope)?;
    Ok(Some((pending, PendingSource::FullInventory)))
}

/// The reference answer: a full scan against the persisted inventory, never
/// consulting git.
pub fn pending_full_inventory(
    project_root: impl AsRef<Path>,
    store: &Store,
) -> Result<PendingChanges> {
    let project_root = project_root.as_ref();
    let paths = index_paths(project_root)?;
    let scope = ProjectScope::load(project_root, &paths)?;
    full_inventory(project_root, store, &scope)
}

fn full_inventory(
    project_root: &Path,
    store: &Store,
    scope: &ProjectScope,
) -> Result<PendingChanges> {
    let scan = rem_graph_extract::engine::scan_project_with_stats(project_root, &scope.options)?;
    // A path reached through a new, retargeted or unrecorded link is re-read:
    // its stored stat may describe a different file (#935).
    let rehash = RehashUnder::for_scan(store, &scan.links)?;
    let mut files = store.all_files()?;
    ensure_sorted_files(&mut files);
    full_inventory_with_tracked(project_root, scan.files, &rehash, &files, scope)
}

fn full_inventory_from_snapshot(
    project_root: &Path,
    snapshot: &PendingSnapshot,
    scope: &ProjectScope,
) -> Result<PendingChanges> {
    let scan = rem_graph_extract::engine::scan_project_with_stats(project_root, &scope.options)?;
    let rehash = RehashUnder::for_recorded(snapshot.followed_links.as_deref(), &scan.links);
    full_inventory_with_tracked(project_root, scan.files, &rehash, &snapshot.files, scope)
}

/// Linear two-pointer sorted merge over `on_disk` and `files` (already sorted
/// by `path`): O(N + M) scan, O(1) auxiliary memory, zero `BTreeMap`/`BTreeSet`
/// allocations or path clones for unchanged files, naturally sorted output.
fn full_inventory_with_tracked(
    project_root: &Path,
    mut on_disk: Vec<String>,
    rehash: &RehashUnder,
    files: &[FileRecord],
    scope: &ProjectScope,
) -> Result<PendingChanges> {
    debug_assert!(files.is_sorted_by(|a, b| a.path <= b.path));
    if !on_disk.is_sorted() {
        on_disk.sort_unstable();
    }
    on_disk.dedup();

    let max_file_size = scope.options.max_file_size;
    let mut pending = PendingChanges::default();
    let mut disk_iter = on_disk.into_iter().peekable();
    let mut tracked_idx = 0usize;

    while let (Some(disk_path), Some(stored)) = (disk_iter.peek(), files.get(tracked_idx)) {
        match disk_path.as_str().cmp(stored.path.as_str()) {
            std::cmp::Ordering::Less => {
                let relative = disk_iter.next().expect("peeked element exists");
                let full = project_root.join(&relative);
                // An untracked video clip named `.ts` is not source sync would add.
                // A file deleted after the directory walk is simply absent.
                match is_source_file(&full, &relative, max_file_size) {
                    Ok(true) => pending.added.push(relative),
                    Ok(false) => {}
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                    Err(err) => {
                        return Err(anyhow::Error::new(err)
                            .context(format!("read pending source {}", full.display())));
                    }
                }
            }
            std::cmp::Ordering::Equal => {
                let relative = disk_iter.next().expect("peeked element exists");
                tracked_idx += 1;
                let full = project_root.join(&relative);
                let metadata = match fs::metadata(&full) {
                    Ok(metadata) => metadata,
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                        pending.removed.push(relative);
                        continue;
                    }
                    Err(err) => {
                        return Err(
                            anyhow::Error::new(err).context(format!("stat {}", full.display()))
                        );
                    }
                };
                if stored.size == metadata.len() as i64
                    && stored.modified_at == modified_millis(&metadata)
                    && !rehash.covers(&relative)
                {
                    continue;
                }
                let (_, source) = match read_source_file(&full, &relative, max_file_size) {
                    Ok(read) => read,
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                        pending.removed.push(relative);
                        continue;
                    }
                    Err(err) => {
                        return Err(anyhow::Error::new(err)
                            .context(format!("read pending source {}", full.display())));
                    }
                };
                match source.hash_input() {
                    // A tracked file that became a video clip leaves the index.
                    None => pending.removed.push(relative),
                    Some(hash_input) if stored.content_hash != hash_content(&hash_input) => {
                        pending.modified.push(relative);
                    }
                    Some(_) => {}
                }
            }
            std::cmp::Ordering::Greater => {
                pending.removed.push(stored.path.clone());
                tracked_idx += 1;
            }
        }
    }

    for relative in disk_iter {
        let full = project_root.join(&relative);
        match is_source_file(&full, &relative, max_file_size) {
            Ok(true) => pending.added.push(relative),
            Ok(false) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(anyhow::Error::new(err)
                    .context(format!("read pending source {}", full.display())));
            }
        }
    }
    for stored in &files[tracked_idx..] {
        pending.removed.push(stored.path.clone());
    }

    debug_assert!(pending.added.is_sorted());
    debug_assert!(pending.modified.is_sorted());
    debug_assert!(pending.removed.is_sorted());
    Ok(pending)
}

/// Options for direct [`sync_project_once_with_options`] calls (custom
/// `sync.lock` wait budget, child-layer re-anchoring, and cooperative
/// cancellation). Defaults preserve [`SYNC_LEASE_TIMEOUT`] (30 s).
#[derive(Debug, Clone)]
pub struct SyncRunOptions<'a> {
    pub reanchor: bool,
    pub wait_timeout: Duration,
    pub cancel: Option<&'a SyncCancellation>,
}

impl Default for SyncRunOptions<'_> {
    fn default() -> Self {
        Self {
            reanchor: false,
            wait_timeout: SYNC_LEASE_TIMEOUT,
            cancel: None,
        }
    }
}

pub fn sync_project_once(project_root: impl AsRef<Path>) -> Result<SyncOutcome> {
    sync_project_once_with_progress(project_root, |_, _| {})
}

/// [`sync_project_once`] under a caller-owned [`SyncCancellation`], so a daemon
/// shutdown can refuse this sync's queued lease loop and interrupt a running one
/// instead of waiting out the full lease budget.
pub fn sync_project_once_cancellable(
    project_root: impl AsRef<Path>,
    cancel: &SyncCancellation,
) -> Result<SyncOutcome> {
    sync_project_once_with_options(
        project_root,
        SyncRunOptions {
            cancel: Some(cancel),
            ..Default::default()
        },
        || {},
        |_, _| {},
    )
}

/// Like [`sync_project_once_with_options`], executed by a coordinator that
/// ALREADY holds a [`SyncTurnGuard`] on `cancel` (avoiding double-entry into
/// `SyncTurns` while still observing cancellation and streaming per-file
/// progress).
pub fn sync_project_with_turn(
    project_root: impl AsRef<Path>,
    cancel: &SyncCancellation,
    turn: &SyncTurnGuard<'_>,
    reanchor: bool,
    on_progress: impl FnMut(usize, usize),
) -> Result<SyncOutcome> {
    let project_root = project_root.as_ref();
    if !turn.belongs_to(cancel) {
        bail!("sync turn guard does not belong to the supplied cancellation");
    }
    if cancel.is_cancelled() {
        bail!(
            "sync of {} was cancelled before starting",
            project_root.display()
        );
    }
    let paths = index_paths(project_root)?;
    if reanchor && !paths.is_child_layer() {
        bail!(
            "{} is the root of its index, which has no parent to re-anchor on; `rem-graph sync --reanchor` runs in a child layer's worktree",
            project_root.display()
        );
    }
    let scope = ProjectScope::load(project_root, &paths)?;
    sync_project_once_with_scope(
        project_root,
        &paths,
        &scope,
        SyncRunOptions {
            reanchor,
            wait_timeout: SYNC_LEASE_TIMEOUT,
            cancel: Some(cancel),
        },
        false,
        || {},
        on_progress,
    )
}

/// Like [`sync_project_once`] but invokes `on_progress(done, total)` after each
/// candidate file is processed, letting a caller drive a progress bar. The
/// callback is a pure side effect: it never gates or reorders work, so the
/// result stays byte-equivalent to `index --force`.
pub fn sync_project_once_with_progress(
    project_root: impl AsRef<Path>,
    on_progress: impl FnMut(usize, usize),
) -> Result<SyncOutcome> {
    sync_project_once_with_options(project_root, SyncRunOptions::default(), || {}, on_progress)
}

/// Direct full sync with explicit [`SyncRunOptions`] (`wait_timeout`,
/// `reanchor`, `cancel`), invoking `on_wait` once when waiting on a contended
/// `sync.lock` and `on_progress(done, total)` as files are processed.
///
/// With `reanchor: true`, first re-anchors the child layer at `project_root` on
/// its parent as the parent now is (design S4, G4, `rem-graph sync --reanchor`)
/// in one atomic sync fold, then collects dead rows no pin sees any more.
pub fn sync_project_once_with_options(
    project_root: impl AsRef<Path>,
    options: SyncRunOptions<'_>,
    on_wait: impl FnMut(),
    on_progress: impl FnMut(usize, usize),
) -> Result<SyncOutcome> {
    let project_root = project_root.as_ref();
    let paths = index_paths(project_root)?;
    if options.reanchor && !paths.is_child_layer() {
        bail!(
            "{} is the root of its index, which has no parent to re-anchor on; `rem-graph sync --reanchor` runs in a child layer's worktree",
            project_root.display()
        );
    }
    let scope = ProjectScope::load(project_root, &paths)?;
    sync_project_once_with_scope(
        project_root,
        &paths,
        &scope,
        options,
        true,
        on_wait,
        on_progress,
    )
}

/// A sync of a child layer refused because git is merging or rebasing its
/// branch. Not a failure of the sync: the watcher keeps the batch and retries
/// once git finishes.
#[derive(Debug)]
pub struct GitOperationInProgress {
    pub operation: &'static str,
    pub worktree: std::path::PathBuf,
}

impl std::fmt::Display for GitOperationInProgress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "git is in the middle of {} in {}; the layer syncs once it finishes",
            self.operation,
            self.worktree.display()
        )
    }
}

impl std::error::Error for GitOperationInProgress {}

/// A sync of the root refused because child layers build on it and its
/// worktree is not the main branch as committed (design D4: the root holds
/// only committed code). Not a failure of the sync: the index stays at the
/// last clean sync, and the watcher retries once the worktree is clean.
#[derive(Debug)]
pub struct RootNotClean {
    pub worktree: std::path::PathBuf,
    /// Why, in words: the branch checked out, or what `git status` reports.
    pub reason: String,
}

impl std::fmt::Display for RootNotClean {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the root worktree {} {}; child layers build on it, so it syncs only the main \
             branch as committed: commit or stash, then sync",
            self.worktree.display(),
            self.reason
        )
    }
}

impl std::error::Error for RootNotClean {}

/// Whether `err` is a sync that wrote nothing because its worktree is not
/// what its layer holds yet ([`GitOperationInProgress`], [`RootNotClean`]).
/// The index stays at its last consistent state and is read as it is; the
/// sync is owed, not failed: a watcher retries a full reconcile until one
/// commits.
#[must_use]
pub fn is_sync_paused(err: &anyhow::Error) -> bool {
    err.chain()
        .any(|cause| cause.is::<GitOperationInProgress>() || cause.is::<RootNotClean>())
}

/// Every sync entry point runs this before it opens a writer. A layer is what
/// its branch holds: while git rebases or merges it, its files may hold
/// conflict markers, so the sync writes nothing. The root of a store with
/// child layers is what the main branch holds as committed, so it syncs only
/// from a clean worktree on that branch.
///
/// ponytail: the check reads the worktree before the sync scans it, so a file
/// changed in between is indexed. The root worktree is only pulled; reading
/// the root from git objects closes the gap (design D4, option 2b).
fn sync_precheck(project_root: &Path, paths: &IndexPaths) -> Result<()> {
    if paths.is_child_layer() {
        if let Some(operation) =
            rem_graph_core::index_paths::git_operation_in_progress(project_root)
        {
            return Err(GitOperationInProgress {
                operation,
                worktree: project_root.to_path_buf(),
            }
            .into());
        }
    // Leave refused namespaces untouched: even a read of the layer table
    // through WAL can update the shared-memory sidecar.
    } else if !paths.tombstone().exists()
        && matches!(
            Store::extraction_status(paths),
            rem_graph_store::ExtractionStatus::Current
                | rem_graph_store::ExtractionStatus::Building { .. }
                | rem_graph_store::ExtractionStatus::Outdated { .. }
        )
        && Store::has_child_layers(paths)
        && let Some(reason) = crate::git_pending::root_not_clean(project_root)
    {
        return Err(RootNotClean {
            worktree: project_root.to_path_buf(),
            reason,
        }
        .into());
    }
    Ok(())
}

fn sync_project_once_with_scope(
    project_root: &Path,
    paths: &IndexPaths,
    scope: &ProjectScope,
    mut run: SyncRunOptions<'_>,
    enter_turn: bool,
    on_wait: impl FnMut(),
    mut on_progress: impl FnMut(usize, usize),
) -> Result<SyncOutcome> {
    sync_precheck(project_root, paths)?;
    // A child layer's sync re-anchors when asked, or under `reanchor = "auto"`
    // when the signal says the parent moved and the branch holds it.
    let due = (paths.is_child_layer() && !run.reanchor)
        .then(|| crate::layers::check_reanchor_due(project_root, paths))
        .flatten();
    run.reanchor = run.reanchor || (due.is_some() && scope.reanchor_auto);
    let outcome = sync_project_once_unchecked(
        project_root,
        paths,
        scope,
        run.clone(),
        enter_turn,
        on_wait,
        &mut on_progress,
    );
    if outcome.is_ok() && paths.is_child_layer() {
        crate::layers::note_reanchor_due(project_root, due.filter(|_| !run.reanchor));
    }
    outcome
}

/// [`sync_project_once_with_scope`] past its checks and its decision to
/// re-anchor.
fn sync_project_once_unchecked(
    project_root: &Path,
    paths: &IndexPaths,
    scope: &ProjectScope,
    run: SyncRunOptions<'_>,
    enter_turn: bool,
    on_wait: impl FnMut(),
    mut on_progress: impl FnMut(usize, usize),
) -> Result<SyncOutcome> {
    let options = &scope.options;
    let include = options.include.clone();
    let exclude = options.exclude.clone();
    let started = Instant::now();

    // CLASSIFY BEFORE MUTATING A ROW (frozen plan lines 557-565). The gate takes
    // the ONE outer exclusive lease, classifies under it, and either hands back
    // the incremental writer for a corroborated Current namespace or the
    // lease-retaining authorization that escalates to a forced full migration.
    // Future/Corrupt/unauthorized-Uninitialized fail here, before any byte moves.
    let _active = enter_turn
        .then(|| run.cancel.map(SyncCancellation::enter))
        .flatten();
    let reanchor = run.reanchor;
    match open_sync_writer(paths, run.cancel, run.wait_timeout, on_wait)? {
        SyncWriter::Incremental(mut store) => {
            let body = (|| {
                // In the sync's transaction, so the reset is published with
                // the rest of this sync, when it commits.
                if reanchor {
                    store.reanchor()?;
                }
                // Forget the git record before any row moves, and capture git
                // before the scan, so the record this sync writes is race-safe.
                crate::git_pending::forget(&store)?;
                let git_capture = GitIndexCapture::begin(project_root, options);
                let scan =
                    rem_graph_extract::engine::scan_project_with_stats(project_root, options)?;
                // Re-read whatever a new, retargeted or unrecorded link reaches,
                // so a same-stat file behind a moved link cannot keep its old
                // graph (#935).
                let rehash = RehashUnder::for_scan(&store, &scan.links)?;
                let mut candidates = scan.files;
                // Cold CLI sync has no watcher event list, so removals are found
                // by diffing tracked files against scan_project's current
                // in-scope set. This includes both physically absent files and
                // still-present files that a newly loaded
                // include/exclude/.gitignore rule moved out of scope. Both flow
                // through sync_one's forced-absent branch.
                let on_disk = candidates.iter().cloned().collect::<HashSet<_>>();
                let mut absent = Vec::new();
                for tracked in store.all_files()? {
                    if !on_disk.contains(&tracked.path) {
                        absent.push(tracked.path);
                    }
                }
                // `all_files` is ordered by path, but sort explicitly so the
                // appended tail is deterministic regardless of the query's
                // ordering.
                absent.sort();
                candidates.extend(absent);

                let outcome = sync_paths_with_store(
                    &mut store,
                    project_root,
                    candidates,
                    Some(&on_disk),
                    &rehash,
                    scope,
                    &include,
                    &exclude,
                    started,
                    on_progress,
                )?;
                record_followed_links(&store, &scan.links)?;
                if let Some(capture) = git_capture {
                    capture.record(&store, project_root, options, !scan.links.is_empty())?;
                }
                if reanchor {
                    for layer in store.lineage()? {
                        store.collect_dead_rows(layer)?;
                    }
                }
                Ok(outcome)
            })();
            fold_sync(store, project_root, options.max_file_size, body)
        }
        SyncWriter::MigrationRequired(authorization) => crate::migrate::migrate_project(
            project_root,
            paths,
            authorization,
            scope,
            started,
            &mut on_progress,
        ),
    }
}

/// What [`upgrade_outdated_index_once`] found under its exclusive lease.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutdatedUpgrade {
    /// A complete index an older extraction version built, rebuilt from source
    /// into the current namespace.
    Upgraded(SyncOutcome),
    /// Any other namespace, left untouched; the text says why.
    Skipped(String),
}

/// Rebuild a complete index an older extraction version built, and nothing
/// else: the upgrade a daemon runs before its startup gate.
///
/// The state gate classifies an older version's `building` and `current`
/// phases as `Outdated` (its `uninitialized` one is `Uninitialized`), and
/// `rem-graph sync` migrates both. An automatic upgrade must not undo an older
/// `uninit --force` or recreate a database someone removed, so this takes
/// ONE exclusive lease, reclassifies under it, and requires an `Outdated`
/// status whose authoritative slot records the `current` phase, no
/// uninitialized tombstone, and the database file. Only then does it run the
/// migration `sync` runs, under the same lease, so no writer can change the
/// namespace between the check and the rebuild.
pub fn upgrade_outdated_index_once(project_root: impl AsRef<Path>) -> Result<OutdatedUpgrade> {
    let project_root = project_root.as_ref();
    let paths = index_paths(project_root)?;
    let scope = ProjectScope::load(project_root, &paths)?;
    let started = Instant::now();
    let lease = IndexLease::acquire_exclusive_existing(
        &paths,
        Instant::now() + SYNC_LEASE_TIMEOUT,
        || false,
    )?;
    if let Some(reason) = not_a_complete_outdated_index(&paths)? {
        return Ok(OutdatedUpgrade::Skipped(reason));
    }
    match Store::open_for_write(&paths, lease, StoreWritePurpose::IncrementalSync)? {
        StoreWriteOpen::FullRebuildRequired(authorization) => crate::migrate::migrate_project(
            project_root,
            &paths,
            authorization,
            &scope,
            started,
            |_, _| {},
        )
        .map(OutdatedUpgrade::Upgraded),
        // The check above held this lease, so the gate classifies the same
        // `Outdated` namespace; any other answer is refused, not written.
        _ => bail!(
            "the index state gate did not authorize upgrading {}",
            paths.current_root().display()
        ),
    }
}

/// Why the namespace is not a complete index an older extraction version
/// built, or `None` when it is.
fn not_a_complete_outdated_index(paths: &IndexPaths) -> Result<Option<String>> {
    let classification = classify(paths);
    if !matches!(classification.status(), ExtractionStatus::Outdated { .. }) {
        return Ok(Some(format!("index state is {}", classification.status())));
    }
    let record = classification.authoritative().map(|slot| &slot.record);
    if record.and_then(|record| record.phase) != Some(StatePhase::Current) {
        return Ok(Some(format!(
            "the outdated index records phase {}, not {}",
            record.map_or("unknown", |record| record.phase_raw.as_str()),
            StatePhase::Current.as_wire()
        )));
    }
    match fs::symlink_metadata(paths.tombstone()) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Ok(_) => return Ok(Some("its uninitialized tombstone is present".to_string())),
        Err(error) => {
            return Err(error)
                .with_context(|| format!("inspecting {}", paths.tombstone().display()));
        }
    }
    match fs::symlink_metadata(paths.current_db()) {
        Ok(metadata) if metadata.file_type().is_file() => Ok(None),
        Ok(_) => Ok(Some("its database is not a regular file".to_string())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(Some("its database is missing".to_string()))
        }
        Err(error) => {
            Err(error).with_context(|| format!("inspecting {}", paths.current_db().display()))
        }
    }
}

/// One project's immutable configuration for ONE sync operation.
///
/// Loaded from the addressed project's resolved [`IndexPaths`] — its current-root
/// `config.toml` (scan/extract options) and current-root `rem-graph.json`
/// (extension overrides + Godot DSL fields). Nothing here reads a process-global
/// value, another project's index root, or the process working directory, so a
/// watcher, a direct sync, and a startup catch-up on different projects inside one
/// process each operate under their own settings.
pub(crate) struct ProjectScope {
    pub(crate) options: ExtractOptions,
    pub(crate) framework: FrameworkExtractionContext,
    /// `[layers] reanchor = "auto"`.
    pub(crate) reanchor_auto: bool,
}

impl ProjectScope {
    pub(crate) fn load(project_root: &Path, paths: &IndexPaths) -> Result<Self> {
        let config = Config::load_for_paths(None, paths)?;
        let (layers, warnings) = config.layers_settings();
        for warning in warnings {
            tracing::warn!("{warning}");
        }
        let extensions = ExtensionOverrides::load_for_paths(paths);
        let framework = FrameworkExtractionContext::new(
            project_root.to_string_lossy().into_owned(),
            GodotDslConfig::load_for_paths(paths),
        );
        Ok(Self {
            options: ExtractOptions::for_project(&config, extensions),
            framework,
            reanchor_auto: layers.reanchor == rem_graph_core::config::Reanchor::Auto,
        })
    }
}

/// What the state gate authorized for ONE sync.
enum SyncWriter {
    /// A corroborated `Current` namespace, open for incremental mutation under
    /// the retained exclusive lease. Boxed because the state gate already yields
    /// a boxed `Store`, so this variant stays the same size as the authorization.
    Incremental(Box<Store>),
    /// A namespace that cannot be updated file-by-file. The opaque authorization
    /// still owns the same exclusive lease, which the migration reuses.
    MigrationRequired(rem_graph_store::StoreWriteAuthorization),
}

pub(crate) fn index_paths(project_root: &Path) -> Result<IndexPaths> {
    Ok(IndexPaths::resolve(
        project_root,
        std::env::var(rem_graph_core::brand::ENV_DIR)
            .ok()
            .as_deref(),
    )?)
}

/// End one incremental sync. Its writes are one transaction, begun when its
/// store opened: a sync whose body and epoch end
/// succeeded commits them, which is when they all become visible together; a
/// failed one rolls every one of them back, so the index stays as it was
/// before the sync and the next sync starts from there. Either way the log is
/// then folded and the store closed. The body's error is the one reported.
fn fold_sync(
    mut store: Box<Store>,
    project_root: &Path,
    max_file_size: u64,
    body: Result<SyncOutcome>,
) -> Result<SyncOutcome> {
    // No log valve: an open transaction cannot be checkpointed, and its log
    // holds each page it changes once however often it changes it.
    let body = body.inspect(|_| {
        let start = Instant::now();
        crate::chunks::run_chunk_pass(&mut store, project_root, max_file_size, None);
        tracing::debug!(target: "sync_phase", project = %project_root.display(), phase = "chunk", us = start.elapsed().as_micros() as u64);
    });
    // The layer's epoch ends after the chunk pass, its last write, and only
    // for a body that succeeded: a failed one leaves the layer mid-sync.
    let finished = match &body {
        Ok(_) => indexed_head(&store, project_root)
            .and_then(|head| Ok(store.finish_epoch(head.as_deref())?))
            .map(drop),
        Err(_) => Ok(()),
    };
    // After the epoch ends, so the root's epoch does not move for it; still
    // in this sync's fold. A failure here does not fail the sync.
    if body.is_ok() && finished.is_ok() {
        remove_lost_layers(&store, project_root);
    }
    #[cfg(test)]
    tests::run_before_sync_fold_hook();
    let rolled_back = if body.is_err() || finished.is_err() {
        store.roll_back_sync_transaction()
    } else {
        Ok(())
    };
    let folded = rolled_back.and_then(|()| store.finish_current_mutation());
    let outcome = body?;
    finished?;
    folded?;
    Ok(outcome)
}

/// At the end of a root's sync, when `main` was just pulled and merged
/// branches are usually deleted: remove the leaf layers of branches git no
/// longer has (design S4, 3.5). Only a root that has children pays the git
/// call.
fn remove_lost_layers(store: &Store, project_root: &Path) {
    if store.layer() != rem_graph_core::index_paths::ROOT_LAYER {
        return;
    }
    let removed = store
        .is_pinned()
        .map_err(anyhow::Error::from)
        .and_then(|pinned| {
            if pinned {
                crate::layers::remove_lost_branch_leaves(store, project_root)
            } else {
                Ok(Vec::new())
            }
        });
    if let Err(error) = removed {
        tracing::warn!(%error, "sync: could not remove the layers of deleted branches");
    }
}

/// The commit a finished sync indexed (`layers.head`), found only for a layer
/// another layer pins: a child compares it with its own history to tell
/// whether re-anchoring is due. A pinned root synced only because its
/// worktree was clean (`sync_precheck`), so it needs no second `git status`.
fn indexed_head(store: &Store, project_root: &Path) -> Result<Option<String>> {
    if !store.is_pinned()? {
        return Ok(None);
    }
    let root = store.layer() == rem_graph_core::index_paths::ROOT_LAYER;
    Ok(crate::git_pending::clean_head(project_root, root))
}

/// Open the sync's writer. A `Current` store at the current schema is synced
/// under a shared lease and the sync lock ([`Store::open_for_sync`]): readers
/// never wait for it, nor it for them. Anything else takes the ONE outer
/// exclusive lease and classifies under it, as every other writer does; the
/// retained status decides policy, with no precheck-then-reclassify.
fn open_sync_writer(
    paths: &IndexPaths,
    cancel: Option<&SyncCancellation>,
    lease_timeout: Duration,
    on_wait: impl FnMut(),
) -> Result<SyncWriter> {
    if let Some(cancel) = cancel
        && cancel.is_cancelled()
    {
        bail!(
            "sync of {} was cancelled before acquiring the index lease",
            paths.current_root().display()
        );
    }
    let deadline = Instant::now() + lease_timeout;
    let cancelled = || cancel.is_some_and(SyncCancellation::is_cancelled);
    if let Some(store) = Store::open_for_sync_with_wait(paths, deadline, cancelled, on_wait)? {
        return Ok(SyncWriter::Incremental(store));
    }
    let lease = IndexLease::acquire_or_create_exclusive(paths, deadline, cancelled)?;
    match Store::open_for_write(paths, lease, StoreWritePurpose::IncrementalSync)? {
        StoreWriteOpen::Current(store) => Ok(SyncWriter::Incremental(store)),
        StoreWriteOpen::FullRebuildRequired(authorization) => {
            Ok(SyncWriter::MigrationRequired(authorization))
        }
        StoreWriteOpen::UninitContinuation(_) => {
            // The gate never returns this for an incremental sync; keep it a
            // typed refusal rather than an unreachable panic.
            bail!(
                "index namespace {} awaits an explicit `rem-graph init`",
                paths.current_root().display()
            )
        }
    }
}

pub fn sync_changed_paths(
    project_root: impl AsRef<Path>,
    db_path: impl AsRef<Path>,
    paths: impl IntoIterator<Item = impl AsRef<Path>>,
) -> Result<SyncOutcome> {
    sync_changed_paths_current_scope(project_root, db_path, paths, None)
}

/// Scoped sync under the addressed project's config as it exists at the start
/// of THIS operation. The watcher uses this path so queued events can never
/// re-admit a file that a newer config has excluded.
pub(crate) fn sync_changed_paths_cancellable(
    project_root: impl AsRef<Path>,
    db_path: impl AsRef<Path>,
    paths: impl IntoIterator<Item = impl AsRef<Path>>,
    cancel: &SyncCancellation,
) -> Result<SyncOutcome> {
    sync_changed_paths_current_scope(project_root, db_path, paths, Some(cancel))
}

fn sync_changed_paths_current_scope(
    project_root: impl AsRef<Path>,
    db_path: impl AsRef<Path>,
    changed: impl IntoIterator<Item = impl AsRef<Path>>,
    cancel: Option<&SyncCancellation>,
) -> Result<SyncOutcome> {
    let started = Instant::now();
    let project_root = project_root.as_ref();
    let db_path = db_path.as_ref();
    let paths = index_paths(project_root)?;
    sync_precheck(project_root, &paths)?;
    // The caller-supplied database must BE this project's resolved database.
    // Accepting any other path would let a watcher mutate a namespace the state
    // gate never classified, so a mismatch fails closed.
    if db_path != paths.current_db() {
        bail!(
            "incremental sync target {} is not the resolved database {}",
            db_path.display(),
            paths.current_db().display()
        );
    }

    // The addressed project's current config drives extraction and migration.
    // Reloading it for every incremental operation prevents a queued event from
    // re-admitting a file that a newer scope has excluded.
    let scope = ProjectScope::load(project_root, &paths)?;
    if paths.is_child_layer() {
        let due = crate::layers::check_reanchor_due(project_root, &paths);
        if due.is_some() && scope.reanchor_auto {
            // Re-anchoring hashes the whole tree, which a path sync does not.
            return sync_project_once_unchecked(
                project_root,
                &paths,
                &scope,
                SyncRunOptions {
                    reanchor: true,
                    wait_timeout: SYNC_LEASE_TIMEOUT,
                    cancel,
                },
                true,
                || {},
                |_, _| {},
            )
            .inspect(|_| crate::layers::note_reanchor_due(project_root, None));
        }
        let outcome =
            sync_changed_paths_in_scope(project_root, &paths, &scope, changed, cancel, started);
        if outcome.is_ok() {
            crate::layers::note_reanchor_due(project_root, due);
        }
        return outcome;
    }
    sync_changed_paths_in_scope(project_root, &paths, &scope, changed, cancel, started)
}

/// [`sync_changed_paths_current_scope`] past its checks.
fn sync_changed_paths_in_scope(
    project_root: &Path,
    paths: &IndexPaths,
    scope: &ProjectScope,
    changed: impl IntoIterator<Item = impl AsRef<Path>>,
    cancel: Option<&SyncCancellation>,
    started: Instant,
) -> Result<SyncOutcome> {
    let include = scope.options.include.clone();
    let exclude = scope.options.exclude.clone();

    // Same classify-before-mutate gate as the cold full sync: a Current namespace
    // stays incremental, while Missing/Outdated/recoverable Building escalate to a
    // forced migration under the SAME retained exclusive lease.
    let _active = cancel.map(SyncCancellation::enter);
    match open_sync_writer(paths, cancel, SYNC_LEASE_TIMEOUT, || {})? {
        SyncWriter::Incremental(mut store) => {
            let body_start = Instant::now();
            let body = (|| {
                // Rows change only for these paths, so the git record stays
                // valid once they are in its always-reclassified set (#1878).
                // That is written before the first row moves.
                let changed = changed
                    .into_iter()
                    .map(|path| path.as_ref().to_path_buf())
                    .collect::<Vec<_>>();
                let normalizer = WatchPolicy::new(project_root);
                let requested = changed
                    .iter()
                    .filter_map(|path| normalizer.normalize_relative(path))
                    .collect::<BTreeSet<_>>();
                crate::git_pending::extend_for_incremental(
                    &store,
                    project_root,
                    &scope.options,
                    &requested,
                )?;
                sync_paths_with_store(
                    &mut store,
                    project_root,
                    changed,
                    None,
                    &RehashUnder::default(),
                    scope,
                    &include,
                    &exclude,
                    started,
                    |_, _| {},
                )
            })();
            tracing::debug!(target: "sync_phase", project = %project_root.display(), phase = "body", us = body_start.elapsed().as_micros() as u64, ok = body.is_ok());
            fold_sync(store, project_root, scope.options.max_file_size, body)
        }
        SyncWriter::MigrationRequired(authorization) => crate::migrate::migrate_project(
            project_root,
            paths,
            authorization,
            scope,
            started,
            |_, _| {},
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_paths_with_store(
    store: &mut Store,
    project_root: &Path,
    paths: impl IntoIterator<Item = impl AsRef<Path>>,
    scanned: Option<&HashSet<String>>,
    rehash: &RehashUnder,
    scope: &ProjectScope,
    include: &[String],
    exclude: &[String],
    started: std::time::Instant,
    mut on_progress: impl FnMut(usize, usize),
) -> Result<SyncOutcome> {
    let policy = WatchPolicy::with_config(
        project_root,
        &scope.options.ignore_dirs,
        &scope.options.ignore_paths,
        include,
        exclude,
    )
    .with_extension_overrides(Arc::clone(&scope.options.extensions));
    let mut outcome = SyncOutcome::default();
    let mut changed = false;
    let mut seen = HashSet::new();

    let mut dependent_sites = BTreeMap::new();
    let mut dependent_fallbacks = BTreeSet::new();
    let mut reindexed = HashSet::new();
    let mut changed_names = ChangedNames::default();
    // An index without the module-surface marker was built before the rows
    // existed, or a sync failed after its first mutation: this sync
    // reconciles every JavaScript-family file, even with nothing changed.
    let surface_bootstrap = crate::module_surfaces::needs_bootstrap(store)?;
    // The same for the C/C++ dependents of changed type declarations: every
    // C/C++ file is re-resolved once (W4-CPP-04).
    let cpp_bootstrap = crate::cpp_dependents::needs_bootstrap(store)?;
    // And for the Java files whose resolution reads other files' heads and
    // packages: every Java file is re-resolved once (W4-JVM-01).
    let java_bootstrap = crate::java_heads::needs_bootstrap(store)?;
    let kotlin_bootstrap = crate::kotlin_surfaces::needs_bootstrap(store)?;
    let scala_bootstrap = crate::scala_surfaces::needs_bootstrap(store)?;
    let csharp_bootstrap = crate::csharp_surfaces::needs_bootstrap(store)?;
    let member_bootstrap = crate::member_surfaces::needs_bootstrap(store)?;
    let ruby_bootstrap = crate::ruby_heads::needs_bootstrap(store)?;
    let cfml_bootstrap = crate::cfml_heads::needs_bootstrap(store)?;
    let swift_bootstrap = crate::swift_heads::needs_bootstrap(store)?;
    let objc_bootstrap = crate::objc_heads::needs_bootstrap(store)?;
    let go_bootstrap = crate::go_heads::needs_bootstrap(store)?;
    let solidity_bootstrap = crate::solidity_heads::needs_bootstrap(store)?;
    // And for the Rust files writing a path receiver whose type came or
    // went: every Rust file is re-resolved once (W4-RS-03).
    let rust_bootstrap = crate::rust_receivers::needs_bootstrap(store)?;
    // And for the PHP files whose calls walk other files' class heads:
    // every PHP file is re-resolved once (W4-PHP-01).
    let php_bootstrap = crate::php_heads::needs_bootstrap(store)?;
    // And for the calls through a class name whose walk reads other files'
    // class heads: every file such a walk reads is re-resolved once (W5-07).
    let class_heads_bootstrap = crate::class_heads::needs_bootstrap(store)?;
    // And for the PHP, Pascal and CFML references retried by a name in any
    // case: every file of those languages is re-resolved once (W4-PHP-03).
    let case_bootstrap = crate::case_folded::needs_bootstrap(store)?;
    // And for the Lua files whose calls read other files' locals and module
    // exports: every Lua file is re-resolved once (W4-LUA-01). A rebuild for
    // an unreadable row starts with the marker current, and a sync with
    // nothing changed never withdraws it: withdraw it before anything
    // changes, so one stopping partway leaves the next to rebuild again.
    let lua_bootstrap = crate::lua_modules::needs_bootstrap(store)?;
    if lua_bootstrap {
        crate::lua_modules::withdraw_marker(store)?;
    }
    // And for the R calls of a base function's name whose binding's line a
    // failed sync may have changed: every R file is re-resolved once
    // (W4-R-01).
    let r_bootstrap = crate::r_bindings::needs_bootstrap(store)?;
    // And for the Dart files whose bare calls read other files' class heads:
    // every Dart file is re-resolved once (W4-DART-01). A rebuild for an
    // unreadable row starts with the marker current: withdraw it before
    // anything changes.
    let dart_bootstrap = crate::dart_heads::needs_bootstrap(store)?;
    if dart_bootstrap {
        crate::dart_heads::withdraw_marker(store)?;
    }
    // And for the Dart names and imports that read other files' directives:
    // every Dart file is re-resolved once (W4-DART-02).
    let dart_library_bootstrap = crate::dart_libraries::needs_bootstrap(store)?;
    if dart_library_bootstrap {
        crate::dart_libraries::withdraw_marker(store)?;
    }

    // And for the control files resolution reads (W5-06): every file of the
    // three kinds is re-resolved once. Read here, before a change withdraws
    // the marker.
    let control_bootstrap = crate::control_inputs::needs_bootstrap(store)?;
    // Whether an unchanged dependent's stored references stand in for its
    // extraction this sync (W5-09e), read before a change withdraws the
    // marker.
    let stored_refs_marker =
        crate::resolved_refs::valid_marker(store, &scope.options, &scope.framework)?;

    // A Shopify theme whose marker came or went reclassifies its JSON
    // templates and moves the references its Liquid files make (W4-LIQ-01):
    // the templates join the paths, which the pass below keeps or drops as
    // the scan would.
    let shopify_bootstrap = crate::shopify_themes::needs_bootstrap(store)?;
    let mut paths = paths
        .into_iter()
        .map(|path| path.as_ref().to_path_buf())
        .collect::<Vec<_>>();
    let requested = paths
        .iter()
        .filter_map(|path| policy.normalize_relative(path))
        .collect::<Vec<_>>();
    let shopify = crate::shopify_themes::theme_refresh(
        store,
        project_root,
        requested.iter().map(String::as_str),
        shopify_bootstrap,
    )?;
    paths.extend(shopify.json_paths.iter().map(std::path::PathBuf::from));
    #[cfg(test)]
    if tests::FAIL_AFTER_SHOPIFY_REFRESH.with(std::cell::Cell::get) {
        bail!("injected sync failure after the theme lane's refresh");
    }
    let total = paths.len();
    for (done, path) in paths.into_iter().enumerate() {
        let Some(relative) = policy.normalize_relative(path.as_path()) else {
            outcome.files_ignored += 1;
            on_progress(done + 1, total);
            continue;
        };
        if !seen.insert(relative.clone()) {
            on_progress(done + 1, total);
            continue;
        }
        outcome.files_checked += 1;
        // A full sync reconciles against the scan it just ran, so the scan alone
        // decides scope, exactly as for `index --force`. The watch policy is
        // stricter on purpose (it never watches `.cache`, a top-level
        // `.rem-graph-*` directory, and the other watch-only defaults), so it may
        // only judge the paths an incremental sync was handed.
        let in_scope = match scanned {
            Some(scanned) => scanned.contains(&relative),
            None => policy.should_handle_file(&relative),
        };
        if !in_scope && store.file_by_path(&relative)?.is_none() {
            outcome.files_ignored += 1;
            on_progress(done + 1, total);
            continue;
        }
        if sync_one(
            project_root,
            store,
            &relative,
            scope,
            rehash,
            &mut outcome,
            &mut dependent_sites,
            &mut dependent_fallbacks,
            &mut changed_names,
            !in_scope,
            false,
        )? {
            changed = true;
            reindexed.insert(relative);
        }
        on_progress(done + 1, total);
    }

    // What resolution reads of the control files (W5-06), compared once the
    // paths are processed and before any lane reads the changes: a kind that
    // moved re-resolves its files whole below, and a framework that came or
    // went re-extracts every file now, so the lanes see those files too.
    let control = crate::control_inputs::check(
        store,
        project_root,
        scanned.is_some(),
        control_bootstrap,
        &requested,
        &changed_names.membership,
    )?;
    if control.any() {
        changed_names.begin_mutation(store)?;
    }
    // The pubspec manifests the Dart library model reads (W5-06), compared
    // with their rows once the paths are processed: when they moved, the
    // Dart lane compares the sync's two states, each with its own.
    let dart_manifests_touched = scanned.is_some()
        || requested
            .iter()
            .any(|path| crate::dart_libraries::is_pubspec_path(path))
        || changed_names
            .added_files
            .iter()
            .chain(&changed_names.removed_files)
            .any(|path| path.ends_with(".dart"));
    let pubspecs =
        crate::dart_libraries::pubspec_check(store, project_root, dart_manifests_touched)?;
    if pubspecs.moved() {
        changed_names.begin_mutation(store)?;
    }
    let any_bootstrap = surface_bootstrap
        || cpp_bootstrap
        || java_bootstrap
        || kotlin_bootstrap
        || scala_bootstrap
        || csharp_bootstrap
        || member_bootstrap
        || ruby_bootstrap
        || cfml_bootstrap
        || swift_bootstrap
        || objc_bootstrap
        || go_bootstrap
        || solidity_bootstrap
        || rust_bootstrap
        || php_bootstrap
        || class_heads_bootstrap
        || case_bootstrap
        || lua_bootstrap
        || r_bootstrap
        || dart_bootstrap
        || dart_library_bootstrap
        || shopify_bootstrap
        || !shopify.moved.is_empty();
    // A sync with nothing to do detects no framework: the frameworks read
    // their control files (`package.json`, the Tauri markers), which are the
    // JS kind's inputs, and the sources a changed file brings.
    let block = changed
        || any_bootstrap
        || control.any()
        || pubspecs.moved()
        || crate::control_inputs::frameworks_unchecked(store)?;
    let mut resolver = ReferenceResolver::new(project_root.to_string_lossy())
        .with_max_file_size(scope.options.max_file_size);
    let mut frameworks = Vec::new();
    let mut frameworks_changed = false;
    if block {
        {
            let context = resolver.store_context(store);
            resolver.initialize(&context);
        }
        frameworks = resolver.framework_names();
        frameworks_changed = crate::control_inputs::frameworks_changed(store, &frameworks)?;
    }
    if frameworks_changed {
        changed_names.begin_mutation(store)?;
        crate::control_inputs::withdraw_frameworks_marker(store)?;
        for file in store.all_files()? {
            if reindexed.contains(&file.path) || changed_names.removed_files.contains(&file.path) {
                continue;
            }
            if sync_one(
                project_root,
                store,
                &file.path,
                scope,
                rehash,
                &mut outcome,
                &mut dependent_sites,
                &mut dependent_fallbacks,
                &mut changed_names,
                false,
                true,
            )? {
                reindexed.insert(file.path);
            }
        }
    }

    if block {
        note_python_global_readers(
            project_root,
            store,
            scope,
            &reindexed,
            &mut changed_names,
            &mut dependent_sites,
            &mut dependent_fallbacks,
        )?;
        note_python_fixture_readers(
            project_root,
            store,
            &reindexed,
            &changed_names,
            &mut dependent_sites,
            &mut dependent_fallbacks,
        )?;
        // What other files read from a changed JavaScript-family module's
        // text no node records (W4a-F3): the files resolving through it, up
        // the barrels that forward it, re-resolve whole.
        let surfaces = crate::module_surfaces::note_surface_changes(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.js_surfaces,
            &reindexed,
            !changed_names.added_files.is_empty()
                || !changed_names.removed_files.is_empty()
                || control
                    .changed
                    .contains(&crate::control_inputs::ControlKind::Js),
            surface_bootstrap,
        )?;
        for file in &surfaces.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        changed_names.note_all(surfaces.names.iter().cloned());
        // What C/C++ resolution in an unchanged file read from a changed
        // file's text: its same-stem header, or the aliases and class heads
        // an alias lookup walks (W4-CPP-04), or the namespace aliases and
        // macros a qualified name reads (W4-CPP-07).
        let namespaces = crate::cpp_namespace_rows::namespace_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.cpp.namespaces,
            &reindexed,
            cpp_bootstrap,
        )?;
        for file in changed_names.cpp.dependent_files(
            store,
            project_root,
            scope.options.max_file_size,
            &reindexed,
            cpp_bootstrap,
            &namespaces.names,
        )? {
            dependent_sites.remove(&file);
            dependent_fallbacks.insert(file);
        }
        // What Java resolution in an unchanged file read from a changed
        // file: the heads its scope walks pass through, the packages its
        // imports are from (W4-JVM-01).
        let java = crate::java_heads::java_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.java,
            &reindexed,
            &changed_names.removed_files,
            java_bootstrap,
        )?;
        for file in &java.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        // And Kotlin's: the heads its walks pass through, the receivers its
        // lambdas run on, the project-wide receiver types and a Gradle
        // script's owners (W4-JVM-03).
        let kotlin = crate::kotlin_surfaces::kotlin_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.kotlin,
            &reindexed,
            &changed_names.removed_files,
            kotlin_bootstrap,
        )?;
        for file in &kotlin.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        changed_names.note_all(kotlin.names.iter().cloned());
        // And Scala's: the heads and package objects its walks pass through,
        // and what a candidate's own text says of it (W4-SC-01).
        let scala = crate::scala_surfaces::scala_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.scala,
            &reindexed,
            &changed_names.removed_files,
            scala_bootstrap,
        )?;
        for file in &scala.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        changed_names.note_all(scala.names.iter().cloned());
        // And C#'s: the `global using`s of a project's files, the heads a
        // nested type is reached through, and owners that flipped between a
        // type and a namespace (W4-CS-01).
        let csharp = crate::csharp_surfaces::csharp_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.csharp,
            &reindexed,
            &changed_names.removed_files,
            csharp_bootstrap,
        )?;
        for file in &csharp.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        changed_names.note_all(csharp.names.iter().cloned());
        // And what a C#, Java or Kotlin call through a declared member reads
        // of the classes it inherits (W4-CS-03).
        let members = crate::member_surfaces::member_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.members,
            &reindexed,
            &changed_names.removed_files,
            member_bootstrap,
        )?;
        for file in &members.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        // And what a bare Ruby call reads of the classes and modules its
        // class inherits and mixes in (W4-RB-01).
        let ruby = crate::ruby_heads::ruby_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.ruby,
            &reindexed,
            &changed_names.removed_files,
            ruby_bootstrap,
        )?;
        for file in &ruby.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        // And what a bare CFML call in a component reads of the components
        // its `extends` chain reaches (W4-CF-01).
        let cfml = crate::cfml_heads::cfml_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.cfml,
            &reindexed,
            &changed_names.removed_files,
            cfml_bootstrap,
        )?;
        for file in &cfml.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        // And what a bare Solidity call reads of the `is` clauses of the
        // contracts its chain reaches (W4-SOL-01).
        let solidity = crate::solidity_heads::solidity_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.solidity,
            &reindexed,
            &changed_names.removed_files,
            solidity_bootstrap,
        )?;
        for file in &solidity.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        for affected in &solidity.sites {
            if !dependent_fallbacks.contains(&affected.file_path) {
                merge_dependent_site(
                    &mut dependent_sites,
                    &mut dependent_fallbacks,
                    affected.clone(),
                );
            }
        }
        // And what a section or snippet reference in a Shopify theme's file
        // reads of the theme's markers (W4-LIQ-01).
        for file in shopify.liquid_files(store)? {
            if !reindexed.contains(&file) {
                dependent_sites.remove(&file);
                dependent_fallbacks.insert(file);
            }
        }
        // And what a Swift type reference reads of the type declarations'
        // heads: extension or not, and the supertypes they name (W4-SW-01).
        let swift = crate::swift_heads::swift_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.swift,
            &reindexed,
            &changed_names.removed_files,
            swift_bootstrap,
        )?;
        for file in &swift.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        changed_names.note_all(swift.names.iter().cloned());
        // And what a message to `self` or `super`, an untyped receiver and a
        // typed local read of the Objective-C classes' heads and properties'
        // declared types (W4-SW-04).
        let objc = crate::objc_heads::objc_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.objc,
            &reindexed,
            &changed_names.removed_files,
            objc_bootstrap,
        )?;
        for file in &objc.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        changed_names.note_all(objc.names.iter().cloned());
        // And what a Go call reads of the type declarations its receiver's
        // type and fields reach: embeddings and field types (W4-GO-01).
        let go = crate::go_heads::go_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.go,
            &reindexed,
            &changed_names.removed_files,
            go_bootstrap,
        )?;
        for file in &go.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        changed_names.note_all(go.names.iter().cloned());
        // And what a PHP call through `$this`, `self`, `static` or `parent`,
        // or through a receiver named after a class, reads of the ancestry's
        // heads: `extends` and trait `use`s (W4-PHP-01).
        let php = crate::php_heads::php_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.php,
            &reindexed,
            &changed_names.removed_files,
            php_bootstrap,
        )?;
        for file in &php.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        for affected in &php.sites {
            merge_dependent_site(
                &mut dependent_sites,
                &mut dependent_fallbacks,
                affected.clone(),
            );
        }
        let moved_names: Vec<String> = php.moved_names.iter().cloned().collect();
        for affected in store.reference_sites_of_edges_to_named_targets(&moved_names)? {
            if !reindexed.contains(&affected.file_path) {
                merge_dependent_site(&mut dependent_sites, &mut dependent_fallbacks, affected);
            }
        }
        changed_names.note_all(php.names.iter().cloned());
        // What a call through a class name reads of the heads its walk climbs
        // (upstream #2180, W5-07): the edges to the methods the walk through a
        // changed head can reach re-resolve at their sites, in either file, and
        // the calls parked through a receiver below it are retried.
        let class_heads = crate::class_heads::class_head_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.class_heads,
            &reindexed,
            &changed_names.removed_files,
            class_heads_bootstrap,
        )?;
        for file in &class_heads.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        for affected in &class_heads.sites {
            merge_dependent_site(
                &mut dependent_sites,
                &mut dependent_fallbacks,
                affected.clone(),
            );
        }
        let head_target_names: Vec<String> = class_heads.names.iter().cloned().collect();
        for affected in store
            .reference_sites_of_edges_to_named_targets(&head_target_names)?
            .into_iter()
            .chain(store.reference_sites_of_same_file_edges_to_named_targets(&head_target_names)?)
        {
            if !reindexed.contains(&affected.file_path) {
                merge_dependent_site(&mut dependent_sites, &mut dependent_fallbacks, affected);
            }
        }
        // What a bare Dart call reads of the class heads of a changed file's
        // types, and a core method name of an extension's `on` type
        // (W4-DART-01).
        let dart = crate::dart_heads::dart_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.dart,
            &reindexed,
            &changed_names.removed_files,
            dart_bootstrap,
        )?;
        for file in &dart.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        for affected in &dart.sites {
            merge_dependent_site(
                &mut dependent_sites,
                &mut dependent_fallbacks,
                affected.clone(),
            );
        }
        changed_names.note_all(dart.names.iter().cloned());
        // What a Dart member read or a call on a typed receiver in an
        // unchanged file read of a changed file's heads, and the members it
        // waited for (W4-DART-03). Both ride on the Dart heads marker.
        for affected in crate::dart_heads::typed_receiver_sites(
            store,
            &changed_names.dart,
            &reindexed,
            &changed_names.removed_files,
        )? {
            if !dependent_fallbacks.contains(&affected.file_path) {
                merge_dependent_site(&mut dependent_sites, &mut dependent_fallbacks, affected);
            }
        }
        for affected in crate::dart_heads::new_member_sites(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.dart,
            &reindexed,
            &changed_names.removed_files,
        )? {
            if !dependent_fallbacks.contains(&affected.file_path) {
                merge_dependent_site(&mut dependent_sites, &mut dependent_fallbacks, affected);
            }
        }
        // What a Dart name or import in an unchanged file read of a changed
        // file's directives: its library's parts, its exports, its imports
        // (W4-DART-02).
        let dart_libraries = crate::dart_libraries::dart_library_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.dart_libraries,
            &changed_names.dart,
            &changed_names.added_files,
            &reindexed,
            &changed_names.removed_files,
            &pubspecs,
            dart_library_bootstrap,
        )?;
        for file in &dart_libraries.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        for affected in &dart_libraries.sites {
            if !dependent_fallbacks.contains(&affected.file_path) {
                merge_dependent_site(
                    &mut dependent_sites,
                    &mut dependent_fallbacks,
                    affected.clone(),
                );
            }
        }
        changed_names.note_all(dart_libraries.names.iter().cloned());
        // What a later link of a Dart call chain in an unchanged file read of
        // a changed file's declarations, or of a library's visibility: by the
        // names its file writes, or through a declaration naming one
        // (W4-DART-03b). A bootstrap of the Dart or member rows re-resolves
        // every Dart file already.
        let dart_chains = if dart_bootstrap || member_bootstrap {
            Vec::new()
        } else {
            crate::dart_chains::chain_refresh(
                store,
                project_root,
                scope.options.max_file_size,
                &changed_names.members,
                &dart_libraries.names,
                &changed_names.dart,
                &reindexed,
                &changed_names.removed_files,
            )?
        };
        for affected in dart_chains {
            if !dependent_fallbacks.contains(&affected.file_path) {
                merge_dependent_site(&mut dependent_sites, &mut dependent_fallbacks, affected);
            }
        }
        // What a Dart call through an import prefix in an unchanged file
        // waits for: a top-level declaration of its member's name the prefix
        // brings in (W4-DART-03d). A bootstrap of the Dart, member or library
        // rows re-resolves every Dart file already.
        if !(dart_bootstrap || member_bootstrap || dart_library_bootstrap) {
            for affected in crate::dart_libraries::prefixed_call_sites(
                store,
                &changed_names.dart_libraries,
                &changed_names.candidates,
                &reindexed,
                &changed_names.removed_files,
            )? {
                if !dependent_fallbacks.contains(&affected.file_path) {
                    merge_dependent_site(&mut dependent_sites, &mut dependent_fallbacks, affected);
                }
            }
        }
        // What a Lua call in an unchanged file read of a changed one: which
        // names it declares `local`, what its module hands out (W4-LUA-01).
        let lua = crate::lua_modules::lua_refresh(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.lua,
            &changed_names.any,
            &reindexed,
            &changed_names.removed_files,
            lua_bootstrap,
        )?;
        for file in &lua.files {
            dependent_sites.remove(file);
            dependent_fallbacks.insert(file.clone());
        }
        changed_names.note_all(lua.names.iter().cloned());
        // A CamelCase path receiver is an outside type unless the project
        // declares a type, trait or alias of its name (upstream #2177): the
        // unchanged Rust files writing a name that came or went as a
        // receiver re-resolve the references written through it.
        let receiver_dependents = crate::rust_receivers::receiver_dependents(
            store,
            project_root,
            scope.options.max_file_size,
            &changed_names.rust_receiver_types,
            &reindexed,
            &changed_names.removed_files,
        )?;
        if r_bootstrap {
            for file in
                crate::r_bindings::every_r_file(store, &reindexed, &changed_names.removed_files)?
            {
                dependent_sites.remove(&file);
                dependent_fallbacks.insert(file);
            }
        }
        if case_bootstrap {
            for file in crate::case_folded::every_case_insensitive_file(
                store,
                &reindexed,
                &changed_names.removed_files,
            )? {
                dependent_sites.remove(&file);
                dependent_fallbacks.insert(file);
            }
        }
        if rust_bootstrap || changed_names.rust_pub_use_changed {
            for file in crate::rust_receivers::every_rust_file(
                store,
                &reindexed,
                &changed_names.removed_files,
            )? {
                dependent_sites.remove(&file);
                dependent_fallbacks.insert(file);
            }
        }
        // What a changed Python import statement re-exports moves for its
        // module's importers without any node of those names changing.
        if !changed_names.python_imports.is_empty() {
            let context = rem_graph_resolve::StoreResolutionContext::new(
                store,
                project_root.to_string_lossy(),
            )
            .with_max_file_size(scope.options.max_file_size);
            for (file, statement) in &changed_names.python_imports {
                changed_names.any.extend(
                    rem_graph_resolve::import_resolver::python_reexported_names(
                        file, statement, &context,
                    ),
                );
            }
        }
        let name_list: Vec<String> = changed_names.any.iter().cloned().collect();
        for affected in store.reference_sites_of_edges_to_named_targets(&name_list)? {
            if !reindexed.contains(&affected.file_path) {
                merge_dependent_site(&mut dependent_sites, &mut dependent_fallbacks, affected);
            }
        }
        // A PHP, Pascal or CFML reference reaches a target by its name in any
        // case (upstream #2141's pre-filter, then the case-insensitive match),
        // so a touched name moves the edges to its namesakes in other cases
        // too, in either file (W4-PHP-03).
        for affected in store.reference_sites_of_edges_to_folded_targets(
            &rem_graph_resolve::CASE_INSENSITIVE_LANGUAGES,
            &name_list,
        )? {
            if !reindexed.contains(&affected.file_path) {
                merge_dependent_site(&mut dependent_sites, &mut dependent_fallbacks, affected);
            }
        }
        let candidate_list: Vec<String> = changed_names.candidates.iter().cloned().collect();
        for affected in
            store.reference_sites_of_same_file_edges_to_named_targets(&candidate_list)?
        {
            if !reindexed.contains(&affected.file_path) {
                merge_dependent_site(&mut dependent_sites, &mut dependent_fallbacks, affected);
            }
        }
        // #2392 — an import names a file, a folder or a namespace, which the
        // name lookup never matches: the parked imports an added file or a
        // changed file's namespace can satisfy send their files down the
        // whole-file lane, so they resolve as a fresh index resolves them.
        let (path_keys, module_names) = changed_names.import_retry_keys();
        for parked in
            store.retryable_failed_imports(&path_keys, &module_names, IMPORT_RETRY_CEILING)?
        {
            if !reindexed.contains(&parked.file_path) {
                dependent_fallbacks.insert(parked.file_path);
            }
        }
        // W5-06 — a control input that moved re-resolves every file of its
        // kind whole.
        for file in crate::control_inputs::files_of(store, &control.changed)? {
            if !reindexed.contains(&file) {
                dependent_sites.remove(&file);
                dependent_fallbacks.insert(file);
            }
        }
        // #2450 — and so do the importers of an edited module whose statement
        // holds a binding the import did not resolve (read in `sync_one`).
        for importer in std::mem::take(&mut changed_names.binding_importers) {
            if !reindexed.contains(&importer) {
                dependent_fallbacks.insert(importer);
            }
        }
        #[cfg(test)]
        if tests::FAIL_BEFORE_FRAMEWORK_REFS.with(std::cell::Cell::get) {
            bail!("injected sync failure before the changed files' framework references");
        }
        // Re-run framework per-file extract for reindexed files whose framework
        // nodes/refs were dropped on re-extraction (upstream tree-sitter.ts:4796-4819).
        if resolver.has_framework_resolvers() {
            let reindexed_files: Vec<String> = reindexed.iter().cloned().collect();
            resolver.extract_and_persist_frameworks_with(
                store,
                &reindexed_files,
                &scope.framework,
                &scope.options.extensions,
            )?;
        }
        let (scope_sites, fallback_files, retained) = refresh_dependent_refs(
            project_root,
            store,
            scope,
            &resolver,
            &dependent_sites,
            &dependent_fallbacks,
            &receiver_dependents,
            &reindexed,
            stored_refs_marker.is_some(),
        )?;
        let mut scope_files = reindexed.clone();
        scope_files.extend(fallback_files);
        #[cfg(test)]
        if tests::FAIL_BEFORE_RESOLUTION.with(std::cell::Cell::get) {
            bail!("injected sync failure before resolution");
        }
        // The class-head rows were current when the sync began (no
        // bootstrap): a class head of a file it did not change is read from
        // its row, not its file (W5-08).
        if !class_heads_bootstrap {
            resolver.trust_recorded_class_heads(
                reindexed
                    .iter()
                    .chain(&changed_names.removed_files)
                    .cloned()
                    .collect(),
            );
        }
        // A qualified reference (`util::double/1`) is retried by its whole
        // name too, however many share its tail (W5-05).
        let mut retry_names = changed_names.any.clone();
        retry_names.extend(changed_names.qualified.iter().cloned());
        resolver.resolve_refreshed_sites_and_persist(
            store,
            &scope_files,
            &scope_sites,
            &retry_names,
            retained,
        )?;
        // Cross-file framework finalization on every sync (upstream index.ts:464).
        resolver.run_post_extract(store)?;
        // Last: the surface and namespace rows, then the markers the first
        // mutation withdrew.
        surfaces.write_rows(store)?;
        namespaces.write_rows(store)?;
        java.write_rows(store)?;
        kotlin.write_rows(store)?;
        scala.write_rows(store)?;
        csharp.write_rows(store)?;
        members.write_rows(store)?;
        ruby.write_rows(store)?;
        cfml.write_rows(store)?;
        solidity.write_rows(store)?;
        shopify.write_row(store, project_root)?;
        swift.write_rows(store)?;
        objc.write_rows(store)?;
        go.write_rows(store)?;
        php.write_rows(store)?;
        class_heads.write_rows(store)?;
        control.write_rows(store)?;
        crate::control_inputs::write_frameworks(store, &frameworks)?;
        dart.write_rows(store)?;
        dart_libraries.write_rows(store)?;
        lua.write_rows(store)?;
        crate::module_surfaces::finish_bootstrap(store)?;
        crate::cpp_dependents::write_marker(store)?;
        crate::java_heads::write_marker(store)?;
        crate::kotlin_surfaces::write_marker(store)?;
        crate::scala_surfaces::write_marker(store)?;
        crate::csharp_surfaces::write_marker(store)?;
        crate::member_surfaces::write_marker(store)?;
        crate::ruby_heads::write_marker(store)?;
        crate::cfml_heads::write_marker(store)?;
        crate::solidity_heads::write_marker(store)?;
        crate::shopify_themes::write_marker(store)?;
        crate::swift_heads::write_marker(store)?;
        crate::objc_heads::write_marker(store)?;
        crate::go_heads::write_marker(store)?;
        crate::rust_receivers::write_marker(store)?;
        crate::php_heads::write_marker(store)?;
        crate::class_heads::write_marker(store)?;
        crate::control_inputs::write_marker(store)?;
        crate::case_folded::write_marker(store)?;
        crate::lua_modules::write_marker(store)?;
        crate::r_bindings::write_marker(store)?;
        crate::dart_heads::write_marker(store)?;
        crate::dart_libraries::write_marker(store)?;
        crate::resolved_refs::restore_marker(
            store,
            &scope.options,
            &scope.framework,
            stored_refs_marker.as_deref(),
        )?;
    }

    // Orphan sweep (#1187, upstream index.ts:645-682): a full-index resolution
    // pass killed mid-run leaves the refs it never reached parked in
    // unresolved_refs and sets the incomplete-resolution marker. The scoped
    // incremental pass above only revisits changed files' refs, so those orphaned
    // call edges stay missing until a full re-index. When the marker is present —
    // INCLUDING on a no-change sync — grind the whole table down with the batched
    // resolver, which heals the wedged index and clears the marker on success. A
    // healthy index (marker absent) skips this entirely, so an ordinary sync is
    // byte-for-byte unchanged.
    if store.is_resolution_incomplete()? {
        let stats = sweep_orphaned_refs(project_root, store, scope.options.max_file_size)?;
        outcome.pending_refs_processed = stats.total;
        outcome.pending_refs_resolved = stats.resolved;
        outcome.pending_refs_unresolved = stats.unresolved;
    }

    outcome.duration_ms = started.elapsed().as_millis();
    let mut changed_paths: Vec<String> = reindexed.into_iter().collect();
    changed_paths.sort();
    outcome.changed_records = Some(changed_records(store, &changed_paths)?);
    outcome.changed_paths = changed_paths;
    outcome.control_paths = Some(crate::control_inputs::recorded_paths(store)?);
    Ok(outcome)
}

/// Each of `paths` with its file row in `store` (`None` once removed), in
/// order: what [`SyncOutcome::changed_records`] carries.
pub(crate) fn changed_records(
    store: &Store,
    paths: &[String],
) -> Result<Vec<(String, Option<FileRecord>)>> {
    paths
        .iter()
        .map(|path| Ok((path.clone(), store.file_by_path(path)?)))
        .collect()
}

/// Rebuild only the affected source-site groups of unchanged dependent files,
/// WITHOUT deleting their nodes.
///
/// An affected file F is either a one-hop dependent of a changed file (it had a
/// resolved edge INTO a changed file, cascade-deleted when that file's nodes
/// went) or a file whose refs resolve to a symbol whose name's node-set changed
/// (so the resolution confidence or chosen target may differ now). In both cases
/// F's content is unchanged on disk, so F's nodes, `contains` edges, and incoming
/// edges are already identical to a full index and must NOT be touched — deleting
/// F's nodes would cascade away the edges INTO F and force the same recovery for
/// F's own dependents (an unbounded closure on hub symbols). So F's nodes stay
/// and only its references are read again: the stored ones while the marker
/// holds (W5-09e), otherwise an in-memory extraction merging base and framework
/// refs. Every captured site is refreshed as one indivisible sibling group;
/// unrelated edges and unresolved row ids stay untouched. A NULL historical edge
/// coordinate or a captured site with no fresh ref upgrades that file to the
/// correctness-first whole-file fallback, which still preserves nodes,
/// `contains` edges, and incoming edges. The returned site lane plus
/// fallback-file lane are resolved against the final graph.
#[allow(clippy::too_many_arguments)]
fn refresh_dependent_refs(
    project_root: &Path,
    store: &mut Store,
    scope: &ProjectScope,
    resolver: &ReferenceResolver,
    dependent_sites: &BTreeMap<String, BTreeSet<ReferenceSite>>,
    fallback_files: &BTreeSet<String>,
    receiver_names: &BTreeMap<String, BTreeSet<String>>,
    already_reindexed: &HashSet<String>,
    stored_refs: bool,
) -> Result<(
    BTreeSet<ReferenceSite>,
    HashSet<String>,
    Vec<rem_graph_core::types::UnresolvedRef>,
)> {
    let dependents = dependent_sites
        .keys()
        .chain(fallback_files)
        .chain(receiver_names.keys())
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut refreshed_sites = BTreeSet::new();
    let mut refreshed_files = HashSet::new();
    let mut replacements = Vec::new();
    let dependents = dependents
        .into_iter()
        .filter(|relative| !already_reindexed.contains(relative))
        .filter(|relative| project_root.join(relative).exists())
        .collect::<Vec<_>>();
    // An unchanged dependent's stored references are its last extraction's
    // while the marker holds (W5-09e), unless a framework's extraction of it
    // reads other files (`project.godot`); the rest are extracted.
    let from_store =
        |relative: &str| stored_refs && !resolver.framework_extraction_reads_other_files(relative);
    // Each dependent's extraction reads only its own file and the project
    // scope, so they run in parallel; the store is updated below in the
    // dependents' order, the first error in that order stopping it, as one
    // file after another did.
    let mut extracted: HashMap<String, Result<Vec<rem_graph_core::types::UnresolvedRef>>> =
        dependents
            .iter()
            .filter(|relative| !from_store(relative))
            .collect::<Vec<_>>()
            .into_par_iter()
            .map(|relative| {
                let refs = extract_dependent_refs(project_root, relative, scope, resolver);
                (relative.clone(), refs)
            })
            .collect();
    for relative in dependents {
        // A dependent refreshed at its sites alone reads the stored references
        // there; one going whole, or read for its Rust receivers, all of them.
        let site_only =
            !fallback_files.contains(&relative) && !receiver_names.contains_key(&relative);
        let (refs, scoped) = match extracted.remove(&relative) {
            Some(refs) => (refs?, false),
            None => match dependent_sites.get(&relative).filter(|_| site_only) {
                Some(sites) => (store.stored_refs_at_sites(sites)?, true),
                None => (store.stored_refs_of_file(&relative)?, false),
            },
        };
        let sites = dependent_sites.get(&relative);
        let needs_fallback = fallback_files.contains(&relative)
            || sites.is_some_and(|sites| {
                sites.iter().any(|site| {
                    !refs
                        .iter()
                        .any(|reference| reference_matches_site(reference, site))
                })
            });
        #[cfg(test)]
        tests::note_dependent_refresh(&relative, from_store(&relative), needs_fallback);
        if needs_fallback {
            // A read scoped to the sites holds only theirs; the whole file
            // goes back with every reference it has.
            let refs = if scoped {
                store.stored_refs_of_file(&relative)?
            } else {
                refs
            };
            replacements.push(ResolutionReplacement::File {
                file_path: relative.clone(),
                refs,
            });
            refreshed_files.insert(relative);
            continue;
        }
        // The sites of the references written through a Rust receiver whose
        // type came or went (W4-RS-03) join the file's dependent sites.
        let mut site_set: BTreeSet<ReferenceSite> = sites.cloned().unwrap_or_default();
        if let Some(names) = receiver_names.get(&relative) {
            site_set.extend(
                refs.iter()
                    .filter(|reference| {
                        crate::rust_receivers::is_written_through(&reference.reference_name, names)
                    })
                    .map(|reference| ReferenceSite {
                        from_node_id: reference.from_node_id.clone(),
                        line: reference.line,
                        col: reference.col,
                    }),
            );
        }
        if site_set.is_empty() {
            continue;
        }
        let selected = refs
            .into_iter()
            .filter(|reference| {
                site_set
                    .iter()
                    .any(|site| reference_matches_site(reference, site))
            })
            .collect::<Vec<_>>();
        let site_list = site_set.iter().cloned().collect::<Vec<_>>();
        replacements.push(ResolutionReplacement::Sites {
            sites: site_list,
            refs: selected,
        });
        refreshed_sites.extend(site_set);
    }
    // Every dependent's new state in one transaction: a commit per file cost
    // more than the writes themselves (W5-09a). Each dependent's references
    // were read before any of them changed, and no replacement touches
    // another file's rows.
    let retained = store.prepare_resolution_refresh(&replacements)?;
    Ok((refreshed_sites, refreshed_files, retained))
}

fn extract_dependent_refs(
    project_root: &Path,
    relative: &str,
    scope: &ProjectScope,
    resolver: &ReferenceResolver,
) -> Result<Vec<rem_graph_core::types::UnresolvedRef>> {
    let result = extract_file_with_options(project_root, relative, &scope.options)?;
    let framework = resolver.collect_framework_extraction_with(
        &[relative.to_string()],
        &scope.framework,
        &scope.options.extensions,
    );
    let node_ids = result
        .nodes
        .iter()
        .chain(&framework.nodes)
        .map(|node| node.id.as_str())
        .collect::<HashSet<_>>();
    let mut refs = result.unresolved_references;
    refs.extend(framework.unresolved_references);
    refs.retain(|reference| node_ids.contains(reference.from_node_id.as_str()));
    Ok(refs)
}

fn reference_matches_site(
    reference: &rem_graph_core::types::UnresolvedRef,
    site: &ReferenceSite,
) -> bool {
    reference.from_node_id == site.from_node_id
        && reference.line == site.line
        && reference.col == site.col
}

fn merge_dependent_site(
    dependent_sites: &mut BTreeMap<String, BTreeSet<ReferenceSite>>,
    fallback_files: &mut BTreeSet<String>,
    affected: FileReferenceSite,
) {
    match affected.site {
        Some(site) if !fallback_files.contains(&affected.file_path) => {
            dependent_sites
                .entry(affected.file_path)
                .or_default()
                .insert(site);
        }
        Some(_) => {}
        None => {
            dependent_sites.remove(&affected.file_path);
            fallback_files.insert(affected.file_path);
        }
    }
}

/// Grind the whole `unresolved_refs` table with the batched resolver to heal an
/// index whose full-resolution pass was interrupted (#1187 marker set). The
/// batched pass re-arms and clears the marker itself, so on success the index is
/// no longer flagged partial. Framework per-file extract is re-run first so any
/// framework refs an interrupted run never re-injected are present for the sweep.
fn sweep_orphaned_refs(
    project_root: &Path,
    store: &mut Store,
    max_file_size: u64,
) -> Result<rem_graph_resolve::ResolutionStats> {
    let mut resolver =
        ReferenceResolver::new(project_root.to_string_lossy()).with_max_file_size(max_file_size);
    {
        let context = resolver.store_context(store);
        resolver.initialize(&context);
    }
    // Framework extraction must not run in the sweep. The marker is set only
    // inside the batched resolver, which runs AFTER a full index has already
    // persisted its framework `unresolved_refs`, so those rows are present in the
    // DB by the time the marker exists. Re-extracting them would re-inject
    // duplicate rows (`unresolved_refs` has no UNIQUE constraint), which
    // accumulate across interrupt→heal cycles and diverge from `index --force`.
    // Re-resolving the existing rows alone heals the interrupted pass byte-equal.
    let result = resolver.resolve_and_persist_batched(store, ORPHAN_SWEEP_BATCH_ROWS)?;
    resolver.run_post_extract(store)?;
    Ok(result.stats)
}

/// Batch size for the #1187 orphan sweep, matching the CLI full-index batch
/// (`RESOLVE_BATCH_ROWS`) so a healed index is byte-equal to `index --force`.
const ORPHAN_SWEEP_BATCH_ROWS: usize = 5_000;

#[cfg(test)]
pub(crate) fn default_db_path(project_root: &Path) -> Result<PathBuf> {
    Ok(rem_graph_core::IndexPaths::resolve(
        project_root,
        std::env::var(rem_graph_core::brand::ENV_DIR)
            .ok()
            .as_deref(),
    )?
    .current_db())
}

#[allow(clippy::too_many_arguments)]
fn sync_one(
    project_root: &Path,
    store: &mut Store,
    relative: &str,
    scope: &ProjectScope,
    rehash: &RehashUnder,
    outcome: &mut SyncOutcome,
    dependent_sites: &mut BTreeMap<String, BTreeSet<ReferenceSite>>,
    dependent_fallbacks: &mut BTreeSet<String>,
    changed_names: &mut ChangedNames,
    force_absent: bool,
    force_reextract: bool,
) -> Result<bool> {
    let full = project_root.join(relative);
    // One stat serves as both the existence check and the (mtime, size) source.
    let metadata = match (!force_absent).then(|| fs::metadata(&full)) {
        Some(Ok(metadata)) if metadata.is_file() => metadata,
        _ => {
            return remove_tracked_file(
                store,
                relative,
                outcome,
                dependent_sites,
                dependent_fallbacks,
                changed_names,
            );
        }
    };

    let stored = store.file_by_path(relative)?;

    // Pre-filter: a tracked file whose on-disk (mtime, size) BOTH match the
    // stored record is almost-certainly unchanged, so skip the read+SHA256.
    // CORRECTNESS: this is a pre-filter only. Any mtime/size difference, and
    // every new/untracked file, falls through to the content-hash gate below,
    // which stays authoritative — keeping the DB byte-identical to `index
    // --force`. (The equivalence tests edit file content, which changes size
    // and/or mtime, so they correctly fall through and reindex.)
    if !force_reextract
        && let Some(file) = &stored
        && file.size == metadata.len() as i64
        && file.modified_at == modified_millis(&metadata)
        && !rehash.covers(relative)
    {
        outcome.files_skipped_unchanged += 1;
        return Ok(false);
    }

    let (metadata, source) = read_source_file(&full, relative, scope.options.max_file_size)
        .with_context(|| format!("read {}", full.display()))?;
    // A file that became a video clip named `.ts` is no longer source: it leaves
    // the index like a deletion, and an untracked one is ignored (#1910).
    let Some(hash_input) = source.hash_input() else {
        return remove_tracked_file(
            store,
            relative,
            outcome,
            dependent_sites,
            dependent_fallbacks,
            changed_names,
        );
    };
    let content_hash = hash_content(&hash_input);
    let added = stored.is_none();
    let c_family_before = stored
        .as_ref()
        .is_some_and(|file| crate::cpp_dependents::is_c_family(file.language));
    let namespace_row_before = stored
        .as_ref()
        .is_some_and(|file| crate::cpp_namespace_rows::is_row_file(relative, file.language));
    // Authoritative content gate, port of the upstream hash gate in
    // `upstream extraction/index.ts:1326-1337,1465-1483`.
    if !force_reextract
        && stored
            .as_ref()
            .is_some_and(|file| file.content_hash == content_hash)
    {
        // The stat pre-filter above missed (a touched file, or a child layer
        // that inherits the row): remember this tree's stat so the next sync
        // skips the hash.
        store.record_file_stat(relative, metadata.len() as i64, modified_millis(&metadata))?;
        outcome.files_skipped_unchanged += 1;
        return Ok(false);
    }
    let language_before = stored.as_ref().map(|file| file.language);

    changed_names.begin_mutation(store)?;
    let mut importers = BTreeSet::new();
    for dependent in store.reference_sites_dependent_on_file(relative)? {
        importers.insert(dependent.file_path.clone());
        merge_dependent_site(dependent_sites, dependent_fallbacks, dependent);
    }
    // #2450 — an importer whose statement of this module holds a binding
    // the import did not resolve (`W` of `import { Widget as W } from
    // './widgets/Widget'`, parked or matched by its name) may bind to what
    // the edit gives the module. Read here: re-extraction drops the old
    // nodes, and the edges into them with them.
    if !added {
        changed_names
            .binding_importers
            .extend(store.importers_with_unbound_bindings(relative)?);
    }
    let language_after = detect_language_of(relative, &source, &scope.options.extensions);
    // Which files a control file's readers start from (W5-06).
    if language_before != Some(language_after) {
        changed_names.membership.push((
            relative.to_string(),
            language_before,
            Some(language_after),
        ));
    }
    let c_family_after = crate::cpp_dependents::is_c_family(language_after);
    let c_family = c_family_after || c_family_before;
    changed_names.cpp.before_change(store, relative, c_family)?;
    // What the namespace tables read of the file's text (W4-CPP-07).
    let namespace_row =
        namespace_row_before || crate::cpp_namespace_rows::is_row_file(relative, language_after);
    if namespace_row {
        changed_names
            .cpp
            .namespaces
            .before_change(store, relative)?;
    }
    reextract_into_store(
        store,
        relative,
        scope,
        changed_names,
        (&metadata, &source, content_hash),
    )?;
    changed_names
        .cpp
        .after_change(store, relative, c_family, c_family_after)?;
    if namespace_row {
        changed_names.cpp.namespaces.after_change(
            relative,
            crate::cpp_namespace_rows::scan_of(relative, language_after, &source),
        );
    }
    if let Some(change) = changed_names.js_surfaces.get_mut(relative) {
        change.importers.extend(importers.iter().cloned());
        change.added = added;
    }
    if let Some(change) = changed_names.python_files.get_mut(relative) {
        change.importers.extend(importers);
    }
    if added {
        changed_names.added_files.insert(relative.to_string());
    }
    outcome.files_reindexed += 1;
    Ok(true)
}

/// Drop `relative`'s record when it is tracked, collecting what its removal
/// invalidates; count it as ignored otherwise.
fn remove_tracked_file(
    store: &mut Store,
    relative: &str,
    outcome: &mut SyncOutcome,
    dependent_sites: &mut BTreeMap<String, BTreeSet<ReferenceSite>>,
    dependent_fallbacks: &mut BTreeSet<String>,
    changed_names: &mut ChangedNames,
) -> Result<bool> {
    let Some(stored) = store.file_by_path(relative)? else {
        outcome.files_ignored += 1;
        return Ok(false);
    };
    changed_names.begin_mutation(store)?;
    changed_names
        .membership
        .push((relative.to_string(), Some(stored.language), None));
    let mut importers = BTreeSet::new();
    for dependent in store.reference_sites_dependent_on_file(relative)? {
        importers.insert(dependent.file_path.clone());
        merge_dependent_site(dependent_sites, dependent_fallbacks, dependent);
    }
    let c_family = crate::cpp_dependents::is_c_family(stored.language);
    changed_names.cpp.before_change(store, relative, c_family)?;
    if crate::cpp_namespace_rows::is_row_file(relative, stored.language) {
        changed_names
            .cpp
            .namespaces
            .before_change(store, relative)?;
        changed_names.cpp.namespaces.after_change(relative, None);
    }
    changed_names.note_removed(node_names_in_file(store, relative)?);
    let old_nodes = store.nodes_by_file_path(relative)?;
    changed_names.note_qualified(&old_nodes);
    changed_names.rust_receiver_types.extend(
        old_nodes
            .iter()
            .filter(|node| crate::rust_receivers::is_receiver_type(node))
            .map(|node| node.name.clone()),
    );
    if !rust_pub_use_statements(&old_nodes).is_empty() {
        changed_names.rust_pub_use_changed = true;
    }
    changed_names.removed_files.insert(relative.to_string());
    if rem_graph_resolve::module_surface::has_module_surface(relative, stored.language) {
        let change = changed_names
            .js_surfaces
            .entry(relative.to_string())
            .or_default();
        change.old = crate::module_surfaces::old_row(store, relative)?;
        change.new = None;
        change.removed = true;
        change.importers.extend(importers.iter().cloned());
        change.note_nodes(&old_nodes);
    }
    let statements = python_import_statements(&old_nodes);
    changed_names.python_imports.extend(
        statements
            .iter()
            .map(|statement| (relative.to_string(), statement.clone())),
    );
    if old_nodes
        .iter()
        .any(|node| node.language == Language::Python)
    {
        let change = changed_names
            .python_files
            .entry(relative.to_string())
            .or_default();
        change.old_globals.extend(python_module_globals(&old_nodes));
        change.statements.extend(statements);
        change.importers.extend(importers);
        note_python_fixture_holders(change, &old_nodes);
    }
    changed_names.java.note(store, relative, &old_nodes, None)?;
    changed_names
        .kotlin
        .note(store, relative, &old_nodes, None)?;
    changed_names
        .scala
        .note(store, relative, &old_nodes, None)?;
    changed_names
        .csharp
        .note(store, relative, &old_nodes, None)?;
    changed_names.members.note(store, relative, None)?;
    changed_names.ruby.note(store, relative, None)?;
    changed_names.cfml.note(store, relative, &old_nodes, None)?;
    changed_names.solidity.note(store, relative, None)?;
    changed_names
        .swift
        .note(store, relative, &old_nodes, None)?;
    changed_names.objc.note(store, relative, None)?;
    changed_names.go.note(store, relative, None)?;
    changed_names.php.note(store, relative, &old_nodes, None)?;
    changed_names.class_heads.note(store, relative, None)?;
    changed_names.lua.note(store, relative, None)?;
    changed_names.dart.note(store, relative, None)?;
    changed_names.dart_libraries.note(store, relative, None)?;
    delete_unresolved_refs_by_file(store, relative)?;
    store.delete_file_record(relative)?;
    changed_names
        .cpp
        .after_change(store, relative, c_family, false)?;
    outcome.files_removed += 1;
    Ok(true)
}

/// The text of every Rust `pub use` / `pub(...) use` re-export among `nodes`.
fn rust_pub_use_statements(nodes: &[Node]) -> BTreeSet<String> {
    nodes
        .iter()
        .filter(|node| node.kind == NodeKind::Import && node.language == Language::Rust)
        .filter_map(|node| node.signature.as_deref())
        .filter(|sig| {
            sig.trim_start()
                .strip_prefix("pub")
                .is_some_and(|rest| rest.starts_with('(') || rest.starts_with(char::is_whitespace))
        })
        .map(str::to_string)
        .collect()
}

/// The text of every Python import statement among `nodes`.
fn python_import_statements(nodes: &[Node]) -> BTreeSet<String> {
    nodes
        .iter()
        .filter(|node| node.kind == NodeKind::Import && node.language == Language::Python)
        .filter_map(|node| node.signature.clone())
        .collect()
}

/// The names of the Python module globals among `nodes`: variables and
/// constants no class or function of the file holds.
fn python_module_globals(nodes: &[Node]) -> BTreeSet<String> {
    nodes
        .iter()
        .filter(|node| {
            node.language == Language::Python
                && matches!(node.kind, NodeKind::Variable | NodeKind::Constant)
                && !nodes.iter().any(|scope| {
                    matches!(
                        scope.kind,
                        NodeKind::Class | NodeKind::Function | NodeKind::Method
                    ) && scope.start_line <= node.start_line
                        && scope.end_line >= node.start_line
                })
        })
        .map(|node| node.name.clone())
        .collect()
}

/// What `nodes` held of a file's pytest fixtures before a change: its
/// top-level functions and its `pytest_plugins` value.
fn note_python_fixture_holders(change: &mut PythonFileChange, nodes: &[Node]) {
    for node in nodes {
        if node.language != Language::Python || node.qualified_name.contains("::") {
            continue;
        }
        if node.kind == NodeKind::Function {
            change.old_functions.insert(node.name.clone());
        }
        if matches!(node.kind, NodeKind::Variable | NodeKind::Constant)
            && node.name == "pytest_plugins"
        {
            change.old_plugins.extend(node.signature.clone());
        }
    }
}

/// The top-level functions of the Python file `file` in the store.
fn python_top_level_functions(store: &Store, file: &str) -> Result<BTreeSet<String>> {
    Ok(store
        .nodes_by_file_path(file)?
        .into_iter()
        .filter(|node| {
            node.language == Language::Python
                && node.kind == NodeKind::Function
                && !node.qualified_name.contains("::")
        })
        .map(|node| node.name)
        .collect())
}

/// Pytest fixture parameters (upstream #2228): a test's parameter is the
/// class its in-reach fixture returns, read from the fixture's body and from
/// the conftests' plugin lists, which no node records. A changed
/// `conftest.py` reaches the tests under its directory with its own
/// functions and those of the modules it pulls in, before or after the
/// change; a changed module a conftest pulls in reaches the tests under that
/// conftest. Every function there with a parameter named like one of those
/// functions has all its reference sites refreshed.
fn note_python_fixture_readers(
    project_root: &Path,
    store: &Store,
    reindexed: &HashSet<String>,
    changed_names: &ChangedNames,
    dependent_sites: &mut BTreeMap<String, BTreeSet<ReferenceSite>>,
    dependent_fallbacks: &mut BTreeSet<String>,
) -> Result<()> {
    use rem_graph_resolve::python_globals::{
        conftest_plugged_modules, parameter_names, quoted_module_files,
    };
    let is_conftest = |file: &str| file == "conftest.py" || file.ends_with("/conftest.py");
    let dir_of = |file: &str| {
        file.rsplit_once('/')
            .map_or(String::new(), |(dir, _)| dir.to_string())
    };
    let names_module =
        |file: &str, module: &str| file == module || file.ends_with(&format!("/{module}"));
    // (directory the fixtures reach, the fixture names).
    let mut reaches: Vec<(String, BTreeSet<String>)> = Vec::new();
    let mut files: Option<Vec<String>> = None;
    let mut conftests: Option<Vec<(String, Vec<String>)>> = None;
    for (file, change) in &changed_names.python_files {
        let mut names: BTreeSet<String> = change.old_functions.clone();
        names.extend(python_top_level_functions(store, file)?);
        if is_conftest(file) {
            let mut plugged = BTreeSet::new();
            for statement in &change.statements {
                plugged.extend(conftest_plugged_modules(statement));
            }
            for value in &change.old_plugins {
                plugged.extend(quoted_module_files(value));
            }
            if let Ok(text) = fs::read_to_string(project_root.join(file)) {
                plugged.extend(conftest_plugged_modules(&text));
            }
            if !plugged.is_empty() {
                let all = match &files {
                    Some(all) => all,
                    None => files.insert(
                        store
                            .all_files()?
                            .into_iter()
                            .map(|record| record.path)
                            .collect(),
                    ),
                };
                for path in all {
                    if plugged.iter().any(|module| names_module(path, module)) {
                        names.extend(python_top_level_functions(store, path)?);
                    }
                }
            }
            if !names.is_empty() {
                reaches.push((dir_of(file), names));
            }
            continue;
        }
        // Resolution takes a decorator spelled `fixture` (`@pytest.fixture`,
        // `@fixture` imported from anywhere) as a fixture, never asking what
        // the module imports, so every changed module a conftest pulls in is
        // followed.
        if names.is_empty() {
            continue;
        }
        let pluggers = match &conftests {
            Some(pluggers) => pluggers,
            None => {
                let all = match &files {
                    Some(all) => all,
                    None => files.insert(
                        store
                            .all_files()?
                            .into_iter()
                            .map(|record| record.path)
                            .collect(),
                    ),
                };
                let found = all
                    .iter()
                    .filter(|path| is_conftest(path))
                    .map(|path| {
                        let plugged = fs::read_to_string(project_root.join(path))
                            .map(|text| conftest_plugged_modules(&text))
                            .unwrap_or_default();
                        (path.clone(), plugged)
                    })
                    .collect();
                conftests.insert(found)
            }
        };
        for (conftest, plugged) in pluggers {
            if plugged.iter().any(|module| names_module(file, module)) {
                reaches.push((dir_of(conftest), names.clone()));
            }
        }
    }
    if reaches.is_empty() {
        return Ok(());
    }
    let readers: Vec<String> = store
        .python_callable_signatures()?
        .into_iter()
        .filter(|(_, file, signature)| {
            if reindexed.contains(file) {
                return false;
            }
            let parameters = parameter_names(signature);
            reaches.iter().any(|(dir, names)| {
                (dir.is_empty() || file.starts_with(&format!("{dir}/")))
                    && parameters.iter().any(|name| names.contains(name))
            })
        })
        .map(|(id, _, _)| id)
        .collect();
    for found in store.reference_sites_from_nodes(&readers)? {
        merge_dependent_site(dependent_sites, dependent_fallbacks, found);
    }
    Ok(())
}

/// Method values that read through a Python module global (upstream #2291
/// a): its type is read from its module's assignments and from other
/// modules' writes, which no node records. For every changed Python file,
/// the modules it declares or can write a global of are read: the
/// unresolved method values through a global the type can now come from are
/// retried by name, and the resolved ones through any global it had are
/// refreshed by site, in the module and in its importers.
fn note_python_global_readers(
    project_root: &Path,
    store: &Store,
    scope: &ProjectScope,
    reindexed: &HashSet<String>,
    changed_names: &mut ChangedNames,
    dependent_sites: &mut BTreeMap<String, BTreeSet<ReferenceSite>>,
    dependent_fallbacks: &mut BTreeSet<String>,
) -> Result<()> {
    use rem_graph_resolve::python_globals::{
        imported_module_files, module_globals, names_through_global, reads_through_global,
        typable_module_globals,
    };
    if changed_names.python_files.is_empty() {
        return Ok(());
    }
    let context =
        rem_graph_resolve::StoreResolutionContext::new(store, project_root.to_string_lossy())
            .with_max_file_size(scope.options.max_file_size);
    let mut names = BTreeSet::new();
    let mut sites = Vec::new();
    // Each reader's lines, split once: a hub module has many sites per reader,
    // and finding a site's line by walking the file from its top for each one
    // made this pass quadratic in the reader's length.
    let mut sources: BTreeMap<String, Option<Vec<String>>> = BTreeMap::new();
    for (file, change) in &changed_names.python_files {
        let mut modules =
            imported_module_files(file, change.statements.iter().map(String::as_str), &context);
        modules.insert(file.clone());
        for module in modules {
            let typable = typable_module_globals(&module, &context);
            let mut globals = typable.clone();
            let mut readers = BTreeSet::new();
            if module == *file {
                globals.extend(module_globals(&module, &context));
                globals.extend(change.old_globals.iter().cloned());
                readers.extend(change.importers.iter().cloned());
            } else {
                readers.extend(
                    store
                        .reference_sites_dependent_on_file(&module)?
                        .into_iter()
                        .map(|site| site.file_path),
                );
            }
            if globals.is_empty() {
                continue;
            }
            readers.insert(module.clone());
            let readers: Vec<String> = readers
                .into_iter()
                .filter(|reader| !reindexed.contains(reader))
                .collect();
            if readers.is_empty() {
                continue;
            }
            if !typable.is_empty() {
                for reference in store.unresolved_refs_by_files(&readers)? {
                    if reference.is_function_ref
                        && reference.language == Language::Python
                        && names_through_global(&reference.reference_name, &typable)
                    {
                        names.insert(reference.reference_name);
                    }
                }
            }
            for found in store.function_ref_sites_in_files(&readers)? {
                let Some(site) = &found.site else {
                    sites.push(found);
                    continue;
                };
                let lines = sources.entry(found.file_path.clone()).or_insert_with(|| {
                    fs::read_to_string(project_root.join(&found.file_path))
                        .ok()
                        .map(|source| source.lines().map(str::to_owned).collect())
                });
                let before = lines.as_deref().and_then(|lines| {
                    let line = lines.get(usize::try_from(site.line).ok()?.checked_sub(1)?)?;
                    line.get(..usize::try_from(site.col).ok()?)
                });
                if before.is_none_or(|before| reads_through_global(before, &globals)) {
                    sites.push(found);
                }
            }
        }
    }
    changed_names.any.extend(names);
    for found in sites {
        if !reindexed.contains(&found.file_path) {
            merge_dependent_site(dependent_sites, dependent_fallbacks, found);
        }
    }
    Ok(())
}

/// Re-extract `relative` from the bytes `sync_one` already read and hashed, so
/// the record, its hash and its symbols all describe one read of the file.
fn reextract_into_store(
    store: &mut Store,
    relative: &str,
    scope: &ProjectScope,
    changed_names: &mut ChangedNames,
    (metadata, source, content_hash): (&fs::Metadata, &SourceText, String),
) -> Result<()> {
    let result = rem_graph_extract::engine::extraction_of(relative, source, &scope.options, |_| {});
    let hash_input = source.hash_input().unwrap_or_default();
    let node_ids = result
        .nodes
        .iter()
        .map(|node| node.id.as_str())
        .collect::<HashSet<_>>();
    let refs = result
        .unresolved_references
        .into_iter()
        .filter(|reference| node_ids.contains(reference.from_node_id.as_str()))
        .collect::<Vec<_>>();
    let file = FileRecord {
        path: relative.to_string(),
        content_hash,
        language: detect_language_of(relative, source, &scope.options.extensions),
        size: metadata.len() as i64,
        modified_at: modified_millis(metadata),
        indexed_at: now_millis(),
        node_count: result
            .nodes
            .iter()
            .filter(|node| node.file_path == relative)
            .count() as i64,
        errors: result.errors,
        generated: detect_generated_file(relative, &hash_input),
    };

    // A name's resolution outcomes (confidence, chosen target) depend on the set
    // of nodes carrying that name. A node id present before but not after, or
    // vice versa, touches its name; so does a node that keeps its id but changes
    // anything else resolution reads, such as an added `export`
    // (`ChangedNames::note_candidates`). Editing the tail of a file (no line
    // shift for earlier symbols) therefore contributes no names, keeping the
    // re-resolve scope minimal.
    //
    // A PHP node whose id changed only because it moved is the exception
    // (W4-PHP-01): every fact another file's resolution reads of a PHP
    // declaration is in its node or in the `php_heads` rows, which the PHP
    // lane compares, so it changes nothing elsewhere. The edges into this file
    // re-resolve through `reference_sites_dependent_on_file` above, and a
    // reference in another file reads this file's candidates' positions only
    // to order them among themselves (`order_candidates`): its id touches its
    // name only when the order of that name's nodes in this file changed too
    // (upstream likewise pairs a re-indexed file's old and new nodes by
    // identity and keeps the edges whose target only moved,
    // `pairReindexedNodes`). A Dart import node is the other exception
    // (W4-DART-02): no resolution reads one, since a Dart `import`, `export`
    // or `part` links the file its URI names and no name binds an import
    // node, while its URI, when written as a bare file name, names every file
    // of that name (an `import 'internals.dart';` moving one line down
    // re-resolved riverpod's 112 imports of its `internals.dart` files).
    // A moved TypeScript, TSX, JavaScript or JSX node is exempt on the same
    // ground. What another file's resolution reads of such a declaration
    // beyond its node is read through the node's own line range (a value's
    // initializer, a callee's returned keys, a store action, a class head,
    // type parameters), so a move changes nothing those reads see; an edit of
    // that text which keeps the node's key touches no name with or without a
    // move, as a tail edit never has. The rest is a whole-file fact of an
    // import's target (a default export), whose importers re-resolve with the
    // edges into this file. Vue, Svelte and Astro add template text and keep
    // touching. Other languages read declaration text no node records (a C
    // function's `static`), so their moved nodes still touch.
    let old_nodes = store.nodes_by_file_path(relative)?;
    let old_ids: HashSet<(&str, &str)> = old_nodes
        .iter()
        .map(|node| (node.id.as_str(), node.name.as_str()))
        .collect();
    let new_ids: HashSet<(&str, &str)> = result
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node.name.as_str()))
        .collect();
    let order_before = positioned_candidate_keys(&old_nodes);
    let order_after = positioned_candidate_keys(&result.nodes);
    let touched_when_moved: HashSet<&str> = old_nodes
        .iter()
        .chain(&result.nodes)
        .filter(|node| {
            !matches!(
                node.language,
                Language::Php
                    | Language::TypeScript
                    | Language::Tsx
                    | Language::JavaScript
                    | Language::Jsx
            ) && !(node.language == Language::Dart && node.kind == NodeKind::Import)
        })
        .map(|node| node.name.as_str())
        .collect();
    for (_, name) in old_ids.symmetric_difference(&new_ids) {
        if touched_when_moved.contains(*name) || order_before.get(*name) != order_after.get(*name) {
            changed_names.any.insert((*name).to_string());
        }
    }
    changed_names.note_candidates(&old_nodes, &result.nodes);
    // What other files' Java resolution reads of this one's text and
    // packages, before and after (W4-JVM-01).
    changed_names.java.note(
        store,
        relative,
        &old_nodes,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names.kotlin.note(
        store,
        relative,
        &old_nodes,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names.scala.note(
        store,
        relative,
        &old_nodes,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names.csharp.note(
        store,
        relative,
        &old_nodes,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names.members.note(
        store,
        relative,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names.ruby.note(
        store,
        relative,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names.cfml.note(
        store,
        relative,
        &old_nodes,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names.solidity.note(
        store,
        relative,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names.swift.note(
        store,
        relative,
        &old_nodes,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names.objc.note(
        store,
        relative,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names.go.note(
        store,
        relative,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names.php.note(
        store,
        relative,
        &old_nodes,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names.class_heads.note(
        store,
        relative,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names.lua.note(
        store,
        relative,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names.dart.note(
        store,
        relative,
        Some((file.language, source, &result.nodes)),
    )?;
    changed_names
        .dart_libraries
        .note(store, relative, Some((file.language, source)))?;
    // An R call of a base function's name skips a data binding of it unless
    // the binding's line holds a function (upstream #2239), and that line is
    // read from source, which no node records: a changed R file touches the
    // names it binds that way, before the change and after it (W4-R-01).
    changed_names.note_all(
        rem_graph_resolve::r_scope::r_base_bindings(&old_nodes)
            .chain(rem_graph_resolve::r_scope::r_base_bindings(&result.nodes))
            .collect::<Vec<_>>(),
    );
    // No name in another file resolves into a minified script (upstream
    // #2204), and that verdict is read from the script's text: a script that
    // was or is generated can flip it with every node where it was, so all of
    // its names are touched and the refs naming them resolve afresh.
    let stored = store.file_by_path(relative)?;
    let was_generated = stored.as_ref().is_some_and(|stored| stored.generated);
    // A JavaScript-family module's surface is read from its text, which is
    // gone after this (W4a-F3): keep the row it had and the surface it has.
    if rem_graph_resolve::module_surface::has_module_surface(relative, file.language)
        || stored.as_ref().is_some_and(|stored| {
            rem_graph_resolve::module_surface::has_module_surface(relative, stored.language)
        })
    {
        let change = changed_names
            .js_surfaces
            .entry(relative.to_string())
            .or_default();
        change.old = crate::module_surfaces::old_row(store, relative)?;
        change.new =
            crate::module_surfaces::surface_of(relative, file.language, source, &result.nodes);
        change.note_nodes(old_nodes.iter().chain(&result.nodes));
    }
    if is_minifiable_script(relative) && (was_generated || file.generated) {
        changed_names.note_all(
            old_nodes
                .iter()
                .chain(&result.nodes)
                .map(|node| node.name.clone()),
        );
    }
    // A C# extension method is reached through the `this` type and the
    // namespace its declaration reads (W3-05c), which no node records: a file
    // that declares one touches its method names, so the calls naming them
    // resolve afresh.
    if file.language == Language::CSharp && declares_csharp_extension_method(&hash_input) {
        changed_names.note_all(
            old_nodes
                .iter()
                .chain(&result.nodes)
                .filter(|node| node.kind == NodeKind::Method)
                .map(|node| node.name.clone()),
        );
    }
    for node in &result.nodes {
        if matches!(node.kind, NodeKind::Namespace | NodeKind::Module) {
            changed_names
                .module_names
                .insert(node.qualified_name.clone());
            changed_names.module_names.insert(node.name.clone());
        }
    }
    if rust_pub_use_statements(&old_nodes) != rust_pub_use_statements(&result.nodes) {
        changed_names.rust_pub_use_changed = true;
    }
    let (before, after) = (
        python_import_statements(&old_nodes),
        python_import_statements(&result.nodes),
    );
    changed_names.python_imports.extend(
        before
            .symmetric_difference(&after)
            .map(|statement| (relative.to_string(), statement.clone())),
    );
    if file.language == Language::Python
        || old_nodes
            .iter()
            .any(|node| node.language == Language::Python)
    {
        let change = changed_names
            .python_files
            .entry(relative.to_string())
            .or_default();
        change.old_globals.extend(python_module_globals(&old_nodes));
        change.statements.extend(before.union(&after).cloned());
        note_python_fixture_holders(change, &old_nodes);
    }

    delete_unresolved_refs_by_file(store, relative)?;
    store.delete_file_record(relative)?;
    store.upsert_nodes(&result.nodes)?;
    store.insert_edges(&result.edges)?;
    store.insert_unresolved_refs(&refs)?;
    store.upsert_file(&file)?;
    Ok(())
}

/// The names a sync's changed files touched, which the resolution of refs in
/// the files it did not reindex depends on.
#[derive(Debug, Default)]
struct ChangedNames {
    /// Every touched name: a node of it arrived, left, changed id (a move
    /// included), or changed anything else resolution reads. Cross-file edges to
    /// such a name are re-resolved, and so are the unresolved refs naming it.
    any: HashSet<String>,
    /// The touched names whose candidates changed as a ref outside their file
    /// sees them: a node arrived, left, or changed anything but its position.
    /// Only these can move an edge whose source and target share an unchanged
    /// file, so only these re-resolve such edges; a line shift elsewhere does not.
    candidates: HashSet<String>,
    /// The files this sync added: a parked import may name one (#2392).
    added_files: BTreeSet<String>,
    /// The files that came, went or changed language, with their language
    /// before and after: which files a control file's readers start from
    /// (W5-06).
    membership: Vec<crate::control_inputs::MembershipChange>,
    /// The qualified names (`util::double/1`, `app.CommonMapper::userColumns`)
    /// of every node whose name a changed candidate touched, on both sides of
    /// the change, and of a removed file's nodes. A reference written
    /// qualified waits under that whole name; its tail retry skips a tail
    /// more than the ceiling share, the whole-name lookup does not (W5-05).
    qualified: BTreeSet<String>,
    /// The files whose import of an edited module holds a binding the import
    /// did not resolve, read before the module's old nodes went (#2450):
    /// the edit may give the module what the binding imports under another
    /// name, which no name lookup finds.
    binding_importers: BTreeSet<String>,
    /// The namespaces and modules the changed files declare, which a parked
    /// import may name whole (`using Foo.Bar`, `import com.z.*`).
    module_names: HashSet<String>,
    /// The Python import statements that came or went, by file: a package
    /// re-exports what they bind (upstream #2247), so the names they can
    /// carry are touched once the store holds the new files.
    python_imports: BTreeSet<(String, String)>,
    /// What each changed Python file held before the change, for the module
    /// globals it declares or can write (upstream #2291 a).
    python_files: BTreeMap<String, PythonFileChange>,
    /// What each changed JavaScript-family file's module surface was and is
    /// (W4a-F3).
    js_surfaces: BTreeMap<String, crate::module_surfaces::SurfaceChange>,
    /// The files this sync removed.
    removed_files: BTreeSet<String>,
    /// Whether this sync already withdrew the surface version marker, as it
    /// does before its first mutation and restores once everything persisted.
    surface_dirty: bool,
    /// What the changed C/C++ files held that resolution in other files reads
    /// (W4-CPP-04).
    cpp: crate::cpp_dependents::CppChanges,
    /// What the changed Java, Kotlin and Scala files held that Java
    /// resolution in other files reads: heads and packages (W4-JVM-01).
    java: crate::java_heads::JavaChanges,
    /// What the changed files held that Kotlin resolution in other files
    /// reads: surfaces and class names (W4-JVM-03).
    kotlin: crate::kotlin_surfaces::KotlinChanges,
    /// What the changed files held that Scala resolution in other files
    /// reads: heads, package objects and text facts (W4-SC-01).
    scala: crate::scala_surfaces::ScalaChanges,
    /// What the changed files held that C# resolution in other files reads:
    /// `global using`s, heads and owners (W4-CS-01).
    csharp: crate::csharp_surfaces::CsharpChanges,
    /// What the changed files held that member-type inference in other
    /// files reads: class heads and member lines (W4-CS-03).
    members: crate::member_surfaces::MemberChanges,
    /// What the changed files held that a bare Ruby call in other files
    /// reads: class and module heads and mixins (W4-RB-01).
    ruby: crate::ruby_heads::RubyChanges,
    /// What the changed files held that a bare CFML call in other files
    /// reads: component classes and `extends` (W4-CF-01).
    cfml: crate::cfml_heads::CfmlChanges,
    /// What the changed files held that a bare Solidity call in other files
    /// reads: their types and `is` clauses (W4-SOL-01).
    solidity: crate::solidity_heads::SolidityChanges,
    swift: crate::swift_heads::SwiftChanges,
    /// What the changed files held that an Objective-C message in other
    /// files reads: class heads and property types (W4-SW-04).
    objc: crate::objc_heads::ObjcChanges,
    /// What the changed files held that a Go call in other files reads:
    /// type declarations' embeddings and field types (W4-GO-01).
    go: crate::go_heads::GoChanges,
    /// The Rust type, trait and alias names that came, went or changed: a
    /// CamelCase path receiver of such a name is the project's or an outside
    /// type by it (W4-RS-03).
    rust_receiver_types: BTreeSet<String>,
    /// Any Rust file added, edited, or removed a `pub use` re-export: unchanged
    /// Rust files re-resolve their cross-crate / re-export paths.
    rust_pub_use_changed: bool,
    /// What the changed files held that a PHP call in other files reads:
    /// class, trait, interface and enum heads (W4-PHP-01).
    php: crate::php_heads::PhpChanges,
    /// What the changed files' type declarations' heads were and are, for a
    /// walk from a class name (W5-07).
    class_heads: crate::class_heads::ClassHeadChanges,
    /// What the changed files held that a Lua call in other files reads:
    /// their locals and module surface (W4-LUA-01).
    lua: crate::lua_modules::LuaChanges,
    /// What the changed files held that a bare Dart call in other files
    /// reads: their types' heads (W4-DART-01).
    dart: crate::dart_heads::DartChanges,
    /// What the changed files held that a Dart name or import in other files
    /// reads: their directives (W4-DART-02).
    dart_libraries: crate::dart_libraries::DartLibraryChanges,
}

/// What a changed Python file held before the change. A module global's
/// type is read from its module's assignments and other modules' writes,
/// which no node records, so the method values reading through it are
/// re-resolved from here.
#[derive(Debug, Default)]
struct PythonFileChange {
    /// Its module globals before the change.
    old_globals: BTreeSet<String>,
    /// Its import statements before and after: the modules whose globals it
    /// can write.
    statements: BTreeSet<String>,
    /// The files whose resolved references reached into it before the
    /// change (they are gone with its nodes by the time sync reads them).
    importers: BTreeSet<String>,
    /// Its top-level functions before the change: the pytest fixtures it
    /// could define.
    old_functions: BTreeSet<String>,
    /// What its `pytest_plugins` held before the change.
    old_plugins: Vec<String>,
}

/// How many parked imports one retry key may wake (upstream's per-name ceiling).
const IMPORT_RETRY_CEILING: usize = 500;

impl ChangedNames {
    /// Withdraw the module-surface version marker before this sync's first
    /// mutation: a sync that fails after it leaves the marker absent, and the
    /// next sync reconciles every JavaScript-family file (W4a-F3).
    fn begin_mutation(&mut self, store: &Store) -> Result<()> {
        if !self.surface_dirty {
            store.delete_project_metadata(rem_graph_resolve::module_surface::VERSION_KEY)?;
            crate::cpp_dependents::withdraw_marker(store)?;
            crate::java_heads::withdraw_marker(store)?;
            crate::kotlin_surfaces::withdraw_marker(store)?;
            crate::scala_surfaces::withdraw_marker(store)?;
            crate::csharp_surfaces::withdraw_marker(store)?;
            crate::member_surfaces::withdraw_marker(store)?;
            crate::ruby_heads::withdraw_marker(store)?;
            crate::cfml_heads::withdraw_marker(store)?;
            crate::solidity_heads::withdraw_marker(store)?;
            crate::shopify_themes::withdraw_marker(store)?;
            crate::swift_heads::withdraw_marker(store)?;
            crate::objc_heads::withdraw_marker(store)?;
            crate::go_heads::withdraw_marker(store)?;
            crate::rust_receivers::withdraw_marker(store)?;
            crate::php_heads::withdraw_marker(store)?;
            crate::class_heads::withdraw_marker(store)?;
            crate::control_inputs::withdraw_marker(store)?;
            crate::case_folded::withdraw_marker(store)?;
            crate::lua_modules::withdraw_marker(store)?;
            crate::r_bindings::withdraw_marker(store)?;
            crate::dart_heads::withdraw_marker(store)?;
            crate::dart_libraries::withdraw_marker(store)?;
            crate::resolved_refs::withdraw_marker(store)?;
            self.surface_dirty = true;
        }
        Ok(())
    }

    /// What an import of an added file can be written as, and the namespaces
    /// and modules the changed files declare (upstream #2392).
    fn import_retry_keys(&self) -> (Vec<String>, Vec<String>) {
        let mut path_keys = BTreeSet::new();
        for file in &self.added_files {
            path_keys.extend(rem_graph_store::import_path_keys(file));
        }
        let mut names: Vec<String> = self.module_names.iter().cloned().collect();
        names.sort_unstable();
        (path_keys.into_iter().collect(), names)
    }

    /// The qualified names of `nodes` a qualified reference can be written
    /// as: those with a `::`.
    fn note_qualified<'a>(&mut self, nodes: impl IntoIterator<Item = &'a Node>) {
        self.qualified.extend(
            nodes
                .into_iter()
                .filter(|node| node.qualified_name.contains("::"))
                .map(|node| node.qualified_name.clone()),
        );
    }

    /// Every node of a file left the index: all its names are touched.
    fn note_removed(&mut self, names: HashSet<String>) {
        self.note_all(names);
    }

    /// Touch every one of `names`, as a ref outside their file may now see
    /// them differently.
    fn note_all(&mut self, names: impl IntoIterator<Item = String>) {
        for name in names {
            self.candidates.insert(name.clone());
            self.any.insert(name);
        }
    }

    /// Record each name whose nodes differ between `before` and `after` as a ref
    /// outside the file sees them, comparing the two sides as multisets of
    /// [`candidate_key`]s.
    fn note_candidates(&mut self, before: &[Node], after: &[Node]) {
        // No resolution reads a Dart import node (W4-DART-02; see
        // `reextract_into_store`): an edited directive touches nothing by its
        // URI.
        let candidate =
            |node: &&Node| !(node.language == Language::Dart && node.kind == NodeKind::Import);
        let mut keys: BTreeMap<&str, (Vec<String>, Vec<String>)> = BTreeMap::new();
        for node in before.iter().filter(candidate) {
            keys.entry(&node.name)
                .or_default()
                .0
                .push(candidate_key(node));
        }
        for node in after.iter().filter(candidate) {
            keys.entry(&node.name)
                .or_default()
                .1
                .push(candidate_key(node));
        }
        let mut touched: HashSet<&str> = HashSet::new();
        for (name, (mut old, mut new)) in keys {
            old.sort_unstable();
            new.sort_unstable();
            if old != new {
                touched.insert(name);
                self.any.insert(name.to_string());
                self.candidates.insert(name.to_string());
            }
        }
        // A candidate's key holds its qualified name, which its id does not:
        // a mapper namespace or an Erlang `-module` renamed in place moves
        // the name a qualified reference waits under, though no id changes.
        let moved: Vec<&Node> = before
            .iter()
            .chain(after)
            .filter(|node| candidate(node) && touched.contains(node.name.as_str()))
            .collect();
        self.note_qualified(moved);
        for node in before.iter().chain(after) {
            if crate::rust_receivers::is_receiver_type(node) && touched.contains(node.name.as_str())
            {
                self.rust_receiver_types.insert(node.name.clone());
            }
        }
        // A bare Erlang call is written with its arity (`do_get/3`, upstream
        // #1610) and waits for it under that name, which no node carries: a
        // function that came, went or changed touches it, so a call parked
        // until the module it imports from, or a header, declares the
        // function is retried however many share its name (W4-ERL-01).
        for node in before.iter().chain(after) {
            if node.language == Language::Erlang
                && node.kind == NodeKind::Function
                && touched.contains(node.name.as_str())
                && let Some(written) = node.qualified_name.rsplit("::").next()
                && written.len() > node.name.len()
                && written.starts_with(node.name.as_str())
                && written[node.name.len()..].starts_with('/')
            {
                self.any.insert(written.to_string());
                self.candidates.insert(written.to_string());
            }
        }
        // A Rust variant path reaches an enum only while it declares the
        // variant (upstream #2354), which no enum node records: a variant that
        // came, went or changed touches its enum's name.
        for node in before.iter().chain(after) {
            if node.language == Language::Rust
                && node.kind == NodeKind::EnumMember
                && touched.contains(node.name.as_str())
                && let Some((owner, _)) = node.qualified_name.rsplit_once("::")
            {
                let owner = owner.rsplit("::").next().unwrap_or(owner).to_string();
                self.any.insert(owner.clone());
                self.candidates.insert(owner);
            }
        }
    }
}

/// Whether C# `source` may declare an extension method: a parameter list
/// that opens with a `this` parameter, attributes allowed before it
/// (`IsEnum(this Type type)`). Over-approximates (`if (this is X)`), which
/// only re-resolves more references.
fn declares_csharp_extension_method(source: &str) -> bool {
    source.match_indices("this").any(|(at, _)| {
        if !source[at + 4..].starts_with(char::is_whitespace) {
            return false;
        }
        let mut before = source[..at].trim_end();
        while let Some(rest) = before.strip_suffix(']') {
            let Some(open) = rest.rfind('[') else {
                return false;
            };
            before = rest[..open].trim_end();
        }
        before.ends_with('(')
    })
}

/// Each name's [`candidate_key`]s among `nodes`, in the order of the nodes'
/// positions: what a ref in another file sees of them, ordered as
/// `order_candidates` orders one file's candidates.
fn positioned_candidate_keys(nodes: &[Node]) -> BTreeMap<&str, Vec<String>> {
    let mut by_name: BTreeMap<&str, Vec<(i64, i64, String)>> = BTreeMap::new();
    for node in nodes {
        by_name.entry(node.name.as_str()).or_default().push((
            node.start_line,
            node.start_column,
            candidate_key(node),
        ));
    }
    by_name
        .into_iter()
        .map(|(name, mut keyed)| {
            keyed.sort();
            (name, keyed.into_iter().map(|(_, _, key)| key).collect())
        })
        .collect()
}

/// A node as a ref in ANOTHER file sees it during resolution: every field but
/// its id, its position and its timestamp. Two nodes with equal keys are
/// interchangeable candidates for such a ref wherever they sit in their own
/// file, since name matching reads a candidate's line only when the candidate
/// shares the ref's file. A node that cannot be serialized keys by its id, so a
/// move still counts as a change.
fn candidate_key(node: &Node) -> String {
    let mut key = node.clone();
    key.id.clear();
    key.start_line = 0;
    key.end_line = 0;
    key.start_column = 0;
    key.end_column = 0;
    key.updated_at = 0;
    serde_json::to_string(&key).unwrap_or_else(|_| format!("unserializable:{}", node.id))
}

fn node_names_in_file(store: &Store, relative: &str) -> Result<HashSet<String>> {
    Ok(store
        .nodes_by_file_path(relative)?
        .into_iter()
        .map(|node| node.name)
        .collect())
}

fn delete_unresolved_refs_by_file(store: &Store, relative: &str) -> rusqlite::Result<usize> {
    // The references resolution kept go with the ones it did not (W5-09e).
    store
        .connection()
        .execute("DELETE FROM resolved_refs WHERE file_path = ?", [relative])?;
    store.changed_rows("unresolved_refs", |conn| {
        conn.execute(
            "DELETE FROM unresolved_refs WHERE file_path = ?",
            [relative],
        )
    })
}

pub(crate) fn modified_millis(metadata: &fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or_else(now_millis)
}

pub(crate) fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(1);

    /// The sync holding the turn is timed from the moment it got the turn,
    /// not from its arrival, and no sync running reports none.
    #[test]
    fn the_running_sync_is_timed_from_its_turn() {
        let cancel = SyncCancellation::new();
        assert_eq!(cancel.running_for(), None);
        let first = cancel.enter();
        let waiter = {
            let shared = cancel.clone();
            std::thread::spawn(move || {
                let _turn = shared.enter();
                shared.running_for().expect("it holds the turn")
            })
        };
        while cancel.queued().0 < 1 {
            std::thread::sleep(Duration::from_millis(1));
        }
        std::thread::sleep(Duration::from_millis(200));
        assert!(cancel.running_for().expect("the first runs") >= Duration::from_millis(200));
        drop(first);
        let at_its_turn = waiter.join().unwrap();
        assert!(
            at_its_turn < Duration::from_millis(150),
            "the wait is not counted: {at_its_turn:?}"
        );
        assert_eq!(cancel.running_for(), None);
    }

    /// ARCHITECT 4.5: syncs sharing one cancellation take turns in arrival
    /// order, the queue reports who waits, and a cancellation releases every
    /// waiter at once.
    #[test]
    fn syncs_sharing_a_cancellation_take_turns_in_arrival_order() {
        let cancel = SyncCancellation::new();
        let order = Arc::new(std::sync::Mutex::new(Vec::new()));
        let first = cancel.enter();
        let mut threads = Vec::new();
        for n in 1..=3 {
            let shared = cancel.clone();
            let order = Arc::clone(&order);
            threads.push(std::thread::spawn(move || {
                let _turn = shared.enter();
                order.lock().unwrap().push(n);
            }));
            // Each waits in the queue before the next arrives.
            while cancel.queued().0 < n {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        assert_eq!(cancel.active_syncs(), 4);
        assert!(cancel.queued().1.is_some());
        drop(first);
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(*order.lock().unwrap(), vec![1, 2, 3]);
        assert_eq!(cancel.queued(), (0, None));

        let held = cancel.enter();
        let waiter = {
            let shared = cancel.clone();
            std::thread::spawn(move || drop(shared.enter()))
        };
        while cancel.queued().0 < 1 {
            std::thread::sleep(Duration::from_millis(1));
        }
        // A child's own cancellation leaves its parent running.
        let child = cancel.child();
        child.cancel();
        assert!(child.is_cancelled() && !cancel.is_cancelled());
        let sibling = cancel.child();
        cancel.cancel();
        assert!(sibling.is_cancelled());
        waiter.join().unwrap();
        drop(held);
        assert_eq!(cancel.active_syncs(), 0);
    }

    #[test]
    fn acquire_turn_guard_rejects_foreign_cancellation_and_cancelled_state() {
        let cancel_a = SyncCancellation::new();
        let cancel_b = SyncCancellation::new();
        let child_a = cancel_a.child();

        let turn_a = cancel_a.acquire_turn();
        assert!(turn_a.belongs_to(&cancel_a));
        assert!(turn_a.belongs_to(&child_a));
        assert!(!turn_a.belongs_to(&cancel_b));

        let err = sync_project_with_turn(
            Path::new("/nonexistent"),
            &cancel_b,
            &turn_a,
            false,
            |_, _| {},
        )
        .expect_err("foreign turn guard must fail closed");
        assert!(
            err.to_string().contains("does not belong"),
            "unexpected error: {err}"
        );

        cancel_a.cancel();
        let err = sync_project_with_turn(
            Path::new("/nonexistent"),
            &cancel_a,
            &turn_a,
            false,
            |_, _| {},
        )
        .expect_err("cancelled turn must fail closed before touching disk");
        assert!(
            err.to_string().contains("cancelled"),
            "unexpected error: {err}"
        );
        drop(turn_a);
        assert_eq!(cancel_a.active_syncs(), 0);
    }

    thread_local! {
        /// Fail the next sync after its mutations, before resolution.
        pub(crate) static FAIL_BEFORE_RESOLUTION: std::cell::Cell<bool> =
            const { std::cell::Cell::new(false) };
        /// Fail the next Lua row rebuild once the old rows are purged and
        /// one is written back.
        pub(crate) static FAIL_AFTER_LUA_ROW_PURGE: std::cell::Cell<bool> =
            const { std::cell::Cell::new(false) };
        /// Fail the next Dart row rebuild once the old rows are purged and
        /// one is written back.
        pub(crate) static FAIL_AFTER_DART_ROW_PURGE: std::cell::Cell<bool> =
            const { std::cell::Cell::new(false) };
        /// Fail the next Dart library row rebuild once the old rows are
        /// purged and one is written back.
        pub(crate) static FAIL_AFTER_DART_LIBRARY_ROW_PURGE: std::cell::Cell<bool> =
            const { std::cell::Cell::new(false) };
        /// Fail the next sync once the theme lane recorded what it found
        /// moved, before the per-path pass.
        pub(crate) static FAIL_AFTER_SHOPIFY_REFRESH: std::cell::Cell<bool> =
            const { std::cell::Cell::new(false) };
        /// Fail the next sync once its changed files' base references are
        /// written, before their framework references.
        pub(crate) static FAIL_BEFORE_FRAMEWORK_REFS: std::cell::Cell<bool> =
            const { std::cell::Cell::new(false) };
        /// Runs once inside the next incremental sync on this thread, after
        /// its graph and chunk writes and before it folds them into the
        /// database file.
        static BEFORE_SYNC_FOLD: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
            const { std::cell::RefCell::new(None) };
        /// How the syncs on this thread refreshed each dependent file.
        static DEPENDENT_REFRESHES: std::cell::RefCell<Vec<DependentRefresh>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    /// One dependent file a sync refreshed: whether its references came
    /// from the store (W5-09e) and whether it went whole.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) struct DependentRefresh {
        pub(crate) file: String,
        pub(crate) stored: bool,
        pub(crate) whole: bool,
    }

    pub(crate) fn run_before_sync_fold_hook() {
        if let Some(hook) = BEFORE_SYNC_FOLD.with(std::cell::RefCell::take) {
            hook();
        }
    }

    pub(crate) fn note_dependent_refresh(file: &str, stored: bool, whole: bool) {
        DEPENDENT_REFRESHES.with(|refreshes| {
            refreshes.borrow_mut().push(DependentRefresh {
                file: file.to_string(),
                stored,
                whole,
            });
        });
    }

    /// The dependent refreshes since the last call, sorted by file.
    fn take_dependent_refreshes() -> Vec<DependentRefresh> {
        let mut refreshes =
            DEPENDENT_REFRESHES.with(|refreshes| std::mem::take(&mut *refreshes.borrow_mut()));
        refreshes.sort_by(|a, b| a.file.cmp(&b.file));
        refreshes
    }

    pub(crate) struct TestDir {
        path: PathBuf,
    }

    impl TestDir {
        pub(crate) fn new(name: &str) -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            // pid disambiguates parallel `cargo test` binaries; the in-process
            // counter alone resets to 1 per process and would collide in the
            // shared temp dir.
            let path =
                std::env::temp_dir().join(format!("rem-graph-{name}-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            // State-gated fixture setup: a sync now CLASSIFIES before mutating a
            // row, and a `Missing` namespace legitimately escalates to a forced
            // full migration (frozen plan lines 557-565). Every incremental
            // expectation below therefore starts from an EMPTY, published
            // `Current` namespace, built through the shipped rebuild finalizer
            // rather than by conjuring a raw database file.
            let paths = index_paths(&path).expect("resolve the fixture index namespace");
            let deadline = Instant::now() + Duration::from_secs(30);
            rem_graph_store::begin_full_rebuild(
                &paths,
                rem_graph_store::RebuildKind::Reindex,
                deadline,
                || false,
            )
            .expect("begin the fixture namespace rebuild")
            .open_store()
            .expect("open the fixture namespace writer")
            .finish()
            .expect("publish the empty fixture namespace as Current");
            Self { path }
        }

        pub(crate) fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    /// Every edge but `contains` as `file:source -[kind]-> file:target
    /// metadata`, sorted: what a fresh sync of the same files must match.
    fn edge_projection(db: &Path) -> Vec<String> {
        let store = Store::open(db).unwrap();
        let mut stmt = store
            .connection()
            .prepare(
                r#"SELECT src.file_path || ':' || src.qualified_name || ' -[' || e.kind || ']-> '
                    || tgt.file_path || ':' || tgt.qualified_name || ' ' || COALESCE(e.metadata, '')
                FROM edges e
                JOIN nodes src ON src.id = e.source
                JOIN nodes tgt ON tgt.id = e.target
                WHERE e.kind != 'contains'
                ORDER BY 1"#,
            )
            .unwrap();
        stmt.query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    /// Every row the store keeps, table by table, in a stable order: what a
    /// failed sync, one transaction, must leave as it was.
    fn stored_rows(db: &Path) -> Vec<String> {
        let store = Store::open(db).unwrap();
        let conn = store.connection();
        let tables: Vec<String> = conn
            .prepare(
                "SELECT name FROM main.sqlite_schema WHERE type = 'table' \
                 AND name NOT LIKE 'sqlite_%' ORDER BY name",
            )
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let mut rows = Vec::new();
        for table in tables {
            let mut stmt = conn
                .prepare(&format!("SELECT * FROM main.\"{table}\""))
                .unwrap();
            let columns = stmt.column_count();
            let mut table_rows: Vec<String> = stmt
                .query_map([], |row| {
                    (0..columns)
                        .map(|i| row.get_ref(i).map(|value| format!("{value:?}")))
                        .collect::<rusqlite::Result<Vec<_>>>()
                        .map(|values| format!("{table}: {}", values.join(" | ")))
                })
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            table_rows.sort();
            rows.extend(table_rows);
        }
        rows
    }

    fn surface_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(rem_graph_resolve::module_surface::VERSION_KEY)
            .unwrap()
    }

    fn write_files(root: &Path, files: &[(&str, &str)]) {
        for (path, contents) in files {
            let full = root.join(path);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(full, contents).unwrap();
        }
    }

    /// The edges a sync into an empty index gives `files`.
    fn fresh_edges(name: &str, files: &[(&str, &str)]) -> Vec<String> {
        let dir = TestDir::new(name);
        write_files(dir.path(), files);
        let db = default_db_path(dir.path()).unwrap();
        sync_changed_paths(dir.path(), &db, files.iter().map(|(path, _)| *path)).unwrap();
        edge_projection(&db)
    }

    /// W4a-F3: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// ends where a fresh index does: the module-surface marker stays current.
    #[test]
    fn a_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        const A: (&str, &str) = (
            "src/a.ts",
            "export function safeParse(value: unknown) {\n  return value;\n}\n",
        );
        const B: (&str, &str) = (
            "src/b.ts",
            "export function safeParse(value: unknown) {\n  return [value];\n}\n",
        );
        const USE: (&str, &str) = (
            "src/use.ts",
            "import * as z from './external';\n\nexport function check() {\n  return z.core.safeParse(1);\n}\n",
        );
        const TO_A: (&str, &str) = ("src/external.ts", "export * as core from './a';\n");
        const TO_B: (&str, &str) = ("src/external.ts", "export * as core from './b';\n");
        const OTHER: (&str, &str) = ("src/other.ts", "export const other = 1;\n");
        const OTHER_EDITED: (&str, &str) = ("src/other.ts", "export const other = 2;\n");
        let version = Some(rem_graph_resolve::module_surface::VERSION.to_string());

        let dir = TestDir::new("surface-fail");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [A, B, TO_A, USE, OTHER];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(surface_marker(&db), version);

        let fail_once = |paths: &[&str]| {
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, paths.iter().copied());
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );
        };

        // The barrel moves to `b`; the sync fails before resolving, and a
        // sync with nothing changed reconciles.
        write_files(dir.path(), &[TO_B]);
        fail_once(&["src/external.ts"]);
        sync_changed_paths(dir.path(), &db, ["src/external.ts"]).unwrap();
        assert_eq!(surface_marker(&db), version);
        assert_eq!(
            edge_projection(&db),
            fresh_edges("surface-fail-fresh-b", &[A, B, TO_B, USE, OTHER])
        );

        // Back to `a`, failing again; an unrelated change reconciles.
        write_files(dir.path(), &[TO_A]);
        fail_once(&["src/external.ts"]);
        write_files(dir.path(), &[OTHER_EDITED]);
        sync_changed_paths(dir.path(), &db, ["src/external.ts", "src/other.ts"]).unwrap();
        assert_eq!(surface_marker(&db), version);
        assert_eq!(
            edge_projection(&db),
            fresh_edges("surface-fail-fresh-a", &[A, B, TO_A, USE, OTHER_EDITED])
        );
    }

    /// What a reader that must answer within two seconds sees of `path`: its
    /// function names, the content hash of its file row, and the content hash
    /// its chunks were cut from. `Err` is the reader's refusal.
    type ReaderView = std::result::Result<(Vec<String>, Option<String>, Option<String>), String>;

    fn reader_view(paths: &IndexPaths, path: &str) -> ReaderView {
        use rusqlite::OptionalExtension as _;

        let store = Store::open_for_read(paths, Instant::now() + Duration::from_secs(2), || false)
            .map_err(|error| error.to_string())?;
        let conn = store.connection();
        let names = conn
            .prepare(
                "SELECT name FROM nodes WHERE file_path = ?1 AND kind = 'function' ORDER BY name",
            )
            .unwrap()
            .query_map([path], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<String>>>()
            .unwrap();
        let hash = |sql: &str| {
            conn.query_row(sql, [path], |row| row.get::<_, String>(0))
                .optional()
                .unwrap()
        };
        Ok((
            names,
            hash("SELECT content_hash FROM files WHERE path = ?1"),
            hash("SELECT content_hash FROM chunk_files WHERE path = ?1"),
        ))
    }

    /// An incremental sync never makes a reader wait: until the sync folds
    /// its writes in, a reader answers at once from the index as it was before
    /// the sync, graph and chunks alike, and `status` reports it current.
    /// Everything that needs the index to itself still waits for the sync.
    #[test]
    fn a_reader_during_an_incremental_sync_answers_at_once_from_the_index_before_it() {
        const FILE: &str = "src/a.ts";
        let dir = TestDir::new("sync-isolated-reader");
        let db = default_db_path(dir.path()).unwrap();
        let paths = index_paths(dir.path()).unwrap();
        write_files(
            dir.path(),
            &[(FILE, "export function before() {\n  return 1;\n}\n")],
        );
        sync_changed_paths(dir.path(), &db, [FILE]).unwrap();
        let before = reader_view(&paths, FILE).expect("read the index before the sync");
        assert_eq!(before.0, ["before"]);
        assert!(before.1.is_some() && before.1 == before.2, "{before:?}");

        #[derive(Debug)]
        struct DuringSync {
            reader: ReaderView,
            status: String,
            exclusive: String,
            uninit: String,
        }
        let during = std::rc::Rc::new(std::cell::RefCell::new(None));
        write_files(
            dir.path(),
            &[(FILE, "export function after() {\n  return 2;\n}\n")],
        );
        BEFORE_SYNC_FOLD.with(|hook| {
            let (during, paths) = (std::rc::Rc::clone(&during), paths.clone());
            let soon = || Instant::now() + Duration::from_millis(300);
            *hook.borrow_mut() = Some(Box::new(move || {
                let status =
                    Store::open_for_status(&paths, Instant::now() + Duration::from_secs(2), || {
                        false
                    })
                    .map(|open| format!("{:?} rebuilding={}", open.status, open.rebuilding))
                    .unwrap_or_else(|error| error.to_string());
                *during.borrow_mut() = Some(DuringSync {
                    reader: reader_view(&paths, FILE),
                    status,
                    exclusive: IndexLease::acquire_exclusive_existing(&paths, soon(), || false)
                        .map_or_else(|error| error.to_string(), |_| "acquired".to_string()),
                    uninit: rem_graph_store::uninit_index(&paths, soon(), || false)
                        .map_or_else(|error| error.to_string(), |_| "removed".to_string()),
                });
            }));
        });
        sync_changed_paths(dir.path(), &db, [FILE]).unwrap();

        let during = during
            .borrow_mut()
            .take()
            .expect("the sync reached its fold");
        assert_eq!(
            during.reader,
            Ok(before.clone()),
            "a reader during the sync answers from the index before it"
        );
        assert_eq!(during.status, "Some(Current) rebuilding=false");
        for refused in [&during.exclusive, &during.uninit] {
            assert!(
                refused.starts_with("timed out acquiring permanent index lock"),
                "a second writer waits for the sync: {refused}"
            );
        }
        let after = reader_view(&paths, FILE).expect("read the index after the sync");
        assert_eq!(after.0, ["after"]);
        assert!(
            after.1.is_some() && after.1 == after.2 && after.1 != before.1,
            "{after:?}"
        );
    }

    fn cpp_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::cpp_dependents::VERSION_KEY)
            .unwrap()
    }

    const CPP_LISTS: (&str, &str) = (
        "db/lists.hpp",
        "namespace leveldb {\nclass SkipList {\n public:\n  void Insert(int key) {}\n};\nclass OtherList {\n public:\n  void Insert(int key) {}\n};\n}  // namespace leveldb\n",
    );
    const CPP_LISTS_BODY_EDIT: (&str, &str) = (
        "db/lists.hpp",
        "namespace leveldb {\nclass SkipList {\n public:\n  void Insert(int key) { (void)key; }\n};\nclass OtherList {\n public:\n  void Insert(int key) {}\n};\n}  // namespace leveldb\n",
    );
    const CPP_TO_SKIP: (&str, &str) = (
        "db/aliases.hpp",
        "#include \"db/lists.hpp\"\nnamespace leveldb {\nusing Table = SkipList;\n}  // namespace leveldb\n",
    );
    const CPP_TO_OTHER: (&str, &str) = (
        "db/aliases.hpp",
        "#include \"db/lists.hpp\"\nnamespace leveldb {\nusing Table = OtherList;\n}  // namespace leveldb\n",
    );
    const CPP_USE: (&str, &str) = (
        "db/use.cc",
        "#include \"db/aliases.hpp\"\nnamespace leveldb {\nvoid Fill() {\n  Table table;\n  table.Insert(1);\n}\n}  // namespace leveldb\n",
    );
    const CPP_OTHER: (&str, &str) = ("db/other.cc", "int other() { return 1; }\n");
    const CPP_OTHER_EDITED: (&str, &str) = ("db/other.cc", "int other() { return 2; }\n");

    /// W4-CPP-04: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// puts `use.cc`, which the retargeted alias moves, where a fresh index puts it.
    #[test]
    fn a_cpp_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let version = Some(crate::cpp_dependents::VERSION.to_string());
        let dir = TestDir::new("cpp-surface-fail");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [CPP_LISTS, CPP_TO_SKIP, CPP_USE, CPP_OTHER];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(cpp_marker(&db), version);

        let fail_once = |paths: &[&str]| {
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, paths.iter().copied());
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );
        };

        write_files(dir.path(), &[CPP_TO_OTHER]);
        fail_once(&["db/aliases.hpp"]);
        sync_changed_paths(dir.path(), &db, ["db/aliases.hpp"]).unwrap();
        assert_eq!(cpp_marker(&db), version);
        assert_eq!(
            edge_projection(&db),
            fresh_edges(
                "cpp-surface-fail-fresh-other",
                &[CPP_LISTS, CPP_TO_OTHER, CPP_USE, CPP_OTHER]
            )
        );

        write_files(dir.path(), &[CPP_TO_SKIP]);
        fail_once(&["db/aliases.hpp"]);
        write_files(dir.path(), &[CPP_OTHER_EDITED]);
        sync_changed_paths(dir.path(), &db, ["db/aliases.hpp", "db/other.cc"]).unwrap();
        assert_eq!(cpp_marker(&db), version);
        assert_eq!(
            edge_projection(&db),
            fresh_edges(
                "cpp-surface-fail-fresh-skip",
                &[CPP_LISTS, CPP_TO_SKIP, CPP_USE, CPP_OTHER_EDITED]
            )
        );
    }

    fn java_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::java_heads::VERSION_KEY)
            .unwrap()
    }

    fn head_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::java_scope::HEAD_ROW_KEY_PREFIX)
            .unwrap()
    }

    const JAVA_ROOT: (&str, &str) = (
        "src/app/Root.java",
        "package app;\n\npublic class Root {\n    protected void assist() { }\n}\n",
    );
    const JAVA_OTHER: (&str, &str) = (
        "src/app/Other.java",
        "package app;\n\npublic class Other {\n    protected void assist() { }\n}\n",
    );
    const JAVA_BASE_ROOT: (&str, &str) = (
        "src/app/Base.java",
        "package app;\n\npublic class Base extends Root {\n}\n",
    );
    const JAVA_BASE_OTHER: (&str, &str) = (
        "src/app/Base.java",
        "package app;\n\npublic class Base extends Other {\n}\n",
    );
    const JAVA_CHILD: (&str, &str) = (
        "src/app/Child.java",
        "package app;\n\npublic class Child extends Base {\n    void go() {\n        assist();\n    }\n}\n",
    );
    const JAVA_SPARE: (&str, &str) = (
        "src/app/Spare.java",
        "package app;\n\npublic class Spare { }\n",
    );
    const JAVA_SPARE_EDITED: (&str, &str) = (
        "src/app/Spare.java",
        "package app;\n\npublic class Spare {\n    int count;\n}\n",
    );

    /// W4-JVM-01: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// puts `Child`'s bare call, which the changed base moves, where a fresh index puts it.
    #[test]
    fn a_java_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let version = Some(crate::java_heads::VERSION.to_string());
        let dir = TestDir::new("java-heads-fail");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            JAVA_ROOT,
            JAVA_OTHER,
            JAVA_BASE_ROOT,
            JAVA_CHILD,
            JAVA_SPARE,
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(java_marker(&db), version);

        let fail_once = |paths: &[&str]| {
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, paths.iter().copied());
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );
        };

        write_files(dir.path(), &[JAVA_BASE_OTHER]);
        fail_once(&["src/app/Base.java"]);
        sync_changed_paths(dir.path(), &db, ["src/app/Base.java"]).unwrap();
        assert_eq!(java_marker(&db), version);
        let fresh = [
            JAVA_ROOT,
            JAVA_OTHER,
            JAVA_BASE_OTHER,
            JAVA_CHILD,
            JAVA_SPARE,
        ];
        assert_eq!(
            edge_projection(&db),
            fresh_edges("java-heads-fail-other", &fresh)
        );
        assert!(
            edge_projection(&db)
                .iter()
                .any(|edge| edge.contains("Child::go -[calls]-> src/app/Other.java")),
            "{:#?}",
            edge_projection(&db)
        );

        write_files(dir.path(), &[JAVA_BASE_ROOT]);
        fail_once(&["src/app/Base.java"]);
        write_files(dir.path(), &[JAVA_SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, ["src/app/Base.java", "src/app/Spare.java"]).unwrap();
        assert_eq!(java_marker(&db), version);
        let fresh = [
            JAVA_ROOT,
            JAVA_OTHER,
            JAVA_BASE_ROOT,
            JAVA_CHILD,
            JAVA_SPARE_EDITED,
        ];
        assert_eq!(
            edge_projection(&db),
            fresh_edges("java-heads-fail-root", &fresh)
        );
    }

    /// W4-JVM-01: an index without the Java marker or its head rows (built
    /// before them) has every Java file re-resolved and every row rebuilt by
    /// its next sync: the bare call an older sync left without its edge comes
    /// back.
    #[test]
    fn an_index_without_the_java_marker_rebuilds_the_head_rows() {
        let version = Some(crate::java_heads::VERSION.to_string());
        let dir = TestDir::new("java-heads-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            JAVA_ROOT,
            JAVA_OTHER,
            JAVA_BASE_ROOT,
            JAVA_CHILD,
            JAVA_SPARE,
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(java_marker(&db), version);
        let rows = head_rows(&db);
        assert_eq!(
            rows.iter().map(|(key, _)| key.as_str()).collect::<Vec<_>>(),
            [
                "java_type_heads:src/app/Base.java",
                "java_type_heads:src/app/Child.java"
            ]
        );
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE name = 'assist' AND qualified_name = 'app::Root::assist')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::java_scope::HEAD_ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .delete_project_metadata(crate::java_heads::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        write_files(dir.path(), &[JAVA_SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, ["src/app/Spare.java"]).unwrap();
        assert_eq!(java_marker(&db), version);
        assert_eq!(head_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    fn kotlin_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::kotlin_surfaces::VERSION_KEY)
            .unwrap()
    }

    fn kotlin_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::kotlin_scope::SURFACE_ROW_KEY_PREFIX)
            .unwrap()
    }

    const KOTLIN_ROOT: (&str, &str) = (
        "src/app/Root.kt",
        "package app\n\nopen class Root {\n    fun assist() { }\n}\n",
    );
    const KOTLIN_OTHER: (&str, &str) = (
        "src/app/Other.kt",
        "package app\n\nopen class Other {\n    fun assist() { }\n}\n",
    );
    const KOTLIN_BASE_ROOT: (&str, &str) = (
        "src/app/Base.kt",
        "package app\n\nopen class Base : Root()\n",
    );
    const KOTLIN_BASE_OTHER: (&str, &str) = (
        "src/app/Base.kt",
        "package app\n\nopen class Base : Other()\n",
    );
    const KOTLIN_CHILD: (&str, &str) = (
        "src/app/Child.kt",
        "package app\n\nclass Child : Base() {\n    fun go() {\n        assist()\n    }\n}\n",
    );
    const KOTLIN_SPARE: (&str, &str) = ("src/app/Spare.kt", "package app\n\nclass Spare\n");
    const KOTLIN_SPARE_EDITED: (&str, &str) = (
        "src/app/Spare.kt",
        "package app\n\nclass Spare {\n    val count = 1\n}\n",
    );

    /// W4-JVM-03: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// puts `Child`'s bare call, which the changed base moves, where a fresh index puts it.
    #[test]
    fn a_kotlin_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let version = Some(crate::kotlin_surfaces::VERSION.to_string());
        let dir = TestDir::new("kotlin-surface-fail");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            KOTLIN_ROOT,
            KOTLIN_OTHER,
            KOTLIN_BASE_ROOT,
            KOTLIN_CHILD,
            KOTLIN_SPARE,
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(kotlin_marker(&db), version);

        let fail_once = |paths: &[&str]| {
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, paths.iter().copied());
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );
        };

        write_files(dir.path(), &[KOTLIN_BASE_OTHER]);
        fail_once(&["src/app/Base.kt"]);
        sync_changed_paths(dir.path(), &db, ["src/app/Base.kt"]).unwrap();
        assert_eq!(kotlin_marker(&db), version);
        let fresh = [
            KOTLIN_ROOT,
            KOTLIN_OTHER,
            KOTLIN_BASE_OTHER,
            KOTLIN_CHILD,
            KOTLIN_SPARE,
        ];
        assert_eq!(
            edge_projection(&db),
            fresh_edges("kotlin-surface-fail-other", &fresh)
        );
        assert!(
            edge_projection(&db)
                .iter()
                .any(|edge| edge.contains("Child::go -[calls]-> src/app/Other.kt")),
            "{:#?}",
            edge_projection(&db)
        );

        write_files(dir.path(), &[KOTLIN_BASE_ROOT]);
        fail_once(&["src/app/Base.kt"]);
        write_files(dir.path(), &[KOTLIN_SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, ["src/app/Base.kt", "src/app/Spare.kt"]).unwrap();
        assert_eq!(kotlin_marker(&db), version);
        let fresh = [
            KOTLIN_ROOT,
            KOTLIN_OTHER,
            KOTLIN_BASE_ROOT,
            KOTLIN_CHILD,
            KOTLIN_SPARE_EDITED,
        ];
        assert_eq!(
            edge_projection(&db),
            fresh_edges("kotlin-surface-fail-root", &fresh)
        );
    }

    /// W4-JVM-03: an index without the Kotlin marker or its surface rows
    /// (built before them) has every Kotlin file re-resolved and every row
    /// rebuilt by its next sync: the bare call an older sync left without
    /// its edge comes back.
    #[test]
    fn an_index_without_the_kotlin_marker_rebuilds_the_surface_rows() {
        let version = Some(crate::kotlin_surfaces::VERSION.to_string());
        let dir = TestDir::new("kotlin-surface-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            KOTLIN_ROOT,
            KOTLIN_OTHER,
            KOTLIN_BASE_ROOT,
            KOTLIN_CHILD,
            KOTLIN_SPARE,
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(kotlin_marker(&db), version);
        let rows = kotlin_rows(&db);
        assert!(
            rows.iter()
                .any(|(key, _)| key == "kotlin_surface:src/app/Base.kt"),
            "{rows:#?}"
        );
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE qualified_name = 'app::Root::assist')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::kotlin_scope::SURFACE_ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .delete_project_metadata(crate::kotlin_surfaces::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        write_files(dir.path(), &[KOTLIN_SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, ["src/app/Spare.kt"]).unwrap();
        assert_eq!(kotlin_marker(&db), version);
        let mut rebuilt = kotlin_rows(&db);
        let mut wanted = rows;
        // The edited file's row is its new one.
        rebuilt.retain(|(key, _)| key != "kotlin_surface:src/app/Spare.kt");
        wanted.retain(|(key, _)| key != "kotlin_surface:src/app/Spare.kt");
        assert_eq!(rebuilt, wanted);
        assert_eq!(edge_projection(&db), expected);
    }

    fn scala_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::scala_surfaces::VERSION_KEY)
            .unwrap()
    }

    fn scala_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::scala_scope::SURFACE_ROW_KEY_PREFIX)
            .unwrap()
    }

    const SCALA_ROOT: (&str, &str) = (
        "src/app/Root.scala",
        "package app\n\ntrait Root {\n  def assist(): Int = 1\n}\n",
    );
    const SCALA_OTHER: (&str, &str) = (
        "src/app/Other.scala",
        "package app\n\ntrait Other {\n  def assist(): Int = 2\n}\n",
    );
    const SCALA_BASE_ROOT: (&str, &str) = (
        "src/app/Base.scala",
        "package app\n\ntrait Base extends Root\n",
    );
    const SCALA_BASE_OTHER: (&str, &str) = (
        "src/app/Base.scala",
        "package app\n\ntrait Base extends Other\n",
    );
    const SCALA_CHILD: (&str, &str) = (
        "src/app/Child.scala",
        "package app\n\nclass Child extends Base {\n  def go(): Int = assist()\n}\n",
    );
    const SCALA_SPARE: (&str, &str) = ("src/app/Spare.scala", "package app\n\nclass Spare\n");
    const SCALA_SPARE_EDITED: (&str, &str) = (
        "src/app/Spare.scala",
        "package app\n\nclass Spare {\n  val count = 1\n}\n",
    );

    /// W4-SC-01: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// puts `Child`'s bare call, which the changed base moves, where a fresh index puts it.
    #[test]
    fn a_scala_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let version = Some(crate::scala_surfaces::VERSION.to_string());
        let dir = TestDir::new("scala-surface-fail");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            SCALA_ROOT,
            SCALA_OTHER,
            SCALA_BASE_ROOT,
            SCALA_CHILD,
            SCALA_SPARE,
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(scala_marker(&db), version);

        let fail_once = |paths: &[&str]| {
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, paths.iter().copied());
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );
        };

        write_files(dir.path(), &[SCALA_BASE_OTHER]);
        fail_once(&["src/app/Base.scala"]);
        sync_changed_paths(dir.path(), &db, ["src/app/Base.scala"]).unwrap();
        assert_eq!(scala_marker(&db), version);
        let fresh = [
            SCALA_ROOT,
            SCALA_OTHER,
            SCALA_BASE_OTHER,
            SCALA_CHILD,
            SCALA_SPARE,
        ];
        assert_eq!(
            edge_projection(&db),
            fresh_edges("scala-surface-fail-other", &fresh)
        );
        assert!(
            edge_projection(&db)
                .iter()
                .any(|edge| edge.contains("Child::go -[calls]-> src/app/Other.scala")),
            "{:#?}",
            edge_projection(&db)
        );

        write_files(dir.path(), &[SCALA_BASE_ROOT]);
        fail_once(&["src/app/Base.scala"]);
        write_files(dir.path(), &[SCALA_SPARE_EDITED]);
        sync_changed_paths(
            dir.path(),
            &db,
            ["src/app/Base.scala", "src/app/Spare.scala"],
        )
        .unwrap();
        assert_eq!(scala_marker(&db), version);
        let fresh = [
            SCALA_ROOT,
            SCALA_OTHER,
            SCALA_BASE_ROOT,
            SCALA_CHILD,
            SCALA_SPARE_EDITED,
        ];
        assert_eq!(
            edge_projection(&db),
            fresh_edges("scala-surface-fail-root", &fresh)
        );
    }

    /// W4-SC-01: an index without the Scala marker or its surface rows (built
    /// before them) has every Scala file re-resolved and every row rebuilt by
    /// its next sync: the bare call an older sync left without its edge comes
    /// back.
    #[test]
    fn an_index_without_the_scala_marker_rebuilds_the_surface_rows() {
        let version = Some(crate::scala_surfaces::VERSION.to_string());
        let dir = TestDir::new("scala-surface-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            SCALA_ROOT,
            SCALA_OTHER,
            SCALA_BASE_ROOT,
            SCALA_CHILD,
            SCALA_SPARE,
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(scala_marker(&db), version);
        let rows = scala_rows(&db);
        assert!(
            rows.iter()
                .any(|(key, _)| key == "scala_surface:src/app/Base.scala"),
            "{rows:#?}"
        );
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE qualified_name = 'Root::assist')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::scala_scope::SURFACE_ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .delete_project_metadata(crate::scala_surfaces::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        write_files(dir.path(), &[SCALA_SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, ["src/app/Spare.scala"]).unwrap();
        assert_eq!(scala_marker(&db), version);
        let mut rebuilt = scala_rows(&db);
        let mut wanted = rows;
        // The edited file's row is its new one.
        rebuilt.retain(|(key, _)| key != "scala_surface:src/app/Spare.scala");
        wanted.retain(|(key, _)| key != "scala_surface:src/app/Spare.scala");
        assert_eq!(rebuilt, wanted);
        assert_eq!(edge_projection(&db), expected);
    }

    fn csharp_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::csharp_surfaces::VERSION_KEY)
            .unwrap()
    }

    fn csharp_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::csharp_types::SURFACE_ROW_KEY_PREFIX)
            .unwrap()
    }

    const CSHARP_BASE: (&str, &str) = (
        "src/Lib/Base.cs",
        "namespace Lib\n{\n    public class Reader\n    {\n        internal enum State { Start, Done }\n    }\n}\n",
    );
    const CSHARP_MIDDLE_READER: (&str, &str) = (
        "src/Lib/Middle.cs",
        "namespace Lib\n{\n    public class Middle : Reader\n    {\n    }\n}\n",
    );
    const CSHARP_MIDDLE_ALONE: (&str, &str) = (
        "src/Lib/Middle.cs",
        "namespace Lib\n{\n    public class Middle\n    {\n    }\n}\n",
    );
    const CSHARP_LEAF: (&str, &str) = (
        "src/Lib/Leaf.cs",
        "namespace Lib\n{\n    public class Leaf : Middle\n    {\n        object Peek() => State.Start;\n    }\n}\n",
    );
    const CSHARP_SPARE: (&str, &str) = (
        "src/Lib/Spare.cs",
        "namespace Lib\n{\n    public class Spare\n    {\n    }\n}\n",
    );
    const CSHARP_SPARE_EDITED: (&str, &str) = (
        "src/Lib/Spare.cs",
        "namespace Lib\n{\n    public class Spare\n    {\n        int Count() => 1;\n    }\n}\n",
    );

    fn leaf_reaches_state(db: &Path) -> bool {
        edge_projection(db)
            .iter()
            .any(|edge| edge.contains("Leaf::Peek -[references]-> src/Lib/Base.cs"))
    }

    /// W4-CS-01: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// puts `Leaf`'s reference to the nested `State`, which the changed middle type moves, where a
    /// fresh index puts it.
    #[test]
    fn a_csharp_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let version = Some(crate::csharp_surfaces::VERSION.to_string());
        let dir = TestDir::new("csharp-surface-fail");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [CSHARP_BASE, CSHARP_MIDDLE_READER, CSHARP_LEAF, CSHARP_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(csharp_marker(&db), version);
        assert!(leaf_reaches_state(&db), "{:#?}", edge_projection(&db));

        let fail_once = |paths: &[&str]| {
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, paths.iter().copied());
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );
        };

        write_files(dir.path(), &[CSHARP_MIDDLE_ALONE]);
        fail_once(&["src/Lib/Middle.cs"]);
        sync_changed_paths(dir.path(), &db, ["src/Lib/Middle.cs"]).unwrap();
        assert_eq!(csharp_marker(&db), version);
        let fresh = [CSHARP_BASE, CSHARP_MIDDLE_ALONE, CSHARP_LEAF, CSHARP_SPARE];
        assert_eq!(
            edge_projection(&db),
            fresh_edges("csharp-surface-fail-alone", &fresh)
        );
        assert!(!leaf_reaches_state(&db), "{:#?}", edge_projection(&db));

        write_files(dir.path(), &[CSHARP_MIDDLE_READER]);
        fail_once(&["src/Lib/Middle.cs"]);
        write_files(dir.path(), &[CSHARP_SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, ["src/Lib/Middle.cs", "src/Lib/Spare.cs"]).unwrap();
        assert_eq!(csharp_marker(&db), version);
        let fresh = [
            CSHARP_BASE,
            CSHARP_MIDDLE_READER,
            CSHARP_LEAF,
            CSHARP_SPARE_EDITED,
        ];
        assert_eq!(
            edge_projection(&db),
            fresh_edges("csharp-surface-fail-reader", &fresh)
        );
        assert!(leaf_reaches_state(&db), "{:#?}", edge_projection(&db));
    }

    /// W4-CS-01: an index without the C# marker or its surface rows (built
    /// before them) has every C# file re-resolved and every row rebuilt by its
    /// next sync: the reference an older sync left without its edge comes
    /// back.
    #[test]
    fn an_index_without_the_csharp_marker_rebuilds_the_surface_rows() {
        let version = Some(crate::csharp_surfaces::VERSION.to_string());
        let dir = TestDir::new("csharp-surface-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [CSHARP_BASE, CSHARP_MIDDLE_READER, CSHARP_LEAF, CSHARP_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(csharp_marker(&db), version);
        let rows = csharp_rows(&db);
        assert!(
            rows.iter()
                .any(|(key, _)| key == "csharp_surface:src/Lib/Middle.cs"),
            "{rows:#?}"
        );
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'references' AND target = (SELECT id FROM \
                     nodes WHERE qualified_name = 'Lib::Reader::State')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the reference edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::csharp_types::SURFACE_ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .delete_project_metadata(crate::csharp_surfaces::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        write_files(dir.path(), &[CSHARP_SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, ["src/Lib/Spare.cs"]).unwrap();
        assert_eq!(csharp_marker(&db), version);
        assert_eq!(csharp_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    fn member_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::member_surfaces::VERSION_KEY)
            .unwrap()
    }

    fn member_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::member_types::SURFACE_ROW_KEY_PREFIX)
            .unwrap()
    }

    const MEMBER_JSON: (&str, &str) = (
        "src/Json/JsonWriter.cs",
        "namespace App.Json;\n\npublic class JsonWriter\n{\n    public void WriteValue(string value) { }\n}\n",
    );
    const MEMBER_OTHER: (&str, &str) = (
        "src/Json/OtherWriter.cs",
        "namespace App.Json;\n\npublic class OtherWriter\n{\n    public void WriteValue(string value) { }\n}\n",
    );
    const MEMBER_BASE_JSON: (&str, &str) = (
        "src/Json/WriterBase.cs",
        "namespace App.Json;\n\npublic abstract class WriterBase\n{\n    protected JsonWriter Writer { get; set; }\n}\n",
    );
    const MEMBER_BASE_OTHER: (&str, &str) = (
        "src/Json/WriterBase.cs",
        "namespace App.Json;\n\npublic abstract class WriterBase\n{\n    protected OtherWriter Writer { get; set; }\n}\n",
    );
    const MEMBER_TRACE: (&str, &str) = (
        "src/Json/TraceWriter.cs",
        "namespace App.Json;\n\npublic class TraceWriter : WriterBase\n{\n    public void Trace(string value)\n    {\n        Writer.WriteValue(value);\n    }\n}\n",
    );
    const MEMBER_SPARE: (&str, &str) = (
        "src/Json/Spare.cs",
        "namespace App.Json;\n\npublic class Spare\n{\n}\n",
    );
    const MEMBER_SPARE_EDITED: (&str, &str) = (
        "src/Json/Spare.cs",
        "namespace App.Json;\n\npublic class Spare\n{\n    int Count() => 1;\n}\n",
    );

    fn trace_reaches(db: &Path, file: &str) -> bool {
        edge_projection(db)
            .iter()
            .any(|edge| edge.contains(&format!("TraceWriter::Trace -[calls]-> {file}")))
    }

    /// W4-CS-03: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// puts `TraceWriter`'s call through the member its base declares where a fresh index puts it.
    #[test]
    fn a_member_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let version = Some(crate::member_surfaces::VERSION.to_string());
        let dir = TestDir::new("member-surface-fail");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            MEMBER_JSON,
            MEMBER_OTHER,
            MEMBER_BASE_JSON,
            MEMBER_TRACE,
            MEMBER_SPARE,
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(member_marker(&db), version);
        assert!(
            trace_reaches(&db, "src/Json/JsonWriter.cs"),
            "{:#?}",
            edge_projection(&db)
        );

        let fail_once = |paths: &[&str]| {
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, paths.iter().copied());
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );
        };

        write_files(dir.path(), &[MEMBER_BASE_OTHER]);
        fail_once(&["src/Json/WriterBase.cs"]);
        sync_changed_paths(dir.path(), &db, ["src/Json/WriterBase.cs"]).unwrap();
        assert_eq!(member_marker(&db), version);
        let fresh = [
            MEMBER_JSON,
            MEMBER_OTHER,
            MEMBER_BASE_OTHER,
            MEMBER_TRACE,
            MEMBER_SPARE,
        ];
        assert_eq!(
            edge_projection(&db),
            fresh_edges("member-surface-fail-other", &fresh)
        );
        assert!(
            trace_reaches(&db, "src/Json/OtherWriter.cs"),
            "{:#?}",
            edge_projection(&db)
        );

        write_files(dir.path(), &[MEMBER_BASE_JSON]);
        fail_once(&["src/Json/WriterBase.cs"]);
        write_files(dir.path(), &[MEMBER_SPARE_EDITED]);
        sync_changed_paths(
            dir.path(),
            &db,
            ["src/Json/WriterBase.cs", "src/Json/Spare.cs"],
        )
        .unwrap();
        assert_eq!(member_marker(&db), version);
        let fresh = [
            MEMBER_JSON,
            MEMBER_OTHER,
            MEMBER_BASE_JSON,
            MEMBER_TRACE,
            MEMBER_SPARE_EDITED,
        ];
        assert_eq!(
            edge_projection(&db),
            fresh_edges("member-surface-fail-json", &fresh)
        );
        assert!(
            trace_reaches(&db, "src/Json/JsonWriter.cs"),
            "{:#?}",
            edge_projection(&db)
        );
    }

    /// W4-CS-03: an index without the member marker or its rows (built before
    /// them) has every member-typed file re-resolved and every row rebuilt by
    /// its next sync: the call an older sync left without its edge comes
    /// back.
    #[test]
    fn an_index_without_the_member_marker_rebuilds_the_surface_rows() {
        let version = Some(crate::member_surfaces::VERSION.to_string());
        let dir = TestDir::new("member-surface-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            MEMBER_JSON,
            MEMBER_OTHER,
            MEMBER_BASE_JSON,
            MEMBER_TRACE,
            MEMBER_SPARE,
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(member_marker(&db), version);
        let rows = member_rows(&db);
        assert!(
            rows.iter()
                .any(|(key, _)| key == "member_surface:src/Json/WriterBase.cs"),
            "{rows:#?}"
        );
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE qualified_name = 'App.Json::JsonWriter::WriteValue')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::member_types::SURFACE_ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .delete_project_metadata(crate::member_surfaces::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        write_files(dir.path(), &[MEMBER_SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, ["src/Json/Spare.cs"]).unwrap();
        assert_eq!(member_marker(&db), version);
        let mut rebuilt = member_rows(&db);
        let mut wanted = rows;
        // The edited file's row is its new one.
        rebuilt.retain(|(key, _)| key != "member_surface:src/Json/Spare.cs");
        wanted.retain(|(key, _)| key != "member_surface:src/Json/Spare.cs");
        assert_eq!(rebuilt, wanted);
        assert_eq!(edge_projection(&db), expected);
    }

    /// W4-DART-03: Dart files have member surface rows too (a member read
    /// types its receiver by the fields of the classes around it, a chain
    /// link by their statements), so an index whose member marker is
    /// missing, or at a version before the rows held what is read now,
    /// re-resolves every Dart file once and writes their rows.
    #[test]
    fn an_index_without_the_member_marker_rebuilds_the_dart_rows() {
        const SHAPES: (&str, &str) = ("lib/shapes.dart", "class Box {\n  int get area => 1;\n}\n");
        const BASE: (&str, &str) = (
            "lib/base.dart",
            "import 'shapes.dart';\n\nclass Base {\n  Base(this.shape);\n  final Box shape;\n}\n",
        );
        const SUB: (&str, &str) = (
            "lib/sub.dart",
            "import 'base.dart';\n\nclass Sub extends Base {\n  Sub(super.shape);\n\n  int measure() => shape.area;\n}\n",
        );
        const SPARE: (&str, &str) = ("lib/spare.dart", "int spare() => 1;\n");
        const SPARE_EDITED: (&str, &str) = ("lib/spare.dart", "int spare() => 2;\n");
        let version = Some(crate::member_surfaces::VERSION.to_string());
        let dir = TestDir::new("member-surface-dart-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [("pubspec.yaml", "name: app\n"), SHAPES, BASE, SUB, SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(member_marker(&db), version);
        let rows = member_rows(&db);
        assert!(
            rows.iter()
                .any(|(key, _)| key == "member_surface:lib/base.dart"),
            "{rows:#?}"
        );
        let expected = edge_projection(&db);
        assert!(
            expected
                .iter()
                .any(|edge| edge.contains("Sub::measure -[calls]-> lib/shapes.dart")),
            "{expected:#?}"
        );
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE qualified_name = 'Box::area')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the read edge an older index lacked");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::member_types::SURFACE_ROW_KEY_PREFIX,
                )
                .unwrap();
            // The version before Dart rows kept their statements
            // (W4-DART-03b).
            store
                .set_project_metadata(crate::member_surfaces::VERSION_KEY, "3")
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        write_files(dir.path(), &[SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, ["lib/spare.dart"]).unwrap();
        assert_eq!(member_marker(&db), version);
        assert_eq!(member_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    fn ruby_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::ruby_heads::VERSION_KEY)
            .unwrap()
    }

    fn ruby_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::ruby_scope::HEAD_ROW_KEY_PREFIX)
            .unwrap()
    }

    const RUBY_HELPERS: (&str, &str) = (
        "lib/helpers.rb",
        "module Helpers\n  def helper\n    1\n  end\nend\n",
    );
    const RUBY_OTHER_HELPERS: (&str, &str) = (
        "lib/other_helpers.rb",
        "module OtherHelpers\n  def helper\n    2\n  end\nend\n",
    );
    const RUBY_BASE_HELPERS: (&str, &str) = ("lib/base.rb", "class Base\n  include Helpers\nend\n");
    const RUBY_BASE_OTHER: (&str, &str) =
        ("lib/base.rb", "class Base\n  include OtherHelpers\nend\n");
    const RUBY_FOO: (&str, &str) = (
        "lib/foo.rb",
        "class Foo < Base\n  def run\n    helper()\n  end\nend\n",
    );
    const RUBY_SPARE: (&str, &str) = ("lib/spare.rb", "class Spare\nend\n");
    const RUBY_SPARE_EDITED: (&str, &str) = (
        "lib/spare.rb",
        "class Spare\n  def count\n    1\n  end\nend\n",
    );

    fn ruby_run_reaches(db: &Path, file: &str) -> bool {
        edge_projection(db)
            .iter()
            .any(|edge| edge.contains(&format!("Foo::run -[calls]-> {file}")))
    }

    /// W4-RB-01: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// puts `Foo`'s bare call through the module its superclass mixes in where a fresh index puts
    /// it.
    #[test]
    fn a_ruby_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let version = Some(crate::ruby_heads::VERSION.to_string());
        let dir = TestDir::new("ruby-heads-fail");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            RUBY_HELPERS,
            RUBY_OTHER_HELPERS,
            RUBY_BASE_HELPERS,
            RUBY_FOO,
            RUBY_SPARE,
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(ruby_marker(&db), version);
        assert!(
            ruby_run_reaches(&db, "lib/helpers.rb"),
            "{:#?}",
            edge_projection(&db)
        );

        let fail_once = |paths: &[&str]| {
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, paths.iter().copied());
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );
        };

        write_files(dir.path(), &[RUBY_BASE_OTHER]);
        fail_once(&["lib/base.rb"]);
        sync_changed_paths(dir.path(), &db, ["lib/base.rb"]).unwrap();
        assert_eq!(ruby_marker(&db), version);
        let fresh = [
            RUBY_HELPERS,
            RUBY_OTHER_HELPERS,
            RUBY_BASE_OTHER,
            RUBY_FOO,
            RUBY_SPARE,
        ];
        assert_eq!(
            edge_projection(&db),
            fresh_edges("ruby-heads-fail-other", &fresh)
        );
        assert!(
            ruby_run_reaches(&db, "lib/other_helpers.rb"),
            "{:#?}",
            edge_projection(&db)
        );

        write_files(dir.path(), &[RUBY_BASE_HELPERS]);
        fail_once(&["lib/base.rb"]);
        write_files(dir.path(), &[RUBY_SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, ["lib/base.rb", "lib/spare.rb"]).unwrap();
        assert_eq!(ruby_marker(&db), version);
        let fresh = [
            RUBY_HELPERS,
            RUBY_OTHER_HELPERS,
            RUBY_BASE_HELPERS,
            RUBY_FOO,
            RUBY_SPARE_EDITED,
        ];
        assert_eq!(
            edge_projection(&db),
            fresh_edges("ruby-heads-fail-helpers", &fresh)
        );
        assert!(
            ruby_run_reaches(&db, "lib/helpers.rb"),
            "{:#?}",
            edge_projection(&db)
        );
    }

    /// W4-RB-01: an index without the Ruby marker or its rows (built before
    /// them) has every Ruby file re-resolved and every row rebuilt by its
    /// next sync: the bare call an older sync left without its edge comes
    /// back.
    #[test]
    fn an_index_without_the_ruby_marker_rebuilds_the_head_rows() {
        let version = Some(crate::ruby_heads::VERSION.to_string());
        let dir = TestDir::new("ruby-heads-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            RUBY_HELPERS,
            RUBY_OTHER_HELPERS,
            RUBY_BASE_HELPERS,
            RUBY_FOO,
            RUBY_SPARE,
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(ruby_marker(&db), version);
        let rows = ruby_rows(&db);
        assert!(
            rows.iter().any(|(key, _)| key == "ruby_heads:lib/base.rb"),
            "{rows:#?}"
        );
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE qualified_name = 'Helpers::helper')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::ruby_scope::HEAD_ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .delete_project_metadata(crate::ruby_heads::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        write_files(dir.path(), &[RUBY_SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, ["lib/spare.rb"]).unwrap();
        assert_eq!(ruby_marker(&db), version);
        let mut rebuilt = ruby_rows(&db);
        let mut wanted = rows;
        // The edited file's row is its new one.
        rebuilt.retain(|(key, _)| key != "ruby_heads:lib/spare.rb");
        wanted.retain(|(key, _)| key != "ruby_heads:lib/spare.rb");
        assert_eq!(rebuilt, wanted);
        assert_eq!(edge_projection(&db), expected);
    }

    fn cfml_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::cfml_heads::VERSION_KEY)
            .unwrap()
    }

    fn cfml_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::cfml_scope::HEAD_ROW_KEY_PREFIX)
            .unwrap()
    }

    const CFML_FIRST: (&str, &str) = (
        "system/First.cfc",
        "component {\n  function getSetting( name ) {\n    return 1;\n  }\n}\n",
    );
    const CFML_SECOND: (&str, &str) = (
        "system/Second.cfc",
        "component {\n  function getSetting( name ) {\n    return 2;\n  }\n}\n",
    );
    const CFML_MIDDLE_FIRST: (&str, &str) =
        ("system/Middle.cfc", "component extends=\"First\" {\n}\n");
    const CFML_MIDDLE_SECOND: (&str, &str) =
        ("system/Middle.cfc", "component extends=\"Second\" {\n}\n");
    const CFML_HANDLER: (&str, &str) = (
        "system/Handler.cfc",
        "component extends=\"Middle\" {\n  function index() {\n    return getSetting( \"appName\" );\n  }\n}\n",
    );
    const CFML_SPARE: (&str, &str) = ("system/Spare.cfc", "component {\n}\n");
    const CFML_SPARE_EDITED: (&str, &str) = (
        "system/Spare.cfc",
        "component {\n  function count() {\n    return 1;\n  }\n}\n",
    );

    fn cfml_index_reaches(db: &Path, file: &str) -> bool {
        edge_projection(db)
            .iter()
            .any(|edge| edge.contains(&format!("Handler::index -[calls]-> {file}")))
    }

    /// W4-CF-01: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// puts the handler's bare call through the chain its middle component extends where a fresh
    /// index puts it.
    #[test]
    fn a_cfml_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let version = Some(crate::cfml_heads::VERSION.to_string());
        let dir = TestDir::new("cfml-heads-fail");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            CFML_FIRST,
            CFML_SECOND,
            CFML_MIDDLE_FIRST,
            CFML_HANDLER,
            CFML_SPARE,
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(cfml_marker(&db), version);
        assert!(
            cfml_index_reaches(&db, "system/First.cfc"),
            "{:#?}",
            edge_projection(&db)
        );

        let fail_once = |paths: &[&str]| {
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, paths.iter().copied());
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );
        };

        write_files(dir.path(), &[CFML_MIDDLE_SECOND]);
        fail_once(&["system/Middle.cfc"]);
        sync_changed_paths(dir.path(), &db, ["system/Middle.cfc"]).unwrap();
        assert_eq!(cfml_marker(&db), version);
        let fresh = [
            CFML_FIRST,
            CFML_SECOND,
            CFML_MIDDLE_SECOND,
            CFML_HANDLER,
            CFML_SPARE,
        ];
        assert_eq!(
            edge_projection(&db),
            fresh_edges("cfml-heads-fail-second", &fresh)
        );
        assert!(
            cfml_index_reaches(&db, "system/Second.cfc"),
            "{:#?}",
            edge_projection(&db)
        );

        write_files(dir.path(), &[CFML_MIDDLE_FIRST]);
        fail_once(&["system/Middle.cfc"]);
        write_files(dir.path(), &[CFML_SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, ["system/Middle.cfc", "system/Spare.cfc"]).unwrap();
        assert_eq!(cfml_marker(&db), version);
        let fresh = [
            CFML_FIRST,
            CFML_SECOND,
            CFML_MIDDLE_FIRST,
            CFML_HANDLER,
            CFML_SPARE_EDITED,
        ];
        assert_eq!(
            edge_projection(&db),
            fresh_edges("cfml-heads-fail-first", &fresh)
        );
        assert!(
            cfml_index_reaches(&db, "system/First.cfc"),
            "{:#?}",
            edge_projection(&db)
        );
    }

    const CFML_USER_A: (&str, &str) = (
        "a/UserService.cfc",
        "component {\n  function save(any u) {\n    return u;\n  }\n}\n",
    );
    const CFML_USER_B: (&str, &str) = (
        "b/UserService.cfc",
        "component {\n  function save(any u) {\n    return u;\n  }\n}\n",
    );
    const CFML_TYPED_TEMPLATE: (&str, &str) = (
        "views/page.cfm",
        "<cfset svc = new UserService()>\n<cfoutput>#svc.save(1)#</cfoutput>\n",
    );
    const CFML_TYPED_SCRIPT: (&str, &str) =
        ("views/run.cfs", "svc = new UserService();\nsvc.save(2);\n");

    /// W4-CF-02: a sync that removes one of two same-named components and fails before resolving is
    /// rolled back whole, leaving the index as it was; its retry, beside an unrelated change,
    /// brings the typed calls of a template and a script to the remaining component as a fresh
    /// index has them.
    #[test]
    fn a_cfml_typed_call_reaches_the_remaining_namesake_once_a_failed_removal_is_retried() {
        let reaches = |db: &Path| {
            edge_projection(db)
                .iter()
                .filter(|edge| edge.contains("-[calls]-> a/UserService.cfc"))
                .count()
        };
        for unrelated in [false, true] {
            let dir = TestDir::new(if unrelated {
                "cfml-typed-fail-unrelated"
            } else {
                "cfml-typed-fail"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [
                CFML_USER_A,
                CFML_USER_B,
                CFML_TYPED_TEMPLATE,
                CFML_TYPED_SCRIPT,
                CFML_SPARE,
            ];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert_eq!(reaches(&db), 0, "{:#?}", edge_projection(&db));

            std::fs::remove_file(dir.path().join(CFML_USER_B.0)).unwrap();
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, [CFML_USER_B.0]);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );

            let spare = if unrelated {
                write_files(dir.path(), &[CFML_SPARE_EDITED]);
                sync_changed_paths(dir.path(), &db, [CFML_USER_B.0, CFML_SPARE.0]).unwrap();
                CFML_SPARE_EDITED
            } else {
                sync_changed_paths(dir.path(), &db, [CFML_USER_B.0]).unwrap();
                CFML_SPARE
            };
            assert_eq!(
                cfml_marker(&db),
                Some(crate::cfml_heads::VERSION.to_string())
            );
            let fresh = [CFML_USER_A, CFML_TYPED_TEMPLATE, CFML_TYPED_SCRIPT, spare];
            let name = if unrelated {
                "cfml-typed-fresh-unrelated"
            } else {
                "cfml-typed-fresh"
            };
            assert_eq!(edge_projection(&db), fresh_edges(name, &fresh));
            assert_eq!(reaches(&db), 2, "{:#?}", edge_projection(&db));
        }
    }

    fn swift_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::swift_heads::VERSION_KEY)
            .unwrap()
    }

    const SWIFT_CHANNEL: (&str, &str) = (
        "Sources/Core/Channel.swift",
        "class BaseChannel {\n    enum ReadResult { case some, none }\n}\nclass OtherChannel {\n}\n",
    );
    const SWIFT_MIDDLE_BASE: (&str, &str) = (
        "Sources/Core/Middle.swift",
        "class MiddleChannel: BaseChannel {\n}\n",
    );
    const SWIFT_MIDDLE_OTHER: (&str, &str) = (
        "Sources/Core/Middle.swift",
        "class MiddleChannel: OtherChannel {\n}\n",
    );
    const SWIFT_STREAM: (&str, &str) = (
        "Sources/Core/Stream.swift",
        "final class StreamChannel: MiddleChannel {\n    var last: ReadResult?\n}\n",
    );
    const SWIFT_SPARE: (&str, &str) = ("Sources/Core/Spare.swift", "struct Spare {\n}\n");
    const SWIFT_SPARE_EDITED: (&str, &str) = (
        "Sources/Core/Spare.swift",
        "struct Spare {\n    let count = 1\n}\n",
    );

    /// W4-SW-01: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// puts the subclass's bare nested type, out of scope once the middle class names another
    /// superclass, where a fresh index puts it.
    #[test]
    fn a_swift_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let in_scope = |db: &Path| {
            edge_projection(db)
                .iter()
                .any(|edge| edge.contains("StreamChannel -[references]-> Sources/Core/Channel.swift:BaseChannel::ReadResult"))
        };
        for unrelated in [false, true] {
            let dir = TestDir::new(if unrelated {
                "swift-heads-fail-unrelated"
            } else {
                "swift-heads-fail"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [SWIFT_CHANNEL, SWIFT_MIDDLE_BASE, SWIFT_STREAM, SWIFT_SPARE];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert_eq!(
                swift_marker(&db),
                Some(crate::swift_heads::VERSION.to_string())
            );
            assert!(in_scope(&db), "{:#?}", edge_projection(&db));

            write_files(dir.path(), &[SWIFT_MIDDLE_OTHER]);
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, [SWIFT_MIDDLE_OTHER.0]);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );

            let spare = if unrelated {
                write_files(dir.path(), &[SWIFT_SPARE_EDITED]);
                sync_changed_paths(dir.path(), &db, [SWIFT_MIDDLE_OTHER.0, SWIFT_SPARE.0]).unwrap();
                SWIFT_SPARE_EDITED
            } else {
                sync_changed_paths(dir.path(), &db, [SWIFT_MIDDLE_OTHER.0]).unwrap();
                SWIFT_SPARE
            };
            assert_eq!(
                swift_marker(&db),
                Some(crate::swift_heads::VERSION.to_string())
            );
            let fresh = [SWIFT_CHANNEL, SWIFT_MIDDLE_OTHER, SWIFT_STREAM, spare];
            let name = if unrelated {
                "swift-heads-fresh-unrelated"
            } else {
                "swift-heads-fresh"
            };
            assert_eq!(edge_projection(&db), fresh_edges(name, &fresh));
            assert!(!in_scope(&db), "{:#?}", edge_projection(&db));
        }
    }

    fn objc_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::objc_heads::VERSION_KEY)
            .unwrap()
    }

    const OBJC_BASE: (&str, &str) = (
        "Core/SDBase.m",
        "@interface SDBase : NSObject\n@end\n@implementation SDBase\n- (void)prepare {\n}\n@end\n",
    );
    const OBJC_OTHER: (&str, &str) = (
        "Core/SDOther.m",
        "@interface SDOther : NSObject\n@end\n@implementation SDOther\n- (void)prepare {\n}\n@end\n",
    );
    const OBJC_MIDDLE_BASE: (&str, &str) =
        ("Core/SDMiddle.h", "@interface SDMiddle : SDBase\n@end\n");
    const OBJC_MIDDLE_OTHER: (&str, &str) =
        ("Core/SDMiddle.h", "@interface SDMiddle : SDOther\n@end\n");
    const OBJC_CACHE: (&str, &str) = (
        "Core/SDCache.m",
        "@interface SDCache : SDMiddle\n@end\n@implementation SDCache\n- (void)run {\n    [self prepare];\n}\n@end\n",
    );
    const OBJC_SPARE: (&str, &str) = ("Core/SDSpare.m", "@interface SDSpare : NSObject\n@end\n");
    const OBJC_SPARE_EDITED: (&str, &str) = (
        "Core/SDSpare.m",
        "@interface SDSpare : NSObject\n@property (nonatomic) NSURL *url;\n@end\n",
    );

    /// W4-SW-04: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// puts the subclass's `[self prepare]`, whose hierarchy now passes the other base, where a
    /// fresh index puts it.
    #[test]
    fn an_objc_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let to_other = |db: &Path| {
            edge_projection(db).iter().any(|edge| {
                edge.contains("SDCache::run -[calls]-> Core/SDOther.m:SDOther::prepare")
            })
        };
        for unrelated in [false, true] {
            let dir = TestDir::new(if unrelated {
                "objc-heads-fail-unrelated"
            } else {
                "objc-heads-fail"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [
                OBJC_BASE,
                OBJC_OTHER,
                OBJC_MIDDLE_BASE,
                OBJC_CACHE,
                OBJC_SPARE,
            ];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert_eq!(
                objc_marker(&db),
                Some(crate::objc_heads::VERSION.to_string())
            );
            assert!(!to_other(&db), "{:#?}", edge_projection(&db));

            write_files(dir.path(), &[OBJC_MIDDLE_OTHER]);
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, [OBJC_MIDDLE_OTHER.0]);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );

            let spare = if unrelated {
                write_files(dir.path(), &[OBJC_SPARE_EDITED]);
                sync_changed_paths(dir.path(), &db, [OBJC_MIDDLE_OTHER.0, OBJC_SPARE.0]).unwrap();
                OBJC_SPARE_EDITED
            } else {
                sync_changed_paths(dir.path(), &db, [OBJC_MIDDLE_OTHER.0]).unwrap();
                OBJC_SPARE
            };
            assert_eq!(
                objc_marker(&db),
                Some(crate::objc_heads::VERSION.to_string())
            );
            let fresh = [OBJC_BASE, OBJC_OTHER, OBJC_MIDDLE_OTHER, OBJC_CACHE, spare];
            let name = if unrelated {
                "objc-heads-fresh-unrelated"
            } else {
                "objc-heads-fresh"
            };
            assert_eq!(edge_projection(&db), fresh_edges(name, &fresh));
            assert!(to_other(&db), "{:#?}", edge_projection(&db));
        }
    }

    fn objc_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::objc_scope::HEAD_ROW_KEY_PREFIX)
            .unwrap()
    }

    /// W4-SW-04: an index whose Objective-C marker and rows alone are gone
    /// (the other markers written back) has every Objective-C file
    /// re-resolved and every row rebuilt by its next sync, even one with
    /// nothing changed: the self-send an older sync lost comes back.
    #[test]
    fn an_index_without_only_the_objc_marker_rebuilds_its_rows_with_nothing_changed() {
        let version = Some(crate::objc_heads::VERSION.to_string());
        let dir = TestDir::new("objc-heads-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            OBJC_BASE,
            OBJC_OTHER,
            OBJC_MIDDLE_BASE,
            OBJC_CACHE,
            OBJC_SPARE,
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(objc_marker(&db), version);
        let rows = objc_rows(&db);
        assert!(
            rows.iter()
                .any(|(key, _)| key == "objc_heads:Core/SDMiddle.h"),
            "{rows:#?}"
        );
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE qualified_name = 'SDBase::prepare')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::objc_scope::HEAD_ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .delete_project_metadata(crate::objc_heads::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        assert_eq!(
            swift_marker(&db),
            Some(crate::swift_heads::VERSION.to_string()),
            "the other markers stay"
        );
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(objc_marker(&db), version);
        assert_eq!(objc_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    fn php_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::php_heads::VERSION_KEY)
            .unwrap()
    }

    const PHP_BASE: (&str, &str) = (
        "src/Base.php",
        "<?php\nnamespace App;\n\nclass Base\n{\n    public function prepare() {}\n}\n",
    );
    const PHP_OTHER: (&str, &str) = (
        "src/Other.php",
        "<?php\nnamespace App;\n\nclass Other\n{\n    public function prepare() {}\n}\n",
    );
    const PHP_MIDDLE_BASE: (&str, &str) = (
        "src/Middle.php",
        "<?php\nnamespace App;\n\nclass Middle extends Base\n{\n}\n",
    );
    const PHP_MIDDLE_OTHER: (&str, &str) = (
        "src/Middle.php",
        "<?php\nnamespace App;\n\nclass Middle extends Other\n{\n}\n",
    );
    const PHP_CHILD: (&str, &str) = (
        "src/Child.php",
        "<?php\nnamespace App;\n\nclass Child extends Middle\n{\n    public function run()\n    {\n        $this->prepare();\n    }\n}\n",
    );
    const PHP_SPARE: (&str, &str) = (
        "src/Spare.php",
        "<?php\nnamespace App;\n\nclass Spare\n{\n}\n",
    );
    const PHP_SPARE_EDITED: (&str, &str) = (
        "src/Spare.php",
        "<?php\nnamespace App;\n\nclass Spare\n{\n    public function idle() {}\n}\n",
    );

    /// W4-PHP-01: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// puts the subclass's `$this->prepare()`, whose ancestry now passes the other base, where a
    /// fresh index puts it.
    #[test]
    fn a_php_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let to_other = |db: &Path| {
            edge_projection(db).iter().any(|edge| {
                edge.contains("App::Child::run -[calls]-> src/Other.php:App::Other::prepare")
            })
        };
        for unrelated in [false, true] {
            let dir = TestDir::new(if unrelated {
                "php-heads-fail-unrelated"
            } else {
                "php-heads-fail"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [PHP_BASE, PHP_OTHER, PHP_MIDDLE_BASE, PHP_CHILD, PHP_SPARE];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert_eq!(php_marker(&db), Some(crate::php_heads::VERSION.to_string()));
            assert!(!to_other(&db), "{:#?}", edge_projection(&db));

            write_files(dir.path(), &[PHP_MIDDLE_OTHER]);
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, [PHP_MIDDLE_OTHER.0]);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );

            let spare = if unrelated {
                write_files(dir.path(), &[PHP_SPARE_EDITED]);
                sync_changed_paths(dir.path(), &db, [PHP_MIDDLE_OTHER.0, PHP_SPARE.0]).unwrap();
                PHP_SPARE_EDITED
            } else {
                sync_changed_paths(dir.path(), &db, [PHP_MIDDLE_OTHER.0]).unwrap();
                PHP_SPARE
            };
            assert_eq!(php_marker(&db), Some(crate::php_heads::VERSION.to_string()));
            let fresh = [PHP_BASE, PHP_OTHER, PHP_MIDDLE_OTHER, PHP_CHILD, spare];
            let name = if unrelated {
                "php-heads-fresh-unrelated"
            } else {
                "php-heads-fresh"
            };
            assert_eq!(edge_projection(&db), fresh_edges(name, &fresh));
            assert!(to_other(&db), "{:#?}", edge_projection(&db));
        }
    }

    fn php_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::php_scope::HEAD_ROW_KEY_PREFIX)
            .unwrap()
    }

    /// W4-PHP-01: an index whose PHP marker and rows alone are gone (the
    /// other markers written back) has every PHP file re-resolved and every
    /// row rebuilt by its next sync, even one with nothing changed: the
    /// `$this` call an older sync lost comes back.
    #[test]
    fn an_index_without_only_the_php_marker_rebuilds_its_rows_with_nothing_changed() {
        let version = Some(crate::php_heads::VERSION.to_string());
        let dir = TestDir::new("php-heads-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [PHP_BASE, PHP_OTHER, PHP_MIDDLE_BASE, PHP_CHILD, PHP_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(php_marker(&db), version);
        let rows = php_rows(&db);
        assert!(
            rows.iter()
                .any(|(key, _)| key == "php_heads:src/Middle.php"),
            "{rows:#?}"
        );
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE qualified_name = 'App::Base::prepare')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::php_scope::HEAD_ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .delete_project_metadata(crate::php_heads::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        assert_eq!(
            objc_marker(&db),
            Some(crate::objc_heads::VERSION.to_string()),
            "the other markers stay"
        );
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(php_marker(&db), version);
        assert_eq!(php_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    fn class_heads_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::class_heads::VERSION_KEY)
            .unwrap()
    }

    fn class_head_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(crate::class_heads::ROW_KEY_PREFIX)
            .unwrap()
    }

    const PY_BASE: (&str, &str) = (
        "pkg/base.py",
        "class Base:\n    @classmethod\n    def create(cls):\n        return cls()\n",
    );
    const PY_OTHER: (&str, &str) = (
        "pkg/other.py",
        "class Other:\n    @classmethod\n    def create(cls):\n        return cls()\n",
    );
    const PY_USER_BASE: (&str, &str) = (
        "pkg/user.py",
        "from pkg.base import Base\nfrom pkg.other import Other\n\n\nclass User(Base):\n    pass\n",
    );
    const PY_USER_OTHER: (&str, &str) = (
        "pkg/user.py",
        "from pkg.base import Base\nfrom pkg.other import Other\n\n\nclass User(Other):\n    pass\n",
    );
    const PY_SERVICE: (&str, &str) = (
        "pkg/service.py",
        "from pkg.user import User\n\n\ndef make():\n    return User.create()\n",
    );
    const PY_SPARE: (&str, &str) = ("pkg/spare.py", "def idle():\n    return 0\n");
    const PY_SPARE_EDITED: (&str, &str) = ("pkg/spare.py", "def idle():\n    return 1\n");

    /// W5-07: a sync failing after its mutations is rolled back whole, leaving the index as it was,
    /// and its retry (the watcher keeps a failed batch), alone or beside an unrelated change, puts
    /// `User.create()`, whose class now extends the other base, where a fresh index puts it.
    #[test]
    fn a_class_head_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let to_other = |db: &Path| {
            edge_projection(db)
                .iter()
                .any(|edge| edge.contains("make -[calls]-> pkg/other.py:Other::create"))
        };
        for unrelated in [false, true] {
            let dir = TestDir::new(if unrelated {
                "class-heads-fail-unrelated"
            } else {
                "class-heads-fail"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [PY_BASE, PY_OTHER, PY_USER_BASE, PY_SERVICE, PY_SPARE];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert_eq!(
                class_heads_marker(&db),
                Some(crate::class_heads::VERSION.to_string())
            );
            assert!(!to_other(&db), "{:#?}", edge_projection(&db));

            write_files(dir.path(), &[PY_USER_OTHER]);
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, [PY_USER_OTHER.0]);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );

            let spare = if unrelated {
                write_files(dir.path(), &[PY_SPARE_EDITED]);
                sync_changed_paths(dir.path(), &db, [PY_USER_OTHER.0, PY_SPARE.0]).unwrap();
                PY_SPARE_EDITED
            } else {
                sync_changed_paths(dir.path(), &db, [PY_USER_OTHER.0]).unwrap();
                PY_SPARE
            };
            assert_eq!(
                class_heads_marker(&db),
                Some(crate::class_heads::VERSION.to_string())
            );
            let fresh = [PY_BASE, PY_OTHER, PY_USER_OTHER, PY_SERVICE, spare];
            let name = if unrelated {
                "class-heads-fresh-unrelated"
            } else {
                "class-heads-fresh"
            };
            assert_eq!(edge_projection(&db), fresh_edges(name, &fresh));
            assert!(to_other(&db), "{:#?}", edge_projection(&db));
        }
    }

    /// W5-07: an index whose class-head marker and rows alone are gone (the
    /// other markers written back) has every file a walk reads re-resolved
    /// and every row rebuilt by its next sync, even one with nothing
    /// changed: the class-name call an older sync lost comes back.
    #[test]
    fn an_index_without_only_the_class_head_marker_rebuilds_its_rows_with_nothing_changed() {
        let version = Some(crate::class_heads::VERSION.to_string());
        let dir = TestDir::new("class-heads-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [PY_BASE, PY_OTHER, PY_USER_BASE, PY_SERVICE, PY_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(class_heads_marker(&db), version);
        let rows = class_head_rows(&db);
        assert!(
            rows.iter().any(|(key, _)| key == "class_heads:pkg/user.py"),
            "{rows:#?}"
        );
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE qualified_name = 'Base::create')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(crate::class_heads::ROW_KEY_PREFIX)
                .unwrap();
            store
                .delete_project_metadata(crate::class_heads::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        assert_eq!(
            php_marker(&db),
            Some(crate::php_heads::VERSION.to_string()),
            "the other markers stay"
        );
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(class_heads_marker(&db), version);
        assert_eq!(class_head_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    fn metadata(db: &Path, key: &str) -> Option<String> {
        Store::open(db).unwrap().get_project_metadata(key).unwrap()
    }

    const TS_CONFIG_PLAIN: (&str, &str) = ("tsconfig.json", "{\"compilerOptions\":{}}\n");
    const TS_CONFIG_PATHS: (&str, &str) = (
        "tsconfig.json",
        "{\"compilerOptions\":{\"baseUrl\":\".\",\"paths\":{\"@lib/*\":[\"src/lib/*\"]}}}\n",
    );
    const TS_MATH: (&str, &str) = (
        "src/lib/math.ts",
        "export function double(value: number): number {\n  return value * 2;\n}\n",
    );
    const TS_MAIN: (&str, &str) = (
        "src/main.ts",
        "import { double } from '@lib/math';\n\nexport function run(): number {\n  return double(2);\n}\n",
    );
    const TS_SPARE: (&str, &str) = ("src/spare.ts", "export const spare = 0;\n");
    const TS_SPARE_EDITED: (&str, &str) = ("src/spare.ts", "export const spare = 1;\n");

    /// Drops the import edge of `double`, as an older sync could have lost it.
    const DROP_DOUBLE_IMPORT: &str = "DELETE FROM edges WHERE kind = 'imports' AND target = \
         (SELECT id FROM nodes WHERE name = 'double' AND kind = 'function')";

    fn imports_double(db: &Path) -> bool {
        edge_projection(db)
            .iter()
            .any(|edge| edge.contains("src/main.ts -[imports]-> src/lib/math.ts:double"))
    }

    /// W5-06: a sync failing after a control file's change is rolled back whole, leaving the index
    /// as it was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated
    /// change, puts the alias import where a fresh index puts it.
    #[test]
    fn a_control_input_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        for unrelated in [false, true] {
            let dir = TestDir::new(if unrelated {
                "control-inputs-fail-unrelated"
            } else {
                "control-inputs-fail"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [TS_CONFIG_PLAIN, TS_MATH, TS_MAIN, TS_SPARE];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert_eq!(
                metadata(&db, crate::control_inputs::VERSION_KEY),
                Some(crate::control_inputs::VERSION.to_string())
            );
            assert!(!imports_double(&db), "{:#?}", edge_projection(&db));

            write_files(dir.path(), &[TS_CONFIG_PATHS]);
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, [TS_CONFIG_PATHS.0]);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );

            let spare = if unrelated {
                write_files(dir.path(), &[TS_SPARE_EDITED]);
                sync_changed_paths(dir.path(), &db, [TS_CONFIG_PATHS.0, TS_SPARE.0]).unwrap();
                TS_SPARE_EDITED
            } else {
                sync_changed_paths(dir.path(), &db, [TS_CONFIG_PATHS.0]).unwrap();
                TS_SPARE
            };
            assert_eq!(
                metadata(&db, crate::control_inputs::VERSION_KEY),
                Some(crate::control_inputs::VERSION.to_string())
            );
            let fresh = [TS_CONFIG_PATHS, TS_MATH, TS_MAIN, spare];
            let name = if unrelated {
                "control-inputs-fresh-unrelated"
            } else {
                "control-inputs-fresh"
            };
            assert_eq!(edge_projection(&db), fresh_edges(name, &fresh));
            assert!(imports_double(&db), "{:#?}", edge_projection(&db));
        }
    }

    /// W5-06: an index whose control marker alone is gone re-resolves every
    /// file of the three kinds once, but re-extracts none; one whose
    /// frameworks marker alone is gone re-extracts every file.
    #[test]
    fn a_missing_marker_reresolves_and_a_missing_frameworks_marker_reextracts() {
        let dir = TestDir::new("control-inputs-markers");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [TS_CONFIG_PATHS, TS_MATH, TS_MAIN, TS_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| conn.execute(DROP_DOUBLE_IMPORT, []))
                .unwrap();
            assert_eq!(dropped, 1, "the import edge an older sync lost");
            store
                .delete_project_metadata(crate::control_inputs::VERSION_KEY)
                .unwrap();
        }
        let outcome = sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(outcome.files_reindexed, 0, "no file is re-extracted");
        assert_eq!(edge_projection(&db), expected);
        assert_eq!(
            metadata(&db, crate::control_inputs::VERSION_KEY),
            Some(crate::control_inputs::VERSION.to_string())
        );

        Store::open(&db)
            .unwrap()
            .delete_project_metadata(crate::control_inputs::FRAMEWORKS_VERSION_KEY)
            .unwrap();
        let outcome = sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(
            outcome.files_reindexed, 3,
            "every source file is re-extracted"
        );
        assert_eq!(edge_projection(&db), expected);
        assert_eq!(
            metadata(&db, crate::control_inputs::FRAMEWORKS_VERSION_KEY),
            Some(crate::control_inputs::FRAMEWORKS_VERSION.to_string())
        );
    }

    /// W5-06: a control row that cannot be read counts as changed: its kind
    /// re-resolves whole and the row is rewritten.
    #[test]
    fn a_corrupt_control_row_counts_as_changed() {
        let dir = TestDir::new("control-inputs-corrupt");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [TS_CONFIG_PATHS, TS_MATH, TS_MAIN];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        let expected = edge_projection(&db);
        let row_key = crate::control_inputs::ControlKind::Js.row_key();
        let row = metadata(&db, &row_key).expect("the JS row");
        {
            let store = Store::open(&db).unwrap();
            store.connection().execute(DROP_DOUBLE_IMPORT, []).unwrap();
            store.set_project_metadata(&row_key, "not json").unwrap();
        }
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(edge_projection(&db), expected);
        assert_eq!(metadata(&db, &row_key), Some(row));
    }

    /// W5-06: a control file a watcher event names is read whole, so one
    /// replaced with its size and modification time kept still counts as
    /// changed.
    #[test]
    fn a_named_control_file_replaced_with_its_size_and_mtime_kept_is_compared() {
        let dir = TestDir::new("control-inputs-same-stat");
        let db = default_db_path(dir.path()).unwrap();
        // The same length as TS_CONFIG_PATHS, aliasing another folder.
        let elsewhere = (
            "tsconfig.json",
            "{\"compilerOptions\":{\"baseUrl\":\".\",\"paths\":{\"@lib/*\":[\"src/xyz/*\"]}}}\n",
        );
        assert_eq!(elsewhere.1.len(), TS_CONFIG_PATHS.1.len());
        let initial = [elsewhere, TS_MATH, TS_MAIN];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert!(!imports_double(&db), "{:#?}", edge_projection(&db));
        let config = dir.path().join("tsconfig.json");
        let modified = fs::metadata(&config).unwrap().modified().unwrap();
        fs::write(&config, TS_CONFIG_PATHS.1).unwrap();
        fs::File::options()
            .write(true)
            .open(&config)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        sync_changed_paths(dir.path(), &db, ["tsconfig.json"]).unwrap();
        assert!(imports_double(&db), "{:#?}", edge_projection(&db));
    }

    /// W5-06: a control file is compared by its whole text whatever its size:
    /// a `tsconfig.json` past 64 MiB replaced with its size and modification
    /// time kept moves the alias for a full sync and for a watcher's sync of
    /// the path alike, as a fresh index of the new text has it.
    #[test]
    fn a_large_control_file_replaced_with_its_size_and_mtime_kept_is_compared() {
        let padded = |target: &str| {
            format!(
                "{{\"compilerOptions\":{{\"baseUrl\":\".\",\"paths\":{{\"@lib/*\":[\"{target}\"]}}}}}}{}\n",
                " ".repeat(64 * 1024 * 1024 + 1)
            )
        };
        let (before, after) = (padded("src/xyz/*"), padded("src/lib/*"));
        assert_eq!(before.len(), after.len());
        let fresh = {
            let files = [("tsconfig.json", after.as_str()), TS_MATH, TS_MAIN];
            fresh_edges("control-inputs-large-fresh", &files)
        };
        for watcher in [false, true] {
            let dir = TestDir::new(&format!("control-inputs-large-{watcher}"));
            let db = default_db_path(dir.path()).unwrap();
            let initial = [("tsconfig.json", before.as_str()), TS_MATH, TS_MAIN];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert!(!imports_double(&db), "{:#?}", edge_projection(&db));
            let config = dir.path().join("tsconfig.json");
            let modified = fs::metadata(&config).unwrap().modified().unwrap();
            fs::write(&config, &after).unwrap();
            fs::File::options()
                .write(true)
                .open(&config)
                .unwrap()
                .set_modified(modified)
                .unwrap();
            if watcher {
                sync_changed_paths(dir.path(), &db, ["tsconfig.json"]).unwrap();
            } else {
                sync_project_once(dir.path()).unwrap();
            }
            assert!(imports_double(&db), "watcher {watcher}");
            assert_eq!(edge_projection(&db), fresh, "watcher {watcher}");
        }
    }

    /// W5-06: a directory coming into a workspace glob's listing moves the
    /// listing, and so does the listed folder coming whole, though no event
    /// names a control file in either (each is moved in whole): the members'
    /// manifests are read, and the imports of their packages resolve as a
    /// fresh index resolves them.
    #[test]
    fn a_member_directory_coming_into_a_workspace_glob_is_compared() {
        let dir = TestDir::new("control-inputs-member-dir");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            (
                "package.json",
                "{\"name\":\"root\",\"workspaces\":[\"packages/*\",\"apps/*\"]}\n",
            ),
            ("packages/core/package.json", "{\"name\":\"@acme/core\"}\n"),
            ("src/button.ts", "export class Button {}\n"),
            (
                "src/app.ts",
                "import { Button } from '@acme/ui';\n\nexport const b = new Button();\n",
            ),
            (
                "src/web.ts",
                "import { Button } from '@acme/web';\n\nexport const w = new Button();\n",
            ),
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        let imports_button = |db: &Path, from: &str| {
            let edge = format!("{from} -[imports]-> src/button.ts:Button");
            edge_projection(db).iter().any(|e| e.contains(&edge))
        };
        assert!(
            !imports_button(&db, "src/app.ts"),
            "{:#?}",
            edge_projection(&db)
        );
        assert!(
            !imports_button(&db, "src/web.ts"),
            "{:#?}",
            edge_projection(&db)
        );
        let staging = TestDir::new("control-inputs-member-dir-staging");
        let mut fresh = initial.to_vec();

        let member = ("packages/ui/package.json", "{\"name\":\"@acme/ui\"}\n");
        write_files(staging.path(), &[("ui/package.json", member.1)]);
        fs::rename(staging.path().join("ui"), dir.path().join("packages/ui")).unwrap();
        sync_changed_paths(dir.path(), &db, ["packages/ui"]).unwrap();
        fresh.push(member);
        assert_eq!(
            edge_projection(&db),
            fresh_edges("control-inputs-member-dir-fresh", &fresh)
        );
        assert!(
            imports_button(&db, "src/app.ts"),
            "{:#?}",
            edge_projection(&db)
        );

        let listed = ("apps/web/package.json", "{\"name\":\"@acme/web\"}\n");
        write_files(staging.path(), &[listed]);
        fs::rename(staging.path().join("apps"), dir.path().join("apps")).unwrap();
        sync_changed_paths(dir.path(), &db, ["apps"]).unwrap();
        fresh.push(listed);
        assert_eq!(
            edge_projection(&db),
            fresh_edges("control-inputs-listed-dir-fresh", &fresh)
        );
        assert!(
            imports_button(&db, "src/web.ts"),
            "{:#?}",
            edge_projection(&db)
        );
    }

    /// W5-06: a control file's change re-resolves its kind only when a reader
    /// reads it. A manifest's `version` bump does (fail closed: its digest
    /// moved), so the import edge an older sync lost comes back; a manifest
    /// in a folder no reader reads is no input, so nothing re-resolves and
    /// the row stays.
    #[test]
    fn a_control_file_reresolves_its_kind_only_when_a_reader_reads_it() {
        let dir = TestDir::new("control-inputs-unread");
        let db = default_db_path(dir.path()).unwrap();
        let manifest = ("package.json", "{\"name\":\"web\",\"version\":\"1.0.0\"}\n");
        let initial = [manifest, TS_CONFIG_PATHS, TS_MATH, TS_MAIN];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        let expected = edge_projection(&db);
        assert!(imports_double(&db), "{expected:#?}");
        let lose_the_import = || {
            let dropped = Store::open(&db)
                .unwrap()
                .changed_rows("edges", |conn| conn.execute(DROP_DOUBLE_IMPORT, []))
                .unwrap();
            assert_eq!(dropped, 1, "the import edge an older sync lost");
        };

        lose_the_import();
        write_files(
            dir.path(),
            &[("package.json", "{\"name\":\"web\",\"version\":\"1.0.1\"}\n")],
        );
        sync_changed_paths(dir.path(), &db, ["package.json"]).unwrap();
        assert_eq!(edge_projection(&db), expected, "every JS file re-resolves");

        lose_the_import();
        let row_key = crate::control_inputs::ControlKind::Js.row_key();
        let row = metadata(&db, &row_key);
        write_files(
            dir.path(),
            &[("docs/package.json", "{\"name\":\"docs\"}\n")],
        );
        let outcome = sync_changed_paths(dir.path(), &db, ["docs/package.json"]).unwrap();
        assert!(
            !imports_double(&db),
            "nothing re-resolves: {:#?}",
            edge_projection(&db)
        );
        assert_eq!(metadata(&db, &row_key), row, "the manifest is no input");
        let recorded = outcome.control_paths.expect("the recorded inputs");
        assert!(recorded.may_move("package.json", false));
        assert!(!recorded.may_move("docs/package.json", false));
    }

    /// W5-06: a file added in a new folder lists the manifests that folder
    /// could hold, and one removed with its folder unlists them. While none
    /// exists no reader's input moved, so the other JS files do not re-resolve.
    /// A folder that comes with its manifest adds an input that exists (fail
    /// closed), so every JS file re-resolves as a fresh index resolves it.
    #[test]
    fn a_file_in_a_new_folder_reresolves_other_files_only_with_a_manifest() {
        let dir = TestDir::new("control-inputs-new-folder");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [TS_CONFIG_PATHS, TS_MATH, TS_MAIN];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert!(imports_double(&db), "{:#?}", edge_projection(&db));
        let dropped = Store::open(&db)
            .unwrap()
            .changed_rows("edges", |conn| conn.execute(DROP_DOUBLE_IMPORT, []))
            .unwrap();
        assert_eq!(dropped, 1, "the import edge an older sync lost");

        let added = ("scripts/voice/seed.ts", "export const seed = 1;\n");
        write_files(dir.path(), &[added]);
        sync_changed_paths(dir.path(), &db, [added.0]).unwrap();
        fs::remove_dir_all(dir.path().join("scripts")).unwrap();
        sync_changed_paths(dir.path(), &db, [added.0]).unwrap();
        assert!(
            !imports_double(&db),
            "src/main.ts re-resolved: {:#?}",
            edge_projection(&db)
        );

        let manifest = ("scripts/voice/package.json", "{\"name\":\"voice\"}\n");
        write_files(dir.path(), &[added, manifest]);
        sync_changed_paths(dir.path(), &db, [added.0, manifest.0]).unwrap();
        assert!(
            imports_double(&db),
            "src/main.ts did not re-resolve: {:#?}",
            edge_projection(&db)
        );
        let mut fresh = initial.to_vec();
        fresh.extend([added, manifest]);
        assert_eq!(
            edge_projection(&db),
            fresh_edges("control-inputs-new-folder-fresh", &fresh)
        );
    }

    fn case_folded_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::case_folded::VERSION_KEY)
            .unwrap()
    }

    const PAS_VIEW: (&str, &str) = (
        "View.pas",
        "unit View;\ninterface\nfunction Render: Integer;\nimplementation\nfunction Render: Integer;\nbegin\n  Result := formatprice(10);\nend;\nend.\n",
    );
    const PAS_PRICES: (&str, &str) = (
        "Prices.pas",
        "unit Prices;\ninterface\nimplementation\nfunction FormatPrice(Amount: Integer): Integer;\nbegin\n  Result := Amount;\nend;\nend.\n",
    );
    const PAS_SPARE: (&str, &str) = (
        "Spare.pas",
        "unit Spare;\ninterface\nimplementation\nend.\n",
    );
    const PAS_SPARE_EDITED: (&str, &str) = (
        "Spare.pas",
        "unit Spare;\ninterface\nimplementation\nprocedure Idle;\nbegin\nend;\nend.\n",
    );

    /// W4-PHP-03: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// brings the Pascal `formatprice(10)` to the new `FormatPrice`, as a fresh index has it.
    #[test]
    fn a_case_folded_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let to_price = |db: &Path| {
            edge_projection(db)
                .iter()
                .any(|edge| edge.contains("-[calls]-> Prices.pas:FormatPrice"))
        };
        for unrelated in [false, true] {
            let dir = TestDir::new(if unrelated {
                "case-folded-fail-unrelated"
            } else {
                "case-folded-fail"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [PAS_VIEW, PAS_SPARE];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert_eq!(
                case_folded_marker(&db),
                Some(crate::case_folded::VERSION.to_string())
            );
            assert!(!to_price(&db), "{:#?}", edge_projection(&db));

            write_files(dir.path(), &[PAS_PRICES]);
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, [PAS_PRICES.0]);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );

            let spare = if unrelated {
                write_files(dir.path(), &[PAS_SPARE_EDITED]);
                sync_changed_paths(dir.path(), &db, [PAS_PRICES.0, PAS_SPARE.0]).unwrap();
                PAS_SPARE_EDITED
            } else {
                sync_changed_paths(dir.path(), &db, [PAS_PRICES.0]).unwrap();
                PAS_SPARE
            };
            assert_eq!(
                case_folded_marker(&db),
                Some(crate::case_folded::VERSION.to_string())
            );
            let fresh = [PAS_VIEW, PAS_PRICES, spare];
            let name = if unrelated {
                "case-folded-fresh-unrelated"
            } else {
                "case-folded-fresh"
            };
            assert_eq!(edge_projection(&db), fresh_edges(name, &fresh));
            assert!(to_price(&db), "{:#?}", edge_projection(&db));
        }
    }

    /// W4-PHP-03: an index whose case-folded marker alone is gone has every
    /// PHP, Pascal and CFML file re-resolved by its next sync, even one with
    /// nothing changed: the case-folded call an older sync lost comes back.
    #[test]
    fn an_index_without_only_the_case_folded_marker_re_resolves_with_nothing_changed() {
        let version = Some(crate::case_folded::VERSION.to_string());
        let dir = TestDir::new("case-folded-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [PAS_VIEW, PAS_PRICES, PAS_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(case_folded_marker(&db), version);
        let expected = edge_projection(&db);
        assert!(
            expected
                .iter()
                .any(|edge| edge.contains("-[calls]-> Prices.pas:FormatPrice")),
            "{expected:#?}"
        );
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE name = 'FormatPrice')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata(crate::case_folded::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        assert_eq!(
            php_marker(&db),
            Some(crate::php_heads::VERSION.to_string()),
            "the other markers stay"
        );
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(case_folded_marker(&db), version);
        assert_eq!(edge_projection(&db), expected);
    }

    fn lua_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::lua_modules::VERSION_KEY)
            .unwrap()
    }

    fn lua_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::lua_scope::MODULE_ROW_KEY_PREFIX)
            .unwrap()
    }

    const LUA_PHASES: (&str, &str) = (
        "kong/pdk/phases.lua",
        "local function check_phase(accepted)\n  return accepted\nend\n\nreturn {\n}\n",
    );
    const LUA_PHASES_EXPORTING: (&str, &str) = (
        "kong/pdk/phases.lua",
        "local function check_phase(accepted)\n  return accepted\nend\n\nreturn {\n  check = check_phase,\n}\n",
    );
    const LUA_HANDLER: (&str, &str) = (
        "kong/handler.lua",
        "local phases = require \"kong.pdk.phases\"\nlocal cp = phases.check\n\nlocal function run()\n  cp(\"access\")\nend\n\nreturn { run = run }\n",
    );
    const LUA_SPARE: (&str, &str) = ("kong/spare.lua", "return {}\n");
    const LUA_SPARE_EDITED: (&str, &str) = ("kong/spare.lua", "local idle = 1\nreturn {}\n");

    /// W4-LUA-01: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// brings the call through `local cp = phases.check` to what the module now hands out, as a
    /// fresh index has it.
    #[test]
    fn a_lua_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let to_check = |db: &Path| {
            edge_projection(db)
                .iter()
                .any(|edge| edge.contains("-[calls]-> kong/pdk/phases.lua:check_phase"))
        };
        for unrelated in [false, true] {
            let dir = TestDir::new(if unrelated {
                "lua-modules-fail-unrelated"
            } else {
                "lua-modules-fail"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [LUA_PHASES, LUA_HANDLER, LUA_SPARE];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert_eq!(
                lua_marker(&db),
                Some(crate::lua_modules::VERSION.to_string())
            );
            assert!(!to_check(&db), "{:#?}", edge_projection(&db));

            write_files(dir.path(), &[LUA_PHASES_EXPORTING]);
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, [LUA_PHASES.0]);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );

            let spare = if unrelated {
                write_files(dir.path(), &[LUA_SPARE_EDITED]);
                sync_changed_paths(dir.path(), &db, [LUA_PHASES.0, LUA_SPARE.0]).unwrap();
                LUA_SPARE_EDITED
            } else {
                sync_changed_paths(dir.path(), &db, [LUA_PHASES.0]).unwrap();
                LUA_SPARE
            };
            assert_eq!(
                lua_marker(&db),
                Some(crate::lua_modules::VERSION.to_string())
            );
            let fresh = [LUA_PHASES_EXPORTING, LUA_HANDLER, spare];
            let name = if unrelated {
                "lua-modules-fresh-unrelated"
            } else {
                "lua-modules-fresh"
            };
            assert_eq!(edge_projection(&db), fresh_edges(name, &fresh));
            assert!(to_check(&db), "{:#?}", edge_projection(&db));
        }
    }

    /// W4-LUA-01: an index whose Lua marker and rows alone are gone has every
    /// Lua file re-resolved and every row rebuilt by its next sync, even one
    /// with nothing changed: the alias call an older sync lost comes back.
    #[test]
    fn an_index_without_only_the_lua_marker_rebuilds_its_rows_with_nothing_changed() {
        let version = Some(crate::lua_modules::VERSION.to_string());
        let dir = TestDir::new("lua-modules-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [LUA_PHASES_EXPORTING, LUA_HANDLER, LUA_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(lua_marker(&db), version);
        let rows = lua_rows(&db);
        assert_eq!(rows.len(), 3, "{rows:#?}");
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE name = 'check_phase')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::lua_scope::MODULE_ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .delete_project_metadata(crate::lua_modules::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        assert_eq!(
            php_marker(&db),
            Some(crate::php_heads::VERSION.to_string()),
            "the other markers stay"
        );
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(lua_marker(&db), version);
        assert_eq!(lua_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    /// W4-LUA-01: an index whose Lua marker is current but one of whose rows
    /// cannot be read has every Lua file re-resolved and every row rebuilt by
    /// its next sync, even one with nothing changed.
    #[test]
    fn an_index_with_an_unreadable_lua_row_rebuilds_its_rows_with_nothing_changed() {
        let version = Some(crate::lua_modules::VERSION.to_string());
        let dir = TestDir::new("lua-modules-unreadable-row");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [LUA_PHASES_EXPORTING, LUA_HANDLER, LUA_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(lua_marker(&db), version);
        let rows = lua_rows(&db);
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE name = 'check_phase')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .set_project_metadata(
                    &rem_graph_resolve::lua_scope::module_row_key(LUA_HANDLER.0),
                    "{not a row",
                )
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(lua_marker(&db), version);
        assert_eq!(lua_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    /// W4-LUA-01: a rebuild for an unreadable row that stops once the old rows are purged is rolled
    /// back whole, leaving the unreadable row in place, so the next sync, with nothing changed,
    /// rebuilds every row and re-resolves every Lua file.
    #[test]
    fn a_lua_row_rebuild_stopping_partway_is_undone_and_the_next_sync_redoes_it() {
        let version = Some(crate::lua_modules::VERSION.to_string());
        let dir = TestDir::new("lua-modules-rebuild-partway");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [LUA_PHASES_EXPORTING, LUA_HANDLER, LUA_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        let rows = lua_rows(&db);
        assert_eq!(rows.len(), 3, "{rows:#?}");
        let expected = edge_projection(&db);
        Store::open(&db)
            .unwrap()
            .set_project_metadata(
                &rem_graph_resolve::lua_scope::module_row_key(LUA_HANDLER.0),
                "{not a row",
            )
            .unwrap();
        let before_failure = stored_rows(&db);
        FAIL_AFTER_LUA_ROW_PURGE.with(|fail| fail.set(true));
        let failed = sync_changed_paths(dir.path(), &db, Vec::<&str>::new());
        FAIL_AFTER_LUA_ROW_PURGE.with(|fail| fail.set(false));
        assert!(
            failed.is_err(),
            "the injected failure must stop the rebuild"
        );
        assert_eq!(
            stored_rows(&db),
            before_failure,
            "a failed sync leaves the index as it was"
        );
        let dropped = Store::open(&db)
            .unwrap()
            .changed_rows("edges", |conn| {
                conn.execute(
                    "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                 WHERE name = 'check_phase')",
                    [],
                )
            })
            .unwrap();
        assert_eq!(dropped, 1, "the call edge a later loss takes");
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(lua_marker(&db), version);
        assert_eq!(lua_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    fn r_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::r_bindings::VERSION_KEY)
            .unwrap()
    }

    const R_DATA: (&str, &str) = ("R/data.R", "c <- list(f = 1)\n");
    const R_DATA_FUNCTION: (&str, &str) = ("R/data.R", "c <- list(f = function(x) x)\n");
    const R_USE: (&str, &str) = ("R/use.R", "use <- function() {\n  c(1, 2)\n}\n");
    const R_SPARE: (&str, &str) = ("R/spare.R", "spare <- function() 1\n");
    const R_SPARE_EDITED: (&str, &str) = ("R/spare.R", "spare <- function() 2\n");

    /// W4-R-01: a sync failing after it wrote `c <- list(f = function(x) x)`, before resolving, is
    /// rolled back whole, leaving the index as it was, and its retry (the watcher keeps a failed
    /// batch), alone or beside an unrelated change, brings the call in another file to `c`, as a
    /// fresh index has it: no node of `c` changed, and its line is what the data-binding rule reads
    /// (upstream #2239).
    #[test]
    fn an_r_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let to_c = |db: &Path| {
            edge_projection(db)
                .iter()
                .any(|edge| edge.contains("-[calls]-> R/data.R:c"))
        };
        for unrelated in [false, true] {
            let dir = TestDir::new(if unrelated {
                "r-bindings-fail-unrelated"
            } else {
                "r-bindings-fail"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [R_DATA, R_USE, R_SPARE];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert_eq!(r_marker(&db), Some(crate::r_bindings::VERSION.to_string()));
            assert!(!to_c(&db), "{:#?}", edge_projection(&db));

            write_files(dir.path(), &[R_DATA_FUNCTION]);
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, [R_DATA.0]);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );

            let spare = if unrelated {
                write_files(dir.path(), &[R_SPARE_EDITED]);
                sync_changed_paths(dir.path(), &db, [R_DATA.0, R_SPARE.0]).unwrap();
                R_SPARE_EDITED
            } else {
                sync_changed_paths(dir.path(), &db, [R_DATA.0]).unwrap();
                R_SPARE
            };
            let fresh = [R_DATA_FUNCTION, R_USE, spare];
            let name = if unrelated {
                "r-bindings-fresh-unrelated"
            } else {
                "r-bindings-fresh"
            };
            assert_eq!(edge_projection(&db), fresh_edges(name, &fresh));
            assert!(to_c(&db), "{:#?}", edge_projection(&db));
            assert_eq!(r_marker(&db), Some(crate::r_bindings::VERSION.to_string()));
        }
    }

    /// W4-R-01: an index whose R marker alone is gone has every R file
    /// re-resolved by its next sync, even one with nothing changed: the call
    /// an older sync lost comes back.
    #[test]
    fn an_index_without_only_the_r_marker_re_resolves_with_nothing_changed() {
        let version = Some(crate::r_bindings::VERSION.to_string());
        let dir = TestDir::new("r-bindings-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [R_DATA_FUNCTION, R_USE, R_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(r_marker(&db), version);
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE name = 'c')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata(crate::r_bindings::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        assert_eq!(
            lua_marker(&db),
            Some(crate::lua_modules::VERSION.to_string()),
            "the other markers stay"
        );
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(r_marker(&db), version);
        assert_eq!(edge_projection(&db), expected);
    }

    fn dart_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::dart_heads::VERSION_KEY)
            .unwrap()
    }

    fn dart_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::dart_scope::HEAD_ROW_KEY_PREFIX)
            .unwrap()
    }

    const DART_BASE: (&str, &str) = ("lib/base.dart", "class Base {\n  void emit(int x) {}\n}\n");
    const DART_CUBIT: (&str, &str) = ("lib/cubit.dart", "class Cubit {}\n");
    const DART_CUBIT_EXTENDING: (&str, &str) = ("lib/cubit.dart", "class Cubit extends Base {}\n");
    const DART_SUB: (&str, &str) = (
        "lib/sub.dart",
        "class Sub extends Cubit {\n  void run() {\n    emit(1);\n  }\n}\n",
    );
    const DART_SPARE: (&str, &str) = ("lib/spare.dart", "class Spare {}\n");
    const DART_SPARE_EDITED: (&str, &str) = ("lib/spare.dart", "class Spare {}\n\nclass Idle {}\n");

    /// W4-DART-01: a sync failing after it wrote `class Cubit extends Base`, before resolving, is
    /// rolled back whole, leaving the index as it was, and its retry (the watcher keeps a failed
    /// batch), alone or beside an unrelated change, brings the bare `emit(1)` in a subclass in
    /// another file to `Base::emit`, as a fresh index has it.
    #[test]
    fn a_dart_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let to_emit = |db: &Path| {
            edge_projection(db)
                .iter()
                .any(|edge| edge.contains("-[calls]-> lib/base.dart:Base::emit"))
        };
        for unrelated in [false, true] {
            let dir = TestDir::new(if unrelated {
                "dart-heads-fail-unrelated"
            } else {
                "dart-heads-fail"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [DART_BASE, DART_CUBIT, DART_SUB, DART_SPARE];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert_eq!(
                dart_marker(&db),
                Some(crate::dart_heads::VERSION.to_string())
            );
            assert!(!to_emit(&db), "{:#?}", edge_projection(&db));

            write_files(dir.path(), &[DART_CUBIT_EXTENDING]);
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, [DART_CUBIT.0]);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );

            let spare = if unrelated {
                write_files(dir.path(), &[DART_SPARE_EDITED]);
                sync_changed_paths(dir.path(), &db, [DART_CUBIT.0, DART_SPARE.0]).unwrap();
                DART_SPARE_EDITED
            } else {
                sync_changed_paths(dir.path(), &db, [DART_CUBIT.0]).unwrap();
                DART_SPARE
            };
            assert_eq!(
                dart_marker(&db),
                Some(crate::dart_heads::VERSION.to_string())
            );
            let fresh = [DART_BASE, DART_CUBIT_EXTENDING, DART_SUB, spare];
            let name = if unrelated {
                "dart-heads-fresh-unrelated"
            } else {
                "dart-heads-fresh"
            };
            assert_eq!(edge_projection(&db), fresh_edges(name, &fresh));
            assert!(to_emit(&db), "{:#?}", edge_projection(&db));
        }
    }

    /// W4-DART-01: an index whose Dart marker and rows alone are gone has
    /// every Dart file re-resolved and every row rebuilt by its next sync,
    /// even one with nothing changed: the call an older sync lost comes back.
    #[test]
    fn an_index_without_only_the_dart_marker_rebuilds_its_rows_with_nothing_changed() {
        let version = Some(crate::dart_heads::VERSION.to_string());
        let dir = TestDir::new("dart-heads-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [DART_BASE, DART_CUBIT_EXTENDING, DART_SUB, DART_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(dart_marker(&db), version);
        let rows = dart_rows(&db);
        assert_eq!(rows.len(), 4, "{rows:#?}");
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE qualified_name = 'Base::emit')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::dart_scope::HEAD_ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .delete_project_metadata(crate::dart_heads::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        assert_eq!(
            lua_marker(&db),
            Some(crate::lua_modules::VERSION.to_string()),
            "the other markers stay"
        );
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(dart_marker(&db), version);
        assert_eq!(dart_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    /// W4-DART-01: a marker still current over a row that cannot be read rebuilds the rows and
    /// re-resolves every Dart file in a sync with nothing changed; a rebuild stopping once the old
    /// rows are purged is rolled back whole, leaving the unreadable row, so the next sync rebuilds
    /// them.
    #[test]
    fn a_dart_row_that_cannot_be_read_is_rebuilt_even_after_a_rebuild_stops_partway() {
        let version = Some(crate::dart_heads::VERSION.to_string());
        let dir = TestDir::new("dart-heads-unreadable");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [DART_BASE, DART_CUBIT_EXTENDING, DART_SUB, DART_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        let rows = dart_rows(&db);
        let expected = edge_projection(&db);
        Store::open(&db)
            .unwrap()
            .set_project_metadata(
                &rem_graph_resolve::dart_scope::head_row_key(DART_SUB.0),
                "{not a row",
            )
            .unwrap();
        let before_failure = stored_rows(&db);
        FAIL_AFTER_DART_ROW_PURGE.with(|fail| fail.set(true));
        let failed = sync_changed_paths(dir.path(), &db, Vec::<&str>::new());
        FAIL_AFTER_DART_ROW_PURGE.with(|fail| fail.set(false));
        assert!(
            failed.is_err(),
            "the injected failure must stop the rebuild"
        );
        assert_eq!(
            stored_rows(&db),
            before_failure,
            "a failed sync leaves the index as it was"
        );
        let dropped = Store::open(&db)
            .unwrap()
            .changed_rows("edges", |conn| {
                conn.execute(
                    "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                 WHERE qualified_name = 'Base::emit')",
                    [],
                )
            })
            .unwrap();
        assert_eq!(dropped, 1, "the call edge a later loss takes");
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(dart_marker(&db), version);
        assert_eq!(dart_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    fn dart_library_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::dart_libraries::VERSION_KEY)
            .unwrap()
    }

    fn dart_library_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::dart_libraries::LIBRARY_ROW_KEY_PREFIX)
            .unwrap()
    }

    const DART_PUBSPEC: (&str, &str) = ("pubspec.yaml", "name: app\n");
    const DART_UTIL: (&str, &str) = ("lib/util.dart", "int helper() => 1;\n");
    const DART_LIB: (&str, &str) = ("lib/lib.dart", "part 'piece.dart';\n");
    const DART_LIB_IMPORTING: (&str, &str) = (
        "lib/lib.dart",
        "import 'util.dart';\n\npart 'piece.dart';\n",
    );
    const DART_PIECE: (&str, &str) = (
        "lib/piece.dart",
        "part of 'lib.dart';\n\nint run() => helper();\n",
    );

    fn reaches_helper(db: &Path) -> bool {
        edge_projection(db)
            .iter()
            .any(|edge| edge.contains("-[calls]-> lib/util.dart:helper"))
    }

    /// W4-DART-02: a sync failing after it wrote the library's new import, before resolving, is
    /// rolled back whole, leaving the index as it was, and its retry (the watcher keeps a failed
    /// batch), alone or beside an unrelated change, brings the unchanged part's `helper()` to what
    /// the import brings in, as a fresh index has it.
    #[test]
    fn a_dart_library_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        for unrelated in [false, true] {
            let dir = TestDir::new(if unrelated {
                "dart-libraries-fail-unrelated"
            } else {
                "dart-libraries-fail"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [DART_UTIL, DART_LIB, DART_PIECE, DART_SPARE];
            write_files(dir.path(), &[DART_PUBSPEC]);
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert_eq!(
                dart_library_marker(&db),
                Some(crate::dart_libraries::VERSION.to_string())
            );
            assert!(!reaches_helper(&db), "{:#?}", edge_projection(&db));

            write_files(dir.path(), &[DART_LIB_IMPORTING]);
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, [DART_LIB.0]);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );

            let spare = if unrelated {
                write_files(dir.path(), &[DART_SPARE_EDITED]);
                sync_changed_paths(dir.path(), &db, [DART_LIB.0, DART_SPARE.0]).unwrap();
                DART_SPARE_EDITED
            } else {
                sync_changed_paths(dir.path(), &db, [DART_LIB.0]).unwrap();
                DART_SPARE
            };
            assert_eq!(
                dart_library_marker(&db),
                Some(crate::dart_libraries::VERSION.to_string())
            );
            let fresh = [
                DART_PUBSPEC,
                DART_UTIL,
                DART_LIB_IMPORTING,
                DART_PIECE,
                spare,
            ];
            let name = if unrelated {
                "dart-libraries-fresh-unrelated"
            } else {
                "dart-libraries-fresh"
            };
            assert_eq!(edge_projection(&db), fresh_edges(name, &fresh));
            assert!(reaches_helper(&db), "{:#?}", edge_projection(&db));
        }
    }

    fn dart_pubspec_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::dart_libraries::PUBSPEC_ROW_KEY_PREFIX)
            .unwrap()
    }

    const KIT_PUBSPEC: (&str, &str) = ("packages/kit/pubspec.yaml", "name: kit\n");
    const KIT_PUBSPEC_RENAMED: (&str, &str) = ("packages/kit/pubspec.yaml", "name: kit2\n");
    const KIT_LIB: (&str, &str) = ("packages/kit/lib/kit.dart", "int shown() => 1;\n");
    const KIT_MAIN: (&str, &str) = (
        "lib/main.dart",
        "import 'package:kit/kit.dart';\n\nint run() => shown();\n",
    );

    fn imports_kit(db: &Path) -> bool {
        edge_projection(db)
            .iter()
            .any(|edge| edge.contains("lib/main.dart -[imports]-> packages/kit/lib/kit.dart"))
    }

    /// W5-06: a sync failing after a package's pubspec renamed it, before resolving, is rolled back
    /// whole, leaving the index as it was, and its retry (the watcher keeps a failed batch), alone
    /// or beside an unrelated change, strands the import of the old name as a fresh index does, and
    /// writes the pubspec rows a fresh index writes.
    #[test]
    fn a_pubspec_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        for unrelated in [false, true] {
            let dir = TestDir::new(if unrelated {
                "dart-pubspec-fail-unrelated"
            } else {
                "dart-pubspec-fail"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [DART_PUBSPEC, KIT_PUBSPEC, KIT_LIB, KIT_MAIN, DART_SPARE];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert!(imports_kit(&db), "{:#?}", edge_projection(&db));
            assert_eq!(
                dart_pubspec_rows(&db).len(),
                2,
                "{:#?}",
                dart_pubspec_rows(&db)
            );

            write_files(dir.path(), &[KIT_PUBSPEC_RENAMED]);
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, [KIT_PUBSPEC.0]);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );

            let spare = if unrelated {
                write_files(dir.path(), &[DART_SPARE_EDITED]);
                sync_changed_paths(dir.path(), &db, [KIT_PUBSPEC.0, DART_SPARE.0]).unwrap();
                DART_SPARE_EDITED
            } else {
                sync_changed_paths(dir.path(), &db, [KIT_PUBSPEC.0]).unwrap();
                DART_SPARE
            };
            assert_eq!(
                dart_library_marker(&db),
                Some(crate::dart_libraries::VERSION.to_string())
            );
            let fresh = [DART_PUBSPEC, KIT_PUBSPEC_RENAMED, KIT_LIB, KIT_MAIN, spare];
            let name = if unrelated {
                "dart-pubspec-fresh-unrelated"
            } else {
                "dart-pubspec-fresh"
            };
            assert_eq!(edge_projection(&db), fresh_edges(name, &fresh));
            assert!(!imports_kit(&db), "{:#?}", edge_projection(&db));
            let rows = dart_pubspec_rows(&db);
            assert!(
                rows.iter().any(
                    |(key, value)| key == "dart_pubspec:packages/kit" && value.contains("kit2")
                ),
                "{rows:#?}"
            );
        }
    }

    /// W5-06: an index at the Dart library marker's version 1, which wrote
    /// no pubspec rows, or with a pubspec row that cannot be read, has every
    /// Dart file re-resolved and both kinds of row rebuilt by its next sync,
    /// even one with nothing changed: the import edge an older sync lost
    /// comes back and the rows are a fresh index's.
    #[test]
    fn an_index_at_marker_one_or_with_a_corrupt_pubspec_row_rebuilds_the_rows() {
        for corrupt in [false, true] {
            let dir = TestDir::new(if corrupt {
                "dart-pubspec-corrupt-row"
            } else {
                "dart-pubspec-marker-one"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [DART_PUBSPEC, KIT_PUBSPEC, KIT_LIB, KIT_MAIN];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            let expected = edge_projection(&db);
            let rows = dart_pubspec_rows(&db);
            assert_eq!(rows.len(), 2, "{rows:#?}");
            {
                let store = Store::open(&db).unwrap();
                let dropped = store
                    .changed_rows("edges", |conn| {
                        conn.execute(
                            "DELETE FROM edges WHERE kind = 'imports' AND target = \
                         (SELECT id FROM nodes WHERE kind = 'file' \
                         AND file_path = 'packages/kit/lib/kit.dart')",
                            [],
                        )
                    })
                    .unwrap();
                assert_eq!(dropped, 1, "the import edge an older sync lost");
                if corrupt {
                    store
                        .set_project_metadata("dart_pubspec:packages/kit", "not json")
                        .unwrap();
                } else {
                    store
                        .delete_project_metadata_with_prefix(
                            rem_graph_resolve::dart_libraries::PUBSPEC_ROW_KEY_PREFIX,
                        )
                        .unwrap();
                    store
                        .set_project_metadata(crate::dart_libraries::VERSION_KEY, "1")
                        .unwrap();
                }
            }
            sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
            assert_eq!(edge_projection(&db), expected);
            assert_eq!(dart_pubspec_rows(&db), rows);
            assert_eq!(
                dart_library_marker(&db),
                Some(crate::dart_libraries::VERSION.to_string())
            );
        }
    }

    /// W5-06: a pubspec the sync is not told of is not read, and one in a
    /// folder above no Dart file is no input: neither moves anything.
    #[test]
    fn a_pubspec_is_read_only_when_a_sync_is_told_of_it() {
        let dir = TestDir::new("dart-pubspec-untold");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [DART_PUBSPEC, KIT_PUBSPEC, KIT_LIB, KIT_MAIN, DART_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        let rows = dart_pubspec_rows(&db);
        write_files(
            dir.path(),
            &[KIT_PUBSPEC_RENAMED, ("tools/pubspec.yaml", "name: tools\n")],
        );
        write_files(dir.path(), &[DART_SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, [DART_SPARE.0]).unwrap();
        assert!(imports_kit(&db), "an untold rename is not read yet");
        assert_eq!(dart_pubspec_rows(&db), rows);
        sync_changed_paths(dir.path(), &db, ["tools/pubspec.yaml"]).unwrap();
        assert!(!imports_kit(&db), "{:#?}", edge_projection(&db));
        let rows = dart_pubspec_rows(&db);
        assert!(
            !rows.iter().any(|(key, _)| key == "dart_pubspec:tools"),
            "{rows:#?}"
        );
    }

    /// W4-DART-02: an index whose Dart library marker and rows alone are
    /// gone has every Dart file re-resolved and every row rebuilt by its next
    /// sync, even one with nothing changed: the call an older sync lost comes
    /// back.
    #[test]
    fn an_index_without_only_the_dart_library_marker_rebuilds_its_rows_with_nothing_changed() {
        let version = Some(crate::dart_libraries::VERSION.to_string());
        let dir = TestDir::new("dart-libraries-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [DART_UTIL, DART_LIB_IMPORTING, DART_PIECE, DART_SPARE];
        write_files(dir.path(), &[DART_PUBSPEC]);
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(dart_library_marker(&db), version);
        let rows = dart_library_rows(&db);
        assert_eq!(rows.len(), 2, "{rows:#?}");
        let expected = edge_projection(&db);
        assert!(reaches_helper(&db), "{expected:#?}");
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE file_path = 'lib/util.dart' AND name = 'helper')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::dart_libraries::LIBRARY_ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .delete_project_metadata(crate::dart_libraries::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        assert_eq!(
            dart_marker(&db),
            Some(crate::dart_heads::VERSION.to_string()),
            "the other markers stay"
        );
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(dart_library_marker(&db), version);
        assert_eq!(dart_library_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    /// W4-DART-02: a marker still current over a row that cannot be read rebuilds the rows and
    /// re-resolves every Dart file in a sync with nothing changed; a rebuild stopping once the old
    /// rows are purged is rolled back whole, leaving the unreadable row, so the next sync rebuilds
    /// them.
    #[test]
    fn a_dart_library_row_that_cannot_be_read_is_rebuilt_even_after_a_rebuild_stops_partway() {
        let version = Some(crate::dart_libraries::VERSION.to_string());
        let dir = TestDir::new("dart-libraries-unreadable");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [DART_UTIL, DART_LIB_IMPORTING, DART_PIECE, DART_SPARE];
        write_files(dir.path(), &[DART_PUBSPEC]);
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        let rows = dart_library_rows(&db);
        let expected = edge_projection(&db);
        Store::open(&db)
            .unwrap()
            .set_project_metadata(
                &rem_graph_resolve::dart_libraries::library_row_key(DART_PIECE.0),
                "{not a row",
            )
            .unwrap();
        let before_failure = stored_rows(&db);
        FAIL_AFTER_DART_LIBRARY_ROW_PURGE.with(|fail| fail.set(true));
        let failed = sync_changed_paths(dir.path(), &db, Vec::<&str>::new());
        FAIL_AFTER_DART_LIBRARY_ROW_PURGE.with(|fail| fail.set(false));
        assert!(
            failed.is_err(),
            "the injected failure must stop the rebuild"
        );
        assert_eq!(
            stored_rows(&db),
            before_failure,
            "a failed sync leaves the index as it was"
        );
        let dropped = Store::open(&db)
            .unwrap()
            .changed_rows("edges", |conn| {
                conn.execute(
                    "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                 WHERE file_path = 'lib/util.dart' AND name = 'helper')",
                    [],
                )
            })
            .unwrap();
        assert_eq!(dropped, 1, "the call edge a later loss takes");
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(dart_library_marker(&db), version);
        assert_eq!(dart_library_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    fn go_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::go_heads::VERSION_KEY)
            .unwrap()
    }

    fn go_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::go_packages::HEAD_ROW_KEY_PREFIX)
            .unwrap()
    }

    const GO_MOD: (&str, &str) = ("go.mod", "module example.com/app\n\ngo 1.22\n");
    const GO_BASE: (&str, &str) = (
        "h/base.go",
        "package h\n\ntype BaseAPI struct{}\n\nfunc (b *BaseAPI) SendError() {}\n\ntype OtherAPI struct{}\n\nfunc (o *OtherAPI) SendError() {}\n",
    );
    const GO_SERVER_BASE: (&str, &str) = (
        "h/server.go",
        "package h\n\ntype server struct {\n\tBaseAPI\n}\n",
    );
    const GO_SERVER_OTHER: (&str, &str) = (
        "h/server.go",
        "package h\n\ntype server struct {\n\tOtherAPI\n}\n",
    );
    const GO_RUN: (&str, &str) = (
        "h/run.go",
        "package h\n\nfunc (s *server) Run() {\n\ts.SendError()\n}\n",
    );
    const GO_SPARE: (&str, &str) = ("h/spare.go", "package h\n\ntype spare struct{}\n");
    const GO_SPARE_EDITED: (&str, &str) = (
        "h/spare.go",
        "package h\n\ntype spare struct {\n\tcount int\n}\n",
    );

    /// W4-GO-01: a sync failing after its mutations is rolled back whole, leaving the index as it
    /// was, and its retry (the watcher keeps a failed batch), alone or beside an unrelated change,
    /// puts the call a changed embedding moves where a fresh index puts it.
    #[test]
    fn a_go_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let to_other = |db: &Path| {
            edge_projection(db)
                .iter()
                .any(|edge| edge.contains("server::Run -[calls]-> h/base.go:OtherAPI::SendError"))
        };
        for unrelated in [false, true] {
            let dir = TestDir::new(if unrelated {
                "go-heads-fail-unrelated"
            } else {
                "go-heads-fail"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [GO_MOD, GO_BASE, GO_SERVER_BASE, GO_RUN, GO_SPARE];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert_eq!(go_marker(&db), Some(crate::go_heads::VERSION.to_string()));
            assert!(!to_other(&db), "{:#?}", edge_projection(&db));

            write_files(dir.path(), &[GO_SERVER_OTHER]);
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, [GO_SERVER_OTHER.0]);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );

            let spare = if unrelated {
                write_files(dir.path(), &[GO_SPARE_EDITED]);
                sync_changed_paths(dir.path(), &db, [GO_SERVER_OTHER.0, GO_SPARE.0]).unwrap();
                GO_SPARE_EDITED
            } else {
                sync_changed_paths(dir.path(), &db, [GO_SERVER_OTHER.0]).unwrap();
                GO_SPARE
            };
            assert_eq!(go_marker(&db), Some(crate::go_heads::VERSION.to_string()));
            let fresh = [GO_MOD, GO_BASE, GO_SERVER_OTHER, GO_RUN, spare];
            let name = if unrelated {
                "go-heads-fresh-unrelated"
            } else {
                "go-heads-fresh"
            };
            assert_eq!(edge_projection(&db), fresh_edges(name, &fresh));
            assert!(to_other(&db), "{:#?}", edge_projection(&db));
        }
    }

    const RS_MANIFEST: (&str, &str) = (
        "Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n",
    );
    const RS_LIB: (&str, &str) = (
        "src/lib.rs",
        "mod widget;\nmod alias;\nmod run;\nmod spare;\n",
    );
    const RS_WIDGET: (&str, &str) = (
        "src/widget.rs",
        "pub struct Widget;\n\nimpl Widget {\n    pub fn fresh() -> Self {\n        Widget\n    }\n}\n",
    );
    const RS_NO_ALIAS: (&str, &str) = ("src/alias.rs", "pub fn unrelated() {}\n");
    const RS_ALIAS: (&str, &str) = (
        "src/alias.rs",
        "pub type WidgetRef = crate::widget::Widget;\n\npub fn unrelated() {}\n",
    );
    const RS_RUN: (&str, &str) = (
        "src/run.rs",
        "use crate::alias::WidgetRef;\n\npub fn run() {\n    let _w = WidgetRef::fresh();\n}\n",
    );
    const RS_SPARE: (&str, &str) = ("src/spare.rs", "pub fn spare() {}\n");
    const RS_SPARE_EDITED: (&str, &str) = ("src/spare.rs", "pub fn spare() -> u8 {\n    1\n}\n");

    fn rust_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::rust_receivers::VERSION_KEY)
            .unwrap()
    }

    /// W4-RS-03: a sync that fails after the receiver lane re-parked the references written through
    /// a type that came is rolled back whole, leaving the index as it was, and its retry (the
    /// watcher keeps a failed batch), alone or beside an unrelated change, re-resolves them to what
    /// a fresh index holds.
    #[test]
    fn a_rust_sync_failing_after_its_mutations_is_undone_and_its_retry_converges() {
        let to_fresh = |db: &Path| {
            edge_projection(db)
                .iter()
                .any(|edge| edge.contains("run -[calls]-> src/widget.rs:Widget::fresh"))
        };
        for unrelated in [false, true] {
            let dir = TestDir::new(if unrelated {
                "rust-receivers-fail-unrelated"
            } else {
                "rust-receivers-fail"
            });
            let db = default_db_path(dir.path()).unwrap();
            let initial = [
                RS_MANIFEST,
                RS_LIB,
                RS_WIDGET,
                RS_NO_ALIAS,
                RS_RUN,
                RS_SPARE,
            ];
            write_files(dir.path(), &initial);
            sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
            assert_eq!(
                rust_marker(&db),
                Some(crate::rust_receivers::VERSION.to_string())
            );
            assert!(!to_fresh(&db), "{:#?}", edge_projection(&db));

            write_files(dir.path(), &[RS_ALIAS]);
            let before_failure = stored_rows(&db);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, [RS_ALIAS.0]);
            FAIL_BEFORE_RESOLUTION.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );

            let spare = if unrelated {
                write_files(dir.path(), &[RS_SPARE_EDITED]);
                sync_changed_paths(dir.path(), &db, [RS_ALIAS.0, RS_SPARE.0]).unwrap();
                RS_SPARE_EDITED
            } else {
                sync_changed_paths(dir.path(), &db, [RS_ALIAS.0]).unwrap();
                RS_SPARE
            };
            assert_eq!(
                rust_marker(&db),
                Some(crate::rust_receivers::VERSION.to_string())
            );
            let fresh = [RS_MANIFEST, RS_LIB, RS_WIDGET, RS_ALIAS, RS_RUN, spare];
            let name = if unrelated {
                "rust-receivers-fresh-unrelated"
            } else {
                "rust-receivers-fresh"
            };
            assert_eq!(edge_projection(&db), fresh_edges(name, &fresh));
            assert!(to_fresh(&db), "{:#?}", edge_projection(&db));
        }
    }

    /// W4-RS-03: an index whose Rust marker alone is gone (the other markers
    /// written back) has every Rust file re-resolved by its next sync, even
    /// one with nothing changed.
    #[test]
    fn an_index_without_only_the_rust_marker_reresolves_with_nothing_changed() {
        let version = Some(crate::rust_receivers::VERSION.to_string());
        let dir = TestDir::new("rust-receivers-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [RS_MANIFEST, RS_LIB, RS_WIDGET, RS_ALIAS, RS_RUN, RS_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(rust_marker(&db), version);
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE qualified_name = 'Widget::fresh')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata(crate::rust_receivers::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        assert_eq!(
            go_marker(&db),
            Some(crate::go_heads::VERSION.to_string()),
            "the other markers stay"
        );
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(rust_marker(&db), version);
        assert_eq!(edge_projection(&db), expected);
    }

    /// W4-GO-01: an index whose Go marker and rows alone are gone (the other
    /// markers written back) has every Go file re-resolved and every row
    /// rebuilt by its next sync, even one with nothing changed.
    #[test]
    fn an_index_without_only_the_go_marker_rebuilds_its_rows_with_nothing_changed() {
        let version = Some(crate::go_heads::VERSION.to_string());
        let dir = TestDir::new("go-heads-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [GO_MOD, GO_BASE, GO_SERVER_BASE, GO_RUN, GO_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(go_marker(&db), version);
        let rows = go_rows(&db);
        assert!(
            rows.iter().any(|(key, _)| key == "go_heads:h/server.go"),
            "{rows:#?}"
        );
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE qualified_name = 'BaseAPI::SendError')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::go_packages::HEAD_ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .delete_project_metadata(crate::go_heads::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        assert_eq!(
            objc_marker(&db),
            Some(crate::objc_heads::VERSION.to_string()),
            "the other markers stay"
        );
        sync_changed_paths(dir.path(), &db, Vec::<&str>::new()).unwrap();
        assert_eq!(go_marker(&db), version);
        assert_eq!(go_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    /// W4-CF-01: an index without the CFML marker or its rows (built before
    /// them) has every CFML file re-resolved and every row rebuilt by its
    /// next sync: the bare call an older sync left without its edge comes
    /// back.
    #[test]
    fn an_index_without_the_cfml_marker_rebuilds_the_component_rows() {
        let version = Some(crate::cfml_heads::VERSION.to_string());
        let dir = TestDir::new("cfml-heads-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            CFML_FIRST,
            CFML_SECOND,
            CFML_MIDDLE_FIRST,
            CFML_HANDLER,
            CFML_SPARE,
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(cfml_marker(&db), version);
        let rows = cfml_rows(&db);
        assert!(
            rows.iter()
                .any(|(key, _)| key == "cfml_heads:system/Middle.cfc"),
            "{rows:#?}"
        );
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE qualified_name = 'First::getSetting')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::cfml_scope::HEAD_ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .delete_project_metadata(crate::cfml_heads::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        write_files(dir.path(), &[CFML_SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, ["system/Spare.cfc"]).unwrap();
        assert_eq!(cfml_marker(&db), version);
        let mut rebuilt = cfml_rows(&db);
        let mut wanted = rows;
        // The edited file's row is its new one.
        rebuilt.retain(|(key, _)| key != "cfml_heads:system/Spare.cfc");
        wanted.retain(|(key, _)| key != "cfml_heads:system/Spare.cfc");
        assert_eq!(rebuilt, wanted);
        assert_eq!(edge_projection(&db), expected);
    }

    const SOL_CONTEXT: (&str, &str) = (
        "contracts/utils/Context.sol",
        "pragma solidity ^0.8.20;\n\nabstract contract Context {\n    function _msgSender() internal view virtual returns (address) {\n        return msg.sender;\n    }\n}\n",
    );
    const SOL_OVERRIDE: (&str, &str) = (
        "contracts/metatx/ERC2771Context.sol",
        "pragma solidity ^0.8.20;\n\nimport {Context} from \"../utils/Context.sol\";\n\nabstract contract ERC2771Context is Context {\n    function _msgSender() internal view virtual override returns (address) {\n        return msg.sender;\n    }\n}\n",
    );
    const SOL_MIDDLE: (&str, &str) = (
        "contracts/Middle.sol",
        "pragma solidity ^0.8.20;\n\nimport \"./utils/Context.sol\";\n\nabstract contract Middle is Context {}\n",
    );
    const SOL_GOVERNOR: (&str, &str) = (
        "contracts/governance/Governor.sol",
        "pragma solidity ^0.8.20;\n\nimport \"../Middle.sol\";\n\nabstract contract Governor is Middle {\n    function castVote() public returns (address) {\n        return _msgSender();\n    }\n}\n",
    );
    const SOL_SPARE: (&str, &str) = (
        "contracts/Spare.sol",
        "pragma solidity ^0.8.20;\n\ncontract Spare {}\n",
    );
    const SOL_SPARE_EDITED: (&str, &str) = (
        "contracts/Spare.sol",
        "pragma solidity ^0.8.20;\n\ncontract Spare {\n    uint256 internal count;\n}\n",
    );

    fn solidity_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::solidity_scope::HEAD_ROW_KEY_PREFIX)
            .unwrap()
    }

    /// W4-SOL-01: an index without the Solidity marker (built before it, or
    /// left by a failed sync) has every Solidity file re-resolved by its next
    /// sync and its head rows rebuilt: a bare call an older index linked
    /// wrongly from an unchanged contract ends where a fresh index puts it.
    #[test]
    fn an_index_without_the_solidity_marker_rebuilds_the_head_rows() {
        let version = Some(crate::solidity_heads::VERSION.to_string());
        let dir = TestDir::new("solidity-heads-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [
            SOL_CONTEXT,
            SOL_OVERRIDE,
            SOL_MIDDLE,
            SOL_GOVERNOR,
            SOL_SPARE,
        ];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        let marker = || {
            Store::open(&db)
                .unwrap()
                .get_project_metadata(crate::solidity_heads::VERSION_KEY)
                .unwrap()
        };
        assert_eq!(marker(), version);
        let rows = solidity_rows(&db);
        assert!(
            rows.iter()
                .any(|(key, _)| key == "solidity_heads:contracts/Middle.sol"),
            "{rows:#?}"
        );
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let moved = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "UPDATE edges SET target = (SELECT id FROM nodes WHERE qualified_name = \
                     'ERC2771Context::_msgSender') WHERE kind = 'calls' AND target = (SELECT id \
                     FROM nodes WHERE qualified_name = 'Context::_msgSender')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(moved, 1, "the call edge an older index linked elsewhere");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::solidity_scope::HEAD_ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .delete_project_metadata(crate::solidity_heads::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        write_files(dir.path(), &[SOL_SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, ["contracts/Spare.sol"]).unwrap();
        assert_eq!(marker(), version);
        let mut rebuilt = solidity_rows(&db);
        let mut wanted = rows;
        // The edited file's row is its new one.
        rebuilt.retain(|(key, _)| key != "solidity_heads:contracts/Spare.sol");
        wanted.retain(|(key, _)| key != "solidity_heads:contracts/Spare.sol");
        assert_eq!(rebuilt, wanted);
        assert_eq!(edge_projection(&db), expected);
    }

    const LIQ_LAYOUT: (&str, &str) = (
        "layout/theme.liquid",
        "{% section 'main-product' %}{{ content_for_layout }}\n",
    );
    const LIQ_SECTION: (&str, &str) = (
        "sections/main-product.liquid",
        "<div>{{ product.title }}</div>\n",
    );
    const LIQ_TEMPLATE: (&str, &str) = (
        "templates/product.json",
        "{\"sections\":{\"main\":{\"type\":\"main-product\"}},\"order\":[\"main\"]}",
    );
    const LIQ_SPARE: (&str, &str) = ("src/spare.ts", "export const spare = 1;\n");

    fn stored_paths(db: &Path) -> Vec<String> {
        Store::open(db)
            .unwrap()
            .all_files()
            .unwrap()
            .into_iter()
            .map(|file| file.path)
            .collect()
    }

    /// W4-LIQ-01: an index without the Shopify theme marker (left by a
    /// failed sync, which withdraws it first) has its next sync hand every
    /// indexed JSON template to the per-path pass: one that no theme holds
    /// any more leaves though the row never recorded its theme, and the row
    /// and the marker are written again.
    #[test]
    fn an_index_without_the_shopify_marker_rechecks_every_json_template() {
        let version = Some(crate::shopify_themes::VERSION.to_string());
        let dir = TestDir::new("shopify-themes-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [LIQ_LAYOUT, LIQ_SECTION, LIQ_TEMPLATE, LIQ_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        let metadata = |key: &str| Store::open(&db).unwrap().get_project_metadata(key).unwrap();
        assert_eq!(metadata(crate::shopify_themes::VERSION_KEY), version);
        assert_eq!(
            metadata(crate::shopify_themes::ROW_KEY).as_deref(),
            Some("[\"\"]")
        );
        assert!(
            stored_paths(&db).contains(&LIQ_TEMPLATE.0.to_string()),
            "{:?}",
            stored_paths(&db)
        );
        {
            let store = Store::open(&db).unwrap();
            store
                .delete_project_metadata(crate::shopify_themes::ROW_KEY)
                .unwrap();
            store
                .delete_project_metadata(crate::shopify_themes::VERSION_KEY)
                .unwrap();
        }
        fs::remove_file(dir.path().join(LIQ_LAYOUT.0)).unwrap();
        sync_changed_paths(dir.path(), &db, [LIQ_LAYOUT.0]).unwrap();
        assert_eq!(metadata(crate::shopify_themes::VERSION_KEY), version);
        assert_eq!(
            metadata(crate::shopify_themes::ROW_KEY).as_deref(),
            Some("[]")
        );
        assert_eq!(
            stored_paths(&db),
            [LIQ_SECTION.0, LIQ_SPARE.0],
            "a JSON template no theme holds leaves"
        );
        assert_eq!(
            edge_projection(&db),
            fresh_edges(
                "shopify-themes-bootstrap-fresh",
                &[LIQ_SECTION, LIQ_TEMPLATE, LIQ_SPARE]
            )
        );
    }

    /// W4-LIQ-01: a sync that stops after the theme lane found a theme come or go, before the
    /// per-path pass stored or dropped any of its JSON, is rolled back whole, leaving the index as
    /// it was; its retry, alone or beside an unrelated change, takes the moved roots up, though no
    /// indexed file points at the theme (one of JSON templates only).
    #[test]
    fn a_sync_stopped_before_a_shopify_themes_json_moved_is_undone_and_its_retry_takes_it_up() {
        const TEMPLATE: (&str, &str) = (
            "shop/templates/index.json",
            "{\"sections\":{\"main\":{\"type\":\"main\"}},\"order\":[\"main\"]}",
        );
        const SCHEMA: (&str, &str) = ("shop/config/settings_schema.json", "[]");
        const SPARE_EDITED: (&str, &str) = ("src/spare.ts", "export const spare = 2;\n");
        let version = Some(crate::shopify_themes::VERSION.to_string());
        let dir = TestDir::new("shopify-themes-pending");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [TEMPLATE, LIQ_SPARE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(
            stored_paths(&db),
            [LIQ_SPARE.0],
            "no theme holds the JSON yet"
        );
        let metadata = |key: &str| Store::open(&db).unwrap().get_project_metadata(key).unwrap();
        let fail_once = |paths: &[&str]| {
            let before_failure = stored_rows(&db);
            FAIL_AFTER_SHOPIFY_REFRESH.with(|fail| fail.set(true));
            let failed = sync_changed_paths(dir.path(), &db, paths.iter().copied());
            FAIL_AFTER_SHOPIFY_REFRESH.with(|fail| fail.set(false));
            assert!(failed.is_err(), "the injected failure must stop the sync");
            assert_eq!(
                stored_rows(&db),
                before_failure,
                "a failed sync leaves the index as it was"
            );
        };

        // The schema comes and the sync stops; one with nothing changed
        // takes the theme's JSON in.
        write_files(dir.path(), &[SCHEMA]);
        fail_once(&[SCHEMA.0]);
        assert_eq!(stored_paths(&db), [LIQ_SPARE.0]);
        sync_changed_paths(dir.path(), &db, [SCHEMA.0]).unwrap();
        assert_eq!(stored_paths(&db), [TEMPLATE.0, LIQ_SPARE.0]);
        assert_eq!(metadata(crate::shopify_themes::PENDING_KEY), None);
        assert_eq!(
            metadata(crate::shopify_themes::ROW_KEY).as_deref(),
            Some("[\"shop\"]")
        );

        // The schema goes and the sync stops; an unrelated change takes the
        // JSON out.
        fs::remove_file(dir.path().join(SCHEMA.0)).unwrap();
        fail_once(&[SCHEMA.0]);
        write_files(dir.path(), &[SPARE_EDITED]);
        sync_changed_paths(dir.path(), &db, [SCHEMA.0, LIQ_SPARE.0]).unwrap();
        assert_eq!(stored_paths(&db), [LIQ_SPARE.0]);
        assert_eq!(metadata(crate::shopify_themes::PENDING_KEY), None);

        // It comes again and the sync stops with the marker withdrawn, as its
        // first change would; one with nothing changed takes the JSON in.
        write_files(dir.path(), &[SCHEMA]);
        fail_once(&[SCHEMA.0]);
        Store::open(&db)
            .unwrap()
            .delete_project_metadata(crate::shopify_themes::VERSION_KEY)
            .unwrap();
        sync_changed_paths(dir.path(), &db, [SCHEMA.0]).unwrap();
        assert_eq!(stored_paths(&db), [TEMPLATE.0, LIQ_SPARE.0]);
        assert_eq!(metadata(crate::shopify_themes::VERSION_KEY), version);
        assert_eq!(metadata(crate::shopify_themes::PENDING_KEY), None);
        assert_eq!(
            edge_projection(&db),
            fresh_edges(
                "shopify-themes-pending-fresh",
                &[TEMPLATE, SCHEMA, SPARE_EDITED]
            )
        );
    }

    /// W4-CPP-04: an index without the C/C++ marker (built before it, or
    /// left by a failed sync) has every C/C++ file re-resolved by its next
    /// sync: a stale call edge from an unchanged file is corrected.
    #[test]
    fn an_index_without_the_cpp_marker_re_resolves_every_cpp_file() {
        let version = Some(crate::cpp_dependents::VERSION.to_string());
        let dir = TestDir::new("cpp-surface-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [CPP_LISTS, CPP_TO_SKIP, CPP_USE, CPP_OTHER];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let moved = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "UPDATE edges SET target = (SELECT id FROM nodes WHERE qualified_name = \
                     'leveldb::OtherList::Insert') WHERE kind = 'calls' AND target = (SELECT id \
                     FROM nodes WHERE qualified_name = 'leveldb::SkipList::Insert')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(moved, 1, "the call edge to make stale");
            store
                .delete_project_metadata(crate::cpp_dependents::VERSION_KEY)
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        write_files(dir.path(), &[CPP_OTHER_EDITED]);
        sync_changed_paths(dir.path(), &db, ["db/other.cc"]).unwrap();
        assert_eq!(cpp_marker(&db), version);
        assert_eq!(edge_projection(&db), expected);
    }

    const NS_CONFIG: (&str, &str) = (
        "include/lib/config.h",
        "#pragma once\n#define LIB_BEGIN namespace lib {\n#define LIB_END }\n",
    );
    const NS_RUN: (&str, &str) = (
        "include/lib/run.h",
        "#pragma once\n#include \"lib/config.h\"\nLIB_BEGIN\ninline int run() { return 0; }\nLIB_END\n",
    );
    const NS_MAIN: (&str, &str) = (
        "src/main.cc",
        "#include \"lib/run.h\"\nint main() { return lib::run(); }\n",
    );

    fn namespace_rows(db: &Path) -> Vec<(String, String)> {
        Store::open(db)
            .unwrap()
            .project_metadata_with_prefix(rem_graph_resolve::cpp_namespaces::ROW_KEY_PREFIX)
            .unwrap()
    }

    /// W4-CPP-07: an index whose C/C++ marker is version 1, built before the
    /// namespace rows existed, has them rebuilt by its next sync, which
    /// re-resolves every C/C++ file and writes version 2: the call through
    /// a macro-opened namespace an older sync left without its edge comes
    /// back.
    #[test]
    fn a_version_one_cpp_marker_rebuilds_the_namespace_rows() {
        let version = Some(crate::cpp_dependents::VERSION.to_string());
        let dir = TestDir::new("cpp-namespace-bootstrap");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [NS_CONFIG, NS_RUN, NS_MAIN, CPP_OTHER];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(cpp_marker(&db), version);
        let rows = namespace_rows(&db);
        assert_eq!(
            rows.iter().map(|(key, _)| key.as_str()).collect::<Vec<_>>(),
            [
                "cpp_namespace_surface:include/lib/config.h",
                "cpp_namespace_surface:include/lib/run.h",
            ]
        );
        let expected = edge_projection(&db);
        {
            let store = Store::open(&db).unwrap();
            let dropped = store
                .changed_rows("edges", |conn| {
                    conn.execute(
                        "DELETE FROM edges WHERE kind = 'calls' AND target = (SELECT id FROM nodes \
                     WHERE name = 'run' AND kind = 'function')",
                        [],
                    )
                })
                .unwrap();
            assert_eq!(dropped, 1, "the call edge an older sync lost");
            store
                .delete_project_metadata_with_prefix(
                    rem_graph_resolve::cpp_namespaces::ROW_KEY_PREFIX,
                )
                .unwrap();
            store
                .set_project_metadata(crate::cpp_dependents::VERSION_KEY, "1")
                .unwrap();
        }
        assert_ne!(edge_projection(&db), expected);
        write_files(dir.path(), &[CPP_OTHER_EDITED]);
        sync_changed_paths(dir.path(), &db, ["db/other.cc"]).unwrap();
        assert_eq!(cpp_marker(&db), version);
        assert_eq!(namespace_rows(&db), rows);
        assert_eq!(edge_projection(&db), expected);
    }

    /// W4-CPP-04: a header edit that leaves its type surface alone (a
    /// method's body) touches no name, so no file's text is read; an alias
    /// retargeted touches its name.
    #[test]
    fn only_a_changed_type_surface_touches_names() {
        let last = || crate::cpp_dependents::tests::LAST_NAMES.with(|last| last.borrow().clone());
        let dir = TestDir::new("cpp-surface-names");
        let db = default_db_path(dir.path()).unwrap();
        let initial = [CPP_LISTS, CPP_TO_SKIP, CPP_USE];
        write_files(dir.path(), &initial);
        sync_changed_paths(dir.path(), &db, initial.iter().map(|(path, _)| *path)).unwrap();

        write_files(dir.path(), &[CPP_LISTS_BODY_EDIT]);
        sync_changed_paths(dir.path(), &db, ["db/lists.hpp"]).unwrap();
        assert_eq!(last(), Some(Vec::new()));

        write_files(dir.path(), &[CPP_TO_OTHER]);
        sync_changed_paths(dir.path(), &db, ["db/aliases.hpp"]).unwrap();
        assert_eq!(last(), Some(vec!["Table".to_string()]));
        assert_eq!(
            edge_projection(&db),
            fresh_edges(
                "cpp-surface-names-fresh",
                &[CPP_LISTS_BODY_EDIT, CPP_TO_OTHER, CPP_USE]
            )
        );
    }

    #[test]
    fn unchanged_file_hash_is_not_reindexed() {
        let dir = TestDir::new("watch-skip");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src/app.ts"),
            "export function answer() { return 42; }\n",
        )
        .unwrap();
        let db = default_db_path(dir.path()).unwrap();

        let first = sync_changed_paths(dir.path(), &db, ["src/app.ts"]).unwrap();
        assert_eq!(first.files_reindexed, 1);
        fs::write(
            dir.path().join("src/app.ts"),
            "export function answer() { return 42; }\n",
        )
        .unwrap();
        // A touch the stat pre-filter cannot see past.
        let touched = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        fs::File::options()
            .write(true)
            .open(dir.path().join("src/app.ts"))
            .unwrap()
            .set_modified(touched)
            .unwrap();
        let second = sync_changed_paths(dir.path(), &db, ["src/app.ts"]).unwrap();
        assert_eq!(second.files_reindexed, 0);
        assert_eq!(second.files_skipped_unchanged, 1);
        // The hash matched, so the tree's new stat is remembered (`file_stats`)
        // and the next sync skips the hash.
        let recorded: i64 = rusqlite::Connection::open(&db)
            .unwrap()
            .query_row(
                "SELECT modified_at FROM file_stats WHERE path = 'src/app.ts'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(recorded, 1_000_000_000);
    }

    #[test]
    fn changed_paths_lists_sorted_relative_path_deterministically() {
        // Given: two source files freshly written into the project.
        let dir = TestDir::new("watch-changed-paths");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src/zeta.ts"),
            "export function zeta() { return 1; }\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("src/alpha.ts"),
            "export function alpha() { return 2; }\n",
        )
        .unwrap();
        let db = default_db_path(dir.path()).unwrap();

        // When: a sync processes them in reverse-sorted input order.
        let first = sync_changed_paths(dir.path(), &db, ["src/zeta.ts", "src/alpha.ts"]).unwrap();

        // Then: changed_paths is the SORTED relative-path list (not input order).
        assert_eq!(
            first.changed_paths,
            vec!["src/alpha.ts".to_string(), "src/zeta.ts".to_string()],
        );

        // And: a second identical sync (re-touching both) yields the same list,
        // proving determinism across runs despite the HashSet source.
        fs::write(
            dir.path().join("src/zeta.ts"),
            "export function zeta() { return 11; }\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("src/alpha.ts"),
            "export function alpha() { return 22; }\n",
        )
        .unwrap();
        let second = sync_changed_paths(dir.path(), &db, ["src/zeta.ts", "src/alpha.ts"]).unwrap();
        assert_eq!(second.changed_paths, first.changed_paths);
    }

    #[test]
    fn changed_paths_empty_when_nothing_reindexed() {
        // Given: a file already indexed once.
        let dir = TestDir::new("watch-changed-paths-empty");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src/app.ts"),
            "export function answer() { return 42; }\n",
        )
        .unwrap();
        let db = default_db_path(dir.path()).unwrap();
        let _ = sync_changed_paths(dir.path(), &db, ["src/app.ts"]).unwrap();

        // When: a sync re-checks the same unchanged file.
        let second = sync_changed_paths(dir.path(), &db, ["src/app.ts"]).unwrap();

        // Then: nothing was reindexed, so changed_paths is empty.
        assert_eq!(second.files_reindexed, 0);
        assert!(second.changed_paths.is_empty());
    }

    /// W5-09d: the outcome carries each changed path's row as the sync left
    /// it, the same row a later read-only open finds, and `None` for a file
    /// the sync removed.
    #[test]
    fn changed_records_are_the_rows_the_sync_left() {
        let dir = TestDir::new("watch-changed-records");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src/app.ts"),
            "export function answer() { return 42; }\n",
        )
        .unwrap();
        fs::write(dir.path().join("src/gone.ts"), "export const gone = 1;\n").unwrap();
        let db = default_db_path(dir.path()).unwrap();
        let _ = sync_changed_paths(dir.path(), &db, ["src/app.ts", "src/gone.ts"]).unwrap();

        fs::write(
            dir.path().join("src/app.ts"),
            "export function answer() { return 43; }\nexport function more() {}\n",
        )
        .unwrap();
        fs::remove_file(dir.path().join("src/gone.ts")).unwrap();
        let outcome = sync_changed_paths(dir.path(), &db, ["src/app.ts", "src/gone.ts"]).unwrap();

        let records = outcome.changed_records.expect("a sync hands its rows back");
        assert_eq!(
            records
                .iter()
                .map(|(path, _)| path.as_str())
                .collect::<Vec<_>>(),
            outcome
                .changed_paths
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
        );
        let paths = IndexPaths::resolve(dir.path(), None).unwrap();
        let store =
            Store::open_for_read(&paths, Instant::now() + Duration::from_secs(10), || false)
                .unwrap();
        for (path, record) in &records {
            assert_eq!(record, &store.file_by_path(path).unwrap(), "{path}");
        }
        let app = records
            .iter()
            .find(|(path, _)| path == "src/app.ts")
            .and_then(|(_, record)| record.as_ref())
            .expect("the edited file keeps its row");
        assert_eq!(app.node_count, 3, "the row after the edit, with `more`");
        assert!(
            records
                .iter()
                .any(|(path, record)| path == "src/gone.ts" && record.is_none()),
            "the removed file has no row"
        );
    }

    fn stored_refs_marker(db: &Path) -> Option<String> {
        Store::open(db)
            .unwrap()
            .get_project_metadata(crate::resolved_refs::VERSION_KEY)
            .unwrap()
    }

    /// `files` under a full index: a sync, then the rebuild an outdated
    /// namespace escalates to, which writes the stored-references marker as
    /// every full index does (W5-09e).
    fn fully_indexed(name: &str, files: &[(&str, &str)]) -> (TestDir, PathBuf) {
        let dir = TestDir::new(name);
        write_files(dir.path(), files);
        let db = default_db_path(dir.path()).unwrap();
        sync_changed_paths(dir.path(), &db, files.iter().map(|(path, _)| *path)).unwrap();
        assert_eq!(
            stored_refs_marker(&db),
            None,
            "a sync never writes the marker"
        );
        stage_outdated(&dir);
        sync_project_once(dir.path()).unwrap();
        assert!(
            stored_refs_marker(&db).is_some_and(|marker| marker.starts_with("1:")),
            "a full index writes the marker"
        );
        (dir, db)
    }

    const STORED_LIB: (&str, &str) = (
        "src/lib.ts",
        "export function helper(): number {\n  return 1;\n}\n\nexport function other(): number {\n  return 2;\n}\n",
    );
    const STORED_LIB_SHIFTED: (&str, &str) = (
        "src/lib.ts",
        "// one line down\nexport function helper(): number {\n  return 1;\n}\n\nexport function other(): number {\n  return 2;\n}\n",
    );
    const STORED_A: (&str, &str) = (
        "src/a.ts",
        "import { helper } from './lib';\n\nexport function a(): number {\n  return helper();\n}\n",
    );
    const STORED_B: (&str, &str) = (
        "src/b.ts",
        "import { helper, other } from './lib';\n\nexport function b(): number {\n  return helper() + other();\n}\n",
    );

    fn refresh(file: &str, stored: bool, whole: bool) -> DependentRefresh {
        DependentRefresh {
            file: file.to_string(),
            stored,
            whole,
        }
    }

    /// W5-09e: under the marker a full index wrote, the dependents of an
    /// edited file are re-resolved from their stored references, site by
    /// site, without being extracted; the graph is a fresh index's and the
    /// marker is back once the sync is persisted.
    #[test]
    fn an_unchanged_dependent_is_re_resolved_from_its_stored_references() {
        let (dir, db) = fully_indexed("stored-refs", &[STORED_LIB, STORED_A, STORED_B]);
        let marker = stored_refs_marker(&db);
        take_dependent_refreshes();

        write_files(dir.path(), &[STORED_LIB_SHIFTED]);
        sync_changed_paths(dir.path(), &db, ["src/lib.ts"]).unwrap();

        assert_eq!(
            take_dependent_refreshes(),
            [
                refresh("src/a.ts", true, false),
                refresh("src/b.ts", true, false)
            ]
        );
        assert_eq!(
            edge_projection(&db),
            fresh_edges(
                "stored-refs-fresh",
                &[STORED_LIB_SHIFTED, STORED_A, STORED_B]
            )
        );
        assert_eq!(stored_refs_marker(&db), marker, "the marker is back");
    }

    /// W5-09e: with no marker, or one a full index did not write for these
    /// inputs, a dependent is extracted as before, and the sync leaves the
    /// marker away.
    #[test]
    fn without_a_valid_marker_a_dependent_is_extracted() {
        let dir = TestDir::new("stored-refs-none");
        write_files(dir.path(), &[STORED_LIB, STORED_A, STORED_B]);
        let db = default_db_path(dir.path()).unwrap();
        sync_changed_paths(dir.path(), &db, ["src/lib.ts", "src/a.ts", "src/b.ts"]).unwrap();
        take_dependent_refreshes();

        write_files(dir.path(), &[STORED_LIB_SHIFTED]);
        sync_changed_paths(dir.path(), &db, ["src/lib.ts"]).unwrap();
        assert_eq!(
            take_dependent_refreshes(),
            [
                refresh("src/a.ts", false, false),
                refresh("src/b.ts", false, false)
            ]
        );
        assert_eq!(stored_refs_marker(&db), None);
        assert_eq!(
            edge_projection(&db),
            fresh_edges(
                "stored-refs-none-fresh",
                &[STORED_LIB_SHIFTED, STORED_A, STORED_B]
            )
        );

        Store::open(&db)
            .unwrap()
            .set_project_metadata(crate::resolved_refs::VERSION_KEY, "1:stale")
            .unwrap();
        write_files(dir.path(), &[STORED_LIB]);
        sync_changed_paths(dir.path(), &db, ["src/lib.ts"]).unwrap();
        assert_eq!(
            take_dependent_refreshes(),
            [
                refresh("src/a.ts", false, false),
                refresh("src/b.ts", false, false)
            ]
        );
        assert_eq!(stored_refs_marker(&db), None, "a stale marker is dropped");
    }

    /// A module whose declarations only use another is not pulled in by that
    /// one's declaration facts moving, and is when what it reaches can move.
    #[test]
    fn a_module_that_only_uses_a_moved_declaration_keeps_its_importers() {
        const LIB: &str = "export function helper() {}\nexport const theme = { a: 1 };\n";
        let (dir, db) = fully_indexed(
            "surface-uses",
            &[
                ("src/lib.ts", LIB),
                ("src/index.ts", "export * from './lib';\n"),
                (
                    "src/user.ts",
                    "import { helper } from './index';\nexport const api = { helper };\n",
                ),
                (
                    "src/consumer.ts",
                    "import { api } from './user';\nexport function run() {\n  return api;\n}\n",
                ),
            ],
        );
        let refreshed = |files: &[(&str, &str)]| {
            take_dependent_refreshes();
            write_files(dir.path(), files);
            sync_changed_paths(dir.path(), &db, files.iter().map(|(path, _)| *path)).unwrap();
            take_dependent_refreshes()
                .into_iter()
                .map(|refresh| refresh.file)
                .collect::<Vec<_>>()
        };
        let facts = refreshed(&[(
            "src/lib.ts",
            "export function helper() {}\nexport const theme = { a: 1, b: 2 };\n",
        )]);
        assert!(facts.contains(&"src/user.ts".to_string()), "{facts:?}");
        assert!(!facts.contains(&"src/consumer.ts".to_string()), "{facts:?}");

        // `export *` gaining a specifier moves what the barrel reaches.
        let moved = refreshed(&[
            ("src/more.ts", "export const more = 1;\n"),
            (
                "src/index.ts",
                "export * from './lib';\nexport * from './more';\n",
            ),
        ]);
        assert!(moved.contains(&"src/consumer.ts".to_string()), "{moved:?}");
    }

    /// A change to declaration facts alone reaches the dependents that write
    /// a name it moved: through barrels, renames and aliases, and no other, not
    /// even the importers of a value made from it, which resolution reads
    /// nothing of the name through. A module no name can be told of keeps them
    /// all.
    #[test]
    fn a_moved_declaration_refreshes_the_dependents_that_write_its_names() {
        const THEME: &str = "export const theme = { a: 1 };\nexport const other = { z: 1 };\n";
        let reads = |import: &str, name: &str| {
            format!("{import};\nexport function read() {{\n  return {name};\n}}\n")
        };
        let named = reads("import { theme } from './lib'", "theme");
        let sibling = reads("import { other } from './lib'", "other");
        let aliased = reads("import { theme as t } from './lib'", "t");
        let barrelled = reads("import { theme } from './index'", "theme");
        let barrel_other = reads("import { other } from './index'", "other");
        let renamed = reads("import { skin } from './renaming'", "skin");
        let star = reads("import * as ns from './lib'", "ns.other");
        let star_key = reads("import * as ns from './lib'", "[ns.other, ns[\"theme\"]]");
        let chained = reads("import { mine } from './chain'", "mine");
        let by_default = reads("import anything from './def'", "anything");
        let cjs_user = reads("const { one } = require('./cjs')", "one");
        let (dir, db) = fully_indexed(
            "surface-names",
            &[
                ("src/lib.ts", THEME),
                ("src/index.ts", "export * from './lib';\n"),
                (
                    "src/renaming.ts",
                    "export { theme as skin } from './lib';\n",
                ),
                (
                    "src/chain.ts",
                    "import { theme } from './lib';\nexport const mine = theme;\n",
                ),
                (
                    "src/def.ts",
                    "const palette = { a: 1 };\nexport default palette;\n",
                ),
                (
                    "src/cjs.js",
                    "const one = { a: 1 };\nconst two = { b: 1 };\nmodule.exports = { one, two };\n",
                ),
                ("src/named.ts", &named),
                ("src/sibling.ts", &sibling),
                ("src/aliased.ts", &aliased),
                ("src/barrelled.ts", &barrelled),
                ("src/barrel_other.ts", &barrel_other),
                ("src/renamed.ts", &renamed),
                ("src/star.ts", &star),
                ("src/star_key.ts", &star_key),
                ("src/chained.ts", &chained),
                ("src/by_default.ts", &by_default),
                ("src/cjs_user.js", &cjs_user),
            ],
        );
        let refreshed = |path: &str, contents: &str| {
            take_dependent_refreshes();
            write_files(dir.path(), &[(path, contents)]);
            sync_changed_paths(dir.path(), &db, [path]).unwrap();
            take_dependent_refreshes()
                .into_iter()
                // The name lane re-resolves single sites; the surface, files.
                .filter(|refresh| refresh.whole)
                .map(|refresh| refresh.file)
                .filter(|file| !["src/index.ts", "src/renaming.ts"].contains(&file.as_str()))
                .collect::<BTreeSet<_>>()
        };
        let files = |names: &[&str]| {
            names
                .iter()
                .map(|name| format!("src/{name}"))
                .collect::<BTreeSet<_>>()
        };
        assert_eq!(
            refreshed(
                "src/lib.ts",
                "export const theme = { a: 1, b: 2 };\nexport const other = { z: 1 };\n"
            ),
            files(&[
                "aliased.ts",
                "barrelled.ts",
                "chain.ts",
                "named.ts",
                "renamed.ts",
                "star_key.ts",
            ])
        );
        assert_eq!(
            refreshed(
                "src/def.ts",
                "const palette = { a: 1, b: 2 };\nexport default palette;\n"
            ),
            files(&["by_default.ts"])
        );
        // No name tells who reads a CommonJS module: every dependent.
        assert_eq!(
            refreshed(
                "src/cjs.js",
                "const one = { a: 1 };\nconst two = { b: 1, c: 2 };\nmodule.exports = { one, two };\n"
            ),
            files(&["cjs_user.js"])
        );
    }

    /// W5-09e: a captured site with no stored reference sends its file down
    /// the whole-file lane, as a site the extraction cannot reproduce does.
    #[test]
    fn a_site_without_stored_references_takes_the_whole_file_lane() {
        let (dir, db) = fully_indexed("stored-refs-site", &[STORED_LIB, STORED_A, STORED_B]);
        let gone = Store::open(&db)
            .unwrap()
                .changed_rows("resolved_refs", |conn| conn.execute(
                "DELETE FROM resolved_refs WHERE file_path = 'src/a.ts' AND reference_name = 'helper' AND reference_kind = 'calls'",
                [],
            ))
                .unwrap();
        assert_eq!(
            gone, 1,
            "the call of `helper` in a.ts was resolved and kept"
        );
        take_dependent_refreshes();

        write_files(dir.path(), &[STORED_LIB_SHIFTED]);
        sync_changed_paths(dir.path(), &db, ["src/lib.ts"]).unwrap();
        assert_eq!(
            take_dependent_refreshes(),
            [
                refresh("src/a.ts", true, true),
                refresh("src/b.ts", true, false)
            ]
        );
    }

    const GODOT_PROJECT: (&str, &str) = (
        "project.godot",
        "config_version=5\n\n[application]\n\nconfig/name=\"Fixture\"\n\n[autoload]\n\nGameFlow=\"*res://game_flow.gd\"\n",
    );
    const GODOT_FLOW: (&str, &str) = (
        "game_flow.gd",
        "extends Node\n\nfunc return_to_map() -> void:\n\tpass\n",
    );
    const GODOT_FLOW_SHIFTED: (&str, &str) = (
        "game_flow.gd",
        "extends Node\n\n# one line down\nfunc return_to_map() -> void:\n\tpass\n",
    );
    const GODOT_STAGE: (&str, &str) = (
        "stage.gd",
        "extends Node\n\nfunc _goto_map() -> void:\n\tGameFlow.return_to_map()\n",
    );
    const GODOT_STAGE_EDITED: (&str, &str) = (
        "stage.gd",
        "extends Node\n\nfunc _goto_map() -> void:\n\tGameFlow.return_to_map()\n\tGameFlow.return_to_map()\n",
    );
    const GODOT_HUD: (&str, &str) = (
        "hud.gd",
        "extends Node\n\nfunc _show_map() -> void:\n\tGameFlow.return_to_map()\n",
    );
    const GODOT_SCENE: (&str, &str) = (
        "main.tscn",
        "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://stage.gd\" id=\"1_stage\"]\n\n[node name=\"Main\" type=\"Node\"]\nscript = ExtResource(\"1_stage\")\n",
    );

    /// W5-09e: the marker digests the Godot DSL configuration a `.tres`
    /// extraction reads, so a changed configuration leaves the dependents
    /// to extraction and the marker away until the next full index.
    #[test]
    fn a_changed_godot_dsl_configuration_leaves_dependents_to_extraction() {
        let files = [GODOT_PROJECT, GODOT_FLOW, GODOT_STAGE, GODOT_SCENE];
        let (dir, db) = fully_indexed("stored-refs-dsl", &files);
        fs::write(
            index_paths(dir.path()).unwrap().extension_config(),
            r#"{ "godot": { "dsl": { "resourceFields": ["skill_effect"] } } }"#,
        )
        .unwrap();
        take_dependent_refreshes();

        write_files(dir.path(), &[GODOT_FLOW_SHIFTED]);
        sync_changed_paths(dir.path(), &db, ["game_flow.gd"]).unwrap();
        assert_eq!(
            take_dependent_refreshes(),
            [refresh("stage.gd", false, false)]
        );
        assert_eq!(stored_refs_marker(&db), None);
    }

    /// S9.1b: a sync failing once a changed file's rows are replaced, and before it re-read the
    /// files depending on them, is rolled back whole, edges into the file's old rows included, so
    /// the index stays as it was; its retry ends where a fresh index does.
    #[test]
    fn a_sync_failing_before_its_dependents_is_undone_and_its_retry_converges() {
        const A: (&str, &str) = ("src/a.rs", "pub fn foo() -> i32 {\n    1\n}\n");
        const A_EDITED: (&str, &str) = ("src/a.rs", "pub fn foo() -> i32 {\n    2\n}\n");
        const B: (&str, &str) = (
            "src/b.rs",
            "use crate::a::foo;\n\npub fn bar() -> i32 {\n    foo()\n}\n",
        );
        let dir = TestDir::new("redo-dependents");
        let db = default_db_path(dir.path()).unwrap();
        write_files(dir.path(), &[A, B]);
        sync_changed_paths(dir.path(), &db, [A.0, B.0]).unwrap();
        let fresh = fresh_edges("redo-dependents-fresh", &[A_EDITED, B]);
        assert!(
            fresh
                .iter()
                .any(|edge| edge.contains("bar -[calls]-> src/a.rs:")),
            "{fresh:?}"
        );

        write_files(dir.path(), &[A_EDITED]);
        let before_failure = stored_rows(&db);
        FAIL_BEFORE_FRAMEWORK_REFS.with(|fail| fail.set(true));
        let failed = sync_changed_paths(dir.path(), &db, [A.0]);
        FAIL_BEFORE_FRAMEWORK_REFS.with(|fail| fail.set(false));
        assert!(failed.is_err(), "the injected failure must stop the sync");
        assert_eq!(
            stored_rows(&db),
            before_failure,
            "a failed sync leaves the index as it was"
        );

        sync_changed_paths(dir.path(), &db, [A.0]).unwrap();
        assert_eq!(edge_projection(&db), fresh);
        let store = Store::open(&db).unwrap();
        assert!(!store.is_resolution_incomplete().unwrap());
    }

    /// W5-09e: a sync failing once a changed file's base references are
    /// written and before its framework references are rolls all of it back:
    /// the file keeps its old hash and the marker stays. Its retry (the watcher
    /// keeps a failed batch) gives the file its framework references, so the
    /// index matches a full index of the edited tree.
    #[test]
    fn a_sync_failing_before_framework_references_is_undone_and_its_retry_converges() {
        let files = [
            GODOT_PROJECT,
            GODOT_FLOW,
            GODOT_STAGE,
            GODOT_HUD,
            GODOT_SCENE,
        ];
        let (dir, db) = fully_indexed("stored-refs-fail", &files);

        write_files(dir.path(), &[GODOT_STAGE_EDITED]);
        let before_failure = stored_rows(&db);
        FAIL_BEFORE_FRAMEWORK_REFS.with(|fail| fail.set(true));
        let failed = sync_changed_paths(dir.path(), &db, ["stage.gd"]);
        FAIL_BEFORE_FRAMEWORK_REFS.with(|fail| fail.set(false));
        assert!(failed.is_err(), "the injected failure must stop the sync");
        assert_eq!(
            stored_rows(&db),
            before_failure,
            "a failed sync leaves the index as it was"
        );

        sync_changed_paths(dir.path(), &db, ["stage.gd"]).unwrap();
        assert!(stored_refs_marker(&db).is_some(), "the marker stays");
        let edited = [
            GODOT_PROJECT,
            GODOT_FLOW,
            GODOT_STAGE_EDITED,
            GODOT_HUD,
            GODOT_SCENE,
        ];
        let (_fresh_dir, fresh_db) = fully_indexed("stored-refs-fail-fresh", &edited);
        assert_eq!(edge_projection(&db), edge_projection(&fresh_db));
    }

    /// W5-09e: `project.godot`'s extraction maps `uid://` autoloads through
    /// every `.gd.uid` and `.tscn`, so it is extracted even under the
    /// marker. No resolution rule gives it an outgoing edge today, so no sync
    /// reaches it as a dependent: the refresh is driven directly.
    #[test]
    fn project_godot_is_extracted_even_under_the_marker() {
        let project = (
            "project.godot",
            "config_version=5\n\n[application]\n\nconfig/name=\"Fixture\"\n\n[autoload]\n\nGameFlow=\"*uid://gfscript\"\n",
        );
        let files = [
            project,
            GODOT_FLOW,
            ("game_flow.gd.uid", "uid://gfscript\n"),
            GODOT_STAGE,
            GODOT_SCENE,
        ];
        let (dir, db) = fully_indexed("stored-refs-godot", &files);
        let autoloads = |store: &Store| -> Vec<String> {
            store
                .stored_refs_of_file("project.godot")
                .unwrap()
                .into_iter()
                .filter(|reference| {
                    reference.reference_subkind
                        == Some(rem_graph_core::types::ReferenceSubkind::Autoload)
                })
                .map(|reference| reference.reference_name)
                .collect()
        };
        let mut store = Store::open(&db).unwrap();
        assert_eq!(autoloads(&store), ["game_flow.gd"]);

        // The sidecar's uid moves; `project.godot` itself does not change.
        write_files(dir.path(), &[("game_flow.gd.uid", "uid://other\n")]);
        let paths = index_paths(dir.path()).unwrap();
        let scope = ProjectScope::load(dir.path(), &paths).unwrap();
        let mut resolver = ReferenceResolver::new(dir.path().to_string_lossy())
            .with_max_file_size(scope.options.max_file_size);
        {
            let context = resolver.store_context(&store);
            resolver.initialize(&context);
        }
        take_dependent_refreshes();
        refresh_dependent_refs(
            dir.path(),
            &mut store,
            &scope,
            &resolver,
            &BTreeMap::new(),
            &BTreeSet::from(["project.godot".to_string(), "stage.gd".to_string()]),
            &BTreeMap::new(),
            &HashSet::new(),
            true,
        )
        .unwrap();
        assert_eq!(
            take_dependent_refreshes(),
            [
                refresh("project.godot", false, true),
                refresh("stage.gd", true, true)
            ]
        );
        assert!(
            autoloads(&store).is_empty(),
            "the autoload the sidecar no longer names is gone"
        );
    }

    /// W5-09e: a parked path reference of `project.godot` (its main scene,
    /// before the scene exists) sends it down the whole-file lane once the
    /// file it names comes, and it is extracted there even under the marker.
    #[test]
    fn project_godot_reached_through_a_parked_path_is_extracted() {
        let project = (
            "project.godot",
            "config_version=5\n\n[application]\n\nconfig/name=\"Fixture\"\nrun/main_scene=\"res://scenes/main.tscn\"\n",
        );
        let (dir, db) = fully_indexed("stored-refs-godot-path", &[project, GODOT_FLOW]);
        take_dependent_refreshes();

        let scene = (
            "scenes/main.tscn",
            "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node\"]\n",
        );
        write_files(dir.path(), &[scene]);
        sync_changed_paths(dir.path(), &db, ["scenes/main.tscn"]).unwrap();
        assert_eq!(
            take_dependent_refreshes(),
            [refresh("project.godot", false, true)]
        );
        assert_eq!(
            edge_projection(&db),
            fresh_edges(
                "stored-refs-godot-path-fresh",
                &[project, GODOT_FLOW, scene]
            )
        );
    }

    /// W5-09e: under a full index, every file's stored references (its
    /// unresolved and resolved rows) are what extracting it again yields,
    /// row for row, across the languages and frameworks a sync reads.
    #[test]
    fn stored_references_are_each_files_extraction() {
        let files: &[(&str, &str)] = &[
            STORED_LIB,
            STORED_A,
            STORED_B,
            (
                "py/util.py",
                "class Greeter:\n    def greet(self, name):\n        return name\n\n\ndef helper():\n    return Greeter().greet('x')\n",
            ),
            (
                "py/main.py",
                "from util import helper, Greeter\n\n\ndef main():\n    helper()\n    return Greeter().greet('y')\n",
            ),
            (
                "cs/Lib.cs",
                "namespace App\n{\n    public enum Mode { A, B }\n\n    public static class Util\n    {\n        public static int Helper() => 1;\n    }\n}\n",
            ),
            (
                "cs/Use.cs",
                "using App;\n\nnamespace App.Use\n{\n    public class Runner\n    {\n        public Mode Mode = Mode.A;\n\n        public int Run() => Util.Helper();\n    }\n}\n",
            ),
            (
                "rs/lib.rs",
                "mod util;\n\nuse util::helper;\n\npub struct S;\n\nimpl S {\n    pub fn run(&self) -> u32 {\n        helper()\n    }\n}\n",
            ),
            ("rs/util.rs", "pub fn helper() -> u32 {\n    1\n}\n"),
            (
                "go/main.go",
                "package main\n\nfunc main() {\n\thelper()\n}\n",
            ),
            (
                "go/util.go",
                "package main\n\nfunc helper() int {\n\treturn 1\n}\n",
            ),
            (
                "java/App.java",
                "package app;\n\npublic class App {\n    public int run() {\n        return new Util().help();\n    }\n}\n",
            ),
            (
                "java/Util.java",
                "package app;\n\npublic class Util {\n    public int help() {\n        return 1;\n    }\n}\n",
            ),
            ("lua/main.lua", "local m = require('mod')\n\nreturn m.f()\n"),
            (
                "lua/mod.lua",
                "local M = {}\n\nfunction M.f()\n  return 1\nend\n\nreturn M\n",
            ),
            (
                "cpp/greeter.h",
                "class Greeter {\npublic:\n    Greeter();\n    void greet();\n};\n",
            ),
            (
                "cpp/main.cpp",
                "#include \"greeter.h\"\n\nint main() {\n    Greeter g;\n    g.greet();\n    Greeter* p = new Greeter();\n    p->greet();\n    return 0;\n}\n",
            ),
            (
                "php/A.php",
                "<?php\nnamespace App;\n\nclass A\n{\n    public function make(): B\n    {\n        return new B();\n    }\n}\n",
            ),
            ("php/B.php", "<?php\nnamespace App;\n\nclass B\n{\n}\n"),
            GODOT_PROJECT,
            GODOT_FLOW,
            GODOT_STAGE,
            GODOT_SCENE,
        ];
        let (dir, db) = fully_indexed("stored-refs-equal", files);
        let store = Store::open(&db).unwrap();
        let count = |table: &str| -> i64 {
            store
                .connection()
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get(0)
                })
                .unwrap()
        };
        assert!(count("resolved_refs") > 0 && count("unresolved_refs") > 0);

        let paths = index_paths(dir.path()).unwrap();
        let scope = ProjectScope::load(dir.path(), &paths).unwrap();
        let mut resolver = ReferenceResolver::new(dir.path().to_string_lossy())
            .with_max_file_size(scope.options.max_file_size);
        {
            let context = resolver.store_context(&store);
            resolver.initialize(&context);
        }
        let rows = |refs: Vec<rem_graph_core::types::UnresolvedRef>| -> Vec<String> {
            let mut rows = refs
                .iter()
                .map(|reference| serde_json::to_string(reference).unwrap())
                .collect::<Vec<_>>();
            rows.sort();
            rows
        };
        let mut compared = 0;
        for file in store.all_files().unwrap() {
            let extracted =
                extract_dependent_refs(dir.path(), &file.path, &scope, &resolver).unwrap();
            assert_eq!(
                rows(store.stored_refs_of_file(&file.path).unwrap()),
                rows(extracted),
                "{}",
                file.path
            );
            compared += 1;
        }
        assert_eq!(compared, files.len());
    }

    #[test]
    fn ignored_and_duplicate_paths_are_counted_and_deduped() {
        // Given: a project with one real source file.
        let dir = TestDir::new("watch-ignored-dup");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::create_dir_all(dir.path().join("node_modules/pkg")).unwrap();
        fs::write(
            dir.path().join("src/app.ts"),
            "export function answer() { return 42; }\n",
        )
        .unwrap();
        fs::write(dir.path().join("README.md"), "# docs\n").unwrap();
        fs::write(
            dir.path().join("node_modules/pkg/index.ts"),
            "export const x = 1;\n",
        )
        .unwrap();
        let db = default_db_path(dir.path()).unwrap();

        // When: the input mixes an escaping path (ignored via normalize),
        // a node_modules path (ignored via policy), a non-source file
        // (README.md), and the same source file listed twice (deduped).
        let outcome = sync_changed_paths(
            dir.path(),
            &db,
            [
                "../escape.ts",
                "node_modules/pkg/index.ts",
                "README.md",
                "src/app.ts",
                "src/app.ts",
            ],
        )
        .unwrap();

        // Then: the escaping path is ignored before the checked counter; the
        // node_modules + README paths are checked-then-ignored; the duplicate
        // source path is deduped; and exactly one file is reindexed.
        assert_eq!(outcome.files_reindexed, 1);
        assert!(
            outcome.files_ignored >= 3,
            "escape + node_modules + README should be ignored, got {}",
            outcome.files_ignored
        );
        assert_eq!(outcome.changed_paths, vec!["src/app.ts".to_string()]);
    }

    #[test]
    fn deleted_file_is_removed_from_store_on_sync() {
        // Given: a source file indexed once.
        let dir = TestDir::new("watch-delete");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        let file = dir.path().join("src/app.ts");
        fs::write(&file, "export function answer() { return 42; }\n").unwrap();
        let db = default_db_path(dir.path()).unwrap();
        let first = sync_changed_paths(dir.path(), &db, ["src/app.ts"]).unwrap();
        assert_eq!(first.files_reindexed, 1);

        // When: the file is deleted on disk and re-synced by path.
        fs::remove_file(&file).unwrap();
        let second = sync_changed_paths(dir.path(), &db, ["src/app.ts"]).unwrap();

        // Then: the sync takes the delete branch — one file removed, listed in
        // changed_paths, and the store no longer tracks it.
        assert_eq!(second.files_removed, 1);
        assert!(second.changed_paths.contains(&"src/app.ts".to_string()));
        let store = Store::open(&db).unwrap();
        assert!(
            store.file_by_path("src/app.ts").unwrap().is_none(),
            "deleted file must be dropped from the store"
        );
    }

    type RelevantEdgeRows = BTreeMap<String, (i64, String)>;

    fn dependent_ref_narrowing_fixture(name: &str) -> (TestDir, PathBuf, String) {
        let dir = TestDir::new(name);
        fs::create_dir_all(dir.path().join("src")).unwrap();

        let hub_source = (0..20)
            .map(|index| format!("export function hub_{index:02}(): void {{}}\n"))
            .collect::<String>();
        let mut consumer_source = String::from("export function consume(): void {\n");
        for index in 0..19 {
            consumer_source.push_str(&format!("  hub_{index:02}();\n"));
        }
        for index in 0..1_384 {
            consumer_source.push_str(&format!("  missing_{index:04}();\n"));
        }
        consumer_source.push_str("}\n");

        fs::write(dir.path().join("src/hub.ts"), &hub_source).unwrap();
        fs::write(dir.path().join("src/consumer.ts"), consumer_source).unwrap();
        let db = default_db_path(dir.path()).unwrap();
        sync_changed_paths(dir.path(), &db, ["src/hub.ts", "src/consumer.ts"]).unwrap();

        (dir, db, hub_source)
    }

    fn relevant_edge_rows(db: &Path) -> RelevantEdgeRows {
        let store = Store::open(db).unwrap();
        let mut stmt = store
            .connection()
            .prepare(
                r#"SELECT tgt.name, e.id, e.target
                FROM edges e
                JOIN nodes src ON src.id = e.source
                JOIN nodes tgt ON tgt.id = e.target
                WHERE src.file_path = 'src/consumer.ts'
                  AND tgt.file_path = 'src/hub.ts'
                  AND e.kind = 'calls'
                ORDER BY tgt.name"#,
            )
            .unwrap();
        stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                (row.get::<_, i64>(1)?, row.get::<_, String>(2)?),
            ))
        })
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
    }

    fn irrelevant_unresolved_rows(db: &Path) -> Vec<(String, i64)> {
        let store = Store::open(db).unwrap();
        let mut stmt = store
            .connection()
            .prepare(
                r#"SELECT reference_name, id
                FROM unresolved_refs
                WHERE file_path = 'src/consumer.ts'
                  AND reference_name LIKE 'missing_%'
                ORDER BY reference_name, id"#,
            )
            .unwrap();
        stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    fn assert_relevant_edges_were_rebuilt(before: &RelevantEdgeRows, after: &RelevantEdgeRows) {
        assert_eq!(before.len(), 19, "fixture must resolve 19 hub calls");
        assert_eq!(after.len(), 19, "sync must rebuild all 19 hub calls");
        assert_eq!(
            before.keys().collect::<Vec<_>>(),
            after.keys().collect::<Vec<_>>(),
            "sync must preserve the set of relevant call names"
        );
        for (name, (before_id, _)) in before {
            let (after_id, _) = after.get(name).unwrap();
            assert_ne!(
                after_id, before_id,
                "relevant edge {name} must be rebuilt after its target file changes"
            );
        }
    }

    fn assert_irrelevant_rows_are_identical(before: &[(String, i64)], after: &[(String, i64)]) {
        assert_eq!(before.len(), 1_384, "fixture must park 1384 missing calls");
        assert_eq!(
            after.len(),
            before.len(),
            "sync must retain every unrelated unresolved ref"
        );
        for ((before_name, before_id), (after_name, after_id)) in before.iter().zip(after) {
            assert_eq!(
                after_name, before_name,
                "unrelated unresolved refs must retain their deterministic order"
            );
            assert_eq!(
                after_id, before_id,
                "unrelated unresolved row {before_name} must retain row identity"
            );
        }
    }

    #[test]
    fn dependent_ref_narrowing_tail_edit_rebuilds_only_relevant_sites() {
        let (dir, db, hub_source) = dependent_ref_narrowing_fixture("watch-ref-narrow-tail");
        let edges_before = relevant_edge_rows(&db);
        let irrelevant_before = irrelevant_unresolved_rows(&db);

        fs::write(
            dir.path().join("src/hub.ts"),
            format!("{hub_source}// tail-only edit\n"),
        )
        .unwrap();
        sync_changed_paths(dir.path(), &db, ["src/hub.ts"]).unwrap();

        let edges_after = relevant_edge_rows(&db);
        let irrelevant_after = irrelevant_unresolved_rows(&db);
        assert_relevant_edges_were_rebuilt(&edges_before, &edges_after);
        for (name, (_, target_before)) in &edges_before {
            assert_eq!(
                &edges_after.get(name).unwrap().1,
                target_before,
                "tail edit must not change target node identity for {name}"
            );
        }
        assert_irrelevant_rows_are_identical(&irrelevant_before, &irrelevant_after);
    }

    #[test]
    fn dependent_ref_narrowing_head_edit_retargets_shifted_nodes_only() {
        let (dir, db, hub_source) = dependent_ref_narrowing_fixture("watch-ref-narrow-head");
        Store::open(&db)
            .unwrap()
            .connection()
            .execute_batch(
                "CREATE TRIGGER forbid_resolution_queue BEFORE INSERT ON l_unresolved_refs
             WHEN NEW.file_path = 'src/consumer.ts' AND NEW.reference_name NOT LIKE 'missing_%'
             BEGIN SELECT RAISE(ABORT, 'resolved caller was queued on disk'); END;",
            )
            .unwrap();
        let edges_before = relevant_edge_rows(&db);
        let irrelevant_before = irrelevant_unresolved_rows(&db);

        fs::write(
            dir.path().join("src/hub.ts"),
            format!("// head edit shifts every hub node id\n{hub_source}"),
        )
        .unwrap();
        sync_changed_paths(dir.path(), &db, ["src/hub.ts"]).unwrap();

        let edges_after = relevant_edge_rows(&db);
        let irrelevant_after = irrelevant_unresolved_rows(&db);
        assert_relevant_edges_were_rebuilt(&edges_before, &edges_after);

        let store = Store::open(&db).unwrap();
        let new_targets = store
            .nodes_by_file_path("src/hub.ts")
            .unwrap()
            .into_iter()
            .map(|node| (node.name, node.id))
            .collect::<BTreeMap<_, _>>();
        let old_targets = edges_before
            .values()
            .map(|(_, target)| target.clone())
            .collect::<BTreeSet<_>>();
        for (name, (_, target_after)) in &edges_after {
            assert_eq!(
                new_targets.get(name),
                Some(target_after),
                "head edit must retarget {name} to the shifted node id"
            );
            assert!(
                !old_targets.contains(target_after),
                "head edit must not leave {name} pointing at an old target id"
            );
        }
        for old_target in old_targets {
            let count = store
                .connection()
                .query_row(
                    "SELECT COUNT(*) FROM nodes WHERE id = ?1",
                    [old_target],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap();
            assert_eq!(count, 0, "old shifted target nodes must be absent");
        }
        assert_irrelevant_rows_are_identical(&irrelevant_before, &irrelevant_after);
    }

    #[test]
    fn dependent_file_is_re_resolved_when_its_import_target_changes() {
        // Given: a helper module and a consumer that imports it, both indexed.
        let dir = TestDir::new("watch-dependents");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src/helper.ts"),
            "export function help() { return 1; }\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("src/consumer.ts"),
            "import { help } from './helper';\nexport function use() { return help(); }\n",
        )
        .unwrap();
        let db = default_db_path(dir.path()).unwrap();
        sync_changed_paths(dir.path(), &db, ["src/helper.ts", "src/consumer.ts"]).unwrap();

        // When: only the helper changes (adds a symbol) and is re-synced alone,
        // driving the dependent-refresh path for the untouched consumer.
        fs::write(
            dir.path().join("src/helper.ts"),
            "export function help() { return 2; }\nexport function extra() { return 3; }\n",
        )
        .unwrap();
        let outcome = sync_changed_paths(dir.path(), &db, ["src/helper.ts"]).unwrap();

        // Then: the helper is reindexed and the sync completes without error,
        // having walked the dependents/refresh machinery.
        assert_eq!(outcome.files_reindexed, 1);
        assert_eq!(outcome.changed_paths, vec!["src/helper.ts".to_string()]);
    }

    #[test]
    fn framework_sweep_does_not_grow_unresolved_refs_across_heal_cycles() {
        // Given: an indexed Godot project (autoload + signal-handler refs produce
        // framework `unresolved_refs`), with the #1187 marker set so every sync
        // triggers the orphan sweep.
        let dir = TestDir::new("watch-godot-sweep");
        fs::create_dir_all(dir.path().join(".rem-graph")).unwrap();
        fs::write(
            dir.path().join("project.godot"),
            "config_version=5\n\n[application]\n\nconfig/name=\"Sweep Fixture\"\n\n[autoload]\n\nGameFlow=\"*res://game_flow.gd\"\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("game_flow.gd"),
            "extends Node\n\nfunc return_to_map() -> void:\n\tpass\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("stage_manager.gd"),
            "extends Node\n\nfunc _ready() -> void:\n\tvar button := Button.new()\n\tbutton.pressed.connect(_on_pressed.bind(button))\n\nfunc _goto_map() -> void:\n\tGameFlow.return_to_map()\n\nfunc _on_pressed(source) -> void:\n\tpass\n",
        )
        .unwrap();
        let db = default_db_path(dir.path()).unwrap();
        sync_project_once(dir.path()).unwrap();

        let baseline = {
            let store = Store::open(&db).unwrap();
            store.set_resolution_incomplete().unwrap();
            store.unresolved_refs_count().unwrap()
        };

        // When: two bare no-change syncs run the sweep back-to-back.
        sync_project_once(dir.path()).unwrap();
        let after_first = Store::open(&db).unwrap().unresolved_refs_count().unwrap();
        sync_project_once(dir.path()).unwrap();
        let after_second = Store::open(&db).unwrap().unresolved_refs_count().unwrap();

        // Then: the row count never grows — the sweep re-resolves the existing
        // framework refs instead of re-injecting duplicate ones.
        assert_eq!(
            after_first, baseline,
            "first sweep must not grow unresolved_refs (no duplicate framework rows)"
        );
        assert_eq!(
            after_second, baseline,
            "repeated sweeps must stay idempotent (no accumulation across heal cycles)"
        );
    }

    #[test]
    fn sync_project_once_scans_and_removes_absent_tracked_files() {
        // Given: a project with two source files indexed via a full scan.
        let dir = TestDir::new("watch-once");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::create_dir_all(dir.path().join(".rem-graph")).unwrap();
        fs::write(
            dir.path().join("src/a.ts"),
            "export function a() { return 1; }\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("src/b.ts"),
            "export function b() { return 2; }\n",
        )
        .unwrap();
        let first = sync_project_once(dir.path()).unwrap();
        assert!(
            first.files_reindexed >= 2,
            "both files indexed on first scan"
        );

        // When: one file is deleted and a full cold sync runs again — the
        // deletion is discovered by diffing tracked files against the scan set.
        fs::remove_file(dir.path().join("src/b.ts")).unwrap();
        let second = sync_project_once(dir.path()).unwrap();

        // Then: the absent tracked file is removed and the surviving file is
        // skipped as unchanged.
        assert_eq!(second.files_removed, 1);
        assert!(second.changed_paths.contains(&"src/b.ts".to_string()));
    }

    #[test]
    fn sync_project_once_with_progress_reports_monotonic_progress() {
        // Given: a project with a couple of source files.
        let dir = TestDir::new("watch-progress");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::create_dir_all(dir.path().join(".rem-graph")).unwrap();
        fs::write(
            dir.path().join("src/a.ts"),
            "export function a() { return 1; }\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("src/b.ts"),
            "export function b() { return 2; }\n",
        )
        .unwrap();

        // When: a progress-reporting sync runs, recording each (done, total).
        let updates = std::cell::RefCell::new(Vec::new());
        sync_project_once_with_progress(dir.path(), |done, total| {
            updates.borrow_mut().push((done, total));
        })
        .unwrap();

        // Then: progress is non-empty, done never exceeds total, and the final
        // done equals total (every candidate was reported).
        let updates = updates.into_inner();
        assert!(!updates.is_empty(), "progress callback must fire");
        let total = updates[0].1;
        assert!(updates.iter().all(|(done, t)| *done <= *t && *t == total));
        assert_eq!(updates.last().unwrap().0, total);
    }

    #[test]
    fn node_names_in_file_returns_stored_symbol_names() {
        // Given: an indexed source file with a named export.
        let dir = TestDir::new("watch-node-names");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src/app.ts"),
            "export function answer() { return 42; }\n",
        )
        .unwrap();
        let db = default_db_path(dir.path()).unwrap();
        sync_changed_paths(dir.path(), &db, ["src/app.ts"]).unwrap();

        // When: the stored node names for that file are queried.
        let store = Store::open(&db).unwrap();
        let names = node_names_in_file(&store, "src/app.ts").unwrap();

        // Then: the exported symbol name is present.
        assert!(
            names.contains("answer"),
            "stored node names should include the exported symbol, got {names:?}"
        );
    }

    #[test]
    fn candidate_changes_ignore_a_move_and_catch_everything_else() {
        use rem_graph_core::types::{Language, NodeKind};

        // Given: one `add` function, described by its id, line and export flag.
        let node = |id: &str, line: i64, exported: bool| Node {
            id: id.to_string(),
            kind: NodeKind::Function,
            name: "add".to_string(),
            qualified_name: "add".to_string(),
            file_path: "src/math.ts".to_string(),
            language: Language::TypeScript,
            start_line: line,
            end_line: line + 2,
            start_column: 0,
            end_column: 1,
            docstring: None,
            signature: None,
            visibility: None,
            is_exported: exported,
            is_async: false,
            is_static: false,
            is_abstract: false,
            decorators: Vec::new(),
            type_parameters: Vec::new(),
            return_type: None,
            updated_at: line,
        };
        let changed = |before: &[Node], after: &[Node]| {
            let mut names = ChangedNames::default();
            names.note_candidates(before, after);
            assert!(names.candidates.is_subset(&names.any));
            names.candidates
        };

        // Then: a move (new id, lines and timestamp, nothing else) is no candidate change.
        assert!(
            changed(
                &[node("function:a", 1, true)],
                &[node("function:b", 9, true)]
            )
            .is_empty()
        );
        // And: an `export` added on the same line keeps the id and still counts.
        assert!(
            changed(
                &[node("function:a", 1, false)],
                &[node("function:a", 1, true)]
            )
            .contains("add")
        );
        // And: a node arriving counts, and so does one of two identical nodes leaving.
        assert!(changed(&[], &[node("function:a", 1, true)]).contains("add"));
        assert!(
            changed(
                &[node("function:a", 1, true), node("function:b", 9, true)],
                &[node("function:a", 1, true)],
            )
            .contains("add")
        );
    }

    #[test]
    fn interrupted_index_heals_on_bare_sync_and_clears_marker() {
        use rem_graph_core::types::{EdgeKind, Language, UnresolvedRef};

        // Given: an index whose full-resolution pass was interrupted — a
        // genuinely-resolvable ref is parked in unresolved_refs with no edge, and
        // the #1187 incomplete-resolution marker is set (the crash signature).
        let dir = TestDir::new("watch-heal-orphan");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src/math.ts"),
            "export function add(a: number, b: number): number { return a + b; }\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("src/app.ts"),
            "import { add } from './math';\nexport function run(): number { return add(1, 2); }\n",
        )
        .unwrap();
        let db = default_db_path(dir.path()).unwrap();

        // Index both files so nodes exist, then simulate the interruption by
        // deleting the resolved Calls edge, re-parking its unresolved ref, and
        // setting the marker.
        sync_changed_paths(dir.path(), &db, ["src/math.ts", "src/app.ts"]).unwrap();
        let caller_id = {
            let store = Store::open(&db).unwrap();
            store
                .nodes_by_file_path("src/app.ts")
                .unwrap()
                .into_iter()
                .find(|n| n.name == "run")
                .expect("run node")
                .id
        };
        {
            let mut store = Store::open(&db).unwrap();
            store.delete_resolved_edges_from_file("src/app.ts").unwrap();
            store
                .insert_unresolved_refs(&[UnresolvedRef {
                    id: None,
                    from_node_id: caller_id.clone(),
                    reference_name: "add".to_string(),
                    reference_kind: EdgeKind::Calls,
                    line: 2,
                    col: 0,
                    candidates: None,
                    file_path: "src/app.ts".to_string(),
                    language: Language::TypeScript,
                    is_function_ref: false,
                    reference_subkind: None,
                }])
                .unwrap();
            store.set_resolution_incomplete().unwrap();
        }

        // When: a bare no-change sync runs (no path is dirty on disk).
        let outcome = sync_changed_paths(dir.path(), &db, Vec::<String>::new()).unwrap();
        assert_eq!(outcome.files_reindexed, 0, "no file changed");
        // The sweep's work is reported, so a recovering sync is not a no-op
        // (upstream #1360).
        assert_eq!(
            (
                outcome.pending_refs_processed,
                outcome.pending_refs_resolved,
                outcome.pending_refs_unresolved
            ),
            (1, 1, 0)
        );

        // Then: the orphaned ref is swept into a Calls edge and the marker clears.
        let store = Store::open(&db).unwrap();
        assert!(
            !store.is_resolution_incomplete().unwrap(),
            "sweep must clear the #1187 marker"
        );
        let edges = store
            .edges_by_source_kind(&caller_id, Some(EdgeKind::Calls))
            .unwrap();
        assert!(
            !edges.is_empty(),
            "the orphaned add() call edge must be recovered by the sweep"
        );
    }

    #[test]
    fn healthy_sync_leaves_marker_absent_and_unresolvable_rows_parked() {
        // Given: a healthy index (no marker) with a legitimately-unresolvable ref
        // to an external symbol — Rust retains such rows as #1240 retry state.
        let dir = TestDir::new("watch-healthy-noheal");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src/app.ts"),
            "export function run(): void { externalMissing(); }\n",
        )
        .unwrap();
        let db = default_db_path(dir.path()).unwrap();
        sync_changed_paths(dir.path(), &db, ["src/app.ts"]).unwrap();

        // When: a bare no-change sync runs.
        let before = {
            let store = Store::open(&db).unwrap();
            (
                store.is_resolution_incomplete().unwrap(),
                store.unresolved_refs_count().unwrap(),
            )
        };
        let outcome = sync_changed_paths(dir.path(), &db, Vec::<String>::new()).unwrap();

        // Then: no marker was set, nothing was swept, and the retained
        // unresolvable rows are untouched (#1240 retry state preserved).
        assert_eq!(outcome.files_reindexed, 0);
        assert_eq!(outcome.pending_refs_processed, 0, "no sweep ran");
        assert!(!before.0, "a healthy index must not carry the marker");
        let store = Store::open(&db).unwrap();
        assert!(!store.is_resolution_incomplete().unwrap());
        assert_eq!(
            store.unresolved_refs_count().unwrap(),
            before.1,
            "unresolvable retry rows must survive a healthy sync"
        );
    }

    /// Write this project's CURRENT-ROOT `config.toml` — the only config a sync
    /// consults.
    fn write_project_config(project_root: &Path, contents: &str) {
        let paths = index_paths(project_root).expect("resolve project paths");
        fs::create_dir_all(paths.current_root()).unwrap();
        fs::write(paths.config_toml(), contents).unwrap();
    }

    #[test]
    fn sync_project_once_indexes_gitignored_dir_named_in_include() {
        // #1063: a gitignored first-party dir named in `[indexing] include` is
        // indexed on a full `rem-graph sync`. The config is THIS project's own
        // current-root `config.toml`, loaded per operation, so the assertion is
        // unconditional — no process-global singleton can hold another project's
        // settings.
        let dir = TestDir::new("watch-once-include");
        fs::write(dir.path().join(".gitignore"), "Tools/\n").unwrap();
        write_project_config(
            dir.path(),
            "[app]\nname = \"p\"\n\n[indexing]\ninclude = [\"Tools/\"]\n",
        );
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::create_dir_all(dir.path().join("Tools")).unwrap();
        fs::write(
            dir.path().join("src/app.ts"),
            "export function a() { return 1; }\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("Tools/helper.ts"),
            "export function help() { return 2; }\n",
        )
        .unwrap();

        let outcome = sync_project_once(dir.path()).unwrap();
        assert!(
            outcome
                .changed_paths
                .contains(&"Tools/helper.ts".to_string())
        );
        let store = Store::open(&default_db_path(dir.path()).unwrap()).unwrap();
        assert!(
            store.file_by_path("Tools/helper.ts").unwrap().is_some(),
            "gitignored Tools/ named in include must be indexed on sync"
        );
    }

    /// Two projects synced by ONE process use their OWN current-root configs:
    /// only the project whose config names `Tools/` indexes its gitignored dir.
    #[test]
    fn two_projects_in_one_process_use_their_own_configs() {
        let alpha = TestDir::new("watch-scope-alpha");
        let beta = TestDir::new("watch-scope-beta");
        for project in [alpha.path(), beta.path()] {
            fs::write(project.join(".gitignore"), "Tools/\n").unwrap();
            fs::create_dir_all(project.join("Tools")).unwrap();
            fs::write(
                project.join("Tools/helper.ts"),
                "export function help() { return 2; }\n",
            )
            .unwrap();
        }
        write_project_config(
            alpha.path(),
            "[app]\nname = \"alpha\"\n\n[indexing]\ninclude = [\"Tools/\"]\n",
        );
        write_project_config(beta.path(), "[app]\nname = \"beta\"\n");

        let alpha_outcome = sync_project_once(alpha.path()).unwrap();
        let beta_outcome = sync_project_once(beta.path()).unwrap();
        assert!(
            alpha_outcome
                .changed_paths
                .contains(&"Tools/helper.ts".to_string()),
            "alpha's own include must apply: {alpha_outcome:?}"
        );
        assert!(
            !beta_outcome
                .changed_paths
                .contains(&"Tools/helper.ts".to_string()),
            "beta must not inherit alpha's include: {beta_outcome:?}"
        );
    }

    /// A project-declared custom extension is indexed by a sync AND handled by
    /// the incremental path, proving the current-root `rem-graph.json` overrides
    /// reach both scan and watcher gating.
    #[test]
    fn project_extension_overrides_reach_scan_and_incremental_sync() {
        let dir = TestDir::new("watch-ext-override");
        let paths = index_paths(dir.path()).expect("resolve project paths");
        fs::create_dir_all(paths.current_root()).unwrap();
        fs::write(
            paths.extension_config(),
            "{\"extensions\":{\".myext\":\"lua\"}}",
        )
        .unwrap();
        fs::write(dir.path().join("plugin.myext"), "local x = 1\n").unwrap();

        let full = sync_project_once(dir.path()).unwrap();
        assert!(
            full.changed_paths.contains(&"plugin.myext".to_string()),
            "a project-declared extension must be indexed: {full:?}"
        );

        fs::write(dir.path().join("plugin.myext"), "local x = 2\n").unwrap();
        let incremental = sync_changed_paths(
            dir.path(),
            default_db_path(dir.path()).unwrap(),
            ["plugin.myext"],
        )
        .unwrap();
        assert_eq!(
            incremental.files_reindexed, 1,
            "the incremental path must handle it too: {incremental:?}"
        );
    }

    #[test]
    fn sync_changed_paths_reloads_include_for_gitignored_file() {
        // #1063 plus hot reload: each incremental sync reloads the project's
        // current config, so adding an include rule makes a previously ignored
        // gitignored file eligible without restarting the watcher.
        let dir = TestDir::new("watch-incr-include");
        fs::write(dir.path().join(".gitignore"), "Tools/\n").unwrap();
        fs::create_dir_all(dir.path().join("Tools")).unwrap();
        fs::write(
            dir.path().join("Tools/helper.ts"),
            "export function help() { return 1; }\n",
        )
        .unwrap();
        let db = default_db_path(dir.path()).unwrap();

        // Without include: the gitignored file is ignored by the policy gate.
        let plain = sync_changed_paths(dir.path(), &db, ["Tools/helper.ts"]).unwrap();
        assert_eq!(plain.files_reindexed, 0);
        assert!(plain.files_ignored >= 1);

        write_project_config(
            dir.path(),
            "[app]\nname = \"p\"\n\n[indexing]\ninclude = [\"Tools/\"]\n",
        );
        // With the newly loaded include: the same file is handled and reindexed.
        let included = sync_changed_paths(dir.path(), &db, ["Tools/helper.ts"]).unwrap();
        assert_eq!(included.files_reindexed, 1);
        assert!(
            included
                .changed_paths
                .contains(&"Tools/helper.ts".to_string())
        );
    }

    #[test]
    fn incremental_sync_removes_newly_excluded_file_and_can_readmit_it() {
        let dir = TestDir::new("watch-incr-scope-reload");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src/app.ts"),
            "export function before() { return 1; }\n",
        )
        .unwrap();
        let db = default_db_path(dir.path()).unwrap();

        let initial = sync_changed_paths(dir.path(), &db, ["src/app.ts"]).unwrap();
        assert_eq!(initial.files_reindexed, 1);

        write_project_config(
            dir.path(),
            "[app]\nname = \"p\"\n\n[indexing]\nexclude = [\"src/app.ts\"]\n",
        );
        let excluded = sync_changed_paths(dir.path(), &db, ["src/app.ts"]).unwrap();
        assert_eq!(excluded.files_removed, 1);
        assert!(
            Store::open(&db)
                .unwrap()
                .file_by_path("src/app.ts")
                .unwrap()
                .is_none(),
            "a queued event must not re-admit a file excluded by the current scope"
        );

        write_project_config(dir.path(), "[app]\nname = \"p\"\n");
        let readmitted = sync_changed_paths(dir.path(), &db, ["src/app.ts"]).unwrap();
        assert_eq!(readmitted.files_reindexed, 1);
        assert!(
            Store::open(&db)
                .unwrap()
                .file_by_path("src/app.ts")
                .unwrap()
                .is_some(),
            "removing the exclusion must make the same on-disk file indexable again"
        );
    }

    /// Rewrite the authoritative state slot's built version so the namespace
    /// classifies `Outdated` while its database stays byte-identical.
    fn stage_outdated(dir: &TestDir) -> u64 {
        let paths = index_paths(dir.path()).unwrap();
        let built = rem_graph_store::CURRENT_EXTRACTION_VERSION - 1;
        let identity = paths.project_identity();
        let checksum = rem_graph_store::checksum_hex(
            77,
            rem_graph_store::CURRENT_STORAGE_PROTOCOL,
            built,
            "current",
            identity,
        );
        let body = format!(
            "{{\"sequence\":77,\"storageProtocol\":{},\"extractionVersion\":{built},\
             \"phase\":\"current\",\"projectIdentity\":\"{identity}\",\"checksum\":\"{checksum}\"}}\n",
            rem_graph_store::CURRENT_STORAGE_PROTOCOL,
        );
        let [slot0, slot1] = paths.state_slots();
        fs::write(&slot0, body).unwrap();
        let _ = fs::remove_file(&slot1);
        assert_eq!(
            Store::extraction_status(&paths),
            rem_graph_store::ExtractionStatus::Outdated { built }
        );
        built
    }

    #[test]
    fn incremental_sync_writes_the_generated_flag_both_ways() {
        // Given: an indexed hand-written Go file whose row reads 0.
        let dir = TestDir::new("watch-generated-incremental");
        let target = dir.path().join("payroll.go");
        fs::write(
            &target,
            "package payroll\n\nfunc ComputePay() int64 { return 1 }\n",
        )
        .unwrap();
        let db = default_db_path(dir.path()).unwrap();
        sync_changed_paths(dir.path(), &db, ["payroll.go"]).unwrap();
        assert!(!read_generated(dir.path(), "payroll.go"));

        // When: an edit ADDS a generation banner and the incremental sync runs.
        fs::write(
            &target,
            "// Code generated by fkit-crud. DO NOT EDIT.\n\npackage payroll\n\nfunc ComputePay() int64 { return 1 }\n",
        )
        .unwrap();
        sync_changed_paths(dir.path(), &db, ["payroll.go"]).unwrap();

        // Then: the stored verdict flips 0 -> 1 through the real sync path.
        assert!(
            read_generated(dir.path(), "payroll.go"),
            "adding a banner must flip the stored flag to 1"
        );

        // And removing the banner flips it BACK, which re-tests the
        // `DO UPDATE SET` half through sync rather than through the store test.
        fs::write(
            &target,
            "package payroll\n\nfunc ComputePay() int64 { return 2 }\n",
        )
        .unwrap();
        sync_changed_paths(dir.path(), &db, ["payroll.go"]).unwrap();
        assert!(
            !read_generated(dir.path(), "payroll.go"),
            "removing the banner must flip the stored flag back to 0"
        );
    }

    #[test]
    fn outdated_rebuild_writes_the_generated_flag() {
        // Given: a banner-marked file and a hand-written sibling, indexed and then
        // marked Outdated so the next sync escalates into `migrate_project`.
        let dir = TestDir::new("watch-generated-migrate");
        fs::write(
            dir.path().join("payroll.go"),
            "// Code generated by fkit-crud. DO NOT EDIT.\n\npackage payroll\n\nfunc ComputePay() int64 { return 1 }\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("payroll_usecase.go"),
            "package payroll\n\nfunc ComputeNet() int64 { return 2 }\n",
        )
        .unwrap();
        sync_project_once(dir.path()).unwrap();
        stage_outdated(&dir);

        // When: the cold full sync runs, which is the path an existing index
        // actually takes when it upgrades (migrate.rs, NOT main.rs).
        sync_project_once(dir.path()).unwrap();

        // Then: the rebuild wrote the real verdict, not a hardcoded false. This is
        // the assertion that fails if write path 3 is left filling `false`.
        assert!(
            read_generated(dir.path(), "payroll.go"),
            "the Outdated rebuild must write generated = 1 for a banner-marked file"
        );
        assert!(
            !read_generated(dir.path(), "payroll_usecase.go"),
            "the Outdated rebuild must leave a hand-written file at 0"
        );
    }

    fn read_generated(project_root: &Path, relative: &str) -> bool {
        let paths = index_paths(project_root).unwrap();
        let store =
            Store::open_for_read(&paths, Instant::now() + Duration::from_secs(10), || false)
                .unwrap();
        store
            .file_by_path(relative)
            .unwrap()
            .unwrap_or_else(|| panic!("{relative} must have a file row"))
            .generated
    }

    #[test]
    fn watcher_sync_on_outdated_namespace_migrates_every_file_without_skips() {
        // Given: an indexed project whose namespace is then marked as built by an
        // OLDER extraction version, with every source byte unchanged.
        let dir = TestDir::new("watch-outdated-migrate");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src/alpha.ts"),
            "export function alpha() { return 1; }\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("src/beta.ts"),
            "export function beta() { return 2; }\n",
        )
        .unwrap();
        let db = default_db_path(dir.path()).unwrap();
        let first = sync_changed_paths(dir.path(), &db, ["src/alpha.ts", "src/beta.ts"]).unwrap();
        assert_eq!(first.files_reindexed, 2);
        stage_outdated(&dir);

        // When: the watcher's incremental entry point runs for ONE changed path.
        let outcome = sync_changed_paths(dir.path(), &db, ["src/alpha.ts"]).unwrap();

        // Then: it escalated to a full migration — every candidate was processed,
        // nothing was skipped as unchanged, changed_paths is the sorted full set,
        // and the namespace is a readable Current again.
        assert_eq!(outcome.files_skipped_unchanged, 0);
        assert_eq!(outcome.files_reindexed, 2);
        assert_eq!(
            outcome.changed_paths,
            vec!["src/alpha.ts".to_string(), "src/beta.ts".to_string()]
        );
        let paths = index_paths(dir.path()).unwrap();
        assert_eq!(
            Store::extraction_status(&paths),
            rem_graph_store::ExtractionStatus::Current
        );
        let store =
            Store::open_for_read(&paths, Instant::now() + Duration::from_secs(10), || false)
                .unwrap();
        assert!(store.file_by_path("src/beta.ts").unwrap().is_some());
    }

    #[test]
    fn full_sync_on_outdated_namespace_migrates_and_drops_absent_files() {
        // Given: two indexed files, one of which is then deleted, over a
        // namespace marked Outdated.
        let dir = TestDir::new("watch-outdated-full");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src/alpha.ts"),
            "export function alpha() { return 1; }\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("src/beta.ts"),
            "export function beta() { return 2; }\n",
        )
        .unwrap();
        sync_project_once(dir.path()).unwrap();
        fs::remove_file(dir.path().join("src/beta.ts")).unwrap();
        stage_outdated(&dir);

        // When: the cold full sync runs.
        let outcome = sync_project_once(dir.path()).unwrap();

        // Then: migration re-extracted the surviving file with no skips and the
        // absent file is gone from the fresh database.
        assert_eq!(outcome.files_skipped_unchanged, 0);
        assert_eq!(outcome.changed_paths, vec!["src/alpha.ts".to_string()]);
        let paths = index_paths(dir.path()).unwrap();
        let store =
            Store::open_for_read(&paths, Instant::now() + Duration::from_secs(10), || false)
                .unwrap();
        assert!(store.file_by_path("src/beta.ts").unwrap().is_none());
    }

    #[test]
    fn incremental_sync_rejects_a_database_outside_the_resolved_namespace() {
        // Given: an initialized project and a database path that is NOT its
        // resolved database.
        let dir = TestDir::new("watch-foreign-db");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src/app.ts"),
            "export function app() { return 1; }\n",
        )
        .unwrap();
        let foreign = dir.path().join("elsewhere.db");

        // When/Then: the sync refuses rather than mutating an unclassified file.
        let error = sync_changed_paths(dir.path(), &foreign, ["src/app.ts"]).unwrap_err();
        assert!(
            error.to_string().contains("is not the resolved database"),
            "unexpected error: {error}"
        );
        assert!(
            !foreign.exists(),
            "a refused sync must not create the foreign database"
        );
    }

    #[test]
    fn deleting_an_imported_module_refreshes_its_dependents() {
        // Given: a helper module and a consumer that resolves an import to it,
        // both indexed so a resolved cross-file edge exists.
        let dir = TestDir::new("watch-delete-dependents");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(
            dir.path().join("src/helper.ts"),
            "export function help() { return 1; }\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("src/consumer.ts"),
            "import { help } from './helper';\nexport function use() { return help(); }\n",
        )
        .unwrap();
        let db = default_db_path(dir.path()).unwrap();
        sync_changed_paths(dir.path(), &db, ["src/helper.ts", "src/consumer.ts"]).unwrap();

        // When: the helper is deleted and re-synced, driving the delete branch
        // which gathers dependents and refreshes the surviving consumer's refs.
        fs::remove_file(dir.path().join("src/helper.ts")).unwrap();
        let outcome = sync_changed_paths(dir.path(), &db, ["src/helper.ts"]).unwrap();

        // Then: the helper is removed and the sync completes, having walked the
        // dependent-refresh machinery for the untouched consumer.
        assert_eq!(outcome.files_removed, 1);
        assert!(outcome.changed_paths.contains(&"src/helper.ts".to_string()));
        let store = Store::open(&db).unwrap();
        assert!(
            store.file_by_path("src/consumer.ts").unwrap().is_some(),
            "the consumer must survive the helper's deletion"
        );
    }

    #[test]
    fn sync_project_once_with_options_reports_wait_timeout_and_honors_cancellation() {
        let dir = TestDir::new("watch-sync-options-wait");
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(dir.path().join("src/a.ts"), "export const a = 1;\n").unwrap();
        sync_project_once(dir.path()).expect("initial sync");

        let paths = index_paths(dir.path()).unwrap();
        let sync_lock_file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(paths.sync_lock())
            .expect("open sync.lock");
        sync_lock_file.try_lock().expect("hold sync.lock");

        // 1. Custom wait_timeout triggers on_wait once and reports sync.lock (not permanent index lock).
        let mut wait_calls = 0usize;
        let err = sync_project_once_with_options(
            dir.path(),
            SyncRunOptions {
                wait_timeout: Duration::from_millis(80),
                ..Default::default()
            },
            || wait_calls += 1,
            |_, _| {},
        )
        .expect_err("contended sync.lock must time out");
        assert_eq!(wait_calls, 1, "on_wait should fire once on contention");
        let msg = format!("{err:#}");
        assert!(msg.contains("sync.lock"), "{msg}");
        assert!(
            !msg.contains("permanent index lock"),
            "sync.lock timeout must not claim permanent index lock: {msg}"
        );
        assert!(crate::is_lock_contention(&err), "{msg}");

        // 2. Cooperative cancellation interrupts a long wait_timeout promptly.
        let cancel = SyncCancellation::new();
        let cancel_bg = cancel.clone();
        let releaser = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            cancel_bg.cancel();
        });
        let started = Instant::now();
        let cancel_err = sync_project_once_with_options(
            dir.path(),
            SyncRunOptions {
                wait_timeout: Duration::from_secs(30),
                cancel: Some(&cancel),
                ..Default::default()
            },
            || {},
            |_, _| {},
        )
        .expect_err("cancelled wait must exit promptly");
        releaser.join().unwrap();
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "cancellation must not wait for 30s timeout"
        );
        let cancel_msg = format!("{cancel_err:#}");
        assert!(cancel_msg.contains("sync.lock"), "{cancel_msg}");
        assert!(!cancel_msg.contains("permanent index lock"), "{cancel_msg}");

        let _ = sync_lock_file.unlock();
    }

    #[test]
    fn pending_with_reader_two_pointer_merge_matches_point_lookups() {
        let dir = TestDir::new("watch-pending-two-pointer-merge");
        let root = dir.path();
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(root)
                .env("GIT_AUTHOR_NAME", "t")
                .env("GIT_AUTHOR_EMAIL", "t@example.com")
                .env("GIT_COMMITTER_NAME", "t")
                .env("GIT_COMMITTER_EMAIL", "t@example.com")
                .output()
                .ok()
                .is_some_and(|out| out.status.success())
        };
        if !git(&["init", "-q"]) {
            return;
        }
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/a.ts"), "export const a = 1;\n").unwrap();
        fs::write(root.join("src/b.ts"), "export const b = 1;\n").unwrap();
        fs::write(root.join("src/c.ts"), "export const c = 1;\n").unwrap();
        assert!(git(&["add", "."]) && git(&["commit", "-q", "-m", "init"]));
        sync_project_once(root).unwrap();

        fs::write(root.join("src/a.ts"), "export const a = 2;\n").unwrap();
        fs::write(root.join("src/d.ts"), "export const d = 1;\n").unwrap();
        fs::remove_file(root.join("src/b.ts")).unwrap();

        let paths = index_paths(root).unwrap();
        let open =
            || Store::open_for_read(&paths, Instant::now() + Duration::from_secs(5), || false).ok();
        let point_result = pending_project_changes_detailed_with_reader_limit(root, open, 512)
            .unwrap()
            .expect("point lookup result");
        let merge_result = pending_project_changes_detailed_with_reader_limit(root, open, 1)
            .unwrap()
            .expect("two-pointer merge result");
        assert_eq!(merge_result, point_result);
        assert_eq!(merge_result.0.added, vec!["src/d.ts".to_string()]);
        assert_eq!(merge_result.0.modified, vec!["src/a.ts".to_string()]);
        assert_eq!(merge_result.0.removed, vec!["src/b.ts".to_string()]);
    }
}
