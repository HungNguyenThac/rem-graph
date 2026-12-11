//! Coalesced 2-slot sync coordinator backed by the daemon's shared `SyncTurns`
//! FIFO queue (`rem_graph_watch::SyncCancellation`).
//!
//! # Freshness invariant
//!
//! A caller arriving at `t_arrive` NEVER joins an already-running sync that
//! began scanning disk at `t_start < t_arrive`, because doing so could miss
//! edits written between `t_start` and `t_arrive`. Instead, each canonical
//! worktree holds at most two O(1) slots:
//!
//! 1. `running`: the batch currently holding a `SyncTurns` turn and scanning or
//!    writing the index.
//! 2. `pending`: at most one coalesced next batch (`reanchor |= req.reanchor`,
//!    bounded to [`MAX_SYNC_WAITERS`] live subscribers).
//!
//! Promotion from `pending` to `running` happens ONLY AFTER the worktree's
//! single worker acquires its FIFO turn on `SyncTurns` and strictly BEFORE disk
//! scanning begins. Consequently:
//! - Callers arriving while a worktree waits behind another worktree on
//!   `SyncTurns` coalesce into the single `pending` batch (zero wasted runs).
//! - Callers arriving while `running` is already scanning coalesce into the
//!   next `pending` batch (strict freshness, zero missed edits).
//! - After `running` completes, the worker releases its `SyncTurns` turn before
//!   re-entering for `pending`, preserving fair round-robin service across
//!   worktrees.
//!
//! # Lock ordering
//!
//! `SyncCoordinator.state` and `SyncCancellation`'s internal `SyncTurns` mutex
//! are strictly disjoint: `state` is NEVER held while calling `acquire_turn`,
//! dropping a `SyncTurnGuard`, or executing sync I/O. Lock-order cycles are
//! therefore impossible by construction.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Result;
use rem_graph_watch::{SyncCancellation, SyncOutcome, SyncTurnGuard, sync_project_with_turn};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

/// Hard upper bound on concurrent live waiters coalesced into a single
/// worktree's `pending` batch (`CONSTRAINTS.md` bounded queue).
pub const MAX_SYNC_WAITERS: usize = 64;

/// Minimum interval between progress broadcasts for large repos so a 200k-file
/// sync does not saturate sockets with per-file JSON lines. Small repos
/// (`total <= PROGRESS_UNTHROTTLED_LIMIT`), the first tick (`done == 0`), and
/// completion (`done >= total`) are always published immediately.
const PROGRESS_MIN_INTERVAL: Duration = Duration::from_millis(50);
const PROGRESS_UNTHROTTLED_LIMIT: usize = 64;

/// Structured error code for daemon-coordinated sync failures and refusals.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SyncErrorCode {
    WrongRegion,
    NotServed,
    InvalidRequest,
    QueueFull,
    Cancelled,
    Paused,
    Failed,
}

/// Terminal error payload broadcast to all waiters of a failed or cancelled batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncErrorInfo {
    pub code: SyncErrorCode,
    pub message: String,
}

impl SyncErrorInfo {
    #[must_use]
    pub fn cancelled() -> Self {
        Self {
            code: SyncErrorCode::Cancelled,
            message: "daemon sync cancelled by shutdown".to_string(),
        }
    }

    #[must_use]
    pub fn failed(message: impl Into<String>) -> Self {
        Self {
            code: SyncErrorCode::Failed,
            message: message.into(),
        }
    }

    #[must_use]
    pub fn from_anyhow(err: &anyhow::Error, cancel: &SyncCancellation) -> Self {
        if cancel.is_cancelled() {
            Self {
                code: SyncErrorCode::Cancelled,
                message: format!("{err:#}"),
            }
        } else if rem_graph_watch::is_sync_paused(err) {
            Self {
                code: SyncErrorCode::Paused,
                message: format!("{err:#}"),
            }
        } else {
            Self {
                code: SyncErrorCode::Failed,
                message: format!("{err:#}"),
            }
        }
    }
}

