use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rem_graph_core::IndexPaths;
use rusqlite::config::DbConfig;
use rusqlite::{Connection, OpenFlags, OptionalExtension};

use crate::index_lease::SyncLock;
use crate::migrations;
use crate::{
    CURRENT_EXTRACTION_VERSION, EXTRACTION_VERSION_KEY, ExtractionStatus, IndexLease,
    IndexLeaseError, IndexLeaseValidationError, classify,
};

/// Why a `Current` state slot could not be corroborated against the SQLite
/// extraction stamp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtractionStampIssue {
    /// The store-owned metadata key is absent.
    Missing,
    /// The stored value is not a canonical decimal `u64`.
    Malformed { found: String },
    /// The stored decimal version differs from this binary's version.
    Mismatch { expected: u64, found: u64 },
}

impl std::fmt::Display for ExtractionStampIssue {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => write!(
                formatter,
                "metadata key {EXTRACTION_VERSION_KEY:?} is missing"
            ),
            Self::Malformed { found } => write!(
                formatter,
                "metadata key {EXTRACTION_VERSION_KEY:?} is not a decimal extraction version: {found:?}"
            ),
            Self::Mismatch { expected, found } => write!(
                formatter,
                "metadata key {EXTRACTION_VERSION_KEY:?} records extraction version {found}, expected {expected}"
            ),
        }
    }
}

/// Explicit authorization requested from [`Store::open_for_write`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreWritePurpose {
    /// Mutate an already-current, corroborated database.
    CurrentMutation,
    /// Retain exclusive authority for a later destructive full rebuild or
    /// explicit init recovery. This slice does not perform that rebuild.
    FullRebuild,
    /// One incremental sync that must CLASSIFY BEFORE MUTATING A ROW. A
    /// corroborated `Current` namespace is opened for ordinary incremental
    /// mutation; `Missing`, `Outdated`, and a recoverable `Building` instead
    /// return the lease-retaining full-rebuild authorization so the caller
    /// escalates to a forced migration under the SAME exclusive lease. An
    /// interrupted-`uninit` namespace stays reserved for an explicit `init`.
    IncrementalSync,
    /// Retain exclusive authority for a new uninit or an interrupted-uninit
    /// continuation. Only `Current`, recoverable `Building`, or
    /// `Uninitialized` may issue this capability.
    UninitContinuation,
}

impl std::fmt::Display for StoreWritePurpose {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::CurrentMutation => "current mutation",
            Self::FullRebuild => "full rebuild",
            Self::IncrementalSync => "incremental sync",
            Self::UninitContinuation => "uninit continuation",
        })
    }
}

/// Opaque exclusive capability returned when state requires a later lifecycle
/// operation rather than an immediate SQLite open.
#[derive(Debug)]
pub struct StoreWriteAuthorization {
    pub(crate) status: ExtractionStatus,
    pub(crate) purpose: StoreWritePurpose,
    pub(crate) lease: IndexLease,
}

impl StoreWriteAuthorization {
    /// The under-lease state that authorized this lifecycle operation.
    #[must_use]
    pub fn status(&self) -> &ExtractionStatus {
        &self.status
    }

    /// The narrow lifecycle purpose this capability authorizes.
    #[must_use]
    pub fn purpose(&self) -> StoreWritePurpose {
        self.purpose
    }

    /// Whether the opaque authorization still owns an exclusive lease.
    #[must_use]
    pub fn retains_exclusive_lease(&self) -> bool {
        self.lease.is_exclusive()
    }

    /// Clone the retained capability for a lifecycle operation this
    /// authorization already authorizes. A clone NEVER unlocks (only the final
    /// owner does), so handing one to the rebuild layer keeps the ONE outer
    /// exclusive lease alive instead of releasing and reacquiring it.
    pub(crate) fn clone_lease(&self) -> IndexLease {
        self.lease.clone()
    }
}

/// Result of a state-gated writer open.
#[derive(Debug)]
pub enum StoreWriteOpen {
    /// A corroborated Current database is open for ordinary mutation.
    Current(Box<Store>),
    /// SQLite was not opened; a later full-rebuild API must consume this opaque
    /// authorization while its exclusive lease remains alive.
    FullRebuildRequired(StoreWriteAuthorization),
    /// SQLite was not opened; a later uninit-continuation API must consume this
    /// opaque authorization while its exclusive lease remains alive.
    UninitContinuation(StoreWriteAuthorization),
}

/// Typed status probe returned by [`Store::open_for_status`].
#[derive(Debug)]
pub struct StoreStatusOpen {
    /// Stable state observed under a shared lease. `None` means an exclusive
    /// holder prevented a stable observation before the bounded deadline.
    pub status: Option<ExtractionStatus>,
    /// `true` only when shared acquisition timed out behind a writer.
    pub rebuilding: bool,
    store: Option<Store>,
}

impl StoreStatusOpen {
    /// The retained read-only Store used to corroborate a Current state.
    #[must_use]
    pub fn store(&self) -> Option<&Store> {
        self.store.as_ref()
    }

    /// Consume this probe and return its retained read-only Store, if Current.
    #[must_use]
    pub fn into_store(self) -> Option<Store> {
        self.store
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(
        "cannot open the index as layer {layer}: {reason}; run `rem-graph init --parent <worktree>` here again"
    )]
    LayerRejected { layer: i64, reason: String },
    #[error(
        "the index in {store} has no layer for branch {branch}; run `rem-graph init --parent` in this worktree"
    )]
    NoLayerForBranch { store: PathBuf, branch: String },
    #[error(
        "{project} is the layer of {branch} in the shared index in {store}; `{operation}` would replace or remove every layer's data, so it runs only in the root worktree"
    )]
    ChildLayerRejected {
        project: PathBuf,
        store: PathBuf,
        branch: String,
        operation: &'static str,
    },
    #[error("cannot create a child layer: layer {layer}: {reason}")]
    ParentLayerRejected { layer: i64, reason: String },
    /// A layer that cannot be removed: the root, or a layer others pin.
    #[error("cannot remove the layer of {branch}: {reason}")]
    LayerRemovalRefused { branch: String, reason: String },
    /// `rem-graph sync --reanchor` refused before writing anything.
    #[error("cannot re-anchor: layer {layer}: {reason}")]
    ReanchorRefused { layer: i64, reason: String },
    #[error(
        "the index in {store} has child layer(s) {layers} of other worktrees; `{operation}` would remove their data. {remedy}"
    )]
    ChildLayersExist {
        store: PathBuf,
        layers: String,
        operation: &'static str,
        remedy: &'static str,
    },
    #[error("failed to create database directory {path}: {source}")]
    CreateDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to open SQLite database {path}: {source}")]
    Open {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("failed to configure SQLite pragmas for {path}: {source}")]
    Configure {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("failed to initialize or migrate SQLite schema for {path}: {source}")]
    Migrate {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error(transparent)]
    Lease(#[from] IndexLeaseError),
    #[error(transparent)]
    LeaseValidation(#[from] IndexLeaseValidationError),
    #[error("state-gated Store open rejected index state {status}")]
    StateRejected { status: ExtractionStatus },
    #[error("{purpose} is not authorized for index state {status}")]
    WritePurposeRejected {
        purpose: StoreWritePurpose,
        status: ExtractionStatus,
    },
    #[error(
        "state is missing but a database artifact already exists at {path}; run `rem-graph init` for the project to replace it"
    )]
    MissingStateWithDatabase { path: PathBuf },
    #[error("index state {status} exists without its permanent lock at {path}")]
    StateWithoutPermanentLock {
        status: ExtractionStatus,
        path: PathBuf,
    },
    #[error(
        "Current index state is blocked by the uninitialized tombstone at {path}; run `rem-graph init` to rebuild the index"
    )]
    CurrentTombstoned { path: PathBuf },
    #[error("Current index state has no SQLite database at {path}")]
    CurrentDatabaseMissing { path: PathBuf },
    #[error("failed to inspect database artifact {path}: {source}")]
    InspectArtifact {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read extraction stamp from SQLite database {path}: {source}")]
    ReadExtractionStamp {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("SQLite database {path} has an invalid extraction stamp: {issue}")]
    InvalidExtractionStamp {
        path: PathBuf,
        issue: ExtractionStampIssue,
    },
    #[error("only a state-gated write Store may stamp the extraction version")]
    StampNotAuthorized,
    #[error("only a state-gated write Store may be closed as a rebuild finalizer")]
    CloseNotAuthorized,
    #[error("failed to close the final SQLite connection for {path}: {source}")]
    Close {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("failed to checkpoint the SQLite write-ahead log for {path}: {source}")]
    CheckpointWal {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("failed to {step} the sync transaction on SQLite database {path}: {source}")]
    SyncTransaction {
        path: PathBuf,
        step: &'static str,
        #[source]
        source: rusqlite::Error,
    },
    /// SQLite rolled the sync's transaction back on its own (a full disk, an
    /// I/O error): none of its writes were published.
    #[error(
        "the sync transaction on SQLite database {path} was rolled back by SQLite after an earlier error; nothing of the sync was published"
    )]
    SyncTransactionLost { path: PathBuf },
    /// A sync asked to commit before it ended its epoch
    /// ([`Store::finish_epoch`]); nothing of it was published.
    #[error(
        "the sync on SQLite database {path} did not end its epoch before it committed; nothing of the sync was published"
    )]
    SyncEpochOpen { path: PathBuf },
    #[error("write-ahead log {path} still holds {remaining} bytes after a truncating checkpoint")]
    WalNotFolded { path: PathBuf, remaining: u64 },
    #[error("failed to remove the checkpointed SQLite sidecar {path}: {source}")]
    RemoveSidecar {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to stamp extraction version in SQLite database {path}: {source}")]
    StampExtractionVersion {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
}

pub type Result<T> = std::result::Result<T, StoreError>;

#[derive(Debug)]
pub struct Store {
    // Field order is protocol behavior: Rust drops fields in declaration order,
    // so both SQLite connections close before the final retained lease owner
    // can unlock.
    pub(crate) conn: Connection,
    path: PathBuf,
    snapshot_generation: u64,
    access: StoreAccess,
    guarded_paths: Option<IndexPaths>,
    lease: Option<IndexLease>,
    /// An incremental sync's Store opened by [`Store::open_for_sync`]: the
    /// sync lock it holds beside its shared lease, released after both.
    sync_lock: Option<SyncLock>,
    /// The layer this Store reads and writes (1 = root): a child worktree's
    /// is the layer of its branch, found when the lens is built.
    layer: i64,
    /// The working epoch of the sync this Store writes, if it is one.
    epoch: Option<EpochRun>,
    /// The one transaction of the incremental sync this Store writes, if it
    /// is one.
    sync_tx: Option<SyncTx>,
}

/// What `Store::layer_epochs` reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerEpochs {
    pub epoch: i64,
    pub children: i64,
    /// `(branch, pin, epoch)` of each ancestor, nearest first.
    pub pins: Vec<(Option<String>, i64, i64)>,
}

/// One layer of the store, as [`Store::layers`] reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerInfo {
    pub id: i64,
    /// `refs/heads/...`; `None` for the root.
    pub branch: Option<String>,
    pub parent: Option<i64>,
    /// The worktree last seen with the branch checked out (`None` for the
    /// root, whose worktree holds the store).
    pub worktree: Option<String>,
    pub epoch: i64,
    /// `active`, or `removing` while a stopped removal is unfinished.
    pub status: String,
    /// The commit its last sync indexed clean, recorded while it is pinned.
    pub head: Option<String>,
    /// Another layer pins it.
    pub pinned: bool,
    /// Files it holds itself (live rows of its own).
    pub own_files: i64,
    /// Its pin on each ancestor, nearest first.
    pub pins: Vec<LayerPin>,
}

/// The files one layer changes against what its parents show it, as paths.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayerChanges {
    /// Files only this layer has.
    pub added: Vec<String>,
    /// Files this layer holds its own version of, over a parent's.
    pub modified: Vec<String>,
    /// A parent's files this layer hides.
    pub deleted: Vec<String>,
}

/// A layer's pin on one ancestor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerPin {
    pub ancestor: i64,
    pub pin: i64,
}

/// One sync's working epoch, and what tells whether it changed the layer's
/// content: every row SQLite changed on this connection since the lens was
/// built (`total_changes`, triggers included), less the writes that are not
/// content, which the Store functions making them count in `private`.
/// Forgetting to count a new kind of private write only moves the epoch when
/// it need not (a needless rebuild of what depends on it), never leaves it
/// still after the content changed.
#[derive(Debug)]
struct EpochRun {
    working: i64,
    baseline: u64,
    private: std::sync::atomic::AtomicU64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StoreAccess {
    Legacy,
    StateRead,
    StateWrite,
}

impl Store {
    /// Process-local ordering for snapshot-backed caches. Readers sample the
    /// clock before pinning SQLite; each cache retains its own invalidation fence.
    pub fn snapshot_generation(&self) -> u64 {
        self.snapshot_generation
    }

