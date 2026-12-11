//! Versioned, project-identity-bound daemon CONTROL frames.
//!
//! Frozen plan lines 593-612. `uninit --force` holds the ONE outer exclusive
//! index lease for its whole lifecycle, so the frame that asks a live daemon to
//! shut down must NOT travel the ordinary data-request path — an ordinary request
//! takes its own SHARED lease and would deadlock against that exclusive holder.
//!
//! This module owns both ends of that narrow channel:
//!
//! * the wire form — a versioned JSON line carrying the FULL physical project
//!   identity, so a frame can never drain a daemon serving another project;
//! * [`request_daemon_shutdown`], the caller side used by `uninit`, which
//!   connects to the daemon's recorded rendezvous, sends the frame, and waits a
//!   bounded time for the ACK the daemon writes only AFTER it has stopped
//!   accepting, cancelled its watcher lease loops, drained, and removed its own
//!   pid/socket. No PID is ever signalled: an unresponsive daemon returns
//!   [`ShutdownOutcome::Unresponsive`] and the caller fails closed.

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use rem_graph_core::types::FileRecord;
use rem_graph_watch::SyncOutcome;
use serde::{Deserialize, Serialize};

use crate::peer::{DaemonPeer, classify_daemon_hello};
use crate::sync_queue::SyncErrorCode;
use crate::transport::{Rendezvous, connect};

/// Wire version of the control protocol. A daemon refuses any other value rather
/// than guessing a peer's semantics.
pub const CONTROL_PROTOCOL: u8 = 1;

/// Control actions supported by protocol 1.
const SHUTDOWN_ACTION: &str = "shutdown";
const STATUS_ACTION: &str = "status";
const SYNC_ACTION: &str = "sync";

/// How long [`query_daemon_status`] waits for the daemon's answer.
const STATUS_TIMEOUT: Duration = Duration::from_secs(2);

/// Heartbeat read timeout on a streaming `action = "sync"` control connection.
/// The daemon emits a heartbeat every [`SYNC_HEARTBEAT_INTERVAL`] while queued
/// or running; silence past this bound indicates a wedged or dead daemon and
/// fails closed.
pub const SYNC_HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(15);

/// Hard upper wall-clock cap for a single daemon-queued sync exchange (30 min).
pub const SYNC_MAX_WALL_TIME: Duration = Duration::from_secs(30 * 60);

/// Interval at which the daemon emits heartbeat frames on an active
/// `action = "sync"` control connection while queued or running.
pub(crate) const SYNC_HEARTBEAT_INTERVAL: Duration = Duration::from_secs(1);

/// Hard caps on wire arrays inside [`SyncWireOutcome`] so a 100k-file sync
/// never produces an unbounded JSON line (`CONSTRAINTS.md`).
const MAX_WIRE_CHANGED_RECORDS: usize = 256;
const MAX_WIRE_CHANGED_PATHS: usize = 256;

/// Bounded wall-clock budget for the whole send-and-ACK exchange.
const SHUTDOWN_ACK_TIMEOUT: Duration = Duration::from_secs(10);
/// Slack added to the caller-side wait so a daemon that answers right at its own
/// drain budget is still read, while the wait stays finite everywhere.
const SHUTDOWN_WAIT_MARGIN: Duration = Duration::from_secs(5);

fn is_false(value: &bool) -> bool {
    !*value
}

/// A control frame sent on a fresh rendezvous connection, BEFORE any JSON-RPC.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ControlFrame {
    /// Discriminator that separates a control frame from a client hello and from
    /// a JSON-RPC request.
    pub rem_graph_control: u8,
    /// The requested action.
    pub action: String,
    /// The FULL lowercase SHA-256 physical project identity the sender addresses.
    pub project_identity: String,
    /// Target worktree path for `action = "sync"`. Omitted for `shutdown` and
    /// `status` to preserve byte-identical wire encoding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<PathBuf>,
    /// Whether `action = "sync"` should re-anchor a child layer on its parent.
    #[serde(default, skip_serializing_if = "is_false")]
    pub reanchor: bool,
}

impl ControlFrame {
    #[must_use]
    pub fn shutdown(project_identity: &str) -> Self {
        Self {
            rem_graph_control: CONTROL_PROTOCOL,
            action: SHUTDOWN_ACTION.to_string(),
            project_identity: project_identity.to_string(),
            worktree: None,
            reanchor: false,
        }
    }

    /// A request for the daemon's live status (`rem-graph status --json`).
    #[must_use]
    pub fn status(project_identity: &str) -> Self {
        Self {
            rem_graph_control: CONTROL_PROTOCOL,
            action: STATUS_ACTION.to_string(),
            project_identity: project_identity.to_string(),
            worktree: None,
            reanchor: false,
        }
    }

    /// A request for the daemon to run a coalesced sync for `worktree`
    /// (`rem-graph sync` / explicit `projectPath` catch-up).
    #[must_use]
    pub fn sync(project_identity: &str, worktree: PathBuf, reanchor: bool) -> Self {
        Self {
            rem_graph_control: CONTROL_PROTOCOL,
            action: SYNC_ACTION.to_string(),
            project_identity: project_identity.to_string(),
            worktree: Some(worktree),
            reanchor,
        }
    }

    /// Whether this frame asks for the status of the daemon bound to
    /// `project_identity`.
    #[must_use]
    pub fn asks_status_of(&self, project_identity: &str) -> bool {
        self.rem_graph_control == CONTROL_PROTOCOL
            && self.action == STATUS_ACTION
            && self.project_identity == project_identity
    }

