//! Cooperative kernel-lock capability for one resolved index namespace.
//!
//! A lease owns one locked file description behind an [`Arc`]. Cloning a lease
//! clones only that `Arc`; the file is unlocked and closed when the final owner
//! drops. Acquisition always uses the nonblocking standard-library `try_lock*`
//! calls in a bounded loop with a monotonic deadline and cancellation checks.

use std::collections::HashMap;
use std::fs::TryLockError;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

#[cfg(feature = "test-hooks")]
use std::io::Read;

use rem_graph_core::IndexPaths;
use thiserror::Error;

use crate::file_identity::{
    FileIdentity, identity_for_file, identity_for_validated_path, is_alias, is_regular,
    metadata_observation_matches, path_still_names_file,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LeaseMode {
    Shared,
    Exclusive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AcquireCheckpoint {
    ProjectRootOpened,
    RootCreated,
    InitialMetadataValidated,
    HandleOpened,
    KernelLockAcquired,
    FinalPathCorroborated,
    InitialGitignoreLeaseValidated,
    InitialGitignoreRootOpened,
}

#[derive(Debug)]
struct LeaseInner {
    file: File,
    mode: LeaseMode,
    db_parent: PathBuf,
    lock_path: PathBuf,
    /// The thread a shared lease was taken on, counted in [`SHARED_HOLDS`].
    holder: Option<ThreadId>,
    /// Whether a shared hold past [`LONG_SHARED_HOLD`] warns on release. False
    /// for incremental syncs, which hold a shared lease beside `sync.lock`
    /// while exclusive writers step aside from the turnstile.
    warn_long_hold: bool,
    /// When and where (the caller of the public acquisition) it was taken: a
    /// shared lease held past [`LONG_SHARED_HOLD`] is reported when it goes.
    taken: Instant,
    site: &'static std::panic::Location<'static>,
}

/// How long a shared lease may be held before its release is reported. A
/// writer waits for every reader at most [`GATE_HOLD_MAX`] before letting new
/// readers in again; a reader held this long is what makes it give up.
const LONG_SHARED_HOLD: Duration = Duration::from_secs(1);

struct PendingAcquisition {
    lock_path: PathBuf,
    /// The turnstile to pass (`gate.lock`, see [`Gate`]); `None` for a new
    /// namespace, which no reader can be waiting on, and for status.
    gate: Option<PathBuf>,
    /// The sync lock an exclusive acquisition must find free, see
    /// [`SyncLock`].
    sync_lock: PathBuf,
    mode: LeaseMode,
    warn_long_hold: bool,
    db_parent: PathBuf,
    deadline: Instant,
    opened_identity: FileIdentity,
}

impl Drop for LeaseInner {
    fn drop(&mut self) {
        // This Drop runs exactly once, when the final `Arc<LeaseInner>` owner is
        // gone. Unlock before File's own Drop closes the one locked description.
        // There is no recovery action available from Drop; close also releases
        // the kernel lock if this best-effort explicit unlock reports an error.
        let _ = self.file.unlock();
        if let Some(thread) = self.holder {
            shared_hold(thread, &self.lock_path, false);
            let held = self.taken.elapsed();
            if self.warn_long_hold && held >= LONG_SHARED_HOLD {
                tracing::warn!(
                    held_ms = held.as_millis() as u64,
                    site = %self.site,
                    thread = std::thread::current().name().unwrap_or("unnamed"),
                    lock = %self.lock_path.display(),
                    "a shared index lease was held long enough to hold up a writer"
                );
            }
        }
    }
}

/// A cloneable capability tied to one resolved database parent.
#[derive(Debug, Clone)]
pub struct IndexLease {
    inner: Arc<LeaseInner>,
}

/// Typed failures while opening or acquiring a permanent index lock.
#[derive(Debug, Error)]
pub enum IndexLeaseError {
    /// An existing namespace has no permanent lock; state must be classified
    /// before deciding whether explicit init is safe.
    #[error(
        "existing index namespace has no permanent lock file at {path}; a failed background daemon start can leave this stale shape. Run `rem-graph status` from the project root to classify it; only `State: missing` is safe to recover with `rem-graph init`."
    )]
    LockNotFound { path: PathBuf },
    /// The fixed permanent-lock path is a symlink or Windows reparse point.
    #[error("permanent index lock is an alias and cannot be lock authority: {path}")]
    AliasedLock { path: PathBuf },
    /// The fixed permanent-lock path exists but is not a regular file.
    #[error("permanent index lock is a {kind}, not a regular file: {path}")]
    NonRegularLock { path: PathBuf, kind: &'static str },
    /// The fixed path stopped naming the opened lock during acquisition.
    #[error("permanent index lock changed during acquisition: {path}")]
    LockChangedDuringAcquisition { path: PathBuf },
    /// Another entry won creation of the permanent lock in a newly created root.
    #[error("permanent index lock creation lost a race: {path}")]
    LockCreationConflict { path: PathBuf },
    /// Explicit namespace creation was requested for an existing root.
    #[error("cannot create an initial index lease because the namespace already exists: {path}")]
    NamespaceAlreadyExists { path: PathBuf },
    /// The current root could not be created or inspected.
    #[error("cannot create or inspect index root {path}: {source}")]
    CreateRoot {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The permanent lock file could not be opened.
    #[error("cannot open permanent index lock {path}: {source}")]
    OpenLock {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The bounded acquisition deadline elapsed while another process held an
    /// incompatible lock.
    #[error("{}", format_timed_out(path))]
    TimedOut { path: PathBuf },
    /// The caller cancelled bounded acquisition.
    #[error("{}", format_cancelled(path))]
    Cancelled { path: PathBuf },
    /// The operating system rejected a lock operation for another reason.
    #[error("cannot acquire permanent index lock {path}: {source}")]
    Lock {
        path: PathBuf,
        source: std::io::Error,
    },
}

fn is_sync_lock_path(path: &Path) -> bool {
    path.file_name().and_then(|name| name.to_str())
        == Some(rem_graph_core::index_paths::SYNC_LOCK_FILE)
}

impl IndexLeaseError {
    /// Whether this failure is a bounded timeout waiting on `sync.lock`
    /// (as opposed to the permanent `index.lock`).
    #[must_use]
    pub fn is_sync_lock_timeout(&self) -> bool {
        matches!(self, Self::TimedOut { path } if is_sync_lock_path(path))
    }
}

fn format_timed_out(path: &Path) -> String {
    if is_sync_lock_path(path) {
        format!("timed out waiting for another sync ({})", path.display())
    } else {
        format!(
            "timed out acquiring permanent index lock {}",
            path.display()
        )
    }
}

fn format_cancelled(path: &Path) -> String {
    if is_sync_lock_path(path) {
        format!("cancelled while waiting for sync lock {}", path.display())
    } else {
        format!(
            "cancelled while acquiring permanent index lock {}",
            path.display()
        )
    }
}

/// Typed failures when a later writer validates an [`IndexLease`] capability.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum IndexLeaseValidationError {
    /// A shared reader lease cannot authorize a writer.
    #[error("a shared index lease cannot authorize a writer")]
    SharedLease,
    /// The capability belongs to another resolved database parent.
    #[error("index lease belongs to a different database parent")]
    WrongDbParent,
    /// The permanent fixed path no longer names the exact locked handle.
    #[error("permanent index lock changed, disappeared, or became an alias: {path}")]
    PermanentLockChanged {
        /// Fixed permanent-lock path expected to name the held handle.
        path: PathBuf,
    },
}

impl IndexLease {
    /// Open and acquire the permanent lock of an existing namespace for shared
    /// reading. This API never creates a directory or file.
    #[track_caller]
    pub fn acquire_shared_existing(
        paths: &IndexPaths,
        deadline: Instant,
        cancelled: impl FnMut() -> bool,
    ) -> Result<Self, IndexLeaseError> {
        Self::acquire_existing(paths, LeaseMode::Shared, deadline, cancelled)
    }

    /// [`Self::acquire_shared_existing`] without queueing behind a writer that
    /// waits at the turnstile: for `status`, which reads a few rows on a short
    /// deadline and reports a busy index rather than wait for a sync.
    #[track_caller]
    pub fn acquire_shared_existing_unqueued(
        paths: &IndexPaths,
        deadline: Instant,
        cancelled: impl FnMut() -> bool,
    ) -> Result<Self, IndexLeaseError> {
        Self::acquire_existing_as(
            paths,
            LeaseMode::Shared,
            false,
            true,
            deadline,
            cancelled,
            |_| {},
        )
    }

    /// Acquire the shared lease held by an incremental sync beside `sync.lock`.
    /// Requiring `&SyncLock` proves at compile time (and verifies for `paths`
    /// at runtime) that `sync.lock` is held, so exclusive writers step aside
    /// from `gate.lock` while this sync runs and releasing the lease does not
    /// emit the long-reader warning.
    pub(crate) fn acquire_shared_for_sync(
        paths: &IndexPaths,
        sync_lock: &SyncLock,
        deadline: Instant,
        cancelled: impl FnMut() -> bool,
    ) -> Result<Self, IndexLeaseError> {
        if !sync_lock.matches(paths) {
            return Err(IndexLeaseError::LockChangedDuringAcquisition {
                path: paths.sync_lock(),
            });
        }
        Self::acquire_existing_as(
            paths,
            LeaseMode::Shared,
            true,
            false,
            deadline,
            cancelled,
            |_| {},
        )
    }

    /// Open and acquire the permanent lock of an existing namespace for
    /// exclusive writing. This API never creates a directory or file, except
    /// the turnstile `gate.lock` on the first wait (see [`Gate`]).
    pub fn acquire_exclusive_existing(
        paths: &IndexPaths,
        deadline: Instant,
        cancelled: impl FnMut() -> bool,
    ) -> Result<Self, IndexLeaseError> {
        Self::acquire_existing(paths, LeaseMode::Exclusive, deadline, cancelled)
    }

    /// Acquire the ONE outer exclusive capability of a namespace that may or may
    /// not exist yet: an existing current root must already carry its permanent
    /// lock (never repaired), while a genuinely absent root is created together
    /// with its lock. This is the single entry point every writer that owns a
    /// whole lifecycle operation uses, so no caller re-implements the
    /// existing-vs-initial decision or acquires a second, nested lease.
    pub fn acquire_or_create_exclusive(
        paths: &IndexPaths,
        deadline: Instant,
        cancelled: impl FnMut() -> bool,
    ) -> Result<Self, IndexLeaseError> {
        match std::fs::symlink_metadata(paths.current_root()) {
            Ok(_) => Self::acquire_exclusive_existing(paths, deadline, cancelled),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Self::create_exclusive(paths, deadline, cancelled)
            }
            Err(source) => Err(IndexLeaseError::CreateRoot {
                path: paths.current_root().to_path_buf(),
                source,
            }),
        }
    }

    /// Explicitly create a genuinely absent current root and its permanent lock,
    /// then acquire the initial exclusive capability.
    pub fn create_exclusive(
        paths: &IndexPaths,
        deadline: Instant,
        cancelled: impl FnMut() -> bool,
    ) -> Result<Self, IndexLeaseError> {
        Self::create_exclusive_with(paths, deadline, cancelled, |_| {})
    }

    /// Create and acquire the permanent lock inside an existing, state-less
    /// namespace selected for stale-cache replacement. Callers must classify
    /// before attempting creation, then re-classify under the genuinely held
    /// returned lease before authorizing or changing any other byte: creating the
    /// lock file is not itself possession of its kernel lock.
    pub(crate) fn create_exclusive_in_existing_root(
        paths: &IndexPaths,
        deadline: Instant,
        mut cancelled: impl FnMut() -> bool,
    ) -> Result<Self, IndexLeaseError> {
        let root = paths.current_root();
        let lock_path = paths.permanent_lock();
        if cancelled() {
            return Err(IndexLeaseError::Cancelled { path: lock_path });
        }
        if Instant::now() >= deadline {
            return Err(IndexLeaseError::TimedOut { path: lock_path });
        }
        let metadata =
            std::fs::symlink_metadata(root).map_err(|source| IndexLeaseError::CreateRoot {
                path: root.to_path_buf(),
                source,
            })?;
        if !metadata.file_type().is_dir() {
            return Err(IndexLeaseError::CreateRoot {
                path: root.to_path_buf(),
                source: io::Error::new(
                    io::ErrorKind::NotADirectory,
                    "existing index root is not a directory",
                ),
            });
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .truncate(false)
            .open(&lock_path)
            .map_err(|source| classify_create_error(&lock_path, source))?;
        let opened_identity = opened_identity(&file, &lock_path, None)?;
        #[cfg(feature = "test-hooks")]
        lease_test_checkpoint(AcquireCheckpoint::HandleOpened);
        Self::acquire_file(
            file,
            PendingAcquisition {
                lock_path,
                gate: None,
                sync_lock: paths.sync_lock(),
                mode: LeaseMode::Exclusive,
                warn_long_hold: false,
                db_parent: db_parent(paths),
                deadline,
                opened_identity,
            },
            cancelled,
            |_| {},
        )
    }

    fn create_exclusive_with(
        paths: &IndexPaths,
        deadline: Instant,
        mut cancelled: impl FnMut() -> bool,
        mut checkpoint: impl FnMut(AcquireCheckpoint),
    ) -> Result<Self, IndexLeaseError> {
        use cap_fs_ext::{DirExt as _, FollowSymlinks, OpenOptionsFollowExt as _};

        let root_path = paths.current_root();
        let lock_path = paths.permanent_lock();
        if cancelled() {
            return Err(IndexLeaseError::Cancelled { path: lock_path });
        }
        if Instant::now() >= deadline {
            return Err(IndexLeaseError::TimedOut { path: lock_path });
        }
        let project =
            cap_std::fs::Dir::from_std_file(open_directory_no_follow(paths.project()).map_err(
                |source| IndexLeaseError::CreateRoot {
                    path: paths.project().to_path_buf(),
                    source,
                },
            )?);
        checkpoint(AcquireCheckpoint::ProjectRootOpened);
        debug_assert_eq!(root_path.parent(), Some(paths.project()));
        let root_name = root_path
            .file_name()
            .expect("IndexPaths current root always has a file name");
        match project.symlink_metadata(root_name) {
            Ok(_) => {
                return Err(IndexLeaseError::NamespaceAlreadyExists {
                    path: root_path.to_path_buf(),
                });
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(IndexLeaseError::CreateRoot {
                    path: root_path.to_path_buf(),
                    source,
                });
            }
        }
        project.create_dir(root_name).map_err(|source| {
            if source.kind() == io::ErrorKind::AlreadyExists {
                IndexLeaseError::NamespaceAlreadyExists {
                    path: root_path.to_path_buf(),
                }
            } else {
                IndexLeaseError::CreateRoot {
                    path: root_path.to_path_buf(),
                    source,
                }
            }
        })?;
        let root =
            project
                .open_dir_nofollow(root_name)
                .map_err(|source| IndexLeaseError::CreateRoot {
                    path: root_path.to_path_buf(),
                    source,
                })?;
        checkpoint(AcquireCheckpoint::RootCreated);
        let lock_name = lock_path
            .file_name()
            .expect("IndexPaths permanent lock always has a file name");
        let mut lock_options = cap_std::fs::OpenOptions::new();
        lock_options
            .read(true)
            .write(true)
            .create_new(true)
            .follow(FollowSymlinks::No);
        let file = root
            .open_with(lock_name, &lock_options)
            .map(cap_std::fs::File::into_std)
            .map_err(|source| classify_create_error(&lock_path, source))?;
        let opened_identity = opened_identity(&file, &lock_path, None)?;
        checkpoint(AcquireCheckpoint::HandleOpened);
        let lease = Self::acquire_file(
            file,
            PendingAcquisition {
                lock_path,
                gate: None,
                sync_lock: paths.sync_lock(),
                mode: LeaseMode::Exclusive,
                warn_long_hold: false,
                db_parent: db_parent(paths),
                deadline,
                opened_identity,
            },
            cancelled,
            &mut checkpoint,
        )?;
        ensure_initial_gitignore(paths, &lease, &root, &mut checkpoint);
        // Under the new namespace's first lease, so its first contended
        // writer already queues (see [`Gate`]).
        Gate::Missing(paths.gate_lock()).create_if_missing();
        Ok(lease)
    }

    /// Whether this capability represents a shared reader lock.
    #[must_use]
    pub fn is_shared(&self) -> bool {
        self.inner.mode == LeaseMode::Shared
    }

    /// Whether this capability represents an exclusive writer lock.
    #[must_use]
    pub fn is_exclusive(&self) -> bool {
        self.inner.mode == LeaseMode::Exclusive
    }

    /// Whether this capability belongs to the normalized DB parent in `paths`.
    /// The identity itself remains private.
    #[must_use]
    pub fn matches_db_parent(&self, paths: &IndexPaths) -> bool {
        self.inner.db_parent == db_parent(paths)
    }

    /// Validate this capability for a future write-capable store open.
    pub fn validate_exclusive(&self, paths: &IndexPaths) -> Result<(), IndexLeaseValidationError> {
        if self.inner.mode != LeaseMode::Exclusive {
            return Err(IndexLeaseValidationError::SharedLease);
        }
        if !self.matches_db_parent(paths) {
            return Err(IndexLeaseValidationError::WrongDbParent);
        }
        let expected_path = paths.permanent_lock();
        if self.inner.lock_path != expected_path
            || !path_still_names_file(&self.inner.lock_path, &self.inner.file).unwrap_or(false)
        {
            return Err(IndexLeaseValidationError::PermanentLockChanged {
                path: expected_path,
            });
        }
        Ok(())
    }

    #[track_caller]
    fn acquire_existing(
        paths: &IndexPaths,
        mode: LeaseMode,
        deadline: Instant,
        cancelled: impl FnMut() -> bool,
    ) -> Result<Self, IndexLeaseError> {
        Self::acquire_existing_with(paths, mode, deadline, cancelled, |_| {})
    }

    #[track_caller]
    fn acquire_existing_with(
        paths: &IndexPaths,
        mode: LeaseMode,
        deadline: Instant,
        cancelled: impl FnMut() -> bool,
        checkpoint: impl FnMut(AcquireCheckpoint),
    ) -> Result<Self, IndexLeaseError> {
        Self::acquire_existing_as(
            paths,
            mode,
            true,
            mode == LeaseMode::Shared,
            deadline,
            cancelled,
            checkpoint,
        )
    }

    #[track_caller]
    fn acquire_existing_as(
        paths: &IndexPaths,
        mode: LeaseMode,
        gated: bool,
        warn_long_hold: bool,
        deadline: Instant,
        mut cancelled: impl FnMut() -> bool,
        mut checkpoint: impl FnMut(AcquireCheckpoint),
    ) -> Result<Self, IndexLeaseError> {
        let lock_path = paths.permanent_lock();
        if cancelled() {
            return Err(IndexLeaseError::Cancelled { path: lock_path });
        }
        if Instant::now() >= deadline {
            return Err(IndexLeaseError::TimedOut { path: lock_path });
        }
        let initial = validated_path_metadata(&lock_path)?;
        let initial_identity =
            identity_for_validated_path(&lock_path, &initial).map_err(|_| changed(&lock_path))?;
        checkpoint(AcquireCheckpoint::InitialMetadataValidated);
        // Shared readers only need a shared kernel lock. Keeping their handle
        // read-only lets status/query commands work in read-only sandboxes and
        // mounts; exclusive lifecycle operations retain write access.
        let mut options = OpenOptions::new();
        options.read(true);
        if mode == LeaseMode::Exclusive {
            options.write(true);
        }
        let file = options.open(&lock_path).map_err(|source| {
            if source.kind() == std::io::ErrorKind::NotFound {
                changed(&lock_path)
            } else {
                IndexLeaseError::OpenLock {
                    path: lock_path.clone(),
                    source,
                }
            }
        })?;
        let opened_identity = opened_identity(&file, &lock_path, Some(&initial))?;
        if initial_identity != opened_identity {
            return Err(changed(&lock_path));
        }
        checkpoint(AcquireCheckpoint::HandleOpened);
        Self::acquire_file(
            file,
            PendingAcquisition {
                lock_path,
                gate: gated.then(|| paths.gate_lock()),
                sync_lock: paths.sync_lock(),
                mode,
                warn_long_hold,
                db_parent: db_parent(paths),
                deadline,
                opened_identity,
            },
            cancelled,
            checkpoint,
        )
    }

    #[track_caller]
    fn acquire_file(
        file: File,
        pending: PendingAcquisition,
        mut cancelled: impl FnMut() -> bool,
        mut checkpoint: impl FnMut(AcquireCheckpoint),
    ) -> Result<Self, IndexLeaseError> {
        let site = std::panic::Location::caller();
        let PendingAcquisition {
            lock_path,
            gate,
            sync_lock,
            mode,
            warn_long_hold,
            db_parent,
            deadline,
            opened_identity,
        } = pending;
        let mut gate = Gate::open(gate, mode, &lock_path)?;
        loop {
            if cancelled() {
                return Err(IndexLeaseError::Cancelled { path: lock_path });
            }
            if Instant::now() >= deadline {
                return Err(IndexLeaseError::TimedOut { path: lock_path });
            }

            let attempt = match mode {
                LeaseMode::Shared => gate
                    .enter(|| file.try_lock_shared())?
                    .unwrap_or(Err(TryLockError::WouldBlock)),
                // A running sync holds a shared lease and does not queue:
                // leave the turnstile to the readers until it ends.
                LeaseMode::Exclusive if sync_lock_is_held(&sync_lock)? => {
                    gate.step_aside();
                    Err(TryLockError::WouldBlock)
                }
                LeaseMode::Exclusive => {
                    gate.queue(Instant::now())?;
                    file.try_lock()
                }
            };
            match attempt {
                Ok(()) => {
                    // Holding the lock, a writer lets readers queue again.
                    gate.step_aside();
                    checkpoint(AcquireCheckpoint::KernelLockAcquired);
                    if !final_path_matches(&lock_path, &file, opened_identity) {
                        // The locked handle is dropped here instead of becoming
                        // a capability, releasing the kernel lock exactly once.
                        return Err(changed(&lock_path));
                    }
                    checkpoint(AcquireCheckpoint::FinalPathCorroborated);
                    if mode == LeaseMode::Exclusive && sync_lock_is_held(&sync_lock)? {
                        // A sync took the sync lock and is about to take its
                        // shared lease: give the lock back and wait for it.
                        file.unlock().map_err(|source| IndexLeaseError::Lock {
                            path: lock_path.clone(),
                            source,
                        })?;
                    } else {
                        gate.create_if_missing();
                        let holder = (mode == LeaseMode::Shared).then(|| {
                            let thread = std::thread::current().id();
                            shared_hold(thread, &lock_path, true);
                            thread
                        });
                        let lease = Self {
                            inner: Arc::new(LeaseInner {
                                file,
                                mode,
                                db_parent,
                                lock_path,
                                holder,
                                warn_long_hold,
                                taken: Instant::now(),
                                site,
                            }),
                        };
                        // The barrier marks an operation arriving at its lease.
                        #[cfg(feature = "test-hooks")]
                        lease_test_barrier(mode);
                        return Ok(lease);
                    }
                }
                Err(TryLockError::WouldBlock) => {}
                Err(TryLockError::Error(source)) => {
                    return Err(IndexLeaseError::Lock {
                        path: lock_path,
                        source,
                    });
                }
            }
            // Check cancellation after every observed contention, then bound
            // the next retry by the monotonic deadline. The short park avoids a
            // hot spin but never substitutes for try_lock as the lock authority.
            if cancelled() {
                return Err(IndexLeaseError::Cancelled { path: lock_path });
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(IndexLeaseError::TimedOut { path: lock_path });
            }
            let remaining = deadline.saturating_duration_since(now);
            std::thread::park_timeout(remaining.min(RETRY_PARK));
        }
    }
}

/// The kernel lock on `sync.lock`, held by the one incremental sync that runs
/// in the store at a time, from before it takes its shared index lock until
/// it has closed its connection.
///
/// A sync writes under a shared index lock, so readers come and go while it
/// runs; the sync lock keeps a second sync out, and every exclusive
/// acquisition waits for it to be free (see [`sync_lock_is_held`]), so nothing
/// that needs the index to itself starts while a sync runs.
///
/// The file is created by the first such sync and never deleted.
#[derive(Debug)]
pub(crate) struct SyncLock {
    file: File,
    path: PathBuf,
}

impl SyncLock {
    fn matches(&self, paths: &IndexPaths) -> bool {
        self.path == paths.sync_lock()
    }
    /// Take the lock, waiting for a running sync to release it until
    /// `deadline`, or until `cancelled` says so.
    ///
    /// A sync arrives at the store like a reader: it tries the lock only
    /// while it holds the turnstile shared ([`Gate::enter`]). A writer that
    /// needs the index to itself waits for every running sync, so without
    /// that a sync starting as the last one ended would pass it, and syncs
    /// back to back would keep it out until its deadline; with it, once the
    /// writer queues the next sync waits for the writer.
    #[cfg(all(test, unix))]
    pub(crate) fn acquire_waiting(
        paths: &IndexPaths,
        deadline: Instant,
        cancelled: impl FnMut() -> bool,
    ) -> Result<Self, IndexLeaseError> {
        Self::acquire_waiting_with_notify(paths, deadline, cancelled, || {})
    }

    /// Take the sync lock, waiting for a running sync to release it until
    /// `deadline` or cancellation, and invoking `on_wait` once on the first
    /// observed contention before parking so callers can update a spinner.
    pub(crate) fn acquire_waiting_with_notify(
        paths: &IndexPaths,
        deadline: Instant,
        mut cancelled: impl FnMut() -> bool,
        mut on_wait: impl FnMut(),
    ) -> Result<Self, IndexLeaseError> {
        let path = paths.sync_lock();
        let mut gate = Gate::open(
            Some(paths.gate_lock()),
            LeaseMode::Shared,
            &paths.permanent_lock(),
        )?;
        let mut notified = false;
        loop {
            match gate.enter(|| Self::acquire(paths))? {
                None | Some(Err(IndexLeaseError::TimedOut { .. })) => {}
                Some(taken) => return taken,
            }
            if cancelled() {
                return Err(IndexLeaseError::Cancelled { path });
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(IndexLeaseError::TimedOut { path });
            }
            if !notified {
                on_wait();
                notified = true;
            }
            std::thread::park_timeout(deadline.saturating_duration_since(now).min(SYNC_LOCK_RETRY));
        }
    }

    /// Take the lock if it is free; `TimedOut` if another sync holds it.
    pub(crate) fn acquire(paths: &IndexPaths) -> Result<Self, IndexLeaseError> {
        let path = paths.sync_lock();
        let (file, identity) = match open_existing_lock_file(&path, true)? {
            Some(opened) => opened,
            None => {
                // `create_new` never follows an alias at the final component.
                let file = OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .map_err(|source| classify_create_error(&path, source))?;
                let identity = opened_identity(&file, &path, None)?;
                (file, identity)
            }
        };
        match file.try_lock() {
            Ok(()) if final_path_matches(&path, &file, identity) => Ok(Self { file, path }),
            Ok(()) => Err(changed(&path)),
            Err(std::fs::TryLockError::WouldBlock) => Err(IndexLeaseError::TimedOut { path }),
            Err(std::fs::TryLockError::Error(source)) => {
                Err(IndexLeaseError::Lock { path, source })
            }
        }
    }
}

impl Drop for SyncLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

/// Whether an incremental sync holds the sync lock at `path` right now. A
/// missing file is a free lock. The probe is a shared lock on a read-only
/// handle, released at once: two probes never see each other, and a reader
/// needs no write access to the index root.
pub(crate) fn sync_lock_is_held(path: &Path) -> Result<bool, IndexLeaseError> {
    let Some((file, _)) = open_existing_lock_file(path, false)? else {
        return Ok(false);
    };
    match file.try_lock_shared() {
        Ok(()) => {
            let _ = file.unlock();
            Ok(false)
        }
        Err(std::fs::TryLockError::WouldBlock) => Ok(true),
        Err(std::fs::TryLockError::Error(source)) => Err(IndexLeaseError::Lock {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Open a side lock file (`sync.lock`, `gate.lock`) if it exists, refusing an
/// alias or a non-regular entry exactly as the permanent lock is refused.
fn open_existing_lock_file(
    path: &Path,
    write: bool,
) -> Result<Option<(File, FileIdentity)>, IndexLeaseError> {
    let initial = match validated_path_metadata(path) {
        Ok(initial) => initial,
        Err(IndexLeaseError::LockNotFound { .. }) => return Ok(None),
        Err(error) => return Err(error),
    };
    let initial_identity =
        identity_for_validated_path(path, &initial).map_err(|_| changed(path))?;
    let file = OpenOptions::new()
        .read(true)
        .write(write)
        .open(path)
        .map_err(|source| {
            if source.kind() == io::ErrorKind::NotFound {
                changed(path)
            } else {
                IndexLeaseError::OpenLock {
                    path: path.to_path_buf(),
                    source,
                }
            }
        })?;
    let identity = opened_identity(&file, path, Some(&initial))?;
    if identity != initial_identity {
        return Err(changed(path));
    }
    Ok(Some((file, identity)))
}

/// How long an acquisition parks between two attempts.
const RETRY_PARK: Duration = Duration::from_millis(5);
/// How often a sync waiting for another one to finish tries the sync lock: a
/// sync lasts a second or more, so a coarser poll than a lease's.
const SYNC_LOCK_RETRY: Duration = Duration::from_millis(20);
/// The longest a waiting writer keeps new readers out. Past it a reader that
/// does not finish (a stuck request, or one waiting on another lease of its
/// own) would hold every other reader up with the writer, so the writer lets
/// them in for [`GATE_BACKOFF`] and queues again. Several times the longest
/// request measured (0.4 s), so it bounds the stall and not the common wait.
const GATE_HOLD_MAX: Duration = Duration::from_secs(2);
/// How long a writer that hit [`GATE_HOLD_MAX`] lets readers in.
const GATE_BACKOFF: Duration = Duration::from_millis(200);

/// The writer-priority turnstile in front of the permanent lock.
///
/// The permanent lock alone favours readers: an exclusive acquisition only
/// wins when no reader holds the lock, so overlapping requests keep a writer
/// out for as long as they keep coming. A writer therefore first takes
/// `gate.lock` exclusively and keeps it while it waits; a reader takes it
/// shared around its one attempt at the permanent lock and gives it back at
/// once. With a writer queued no new reader starts, and the writer waits at
/// most for the requests already running.
///
/// The gate only orders arrivals. The permanent lock stays the one lock
/// authority, so a process that does not know the gate is still correct (it
/// just gets no priority), and a kernel lock dies with its process: a crashed
/// writer leaves no queue behind.
enum Gate {
    /// No turnstile: a new namespace, a status reader, a reader whose thread
    /// already holds a shared lease of this lock (see [`SHARED_HOLDS`]), or a
    /// reader of a namespace whose writers never had to wait.
    Off,
    Reader {
        file: File,
        path: PathBuf,
    },
    Writer(WriterGate),
    /// A writer of a namespace without the gate yet. It waits ungated this
    /// once and creates the gate when it holds the permanent lock: an
    /// acquisition that fails leaves the namespace as it found it.
    Missing(PathBuf),
}

struct WriterGate {
    file: File,
    path: PathBuf,
    /// When this writer took the gate; `None` while it does not hold it.
    held_since: Option<Instant>,
    /// When it may take the gate again after [`GATE_HOLD_MAX`].
    retry_at: Instant,
}

impl Gate {
    fn open(
        gate: Option<PathBuf>,
        mode: LeaseMode,
        lock_path: &Path,
    ) -> Result<Self, IndexLeaseError> {
        let Some(path) = gate else {
            return Ok(Self::Off);
        };
        match mode {
            // The thread may hold this lock shared already, and the lease it
            // asks for now may be what that one waits on: queueing behind a
            // writer that waits for the first would stall both until
            // GATE_HOLD_MAX. A thread's next lease joins its first instead.
            LeaseMode::Shared if holds_shared(lock_path) => Ok(Self::Off),
            LeaseMode::Shared => Ok(match open_existing_lock_file(&path, false)? {
                Some((file, _)) => Self::Reader { file, path },
                None => Self::Off,
            }),
            LeaseMode::Exclusive => Ok(match open_existing_lock_file(&path, true)? {
                Some((file, _)) => Self::Writer(WriterGate {
                    file,
                    path,
                    held_since: None,
                    retry_at: Instant::now(),
                }),
                None => Self::Missing(path),
            }),
        }
    }

    /// A writer holds the permanent lock: create the gate if there was none,
    /// so the next writer can queue. The gate orders arrivals and is no lock
    /// authority, so failing to create it costs priority, not correctness.
    fn create_if_missing(&self) {
        if let Self::Missing(path) = self
            && let Err(error) = open_or_create_lock_file(path)
        {
            tracing::warn!(gate = %path.display(), %error, "cannot create the index lease turnstile");
        }
    }

    /// A reader's one attempt, made while it holds the gate shared: `None`,
    /// without an attempt, while a writer waits.
    fn enter<T>(&mut self, attempt: impl FnOnce() -> T) -> Result<Option<T>, IndexLeaseError> {
        let Self::Reader { file, path } = self else {
            return Ok(Some(attempt()));
        };
        match file.try_lock_shared() {
            Ok(()) => {
                let result = attempt();
                let _ = file.unlock();
                Ok(Some(result))
            }
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(source)) => Err(IndexLeaseError::Lock {
                path: path.clone(),
                source,
            }),
        }
    }

    /// A writer about to try the permanent lock: hold the gate, or give it
    /// up for [`GATE_BACKOFF`] once held for [`GATE_HOLD_MAX`].
    fn queue(&mut self, now: Instant) -> Result<(), IndexLeaseError> {
        let Self::Writer(writer) = self else {
            return Ok(());
        };
        match writer.held_since {
            Some(since) if now.duration_since(since) >= GATE_HOLD_MAX => {
                writer.release();
                writer.retry_at = now + GATE_BACKOFF;
                tracing::warn!(
                    gate = %writer.path.display(),
                    held_ms = now.duration_since(since).as_millis() as u64,
                    "a reader kept the index lease past the writer's turn; letting readers in"
                );
            }
            Some(_) => {}
            None if now >= writer.retry_at => match writer.file.try_lock() {
                Ok(()) => writer.held_since = Some(now),
                Err(TryLockError::WouldBlock) => {}
                Err(TryLockError::Error(source)) => {
                    return Err(IndexLeaseError::Lock {
                        path: writer.path.clone(),
                        source,
                    });
                }
            },
            None => {}
        }
        Ok(())
    }

    /// A writer stops queueing: it holds the permanent lock, or another
    /// writer is next.
    fn step_aside(&mut self) {
        if let Self::Writer(writer) = self {
            writer.release();
        }
    }
}

impl WriterGate {
    fn release(&mut self) {
        if self.held_since.take().is_some() {
            let _ = self.file.unlock();
        }
    }
}

impl Drop for WriterGate {
    fn drop(&mut self) {
        self.release();
    }
}

/// Open the side lock file at `path` for writing, creating it if missing.
fn open_or_create_lock_file(path: &Path) -> Result<File, IndexLeaseError> {
    loop {
        if let Some((file, _)) = open_existing_lock_file(path, true)? {
            return Ok(file);
        }
        // `create_new` never follows an alias at the final component.
        match OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)
        {
            Ok(file) => return Ok(file),
            // Another writer created it first: open that one.
            Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {}
            Err(source) => return Err(classify_create_error(path, source)),
        }
    }
}

/// The shared leases each thread holds, per permanent lock: how a thread's
/// second shared lease of a lock is told from a new reader (see [`Gate::open`]).
/// Counted per thread, because a lease may be dropped on another thread than
/// the one it was taken on.
static SHARED_HOLDS: LazyLock<Mutex<HashMap<(ThreadId, PathBuf), usize>>> =
    LazyLock::new(Mutex::default);

fn shared_hold(thread: ThreadId, lock_path: &Path, taken: bool) {
    let mut holds = SHARED_HOLDS.lock().unwrap_or_else(PoisonError::into_inner);
    let key = (thread, lock_path.to_path_buf());
    if taken {
        *holds.entry(key).or_default() += 1;
    } else if let Some(count) = holds.get_mut(&key) {
        *count -= 1;
        if *count == 0 {
            holds.remove(&key);
        }
    }
}

fn holds_shared(lock_path: &Path) -> bool {
    let thread = std::thread::current().id();
    SHARED_HOLDS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .contains_key(&(thread, lock_path.to_path_buf()))
}

/// Deterministic cross-process barriers used only by integration-test builds.
///
/// The existing mode selector writes `S` or `X` only after the kernel lock and
/// final-path corroboration both succeed. The checkpoint selector can separately
/// stop existing-root lock creation at `HandleOpened`, writing `H` before the
/// first kernel-lock attempt. Both protocols wait for one `R` release byte with
/// bounded socket timeouts. No corresponding strings or I/O path are compiled
/// into normal/release builds.
#[cfg(feature = "test-hooks")]
fn lease_test_barrier(mode: LeaseMode) {
    const MODE_ENV: &str = "REM_GRAPH_TEST_LEASE_BARRIER_MODE";

    let expected = match std::env::var(MODE_ENV) {
        Ok(value) => value,
        Err(_) => return,
    };
    let (mode_name, marker) = match mode {
        LeaseMode::Shared => ("shared", b'S'),
        LeaseMode::Exclusive => ("exclusive", b'X'),
    };
    if expected != mode_name {
        return;
    }
    lease_test_wait(marker, MODE_ENV);
}

#[cfg(feature = "test-hooks")]
fn lease_test_checkpoint(checkpoint: AcquireCheckpoint) {
    const CHECKPOINT_ENV: &str = "REM_GRAPH_TEST_LEASE_BARRIER_CHECKPOINT";

    if checkpoint != AcquireCheckpoint::HandleOpened
        || !matches!(std::env::var(CHECKPOINT_ENV), Ok(value) if value == "handle-opened")
    {
        return;
    }
    lease_test_wait(b'H', CHECKPOINT_ENV);
}

#[cfg(feature = "test-hooks")]
fn lease_test_wait(marker: u8, selector_env: &str) {
    const ADDR_ENV: &str = "REM_GRAPH_TEST_LEASE_BARRIER_ADDR";
    const WAIT: Duration = Duration::from_secs(10);

    let address = std::env::var(ADDR_ENV)
        .unwrap_or_else(|_| panic!("{selector_env} requires {ADDR_ENV}"))
        .parse()
        .unwrap_or_else(|error| panic!("invalid {ADDR_ENV}: {error}"));
    let mut stream = std::net::TcpStream::connect_timeout(&address, WAIT)
        .unwrap_or_else(|error| panic!("connect lease test barrier {address}: {error}"));
    stream
        .set_read_timeout(Some(WAIT))
        .expect("set lease test barrier read timeout");
    stream
        .set_write_timeout(Some(WAIT))
        .expect("set lease test barrier write timeout");
    stream
        .write_all(&[marker])
        .expect("acknowledge lease test barrier arrival");
    let mut release = [0_u8; 1];
    stream
        .read_exact(&mut release)
        .expect("receive lease test barrier release");
    assert_eq!(release, [b'R'], "invalid lease test barrier release byte");
}

const INITIAL_GITIGNORE_BYTES: &[u8] = b"*\n";

/// Best-effort Git hygiene for a namespace this process just created. Existing
/// roots never reach this function, so a custom/config-only root is never
/// backfilled and unrelated files cannot become hidden retroactively.
fn ensure_initial_gitignore(
    paths: &IndexPaths,
    lease: &IndexLease,
    root: &cap_std::fs::Dir,
    checkpoint: &mut impl FnMut(AcquireCheckpoint),
) {
    if let Err(error) = create_initial_gitignore(paths, lease, root, checkpoint) {
        tracing::warn!(
            path = %paths.gitignore().display(),
            %error,
            "could not create the new index root's .gitignore; the index is unaffected"
        );
    }
}

/// Create, never replace, the new root's nested ignore file. The root is opened
/// without following aliases and every child operation is relative to that
/// retained directory capability, so replacing the pathname cannot redirect a
/// later create outside the namespace.
fn create_initial_gitignore(
    paths: &IndexPaths,
    lease: &IndexLease,
    root: &cap_std::fs::Dir,
    checkpoint: &mut impl FnMut(AcquireCheckpoint),
) -> io::Result<()> {
    use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt as _};

    lease
        .validate_exclusive(paths)
        .map_err(|error| io::Error::other(error.to_string()))?;
    checkpoint(AcquireCheckpoint::InitialGitignoreLeaseValidated);
    validate_initial_root(paths, lease, root)?;
    checkpoint(AcquireCheckpoint::InitialGitignoreRootOpened);
    let path = paths.gitignore();
    let name = path
        .file_name()
        .expect("IndexPaths gitignore always has a file name");
    match root.symlink_metadata(name) {
        Ok(metadata) if cap_metadata_is_regular(&metadata) => return Ok(()),
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "refusing to replace a non-regular .gitignore entry",
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }

    let mut options = cap_std::fs::OpenOptions::new();
    options
        .write(true)
        .create_new(true)
        .follow(FollowSymlinks::No);
    let mut file = match root.open_with(name, &options) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            let metadata = root.symlink_metadata(name)?;
            if cap_metadata_is_regular(&metadata) {
                return Ok(());
            }
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "refusing to follow or replace a raced .gitignore alias",
            ));
        }
        Err(error) => return Err(error),
    };
    file.write_all(INITIAL_GITIGNORE_BYTES)?;
    file.flush()?;
    file.sync_all()
}