/// Latest state of one coalesced sync batch, broadcast via `watch` in O(1)
/// memory regardless of how many progress ticks or waiters exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncBatchState {
    Queued { position: usize },
    Running { done: usize, total: usize },
    Done(Arc<SyncOutcome>),
    Failed(SyncErrorInfo),
}

/// Immediate refusal when a caller cannot be admitted to the coordinator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncSubmitError {
    Cancelled,
    QueueFull { limit: usize },
}

impl std::fmt::Display for SyncSubmitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelled => write!(f, "daemon is shutting down; sync request cancelled"),
            Self::QueueFull { limit } => {
                write!(f, "daemon sync queue reached its {limit}-waiter limit")
            }
        }
    }
}

impl std::error::Error for SyncSubmitError {}

/// A caller's subscription to a coalesced sync batch. Dropping it immediately
/// decrements the batch's live waiter count in O(1).
#[derive(Debug)]
pub struct SyncSubscription {
    rx: watch::Receiver<SyncBatchState>,
}

impl SyncSubscription {
    /// Current state snapshot, marking it seen so the next [`Self::changed`]
    /// awaits a newer transition.
    pub fn current(&mut self) -> SyncBatchState {
        self.rx.borrow_and_update().clone()
    }

    /// Wait for the next state transition; returns `None` only if the batch
    /// sender was dropped unexpectedly.
    pub async fn changed(&mut self) -> Option<SyncBatchState> {
        self.rx.changed().await.ok()?;
        Some(self.rx.borrow_and_update().clone())
    }

    /// Wait until this batch reaches a terminal outcome (`Done` or `Failed`).
    #[cfg(test)]
    pub async fn wait_outcome(mut self) -> Result<Arc<SyncOutcome>, SyncErrorInfo> {
        let mut state = self.current();
        loop {
            match state {
                SyncBatchState::Done(outcome) => return Ok(outcome),
                SyncBatchState::Failed(err) => return Err(err),
                SyncBatchState::Queued { .. } | SyncBatchState::Running { .. } => {
                    match self.changed().await {
                        Some(next) => state = next,
                        None => {
                            return Err(SyncErrorInfo::failed(
                                "sync coordinator channel closed before completion",
                            ));
                        }
                    }
                }
            }
        }
    }
}

/// Strategy hook for executing one sync under a held [`SyncTurnGuard`].
/// Production uses [`sync_project_with_turn`]; tests inject deterministic
/// barriers and progress emitters.
type SyncRunner = Arc<
    dyn Fn(
            &Path,
            &SyncCancellation,
            &SyncTurnGuard<'_>,
            bool,
            &dyn Fn(usize, usize),
        ) -> Result<SyncOutcome>
        + Send
        + Sync,
>;

struct PendingBatch {
    reanchor: bool,
    tx: watch::Sender<SyncBatchState>,
}

struct WorktreeSlot {
    running: Option<watch::Sender<SyncBatchState>>,
    pending: Option<PendingBatch>,
    worker_active: bool,
}

/// Daemon-wide coalesced sync coordinator.
///
/// Steady-state memory is O(active syncing worktrees): idle worktrees are
/// removed from `state` as soon as their worker finishes.
pub(crate) struct SyncCoordinator {
    lease_loops: SyncCancellation,
    state: Mutex<HashMap<PathBuf, WorktreeSlot>>,
    max_waiters: usize,
    runner: SyncRunner,
}

impl SyncCoordinator {
    pub(crate) fn new(lease_loops: SyncCancellation) -> Arc<Self> {
        let runner: SyncRunner = Arc::new(|worktree, cancel, turn, reanchor, on_progress| {
            sync_project_with_turn(worktree, cancel, turn, reanchor, |done, total| {
                on_progress(done, total);
            })
        });
        Self::with_runner(lease_loops, MAX_SYNC_WAITERS, runner)
    }