    /// Whether this frame asks the daemon bound to `project_identity` to run a
    /// coalesced sync.
    #[must_use]
    pub fn asks_sync_of(&self, project_identity: &str) -> bool {
        self.rem_graph_control == CONTROL_PROTOCOL
            && self.action == SYNC_ACTION
            && self.project_identity == project_identity
    }

    /// Whether this frame is a shutdown request this build understands, bound to
    /// `project_identity`. A version, action, or identity mismatch is refused.
    #[must_use]
    pub fn authorizes_shutdown_of(&self, project_identity: &str) -> bool {
        self.rem_graph_control == CONTROL_PROTOCOL
            && self.action == SHUTDOWN_ACTION
            && self.project_identity == project_identity
    }
}

/// Phase reported in streaming [`SyncStreamFrame::Heartbeat`] lines.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SyncPhase {
    Queued,
    Running,
}

/// Bounded, wire-serializable projection of [`SyncOutcome`].
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncWireOutcome {
    pub files_checked: usize,
    pub files_reindexed: usize,
    pub files_skipped_unchanged: usize,
    pub files_removed: usize,
    pub files_ignored: usize,
    pub duration_ms: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed_paths: Vec<String>,
    #[serde(default)]
    pub pending_refs_processed: usize,
    #[serde(default)]
    pub pending_refs_resolved: usize,
    #[serde(default)]
    pub pending_refs_unresolved: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_records: Option<Vec<(String, Option<FileRecord>)>>,
}

impl SyncWireOutcome {
    #[must_use]
    pub fn from_outcome(outcome: &SyncOutcome) -> Self {
        let changed_paths = outcome
            .changed_paths
            .iter()
            .take(MAX_WIRE_CHANGED_PATHS)
            .cloned()
            .collect();
        let changed_records = outcome.changed_records.as_ref().map(|records| {
            if records.len() <= MAX_WIRE_CHANGED_RECORDS {
                records.clone()
            } else {
                // Keep extraction warnings intact without exceeding the wire cap
                // or forcing the CLI to reopen SQLite on huge syncs.
                records
                    .iter()
                    .filter(|(_, rec)| rec.as_ref().is_some_and(|r| !r.errors.is_empty()))
                    .take(MAX_WIRE_CHANGED_RECORDS)
                    .cloned()
                    .collect()
            }
        });
        Self {
            files_checked: outcome.files_checked,
            files_reindexed: outcome.files_reindexed,
            files_skipped_unchanged: outcome.files_skipped_unchanged,
            files_removed: outcome.files_removed,
            files_ignored: outcome.files_ignored,
            duration_ms: outcome.duration_ms.min(u64::MAX as u128) as u64,
            changed_paths,
            pending_refs_processed: outcome.pending_refs_processed,
            pending_refs_resolved: outcome.pending_refs_resolved,
            pending_refs_unresolved: outcome.pending_refs_unresolved,
            changed_records,
        }
    }
}

impl From<SyncWireOutcome> for SyncOutcome {
    fn from(wire: SyncWireOutcome) -> Self {
        Self {
            files_checked: wire.files_checked,
            files_reindexed: wire.files_reindexed,
            files_skipped_unchanged: wire.files_skipped_unchanged,
            files_removed: wire.files_removed,
            files_ignored: wire.files_ignored,
            duration_ms: u128::from(wire.duration_ms),
            changed_paths: wire.changed_paths,
            trigger_paths: Vec::new(),
            pending_refs_processed: wire.pending_refs_processed,
            pending_refs_resolved: wire.pending_refs_resolved,
            pending_refs_unresolved: wire.pending_refs_unresolved,
            control_paths: None,
            changed_records: wire.changed_records,
        }
    }
}

/// One JSON line streamed by the daemon in response to `ControlFrame::sync`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SyncStreamFrame {
    Queued {
        position: usize,
    },
    Heartbeat {
        phase: SyncPhase,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        position: Option<usize>,
    },
    Progress {
        done: usize,
        total: usize,
    },
    Done {
        outcome: SyncWireOutcome,
    },
    Error {
        status: SyncErrorCode,
        message: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        region: Option<String>,
    },
}

/// Live streaming update surfaced to the caller of [`request_daemon_sync`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncClientEvent {
    Queued {
        position: usize,
    },
    Heartbeat {
        phase: SyncPhase,
        position: Option<usize>,
    },
    Progress {
        done: usize,
        total: usize,
    },
}

/// Typed outcome of a streaming [`request_daemon_sync`] exchange.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DaemonSyncOutcome {
    Done(SyncOutcome),
    WrongRegion {
        message: String,
        branch: Option<String>,
        region: Option<String>,
    },
    OlderDaemon {
        version: String,
    },
    ForeignDaemon {
        detail: String,
    },
    /// The daemon speaks control protocol 1 but refused `action = "sync"`
    /// (older build without coalesced control sync).
    Unsupported {
        detail: String,
    },
    /// No live daemon or socket could not be reached. `permission_denied` is
    /// `true` when the OS/sandbox rejected `connect()` with `EPERM`/`EACCES`.
    Unavailable {
        detail: String,
        permission_denied: bool,
    },
    /// Fail-closed refusal or error from the daemon or broken/wedged stream.
    Failed {
        code: SyncErrorCode,
        message: String,
    },
}