fn validate_initial_root(
    paths: &IndexPaths,
    lease: &IndexLease,
    root: &cap_std::fs::Dir,
) -> io::Result<()> {
    use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt as _};

    let lock_path = paths.permanent_lock();
    let lock_name = lock_path
        .file_name()
        .expect("IndexPaths permanent lock always has a file name");
    let mut options = cap_std::fs::OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    let relative_lock = root.open_with(lock_name, &options)?.into_std();
    if !is_regular(&relative_lock.metadata()?) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "opened index root does not contain a regular permanent lock",
        ));
    }
    if identity_for_file(&relative_lock)? != identity_for_file(&lease.inner.file)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "opened index root does not contain the leased permanent lock",
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn open_directory_no_follow(path: &Path) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags};

    Ok(File::from(rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?))
}

#[cfg(windows)]
fn open_directory_no_follow(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt as _;

    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;

    let file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        // Omitting FILE_SHARE_DELETE pins the opened root while relative child
        // operations use it, matching cap-std's Windows directory contract.
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_dir() || is_alias(&metadata) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "index root is not a non-aliased directory",
        ));
    }
    Ok(file)
}

#[cfg(not(any(unix, windows)))]
fn open_directory_no_follow(_path: &Path) -> io::Result<File> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "safe directory-relative creation is unsupported on this platform",
    ))
}