    /// Recheck a destructive segment cleanup against committed state, not
    /// the potentially older snapshot that triggered it.
    pub fn has_current_child_layers(&self) -> Result<bool> {
        let conn = open_read_snapshot(self.path())?;
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM main.layers WHERE id <> ?1 AND status = 'active')",
            [crate::lens::ROOT],
            |row| row.get(0),
        )
        .map_err(|source| StoreError::Open {
            path: self.path.clone(),
            source,
        })
    }

    pub fn advance_snapshot_generation() -> u64 {
        SNAPSHOT_GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1
    }

    pub fn open(db_path: &Path) -> Result<Self> {
        let snapshot_generation = snapshot_generation();
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| StoreError::CreateDir {
                path: parent.to_path_buf(),
                source,
            })?;
        }

        let mut conn = Connection::open(db_path).map_err(|source| StoreError::Open {
            path: db_path.to_path_buf(),
            source,
        })?;

        migrations::configure_auto_vacuum_for_fresh_db(&conn).map_err(|source| {
            StoreError::Configure {
                path: db_path.to_path_buf(),
                source,
            }
        })?;

        configure_connection(&mut conn).map_err(|source| StoreError::Configure {
            path: db_path.to_path_buf(),
            source,
        })?;

        migrations::ensure_schema_and_migrations(&mut conn).map_err(|source| {
            StoreError::Migrate {
                path: db_path.to_path_buf(),
                source,
            }
        })?;
        let (layer, ..) = open_lens(&conn, None, crate::lens::LensMode::Write, db_path)?;

        Ok(Self {
            snapshot_generation,
            conn,
            path: db_path.to_path_buf(),
            access: StoreAccess::Legacy,
            guarded_paths: None,
            lease: None,
            sync_lock: None,
            layer,
            epoch: None,
            sync_tx: None,
        })
    }

    /// Open the database at `db_path` as `layer` with the lens `mode`,
    /// outside the state protocol: for tests that drive several layers of
    /// one store. A [`crate::LensMode::Sync`] Store ends its epoch with
    /// [`Self::finish_epoch`].
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn open_layer(db_path: &Path, layer: i64, mode: crate::lens::LensMode) -> Result<Self> {
        let snapshot_generation = snapshot_generation();
        let sql = |source| StoreError::Configure {
            path: db_path.to_path_buf(),
            source,
        };
        let mut conn = Connection::open(db_path).map_err(|source| StoreError::Open {
            path: db_path.to_path_buf(),
            source,
        })?;
        configure_connection(&mut conn).map_err(sql)?;
        let working = crate::lens::install(&conn, layer, mode).map_err(|error| match error {
            crate::lens::LensError::Sql(source) => sql(source),
            crate::lens::LensError::Layer { layer, reason } => {
                StoreError::LayerRejected { layer, reason }
            }
        })?;
        let epoch = working.map(|working| EpochRun {
            working,
            baseline: conn.total_changes(),
            private: 0.into(),
        });
        Ok(Self {
            snapshot_generation,
            conn,
            path: db_path.to_path_buf(),
            access: StoreAccess::Legacy,
            guarded_paths: None,
            lease: None,
            sync_lock: None,
            layer,
            epoch,
            sync_tx: None,
        })
    }

    /// Classify only the two fixed state slots. This never opens SQLite and
    /// never creates or mutates a filesystem entry.
    #[must_use]
    pub fn extraction_status(paths: &IndexPaths) -> ExtractionStatus {
        classify(paths).status().clone()
    }

    /// Acquire and retain a bounded shared lease, require Current state, and
    /// corroborate the existing database through a read-only/no-create SQLite
    /// handle and the exact current extraction stamp.
    #[track_caller]
    pub fn open_for_read(
        paths: &IndexPaths,
        deadline: Instant,
        cancelled: impl FnMut() -> bool,
    ) -> Result<Self> {
        let lease = match IndexLease::acquire_shared_existing(paths, deadline, cancelled) {
            Ok(lease) => lease,
            Err(IndexLeaseError::LockNotFound { .. }) => {
                return Err(lockless_state_error(paths)?);
            }
            Err(error) => return Err(StoreError::Lease(error)),
        };
        let status = Self::extraction_status(paths);
        reject_missing_database_artifacts(paths, &status)?;
        if status != ExtractionStatus::Current {
            return Err(StoreError::StateRejected { status });
        }
        open_current_read_only(paths, lease)
    }

    /// Probe status under a short shared lease. Contention is status data rather
    /// than an error and never opens SQLite. Non-Current states are reported
    /// without SQLite; Current is corroborated through [`Self::open_for_read`]'s
    /// exact read-only path while retaining the same acquired lease.
    #[track_caller]
    pub fn open_for_status(
        paths: &IndexPaths,
        deadline: Instant,
        cancelled: impl FnMut() -> bool,
    ) -> Result<StoreStatusOpen> {
        let lease = match IndexLease::acquire_shared_existing_unqueued(paths, deadline, cancelled) {
            Ok(lease) => lease,
            Err(IndexLeaseError::TimedOut { .. }) => {
                return Ok(StoreStatusOpen {
                    status: None,
                    rebuilding: true,
                    store: None,
                });
            }
            Err(IndexLeaseError::LockNotFound { .. }) => {
                let status = Self::extraction_status(paths);
                if status == ExtractionStatus::Missing {
                    reject_missing_database_artifacts(paths, &status)?;
                    return Ok(StoreStatusOpen {
                        status: Some(status),
                        rebuilding: false,
                        store: None,
                    });
                }
                if matches!(
                    status,
                    ExtractionStatus::Future { .. } | ExtractionStatus::Corrupt { .. }
                ) {
                    return Err(StoreError::StateRejected { status });
                }
                return Err(StoreError::StateWithoutPermanentLock {
                    status,
                    path: paths.permanent_lock(),
                });
            }
            Err(error) => return Err(StoreError::Lease(error)),
        };

        let status = Self::extraction_status(paths);
        reject_missing_database_artifacts(paths, &status)?;
        let store = if status == ExtractionStatus::Current {
            Some(open_current_read_only(paths, lease)?)
        } else {
            drop(lease);
            None
        };
        Ok(StoreStatusOpen {
            status: Some(status),
            rebuilding: false,
            store,
        })
    }

    /// Validate one already-held exclusive lease immediately, classify under
    /// it, and either open a corroborated Current DB or return an opaque,
    /// lease-retaining authorization for a later lifecycle operation.
    pub fn open_for_write(
        paths: &IndexPaths,
        lease: IndexLease,
        purpose: StoreWritePurpose,
    ) -> Result<StoreWriteOpen> {
        Self::open_for_write_with(paths, lease, purpose, || {})
    }

    /// Open an incremental sync of a `Current` store without taking the index
    /// to itself: under a shared lease, so readers keep reading while it runs
    /// and it never waits for one, and under the sync lock, so it is the only
    /// sync. Its writes are one transaction ([`StoreWritePurpose::IncrementalSync`])
    /// that [`Self::finish_current_mutation`] commits, which is when readers
    /// that open after it see them, all at once.
    ///
    /// `Ok(None)` when this path does not apply, the locks released: no
    /// namespace yet, a state other than `Current`, or a schema a migration
    /// must move first. The caller then takes the exclusive lease and asks
    /// [`Self::open_for_write`], which rebuilds or migrates. A `Current` store
    /// that a reader would refuse (a tombstone, no database, another
    /// extraction version) is refused the same way here.
    pub fn open_for_sync(
        paths: &IndexPaths,
        deadline: Instant,
        mut cancelled: impl FnMut() -> bool,
    ) -> Result<Option<Box<Self>>> {
        let snapshot_generation = snapshot_generation();
        // Nothing is touched, `sync.lock` not even created, for a namespace
        // this path does not serve; the state is read again under the lease.
        if !paths.permanent_lock().is_file()
            || Self::extraction_status(paths) != ExtractionStatus::Current
        {
            return Ok(None);
        }
        let waiting = Instant::now();
        let sync_lock = SyncLock::acquire_waiting(paths, deadline, &mut cancelled)?;
        let acquired = Instant::now();
        tracing::debug!(target: "sync_phase", project = %paths.project().display(), phase = "wait", us = acquired.duration_since(waiting).as_micros() as u64);
        let lease = IndexLease::acquire_shared_existing(paths, deadline, cancelled)?;
        if Self::extraction_status(paths) != ExtractionStatus::Current {
            return Ok(None);
        }
        drop(corroborate_current_database(paths)?);
        let db_path = paths.current_db();
        let mut conn = Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(|source| StoreError::Open {
                path: db_path.clone(),
                source,
            })?;
        let configure = |source| StoreError::Configure {
            path: db_path.clone(),
            source,
        };
        configure_connection(&mut conn).map_err(configure)?;
        if !migrations::is_current_schema(&conn).map_err(configure)? {
            return Ok(None);
        }
        let sync_tx = SyncTx::begin(&mut conn, &db_path)?;
        let (layer, working) =
            open_lens(&conn, Some(paths), crate::lens::LensMode::Sync, &db_path)?;
        let epoch = working.map(|working| EpochRun {
            working,
            baseline: conn.total_changes(),
            private: 0.into(),
        });
        tracing::debug!(target: "sync_phase", project = %paths.project().display(), phase = "open", us = acquired.elapsed().as_micros() as u64);
        Ok(Some(Box::new(Self {
            snapshot_generation,
            conn,
            path: db_path,
            access: StoreAccess::StateWrite,
            guarded_paths: Some(paths.clone()),
            lease: Some(lease),
            sync_lock: Some(sync_lock),
            layer,
            epoch,
            sync_tx: Some(sync_tx),
        })))
    }

    /// Authorize the destructive rebuild used only by an explicit `init` retry.
    /// Unlike an ordinary reindex, this narrow recovery surface may accept a
    /// fully corroborated `Current` database whose tombstone remains after the
    /// prior finalizer published Current but failed to remove that tombstone.
    /// The namespace is still not readable until the explicit retry completes.
    /// A copied project's all-`OwnerMismatch` slots are normalized to `Missing`
    /// by `crate::rebuild` under the same lease before this gate; this function
    /// itself never accepts a `Corrupt` classification.
    pub(crate) fn open_for_explicit_init_rebuild(
        paths: &IndexPaths,
        lease: IndexLease,
    ) -> Result<StoreWriteOpen> {
        Self::open_for_write_with_options(
            paths,
            lease,
            StoreWritePurpose::FullRebuild,
            true,
            true,
            || {},
        )
    }

    fn open_for_write_with(
        paths: &IndexPaths,
        lease: IndexLease,
        purpose: StoreWritePurpose,
        before_write_open: impl FnOnce(),
    ) -> Result<StoreWriteOpen> {
        Self::open_for_write_with_options(paths, lease, purpose, false, false, before_write_open)
    }

    fn open_for_write_with_options(
        paths: &IndexPaths,
        lease: IndexLease,
        purpose: StoreWritePurpose,
        allow_current_tombstone: bool,
        allow_missing_database_artifacts: bool,
        before_write_open: impl FnOnce(),
    ) -> Result<StoreWriteOpen> {
        lease.validate_exclusive(paths)?;
        let status = Self::extraction_status(paths);
        // A child layer only ever changes rows of a Current store. Every other
        // outcome of this gate hands out the authority to rebuild or remove it.
        if status != ExtractionStatus::Current
            || matches!(
                purpose,
                StoreWritePurpose::FullRebuild | StoreWritePurpose::UninitContinuation
            )
        {
            Self::refuse_in_child_layer(paths, "rebuild or uninit")?;
        }
        // Every Corrupt classification that reaches this gate is refused. The
        // explicit-init OwnerMismatch-only normalization, when applicable, has
        // already removed every mismatched present slot under this same lease,
        // so it reaches this gate as Missing rather than weakening this rule.
        if matches!(
            status,
            ExtractionStatus::Future { .. } | ExtractionStatus::Corrupt { .. }
        ) {
            return Err(StoreError::StateRejected { status });
        }
        if status == ExtractionStatus::Missing
            && !allow_missing_database_artifacts
            && let Some(path) = first_existing_database_artifact(paths)?
        {
            return Err(StoreError::MissingStateWithDatabase { path });
        }

        match purpose {
            StoreWritePurpose::CurrentMutation | StoreWritePurpose::IncrementalSync
                if status == ExtractionStatus::Current =>
            {
                // Corroborate through a separate read-only handle before any
                // write-capable setup can alter pragmas.
                drop(corroborate_current_database(paths)?);
                before_write_open();
                // The fixed lock path may be replaced after classification and
                // read-only corroboration. Revalidate the exact held handle at
                // the latest checkpoint, immediately before the first
                // write-capable SQLite open.
                lease.validate_exclusive(paths)?;
                let db_path = paths.current_db();
                let mut conn =
                    Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_WRITE)
                        .map_err(|source| StoreError::Open {
                            path: db_path.clone(),
                            source,
                        })?;
                configure_connection(&mut conn).map_err(|source| StoreError::Configure {
                    path: db_path.clone(),
                    source,
                })?;
                // Refuses a schema below the layered store before the first
                // write. Such an index has an older extraction version too, so
                // it is `Outdated`, not `Current`, and never reaches this open.
                migrations::ensure_schema_and_migrations(&mut conn).map_err(|source| {
                    StoreError::Migrate {
                        path: db_path.clone(),
                        source,
                    }
                })?;
                // A sync is one transaction, from its lens (which marks the
                // layer mid-sync) to `finish_current_mutation`.
                let snapshot_generation = snapshot_generation();
                let sync_tx = (purpose == StoreWritePurpose::IncrementalSync)
                    .then(|| SyncTx::begin(&mut conn, &db_path))
                    .transpose()?;
                // Only a sync versions its writes: it is the one writer that
                // ends its epoch (`finish_epoch`).
                let mode = if purpose == StoreWritePurpose::IncrementalSync {
                    crate::lens::LensMode::Sync
                } else {
                    crate::lens::LensMode::Write
                };
                let (layer, working) = open_lens(&conn, Some(paths), mode, &db_path)?;
                let epoch = working.map(|working| EpochRun {
                    working,
                    baseline: conn.total_changes(),
                    private: 0.into(),
                });
                Ok(StoreWriteOpen::Current(Box::new(Self {
                    snapshot_generation,
                    conn,
                    path: db_path,
                    access: StoreAccess::StateWrite,
                    guarded_paths: Some(paths.clone()),
                    lease: Some(lease),
                    sync_lock: None,
                    layer,
                    epoch,
                    sync_tx,
                })))
            }
            // Frozen plan lines 557-565: an incremental sync classifies BEFORE
            // row mutation. A namespace that is not a corroborated Current
            // cannot be updated file-by-file, so Missing / Outdated / a
            // recoverable Building escalate to a forced full migration through
            // the SAME retained exclusive lease. Future/Corrupt were already
            // refused above, and `Uninitialized` falls through to the catch-all
            // rejection because only an explicit `init` may rebuild it.
            StoreWritePurpose::IncrementalSync
                if matches!(
                    status,
                    ExtractionStatus::Missing
                        | ExtractionStatus::Outdated { .. }
                        | ExtractionStatus::Building { .. }
                ) =>
            {
                Ok(StoreWriteOpen::FullRebuildRequired(
                    StoreWriteAuthorization {
                        status,
                        purpose,
                        lease,
                    },
                ))
            }
            StoreWritePurpose::FullRebuild => {
                if status == ExtractionStatus::Current {
                    drop(corroborate_current_database_with(
                        paths,
                        allow_current_tombstone,
                    )?);
                }
                Ok(StoreWriteOpen::FullRebuildRequired(
                    StoreWriteAuthorization {
                        status,
                        purpose,
                        lease,
                    },
                ))
            }
            StoreWritePurpose::UninitContinuation
                if matches!(
                    status,
                    ExtractionStatus::Current
                        | ExtractionStatus::Building { .. }
                        | ExtractionStatus::Uninitialized
                        | ExtractionStatus::Outdated { .. }
                ) =>
            {
                if status == ExtractionStatus::Current {
                    drop(corroborate_current_database(paths)?);
                }
                Ok(StoreWriteOpen::UninitContinuation(
                    StoreWriteAuthorization {
                        status,
                        purpose,
                        lease,
                    },
                ))
            }
            _ => Err(StoreError::WritePurposeRejected { purpose, status }),
        }
    }

    /// Open the fresh, write-capable target of an in-progress destructive
    /// rebuild under a clone of the caller's already-validated exclusive lease.
    ///
    /// The caller (`crate::rebuild`) has already published `phase=building` and
    /// removed the previous database files, so this deliberately CREATES the
    /// database and runs schema setup. It is not a state-classifying entry point:
    /// classification happened once, before publication, in
    /// [`Self::open_for_write`].
    pub(crate) fn open_rebuild_target_with(
        paths: &IndexPaths,
        lease: &IndexLease,
        before_open: impl FnOnce(),
    ) -> Result<Self> {
        let db_path = paths.current_db();
        // `IndexLease::create_exclusive` created the root for an initial
        // namespace, while existing acquisition proved it already existed. Do
        // not insert filesystem work between this immediate capability check and
        // SQLite's write-capable open.
        before_open();
        lease.validate_exclusive(paths)?;
        let mut conn = Connection::open(&db_path).map_err(|source| StoreError::Open {
            path: db_path.clone(),
            source,
        })?;
        lease.validate_exclusive(paths)?;
        migrations::configure_auto_vacuum_for_fresh_db(&conn).map_err(|source| {
            StoreError::Configure {
                path: db_path.clone(),
                source,
            }
        })?;
        configure_connection_for_rebuild(&mut conn, paths, lease, &db_path)?;
        lease.validate_exclusive(paths)?;
        migrations::ensure_schema_and_migrations(&mut conn).map_err(|source| {
            StoreError::Migrate {
                path: db_path.clone(),
                source,
            }
        })?;
        // A rebuild always builds the root layer (`refuse_in_child_layer`).
        let snapshot_generation = snapshot_generation();
        let (layer, ..) = open_lens(&conn, None, crate::lens::LensMode::Write, &db_path)?;
        Ok(Self {
            snapshot_generation,
            conn,
            path: db_path,
            access: StoreAccess::StateWrite,
            guarded_paths: Some(paths.clone()),
            lease: Some(lease.clone()),
            sync_lock: None,
            layer,
            epoch: None,
            sync_tx: None,
        })
    }

    /// Explicit fallible completion of ONE state-gated incremental mutation of a
    /// `Current` namespace: commit a sync's transaction (see `SyncTx`), fold
    /// the write-ahead log back into the main database file, then close the
    /// final SQLite connection (which releases this Store's lease clone last).
    /// The namespace stays `Current` throughout: an incremental sync
    /// republishes no state.
    ///
    /// The checkpoint is best-effort by SQLite's own contract: a reader's
    /// snapshot can leave the log un-truncated, which is reported as busy
    /// rather than as an error. Any genuine failure propagates.
    pub fn finish_current_mutation(mut self) -> Result<()> {
        if let Some(sync_tx) = &self.sync_tx {
            let start = Instant::now();
            sync_tx.commit(&mut self.conn, &self.path, self.epoch.is_some())?;
            if let Some(paths) = &self.guarded_paths {
                tracing::debug!(target: "sync_phase", project = %paths.project().display(), phase = "commit", us = start.elapsed().as_micros() as u64);
            }
        }
        if self.sync_lock.is_some() {
            return self.finish_shared_sync();
        }
        self.validate_state_write_authority()?;
        self.checkpoint_wal_truncate()?;
        self.close()
    }

    /// End a sync [`Self::open_for_sync`] opened, once it has committed (or
    /// rolled back): fold the log into the database file without waiting for
    /// any reader, and close. With no reader open the log is folded whole and
    /// emptied; an open snapshot stops the checkpoint at the frames it still
    /// needs, the log keeps the rest for a later checkpoint, and readers read
    /// it through.
    fn finish_shared_sync(self) -> Result<()> {
        let start = Instant::now();
        let path = self.path.clone();
        let checkpoint = |source| StoreError::CheckpointWal {
            path: path.clone(),
            source,
        };
        self.conn.busy_timeout(Duration::ZERO).map_err(checkpoint)?;
        // `(busy, frames in the log, frames folded)`.
        match self
            .conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            }) {
            Ok((busy, log, folded)) if busy != 0 || folded < log => {
                report_unfolded_log(&path, log - folded);
            }
            Ok(_) => {}
            Err(error) if error.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) => {
                report_unfolded_log(&path, -1);
            }
            Err(error) => return Err(checkpoint(error)),
        }
        if let Some(paths) = &self.guarded_paths {
            tracing::debug!(target: "sync_phase", project = %paths.project().display(), phase = "checkpoint", us = start.elapsed().as_micros() as u64);
        }
        let Self {
            conn,
            lease,
            sync_lock,
            ..
        } = self;
        conn.close()
            .map_err(|(_conn, source)| StoreError::Close { path, source })?;
        drop(lease);
        drop(sync_lock);
        if let Some(paths) = &self.guarded_paths {
            tracing::debug!(target: "sync_phase", project = %paths.project().display(), phase = "release");
        }
        Ok(())
    }

    /// The scope of one store write. A sync's writes are parts of its one
    /// transaction (see [`TxScope`]): a write that fails takes the sync with
    /// it. Any other Store's write is a transaction of its own.
    pub(crate) fn write_scope(&self) -> rusqlite::Result<TxScope<'_>> {
        if self.sync_tx.is_some() {
            TxScope::in_sync(&self.conn)
        } else {
            TxScope::write(&self.conn)
        }
    }

    /// Whether SQLite rolled this sync's transaction back on its own: every
    /// write the sync still makes fails, and its end reports
    /// [`StoreError::SyncTransactionLost`], so a pass that tolerates the
    /// failure of one file's write stops at once instead.
    #[must_use]
    pub fn sync_transaction_lost(&self) -> bool {
        self.sync_tx
            .as_ref()
            .is_some_and(|sync_tx| !sync_tx.rolled_back() && self.conn.is_autocommit())
    }

    /// Undo every write of the sync transaction, which then publishes
    /// nothing; a no-op for a Store that is not a sync.
    pub fn roll_back_sync_transaction(&self) -> Result<()> {
        self.sync_tx
            .as_ref()
            .map_or(Ok(()), |sync_tx| sync_tx.roll_back(&self.conn, &self.path))
    }

    /// Whether this Store is a sync [`Self::open_for_sync`] opened: it
    /// writes under a shared lease and the sync lock.
    #[must_use]
    pub fn is_shared_sync(&self) -> bool {
        self.sync_lock.is_some()
    }

    /// Fold the write-ahead log back into the main database file and truncate the
    /// `-wal` sidecar. Used by the rebuild finalizer, so a published namespace
    /// starts with every commit, the extraction stamp included, in its main
    /// file.
    pub(crate) fn checkpoint_wal_truncate(&self) -> Result<()> {
        self.validate_state_write_authority()?;
        self.conn
            .pragma_update(None, "wal_checkpoint", "TRUNCATE")
            .map_err(|source| StoreError::CheckpointWal {
                path: self.path.clone(),
                source,
            })
    }

    /// Explicitly close the final SQLite connection of a state-gated writer,
    /// propagating any close failure instead of discarding it in `Drop`. The
    /// retained lease clone is released only after the connection is closed.
    ///
    /// Lease validation and SQLite close are necessarily separate API calls:
    /// neither portable `std` nor SQLite exposes an atomic check-and-close
    /// primitive. "Immediately before" therefore means that this method inserts
    /// no other operation between the last capability validation and
    /// [`Connection::close`]; it does not claim portable atomicity.
    pub(crate) fn close(self) -> Result<()> {
        if self.access != StoreAccess::StateWrite {
            return Err(StoreError::CloseNotAuthorized);
        }
        // Closing a WAL connection may checkpoint or remove sidecars. Treat it
        // as a finalization mutation boundary, not as an authority-free drop.
        self.validate_state_write_authority()?;
        let Self {
            conn,
            path,
            access: _,
            snapshot_generation: _,
            guarded_paths: _,
            lease,
            sync_lock: _,
            layer: _,
            epoch: _,
            sync_tx: _,
        } = self;
        conn.close().map_err(|(_conn, source)| StoreError::Close {
            path: path.clone(),
            source,
        })?;
        // Explicit ordering: the lease clone is dropped only once no SQLite
        // handle for this namespace remains open in this process.
        drop(lease);
        Ok(())
    }

    /// Write the store-owned extraction metadata key and exact current decimal
    /// value. Read/status/legacy Stores are rejected before SQL execution.
    pub fn stamp_extraction_version(&self) -> Result<usize> {
        self.validate_state_write_authority()
            .map_err(|error| match error {
                StoreError::CloseNotAuthorized => StoreError::StampNotAuthorized,
                other => other,
            })?;
        self.set_project_metadata(
            EXTRACTION_VERSION_KEY,
            &CURRENT_EXTRACTION_VERSION.to_string(),
        )
        .map_err(|source| StoreError::StampExtractionVersion {
            path: self.path.clone(),
            source,
        })
    }

    pub(crate) fn validate_state_write_authority(&self) -> Result<()> {
        if self.access != StoreAccess::StateWrite || self.lease.is_none() {
            return Err(StoreError::CloseNotAuthorized);
        }
        let paths = self
            .guarded_paths
            .as_ref()
            .expect("state-gated write Store always retains its IndexPaths");
        self.lease
            .as_ref()
            .expect("state-gated write Store always retains its lease")
            .validate_exclusive(paths)?;
        Ok(())
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Return the native `-wal` sidecar size without opening SQLite. A missing
    /// sidecar is zero; every other filesystem inspection error remains typed.
    pub fn wal_size_bytes_for_path(db_path: &Path) -> Result<u64> {
        let wal = database_sidecar_path(db_path, "-wal");
        Ok(artifact_len(&wal)?.unwrap_or(0))
    }

    /// A child layer shares its root worktree's database. An operation that
    /// replaces or removes that database (rebuild, uninit) is the root's alone.
    pub(crate) fn refuse_in_child_layer(paths: &IndexPaths, operation: &'static str) -> Result<()> {
        if !paths.is_child_layer() {
            return Ok(());
        }
        Err(StoreError::ChildLayerRejected {
            project: paths.project().to_path_buf(),
            store: paths.current_root().to_path_buf(),
            branch: paths.branch().unwrap_or_default().to_string(),
            operation,
        })
    }

    /// Refuse `operation`, which replaces or removes the store, while the store
    /// has active child layers. Runs under the exclusive lease the operation
    /// already holds, so no child is created in between.
    ///
    /// A database that cannot be read, or predates the layered schema, has no
    /// child a reader could still open (the lens refuses it), so it has none.
    pub(crate) fn refuse_with_child_layers(
        paths: &IndexPaths,
        operation: &'static str,
        remedy: &'static str,
    ) -> Result<()> {
        let layers = active_child_layers(&paths.current_db());
        if layers.is_empty() {
            return Ok(());
        }
        Err(StoreError::ChildLayersExist {
            store: paths.current_root().to_path_buf(),
            layers: layers
                .iter()
                .map(|(branch, worktree)| {
                    let branch = branch.strip_prefix("refs/heads/").unwrap_or(branch);
                    match worktree {
                        Some(worktree) => format!("{branch} ({worktree})"),
                        None => branch.to_string(),
                    }
                })
                .collect::<Vec<_>>()
                .join(", "),
            operation,
            remedy,
        })
    }

    /// Add a child layer of `parent` for `branch` (`refs/heads/...`), checked
    /// out at `worktree`, or return the one it already has (design G1). This
    /// Store must be a state-gated writer of a Current store: it holds the
    /// exclusive lease, so no sync of the chain runs while the layer is pinned.
    pub fn create_child_layer(&self, branch: &str, worktree: &Path, parent: i64) -> Result<i64> {
        self.validate_state_write_authority()?;
        crate::lens::create_child_layer(&self.conn, branch, worktree, parent).map_err(|error| {
            match error {
                crate::lens::LensError::Sql(source) => StoreError::Configure {
                    path: self.path.clone(),
                    source,
                },
                crate::lens::LensError::Layer { layer, reason } => {
                    StoreError::ParentLayerRejected { layer, reason }
                }
            }
        })
    }

    /// Remove the layer of `branch` (`refs/heads/...`) from this store (design
    /// S4, G6), and collect the dead rows of its ancestors that only it kept.
    /// Returns the removed layer's id. This Store must be a state-gated
    /// writer: removing a layer holds the exclusive lease, so no reader opens
    /// a layer half removed, and a layer left `removing` by a stopped run is
    /// refused by every lens until [`Self::finish_removals`] ends it.
    ///
    /// Refused for the root and for a layer another layer pins.
    pub fn remove_layer(&self, branch: &str) -> Result<i64> {
        // A shared sync holds the sync lock instead: no other writer runs,
        // and readers see none of this until the sync commits.
        if self.sync_lock.is_none() {
            self.validate_state_write_authority()?;
        }
        let sql = |source| StoreError::Configure {
            path: self.path.clone(),
            source,
        };
        let layer = crate::lens::branch_layer(&self.conn, branch)
            .map_err(sql)?
            .ok_or_else(|| StoreError::NoLayerForBranch {
                store: self
                    .path
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_default(),
                branch: branch.to_string(),
            })?;
        // Not content of the layer this Store writes: no epoch moves.
        self.private_write(|| {
            let ancestors = crate::lens::remove_layer(&self.conn, layer)?;
            for ancestor in ancestors {
                crate::lens::gc_dead_rows(&self.conn, ancestor)?;
            }
            Ok(())
        })
        .map_err(|error| match error {
            crate::lens::LensError::Sql(source) => sql(source),
            crate::lens::LensError::Layer { reason, .. } => StoreError::LayerRemovalRefused {
                branch: branch
                    .strip_prefix("refs/heads/")
                    .unwrap_or(branch)
                    .to_string(),
                reason,
            },
        })?;
        Ok(layer)
    }

    /// Every layer of the store, root first, as `rem-graph layers` and the
    /// removal of lost branches read them.
    pub fn layers(&self) -> Result<Vec<LayerInfo>> {
        let sql = |source| StoreError::Configure {
            path: self.path.clone(),
            source,
        };
        let mut layers: Vec<LayerInfo> = self
            .conn
            .prepare(
                "SELECT l.id, l.branch, l.parent_id, l.worktree, l.epoch, \
                   l.status, l.head, \
                   EXISTS (SELECT 1 FROM main.layer_lens v WHERE v.ancestor = l.id), \
                   (SELECT count(*) FROM main.l_files f \
                     WHERE (f.layer <> 1 OR f.died IS NOT NULL) AND f.layer = l.id \
                     AND f.died IS NULL) \
                 FROM main.layers l ORDER BY l.id",
            )
            .and_then(|mut stmt| {
                stmt.query_map([], |r| {
                    Ok(LayerInfo {
                        id: r.get(0)?,
                        branch: r.get(1)?,
                        parent: r.get(2)?,
                        worktree: r.get(3)?,
                        epoch: r.get(4)?,
                        status: r.get(5)?,
                        head: r.get(6)?,
                        pinned: r.get(7)?,
                        own_files: r.get(8)?,
                        pins: Vec::new(),
                    })
                })?
                .collect::<rusqlite::Result<_>>()
            })
            .map_err(sql)?;
        let mut pins = self
            .conn
            .prepare("SELECT layer, ancestor, pin FROM main.layer_lens ORDER BY layer, depth")
            .map_err(sql)?;
        let rows = pins
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get(1)?, r.get(2)?)))
            .map_err(sql)?;
        for row in rows {
            let (id, ancestor, pin) = row.map_err(sql)?;
            // `layers` is ordered by id, so the layer is found by binary search.
            if let Ok(at) = layers.binary_search_by_key(&id, |layer| layer.id) {
                layers[at].pins.push(LayerPin { ancestor, pin });
            }
        }
        Ok(layers)
    }

    /// The dead rows of `ancestor` that a pin at `pin` sees: what
    /// re-anchoring the pinning layer would let go, unless another pin sees
    /// them too. One range count per fact table over its `*_nonbase` index,
    /// so only `rem-graph layers` asks for it; [`Self::layers`] stays cheap
    /// enough for the root's sync and `init --parent`.
    pub fn kept_dead_rows(&self, ancestor: i64, pin: i64) -> Result<i64> {
        crate::lens::physical_tables()
            .iter()
            .map(|phys| {
                self.conn.query_row(
                    &format!(
                        "SELECT count(*) FROM main.{phys} \
                         WHERE (layer <> 1 OR died IS NOT NULL) AND layer = ?1 \
                         AND died IS NOT NULL AND born <= ?2 AND died > ?2"
                    ),
                    [ancestor, pin],
                    |r| r.get::<_, i64>(0),
                )
            })
            .sum::<rusqlite::Result<i64>>()
            .map_err(|source| StoreError::Configure {
                path: self.path.clone(),
                source,
            })
    }

    /// The files `layer` changes against its parents: its own live file rows,
    /// and the ancestor file rows it hides (`hidden`, table code 3). A file in
    /// both is modified, only in the first added, only in the second deleted.
    /// Empty for the root, which hides nothing.
    pub fn layer_changes(&self, layer: i64) -> Result<LayerChanges> {
        let sql = |source| StoreError::Configure {
            path: self.path.clone(),
            source,
        };
        let paths = |query: &str| -> Result<std::collections::BTreeSet<String>> {
            self.conn
                .prepare(query)
                .and_then(|mut stmt| {
                    stmt.query_map([layer], |r| r.get::<_, String>(0))?
                        .collect::<rusqlite::Result<_>>()
                })
                .map_err(sql)
        };
        let own =
            paths("SELECT path FROM main.l_files WHERE layer = ?1 AND died IS NULL AND ?1 <> 1")?;
        let hidden = paths(
            "SELECT f.path FROM main.hidden h JOIN main.l_files f ON f.rid = h.rid \
             WHERE h.tbl = 3 AND h.layer = ?1 AND h.died IS NULL",
        )?;
        Ok(LayerChanges {
            added: own.difference(&hidden).cloned().collect(),
            modified: own.intersection(&hidden).cloned().collect(),
            deleted: hidden.difference(&own).cloned().collect(),
        })
    }

    /// Finish removing every layer a stopped run left `removing`; returns
    /// their branches. Needs the same exclusive lease as [`Self::remove_layer`].
    pub fn finish_removals(&self) -> Result<Vec<String>> {
        let branches: Vec<String> = self
            .conn
            .prepare("SELECT branch FROM main.layers WHERE status = 'removing' ORDER BY id")
            .and_then(|mut stmt| {
                stmt.query_map([], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()
            })
            .map_err(|source| StoreError::Configure {
                path: self.path.clone(),
                source,
            })?;
        for branch in &branches {
            self.remove_layer(branch)?;
        }
        Ok(branches)
    }

    /// The layer of `branch` (`refs/heads/...`) in this store, if it has one.
    pub fn branch_layer(&self, branch: &str) -> Result<Option<i64>> {
        crate::lens::branch_layer(&self.conn, branch).map_err(|source| StoreError::Configure {
            path: self.path.clone(),
            source,
        })
    }

    /// This Store's layer: its epoch, whether a sync of it is unfinished, how
    /// many active children it has, and each ancestor it reads as
    /// `(branch, pin, epoch)` (the branch `None` for the root), nearest first.
    pub fn layer_epochs(&self) -> Result<LayerEpochs> {
        let sql = |source| StoreError::Configure {
            path: self.path.clone(),
            source,
        };
        let (epoch, children) = self
            .conn
            .query_row(
                "SELECT epoch, (SELECT count(*) FROM main.layers c \
                   WHERE c.parent_id = l.id AND c.status = 'active') \
                 FROM main.layers l WHERE id = ?1",
                [self.layer],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(sql)?;
        let pins = self
            .conn
            .prepare(
                "SELECT a.branch, v.pin, a.epoch FROM main.layer_lens v \
                 JOIN main.layers a ON a.id = v.ancestor WHERE v.layer = ?1 ORDER BY v.depth",
            )
            .and_then(|mut stmt| {
                stmt.query_map([self.layer], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .collect::<rusqlite::Result<Vec<_>>>()
            })
            .map_err(sql)?;
        Ok(LayerEpochs {
            epoch,
            children,
            pins,
        })
    }

    /// For the child layer `paths` works as: its pin on its parent, the
    /// parent's epoch, and the commit the parent last indexed clean
    /// (`layers.head`), which tell whether re-anchoring is due. `None` for a
    /// root, a layer the store does not have, and a store that cannot be
    /// read. Read without a lease, like [`Self::has_child_layers`]: a hint, never
    /// what a write relies on.
    #[must_use]
    pub fn reanchor_inputs(paths: &IndexPaths) -> Option<(i64, i64, Option<String>)> {
        let branch = paths.branch()?;
        let db = paths.current_db();
        if !db.is_file() {
            return None;
        }
        let conn = open_hint_snapshot(&db).ok()?;
        conn.query_row(
            "SELECT v.pin, p.epoch, p.head FROM layers l \
             JOIN layer_lens v ON v.layer = l.id AND v.ancestor = l.parent_id \
             JOIN layers p ON p.id = l.parent_id \
             WHERE l.branch = ?1 AND l.status = 'active'",
            [branch],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ok()
    }

    /// Whether the store `paths` names has an active child layer. Read
    /// without a lease: `layers` changes only in a mutation that folds its log.
    #[must_use]
    pub fn has_child_layers(paths: &IndexPaths) -> bool {
        !active_child_layers(&paths.current_db()).is_empty()
    }

    /// Layer this Store works as in the shared store (1 = root).
    #[must_use]
    pub fn layer(&self) -> i64 {
        self.layer
    }

    /// Whether a layer of the store pins this Store's layer: only then is
    /// the commit a sync indexed (`layers.head`) worth finding out.
    pub fn is_pinned(&self) -> Result<bool> {
        self.conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM main.layer_lens WHERE ancestor = ?1)",
                [self.layer],
                |r| r.get(0),
            )
            .map_err(|source| StoreError::Configure {
                path: self.path.clone(),
                source,
            })
    }

    /// Re-anchor this sync's layer on its parent as it now is (design S4,
    /// G4): the layer becomes what `init --parent` would make, under its own
    /// id, and the full sync that follows writes only what the branch changes
    /// against the parent's current epoch. Call it first in the sync's body:
    /// a reader then sees the layer go from its old anchor to the new one when
    /// the sync's one transaction commits.
    ///
    /// Refused for the root; the refusal fails the sync, which then writes
    /// nothing.
    pub fn reanchor(&mut self) -> Result<()> {
        let sql = |path: &Path| {
            let path = path.to_path_buf();
            move |source| StoreError::Configure { path, source }
        };
        let Some(run) = &self.epoch else {
            return Err(StoreError::LayerRejected {
                layer: self.layer,
                reason: "only a sync resets a layer".to_string(),
            });
        };
        // A refusal fails the sync, whose rollback takes its mark back.
        if let Err(error) = crate::lens::reset_layer(&self.conn, self.layer, run.working) {
            return Err(match error {
                crate::lens::LensError::Sql(source) => sql(&self.path)(source),
                crate::lens::LensError::Layer { layer, reason } => {
                    StoreError::ReanchorRefused { layer, reason }
                }
            });
        }
        crate::lens::uninstall(&self.conn).map_err(sql(&self.path))?;
        crate::lens::reinstall_sync(&self.conn, self.layer, run.working).map_err(|error| {
            match error {
                crate::lens::LensError::Sql(source) => sql(&self.path)(source),
                crate::lens::LensError::Layer { layer, reason } => {
                    StoreError::LayerRejected { layer, reason }
                }
            }
        })?;
        Ok(())
    }

    /// This Store's layer and its ancestors, nearest first: the layers whose
    /// dead rows re-anchoring it may leave unseen, as its pins on them move.
    /// [`Self::collect_dead_rows`] each after the re-anchoring sync.
    pub fn lineage(&self) -> Result<Vec<i64>> {
        let mut layers = vec![self.layer];
        let mut stmt = self
            .conn
            .prepare("SELECT ancestor FROM main.layer_lens WHERE layer = ?1 ORDER BY depth")
            .map_err(|source| StoreError::Configure {
                path: self.path.clone(),
                source,
            })?;
        let ancestors = stmt
            .query_map([self.layer], |r| r.get(0))
            .and_then(|rows| rows.collect::<rusqlite::Result<Vec<i64>>>())
            .map_err(|source| StoreError::Configure {
                path: self.path.clone(),
                source,
            })?;
        layers.extend(ancestors);
        Ok(layers)
    }

    /// Delete the dead rows of `layer` no pin on it sees any more (design S4,
    /// G5); returns how many went. Not a change of any layer's content: what
    /// every layer sees stays the same, so no epoch moves.
    pub fn collect_dead_rows(&self, layer: i64) -> Result<usize> {
        self.private_write(|| crate::lens::gc_dead_rows(&self.conn, layer))
            .map_err(|source| StoreError::Configure {
                path: self.path.clone(),
                source,
            })
    }

    /// Run `write`, a write that is not content of the layer (its worktree
    /// state, a file's stat), so that it does not move the layer's epoch.
    pub(crate) fn private_write<R>(&self, write: impl FnOnce() -> R) -> R {
        let Some(run) = &self.epoch else {
            return write();
        };
        let before = self.conn.total_changes();
        let result = write();
        run.private.fetch_add(
            self.conn.total_changes() - before,
            std::sync::atomic::Ordering::Relaxed,
        );
        result
    }

    /// End this sync's working epoch: the layer is no longer mid-sync, and
    /// moves to the working epoch if the sync changed its content. Returns
    /// whether it moved. Call it only after every write of a sync that
    /// succeeded (the chunk pass included), in its transaction; a sync that
    /// failed rolls its mark back with the rest of its writes. A no-op for a
    /// Store that is not a sync's.
    ///
    /// `head` is the commit the sync indexed when its worktree was clean
    /// (`None` otherwise, or when nobody asks: see [`Self::is_pinned`]); it
    /// is recorded as `layers.head`, which a child compares with its own
    /// history to tell whether re-anchoring is due.
    pub fn finish_epoch(&mut self, head: Option<&str>) -> Result<bool> {
        let Some(run) = self.epoch.take() else {
            return Ok(false);
        };
        let private = run.private.load(std::sync::atomic::Ordering::Relaxed);
        let moved = self.conn.total_changes() - run.baseline > private;
        self.conn
            .execute(
                "UPDATE main.layers SET working_epoch = NULL, head = ?4, \
                 epoch = CASE WHEN ?2 THEN ?3 ELSE epoch END WHERE id = ?1",
                rusqlite::params![self.layer, moved, run.working, head],
            )
            .map(drop)
            .map_err(|source| StoreError::Configure {
                path: self.path.clone(),
                source,
            })?;
        Ok(moved)
    }

    pub fn schema_version(&self) -> rusqlite::Result<i64> {
        migrations::get_current_version(&self.conn)
    }
}

/// The daemon region of the layer `paths` works as (ARCHITECT 4.1): the
/// branch of the nearest layer at or above it named `buffer/<f>`, or `None`
/// for the root region (the root worktree, and every layer not under a
/// buffer). By name, not by shape: whether a branch has children changes over
/// time, its name does not.
///
/// Read like [`active_child_layers`], without a lease: `layers` only changes
/// in a mutation that folds its log, and a reader that raced one is told
/// `WrongRegion` by the daemon and asks again.
pub fn daemon_region(paths: &IndexPaths) -> Result<Option<String>> {
    let Some(branch) = paths.branch() else {
        return Ok(None);
    };
    let db = paths.current_db();
    let conn = open_hint_snapshot(&db)?;
    crate::lens::region_head(&conn, branch)
        .map_err(|source| StoreError::Configure {
            path: db.clone(),
            source,
        })?
        .ok_or_else(|| StoreError::NoLayerForBranch {
            store: paths.current_root().to_path_buf(),
            branch: branch.to_string(),
        })
}

/// Branches and worktree paths of the active child layers in the store at `db`;
/// empty when there is no readable layered store there (a schema 11 store,
/// which lacks the branch column, never had a child).
///
/// Read without a lease of its own ([`open_hint_snapshot`]).
fn active_child_layers(db: &Path) -> Vec<(String, Option<String>)> {
    if !db.is_file() {
        return Vec::new();
    }
    let Ok(conn) = open_hint_snapshot(db) else {
        return Vec::new();
    };
    let ids = conn
        .prepare(
            "SELECT branch, worktree FROM layers WHERE id <> ?1 AND status = 'active' ORDER BY id",
        )
        .and_then(|mut stmt| {
            stmt.query_map([crate::lens::ROOT], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()
        });
    ids.unwrap_or_default()
}

/// Put the lens of the layer `paths` works as (the root layer without
/// `paths`, or for a root worktree; a child worktree's is the layer of the
/// branch it has checked out) on `conn`, and return that layer: every table
/// name the queries use is a TEMP view of this connection (see `lens.rs`). A
/// writable open of a child records the worktree as the one its layer is
/// checked out in.
fn open_lens(
    conn: &Connection,
    paths: Option<&IndexPaths>,
    mode: crate::lens::LensMode,
    db_path: &Path,
) -> Result<(i64, Option<i64>)> {
    let writable = mode != crate::lens::LensMode::Read;
    let sql = |source| StoreError::Configure {
        path: db_path.to_path_buf(),
        source,
    };
    let child = paths.and_then(|paths| paths.branch().map(|branch| (paths, branch)));
    let layer = match child {
        None => crate::lens::ROOT,
        Some((paths, branch)) => crate::lens::branch_layer(conn, branch)
            .map_err(sql)?
            .ok_or_else(|| StoreError::NoLayerForBranch {
                store: paths.current_root().to_path_buf(),
                branch: branch.to_string(),
            })?,
    };
    let working = crate::lens::install(conn, layer, mode).map_err(|error| match error {
        crate::lens::LensError::Sql(source) => sql(source),
        crate::lens::LensError::Layer { layer, reason } => {
            StoreError::LayerRejected { layer, reason }
        }
    })?;
    if writable && let Some((paths, _)) = child {
        conn.execute(
            "UPDATE main.layers SET worktree = ?2 WHERE id = ?1 AND worktree IS NOT ?2",
            rusqlite::params![layer, paths.project().to_string_lossy()],
        )
        .map_err(sql)?;
    }
    Ok((layer, working))
}

static SNAPSHOT_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn snapshot_generation() -> u64 {
    SNAPSHOT_GENERATION.load(std::sync::atomic::Ordering::SeqCst)
}

fn open_current_read_only(paths: &IndexPaths, lease: IndexLease) -> Result<Store> {
    let snapshot_generation = snapshot_generation();
    let conn = corroborate_current_database(paths)?;
    let (layer, ..) = open_lens(
        &conn,
        Some(paths),
        crate::lens::LensMode::Read,
        &paths.current_db(),
    )?;
    Ok(Store {
        snapshot_generation,
        layer,
        conn,
        path: paths.current_db(),
        access: StoreAccess::StateRead,
        guarded_paths: Some(paths.clone()),
        lease: Some(lease),
        sync_lock: None,
        epoch: None,
        sync_tx: None,
    })
}

fn corroborate_current_database(paths: &IndexPaths) -> Result<Connection> {
    corroborate_current_database_with(paths, false)
}

/// Corroborate a `Current` namespace: its database is there, no tombstone
/// stands beside it (unless `allow_tombstone`), and the snapshot it opens at
/// records the current extraction version. Returns the connection, pinned at
/// that snapshot ([`open_read_snapshot`]). The log's sidecars say nothing
/// about it: SQLite reads a live or a dead writer's log alike, and a
/// half-done checkpoint never shows through a snapshot.
fn corroborate_current_database_with(
    paths: &IndexPaths,
    allow_tombstone: bool,
) -> Result<Connection> {
    let db_path = paths.current_db();
    if !allow_tombstone && artifact_exists(&paths.tombstone())? {
        return Err(StoreError::CurrentTombstoned {
            path: paths.tombstone(),
        });
    }
    if !artifact_exists(&db_path)? {
        return Err(StoreError::CurrentDatabaseMissing { path: db_path });
    }
    let conn = open_read_snapshot(&db_path)?;
    let stamp = conn
        .query_row(
            "SELECT value FROM l_project_metadata WHERE key = ?1 AND layer = 1 AND died IS NULL",
            [EXTRACTION_VERSION_KEY],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|source| StoreError::ReadExtractionStamp {
            path: db_path.clone(),
            source,
        })?;
    validate_extraction_stamp(&db_path, stamp)?;
    Ok(conn)
}

/// Report a sync's checkpoint that a reader's snapshot stopped short of
/// folding `frames` frames (`-1`: not known). It is routine, and the next
/// sync's checkpoint folds them, so it is a debug line; but readers whose
/// snapshots overlap without a break keep the log from ever starting over,
/// so once the log outgrows `journal_size_limit` it is a warning, with the
/// size, since nothing but readers letting go shrinks it.
fn report_unfolded_log(db: &Path, frames: i64) {
    let wal = database_sidecar_path(db, "-wal");
    let bytes = std::fs::metadata(&wal).map_or(0, |meta| meta.len());
    if bytes > crate::queries::wal_valve_threshold_bytes() {
        tracing::warn!(
            wal = %wal.display(),
            bytes,
            frames,
            "readers' snapshots keep the write-ahead log from folding; it grows until they let go"
        );
    } else {
        tracing::debug!(wal = %wal.display(), bytes, frames, "a reader's snapshot stopped the sync's checkpoint");
    }
}

/// The one transaction an incremental sync's writes make (`BEGIN IMMEDIATE`),
/// from its lens to [`Store::finish_current_mutation`].
///
/// A sync publishes once, at its end, or not at all. SQLite may roll a
/// transaction back on its own after `SQLITE_FULL`, `SQLITE_IOERR` or
/// `SQLITE_NOMEM` (<https://sqlite.org/lang_transaction.html>); the
/// connection is then in autocommit, and every write after it would commit
/// on its own, publishing the rest of the sync piecemeal. So while the
/// transaction is open a commit hook turns every commit but the final one
/// into a rollback (the write fails with `SQLITE_CONSTRAINT_COMMITHOOK`), and
/// the end refuses a transaction that is gone: the sync fails, nothing of it
/// is visible, and the watcher syncs its paths again.
#[derive(Debug)]
struct SyncTx {
    /// Set only by [`Self::commit`], just before its `COMMIT`.
    publish: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// The sync chose to undo its writes ([`Self::roll_back`]).
    rolled_back: std::sync::atomic::AtomicBool,
}

impl SyncTx {
    fn begin(conn: &mut Connection, path: &Path) -> Result<Self> {
        let step = |step| {
            move |source| StoreError::SyncTransaction {
                path: path.to_path_buf(),
                step,
                source,
            }
        };
        let publish = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let allowed = std::sync::Arc::clone(&publish);
        conn.commit_hook(Some(move || {
            !allowed.load(std::sync::atomic::Ordering::Acquire)
        }))
        .map_err(step("guard"))?;
        conn.execute_batch("BEGIN IMMEDIATE")
            .map_err(step("begin"))?;
        Ok(Self {
            publish,
            rolled_back: false.into(),
        })
    }

    fn rolled_back(&self) -> bool {
        self.rolled_back.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Publish every write of the sync at once. Refused when the transaction
    /// is gone without the sync having rolled it back, and while the sync's
    /// epoch is open: committed with its mark, the layer would stay mid-sync
    /// for good.
    fn commit(&self, conn: &mut Connection, path: &Path, epoch_open: bool) -> Result<()> {
        if self.rolled_back() {
            return Ok(());
        }
        if conn.is_autocommit() {
            return Err(StoreError::SyncTransactionLost {
                path: path.to_path_buf(),
            });
        }
        if epoch_open {
            return Err(StoreError::SyncEpochOpen {
                path: path.to_path_buf(),
            });
        }
        self.publish
            .store(true, std::sync::atomic::Ordering::Release);
        let committed = conn.execute_batch("COMMIT");
        // The guard has done its job; nothing commits on this connection
        // after the sync but its checkpoint, which is no commit.
        let _ = conn.commit_hook(None::<fn() -> bool>);
        committed.map_err(|source| StoreError::SyncTransaction {
            path: path.to_path_buf(),
            step: "commit",
            source,
        })
    }

    fn roll_back(&self, conn: &Connection, path: &Path) -> Result<()> {
        self.rolled_back
            .store(true, std::sync::atomic::Ordering::Release);
        if conn.is_autocommit() {
            // SQLite already rolled it back.
            return Ok(());
        }
        conn.execute_batch("ROLLBACK")
            .map_err(|source| StoreError::SyncTransaction {
                path: path.to_path_buf(),
                step: "roll back",
                source,
            })
    }
}

/// Open `db_path` read-only at one snapshot: a read transaction begun and
/// pinned before the caller reads anything, kept until the connection closes.
///
/// The reader reads SQLite's write-ahead log like any WAL reader, so a sync
/// commits, and the log is checkpointed, without waiting for it: a checkpoint
/// never moves past a page a live snapshot still needs. Everything the caller
/// reads through the connection (the extraction stamp, the lens, every query)
/// is that one snapshot. It needs `-wal` and `-shm` to exist, or to be
/// creatable; without write access to them SQLite reads the log through a
/// private copy of its index, still at one snapshot.
fn open_read_snapshot(db_path: &Path) -> Result<Connection> {
    let open = |source| StoreError::Open {
        path: db_path.to_path_buf(),
        source,
    };
    let uri = read_only_file_uri(db_path)
        .ok_or_else(|| open(rusqlite::Error::InvalidPath(db_path.to_path_buf())))?;
    let conn = Connection::open_with_flags(
        uri,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(open)?;
    // A writer recovering the log's index holds it for a moment.
    conn.busy_timeout(Duration::from_secs(5)).map_err(open)?;
    conn.execute_batch("BEGIN DEFERRED").map_err(open)?;
    conn.query_row("SELECT count(*) FROM main.sqlite_schema", [], |row| {
        row.get::<_, i64>(0)
    })
    .map_err(open)?;
    Ok(conn)
}

/// Open `db_path` read-only for a read without a lease (a hint, never what a
/// write relies on) that creates no file: a read the namespace's state has
/// not been checked for leaves no sidecar behind.
///
/// With a `-wal` beside the database, which every writer leaves behind
/// (`keep_sidecars_on_close`), read at one snapshot through it
/// ([`open_read_snapshot`]): SQLite's locks keep a checkpoint from rewriting
/// a page the snapshot reads. An empty log is no exception, since a sync may
/// commit and fold its log into the file while the hint reads; only a lock
/// keeps that read whole. Without a `-wal`, no writer has opened the database
/// since it was built: read the file alone (`immutable`).
fn open_hint_snapshot(db_path: &Path) -> Result<Connection> {
    if artifact_exists(&database_sidecar_path(db_path, "-wal"))? {
        return open_read_snapshot(db_path);
    }
    let open = |source| StoreError::Open {
        path: db_path.to_path_buf(),
        source,
    };
    let uri = read_only_file_uri(db_path)
        .ok_or_else(|| open(rusqlite::Error::InvalidPath(db_path.to_path_buf())))?;
    Connection::open_with_flags(
        format!("{uri}&immutable=1"),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(open)
}

/// `db_path` as a read-only SQLite URI (<https://sqlite.org/uri.html>):
/// every byte outside `A-Za-z0-9-._~/:` is percent-encoded, so `?`, `#`, `%`
/// and spaces in a path stay part of it. Windows separators become `/` and a
/// drive gets its leading `/`. `None` for a path a URI cannot name (a Windows
/// path that is not Unicode, or a UNC share): the open fails closed.
pub(crate) fn read_only_file_uri(db_path: &Path) -> Option<String> {
    #[cfg(unix)]
    let path: Vec<u8> = {
        use std::os::unix::ffi::OsStrExt;
        db_path.as_os_str().as_bytes().to_vec()
    };
    #[cfg(not(unix))]
    let path: Vec<u8> = {
        let raw = db_path.to_str()?;
        // Keep a canonical local drive's verbatim spelling. Percent-encoding
        // its backslashes passes the original filename to the Windows VFS
        // without turning the namespace prefix into a URI authority.
        #[cfg(windows)]
        if matches!(db_path.components().next(), Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::VerbatimDisk(_)))
        {
            return Some(encode_read_only_uri(raw.as_bytes()));
        }
        let text = raw.replace('\\', "/");
        if text.starts_with("//") {
            return None;
        }
        let drive = text.as_bytes().get(1) == Some(&b':');
        if drive { format!("/{text}") } else { text }.into_bytes()
    };
    Some(encode_read_only_uri(&path))
}

fn encode_read_only_uri(path: &[u8]) -> String {
    let mut encoded = String::with_capacity(path.len() + 32);
    for &byte in path {
        if byte.is_ascii_alphanumeric() || b"-._~/:".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    let authority = if encoded.starts_with('/') { "//" } else { "" };
    format!("file:{authority}{encoded}?mode=ro")
}

#[cfg(windows)]
#[test]
fn canonical_drive_uri_preserves_namespace_but_shares_are_refused() {
    assert_eq!(
        read_only_file_uri(Path::new(r"\\?\C:\index dir\graph.db")).as_deref(),
        Some("file:%5C%5C%3F%5CC:%5Cindex%20dir%5Cgraph.db?mode=ro")
    );
    for path in [
        r"\\server\share\db",
        r"\\?\UNC\server\share\db",
        r"\\.\device",
    ] {
        assert!(read_only_file_uri(Path::new(path)).is_none());
    }
}

fn validate_extraction_stamp(db_path: &Path, stamp: Option<String>) -> Result<()> {
    let Some(stamp) = stamp else {
        return Err(StoreError::InvalidExtractionStamp {
            path: db_path.to_path_buf(),
            issue: ExtractionStampIssue::Missing,
        });
    };
    let built = stamp
        .parse::<u64>()
        .map_err(|_| StoreError::InvalidExtractionStamp {
            path: db_path.to_path_buf(),
            issue: ExtractionStampIssue::Malformed {
                found: stamp.clone(),
            },
        })?;
    if built.to_string() != stamp {
        return Err(StoreError::InvalidExtractionStamp {
            path: db_path.to_path_buf(),
            issue: ExtractionStampIssue::Malformed { found: stamp },
        });
    }
    if built != CURRENT_EXTRACTION_VERSION {
        return Err(StoreError::InvalidExtractionStamp {
            path: db_path.to_path_buf(),
            issue: ExtractionStampIssue::Mismatch {
                expected: CURRENT_EXTRACTION_VERSION,
                found: built,
            },
        });
    }
    Ok(())
}

pub(crate) fn first_existing_database_artifact(paths: &IndexPaths) -> Result<Option<PathBuf>> {
    let db = paths.current_db();
    let mut artifacts = vec![db.clone()];
    artifacts.push(database_sidecar_path(&db, "-wal"));
    artifacts.push(database_sidecar_path(&db, "-shm"));
    for path in artifacts {
        match std::fs::symlink_metadata(&path) {
            Ok(_) => return Ok(Some(path)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => return Err(StoreError::InspectArtifact { path, source }),
        }
    }
    Ok(None)
}

/// Append SQLite's sidecar suffix to the native database pathname without a
/// Unicode rendering round-trip, so both Unix byte paths and Windows wide paths
/// stay lossless.
///
/// Every sidecar path in this module MUST come from here. `Path::display()`
/// replaces each byte that is not valid UTF-8 with U+FFFD, so a sidecar name
/// built from that rendering points at a DIFFERENT file: a hint would read the
/// database alone while a committed `-wal` sat beside it, missing every row
/// that lives only in that log, and a rebuild would leave the old log beside
/// the new database.
pub(crate) fn database_sidecar_path(db: &Path, suffix: &str) -> PathBuf {
    let mut native = db.as_os_str().to_os_string();
    native.push(suffix);
    PathBuf::from(native)
}

fn artifact_len(path: &Path) -> Result<Option<u64>> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata.len())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(StoreError::InspectArtifact {
            path: path.to_path_buf(),
            source,
        }),
    }
}

fn reject_missing_database_artifacts(paths: &IndexPaths, status: &ExtractionStatus) -> Result<()> {
    if status == &ExtractionStatus::Missing
        && let Some(path) = first_existing_database_artifact(paths)?
    {
        return Err(StoreError::MissingStateWithDatabase { path });
    }
    Ok(())
}

fn lockless_state_error(paths: &IndexPaths) -> Result<StoreError> {
    let status = Store::extraction_status(paths);
    if status == ExtractionStatus::Missing {
        reject_missing_database_artifacts(paths, &status)?;
        return Ok(StoreError::StateRejected { status });
    }
    if matches!(
        status,
        ExtractionStatus::Future { .. } | ExtractionStatus::Corrupt { .. }
    ) {
        return Ok(StoreError::StateRejected { status });
    }
    Ok(StoreError::StateWithoutPermanentLock {
        status,
        path: paths.permanent_lock(),
    })
}

fn artifact_exists(path: &Path) -> Result<bool> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(source) => Err(StoreError::InspectArtifact {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Every explicit transaction of a write-capable connection begins
/// `IMMEDIATE`, taking SQLite's write lock at `BEGIN`. A `DEFERRED` one that
/// reads before it writes cannot wait for another writer: once a writer holds
/// the lock or has committed past its snapshot, SQLite fails the write at once
/// (`SQLITE_BUSY`, `SQLITE_BUSY_SNAPSHOT`) without calling the busy handler.
/// A transaction that only reads asks for `DEFERRED` itself
/// (`ChunkView::snapshot`).
fn write_transactions_begin_immediate(conn: &mut Connection) {
    conn.set_transaction_behavior(rusqlite::TransactionBehavior::Immediate);
}

/// One unit of work on a connection that commits or rolls back as a whole.
///
/// Outside a transaction it is one: `BEGIN IMMEDIATE` for writes (see
/// [`write_transactions_begin_immediate`]), `BEGIN DEFERRED` for a read
/// snapshot. Inside one it is one of two things:
///
/// - a part of it ([`Self::in_sync`], and every [`Self::read`]): it opens
///   nothing. Committing it keeps its work in the enclosing transaction; a
///   write scope dropped uncommitted rolls the whole enclosing transaction
///   back, since nothing smaller can undo its work. This is what a store
///   write inside an incremental sync is (`Store::write_scope`): a sync
///   publishes all of its writes or none, so a write that fails has nothing
///   to keep, and `SyncTx` fails the sync whose transaction is gone.
/// - a savepoint of it ([`Self::write`]): dropping it uncommitted undoes
///   only its own work, for a caller that goes on after a failure.
///
/// A savepoint is not free. While one is open SQLite journals every page a
/// statement changes so that it could be restored, and with an in-memory
/// journal the end of each statement that rewrites an already-journaled page
/// walks that journal from its head. A savepoint held over a whole batch
/// makes each statement cost as much as the batch has touched pages
/// (2026-12-09: a sync's edges, one savepoint, hours of CPU). So a savepoint
/// scope must stay small (one file's chunks, one layer operation); a batch
/// whose size the sync decides joins the transaction instead.
pub(crate) struct TxScope<'c> {
    conn: &'c Connection,
    kind: ScopeKind,
    done: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScopeKind {
    /// A transaction of its own.
    Transaction,
    /// A savepoint of the enclosing transaction.
    Savepoint,
    /// A part of the enclosing transaction that only reads.
    JoinedRead,
    /// A part of the enclosing transaction that writes.
    JoinedWrite,
}

impl<'c> TxScope<'c> {
    /// A scope that writes: inside a transaction, a savepoint of it.
    pub(crate) fn write(conn: &'c Connection) -> rusqlite::Result<Self> {
        Self::begin(conn, "BEGIN IMMEDIATE", ScopeKind::Savepoint)
    }

    /// A scope that writes as a part of the enclosing transaction, which
    /// its failure rolls back whole.
    fn in_sync(conn: &'c Connection) -> rusqlite::Result<Self> {
        Self::begin(conn, "BEGIN IMMEDIATE", ScopeKind::JoinedWrite)
    }

    /// A scope that only reads: one snapshot for its statements, and no write
    /// lock taken. Inside a transaction that is the transaction itself.
    pub(crate) fn read(conn: &'c Connection) -> rusqlite::Result<Self> {
        Self::begin(conn, "BEGIN DEFERRED", ScopeKind::JoinedRead)
    }

    fn begin(conn: &'c Connection, outermost: &str, nested: ScopeKind) -> rusqlite::Result<Self> {
        let kind = if conn.is_autocommit() {
            conn.execute_batch(outermost)?;
            ScopeKind::Transaction
        } else {
            if nested == ScopeKind::Savepoint {
                conn.execute_batch("SAVEPOINT tx_scope")?;
            }
            nested
        };
        Ok(Self {
            conn,
            kind,
            done: false,
        })
    }

    pub(crate) fn commit(mut self) -> rusqlite::Result<()> {
        match self.kind {
            ScopeKind::Transaction => self.conn.execute_batch("COMMIT")?,
            ScopeKind::Savepoint => self.conn.execute_batch("RELEASE tx_scope")?,
            ScopeKind::JoinedRead | ScopeKind::JoinedWrite => {}
        }
        self.done = true;
        Ok(())
    }
}

impl std::ops::Deref for TxScope<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        self.conn
    }
}

impl Drop for TxScope<'_> {
    fn drop(&mut self) {
        if self.done {
            return;
        }
        let _ = match self.kind {
            ScopeKind::Savepoint => self
                .conn
                .execute_batch("ROLLBACK TO tx_scope; RELEASE tx_scope"),
            ScopeKind::JoinedRead => Ok(()),
            // Already gone when SQLite rolled it back itself.
            ScopeKind::Transaction | ScopeKind::JoinedWrite if self.conn.is_autocommit() => Ok(()),
            ScopeKind::Transaction | ScopeKind::JoinedWrite => self.conn.execute_batch("ROLLBACK"),
        };
    }
}

/// Statements a writer keeps prepared (`prepare_cached`). A sync runs a few
/// dozen distinct statements per file or reference, more than rusqlite's
/// default of 16, which evicted ones it would run again a moment later.
const HOT_STATEMENTS: usize = 128;

fn keep_hot_statements(conn: &Connection) {
    conn.set_prepared_statement_cache_capacity(HOT_STATEMENTS);
}

/// A writer's connection never folds the log when it closes, so closing never
/// deletes `-wal` and `-shm`: they outlive every writer, and a reader without
/// write access to the index directory (a read-only sandbox or mount) can
/// open the database through them. A writer folds the log by an explicit
/// checkpoint instead ([`Store::finish_current_mutation`], a rebuild's
/// finalizer). A closing checkpoint would also wait for readers.
fn keep_sidecars_on_close(conn: &Connection) -> rusqlite::Result<()> {
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .map(drop)
}

fn configure_connection(conn: &mut Connection) -> rusqlite::Result<()> {
    write_transactions_begin_immediate(conn);
    keep_hot_statements(conn);
    keep_sidecars_on_close(conn)?;
    // Order mirrors the upstream configureConnection exactly. busy_timeout must be
    // first so later file-touching pragmas wait instead of immediately failing.
    conn.busy_timeout(std::time::Duration::from_millis(5_000))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(
        None,
        "journal_size_limit",
        // In range by construction; rusqlite has no `ToSql` for `u64`.
        i64::try_from(crate::queries::wal_valve_threshold_bytes()).unwrap_or(i64::MAX),
    )?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "cache_size", -64_000)?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    conn.pragma_update(None, "mmap_size", 268_435_456_i64)?;
    Ok(())
}

fn configure_connection_for_rebuild(
    conn: &mut Connection,
    paths: &IndexPaths,
    lease: &IndexLease,
    db_path: &Path,
) -> Result<()> {
    let configure = |result: rusqlite::Result<()>| {
        result.map_err(|source| StoreError::Configure {
            path: db_path.to_path_buf(),
            source,
        })
    };

    write_transactions_begin_immediate(conn);
    keep_hot_statements(conn);
    configure(keep_sidecars_on_close(conn))?;
    lease.validate_exclusive(paths)?;
    configure(conn.busy_timeout(std::time::Duration::from_millis(5_000)))?;
    lease.validate_exclusive(paths)?;
    configure(conn.pragma_update(None, "foreign_keys", "ON"))?;
    lease.validate_exclusive(paths)?;
    configure(conn.pragma_update(None, "journal_mode", "WAL"))?;
    lease.validate_exclusive(paths)?;
    configure(conn.pragma_update(
        None,
        "journal_size_limit",
        // In range by construction; rusqlite has no `ToSql` for `u64`.
        i64::try_from(crate::queries::wal_valve_threshold_bytes()).unwrap_or(i64::MAX),
    ))?;
    lease.validate_exclusive(paths)?;
    configure(conn.pragma_update(None, "synchronous", "NORMAL"))?;
    lease.validate_exclusive(paths)?;
    configure(conn.pragma_update(None, "cache_size", -64_000))?;
    lease.validate_exclusive(paths)?;
    configure(conn.pragma_update(None, "temp_store", "MEMORY"))?;
    lease.validate_exclusive(paths)?;
    configure(conn.pragma_update(None, "mmap_size", 268_435_456_i64))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    /// Monotonic per-process serial that keeps every temp name in this module unique.
    ///
    /// A wall-clock timestamp alone is NOT sufficient. `SystemTime::now()` has
    /// nanosecond resolution on Linux but is only updated at the system timer tick
    /// on Windows (~15.6 ms), so two tests running concurrently in threads of ONE
    /// process, hence one pid, can observe the SAME `as_nanos()` value. Every
    /// builder here already carries a per-callsite label EXCEPT the late-lock base
    /// below, which the serial makes unique by construction.
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    #[derive(Debug, PartialEq, Eq)]
    enum SnapshotKind {
        Directory,
        File(Vec<u8>),
        Symlink(PathBuf),
    }

    /// Windows `ERROR_LOCK_VIOLATION`.
    ///
    /// A byte-range lock taken through `File::try_lock` is ADVISORY on Unix, so
    /// an unrelated `read` of the locked file always succeeds there. On Windows
    /// the same lock is MANDATORY: any read overlapping the locked range is
    /// refused outright with this code. Renaming a locked file does not release
    /// the lock — the lock follows the handle — so a snapshot walking a
    /// namespace can meet a still-locked file under its new name.
    const ERROR_LOCK_VIOLATION: i32 = 33;

    /// Read one regular file's bytes for a snapshot, tolerating exactly one
    /// otherwise-fatal case: a mandatory Windows byte-range lock refusing a read
    /// of an EMPTY file.
    ///
    /// `len` is the length from the `symlink_metadata` already taken for this
    /// entry. Metadata queries are not byte-range-locked, so the length stays
    /// observable while the lock is held, and a zero-length file has exactly one
    /// possible content. Recording it as empty is therefore byte-exact AND
    /// independent of whether the lock happened to be held at snapshot time —
    /// which is what the equality assertions need, because a rejected
    /// write-capable open DROPS the exclusive lease it consumed, so two
    /// snapshots taken across that rejection observe the same file first locked
    /// and then unlocked. Creation, removal and kind changes are still detected
    /// because the entry is recorded exactly as the regular file it is.
    ///
    /// Every other read error still panics: a genuinely unreadable file is a
    /// real fault, and a non-empty locked file has content that cannot be
    /// observed at all, so silently substituting anything would be a lie.
    fn snapshot_file_bytes(path: &Path, len: u64) -> Vec<u8> {
        match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error)
                if cfg!(windows)
                    && len == 0
                    && error.raw_os_error() == Some(ERROR_LOCK_VIOLATION) =>
            {
                Vec::new()
            }
            Err(error) => panic!("snapshot read {}: {error}", path.display()),
        }
    }

    fn snapshot_tree(root: &Path) -> std::collections::BTreeMap<PathBuf, SnapshotKind> {
        fn walk(
            root: &Path,
            directory: &Path,
            out: &mut std::collections::BTreeMap<PathBuf, SnapshotKind>,
        ) {
            let mut paths = std::fs::read_dir(directory)
                .unwrap_or_else(|error| {
                    panic!("snapshot read_dir {}: {error}", directory.display())
                })
                .map(|entry| {
                    entry
                        .unwrap_or_else(|error| {
                            panic!("snapshot entry in {}: {error}", directory.display())
                        })
                        .path()
                })
                .collect::<Vec<_>>();
            paths.sort();
            for path in paths {
                let relative = path
                    .strip_prefix(root)
                    .unwrap_or_else(|error| panic!("snapshot strip {}: {error}", path.display()))
                    .to_path_buf();
                let metadata = std::fs::symlink_metadata(&path).unwrap_or_else(|error| {
                    panic!("snapshot metadata {}: {error}", path.display())
                });
                let file_type = metadata.file_type();
                let kind = if file_type.is_dir() {
                    SnapshotKind::Directory
                } else if file_type.is_file() {
                    SnapshotKind::File(snapshot_file_bytes(&path, metadata.len()))
                } else if file_type.is_symlink() {
                    SnapshotKind::Symlink(std::fs::read_link(&path).unwrap_or_else(|error| {
                        panic!("snapshot read_link {}: {error}", path.display())
                    }))
                } else {
                    panic!("snapshot unsupported entry kind: {}", path.display());
                };
                assert!(
                    out.insert(relative, kind).is_none(),
                    "duplicate snapshot path"
                );
                if file_type.is_dir() {
                    walk(root, &path, out);
                }
            }
        }

        let mut out = std::collections::BTreeMap::new();
        walk(root, root, &mut out);
        out
    }

    fn temp_db_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "rem-graph-conn-{label}-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[test]
    fn pragmas_match_upstream_connection_settings() {
        let mut conn = Connection::open_in_memory().unwrap();
        configure_connection(&mut conn).unwrap();

        assert_eq!(
            conn.query_row("PRAGMA foreign_keys", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            conn.query_row("PRAGMA synchronous", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            conn.query_row("PRAGMA journal_size_limit", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            256 * 1024 * 1024
        );
        assert_eq!(
            conn.query_row("PRAGMA cache_size", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            -64_000
        );
        assert_eq!(
            conn.query_row("PRAGMA temp_store", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            2
        );
    }

    /// A sync's write scope opens no savepoint: committed, its writes stay in
    /// the sync's transaction; dropped uncommitted, it rolls the transaction
    /// back whole, and the sync cannot commit. A read scope inside the
    /// transaction is the transaction, and ends nothing.
    #[test]
    fn a_sync_write_scope_joins_the_transaction_and_its_failure_ends_it() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE t(x INTEGER)").unwrap();
        let path = Path::new("memory");
        let sync = SyncTx::begin(&mut conn, path).unwrap();
        let count = |conn: &Connection| -> i64 {
            conn.query_row("SELECT count(*) FROM t", [], |row| row.get(0))
                .unwrap()
        };

        let scope = TxScope::in_sync(&conn).unwrap();
        scope.execute("INSERT INTO t VALUES (1)", []).unwrap();
        conn.execute_batch("RELEASE tx_scope")
            .expect_err("a sync's write scope is not a savepoint");
        scope.commit().unwrap();
        assert!(!conn.is_autocommit(), "committing it ends nothing");

        drop(TxScope::read(&conn).unwrap());
        assert_eq!(count(&conn), 1, "a read scope ends nothing either");
        assert!(!conn.is_autocommit());

        let scope = TxScope::in_sync(&conn).unwrap();
        scope.execute("INSERT INTO t VALUES (2)", []).unwrap();
        drop(scope);
        assert!(conn.is_autocommit(), "a failed write ends the transaction");
        assert_eq!(count(&conn), 0, "with every write of the sync");
        conn.execute("INSERT INTO t VALUES (3)", [])
            .expect_err("the sync's guard refuses a write that would commit alone");
        assert!(matches!(
            sync.commit(&mut conn, path, false),
            Err(StoreError::SyncTransactionLost { .. })
        ));
    }

    /// Two write-capable connections to one database, as two syncs of
    /// different layers have. A transaction holds SQLite's write lock from
    /// `BEGIN`: the other writer waits for it, where a `DEFERRED` transaction
    /// that read first would fail its write once the other committed. A
    /// transaction that only reads (`read_transaction`) takes no write lock.
    /// A scope is a transaction of its own outside one, and a savepoint
    /// inside one (`TxScope::write`): committed, it keeps its writes in
    /// the enclosing transaction; dropped, it undoes only its own; and the
    /// enclosing transaction's rollback undoes every write of every scope.
    #[test]
    fn a_scope_inside_a_transaction_is_a_savepoint_of_it() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE t(x INTEGER)").unwrap();
        let rows = || -> Vec<i64> {
            conn.prepare("SELECT x FROM t ORDER BY x")
                .unwrap()
                .query_map([], |row| row.get(0))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap()
        };
        let insert = |x: i64, commit: bool| {
            let scope = TxScope::write(&conn).unwrap();
            scope.execute("INSERT INTO t VALUES (?1)", [x]).unwrap();
            if commit {
                scope.commit().unwrap();
            }
        };

        insert(1, true);
        insert(2, false);
        assert_eq!(rows(), [1], "outside a transaction a scope is one");
        assert!(conn.is_autocommit());

        conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        insert(3, true);
        insert(4, false);
        assert_eq!(rows(), [1, 3], "a dropped scope undoes only its own write");
        assert!(
            !conn.is_autocommit(),
            "a scope never ends the enclosing one"
        );
        conn.execute_batch("ROLLBACK").unwrap();
        assert_eq!(
            rows(),
            [1],
            "the enclosing rollback undoes committed scopes"
        );
    }

    #[test]
    fn write_transactions_hold_the_write_lock_from_begin() {
        let dir = std::env::temp_dir().join(format!(
            "rem-graph-conn-immediate-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite");
        let open = || {
            let mut conn = Connection::open(&path).unwrap();
            configure_connection(&mut conn).unwrap();
            conn
        };
        let (first, second) = (open(), open());
        first
            .execute_batch("CREATE TABLE t(x INTEGER); INSERT INTO t VALUES (1);")
            .unwrap();
        second.busy_timeout(std::time::Duration::ZERO).unwrap();
        let write = || second.execute("INSERT INTO t VALUES (2)", []);

        let tx = first.unchecked_transaction().unwrap();
        tx.query_row("SELECT count(*) FROM t", [], |row| row.get::<_, i64>(0))
            .unwrap();
        let busy = write().unwrap_err();
        assert_eq!(
            busy.sqlite_error_code(),
            Some(rusqlite::ErrorCode::DatabaseBusy),
            "{busy}"
        );
        tx.execute("INSERT INTO t VALUES (3)", []).unwrap();
        tx.commit().unwrap();
        write().unwrap();

        let read =
            rusqlite::Transaction::new_unchecked(&first, rusqlite::TransactionBehavior::Deferred)
                .unwrap();
        read.query_row("SELECT count(*) FROM t", [], |row| row.get::<_, i64>(0))
            .unwrap();
        write().unwrap();
        read.finish().unwrap();
        drop((first, second));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rebuild_connection_sets_journal_size_limit_under_exclusive_authority() {
        let project = std::env::temp_dir().join(format!(
            "rem-graph-conn-rebuild-pragmas-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&project).unwrap();
        let paths = IndexPaths::resolve(&project, None).unwrap();
        let lease = IndexLease::acquire_or_create_exclusive(
            &paths,
            std::time::Instant::now() + std::time::Duration::from_secs(1),
            || false,
        )
        .unwrap();
        let db_path = paths.current_db();
        let mut conn = Connection::open(&db_path).unwrap();

        configure_connection_for_rebuild(&mut conn, &paths, &lease, &db_path).unwrap();

        assert_eq!(
            conn.query_row("PRAGMA journal_size_limit", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            256 * 1024 * 1024
        );
        drop(conn);
        drop(lease);
        std::fs::remove_dir_all(project).unwrap();
    }

    #[test]
    fn wal_size_path_stat_distinguishes_missing_from_inspection_failure() {
        let missing = temp_db_path("missing-wal-stat");
        assert_eq!(Store::wal_size_bytes_for_path(&missing).unwrap(), 0);

        let invalid_db = PathBuf::from("\0");
        assert!(matches!(
            Store::wal_size_bytes_for_path(&invalid_db),
            Err(StoreError::InspectArtifact { .. })
        ));
    }

    /// A read-only open reads pages on demand instead of copying the whole
    /// file: VS Code's 4.2 GB index could not be opened at all, because one
    /// SQLite allocation cannot exceed ~2 GiB (T6, G1). The file is a real WAL
    /// database stretched to 2.2 GiB with a sparse tail its header excludes, so
    /// the test costs no disk; its path needs percent-encoding in a URI.
    #[test]
    #[cfg(target_pointer_width = "64")]
    fn a_database_larger_than_one_allocation_opens_read_only() {
        let dir = std::env::temp_dir().join(format!(
            "rem-graph conn{}big#{}%-{}",
            if cfg!(windows) { " " } else { "?" },
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("rem-graph.db");
        {
            let conn = Connection::open(&db).unwrap();
            conn.pragma_update(None, "journal_mode", "WAL").unwrap();
            conn.execute_batch("CREATE TABLE t(v TEXT); INSERT INTO t VALUES ('kept');")
                .unwrap();
            conn.pragma_update(None, "wal_checkpoint", "TRUNCATE")
                .unwrap();
        }
        for suffix in ["-wal", "-shm"] {
            std::fs::remove_file(database_sidecar_path(&db, suffix)).ok();
        }
        std::fs::OpenOptions::new()
            .write(true)
            .open(&db)
            .unwrap()
            .set_len(2_300_000_000)
            .unwrap();

        let conn = open_read_snapshot(&db).unwrap();
        let v: String = conn.query_row("SELECT v FROM t", [], |r| r.get(0)).unwrap();
        assert_eq!(v, "kept");
        assert!(
            conn.execute("INSERT INTO t VALUES ('no')", []).is_err(),
            "read-only"
        );
        drop(conn);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn open_creates_parent_dir_migrates_and_exposes_accessors() {
        let base = std::env::temp_dir().join(format!(
            "rem-graph-conn-open-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db_path = base.join("nested").join("graph.db");
        let store = Store::open(&db_path).expect("open creates nested dirs and migrates");

        assert!(db_path.exists(), "db file created");
        assert_eq!(store.path(), db_path.as_path());
        assert_eq!(
            store.schema_version().unwrap(),
            crate::migrations::CURRENT_SCHEMA_VERSION
        );
        assert_eq!(
            store
                .connection()
                .query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))
                .unwrap()
                .to_lowercase(),
            "wal"
        );

        drop(store);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn reopening_existing_db_keeps_schema_version() {
        let db_path = temp_db_path("reopen");
        let v1 = Store::open(&db_path).unwrap().schema_version().unwrap();
        let v2 = Store::open(&db_path).unwrap().schema_version().unwrap();
        assert_eq!(v1, v2);
        assert_eq!(v1, crate::migrations::CURRENT_SCHEMA_VERSION);

        for ext in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(database_sidecar_path(&db_path, ext));
        }
    }

    #[test]
    #[cfg(unix)]
    fn open_on_unwritable_path_surfaces_open_error() {
        let bogus = Path::new("/proc/definitely-not-writable/graph.db");
        match Store::open(bogus) {
            Ok(_) => panic!("open must fail on an unwritable location"),
            Err(err) => {
                let msg = err.to_string();
                assert!(
                    matches!(err, StoreError::CreateDir { .. } | StoreError::Open { .. }),
                    "unexpected error variant: {msg}"
                );
            }
        }
    }

    #[test]
    fn open_on_a_non_sqlite_file_surfaces_migrate_error() {
        let base = std::env::temp_dir().join(format!(
            "rem-graph-conn-garbage-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        let db_path = base.join("graph.db");
        std::fs::write(&db_path, b"this is not a sqlite database at all").unwrap();

        let Err(err) = Store::open(&db_path) else {
            panic!("a non-sqlite file must fail to open+migrate");
        };
        assert!(
            matches!(
                err,
                StoreError::Configure { .. } | StoreError::Migrate { .. } | StoreError::Open { .. }
            ),
            "a corrupt db must surface a Configure/Migrate/Open error, got: {err}"
        );
        assert!(err.to_string().contains(&db_path.display().to_string()));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn open_when_db_path_is_a_directory_surfaces_open_error() {
        let base = std::env::temp_dir().join(format!(
            "rem-graph-conn-dbdir-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db_path = base.join("graph.db");
        std::fs::create_dir_all(&db_path).unwrap();

        let Err(err) = Store::open(&db_path) else {
            panic!("opening a directory as a db file must fail");
        };
        assert!(
            matches!(err, StoreError::Open { .. } | StoreError::Configure { .. }),
            "a directory db path must surface an Open/Configure error, got: {err}"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn open_when_parent_is_a_file_surfaces_create_dir_error() {
        let base = std::env::temp_dir().join(format!(
            "rem-graph-conn-fileparent-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        let blocker = base.join("blocker");
        std::fs::write(&blocker, b"i am a file, not a directory").unwrap();
        let db_path = blocker.join("nested").join("graph.db");

        let Err(err) = Store::open(&db_path) else {
            panic!("creating a dir under a regular file must fail at CreateDir");
        };
        assert!(
            matches!(err, StoreError::CreateDir { .. }),
            "unexpected error variant: {err}"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn store_error_messages_name_the_path_for_each_variant() {
        let p = PathBuf::from("/tmp/x.db");
        let io_err = || std::io::Error::other("boom");
        let sql_err = || rusqlite::Error::InvalidQuery;

        let create = StoreError::CreateDir {
            path: p.clone(),
            source: io_err(),
        };
        assert!(create.to_string().contains("/tmp/x.db"));
        let open = StoreError::Open {
            path: p.clone(),
            source: sql_err(),
        };
        assert!(open.to_string().contains("/tmp/x.db"));
        let configure = StoreError::Configure {
            path: p.clone(),
            source: sql_err(),
        };
        assert!(configure.to_string().contains("/tmp/x.db"));
        let migrate = StoreError::Migrate {
            path: p,
            source: sql_err(),
        };
        assert!(migrate.to_string().contains("/tmp/x.db"));
    }

    #[test]
    fn current_writer_revalidates_lock_at_the_last_pre_open_checkpoint() {
        fn deadline() -> Instant {
            Instant::now() + std::time::Duration::from_secs(5)
        }

        let base = std::env::temp_dir().join(format!(
            "rem-graph-conn-late-lock-replacement-{}-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&base).unwrap();
        let project = base.canonicalize().unwrap();
        let paths = IndexPaths::resolve(&project, None).unwrap();
        let initial = IndexLease::create_exclusive(&paths, deadline(), || false).unwrap();
        let fixture = Store::open(&paths.current_db()).unwrap();
        fixture
            .set_project_metadata(
                EXTRACTION_VERSION_KEY,
                &CURRENT_EXTRACTION_VERSION.to_string(),
            )
            .unwrap();
        fixture.restore_default_pragmas().unwrap();
        drop(fixture);
        let state = serde_json::json!({
            "sequence": 1,
            "storageProtocol": crate::CURRENT_STORAGE_PROTOCOL,
            "extractionVersion": CURRENT_EXTRACTION_VERSION,
            "phase": "current",
            "projectIdentity": paths.project_identity(),
            "checksum": crate::checksum_hex(
                1,
                crate::CURRENT_STORAGE_PROTOCOL,
                CURRENT_EXTRACTION_VERSION,
                "current",
                paths.project_identity(),
            ),
        });
        std::fs::write(&paths.state_slots()[0], serde_json::to_vec(&state).unwrap()).unwrap();
        drop(initial);
        let lease = IndexLease::acquire_exclusive_existing(&paths, deadline(), || false).unwrap();
        let displaced = paths.current_root().join("displaced-at-write-open.lock");
        let expected_after_replacement = std::cell::RefCell::new(None);

        let error =
            Store::open_for_write_with(&paths, lease, StoreWritePurpose::CurrentMutation, || {
                std::fs::rename(paths.permanent_lock(), &displaced).unwrap();
                std::fs::write(paths.permanent_lock(), b"late replacement").unwrap();
                expected_after_replacement.replace(Some(snapshot_tree(&project)));
            })
            .expect_err("late lock replacement must prevent write-capable SQLite open");
        assert!(matches!(
            error,
            StoreError::LeaseValidation(IndexLeaseValidationError::PermanentLockChanged { .. })
        ));
        assert_eq!(
            snapshot_tree(&project),
            expected_after_replacement
                .into_inner()
                .expect("checkpoint captured post-replacement tree"),
            "rejection must not mutate any byte after the deterministic replacement checkpoint"
        );

        let _ = std::fs::remove_dir_all(base);
    }
}