/// The daemon's reply, written only after the drain completed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ControlAck {
    pub rem_graph_control: u8,
    pub action: String,
    /// `true` only when the daemon fully drained and removed its own rendezvous.
    pub drained: bool,
}

impl ControlAck {
    #[must_use]
    pub fn drained() -> Self {
        Self::for_drain(true)
    }

    /// The ack for a completed (`true`) or INCOMPLETE (`false`) drain. An
    /// incomplete drain must never be reported as success: the caller treats it as
    /// unresponsive and fails closed.
    #[must_use]
    pub fn for_drain(drained: bool) -> Self {
        Self {
            rem_graph_control: CONTROL_PROTOCOL,
            action: SHUTDOWN_ACTION.to_string(),
            drained,
        }
    }

    #[must_use]
    pub fn accepted(&self) -> bool {
        self.rem_graph_control == CONTROL_PROTOCOL && self.action == SHUTDOWN_ACTION && self.drained
    }
}

/// Parse one already-read line as a control frame. Anything else is `None`, and
/// the caller must treat the bytes as ordinary session input.
///
/// EVERY line that deserializes as a `ControlFrame` — including
/// `rem_graph_control: 0` and any future version — is recognized here, so it is
/// routed to explicit authorization and refused. Rejecting a foreign version at
/// parse time instead would push those bytes into the JSON-RPC executor, which is
/// exactly the data path a control frame must never reach.
#[must_use]
pub fn parse_control_frame(line: &str) -> Option<ControlFrame> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    serde_json::from_str::<ControlFrame>(trimmed).ok()
}

/// Serialize a frame as one newline-terminated wire line.
#[must_use]
pub fn encode_control_line<T: Serialize>(value: &T) -> String {
    format!(
        "{}\n",
        serde_json::to_string(value).unwrap_or_else(|_| String::from("{}"))
    )
}

/// What the shutdown exchange established.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShutdownOutcome {
    /// No live owner: nothing to drain.
    NoDaemon,
    /// The daemon ACKed after draining and removing its own pid/socket.
    Drained { pid: u32 },
    /// A live owner was recorded but never ACKed within the bounded budget. The
    /// caller MUST fail closed; the pid is reported, never signalled.
    Unresponsive { pid: u32, detail: String },
    /// The daemon answering on the rendezvous is not the one the caller meant
    /// to drain (its hello failed the caller's check), so no frame was sent.
    Declined { pid: u32, detail: String },
}

/// Ask the live daemon serving `project_root`'s region to run a coalesced sync
/// for `project_root`, streaming queue/heartbeat/progress updates to `on_event`.
///
/// Uses a liveness heartbeat timeout ([`SYNC_HEARTBEAT_TIMEOUT`]) rather than a
/// short fixed wall-clock timeout so large syncs run to completion while a
/// wedged or dead daemon still fails closed promptly.
pub fn request_daemon_sync(
    project_root: &Path,
    reanchor: bool,
    on_event: impl FnMut(SyncClientEvent),
) -> Result<DaemonSyncOutcome> {
    let home = crate::paths::DaemonHome::resolve(project_root)?;
    let Some(info) = std::fs::read_to_string(home.pid())
        .ok()
        .and_then(|raw| crate::lock::decode_lock_info(&raw))
        .filter(|info| info.pid > 0 && crate::process::is_process_alive(info.pid))
    else {
        return Ok(DaemonSyncOutcome::Unavailable {
            detail: "no live daemon recorded for this region".to_string(),
            permission_denied: false,
        });
    };
    let socket_path = if info.socket_path.as_os_str().is_empty() {
        home.socket()
    } else {
        info.socket_path
    };
    Ok(request_daemon_sync_at(
        &socket_path,
        &home.identity(),
        project_root,
        reanchor,
        SYNC_HEARTBEAT_TIMEOUT,
        SYNC_MAX_WALL_TIME,
        on_event,
    ))
}

enum SyncWorkerMsg {
    Event(SyncClientEvent),
    Outcome(DaemonSyncOutcome),
}

/// Streaming client implementation against an explicit socket and budgets
/// (separated so unit tests can verify short heartbeat timeouts deterministically).
pub(crate) fn request_daemon_sync_at(
    socket_path: &Path,
    project_identity: &str,
    worktree: &Path,
    reanchor: bool,
    heartbeat_timeout: Duration,
    max_wall_time: Duration,
    mut on_event: impl FnMut(SyncClientEvent),
) -> DaemonSyncOutcome {
    let (tx, rx) = mpsc::sync_channel::<SyncWorkerMsg>(16);
    let socket_path = socket_path.to_path_buf();
    let project_identity = project_identity.to_string();
    let worktree = worktree.to_path_buf();

    std::thread::spawn(move || {
        exchange_sync_stream(
            &socket_path,
            &project_identity,
            worktree,
            reanchor,
            heartbeat_timeout,
            &tx,
        );
    });

    let wall_deadline = Instant::now() + max_wall_time;
    loop {
        let Some(remaining_wall) = wall_deadline.checked_duration_since(Instant::now()) else {
            return DaemonSyncOutcome::Failed {
                code: SyncErrorCode::Failed,
                message: format!("daemon sync exceeded maximum wall time ({max_wall_time:?})"),
            };
        };
        let wait = heartbeat_timeout.min(remaining_wall);
        match rx.recv_timeout(wait) {
            Ok(SyncWorkerMsg::Event(event)) => on_event(event),
            Ok(SyncWorkerMsg::Outcome(outcome)) => return outcome,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if Instant::now() >= wall_deadline {
                    return DaemonSyncOutcome::Failed {
                        code: SyncErrorCode::Failed,
                        message: format!(
                            "daemon sync exceeded maximum wall time ({max_wall_time:?})"
                        ),
                    };
                }
                return DaemonSyncOutcome::Failed {
                    code: SyncErrorCode::Failed,
                    message: format!("daemon sync missed heartbeat for {heartbeat_timeout:?}"),
                };
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return DaemonSyncOutcome::Failed {
                    code: SyncErrorCode::Failed,
                    message: "daemon closed sync stream before completing".to_string(),
                };
            }
        }
    }
}