fn cap_metadata_is_regular(metadata: &cap_std::fs::Metadata) -> bool {
    if !metadata.is_file() || metadata.is_symlink() {
        return false;
    }
    #[cfg(windows)]
    {
        use cap_std::fs::MetadataExt as _;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
    }
    #[cfg(not(windows))]
    true
}

fn validated_path_metadata(lock_path: &Path) -> Result<std::fs::Metadata, IndexLeaseError> {
    let metadata = std::fs::symlink_metadata(lock_path).map_err(|source| {
        if source.kind() == io::ErrorKind::NotFound {
            IndexLeaseError::LockNotFound {
                path: lock_path.to_path_buf(),
            }
        } else {
            IndexLeaseError::OpenLock {
                path: lock_path.to_path_buf(),
                source,
            }
        }
    })?;
    if is_alias(&metadata) {
        return Err(IndexLeaseError::AliasedLock {
            path: lock_path.to_path_buf(),
        });
    }
    if !is_regular(&metadata) {
        let kind = if metadata.file_type().is_dir() {
            "directory"
        } else {
            "non-regular filesystem entry"
        };
        return Err(IndexLeaseError::NonRegularLock {
            path: lock_path.to_path_buf(),
            kind,
        });
    }
    Ok(metadata)
}

fn opened_identity(
    file: &File,
    lock_path: &Path,
    initial: Option<&std::fs::Metadata>,
) -> Result<FileIdentity, IndexLeaseError> {
    let opened = file
        .metadata()
        .map_err(|source| IndexLeaseError::OpenLock {
            path: lock_path.to_path_buf(),
            source,
        })?;
    if !is_regular(&opened)
        || initial.is_some_and(|initial| !metadata_observation_matches(initial, &opened))
    {
        return Err(changed(lock_path));
    }
    identity_for_file(file).map_err(|_| changed(lock_path))
}