    pub(crate) fn with_runner(
        lease_loops: SyncCancellation,
        max_waiters: usize,
        runner: SyncRunner,
    ) -> Arc<Self> {
        Arc::new(Self {
            lease_loops,
            state: Mutex::new(HashMap::new()),
            max_waiters: max_waiters.max(1),
            runner,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<PathBuf, WorktreeSlot>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Submit a sync request for `worktree`.
    ///
    /// Never joins an already-running batch; always attaches to the worktree's
    /// single coalesced `pending` slot and ensures one worker is active for the
    /// worktree.
    pub(crate) fn submit(
        self: &Arc<Self>,
        worktree: &Path,
        reanchor: bool,
    ) -> Result<SyncSubscription, SyncSubmitError> {
        if self.lease_loops.is_cancelled() {
            return Err(SyncSubmitError::Cancelled);
        }
        let key = canonical(worktree);
        let mut spawn_worker = false;
        let rx = {
            let mut state = self.lock();
            // Re-check under the mutex so `cancel_pending()` cannot race past a
            // newly inserted waiter after `lease_loops.cancel()`.
            if self.lease_loops.is_cancelled() {
                return Err(SyncSubmitError::Cancelled);
            }
            let slot = state.entry(key.clone()).or_insert(WorktreeSlot {
                running: None,
                pending: None,
                worker_active: false,
            });
            let rx = if let Some(pending) = slot.pending.as_mut() {
                if pending.tx.receiver_count() >= self.max_waiters {
                    return Err(SyncSubmitError::QueueFull {
                        limit: self.max_waiters,
                    });
                }
                pending.reanchor |= reanchor;
                pending.tx.subscribe()
            } else {
                // Reading `active_syncs()` is a lock-free atomic load, so no
                // `SyncTurns` mutex is touched while holding `state`.
                let active = self.lease_loops.active_syncs();
                let position = if slot.running.is_some() {
                    active.max(1)
                } else {
                    active
                };
                let (tx, rx) = watch::channel(SyncBatchState::Queued { position });
                slot.pending = Some(PendingBatch { reanchor, tx });
                rx
            };
            if !slot.worker_active {
                slot.worker_active = true;
                spawn_worker = true;
            }
            rx
        };
        if spawn_worker {
            let coordinator = Arc::clone(self);
            thread::spawn(move || worker_loop(coordinator, key));
        }
        Ok(SyncSubscription { rx })
    }

    /// Immediately fail and drain every queued `pending` batch with
    /// [`SyncErrorCode::Cancelled`]. Called during daemon shutdown drain right
    /// after `lease_loops.cancel()` so queued waiters do not wait on an active
    /// extraction pass to exit.
    pub(crate) fn cancel_pending(&self) {
        let cancelled = SyncBatchState::Failed(SyncErrorInfo::cancelled());
        let mut state = self.lock();
        for slot in state.values_mut() {
            if let Some(pending) = slot.pending.take() {
                let _ = pending.tx.send_replace(cancelled.clone());
            }
        }
    }

    fn fail_slot_cancelled(&self, key: &Path) {
        let cancelled = SyncBatchState::Failed(SyncErrorInfo::cancelled());
        let mut state = self.lock();
        if let Some(slot) = state.remove(key) {
            if let Some(running) = slot.running {
                let _ = running.send_replace(cancelled.clone());
            }
            if let Some(pending) = slot.pending {
                let _ = pending.tx.send_replace(cancelled);
            }
        }
    }

    #[cfg(test)]
    fn tracked_worktrees(&self) -> usize {
        self.lock().len()
    }
}

struct WorkerCleanupGuard {
    coordinator: Arc<SyncCoordinator>,
    key: PathBuf,
    finished_cleanly: bool,
}

impl Drop for WorkerCleanupGuard {
    fn drop(&mut self) {
        if self.finished_cleanly {
            return;
        }
        let panicked = SyncBatchState::Failed(SyncErrorInfo::failed("daemon sync worker panicked"));
        let mut state = self.coordinator.lock();
        if let Some(slot) = state.remove(&self.key) {
            if let Some(running) = slot.running {
                let _ = running.send_replace(panicked.clone());
            }
            if let Some(pending) = slot.pending {
                let _ = pending.tx.send_replace(panicked);
            }
        }
    }
}

fn worker_loop(coordinator: Arc<SyncCoordinator>, key: PathBuf) {
    let mut cleanup = WorkerCleanupGuard {
        coordinator: Arc::clone(&coordinator),
        key: key.clone(),
        finished_cleanly: false,
    };

    loop {
        // Acquire a FIFO turn on `SyncTurns` BEFORE promoting `pending` -> `running`
        // so callers arriving while waiting behind another worktree coalesce into
        // `pending`, and every caller in the promoted batch arrived before disk scan.
        let turn = coordinator.lease_loops.acquire_turn();

        if coordinator.lease_loops.is_cancelled() {
            drop(turn);
            coordinator.fail_slot_cancelled(&key);
            cleanup.finished_cleanly = true;
            return;
        }

        let promoted = {
            let mut state = coordinator.lock();
            let Some(slot) = state.get_mut(&key) else {
                cleanup.finished_cleanly = true;
                return;
            };
            let Some(pending) = slot.pending.take() else {
                slot.worker_active = false;
                if slot.running.is_none() {
                    state.remove(&key);
                }
                cleanup.finished_cleanly = true;
                return;
            };
            if pending.tx.receiver_count() == 0 {
                // Every waiter already disconnected while queued: skip the wasted sync.
                slot.worker_active = false;
                if slot.running.is_none() {
                    state.remove(&key);
                }
                cleanup.finished_cleanly = true;
                return;
            }
            let tx = pending.tx;
            slot.running = Some(tx.clone());
            (tx, pending.reanchor)
        };
        let (batch_tx, reanchor) = promoted;

        let _ = batch_tx.send_replace(SyncBatchState::Running { done: 0, total: 0 });

        let last_progress = Mutex::new(None::<Instant>);
        let progress_tx = batch_tx.clone();
        let on_progress = move |done: usize, total: usize| {
            let should_emit =
                total <= PROGRESS_UNTHROTTLED_LIMIT || done == 0 || done >= total || {
                    let mut last = last_progress.lock().unwrap_or_else(PoisonError::into_inner);
                    match *last {
                        Some(prev) if prev.elapsed() < PROGRESS_MIN_INTERVAL => false,
                        _ => {
                            *last = Some(Instant::now());
                            true
                        }
                    }
                };
            if should_emit {
                let _ = progress_tx.send_replace(SyncBatchState::Running { done, total });
            }
        };

        let result = (coordinator.runner)(
            &key,
            &coordinator.lease_loops,
            &turn,
            reanchor,
            &on_progress,
        );

        let terminal = match result {
            Ok(outcome) => SyncBatchState::Done(Arc::new(outcome)),
            Err(err) => {
                SyncBatchState::Failed(SyncErrorInfo::from_anyhow(&err, &coordinator.lease_loops))
            }
        };
        let _ = batch_tx.send_replace(terminal);

        // Drop the `SyncTurns` turn BEFORE re-checking `pending` so other
        // worktrees waiting in FIFO order get fair round-robin service.
        drop(turn);

        let continue_loop = {
            let mut state = coordinator.lock();
            if let Some(slot) = state.get_mut(&key) {
                slot.running = None;
                if coordinator.lease_loops.is_cancelled() {
                    if let Some(pending) = slot.pending.take() {
                        let _ = pending
                            .tx
                            .send_replace(SyncBatchState::Failed(SyncErrorInfo::cancelled()));
                    }
                    slot.worker_active = false;
                    state.remove(&key);
                    false
                } else if let Some(pending) = slot.pending.as_ref() {
                    if pending.tx.receiver_count() == 0 {
                        slot.pending = None;
                        slot.worker_active = false;
                        state.remove(&key);
                        false
                    } else {
                        true
                    }
                } else {
                    slot.worker_active = false;
                    state.remove(&key);
                    false
                }
            } else {
                false
            }
        };

        if !continue_loop {
            cleanup.finished_cleanly = true;
            return;
        }
    }
}

fn canonical(worktree: &Path) -> PathBuf {
    worktree
        .canonicalize()
        .unwrap_or_else(|_| worktree.to_path_buf())
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn outcome_with_reindexed(n: usize) -> SyncOutcome {
        SyncOutcome {
            files_reindexed: n,
            ..SyncOutcome::default()
        }
    }

    #[tokio::test]
    async fn freshness_invariant_caller_after_running_start_runs_in_pending_pass() {
        let cancel = SyncCancellation::new();
        let started_run_1 = Arc::new(Barrier::new(2));
        let release_run_1 = Arc::new(Barrier::new(2));
        let run_count = Arc::new(AtomicUsize::new(0));
        // Simulates an edit landing on disk AFTER run 1 began scanning.
        let disk_version = Arc::new(AtomicUsize::new(1));

        let runner: SyncRunner = {
            let started = Arc::clone(&started_run_1);
            let release = Arc::clone(&release_run_1);
            let runs = Arc::clone(&run_count);
            let version = Arc::clone(&disk_version);
            Arc::new(move |_wt, _cancel, _turn, _reanchor, on_progress| {
                let run = runs.fetch_add(1, Ordering::SeqCst) + 1;
                let observed = version.load(Ordering::SeqCst);
                on_progress(1, 2);
                if run == 1 {
                    started.wait();
                    release.wait();
                }
                on_progress(2, 2);
                Ok(outcome_with_reindexed(observed))
            })
        };

        let coord = SyncCoordinator::with_runner(cancel, MAX_SYNC_WAITERS, runner);
        let wt = PathBuf::from("/tmp/rem-graph-sync-queue-freshness");

        let sub1 = coord.submit(&wt, false).expect("submit caller 1");
        // Wait until run 1 has already captured `disk_version = 1`.
        started_run_1.wait();

        // New edit lands on disk while run 1 is already mid-scan; caller 2 arrives now.
        disk_version.store(2, Ordering::SeqCst);
        let sub2 = coord.submit(&wt, false).expect("submit caller 2");

        // Let run 1 finish.
        release_run_1.wait();

        let out1 = sub1.wait_outcome().await.expect("caller 1 succeeds");
        let out2 = sub2.wait_outcome().await.expect("caller 2 succeeds");

        assert_eq!(out1.files_reindexed, 1, "caller 1 sees run 1 snapshot");
        assert_eq!(
            out2.files_reindexed, 2,
            "caller 2 MUST run in a fresh pending pass and observe disk_version=2"
        );
        assert_eq!(run_count.load(Ordering::SeqCst), 2);
        assert_eq!(coord.tracked_worktrees(), 0, "idle slot must be cleaned up");
    }

    #[tokio::test]
    async fn five_concurrent_callers_coalesce_into_one_pending_batch_and_merge_reanchor() {
        let cancel = SyncCancellation::new();
        let started_run_1 = Arc::new(Barrier::new(2));
        let release_run_1 = Arc::new(Barrier::new(2));
        let run_count = Arc::new(AtomicUsize::new(0));
        let reanchor_flags = Arc::new(Mutex::new(Vec::new()));

        let runner: SyncRunner = {
            let started = Arc::clone(&started_run_1);
            let release = Arc::clone(&release_run_1);
            let runs = Arc::clone(&run_count);
            let flags = Arc::clone(&reanchor_flags);
            Arc::new(move |_wt, _cancel, _turn, reanchor, on_progress| {
                let run = runs.fetch_add(1, Ordering::SeqCst) + 1;
                flags.lock().unwrap().push(reanchor);
                if run == 1 {
                    started.wait();
                    release.wait();
                }
                on_progress(5, 5);
                Ok(outcome_with_reindexed(run * 10))
            })
        };

        let coord = SyncCoordinator::with_runner(cancel, MAX_SYNC_WAITERS, runner);
        let wt = PathBuf::from("/tmp/rem-graph-sync-queue-coalesce");

        let sub0 = coord.submit(&wt, false).unwrap();
        started_run_1.wait();

        // Five callers arrive while run 1 is executing; only the 4th asks for reanchor.
        let mut pending_subs = Vec::new();
        for i in 0..5 {
            pending_subs.push(coord.submit(&wt, i == 3).unwrap());
        }

        release_run_1.wait();

        let out0 = sub0.wait_outcome().await.unwrap();
        assert_eq!(out0.files_reindexed, 10);

        let mut results = Vec::new();
        for sub in pending_subs {
            results.push(sub.wait_outcome().await.unwrap());
        }
        assert_eq!(
            run_count.load(Ordering::SeqCst),
            2,
            "all 5 queued callers must coalesce into exactly ONE pending pass"
        );
        assert_eq!(*reanchor_flags.lock().unwrap(), vec![false, true]);
        for out in &results {
            assert_eq!(out.files_reindexed, 20);
            assert!(
                Arc::ptr_eq(out, &results[0]),
                "all coalesced waiters should share one Arc<SyncOutcome>"
            );
        }
        assert_eq!(coord.tracked_worktrees(), 0);
    }

    #[tokio::test]
    async fn waiters_arriving_behind_another_worktree_coalesce_before_turn_promotion() {
        let cancel = SyncCancellation::new();
        // Hold the shared `SyncTurns` turn as if a watcher or another worktree is running.
        let held_turn = cancel.acquire_turn();
        let run_count = Arc::new(AtomicUsize::new(0));

        let runner: SyncRunner = {
            let runs = Arc::clone(&run_count);
            Arc::new(move |_wt, _cancel, _turn, _reanchor, _on_progress| {
                let n = runs.fetch_add(1, Ordering::SeqCst) + 1;
                Ok(outcome_with_reindexed(n))
            })
        };

        let coord = SyncCoordinator::with_runner(cancel.clone(), MAX_SYNC_WAITERS, runner);
        let wt = PathBuf::from("/tmp/rem-graph-sync-queue-behind-turn");

        let sub1 = coord.submit(&wt, false).unwrap();
        // Wait until worker is parked behind `held_turn` in `SyncTurns`.
        while cancel.queued().0 < 1 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let sub2 = coord.submit(&wt, false).unwrap();
        let sub3 = coord.submit(&wt, true).unwrap();

        drop(held_turn);

        let o1 = sub1.wait_outcome().await.unwrap();
        let o2 = sub2.wait_outcome().await.unwrap();
        let o3 = sub3.wait_outcome().await.unwrap();
        assert_eq!(
            run_count.load(Ordering::SeqCst),
            1,
            "all 3 callers arrived before turn promotion so only 1 sync must run"
        );
        assert!(Arc::ptr_eq(&o1, &o2) && Arc::ptr_eq(&o2, &o3));
    }

    #[tokio::test]
    async fn waiter_cap_fails_closed_and_dropped_waiters_free_slots() {
        let cancel = SyncCancellation::new();
        let held_turn = cancel.acquire_turn();
        let runner: SyncRunner =
            Arc::new(|_wt, _cancel, _turn, _reanchor, _| Ok(outcome_with_reindexed(1)));

        let coord = SyncCoordinator::with_runner(cancel.clone(), 2, runner);
        let wt = PathBuf::from("/tmp/rem-graph-sync-queue-cap");

        let sub1 = coord.submit(&wt, false).unwrap();
        let sub2 = coord.submit(&wt, false).unwrap();
        let err = coord
            .submit(&wt, false)
            .expect_err("3rd live waiter must be rejected when cap=2");
        assert_eq!(err, SyncSubmitError::QueueFull { limit: 2 });

        // Dropping one waiter frees its slot immediately in O(1).
        drop(sub2);
        let sub3 = coord.submit(&wt, false).expect("slot freed after drop");

        drop(held_turn);
        assert_eq!(sub1.wait_outcome().await.unwrap().files_reindexed, 1);
        assert_eq!(sub3.wait_outcome().await.unwrap().files_reindexed, 1);
    }

    #[tokio::test]
    async fn all_waiters_disconnecting_before_turn_skips_wasted_sync() {
        let cancel = SyncCancellation::new();
        let held_turn = cancel.acquire_turn();
        let run_count = Arc::new(AtomicUsize::new(0));
        let runner: SyncRunner = {
            let runs = Arc::clone(&run_count);
            Arc::new(move |_wt, _cancel, _turn, _reanchor, _| {
                runs.fetch_add(1, Ordering::SeqCst);
                Ok(SyncOutcome::default())
            })
        };

        let coord = SyncCoordinator::with_runner(cancel.clone(), MAX_SYNC_WAITERS, runner);
        let wt = PathBuf::from("/tmp/rem-graph-sync-queue-skip-abandoned");

        let sub1 = coord.submit(&wt, false).unwrap();
        let sub2 = coord.submit(&wt, false).unwrap();
        while cancel.queued().0 < 1 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        drop(sub1);
        drop(sub2);
        drop(held_turn);

        // Wait briefly for the worker to exit.
        let deadline = Instant::now() + Duration::from_secs(2);
        while coord.tracked_worktrees() > 0 && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(
            run_count.load(Ordering::SeqCst),
            0,
            "abandoned pending batch must not run a wasted disk sync"
        );
        assert_eq!(coord.tracked_worktrees(), 0);
        assert_eq!(cancel.active_syncs(), 0);
    }

    #[tokio::test]
    async fn cancellation_wakes_queued_waiters_immediately_without_deadlock() {
        let cancel = SyncCancellation::new();
        let held_turn = cancel.acquire_turn();
        let runner: SyncRunner =
            Arc::new(|_wt, _cancel, _turn, _reanchor, _| Ok(SyncOutcome::default()));
        let coord = SyncCoordinator::with_runner(cancel.clone(), MAX_SYNC_WAITERS, runner);
        let wt = PathBuf::from("/tmp/rem-graph-sync-queue-cancel");

        let sub = coord.submit(&wt, false).unwrap();
        while cancel.queued().0 < 1 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }

        // Simulate daemon shutdown drain.
        cancel.cancel();
        coord.cancel_pending();

        let err = tokio::time::timeout(Duration::from_secs(2), sub.wait_outcome())
            .await
            .expect("cancelled waiter must wake promptly")
            .expect_err("cancelled waiter must fail");
        assert_eq!(err.code, SyncErrorCode::Cancelled);

        // Subsequent submissions fail fast with Cancelled.
        assert_eq!(
            coord.submit(&wt, false).unwrap_err(),
            SyncSubmitError::Cancelled
        );

        drop(held_turn);
        let deadline = Instant::now() + Duration::from_secs(2);
        while cancel.active_syncs() > 0 && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(cancel.active_syncs(), 0);
        assert_eq!(coord.tracked_worktrees(), 0);
    }

    #[tokio::test]
    async fn worker_panic_notifies_waiters_and_clears_slot_for_future_syncs() {
        let cancel = SyncCancellation::new();
        let calls = Arc::new(AtomicUsize::new(0));
        let runner: SyncRunner = {
            let calls = Arc::clone(&calls);
            Arc::new(move |_wt, _cancel, _turn, _reanchor, _| {
                if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                    panic!("simulated sync worker panic");
                }
                Ok(outcome_with_reindexed(7))
            })
        };

        let coord = SyncCoordinator::with_runner(cancel.clone(), MAX_SYNC_WAITERS, runner);
        let wt = PathBuf::from("/tmp/rem-graph-sync-queue-panic");

        let sub1 = coord.submit(&wt, false).unwrap();
        let err = sub1
            .wait_outcome()
            .await
            .expect_err("panicking worker must fail waiter cleanly");
        assert_eq!(err.code, SyncErrorCode::Failed);
        assert!(err.message.contains("panicked"));

        // Worktree slot must NOT be wedged: next submit succeeds cleanly.
        let sub2 = coord.submit(&wt, false).unwrap();
        let out2 = sub2.wait_outcome().await.unwrap();
        assert_eq!(out2.files_reindexed, 7);
        assert_eq!(cancel.active_syncs(), 0);
        assert_eq!(coord.tracked_worktrees(), 0);
    }

    #[tokio::test]
    async fn progress_updates_stream_to_waiter_before_terminal_done() {
        let cancel = SyncCancellation::new();
        let release_after_progress = Arc::new(Barrier::new(2));
        let runner: SyncRunner = {
            let release = Arc::clone(&release_after_progress);
            Arc::new(move |_wt, _cancel, _turn, _reanchor, on_progress| {
                on_progress(1, 3);
                release.wait();
                on_progress(3, 3);
                Ok(outcome_with_reindexed(3))
            })
        };

        let coord = SyncCoordinator::with_runner(cancel, MAX_SYNC_WAITERS, runner);
        let wt = PathBuf::from("/tmp/rem-graph-sync-queue-progress");
        let mut sub = coord.submit(&wt, false).unwrap();

        let mut saw_progress = false;
        let mut released = false;
        let mut state = sub.current();
        loop {
            match state {
                SyncBatchState::Running { done: 1, total: 3 } => {
                    saw_progress = true;
                    if !released {
                        released = true;
                        release_after_progress.wait();
                    }
                }
                SyncBatchState::Done(outcome) => {
                    assert_eq!(outcome.files_reindexed, 3);
                    break;
                }
                SyncBatchState::Failed(err) => panic!("unexpected failure: {err:?}"),
                _ => {}
            }
            state = sub.changed().await.expect("channel must stay open");
        }
        assert!(
            saw_progress,
            "waiter must observe intermediate progress before Done"
        );
        assert_eq!(coord.tracked_worktrees(), 0);
    }

    #[tokio::test]
    async fn cross_worktree_round_robin_gives_worktree_b_turn_before_worktree_a_pending() {
        let cancel = SyncCancellation::new();
        let started_a1 = Arc::new(Barrier::new(2));
        let release_a1 = Arc::new(Barrier::new(2));
        let order = Arc::new(Mutex::new(Vec::<String>::new()));

        let wt_a = PathBuf::from("/tmp/rem-graph-sync-queue-rr-a");
        let wt_b = PathBuf::from("/tmp/rem-graph-sync-queue-rr-b");

        let runner: SyncRunner = {
            let started_a1 = Arc::clone(&started_a1);
            let release_a1 = Arc::clone(&release_a1);
            let order = Arc::clone(&order);
            let wt_a = wt_a.clone();
            Arc::new(move |wt, _cancel, _turn, _reanchor, _| {
                let is_a = wt == wt_a;
                let count = {
                    let mut log = order.lock().unwrap();
                    let label = if is_a { "A" } else { "B" }.to_string();
                    log.push(label);
                    log.len()
                };
                if is_a && count == 1 {
                    started_a1.wait();
                    release_a1.wait();
                }
                Ok(outcome_with_reindexed(count))
            })
        };

        let coord = SyncCoordinator::with_runner(cancel.clone(), MAX_SYNC_WAITERS, runner);
        let sub_a1 = coord.submit(&wt_a, false).unwrap();
        started_a1.wait();

        // Worktree B queues on `SyncTurns` while A1 holds the turn.
        let sub_b = coord.submit(&wt_b, false).unwrap();
        while cancel.queued().0 < 1 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        // A second caller arrives for A (creating A's `pending` slot).
        let sub_a2 = coord.submit(&wt_a, false).unwrap();

        // Release A1: A1 must drop its turn before re-entering for A2, so B runs next!
        release_a1.wait();

        sub_a1.wait_outcome().await.unwrap();
        sub_b.wait_outcome().await.unwrap();
        sub_a2.wait_outcome().await.unwrap();

        assert_eq!(
            *order.lock().unwrap(),
            vec!["A", "B", "A"],
            "worktree B waiting in FIFO must run before worktree A's follow-up pending pass"
        );
        assert_eq!(coord.tracked_worktrees(), 0);
    }
}