fn exchange_sync_stream(
    socket_path: &Path,
    project_identity: &str,
    worktree: PathBuf,
    reanchor: bool,
    heartbeat_timeout: Duration,
    tx: &mpsc::SyncSender<SyncWorkerMsg>,
) {
    let stream = match connect(&Rendezvous::from_socket_path(socket_path)) {
        Ok(stream) => stream,
        Err(err) => {
            let permission_denied = err.kind() == std::io::ErrorKind::PermissionDenied;
            let _ = tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::Unavailable {
                detail: format!(
                    "connecting to daemon socket {}: {err}",
                    socket_path.display()
                ),
                permission_denied,
            }));
            return;
        }
    };
    #[cfg(unix)]
    {
        use interprocess::local_socket::traits::Stream as _;
        if let Err(err) = stream.set_recv_timeout(Some(heartbeat_timeout)) {
            let _ = tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::Failed {
                code: SyncErrorCode::Failed,
                message: format!("setting daemon sync recv timeout: {err}"),
            }));
            return;
        }
        if let Err(err) = stream.set_send_timeout(Some(heartbeat_timeout)) {
            let _ = tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::Failed {
                code: SyncErrorCode::Failed,
                message: format!("setting daemon sync send timeout: {err}"),
            }));
            return;
        }
    }

    let mut reader = BufReader::new(&stream);
    let mut hello_line = String::new();
    match reader.read_line(&mut hello_line) {
        Ok(0) => {
            let _ = tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::Unavailable {
                detail: "daemon closed connection before sending hello".to_string(),
                permission_denied: false,
            }));
            return;
        }
        Ok(_) => {}
        Err(err) => {
            let _ = tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::Failed {
                code: SyncErrorCode::Failed,
                message: format!("reading daemon hello: {err}"),
            }));
            return;
        }
    }
    let announced = serde_json::from_str::<serde_json::Value>(hello_line.trim())
        .unwrap_or(serde_json::Value::Null);
    match classify_daemon_hello(&announced) {
        DaemonPeer::Same => {}
        DaemonPeer::OlderRelease { version } => {
            let _ = tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::OlderDaemon {
                version,
            }));
            return;
        }
        DaemonPeer::Foreign { .. } => {
            let _ = tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::ForeignDaemon {
                detail: hello_line.trim().to_string(),
            }));
            return;
        }
    }

    let frame = ControlFrame::sync(project_identity, worktree, reanchor);
    if let Err(err) = (&stream)
        .write_all(encode_control_line(&frame).as_bytes())
        .and_then(|()| (&stream).flush())
    {
        let _ = tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::Failed {
            code: SyncErrorCode::Failed,
            message: format!("sending sync control frame: {err}"),
        }));
        return;
    }

    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => {
                let _ = tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::Failed {
                    code: SyncErrorCode::Failed,
                    message: "daemon closed sync stream before completing".to_string(),
                }));
                return;
            }
            Ok(_) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Ok(parsed) = serde_json::from_str::<SyncStreamFrame>(trimmed) {
                    match parsed {
                        SyncStreamFrame::Queued { position } => {
                            if tx
                                .send(SyncWorkerMsg::Event(SyncClientEvent::Queued { position }))
                                .is_err()
                            {
                                return;
                            }
                        }
                        SyncStreamFrame::Heartbeat { phase, position } => {
                            if tx
                                .send(SyncWorkerMsg::Event(SyncClientEvent::Heartbeat {
                                    phase,
                                    position,
                                }))
                                .is_err()
                            {
                                return;
                            }
                        }
                        SyncStreamFrame::Progress { done, total } => {
                            if tx
                                .send(SyncWorkerMsg::Event(SyncClientEvent::Progress {
                                    done,
                                    total,
                                }))
                                .is_err()
                            {
                                return;
                            }
                        }
                        SyncStreamFrame::Done { outcome } => {
                            let _ = tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::Done(
                                outcome.into(),
                            )));
                            return;
                        }
                        SyncStreamFrame::Error {
                            status: SyncErrorCode::WrongRegion,
                            message,
                            branch,
                            region,
                        } => {
                            let _ =
                                tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::WrongRegion {
                                    message,
                                    branch,
                                    region,
                                }));
                            return;
                        }
                        SyncStreamFrame::Error {
                            status, message, ..
                        } => {
                            let _ = tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::Failed {
                                code: status,
                                message,
                            }));
                            return;
                        }
                    }
                } else if let Ok(ack) = serde_json::from_str::<ControlAck>(trimmed)
                    && ack.action == SYNC_ACTION
                    && !ack.drained
                {
                    let _ = tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::Unsupported {
                        detail: trimmed.to_string(),
                    }));
                    return;
                } else {
                    let _ = tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::Failed {
                        code: SyncErrorCode::Failed,
                        message: format!("unexpected daemon sync frame: {trimmed}"),
                    }));
                    return;
                }
            }
            Err(err) => {
                let _ = tx.send(SyncWorkerMsg::Outcome(DaemonSyncOutcome::Failed {
                    code: SyncErrorCode::Failed,
                    message: format!("reading daemon sync stream: {err}"),
                }));
                return;
            }
        }
    }
}

