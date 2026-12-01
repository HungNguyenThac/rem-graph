use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rusqlite::config::DbConfig;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use semgraph_core::IndexPaths;

use crate::file_identity::PathIdentity;
use crate::index_lease::{IsolatedSyncLock, sync_lock_is_held};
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
    /// Fold a PREVIOUS owner's un-checkpointed write-ahead log back into the
    /// main database file of an otherwise fully corroborated `Current`
    /// namespace, so the sidecar-free artifact shape the read gate requires is
    /// restored instead of the namespace staying permanently unreadable. Only
    /// [`Store::recover_stale_current_sidecars`] issues this purpose, and only
    /// `Current` may authorize it.
    StaleSidecarRecovery,
}

impl std::fmt::Display for StoreWritePurpose {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::CurrentMutation => "current mutation",
            Self::FullRebuild => "full rebuild",
            Self::IncrementalSync => "incremental sync",
            Self::UninitContinuation => "uninit continuation",
            Self::StaleSidecarRecovery => "stale sidecar recovery",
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
        "cannot open the index as layer {layer}: {reason}; run `semgraph init --parent <worktree>` here again"
    )]
    LayerRejected { layer: i64, reason: String },
    #[error(
        "the index in {store} has no layer for branch {branch}; run `semgraph init --parent` in this worktree"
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
    /// `semgraph sync --reanchor` refused before writing anything.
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
        "state is missing but a database artifact already exists at {path}; run `semgraph init` for the project to replace it"
    )]
    MissingStateWithDatabase { path: PathBuf },
    #[error("index state {status} exists without its permanent lock at {path}")]
    StateWithoutPermanentLock {
        status: ExtractionStatus,
        path: PathBuf,
    },
    #[error(
        "Current index state is blocked by the uninitialized tombstone at {path}; run `semgraph init` to rebuild the index"
    )]
    CurrentTombstoned { path: PathBuf },
    #[error("Current index state has no SQLite database at {path}")]
    CurrentDatabaseMissing { path: PathBuf },
    #[error("Current index state has an unexpected SQLite sidecar at {path}")]
    CurrentWithDatabaseSidecar { path: PathBuf },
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
    #[error(
        "SQLite database {path} was replaced while a sync was writing to it; the sync's writes were not folded in"
    )]
    DatabaseReplacedDuringSync { path: PathBuf },
}

pub type Result<T> = std::result::Result<T, StoreError>;

#[derive(Debug)]
pub struct Store {
    // Field order is protocol behavior: Rust drops fields in declaration order,
    // so both SQLite connections close before the final retained lease owner
    // can unlock.
    pub(crate) conn: Connection,
    _source_conn: Option<Connection>,
    path: PathBuf,
    access: StoreAccess,
    guarded_paths: Option<IndexPaths>,
    lease: Option<IndexLease>,
    isolation: Option<SyncIsolation>,
    /// An incremental sync's Store: whether every earlier commit was folded
    /// into the database file when it opened, before its transaction began.
    log_folded_at_open: bool,
    /// The layer this Store reads and writes (1 = root): a child worktree's
    /// is the layer of its branch, found when the lens is built.
    layer: i64,
    /// The working epoch of the sync this Store writes, if it is one.
    epoch: Option<EpochRun>,
}

/// What `Store::layer_epochs` reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerEpochs {
    pub epoch: i64,
    /// A sync of the layer began and did not finish.
    pub mid_sync: bool,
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
    pub mid_sync: bool,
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
    /// The layer was already mid-sync when this sync began (an earlier one
    /// did not finish), so its mark is not this sync's to take back.
    resumed: bool,
    baseline: u64,
    private: std::sync::atomic::AtomicU64,
}

