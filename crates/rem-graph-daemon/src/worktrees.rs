//! The worktrees a region daemon keeps live (ARCHITECT 4.4).
//!
//! A daemon watches the worktrees that have a client, not every worktree of
//! its region: each one a session names gets its writer lock, watcher and a
//! catch-up sync when its first client arrives, and gives them up once it has
//! had no client for the idle timeout. So the number of watchers follows the
//! tickets in use, not the tickets that exist, and a client coming back is
//! caught up like a freshly started daemon.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use rem_graph_watch::{ProjectWatcher, SyncCancellation};
use tracing::{debug, info};

use crate::region::RegionGate;
use crate::writer_lock::{WriterAcquireResult, WriterLockGuard, try_acquire_writer_lock};
use crate::{DaemonOptions, spawn_catch_up, start_project_watcher};

/// How often the live worktrees' branches are read for a `git switch` that
/// moved one to another region.
const BRANCH_CHECK_INTERVAL: Duration = Duration::from_secs(1);

/// One worktree the daemon keeps live.
struct Live {
    clients: usize,
    /// When the last client left; `None` while one is connected.
    idle_since: Option<Instant>,
    /// Absent while another process (another region's daemon the worktree
    /// just left, a direct session) holds the worktree's writer slot, which
    /// then syncs it, and while the worktree's branch is in another region;
    /// this daemon takes over once neither holds.
    service: Option<Service>,
}

/// What syncing one worktree takes. Dropped in field order: the watcher stops
/// before the writer slot is given back.
struct Service {
    watcher: Option<ProjectWatcher>,
    catch_up_done: Option<Arc<AtomicBool>>,
    /// The branch the worktree had when this service passed the gate: a
    /// different one later (`git switch`) is checked against the gate again.
    branch: Option<String>,
    _writer: WriterLockGuard,
}

/// The live worktrees of a daemon, keyed by canonical path.
pub(crate) struct Worktrees {
    live: Mutex<HashMap<PathBuf, Live>>,
    /// A tick is running on a blocking thread; the next one waits its turn.
    ticking: AtomicBool,
    /// When the live worktrees' branches were last looked at.
    last_branch_check: Mutex<Instant>,
    gate: RegionGate,
    /// `gate` as every session's request gate.
    request_gate: rem_graph_mcp::RequestGate,
    options: DaemonOptions,
    lease_loops: SyncCancellation,
}

/// A session's hold on its worktree: while it lives the worktree is synced.
pub(crate) struct WorktreeClient {
    worktrees: Arc<Worktrees>,
    key: Option<PathBuf>,
}

impl Drop for WorktreeClient {
    fn drop(&mut self) {
        let Some(key) = self.key.take() else { return };
        let mut live = self.worktrees.lock();
        if let Some(entry) = live.get_mut(&key) {
            entry.clients = entry.clients.saturating_sub(1);
            if entry.clients == 0 {
                entry.idle_since = Some(Instant::now());
            }
        }
    }
}