/// Ask the daemon serving `project_root`'s region to shut down, and wait a
/// bounded time for its post-drain ACK.
///
/// The frame carries that region daemon's own identity
/// ([`crate::DaemonHome::identity`]: the store's, plus the region branch for a
/// buffer region), derived here from the one resolution that also names the
/// record and socket, so the frame authorizes draining ONLY that daemon.
pub fn request_daemon_shutdown(project_root: &Path) -> Result<ShutdownOutcome> {
    request_daemon_shutdown_of(project_root, |_| true)
}

/// [`request_daemon_shutdown`] of one particular daemon: the frame is sent
/// only after the hello on that same connection passes `is_target`. A caller
/// that chose to drain a daemon by its hello (an older release) passes the same
/// test, so a daemon that took the project in the meantime (a newer release) is
/// never asked; that ends in [`ShutdownOutcome::Declined`].
pub fn request_daemon_shutdown_of(
    project_root: &Path,
    is_target: impl Fn(&serde_json::Value) -> bool + Send + 'static,
) -> Result<ShutdownOutcome> {
    let home = crate::paths::DaemonHome::resolve(project_root)?;
    Ok(shutdown_recorded(
        &home.pid(),
        home.socket(),
        &home.identity(),
        is_target,
    ))
}

/// Ask every daemon of the store `project_root` belongs to (`daemons/*.pid`,
/// one per region) to shut down, each bound to its own region's identity, and
/// return the outcome of each that was recorded.
pub fn request_store_daemons_shutdown(project_root: &Path) -> Result<Vec<ShutdownOutcome>> {
    let paths = crate::paths::index_paths(project_root)?;
    let dir = paths.daemons_dir();
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error).with_context(|| format!("reading {}", dir.display())),
    };
    let mut outcomes = Vec::new();
    for entry in entries {
        let pid_path = entry?.path();
        if pid_path
            .extension()
            .is_none_or(|extension| extension != "pid")
        {
            continue;
        }
        let Some(info) = std::fs::read_to_string(&pid_path)
            .ok()
            .and_then(|raw| crate::lock::decode_lock_info(&raw))
        else {
            continue;
        };
        let identity =
            crate::paths::region_identity(paths.project_identity(), info.region.as_deref());
        outcomes.push(shutdown_recorded(
            &pid_path,
            info.socket_path,
            &identity,
            |_| true,
        ));
    }
    Ok(outcomes)
}

/// The live status of the daemon serving `project_root`'s region: what it
/// keeps live and how many syncs wait for their turn (ARCHITECT 5). `None`
/// when no daemon runs, or it does not answer a status frame (an older build).
pub fn query_daemon_status(project_root: &Path) -> Result<Option<serde_json::Value>> {
    let home = crate::paths::DaemonHome::resolve(project_root)?;
    Ok(live_status(&home.pid(), home.socket(), home.identity()).flatten())
}

/// The status of the live daemon `pid_path` records, at its recorded socket
/// (`default_socket` when the record has none): `None` when none lives,
/// `Some(None)` when it lives but gives no status (an older build, or no
/// answer in time).
fn live_status(
    pid_path: &Path,
    default_socket: PathBuf,
    identity: String,
) -> Option<Option<serde_json::Value>> {
    let info = std::fs::read_to_string(pid_path)
        .ok()
        .and_then(|raw| crate::lock::decode_lock_info(&raw))
        .filter(|info| info.pid > 0 && crate::process::is_process_alive(info.pid))?;
    let socket_path = if info.socket_path.as_os_str().is_empty() {
        default_socket
    } else {
        info.socket_path
    };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(exchange_status(&socket_path, &identity));
    });
    Some(
        rx.recv_timeout(STATUS_TIMEOUT)
            .ok()
            .and_then(Result::ok)
            .filter(|reply| reply.get("region").is_some()),
    )
}

/// The branches (`refs/heads/...`) whose worktrees have a client at some
/// daemon of the store `project_root` belongs to: the layers that must not be
/// removed now (ARCHITECT 4.4). Fails closed: a live daemon that gives no
/// status is an error, since what it serves is unknown.
pub fn store_client_branches(project_root: &Path) -> Result<BTreeSet<String>> {
    let paths = crate::paths::index_paths(project_root)?;
    let dir = paths.daemons_dir();
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(BTreeSet::new());
        }
        Err(error) => return Err(error).with_context(|| format!("reading {}", dir.display())),
    };
    let mut branches = BTreeSet::new();
    for entry in entries {
        let pid_path = entry?.path();
        if pid_path
            .extension()
            .is_none_or(|extension| extension != "pid")
        {
            continue;
        }
        let Some(info) = std::fs::read_to_string(&pid_path)
            .ok()
            .and_then(|raw| crate::lock::decode_lock_info(&raw))
        else {
            continue;
        };
        let pid = info.pid;
        let unknown = |why: &str| {
            anyhow::anyhow!(
                "the daemon {pid} recorded in {} is running but {why}, so the worktrees it \
                 serves are unknown and no layer was removed; retry once it answers (a daemon \
                 with no session stops after its idle timeout), or stop process {pid} yourself",
                pid_path.display()
            )
        };
        let identity =
            crate::paths::region_identity(paths.project_identity(), info.region.as_deref());
        match live_status(&pid_path, info.socket_path, identity) {
            None => {}
            Some(None) => return Err(unknown("gave no status in time")),
            Some(Some(status)) => branches.extend(session_branches(&status).map_err(unknown)?),
        }
    }
    Ok(branches)
}