/// One incremental sync whose writes stay in the write-ahead log until it
/// ends: see [`Store::begin_isolated_sync`].
#[derive(Debug)]
struct SyncIsolation {
    /// Dropped (and so released) only under the exclusive index lock, before
    /// the first byte of the log is folded into the database file.
    sync_lock: IsolatedSyncLock,
    /// The database file the sync opened; the fold is refused for another.
    database: PathIdentity,
    lease_timeout: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StoreAccess {
    Legacy,
    StateRead,
    StateWrite,
}

impl Store {
    pub fn open(db_path: &Path) -> Result<Self> {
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
            conn,
            _source_conn: None,
            path: db_path.to_path_buf(),
            access: StoreAccess::Legacy,
            guarded_paths: None,
            lease: None,
            isolation: None,
            log_folded_at_open: false,
            layer,
            epoch: None,
        })
    }

    /// Open the database at `db_path` as `layer` with the lens `mode`,
    /// outside the state protocol: for tests that drive several layers of
    /// one store. A [`crate::LensMode::Sync`] Store ends its epoch with
    /// [`Self::finish_epoch`].
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn open_layer(db_path: &Path, layer: i64, mode: crate::lens::LensMode) -> Result<Self> {
        let sql = |source| StoreError::Configure {
            path: db_path.to_path_buf(),
            source,
        };
        let mut conn = Connection::open(db_path).map_err(|source| StoreError::Open {
            path: db_path.to_path_buf(),
            source,
        })?;
        configure_connection(&mut conn).map_err(sql)?;
        let resumed: bool = conn
            .query_row(
                "SELECT working_epoch IS NOT NULL FROM main.layers WHERE id = ?1",
                [layer],
                |r| r.get(0),
            )
            .map_err(sql)?;
        let working = crate::lens::install(&conn, layer, mode).map_err(|error| match error {
            crate::lens::LensError::Sql(source) => sql(source),
            crate::lens::LensError::Layer { layer, reason } => {
                StoreError::LayerRejected { layer, reason }
            }
        })?;
        let epoch = working.map(|working| EpochRun {
            working,
            resumed,
            baseline: conn.total_changes(),
            private: 0.into(),
        });
        Ok(Self {
            conn,
            _source_conn: None,
            path: db_path.to_path_buf(),
            access: StoreAccess::Legacy,
            guarded_paths: None,
            lease: None,
            isolation: None,
            log_folded_at_open: false,
            layer,
            epoch,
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
            StoreWritePurpose::CurrentMutation
            | StoreWritePurpose::IncrementalSync
            | StoreWritePurpose::StaleSidecarRecovery
                if status == ExtractionStatus::Current =>
            {
                // Corroborate through a separate read-only/no-create handle before
                // any write-capable setup can alter pragmas or sidecars. An
                // incremental sync tolerates a live reader's sidecars (see
                // `corroborate_current_database_options`); the stamp still comes
                // from the checkpointed main-file bytes. Stale-sidecar recovery
                // exists precisely BECAUSE sidecars are present, so it tolerates
                // them for the same reason — and folds them away afterwards.
                let (corroboration, source_conn) = corroborate_current_database_options(
                    paths,
                    false,
                    matches!(
                        purpose,
                        StoreWritePurpose::IncrementalSync
                            | StoreWritePurpose::StaleSidecarRecovery
                    ),
                )?;
                drop(corroboration);
                drop(source_conn);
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
                // layer mid-sync) to `finish_current_mutation`. Earlier commits
                // are folded in first: an open transaction cannot be
                // checkpointed, and the sync keeps its own writes in the log.
                let log_folded_at_open = purpose == StoreWritePurpose::IncrementalSync && {
                    let folded = fold_log(&conn, &db_path)?;
                    conn.execute_batch("BEGIN IMMEDIATE").map_err(|source| {
                        StoreError::SyncTransaction {
                            path: db_path.clone(),
                            step: "begin",
                            source,
                        }
                    })?;
                    folded
                };
                // Only a sync versions its writes: it is the one writer that
                // ends its epoch (`finish_epoch`).
                let mode = if purpose == StoreWritePurpose::IncrementalSync {
                    crate::lens::LensMode::Sync
                } else {
                    crate::lens::LensMode::Write
                };
                let (layer, working, resumed) = open_lens(&conn, Some(paths), mode, &db_path)?;
                let epoch = working.map(|working| EpochRun {
                    working,
                    resumed,
                    baseline: conn.total_changes(),
                    private: 0.into(),
                });
                Ok(StoreWriteOpen::Current(Box::new(Self {
                    conn,
                    _source_conn: None,
                    path: db_path,
                    access: StoreAccess::StateWrite,
                    guarded_paths: Some(paths.clone()),
                    lease: Some(lease),
                    isolation: None,
                    log_folded_at_open,
                    layer,
                    epoch,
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
                    let (corroboration, source_conn) =
                        corroborate_current_database_with(paths, allow_current_tombstone)?;
                    drop(corroboration);
                    drop(source_conn);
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
                    // A live reader may legitimately have recreated WAL/SHM on a
                    // still-Current namespace. Uninit owns the exclusive lease,
                    // corroborates the checkpointed main-file extraction stamp,
                    // then publishes Uninitialized before deleting those
                    // sidecars. Rejecting them here would make that required
                    // cleanup path unreachable.
                    let (corroboration, source_conn) =
                        corroborate_current_database_options(paths, false, true)?;
                    drop(corroboration);
                    drop(source_conn);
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
        let (layer, ..) = open_lens(&conn, None, crate::lens::LensMode::Write, &db_path)?;
        Ok(Self {
            conn,
            _source_conn: None,
            path: db_path,
            access: StoreAccess::StateWrite,
            guarded_paths: Some(paths.clone()),
            lease: Some(lease.clone()),
            isolation: None,
            log_folded_at_open: false,
            layer,
            epoch: None,
        })
    }

    /// Fold a DEAD previous owner's leftover write-ahead log back into the main
    /// database file of an otherwise fully corroborated `Current` namespace and
    /// remove the checkpointed `-wal`/`-shm` sidecars, so the sidecar-free
    /// artifact shape [`Self::open_for_read`] requires is restored.
    ///
    /// A daemon SIGKILLed with an open SQLite connection leaves un-checkpointed
    /// `-wal`/`-shm` behind. The read gate then refuses the namespace forever,
    /// which is correct as a READ contract but leaves recovery impossible
    /// without `semgraph init`. This is that recovery, and it never relaxes the
    /// read gate: the fold happens under the ONE outer exclusive lease, the
    /// `Current` contract (tombstone absence, database presence, exact
    /// main-file extraction stamp) is corroborated first, and the caller then
    /// re-enters the UNCHANGED strict read path.
    ///
    /// Reports `Ok(false)` — touching nothing — when there is nothing to
    /// recover (no sidecar), when the namespace is not a tombstone-free
    /// `Current`, or when the bounded exclusive acquisition loses to a LIVE
    /// holder (a running daemon or a long-lived MCP reader legitimately owns
    /// those sidecars). Callers must additionally prove the previous RENDEZVOUS
    /// owner is not alive before calling: the lease excludes concurrent
    /// cooperating writers, not a live daemon that is merely idle.
    ///
    /// A leftover rollback `-journal` is deliberately NOT unlinked here: the
    /// write-capable open below is what lets SQLite itself replay and retire a
    /// hot journal, and unlinking one by hand would discard committed pages.
    /// `-shm` carries no durable content (it is a derived shared-memory index),
    /// so it is removed once the log is proven folded.
    pub fn recover_stale_current_sidecars(
        paths: &IndexPaths,
        deadline: Instant,
        cancelled: impl FnMut() -> bool,
    ) -> Result<bool> {
        if Self::extraction_status(paths) != ExtractionStatus::Current {
            return Ok(false);
        }
        if artifact_exists(&paths.tombstone())? {
            return Ok(false);
        }
        if first_existing_database_sidecar(paths)?.is_none() {
            return Ok(false);
        }
        let lease = match IndexLease::acquire_exclusive_existing(paths, deadline, cancelled) {
            Ok(lease) => lease,
            Err(IndexLeaseError::TimedOut { .. } | IndexLeaseError::Cancelled { .. }) => {
                return Ok(false);
            }
            Err(error) => return Err(StoreError::Lease(error)),
        };
        let store = match Self::open_for_write(
            paths,
            lease.clone(),
            StoreWritePurpose::StaleSidecarRecovery,
        )? {
            StoreWriteOpen::Current(store) => store,
            other => {
                unreachable!("stale sidecar recovery returned unexpected Store open: {other:?}")
            }
        };
        store.finish_current_mutation()?;
        remove_checkpointed_sidecars(paths, &lease)?;
        drop(lease);
        Ok(true)
    }

    /// Explicit fallible completion of ONE state-gated incremental mutation of a
    /// `Current` namespace: fold the write-ahead log back into the main database
    /// file, then close the final SQLite connection (which releases this Store's
    /// lease clone last). The namespace stays `Current` throughout — an
    /// incremental sync republishes no state — so this attempts to restore the
    /// checkpointed, sidecar-free artifact shape a new reader corroborates.
    ///
    /// The checkpoint is best-effort by SQLite's own contract: a concurrent
    /// reader can leave the log un-truncated, which is reported as busy rather
    /// than as an error. Any genuine failure propagates.
    pub fn finish_current_mutation(mut self) -> Result<()> {
        self.sync_transaction_step("commit", "COMMIT")?;
        self.end_isolated_sync()?;
        self.validate_state_write_authority()?;
        self.checkpoint_wal_truncate()?;
        self.close()
    }

    /// Keep the rest of this incremental sync's writes in the write-ahead log,
    /// so the sync no longer makes a reader wait.
    ///
    /// Under the exclusive lease this Store was opened with: fold every earlier
    /// commit into the database file, stop this connection from checkpointing
    /// (on its own, or when it closes), take the sync lock, and give the
    /// exclusive lease up for a shared one. From then on the database file is
    /// the index as it was before this sync and does not change, which is what
    /// a reader's `immutable` handle needs; the reader accepts the sidecars
    /// because the sync lock is held. Nothing that needs the index to itself
    /// can start: it finds the sync lock held.
    ///
    /// [`Self::finish_current_mutation`] commits the sync's transaction, takes
    /// the exclusive lease back (waiting at most `lease_timeout` for readers to
    /// leave) and folds the log in.
    ///
    /// A Store dropped while isolated (a panic, or a lease that could not be
    /// taken back) leaves its log behind and releases the sync lock: readers
    /// then refuse the namespace until the next writer folds the log in.
    pub fn begin_isolated_sync(&mut self, lease_timeout: Duration) -> Result<()> {
        self.validate_state_write_authority()?;
        let paths = self
            .guarded_paths
            .clone()
            .expect("state-gated write Store always retains its IndexPaths");
        if !self.log_folded_at_open {
            // Something else had this database open: stay an ordinary
            // exclusive writer rather than isolate over an unfolded log.
            return Ok(());
        }
        self.set_checkpointing(false)?;
        let isolated = (|| {
            let database =
                PathIdentity::of(&self.path).map_err(|source| StoreError::InspectArtifact {
                    path: self.path.clone(),
                    source,
                })?;
            self.validate_state_write_authority()?;
            let sync_lock = IsolatedSyncLock::acquire(&paths)?;
            drop(self.lease.take());
            self.lease =
                Some(sync_lock.index_lease(&paths, false, Instant::now() + lease_timeout)?);
            Ok(SyncIsolation {
                sync_lock,
                database,
                lease_timeout,
            })
        })();
        match isolated {
            Ok(isolation) => {
                self.isolation = Some(isolation);
                Ok(())
            }
            Err(error) => {
                // The log is empty: let the close remove it.
                let _ = self.set_checkpointing(true);
                Err(error)
            }
        }
    }

    /// Undo every write of the open sync transaction; a no-op without one.
    pub fn roll_back_sync_transaction(&self) -> Result<()> {
        self.sync_transaction_step("roll back", "ROLLBACK")
    }

    fn sync_transaction_step(&self, step: &'static str, sql: &str) -> Result<()> {
        if self.conn.is_autocommit() {
            return Ok(());
        }
        self.conn
            .execute_batch(sql)
            .map_err(|source| StoreError::SyncTransaction {
                path: self.path.clone(),
                step,
                source,
            })
    }

    /// Whether this Store's writes are staying in the write-ahead log.
    #[must_use]
    pub fn is_isolated_sync(&self) -> bool {
        self.isolation.is_some()
    }

    /// Take the exclusive lease back from an isolated sync and let this
    /// connection checkpoint again. A no-op for any other Store.
    ///
    /// The namespace is checked again under the lease, because a writer that
    /// predates the sync lock could have taken it between the two holds: a
    /// state that is no longer `Current`, a tombstone, or another database
    /// file fails here, and the log is then left alone rather than folded into
    /// something this sync did not open.
    fn end_isolated_sync(&mut self) -> Result<()> {
        let Some(isolation) = self.isolation.as_ref() else {
            return Ok(());
        };
        let paths = self
            .guarded_paths
            .clone()
            .expect("state-gated write Store always retains its IndexPaths");
        drop(self.lease.take());
        self.lease = Some(isolation.sync_lock.index_lease(
            &paths,
            true,
            Instant::now() + isolation.lease_timeout,
        )?);
        self.validate_state_write_authority()?;
        let status = Self::extraction_status(&paths);
        if status != ExtractionStatus::Current {
            return Err(StoreError::StateRejected { status });
        }
        if artifact_exists(&paths.tombstone())? {
            return Err(StoreError::CurrentTombstoned {
                path: paths.tombstone(),
            });
        }
        if PathIdentity::of(&self.path).ok() != Some(isolation.database) {
            return Err(StoreError::DatabaseReplacedDuringSync {
                path: self.path.clone(),
            });
        }
        // The database file changes from here on, so the sync lock goes first:
        // a reader must never take this writer's sidecars for an isolated
        // sync's while the file is half folded.
        self.isolation = None;
        self.set_checkpointing(true)
    }

    /// Turn this connection's own checkpoints (every 1000 pages, and when it
    /// closes) off or back on.
    fn set_checkpointing(&self, enabled: bool) -> Result<()> {
        set_connection_checkpointing(&self.conn, &self.path, enabled)
    }

    /// Fold the write-ahead log back into the main database file and truncate the
    /// `-wal` sidecar. Used by the rebuild finalizer to make the extraction stamp
    /// durable in the main file that `Current` corroboration deserializes.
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
            _source_conn,
            path,
            access: _,
            guarded_paths: _,
            lease,
            isolation: _,
            log_folded_at_open: _,
            layer: _,
            epoch: _,
        } = self;
        drop(_source_conn);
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
        // An isolated sync holds the sync lock instead: no other writer runs,
        // and readers see none of this until the sync folds.
        if self.isolation.is_none() {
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

    /// Every layer of the store, root first, as `semgraph layers` and the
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
                   l.working_epoch IS NOT NULL, l.status, l.head, \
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
                        mid_sync: r.get(5)?,
                        status: r.get(6)?,
                        head: r.get(7)?,
                        pinned: r.get(8)?,
                        own_files: r.get(9)?,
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
    /// so only `semgraph layers` asks for it; [`Self::layers`] stays cheap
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
        let (epoch, working, children) = self
            .conn
            .query_row(
                "SELECT epoch, working_epoch, (SELECT count(*) FROM main.layers c \
                   WHERE c.parent_id = l.id AND c.status = 'active') \
                 FROM main.layers l WHERE id = ?1",
                [self.layer],
                |r| Ok((r.get(0)?, r.get::<_, Option<i64>>(1)?, r.get(2)?)),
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
            mid_sync: working.is_some(),
            children,
            pins,
        })
    }

    /// For the child layer `paths` works as: its pin on its parent, the
    /// parent's epoch, and the commit the parent last indexed clean
    /// (`layers.head`), which tell whether re-anchoring is due. `None` for a
    /// root, a layer the store does not have, a store that cannot be read,
    /// and while the parent or a layer it reads is mid-sync: re-anchoring
    /// would be refused then (a pin names a finished epoch), so it is not due,
    /// and `reanchor = "auto"` syncs the layer as usual instead of failing.
    /// Read without a lease, like [`Self::has_child_layers`]: a hint, never
    /// what a write relies on.
    #[must_use]
    pub fn reanchor_inputs(paths: &IndexPaths) -> Option<(i64, i64, Option<String>)> {
        let branch = paths.branch()?;
        let db = paths.current_db();
        if !db.is_file() {
            return None;
        }
        let (conn, _source) = open_read_only_without_sidecars(&db).ok()?;
        conn.query_row(
            "SELECT v.pin, p.epoch, p.head FROM layers l \
             JOIN layer_lens v ON v.layer = l.id AND v.ancestor = l.parent_id \
             JOIN layers p ON p.id = l.parent_id \
             WHERE l.branch = ?1 AND l.status = 'active' \
             AND NOT EXISTS (SELECT 1 FROM layers a WHERE a.working_epoch IS NOT NULL \
               AND (a.id = l.parent_id OR a.id IN \
                 (SELECT ancestor FROM layer_lens WHERE layer = l.parent_id)))",
            [branch],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ok()
    }

    /// Whether the layer `paths` works as is mid-sync: its last sync did not
    /// finish. Its rows may then not match its worktree outside the paths
    /// that sync touched (a stopped `sync --reanchor` ended every row of the
    /// layer), so only a full sync, which hashes the whole tree, reconciles
    /// it. Read without a lease, like [`Self::has_child_layers`]: a hint that
    /// picks the kind of sync, never what a write relies on.
    #[must_use]
    pub fn layer_mid_sync(paths: &IndexPaths) -> bool {
        let db = paths.current_db();
        if !db.is_file() {
            return false;
        }
        let Ok((conn, _source)) = open_read_only_without_sidecars(&db) else {
            return false;
        };
        conn.query_row(
            "SELECT working_epoch IS NOT NULL FROM layers \
             WHERE CASE WHEN ?1 IS NULL THEN id = 1 ELSE branch = ?1 END",
            [paths.branch()],
            |r| r.get(0),
        )
        .unwrap_or(false)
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
    /// against the parent's current epoch. Call it first in the sync's body,
    /// after [`Self::begin_isolated_sync`]: then a reader sees the layer go
    /// from its old anchor to the new one in the sync's one fold.
    ///
    /// Refused, writing nothing, for the root, and while the parent or a layer
    /// it reads is mid-sync; the refusal also takes back the mid-sync mark
    /// this sync put on the layer, so the layer stays as it was.
    pub fn reanchor(&mut self) -> Result<()> {
        self.reset(true)
    }

    /// Redo, from the start, the sync of this child layer that did not finish
    /// after it wrote ([`Self::unfinished_sync_wrote`]): end every row the
    /// layer has, keeping its pins, so the full sync that follows writes what
    /// the branch changes against them with every row it replaces still in
    /// view. Call it first in the sync's body, like [`Self::reanchor`]; a
    /// reader sees the layer go from its last finished epoch to the new one
    /// in the sync's one fold. Refused, writing nothing, for the root.
    pub fn reset_to_pins(&mut self) -> Result<()> {
        self.reset(false)
    }

    fn reset(&mut self, repin: bool) -> Result<()> {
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
        if let Err(error) = crate::lens::reset_layer(&self.conn, self.layer, run.working, repin) {
            if !run.resumed && self.conn.total_changes() == run.baseline {
                self.epoch = None;
                self.conn
                    .execute(
                        "UPDATE main.layers SET working_epoch = NULL WHERE id = ?1",
                        [self.layer],
                    )
                    .map_err(sql(&self.path))?;
            }
            return Err(match error {
                crate::lens::LensError::Sql(source) => sql(&self.path)(source),
                crate::lens::LensError::Layer { layer, reason } => {
                    StoreError::ReanchorRefused { layer, reason }
                }
            });
        }
        crate::lens::uninstall(&self.conn).map_err(sql(&self.path))?;
        crate::lens::install(&self.conn, self.layer, crate::lens::LensMode::Sync).map_err(
            |error| match error {
                crate::lens::LensError::Sql(source) => sql(&self.path)(source),
                crate::lens::LensError::Layer { layer, reason } => {
                    StoreError::LayerRejected { layer, reason }
                }
            },
        )?;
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
    /// succeeded (the chunk pass included); a sync that failed leaves the
    /// layer mid-sync, and the next sync writes at the same working epoch.
    /// A no-op for a Store that is not a sync's.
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
        // One transaction: the mark and the mid-sync state end together.
        (|| {
            let tx = TxScope::write(&self.conn)?;
            tx.execute(
                "DELETE FROM main.l_project_metadata WHERE layer = ?1 AND key = ?2",
                rusqlite::params![self.layer, crate::lens::SYNC_WROTE_KEY],
            )?;
            tx.execute(
                "UPDATE main.layers SET working_epoch = NULL, head = ?4, \
                 epoch = CASE WHEN ?2 THEN ?3 ELSE epoch END WHERE id = ?1",
                rusqlite::params![self.layer, moved, run.working, head],
            )?;
            tx.commit()
        })()
        .map_err(|source| StoreError::Configure {
            path: self.path.clone(),
            source,
        })?;
        Ok(moved)
    }

    /// Mark this sync's layer as written by it, before its first change of
    /// the layer's rows: a sync keeps what it knows of the rows it replaces
    /// (the files that read them, the names they had) only in memory, so a
    /// sync that stops after this leaves the next one unable to tell what it
    /// changed ([`Self::unfinished_sync_wrote`]). Idempotent; a no-op for a
    /// Store that is not a sync's. Durable before it returns: the caller's
    /// next write is a separate transaction.
    pub fn note_sync_writes(&self) -> Result<()> {
        let Some(run) = &self.epoch else {
            return Ok(());
        };
        self.set_project_metadata(crate::lens::SYNC_WROTE_KEY, &run.working.to_string())
            .map(drop)
            .map_err(|source| StoreError::Configure {
                path: self.path.clone(),
                source,
            })
    }

    /// Whether this sync resumes one that did not finish after it changed the
    /// layer's rows. That sync replaced a file's rows and then stopped before
    /// it re-read the files depending on them, or before it wrote the file's
    /// framework rows; what told it which (the edges into the old rows, their
    /// names) went with them, and the file's new hash makes it look unchanged.
    /// Only a sync that rebuilds what it reads from a base it did not change
    /// reconciles the layer: the caller redoes the sync from the layer's pins
    /// ([`Self::reset_to_pins`]), or, for the root, re-extracts every file.
    /// Read it before this sync writes: its own mark reads the same.
    pub fn unfinished_sync_wrote(&self) -> Result<bool> {
        let Some(run) = &self.epoch else {
            return Ok(false);
        };
        if !run.resumed {
            return Ok(false);
        }
        self.get_project_metadata(crate::lens::SYNC_WROTE_KEY)
            .map(|mark| mark.is_some())
            .map_err(|source| StoreError::Configure {
                path: self.path.clone(),
                source,
            })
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
    let (conn, _source) = open_read_only_without_sidecars(&db)?;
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
/// Read through `immutable=1` (`open_read_only_without_sidecars`): a plain
/// read-only open of a WAL database leaves `-wal`/`-shm` behind, which every
/// later reader refuses. The caller's exclusive lease keeps the file still,
/// and `layers` only changes in a mutation that folds its log.
fn active_child_layers(db: &Path) -> Vec<(String, Option<String>)> {
    if !db.is_file() {
        return Vec::new();
    }
    let Ok((conn, _source)) = open_read_only_without_sidecars(db) else {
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
) -> Result<(i64, Option<i64>, bool)> {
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
    let resumed: bool = conn
        .query_row(
            "SELECT working_epoch IS NOT NULL FROM main.layers WHERE id = ?1",
            [layer],
            |r| r.get(0),
        )
        .optional()
        .map_err(sql)?
        .unwrap_or(false);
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
    Ok((layer, working, resumed))
}

fn open_current_read_only(paths: &IndexPaths, lease: IndexLease) -> Result<Store> {
    let (conn, source_conn) = corroborate_current_database(paths)?;
    let (layer, ..) = open_lens(
        &conn,
        Some(paths),
        crate::lens::LensMode::Read,
        &paths.current_db(),
    )?;
    Ok(Store {
        layer,
        conn,
        _source_conn: Some(source_conn),
        path: paths.current_db(),
        access: StoreAccess::StateRead,
        guarded_paths: Some(paths.clone()),
        lease: Some(lease),
        isolation: None,
        log_folded_at_open: false,
        epoch: None,
    })
}

fn corroborate_current_database(paths: &IndexPaths) -> Result<(Connection, Connection)> {
    corroborate_current_database_with(paths, false)
}

fn corroborate_current_database_with(
    paths: &IndexPaths,
    allow_tombstone: bool,
) -> Result<(Connection, Connection)> {
    corroborate_current_database_options(paths, allow_tombstone, false)
}

/// Corroborate a `Current` namespace from its main-database bytes.
///
/// `allow_live_sidecar` relaxes ONLY the sidecar check, and only for a
/// write-capable open. The sidecar-free rule is an artifact contract for the
/// PUBLICATION and READ paths: the rebuild finalizer checkpoints the stamp into
/// the main file and closes its connection before publishing `Current`, and a
/// reader refuses a namespace whose sidecars reappeared without a state change.
/// A live in-process reader (the MCP engine holds one for the server's whole
/// life) legitimately recreates `-wal`/`-shm` on an untouched Current namespace,
/// so demanding sidecar-freedom from an incremental WRITER would make every
/// watcher sync inside `serve` fail. The stamp is still read from the
/// already-checkpointed main-file bytes, so the version gate is unchanged.
fn corroborate_current_database_options(
    paths: &IndexPaths,
    allow_tombstone: bool,
    allow_live_sidecar: bool,
) -> Result<(Connection, Connection)> {
    let db_path = paths.current_db();
    if !allow_tombstone && artifact_exists(&paths.tombstone())? {
        return Err(StoreError::CurrentTombstoned {
            path: paths.tombstone(),
        });
    }
    if !artifact_exists(&db_path)? {
        return Err(StoreError::CurrentDatabaseMissing { path: db_path });
    }
    // Sidecars beside a `Current` database are a running incremental sync's
    // only while that sync holds the sync lock: its writes are in the log and
    // the database file is the index as it was before the sync, unchanged for
    // as long as this caller holds its shared lease (see
    // `Store::begin_isolated_sync`). With the lock free they are a dead
    // writer's, and the file may be half folded.
    if !allow_live_sidecar
        && let Some(path) = first_existing_database_sidecar(paths)?
        && !sync_lock_is_held(&paths.sync_lock()).unwrap_or(false)
    {
        return Err(StoreError::CurrentWithDatabaseSidecar { path });
    }
    let (conn, source_conn) = open_read_only_without_sidecars(&db_path)?;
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
    Ok((conn, source_conn))
}

/// Turn `conn`'s own checkpoints (every 1000 pages, and when it closes) off
/// or back on.
fn set_connection_checkpointing(conn: &Connection, path: &Path, enabled: bool) -> Result<()> {
    conn.pragma_update(None, "wal_autocheckpoint", if enabled { 1000 } else { 0 })
        .and_then(|()| conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, !enabled))
        .map(|_| ())
        .map_err(|source| StoreError::Configure {
            path: path.to_path_buf(),
            source,
        })
}

/// Fold the write-ahead log of `path` into the database file through `conn`,
/// outside any transaction, and report whether all of it went in, leaving
/// the log empty.
fn fold_log(conn: &Connection, path: &Path) -> Result<bool> {
    let busy: i64 = conn
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))
        .map_err(|source| StoreError::CheckpointWal {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(busy == 0 && Store::wal_size_bytes_for_path(path)? == 0)
}

fn open_read_only_without_sidecars(db_path: &Path) -> Result<(Connection, Connection)> {
    // Opening an existing WAL-mode DB read-only is not enough to prevent SQLite
    // from creating `-wal`/`-shm` on the first query. The query handle opens the
    // real file through SQLite's `immutable=1` URI instead: SQLite then reads
    // only the main file's (already checkpointed) pages, takes no locks, never
    // looks at or authors a WAL/SHM sidecar, and reads pages on demand into its
    // page cache. The outer shared IndexLease keeps the authoritative DB stable
    // for the Store's whole life, which is exactly the guarantee `immutable`
    // asks for. Reading on demand (not copying the file into one buffer) is what
    // lets an index larger than one SQLite allocation (~2 GiB) open at all, and
    // keeps a reader's memory to the pages its queries touch (T6, G1: VS Code's
    // 4.2 GB index failed every query with "out of memory").
    // The READ_ONLY/no-create source connection validates SQLite's own
    // file-open contract without executing a query, and is retained unchanged
    // for the Store's lifetime.
    let source_conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|source| StoreError::Open {
            path: db_path.to_path_buf(),
            source,
        })?;
    let uri = immutable_file_uri(db_path).ok_or_else(|| StoreError::Open {
        path: db_path.to_path_buf(),
        source: rusqlite::Error::InvalidPath(db_path.to_path_buf()),
    })?;
    let conn = Connection::open_with_flags(
        uri,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(|source| StoreError::Open {
        path: db_path.to_path_buf(),
        source,
    })?;
    Ok((conn, source_conn))
}

/// `db_path` as a read-only, immutable SQLite URI (<https://sqlite.org/uri.html>):
/// every byte outside `A-Za-z0-9-._~/:` is percent-encoded, so `?`, `#`, `%`
/// and spaces in a path stay part of it. Windows separators become `/` and a
/// drive gets its leading `/`. `None` for a path a URI cannot name (a Windows
/// path that is not Unicode, or a UNC share): the open fails closed.
fn immutable_file_uri(db_path: &Path) -> Option<String> {
    #[cfg(unix)]
    let path: Vec<u8> = {
        use std::os::unix::ffi::OsStrExt;
        db_path.as_os_str().as_bytes().to_vec()
    };
    #[cfg(not(unix))]
    let path: Vec<u8> = {
        let text = db_path.to_str()?.replace('\\', "/");
        if text.starts_with("//") {
            return None;
        }
        let drive = text.as_bytes().get(1) == Some(&b':');
        if drive { format!("/{text}") } else { text }.into_bytes()
    };
    let mut encoded = String::with_capacity(path.len() + 32);
    for byte in path {
        if byte.is_ascii_alphanumeric() || b"-._~/:".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    let authority = if encoded.starts_with('/') { "//" } else { "" };
    Some(format!("file:{authority}{encoded}?mode=ro&immutable=1"))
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

/// Remove the `-wal`/`-shm` pair AFTER the log is proven folded into the main
/// file. A closing SQLite connection normally unlinks both itself, so this is
/// usually a no-op; it exists so the post-recovery artifact shape is guaranteed
/// rather than dependent on SQLite's cleanup succeeding.
///
/// A `-wal` that still carries bytes is refused instead of deleted: deleting an
/// un-checkpointed log discards committed transactions.
fn remove_checkpointed_sidecars(paths: &IndexPaths, lease: &IndexLease) -> Result<()> {
    let db = paths.current_db();
    let wal = database_sidecar_path(&db, "-wal");
    if let Some(remaining) = artifact_len(&wal)?
        && remaining > 0
    {
        return Err(StoreError::WalNotFolded {
            path: wal,
            remaining,
        });
    }
    for path in [wal, database_sidecar_path(&db, "-shm")] {
        lease.validate_exclusive(paths)?;
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => return Err(StoreError::RemoveSidecar { path, source }),
        }
    }
    Ok(())
}

/// Append SQLite's sidecar suffix to the native database pathname without a
/// Unicode rendering round-trip, so both Unix byte paths and Windows wide paths
/// stay lossless.
///
/// Every sidecar path in this module MUST come from here. `Path::display()`
/// replaces each byte that is not valid UTF-8 with U+FFFD, so a sidecar name
/// built from that rendering points at a DIFFERENT file: the detection gates
/// would see a sidecar-free namespace while a committed `-wal` sat undetected
/// beside the database, and the strict `Current` read would then serve an index
/// missing every row that lives only in that log.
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

fn first_existing_database_sidecar(paths: &IndexPaths) -> Result<Option<PathBuf>> {
    let db = paths.current_db();
    for path in [
        database_sidecar_path(&db, "-wal"),
        database_sidecar_path(&db, "-shm"),
    ] {
        if artifact_exists(&path)? {
            return Ok(Some(path));
        }
    }
    Ok(None)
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
/// snapshot. Inside one, which is where an incremental sync runs every write
/// (see `StoreWritePurpose::IncrementalSync`), it is a savepoint of it: committing
/// it keeps its work in the enclosing transaction, and dropping it uncommitted
/// undoes only its own work. Every explicit transaction of the store goes
/// through here, so a store method behaves the same whether a sync encloses it
/// or not.
pub(crate) struct TxScope<'c> {
    conn: &'c Connection,
    nested: bool,
    done: bool,
}

impl<'c> TxScope<'c> {
    /// A scope that writes.
    pub(crate) fn write(conn: &'c Connection) -> rusqlite::Result<Self> {
        Self::begin(conn, "BEGIN IMMEDIATE")
    }

    /// A scope that only reads: one snapshot for its statements, and no write
    /// lock taken.
    pub(crate) fn read(conn: &'c Connection) -> rusqlite::Result<Self> {
        Self::begin(conn, "BEGIN DEFERRED")
    }

    fn begin(conn: &'c Connection, outermost: &str) -> rusqlite::Result<Self> {
        let nested = !conn.is_autocommit();
        conn.execute_batch(if nested {
            "SAVEPOINT tx_scope"
        } else {
            outermost
        })?;
        Ok(Self {
            conn,
            nested,
            done: false,
        })
    }

    pub(crate) fn commit(mut self) -> rusqlite::Result<()> {
        self.conn.execute_batch(if self.nested {
            "RELEASE tx_scope"
        } else {
            "COMMIT"
        })?;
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
        if !self.done {
            let _ = self.conn.execute_batch(if self.nested {
                "ROLLBACK TO tx_scope; RELEASE tx_scope"
            } else {
                "ROLLBACK"
            });
        }
    }
}

/// Statements a writer keeps prepared (`prepare_cached`). A sync runs a few
/// dozen distinct statements per file or reference, more than rusqlite's
/// default of 16, which evicted ones it would run again a moment later.
const HOT_STATEMENTS: usize = 128;

fn keep_hot_statements(conn: &Connection) {
    conn.set_prepared_statement_cache_capacity(HOT_STATEMENTS);
}

fn configure_connection(conn: &mut Connection) -> rusqlite::Result<()> {
    write_transactions_begin_immediate(conn);
    keep_hot_statements(conn);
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

    /// S9.1b: only a sync resuming one that wrote and stopped reads the mark;
    /// the epoch's end takes it away with the mid-sync state.
    #[test]
    fn a_resumed_sync_knows_whether_the_one_it_resumes_wrote() {
        let db_path = temp_db_path("sync-wrote");
        drop(Store::open(&db_path).unwrap());
        let sync = || Store::open_layer(&db_path, 1, crate::LensMode::Sync).unwrap();

        // Stopped before it wrote: the next sync resumes, with nothing to redo.
        drop(sync());
        let store = sync();
        assert!(!store.unfinished_sync_wrote().unwrap());
        store.note_sync_writes().unwrap();
        drop(store);

        let mut store = sync();
        assert!(store.unfinished_sync_wrote().unwrap());
        store.finish_epoch(None).unwrap();
        drop(store);
        assert!(!sync().unfinished_sync_wrote().unwrap());
        let _ = std::fs::remove_file(&db_path);
    }

    fn temp_db_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "semgraph-conn-{label}-{}-{}.db",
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

    /// Two write-capable connections to one database, as two syncs of
    /// different layers have. A transaction holds SQLite's write lock from
    /// `BEGIN`: the other writer waits for it, where a `DEFERRED` transaction
    /// that read first would fail its write once the other committed. A
    /// transaction that only reads (`read_transaction`) takes no write lock.
    /// A scope is a transaction of its own outside one, and a savepoint
    /// inside one (an incremental sync's): committed, it keeps its writes in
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
            "semgraph-conn-immediate-{}-{}",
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
            "semgraph-conn-rebuild-pragmas-{}-{}",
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
    /// the test costs no disk.
    #[test]
    #[cfg(target_pointer_width = "64")]
    fn a_database_larger_than_one_allocation_opens_without_sidecars() {
        let dir = std::env::temp_dir().join(format!(
            "semgraph conn?big#{}%-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("semgraph.db");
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

        let (conn, _source) = open_read_only_without_sidecars(&db).unwrap();
        let v: String = conn.query_row("SELECT v FROM t", [], |r| r.get(0)).unwrap();
        assert_eq!(v, "kept");
        assert!(
            conn.execute("INSERT INTO t VALUES ('no')", []).is_err(),
            "read-only"
        );
        drop(conn);
        for suffix in ["-wal", "-shm"] {
            assert!(
                !database_sidecar_path(&db, suffix).exists(),
                "a read-only open never authors {suffix}"
            );
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn open_creates_parent_dir_migrates_and_exposes_accessors() {
        let base = std::env::temp_dir().join(format!(
            "semgraph-conn-open-{}-{}",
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
            "semgraph-conn-garbage-{}-{}",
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
            "semgraph-conn-dbdir-{}-{}",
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
            "semgraph-conn-fileparent-{}-{}",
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
            "semgraph-conn-late-lock-replacement-{}-{}-{}",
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