impl Worktrees {
    pub(crate) fn new(
        gate: RegionGate,
        options: DaemonOptions,
        lease_loops: SyncCancellation,
    ) -> Self {
        Self {
            live: Mutex::new(HashMap::new()),
            ticking: AtomicBool::new(false),
            last_branch_check: Mutex::new(Instant::now()),
            request_gate: gate.clone().into_request_gate(),
            gate,
            options,
            lease_loops,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<PathBuf, Live>> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keep the worktree the daemon was started for live as if a client had
    /// just left it, so the daemon's own idle exit and this worktree's idle
    /// stop fall together. It is synced like any other worktree: once its
    /// writer slot is free.
    pub(crate) fn adopt(&self, worktree: &Path) {
        let key = canonical(worktree);
        self.lock().insert(
            key.clone(),
            Live {
                clients: 0,
                idle_since: Some(Instant::now()),
                service: None,
            },
        );
        self.take_over(&key);
    }

    /// A session of `worktree` begins: keep it live while the returned hold
    /// does. A worktree this daemon does not serve gets an empty hold (its
    /// calls are refused by the gate, so nothing of it is synced here).
    pub(crate) fn attach(self: &Arc<Self>, worktree: &Path) -> WorktreeClient {
        let hold = |key| WorktreeClient {
            worktrees: Arc::clone(self),
            key,
        };
        if let Err(refusal) = self.gate.check(worktree) {
            debug!(worktree = %worktree.display(), reason = %refusal.message, "not keeping this worktree live");
            return hold(None);
        }
        let key = canonical(worktree);
        {
            let mut live = self.lock();
            let entry = live.entry(key.clone()).or_insert(Live {
                clients: 0,
                idle_since: None,
                service: None,
            });
            entry.clients += 1;
            entry.idle_since = None;
            if entry.service.is_some() {
                return hold(Some(key));
            }
        }
        self.take_over(&key);
        hold(Some(key))
    }

    /// Start syncing `key` if its writer slot is free and it has no service.
    fn take_over(&self, key: &Path) {
        let writer = match try_acquire_writer_lock(key, "daemon") {
            Ok(WriterAcquireResult::Acquired(guard)) => guard,
            Ok(WriterAcquireResult::Taken { existing, .. }) => {
                debug!(worktree = %key.display(), owner = ?existing.map(|info| info.pid), "worktree's writer slot is taken; retrying later");
                return;
            }
            Err(error) => {
                debug!(worktree = %key.display(), error = %format!("{error:#}"), "worktree's writer slot unreadable");
                return;
            }
        };
        let service = self.start(key, writer);
        let mut live = self.lock();
        match live.get_mut(key) {
            Some(entry) if entry.service.is_none() => entry.service = Some(service),
            // Gone or taken over meanwhile: this service stops, releasing the slot.
            _ => stop_in_background(service),
        }
    }

    fn start(&self, worktree: &Path, writer: WriterLockGuard) -> Service {
        let branch = rem_graph_core::index_paths::worktree_branch(worktree).ok();
        let cancel = self.lease_loops.child();
        let watcher = start_project_watcher(worktree, &self.options, &cancel);
        let catch_up_done = (std::env::var(crate::REM_GRAPH_SKIP_STARTUP_CATCHUP).as_deref()
            != Ok("1"))
        .then(|| {
            let reconcile = watcher.as_ref().map(ProjectWatcher::reconcile_request);
            spawn_catch_up(worktree, &cancel, reconcile)
        });
        info!(worktree = %worktree.display(), watching = watcher.is_some(), "keeping worktree live");
        Service {
            watcher,
            catch_up_done,
            branch,
            _writer: writer,
        }
    }

    /// [`tick`](Self::tick) on a blocking thread, unless one still runs:
    /// taking a worktree over starts its watcher, which walks the tree, and
    /// must not hold up the accept loop.
    pub(crate) fn tick_in_background(self: &Arc<Self>, idle: Duration, max_idle: Duration) {
        if self.ticking.swap(true, Ordering::AcqRel) {
            return;
        }
        let worktrees = Arc::clone(self);
        tokio::task::spawn_blocking(move || {
            worktrees.tick(idle, max_idle);
            worktrees.ticking.store(false, Ordering::Release);
        });
    }

    /// Stop the worktrees with no client for `idle`; give up the ones whose
    /// branch moved them to another region (another region's daemon needs
    /// their writer slot now, not after `idle`); take over the ones without a
    /// service whose writer slot may be free now.
    ///
    /// A worktree is not stopped under a running sync before `max_idle`:
    /// stopping its watcher cancels the sync, whose work the next attach
    /// would start again from nothing.
    pub(crate) fn tick(&self, idle: Duration, max_idle: Duration) {
        // ponytail: any running sync holds every idle worktree, not only its
        // own; a per-worktree count if regions grow many idle worktrees.
        let idle = if self.lease_loops.active_syncs() > 0 {
            idle.max(max_idle)
        } else {
            idle
        };
        let check_branches = {
            let mut last = self
                .last_branch_check
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let due = last.elapsed() >= BRANCH_CHECK_INTERVAL;
            if due {
                *last = Instant::now();
            }
            due
        };
        let mut stopped = Vec::new();
        // `(worktree, branch its service passed the gate on)`; `None` for one
        // with no service yet (its writer slot was taken, or it left the
        // region and may come back), retried once a second until it idles out.
        let mut look = Vec::new();
        {
            let mut live = self.lock();
            live.retain(|key, entry| {
                if entry
                    .idle_since
                    .is_some_and(|since| since.elapsed() >= idle)
                {
                    if let Some(service) = entry.service.take() {
                        info!(worktree = %key.display(), "worktree idle: stopping its watcher");
                        stopped.push(service);
                    }
                    return false;
                }
                if check_branches {
                    let served_on = entry.service.as_ref().map(|service| service.branch.clone());
                    look.push((key.clone(), served_on));
                }
                true
            });
        }
        stopped.into_iter().for_each(stop_in_background);
        for (key, served_on) in look {
            match served_on {
                // A branch read is two small files; the gate (a store read)
                // runs only when the branch changed.
                Some(branch)
                    if rem_graph_core::index_paths::worktree_branch(&key).ok() == branch => {}
                Some(_) => self.recheck(&key),
                None if self.gate.check(&key).is_ok() => self.take_over(&key),
                None => {}
            }
        }
    }

    /// The branch of `key` changed: keep serving it if the gate still
    /// passes, give its writer slot and watcher up at once otherwise.
    fn recheck(&self, key: &Path) {
        let refusal = self.gate.check(key).err();
        let mut live = self.lock();
        let Some(entry) = live.get_mut(key) else {
            return;
        };
        let Some(service) = entry.service.as_mut() else {
            return;
        };
        match refusal {
            None => service.branch = rem_graph_core::index_paths::worktree_branch(key).ok(),
            Some(refusal) => {
                info!(worktree = %key.display(), reason = %refusal.message, "worktree left this region: giving it up");
                if let Some(service) = entry.service.take() {
                    stop_in_background(service);
                }
            }
        }
    }

    /// Whether every catch-up started so far has finished.
    pub(crate) fn caught_up(&self) -> bool {
        self.lock().values().all(|entry| {
            entry
                .service
                .as_ref()
                .and_then(|service| service.catch_up_done.as_ref())
                .is_none_or(|done| done.load(Ordering::SeqCst))
        })
    }

    /// The gate every call of a session checks its worktree with.
    pub(crate) fn request_gate(&self) -> rem_graph_mcp::RequestGate {
        Arc::clone(&self.request_gate)
    }

    /// Fail-closed region + store + layer check for `ControlFrame` `action = "sync"`.
    pub(crate) fn check_sync_gate(
        &self,
        worktree: &Path,
    ) -> Result<bool, rem_graph_mcp::RequestRefusal> {
        self.gate.check_with_layer(worktree)
    }

    /// The branch heading the region served; `None` for the root region.
    pub(crate) fn region(&self) -> Option<&str> {
        self.gate.region()
    }

    /// `(live worktrees, watchers)`.
    pub(crate) fn counts(&self) -> (usize, usize) {
        let live = self.lock();
        let watchers = live
            .values()
            .filter(|entry| {
                entry
                    .service
                    .as_ref()
                    .is_some_and(|service| service.watcher.is_some())
            })
            .count();
        (live.len(), watchers)
    }

    /// The branches (`refs/heads/...`) of the live worktrees that have a
    /// client now: the layers `rem-graph layers rm` must not remove under them.
    /// Each worktree gives the branch it is on now, read from git's files, so
    /// a `git switch` shows at once, and the branch its service is still
    /// serving until the next tick moves it: both layers are in use, and a
    /// branch git cannot tell now (a worktree moved or mid-checkout) still
    /// leaves the one being served.
    pub(crate) fn client_branches(&self) -> Vec<String> {
        let worktrees: Vec<(PathBuf, Option<String>)> = self
            .lock()
            .iter()
            .filter(|(_, entry)| entry.clients > 0)
            .map(|(key, entry)| {
                let served = entry.service.as_ref().and_then(|s| s.branch.clone());
                (key.clone(), served)
            })
            .collect();
        let mut branches: Vec<String> = worktrees
            .into_iter()
            .flat_map(|(key, served)| {
                [
                    rem_graph_core::index_paths::worktree_branch(&key).ok(),
                    served,
                ]
            })
            .flatten()
            .collect();
        branches.sort();
        branches.dedup();
        branches
    }

    /// Signal every watcher to stop, without joining.
    pub(crate) fn begin_shutdown(&self) {
        for entry in self.lock().values() {
            if let Some(watcher) = entry.service.as_ref().and_then(|s| s.watcher.as_ref()) {
                watcher.begin_shutdown();
            }
        }
    }

    /// Whether every watcher's event loop has finished.
    pub(crate) fn watchers_finished(&self) -> bool {
        self.lock().values().all(|entry| {
            entry
                .service
                .as_ref()
                .and_then(|service| service.watcher.as_ref())
                .is_none_or(ProjectWatcher::is_finished)
        })
    }

    /// Join every watcher when the drain completed, detach them otherwise
    /// (an incomplete drain must not wait on them again).
    pub(crate) fn finish(&self, drained: bool) {
        let services: Vec<Service> = self
            .lock()
            .drain()
            .filter_map(|(_, entry)| entry.service)
            .collect();
        for mut service in services {
            match service.watcher.take() {
                Some(watcher) if drained => watcher.stop(),
                Some(watcher) => watcher.detach(),
                None => {}
            }
        }
    }
}

/// Stop a worktree's watcher off the caller's thread (a running sync may hold
/// it for a whole pass), then give its writer slot back.
fn stop_in_background(mut service: Service) {
    if let Some(watcher) = &service.watcher {
        watcher.begin_shutdown();
    }
    std::thread::spawn(move || {
        if let Some(watcher) = service.watcher.take() {
            watcher.stop();
        }
        drop(service);
    });
}

fn canonical(worktree: &Path) -> PathBuf {
    worktree
        .canonicalize()
        .unwrap_or_else(|_| worktree.to_path_buf())
}