/// The branches a daemon's status frame says its sessions use. A frame
/// without the list (a build that does not report it) is no proof that no
/// session uses a layer, so it is an error, not an empty list.
fn session_branches(status: &serde_json::Value) -> Result<Vec<String>, &'static str> {
    status["layers"]["clientBranches"]
        .as_array()
        .ok_or("does not report the branches of its sessions")?
        .iter()
        .map(|branch| {
            branch
                .as_str()
                .map(str::to_string)
                .ok_or("reported a branch that is not a string")
        })
        .collect()
}

fn exchange_status(socket_path: &Path, identity: &str) -> Result<serde_json::Value> {
    let stream = connect(&Rendezvous::from_socket_path(socket_path))
        .with_context(|| format!("connecting to daemon socket {}", socket_path.display()))?;
    #[cfg(unix)]
    {
        use interprocess::local_socket::traits::Stream as _;
        stream.set_recv_timeout(Some(STATUS_TIMEOUT))?;
    }
    let mut reader = BufReader::new(&stream);
    let mut hello = String::new();
    reader.read_line(&mut hello)?;
    (&stream).write_all(encode_control_line(&ControlFrame::status(identity)).as_bytes())?;
    let mut reply = String::new();
    reader.read_line(&mut reply)?;
    Ok(serde_json::from_str(reply.trim())?)
}

/// Shut down the live daemon `pid_path` records, at its recorded socket
/// (`default_socket` when the record has none).
fn shutdown_recorded(
    pid_path: &Path,
    default_socket: PathBuf,
    project_identity: &str,
    is_target: impl Fn(&serde_json::Value) -> bool + Send + 'static,
) -> ShutdownOutcome {
    let Some(info) = std::fs::read_to_string(pid_path)
        .ok()
        .and_then(|raw| crate::lock::decode_lock_info(&raw))
        .filter(|info| info.pid > 0)
    else {
        return ShutdownOutcome::NoDaemon;
    };
    if !crate::process::is_process_alive(info.pid) {
        return ShutdownOutcome::NoDaemon;
    }
    let socket_path = if info.socket_path.as_os_str().is_empty() {
        default_socket
    } else {
        info.socket_path.clone()
    };

    match bounded_exchange_shutdown(socket_path, project_identity.to_string(), is_target) {
        Ok(Exchange::Drained) => ShutdownOutcome::Drained { pid: info.pid },
        Ok(Exchange::Declined(detail)) => ShutdownOutcome::Declined {
            pid: info.pid,
            detail,
        },
        Err(detail) => ShutdownOutcome::Unresponsive {
            pid: info.pid,
            detail,
        },
    }
}

/// How a shutdown exchange that reached a daemon ended.
enum Exchange {
    Drained,
    /// The hello failed the caller's check; nothing was sent.
    Declined(String),
}

/// Run the exchange on a worker thread and wait for it with a monotonic channel
/// deadline.
///
/// The per-socket send/recv timeouts `interprocess` exposes are Unix-only, so a
/// wedged Windows named pipe would otherwise block forever. Bounding the WAIT
/// itself (not the socket) is finite on every supported platform; the abandoned
/// worker owns only its own connection and never touches index bytes.
fn bounded_exchange_shutdown(
    socket_path: PathBuf,
    project_identity: String,
    is_target: impl Fn(&serde_json::Value) -> bool + Send + 'static,
) -> Result<Exchange, String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = exchange_shutdown(&socket_path, &project_identity, &is_target)
            .map_err(|e| format!("{e:#}"));
        let _ = tx.send(result);
    });
    match rx.recv_timeout(SHUTDOWN_ACK_TIMEOUT + SHUTDOWN_WAIT_MARGIN) {
        Ok(result) => result,
        Err(mpsc::RecvTimeoutError::Timeout) => Err(format!(
            "no drain acknowledgement within {:?}",
            SHUTDOWN_ACK_TIMEOUT + SHUTDOWN_WAIT_MARGIN
        )),
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            Err("the shutdown exchange ended without a result".to_string())
        }
    }
}