fn final_path_matches(lock_path: &Path, file: &File, opened: FileIdentity) -> bool {
    let Ok(metadata) = std::fs::symlink_metadata(lock_path) else {
        return false;
    };
    if !is_regular(&metadata) {
        return false;
    }
    let Ok(path_identity) = identity_for_validated_path(lock_path, &metadata) else {
        return false;
    };
    path_identity == opened && path_still_names_file(lock_path, file).unwrap_or(false)
}

fn changed(lock_path: &Path) -> IndexLeaseError {
    IndexLeaseError::LockChangedDuringAcquisition {
        path: lock_path.to_path_buf(),
    }
}

fn classify_create_error(lock_path: &Path, source: io::Error) -> IndexLeaseError {
    if source.kind() == io::ErrorKind::AlreadyExists || std::fs::symlink_metadata(lock_path).is_ok()
    {
        IndexLeaseError::LockCreationConflict {
            path: lock_path.to_path_buf(),
        }
    } else {
        IndexLeaseError::OpenLock {
            path: lock_path.to_path_buf(),
            source,
        }
    }
}

fn db_parent(paths: &IndexPaths) -> PathBuf {
    let db = paths.current_db();
    let parent = db
        .parent()
        .expect("IndexPaths current DB always has its resolved current root as parent");
    debug_assert_eq!(parent, paths.current_root());
    parent.to_path_buf()
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    struct TempProject(PathBuf);

    impl TempProject {
        fn new(label: &str) -> Self {
            let serial = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "rem-graph-index-lease-unit-{label}-{}-{serial}",
                std::process::id()
            ));
            std::fs::create_dir(&path).expect("create lease unit-test project");
            Self(
                path.canonicalize()
                    .expect("canonical lease unit-test project"),
            )
        }

        fn paths(&self) -> IndexPaths {
            IndexPaths::resolve(&self.0, None).expect("resolve lease unit-test paths")
        }
    }

    impl Drop for TempProject {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn deadline() -> Instant {
        Instant::now()
            .checked_add(Duration::from_secs(5))
            .expect("test deadline")
    }

    #[test]
    fn replacement_after_kernel_lock_is_rejected_and_releases_the_opened_file() {
        let project = TempProject::new("replacement-after-lock");
        let paths = project.paths();
        std::fs::create_dir(paths.current_root()).expect("create current root");
        let lock_path = paths.permanent_lock();
        let displaced = paths.current_root().join("displaced.lock");
        let replacement = paths.current_root().join("replacement.lock");
        std::fs::write(&lock_path, b"original").expect("write original lock");
        std::fs::write(&replacement, b"replacement").expect("write replacement lock");

        let mut replaced = false;
        let error = IndexLease::acquire_existing_with(
            &paths,
            LeaseMode::Exclusive,
            deadline(),
            || false,
            |point| {
                if point == AcquireCheckpoint::KernelLockAcquired && !replaced {
                    std::fs::rename(&lock_path, &displaced).expect("displace opened lock");
                    std::fs::rename(&replacement, &lock_path).expect("install replacement lock");
                    replaced = true;
                }
            },
        )
        .expect_err("replacement must invalidate the acquired handle");
        assert!(matches!(
            error,
            IndexLeaseError::LockChangedDuringAcquisition { path } if path == lock_path
        ));

        let displaced_handle = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&displaced)
            .expect("open displaced original");
        displaced_handle
            .try_lock()
            .expect("rejected authority must release its kernel lock");
        displaced_handle
            .unlock()
            .expect("unlock displaced original");

        let final_lease = IndexLease::acquire_exclusive_existing(&paths, deadline(), || false)
            .expect("fresh contender acquires the final fixed lock");
        drop(final_lease);
    }

    #[test]
    fn replacement_after_initial_validation_is_rejected_before_authority_returns() {
        let project = TempProject::new("replacement-before-open");
        let paths = project.paths();
        std::fs::create_dir(paths.current_root()).expect("create current root");
        let lock_path = paths.permanent_lock();
        let displaced = paths.current_root().join("validated.lock");
        let replacement = paths.current_root().join("replacement.lock");
        std::fs::write(&lock_path, b"validated").expect("write validated lock");
        std::fs::write(&replacement, b"replacement").expect("write replacement lock");

        let mut replaced = false;
        let error = IndexLease::acquire_existing_with(
            &paths,
            LeaseMode::Exclusive,
            deadline(),
            || false,
            |point| {
                if point == AcquireCheckpoint::InitialMetadataValidated && !replaced {
                    std::fs::rename(&lock_path, &displaced).expect("displace validated lock");
                    std::fs::rename(&replacement, &lock_path).expect("install replacement lock");
                    replaced = true;
                }
            },
        )
        .expect_err("opened file must match the initially validated object");
        assert!(matches!(
            error,
            IndexLeaseError::LockChangedDuringAcquisition { path } if path == lock_path
        ));

        for path in [&displaced, &lock_path] {
            let handle = OpenOptions::new()
                .read(true)
                .write(true)
                .open(path)
                .expect("open race participant");
            handle
                .try_lock()
                .expect("rejected acquisition returns no locked authority");
            handle.unlock().expect("unlock race participant");
        }
    }

    #[test]
    fn initial_creation_rejects_an_alias_that_wins_after_root_creation() {
        let project = TempProject::new("creation-alias-race");
        let paths = project.paths();
        let external = project.0.join("external.lock");
        let external_bytes = b"external-lock-must-stay-unchanged";
        std::fs::write(&external, external_bytes).expect("write external target");

        let mut installed = false;
        let error = IndexLease::create_exclusive_with(
            &paths,
            deadline(),
            || false,
            |point| {
                if point == AcquireCheckpoint::RootCreated && !installed {
                    symlink(&external, paths.permanent_lock()).expect("install competing alias");
                    installed = true;
                }
            },
        )
        .expect_err("create-new must reject a competing alias");
        assert!(matches!(
            error,
            IndexLeaseError::LockCreationConflict { path } if path == paths.permanent_lock()
        ));
        assert_eq!(std::fs::read(&external).unwrap(), external_bytes);

        let external_handle = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&external)
            .expect("open external target");
        external_handle
            .try_lock()
            .expect("failed creation never locks the alias target");
        external_handle.unlock().expect("unlock external target");
    }

    #[test]
    fn initial_creation_rejects_a_regular_entry_that_wins_after_root_creation() {
        let project = TempProject::new("creation-regular-race");
        let paths = project.paths();
        let competing_bytes = b"competing-regular-lock";

        let mut installed = false;
        let error = IndexLease::create_exclusive_with(
            &paths,
            deadline(),
            || false,
            |point| {
                if point == AcquireCheckpoint::RootCreated && !installed {
                    std::fs::write(paths.permanent_lock(), competing_bytes)
                        .expect("install competing regular lock");
                    installed = true;
                }
            },
        )
        .expect_err("create-new must reject a competing regular entry");
        assert!(matches!(
            error,
            IndexLeaseError::LockCreationConflict { path } if path == paths.permanent_lock()
        ));
        assert_eq!(
            std::fs::read(paths.permanent_lock()).unwrap(),
            competing_bytes
        );

        let competing_handle = OpenOptions::new()
            .read(true)
            .write(true)
            .open(paths.permanent_lock())
            .expect("open competing regular lock");
        competing_handle
            .try_lock()
            .expect("failed creation never locks the competing entry");
        competing_handle.unlock().expect("unlock competing entry");
    }

    #[test]
    fn initial_lock_creation_never_follows_a_replaced_index_root() {
        let project = TempProject::new("lock-parent-race");
        let external = TempProject::new("lock-parent-external");
        let paths = project.paths();
        let displaced = project.0.join("displaced-lock-index-root");

        let mut replaced = false;
        let error = IndexLease::create_exclusive_with(
            &paths,
            deadline(),
            || false,
            |point| {
                if point == AcquireCheckpoint::RootCreated && !replaced {
                    std::fs::rename(paths.current_root(), &displaced)
                        .expect("displace the opened root before lock creation");
                    symlink(&external.0, paths.current_root())
                        .expect("replace the root with an external alias");
                    replaced = true;
                }
            },
        )
        .expect_err("the replacement path must never become lock authority");

        assert!(matches!(
            error,
            IndexLeaseError::LockChangedDuringAcquisition { path }
                if path == paths.permanent_lock()
        ));
        assert!(
            !external.0.join("index.lock").exists(),
            "initial lock creation must stay relative to the opened root"
        );
        assert!(
            displaced.join("index.lock").is_file(),
            "the no-longer-authoritative directory received the relative create"
        );
        assert!(
            !external.0.join(".gitignore").exists(),
            "failed lock corroboration must not reach Git hygiene"
        );
    }

    #[test]
    fn initial_namespace_creation_never_follows_a_replaced_project_root() {
        let project = TempProject::new("project-parent-race");
        let external = TempProject::new("project-parent-external");
        let paths = project.paths();
        let displaced = project.0.with_file_name(format!(
            "rem-graph-index-lease-displaced-project-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));

        let mut replaced = false;
        let error = IndexLease::create_exclusive_with(
            &paths,
            deadline(),
            || false,
            |point| {
                if point == AcquireCheckpoint::ProjectRootOpened && !replaced {
                    std::fs::rename(&project.0, &displaced)
                        .expect("displace the opened project root");
                    symlink(&external.0, &project.0)
                        .expect("replace the project path with an external alias");
                    replaced = true;
                }
            },
        )
        .expect_err("the replacement project path must never become lock authority");

        assert!(matches!(
            error,
            IndexLeaseError::LockChangedDuringAcquisition { path }
                if path == paths.permanent_lock()
        ));
        assert!(
            !external.0.join(".rem-graph").exists(),
            "namespace creation must stay relative to the opened project"
        );
        assert!(
            displaced.join(".rem-graph/index.lock").is_file(),
            "the relative create stays with the opened project capability"
        );

        std::fs::remove_file(&project.0).expect("remove replacement project alias");
        std::fs::rename(&displaced, &project.0).expect("restore project for cleanup");
    }

    #[test]
    fn initial_gitignore_never_follows_an_alias_raced_after_lock_validation() {
        let project = TempProject::new("gitignore-alias-race");
        let paths = project.paths();
        let external = project.0.with_file_name(format!(
            "rem-graph-index-lease-external-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));

        let mut installed = false;
        let lease = IndexLease::create_exclusive_with(
            &paths,
            deadline(),
            || false,
            |point| {
                if point == AcquireCheckpoint::FinalPathCorroborated && !installed {
                    symlink(&external, paths.gitignore())
                        .expect("install dangling gitignore after lock validation");
                    installed = true;
                }
            },
        )
        .expect("the index lease remains valid when optional git hygiene is refused");

        assert!(
            std::fs::symlink_metadata(paths.gitignore())
                .expect("raced alias remains")
                .file_type()
                .is_symlink()
        );
        assert!(
            !external.exists(),
            "the best-effort gitignore write must not follow the raced alias"
        );
        drop(lease);
    }

    #[test]
    fn initial_gitignore_never_follows_a_replaced_index_root() {
        let project = TempProject::new("gitignore-parent-race");
        let external = TempProject::new("gitignore-parent-external");
        let paths = project.paths();
        let displaced = project.0.join("displaced-index-root");

        let mut replaced = false;
        let lease = IndexLease::create_exclusive_with(
            &paths,
            deadline(),
            || false,
            |point| {
                if point == AcquireCheckpoint::InitialGitignoreLeaseValidated && !replaced {
                    std::fs::rename(paths.current_root(), &displaced)
                        .expect("displace the validated index root");
                    symlink(&external.0, paths.current_root())
                        .expect("replace the index root with an external alias");
                    replaced = true;
                }
            },
        )
        .expect("optional Git hygiene must not invalidate the acquired lease");

        assert!(
            !external.0.join(".gitignore").exists(),
            "a replaced index root must never redirect .gitignore creation outside the project"
        );
        drop(lease);
    }

    #[test]
    fn initial_gitignore_uses_the_opened_root_after_its_path_is_replaced() {
        let project = TempProject::new("gitignore-open-root-race");
        let external = TempProject::new("gitignore-open-root-external");
        let paths = project.paths();
        let displaced = project.0.join("displaced-open-index-root");

        let mut replaced = false;
        let lease = IndexLease::create_exclusive_with(
            &paths,
            deadline(),
            || false,
            |point| {
                if point == AcquireCheckpoint::InitialGitignoreRootOpened && !replaced {
                    std::fs::rename(paths.current_root(), &displaced)
                        .expect("displace the opened index root");
                    symlink(&external.0, paths.current_root())
                        .expect("replace the opened root path with an external alias");
                    replaced = true;
                }
            },
        )
        .expect("directory-relative Git hygiene keeps the acquired lease valid");

        assert!(
            !external.0.join(".gitignore").exists(),
            "relative creation must never follow the replacement path"
        );
        assert_eq!(
            std::fs::read(displaced.join(".gitignore")).unwrap(),
            INITIAL_GITIGNORE_BYTES,
            "the create remains bound to the directory capability that was opened"
        );
        drop(lease);
    }

    /// The sync lock held with the index lock free is an incremental sync
    /// between its shared and its exclusive hold.
    #[test]
    fn an_exclusive_lease_waits_for_the_sync_lock_and_a_shared_one_does_not() {
        let project = TempProject::new("sync-lock-held");
        let paths = project.paths();
        let short = || Instant::now() + Duration::from_millis(100);
        let lease = IndexLease::create_exclusive(&paths, deadline(), || false)
            .expect("create the namespace");
        assert!(!sync_lock_is_held(&paths.sync_lock()).unwrap());
        let sync_lock = SyncLock::acquire(&paths).expect("take the sync lock");
        drop(lease);

        assert!(sync_lock_is_held(&paths.sync_lock()).unwrap());
        assert!(matches!(
            IndexLease::acquire_exclusive_existing(&paths, short(), || false),
            Err(IndexLeaseError::TimedOut { path }) if path == paths.permanent_lock()
        ));
        drop(
            IndexLease::acquire_shared_existing(&paths, short(), || false)
                .expect("a reader does not wait for the sync lock"),
        );
        assert!(
            matches!(
                SyncLock::acquire_waiting(&paths, short(), || false),
                Err(IndexLeaseError::TimedOut { .. })
            ),
            "a second sync waits for the first"
        );

        drop(sync_lock);
        assert!(!sync_lock_is_held(&paths.sync_lock()).unwrap());
        drop(
            IndexLease::acquire_exclusive_existing(&paths, short(), || false)
                .expect("the sync lock is free again"),
        );
    }

    #[test]
    fn an_aliased_sync_lock_is_never_lock_authority() {
        let project = TempProject::new("sync-lock-alias");
        let paths = project.paths();
        drop(
            IndexLease::create_exclusive(&paths, deadline(), || false)
                .expect("create the namespace"),
        );
        let external = project.0.join("external.lock");
        std::fs::write(&external, b"external").expect("write external target");
        symlink(&external, paths.sync_lock()).expect("alias the sync lock");

        for error in [
            sync_lock_is_held(&paths.sync_lock()).expect_err("probe an alias"),
            SyncLock::acquire(&paths).expect_err("take an alias"),
            IndexLease::acquire_exclusive_existing(&paths, deadline(), || false)
                .expect_err("an exclusive lease probes the sync lock"),
        ] {
            assert!(matches!(
                error,
                IndexLeaseError::AliasedLock { path } if path == paths.sync_lock()
            ));
        }
        assert_eq!(std::fs::read(&external).unwrap(), b"external");
    }

    #[test]
    fn lockless_root_recovery_lock_not_found_is_actionable() {
        let path = PathBuf::from("/tmp/project/.rem-graph/index.lock");
        let error = IndexLeaseError::LockNotFound { path: path.clone() };
        assert_eq!(
            error.to_string(),
            format!(
                "existing index namespace has no permanent lock file at {}; a failed background daemon start can leave this stale shape. Run `rem-graph status` from the project root to classify it; only `State: missing` is safe to recover with `rem-graph init`.",
                path.display()
            )
        );
    }

    /// A namespace with its turnstile: creating a namespace makes it, and a
    /// writer of a namespace without one makes it once it holds the lock.
    fn gated_namespace(paths: &IndexPaths) {
        drop(IndexLease::create_exclusive(paths, deadline(), || false).unwrap());
        assert!(paths.gate_lock().is_file(), "creation makes the gate");
        std::fs::remove_file(paths.gate_lock()).unwrap();
        drop(IndexLease::acquire_exclusive_existing(paths, deadline(), || false).unwrap());
        assert!(
            paths.gate_lock().is_file(),
            "a writer holding the lock makes it"
        );
    }

    /// Whether a writer holds the turnstile now (a shared probe would block).
    fn gate_is_queued(paths: &IndexPaths) -> bool {
        let Ok(file) = File::open(paths.gate_lock()) else {
            return false;
        };
        match file.try_lock_shared() {
            Ok(()) => {
                let _ = file.unlock();
                false
            }
            Err(_) => true,
        }
    }

    /// A namespace to lease, and a writer thread queued at its turnstile
    /// behind the shared lease `held` (which the caller keeps).
    fn queued_writer(
        paths: &IndexPaths,
        writer_deadline: Duration,
    ) -> std::thread::JoinHandle<Result<Duration, IndexLeaseError>> {
        let writer_paths = paths.clone();
        let writer = std::thread::spawn(move || {
            let started = Instant::now();
            IndexLease::acquire_exclusive_existing(
                &writer_paths,
                Instant::now() + writer_deadline,
                || false,
            )
            .map(|_| started.elapsed())
        });
        let until = Instant::now() + Duration::from_secs(5);
        while !gate_is_queued(paths) {
            assert!(Instant::now() < until, "the writer queues at the gate");
            std::thread::sleep(Duration::from_millis(1));
        }
        writer
    }

    /// Readers whose leases overlap without a break kept an exclusive
    /// acquisition out until its deadline (S8, measure 10: a sync never ran
    /// while sessions asked every 0.2 s). Queued at the turnstile, the writer
    /// waits only for the requests already running.
    #[test]
    fn a_writer_is_not_starved_by_overlapping_readers() {
        const HOLD: Duration = Duration::from_millis(40);
        let project = TempProject::new("gate-starve");
        let paths = project.paths();
        gated_namespace(&paths);
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let readers: Vec<_> = (0..8)
            .map(|i| {
                let (paths, stop) = (paths.clone(), Arc::clone(&stop));
                std::thread::spawn(move || {
                    // Staggered, so some reader always holds the lease.
                    std::thread::sleep(HOLD / 8 * i);
                    while !stop.load(Ordering::Relaxed) {
                        let lease =
                            IndexLease::acquire_shared_existing(&paths, deadline(), || false)
                                .expect("a reader gets in after the writer");
                        std::thread::sleep(HOLD);
                        drop(lease);
                    }
                })
            })
            .collect();
        std::thread::sleep(HOLD * 2);
        let started = Instant::now();
        let lease = IndexLease::acquire_exclusive_existing(
            &paths,
            Instant::now() + Duration::from_secs(3),
            || false,
        )
        .expect("the writer gets its turn");
        let waited = started.elapsed();
        drop(lease);
        stop.store(true, Ordering::Relaxed);
        readers.into_iter().for_each(|r| r.join().unwrap());
        assert!(
            waited < HOLD * 10,
            "waited {waited:?}: bounded by the requests running when it queued"
        );
    }

    /// Syncs back to back do not keep out a writer that needs the index to
    /// itself: once it queues at the turnstile, the next sync waits for it,
    /// as a reader does, and the writer waits only for what already runs.
    #[test]
    fn a_queued_writer_is_not_passed_by_the_next_sync() {
        let project = TempProject::new("gate-sync");
        let paths = project.paths();
        gated_namespace(&paths);
        // A request still running, on its own thread (a thread holding a
        // lease never queues), keeps the queued writer waiting.
        let (held_tx, held_rx) = std::sync::mpsc::channel();
        let (end_tx, end_rx) = std::sync::mpsc::channel::<()>();
        let request_paths = paths.clone();
        let request = std::thread::spawn(move || {
            let lease = IndexLease::acquire_shared_existing(&request_paths, deadline(), || false)
                .expect("a request holds the index");
            held_tx.send(()).unwrap();
            let _ = end_rx.recv();
            drop(lease);
        });
        held_rx.recv().unwrap();
        let writer = queued_writer(&paths, Duration::from_secs(10));
        assert!(
            matches!(
                SyncLock::acquire_waiting(
                    &paths,
                    Instant::now() + Duration::from_millis(300),
                    || false
                ),
                Err(IndexLeaseError::TimedOut { .. })
            ),
            "the next sync waits for the queued writer"
        );
        end_tx.send(()).unwrap();
        request.join().unwrap();
        writer
            .join()
            .unwrap()
            .expect("the writer gets the index once the request ends");
        drop(SyncLock::acquire_waiting(&paths, deadline(), || false).expect("then the sync"));
    }

    /// A reader that never lets go holds the writer up, but not the other
    /// readers past GATE_HOLD_MAX: the writer lets them in and queues again.
    #[test]
    fn a_stuck_reader_holds_up_the_writer_but_not_every_reader() {
        let project = TempProject::new("gate-stuck");
        let paths = project.paths();
        gated_namespace(&paths);
        let stuck = IndexLease::acquire_shared_existing(&paths, deadline(), || false).unwrap();
        let reader_paths = paths.clone();
        // The stuck lease is this thread's: a reader on it would join it.
        let writer = std::thread::spawn({
            let paths = paths.clone();
            move || {
                let writer = queued_writer(&paths, GATE_HOLD_MAX + Duration::from_secs(1));
                let started = Instant::now();
                let reader = std::thread::spawn(move || {
                    IndexLease::acquire_shared_existing(&reader_paths, deadline(), || false)
                        .map(|_| started.elapsed())
                })
                .join()
                .unwrap();
                (writer.join().unwrap(), reader)
            }
        })
        .join()
        .unwrap();
        drop(stuck);
        let (writer, reader) = writer;
        assert!(
            matches!(writer, Err(IndexLeaseError::TimedOut { .. })),
            "{writer:?}"
        );
        let waited = reader.expect("a new reader gets in");
        assert!(
            waited <= GATE_HOLD_MAX + GATE_BACKOFF + Duration::from_millis(300),
            "the reader waited {waited:?}"
        );
    }

    /// A thread that holds a shared lease and asks for another (its work may
    /// wait on the second) is not queued behind a writer that waits for the
    /// first; status does not queue either.
    /// A shared lease remembers the line that asked for it, through every
    /// acquisition layer, so a long hold is reported where it was taken.
    #[test]
    fn a_shared_lease_remembers_who_took_it() {
        let project = TempProject::new("lease-site");
        let paths = project.paths();
        gated_namespace(&paths);
        let line = line!() + 1;
        let lease = IndexLease::acquire_shared_existing(&paths, deadline(), || false).unwrap();
        assert_eq!(
            (lease.inner.site.file(), lease.inner.site.line()),
            (file!(), line)
        );
    }

    #[test]
    fn a_held_reader_and_status_pass_a_queued_writer() {
        let project = TempProject::new("gate-nested");
        let paths = project.paths();
        gated_namespace(&paths);
        let short = || Instant::now() + Duration::from_millis(500);
        let first = IndexLease::acquire_shared_existing(&paths, deadline(), || false).unwrap();
        let writer = queued_writer(&paths, Duration::from_secs(5));
        drop(
            IndexLease::acquire_shared_existing(&paths, short(), || false)
                .expect("the holding thread's second lease joins its first"),
        );
        let status_paths = paths.clone();
        std::thread::spawn(move || {
            drop(
                IndexLease::acquire_shared_existing_unqueued(&status_paths, short(), || false)
                    .expect("status does not queue"),
            );
            assert!(
                matches!(
                    IndexLease::acquire_shared_existing(&status_paths, short(), || false),
                    Err(IndexLeaseError::TimedOut { .. })
                ),
                "a new reader on another thread queues behind the writer"
            );
        })
        .join()
        .unwrap();
        drop(first);
        writer.join().unwrap().expect("the writer gets its turn");
    }

    #[test]
    fn sync_lock_errors_distinguish_sync_lock_from_permanent_index_lock() {
        let sync_path = PathBuf::from("/tmp/proj/.rem-graph/sync.lock");
        let index_path = PathBuf::from("/tmp/proj/.rem-graph/index.lock");

        let sync_timeout_err = IndexLeaseError::TimedOut {
            path: sync_path.clone(),
        };
        assert!(sync_timeout_err.is_sync_lock_timeout());
        let sync_timeout = sync_timeout_err.to_string();
        assert!(
            !sync_timeout.contains("permanent index lock"),
            "sync.lock timeout must not claim permanent index lock: {sync_timeout}"
        );
        assert!(
            !sync_timeout.contains("--wait-timeout"),
            "store-layer error must remain CLI-agnostic: {sync_timeout}"
        );
        assert!(sync_timeout.contains("sync.lock"), "{sync_timeout}");

        let sync_cancel_err = IndexLeaseError::Cancelled { path: sync_path };
        assert!(!sync_cancel_err.is_sync_lock_timeout());
        let sync_cancel = sync_cancel_err.to_string();
        assert!(
            !sync_cancel.contains("permanent index lock"),
            "sync.lock cancel must not claim permanent index lock: {sync_cancel}"
        );
        assert!(sync_cancel.contains("sync.lock"), "{sync_cancel}");

        let index_timeout_err = IndexLeaseError::TimedOut {
            path: index_path.clone(),
        };
        assert!(!index_timeout_err.is_sync_lock_timeout());
        let index_timeout = index_timeout_err.to_string();
        assert!(
            index_timeout.starts_with("timed out acquiring permanent index lock "),
            "index.lock timeout wording must stay backward-compatible: {index_timeout}"
        );
        let index_cancel_err = IndexLeaseError::Cancelled { path: index_path };
        assert!(!index_cancel_err.is_sync_lock_timeout());
        let index_cancel = index_cancel_err.to_string();
        assert!(
            index_cancel.starts_with("cancelled while acquiring permanent index lock "),
            "index.lock cancel wording must stay backward-compatible: {index_cancel}"
        );
    }

    #[test]
    fn sync_lock_on_wait_fires_once_only_when_contended() {
        let project = TempProject::new("sync-lock-on-wait");
        let paths = project.paths();
        gated_namespace(&paths);

        let mut uncontended_waits = 0usize;
        let held = SyncLock::acquire_waiting_with_notify(
            &paths,
            deadline(),
            || false,
            || {
                uncontended_waits += 1;
            },
        )
        .expect("uncontended sync lock");
        assert_eq!(
            uncontended_waits, 0,
            "uncontended lock must not invoke on_wait"
        );

        let mut contended_waits = 0usize;
        let err = SyncLock::acquire_waiting_with_notify(
            &paths,
            Instant::now() + Duration::from_millis(60),
            || false,
            || contended_waits += 1,
        )
        .expect_err("contended sync lock must time out");
        assert!(matches!(err, IndexLeaseError::TimedOut { .. }));
        assert_eq!(
            contended_waits, 1,
            "contended sync lock must invoke on_wait exactly once"
        );
        drop(held);
    }

    #[test]
    fn sync_shared_lease_suppresses_long_reader_warning_without_losing_locking() {
        let project = TempProject::new("sync-lease-no-warn");
        let paths = project.paths();
        gated_namespace(&paths);

        let reader = IndexLease::acquire_shared_existing(&paths, deadline(), || false).unwrap();
        assert!(reader.inner.warn_long_hold);
        drop(reader);

        let status =
            IndexLease::acquire_shared_existing_unqueued(&paths, deadline(), || false).unwrap();
        assert!(status.inner.warn_long_hold);
        drop(status);

        let sync_lock = SyncLock::acquire(&paths).unwrap();
        let other_project = TempProject::new("sync-lease-other");
        let other_paths = other_project.paths();
        gated_namespace(&other_paths);
        assert!(
            matches!(
                IndexLease::acquire_shared_for_sync(&other_paths, &sync_lock, deadline(), || false),
                Err(IndexLeaseError::LockChangedDuringAcquisition { .. })
            ),
            "sync shared lease must reject a SyncLock belonging to another namespace"
        );

        let sync_lease =
            IndexLease::acquire_shared_for_sync(&paths, &sync_lock, deadline(), || false).unwrap();
        assert!(sync_lease.is_shared());
        assert!(
            !sync_lease.inner.warn_long_hold,
            "sync shared lease must not warn as a long-held reader"
        );
        assert!(
            holds_shared(&paths.permanent_lock()),
            "sync shared lease must still track per-thread shared holds"
        );
        assert!(
            matches!(
                IndexLease::acquire_exclusive_existing(
                    &paths,
                    Instant::now() + Duration::from_millis(40),
                    || false,
                ),
                Err(IndexLeaseError::TimedOut { .. })
            ),
            "sync shared lease must still exclude exclusive writers"
        );
        drop(sync_lease);
        drop(sync_lock);
        assert!(!holds_shared(&paths.permanent_lock()));
    }
}