fn exchange_shutdown(
    socket_path: &Path,
    project_identity: &str,
    is_target: &dyn Fn(&serde_json::Value) -> bool,
) -> Result<Exchange> {
    let rendezvous = Rendezvous::from_socket_path(socket_path);
    let stream = connect(&rendezvous)
        .with_context(|| format!("connecting to daemon socket {}", socket_path.display()))?;
    #[cfg(unix)]
    {
        use interprocess::local_socket::traits::Stream as _;
        stream
            .set_recv_timeout(Some(SHUTDOWN_ACK_TIMEOUT))
            .context("bounding the daemon shutdown ACK wait")?;
        stream
            .set_send_timeout(Some(SHUTDOWN_ACK_TIMEOUT))
            .context("bounding the daemon shutdown send")?;
    }

    // The daemon writes its versioned hello on accept; consume that line first so
    // the ACK read below cannot mistake it for the reply. It also says which
    // daemon this connection reached, which the caller may require.
    let mut reader = BufReader::new(&stream);
    let mut hello = String::new();
    reader
        .read_line(&mut hello)
        .context("reading the daemon hello before sending a control frame")?;
    let announced =
        serde_json::from_str::<serde_json::Value>(hello.trim()).unwrap_or(serde_json::Value::Null);
    if !is_target(&announced) {
        return Ok(Exchange::Declined(format!(
            "the daemon on the rendezvous announced {}",
            hello.trim()
        )));
    }

    let frame = ControlFrame::shutdown(project_identity);
    (&stream)
        .write_all(encode_control_line(&frame).as_bytes())
        .context("sending the shutdown control frame")?;
    (&stream).flush().context("flushing the control frame")?;

    let mut ack_line = String::new();
    reader
        .read_line(&mut ack_line)
        .context("waiting for the daemon drain ACK")?;
    let ack: ControlAck = serde_json::from_str(ack_line.trim())
        .with_context(|| format!("decoding the daemon drain ACK {:?}", ack_line.trim()))?;
    anyhow::ensure!(
        ack.accepted(),
        "daemon reported an incomplete drain (drained={})",
        ack.drained
    );
    Ok(Exchange::Drained)
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDENTITY: &str = "a1b2c3";

    /// What keeps a layer from removal is read from the daemon's status; a
    /// frame without the list fails closed rather than reading as "no session".
    #[test]
    fn session_branches_fail_closed_on_a_frame_without_them() {
        let listed = serde_json::json!({
            "region": "root",
            "layers": { "clientBranches": ["refs/heads/a", "refs/heads/b"] },
        });
        assert_eq!(
            session_branches(&listed).unwrap(),
            ["refs/heads/a", "refs/heads/b"]
        );
        let none = serde_json::json!({ "region": "root", "layers": { "clientBranches": [] } });
        assert!(session_branches(&none).unwrap().is_empty());
        let older = serde_json::json!({ "region": "root", "layers": { "worktrees": 1 } });
        assert!(session_branches(&older).is_err());
        let garbled = serde_json::json!({ "layers": { "clientBranches": [7] } });
        assert!(session_branches(&garbled).is_err());
    }

    #[test]
    fn shutdown_frame_round_trips_and_binds_the_project_identity() {
        let frame = ControlFrame::shutdown(IDENTITY);
        let line = encode_control_line(&frame);
        assert!(line.ends_with('\n'));
        let parsed = parse_control_frame(&line).expect("a control frame parses");
        assert_eq!(parsed, frame);
        assert!(parsed.authorizes_shutdown_of(IDENTITY));
        assert!(
            !parsed.authorizes_shutdown_of("another-project"),
            "a frame must never authorize draining another project's daemon"
        );
    }

    #[test]
    fn a_client_hello_or_jsonrpc_line_is_not_a_control_frame() {
        assert!(parse_control_frame("").is_none());
        assert!(parse_control_frame("   \n").is_none());
        assert!(parse_control_frame("{\"hostPid\":4242}").is_none());
        assert!(parse_control_frame("{\"jsonrpc\":\"2.0\",\"id\":1}").is_none());
        assert!(parse_control_frame("not json").is_none());
    }

    #[test]
    fn a_foreign_protocol_version_is_never_authorized() {
        for version in [0, CONTROL_PROTOCOL + 1, u8::MAX] {
            let frame = ControlFrame {
                rem_graph_control: version,
                action: SHUTDOWN_ACTION.to_string(),
                project_identity: IDENTITY.to_string(),
                worktree: None,
                reanchor: false,
            };
            // Recognized as a control frame (so it is refused explicitly) and
            // never authorized.
            let parsed = parse_control_frame(&encode_control_line(&frame))
                .expect("every control-shaped line is recognized, not routed to JSON-RPC");
            assert_eq!(parsed.rem_graph_control, version);
            assert!(!parsed.authorizes_shutdown_of(IDENTITY));
            assert!(!parsed.asks_sync_of(IDENTITY));
        }
        let frame = ControlFrame {
            rem_graph_control: CONTROL_PROTOCOL + 1,
            action: SHUTDOWN_ACTION.to_string(),
            project_identity: IDENTITY.to_string(),
            worktree: None,
            reanchor: false,
        };
        assert!(!frame.authorizes_shutdown_of(IDENTITY));
        let other_action = ControlFrame {
            rem_graph_control: CONTROL_PROTOCOL,
            action: "reindex".to_string(),
            project_identity: IDENTITY.to_string(),
            worktree: None,
            reanchor: false,
        };
        assert!(!other_action.authorizes_shutdown_of(IDENTITY));
        assert!(!other_action.asks_sync_of(IDENTITY));
    }

    #[test]
    fn sync_frame_round_trips_and_preserves_shutdown_and_status_wire_format() {
        let shutdown_line = encode_control_line(&ControlFrame::shutdown(IDENTITY));
        assert!(
            !shutdown_line.contains("worktree") && !shutdown_line.contains("reanchor"),
            "shutdown frame wire bytes must remain backward-compatible: {shutdown_line}"
        );
        let status_line = encode_control_line(&ControlFrame::status(IDENTITY));
        assert!(
            !status_line.contains("worktree") && !status_line.contains("reanchor"),
            "status frame wire bytes must remain backward-compatible: {status_line}"
        );

        let sync = ControlFrame::sync(IDENTITY, PathBuf::from("/tmp/repo"), true);
        let line = encode_control_line(&sync);
        let parsed = parse_control_frame(&line).expect("sync control frame parses");
        assert_eq!(parsed, sync);
        assert!(parsed.asks_sync_of(IDENTITY));
        assert!(!parsed.asks_sync_of("other-project"));
        assert!(!parsed.authorizes_shutdown_of(IDENTITY));
        assert!(!parsed.asks_status_of(IDENTITY));
    }

    #[test]
    fn sync_stream_frames_and_bounded_wire_outcome_round_trip() {
        let frames = vec![
            SyncStreamFrame::Queued { position: 2 },
            SyncStreamFrame::Heartbeat {
                phase: SyncPhase::Queued,
                position: Some(2),
            },
            SyncStreamFrame::Heartbeat {
                phase: SyncPhase::Running,
                position: None,
            },
            SyncStreamFrame::Progress {
                done: 10,
                total: 25,
            },
            SyncStreamFrame::Error {
                status: SyncErrorCode::WrongRegion,
                message: "served elsewhere".to_string(),
                branch: Some("refs/heads/feat".to_string()),
                region: Some("refs/heads/main".to_string()),
            },
        ];
        for frame in frames {
            let line = encode_control_line(&frame);
            let decoded: SyncStreamFrame =
                serde_json::from_str(line.trim()).expect("sync stream frame round-trips");
            assert_eq!(decoded, frame);
        }

        // Verify wire outcome bounds large changed_records while preserving warnings.
        let mut big = SyncOutcome {
            files_checked: 500,
            files_reindexed: 300,
            duration_ms: 1234,
            ..SyncOutcome::default()
        };
        let mut records = Vec::new();
        for i in 0..300 {
            let path = format!("src/file_{i}.rs");
            big.changed_paths.push(path.clone());
            records.push((
                path.clone(),
                Some(FileRecord {
                    path,
                    content_hash: "abc".to_string(),
                    language: rem_graph_core::types::Language::Rust,
                    size: 10,
                    modified_at: 1,
                    indexed_at: 1,
                    node_count: 1,
                    errors: if i == 299 {
                        vec!["warning: parse hint".to_string()]
                    } else {
                        Vec::new()
                    },
                    generated: false,
                }),
            ));
        }
        big.changed_records = Some(records);
        let wire = SyncWireOutcome::from_outcome(&big);
        assert_eq!(wire.changed_paths.len(), MAX_WIRE_CHANGED_PATHS);
        let kept = wire.changed_records.as_ref().expect("kept warnings");
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].0, "src/file_299.rs");
        let restored: SyncOutcome = wire.into();
        assert_eq!(restored.files_checked, 500);
        assert_eq!(restored.files_reindexed, 300);
        assert_eq!(restored.duration_ms, 1234);
    }

    #[test]
    fn only_a_drained_matching_ack_is_accepted() {
        assert!(ControlAck::drained().accepted());
        assert!(ControlAck::for_drain(true).accepted());
        let undrained = ControlAck::for_drain(false);
        assert!(
            !undrained.accepted(),
            "an incomplete drain must never be accepted as success"
        );
        assert_eq!(
            undrained,
            ControlAck {
                rem_graph_control: CONTROL_PROTOCOL,
                action: SHUTDOWN_ACTION.to_string(),
                drained: false,
            }
        );
        let wrong_version = ControlAck {
            rem_graph_control: CONTROL_PROTOCOL + 1,
            action: SHUTDOWN_ACTION.to_string(),
            drained: true,
        };
        assert!(!wrong_version.accepted());
    }

    #[test]
    fn no_recorded_owner_means_there_is_nothing_to_drain() {
        let project = std::env::temp_dir().join(format!(
            "cg-control-none-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&project).unwrap();
        let outcome = request_daemon_shutdown(&project).expect("probe an idle project");
        assert_eq!(outcome, ShutdownOutcome::NoDaemon);
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn a_live_owner_with_an_unreachable_socket_is_unresponsive_and_unsignalled() {
        let project = std::env::temp_dir().join(format!(
            "cg-control-unresponsive-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&project).unwrap();
        let project = project.canonicalize().unwrap();
        let paths = crate::paths::index_paths(&project).expect("resolve v2 paths");
        std::fs::create_dir_all(paths.current_root()).unwrap();
        // This process is the live "owner": a real live pid whose rendezvous
        // socket was never bound.
        let info = crate::lock::DaemonLockInfo {
            pid: std::process::id(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            socket_path: paths.daemon_socket(),
            started_at: 1,
            region: None,
        };
        std::fs::create_dir_all(paths.daemons_dir()).unwrap();
        std::fs::write(
            paths.daemon_pid(),
            crate::lock::encode_lock_info(&info).unwrap(),
        )
        .unwrap();

        let outcome = request_daemon_shutdown(&project).expect("an unreachable socket is data");
        match outcome {
            ShutdownOutcome::Unresponsive { pid, .. } => assert_eq!(pid, std::process::id()),
            other => panic!("expected an unresponsive outcome, got {other:?}"),
        }
        assert!(
            crate::process::is_process_alive(std::process::id()),
            "the recorded owner is never signalled"
        );
        let _ = std::fs::remove_dir_all(&project);
    }
}
