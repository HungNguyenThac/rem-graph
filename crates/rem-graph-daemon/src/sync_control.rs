//! Streaming `ControlFrame` `action = "sync"` protocol (both wire/client and
//! server ends) backed by [`SyncCoordinator`].
//!
//! Co-locates the wire types (`SyncStreamFrame`, `SyncWireOutcome`), bounded
//! client streaming (`request_daemon_sync`), and server-side streaming handler
//! (`serve_sync_control_frame`) so `control.rs` stays focused on control-frame
//! framing/shutdown/status and `session.rs` stays focused on session lifecycle.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use anyhow::Result;
use rem_graph_core::types::FileRecord;
use rem_graph_watch::SyncOutcome;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::debug;

use crate::control::{ControlAck, ControlFrame, SYNC_ACTION, encode_control_line};
use crate::peer::{DaemonPeer, classify_daemon_hello};
use crate::sync_queue::{SyncBatchState, SyncCoordinator, SyncErrorCode, SyncSubmitError};
use crate::transport::{AsyncStream, Rendezvous, connect};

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

/// Hard upper bound for writing one streaming JSON line to a control client.
/// Prevents a stalled/stopped client (`SIGSTOP`) with a full socket buffer from
/// pinning a daemon task, fd, and waiter slot indefinitely.
pub(crate) const SYNC_WRITE_TIMEOUT: Duration = Duration::from_secs(5);

/// Hard caps on wire arrays inside [`SyncWireOutcome`] so a 100k-file sync
/// never produces an unbounded JSON line (`CONSTRAINTS.md`).
const MAX_WIRE_CHANGED_RECORDS: usize = 256;
const MAX_WIRE_CHANGED_PATHS: usize = 256;

/// Hard upper bound on any single JSON line read by the client from a streaming
/// sync connection (2 MiB — comfortably above a capped 256-record `Done` frame,
/// while guaranteeing bounded memory on a malformed or hostile stream).
const MAX_SYNC_WIRE_LINE_BYTES: usize = 2 * 1024 * 1024;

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
    /// The daemon speaks control protocol 1 and replied with an undrained
    /// `ControlAck` refusal for `action = "sync"` — either an older same-version
    /// build without coalesced control sync, or a constant-shape identity
    /// mismatch refusal. Callers must not retry against the same daemon.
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

/// Read one `\n`-terminated line from `reader`, failing closed if the line
/// exceeds `max_bytes` so a malformed stream can never cause unbounded memory
/// allocation (`CONSTRAINTS.md`).
fn read_line_bounded<R: BufRead>(
    reader: &mut R,
    buf: &mut String,
    max_bytes: usize,
) -> std::io::Result<usize> {
    buf.clear();
    let limit = max_bytes.saturating_add(1) as u64;
    let read = reader.take(limit).read_line(buf)?;
    if read > max_bytes && !buf.ends_with('\n') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("daemon sync wire line exceeded {max_bytes}-byte limit"),
        ));
    }
    Ok(read)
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
    // Non-Unix local sockets have no per-stream timeout API; `heartbeat_timeout`
    // is enforced by the caller's `rx.recv_timeout(wait)` loop in `request_daemon_sync_at`.
    #[cfg(not(unix))]
    let _ = heartbeat_timeout;

    let mut reader = BufReader::new(&stream);
    let mut hello_line = String::new();
    match read_line_bounded(
        &mut reader,
        &mut hello_line,
        crate::session::MAX_HELLO_LINE_BYTES,
    ) {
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
        match read_line_bounded(&mut reader, &mut line, MAX_SYNC_WIRE_LINE_BYTES) {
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

/// Stream one `ControlFrame` `action = "sync"` request through `RegionGate` and
/// [`SyncCoordinator`], emitting periodic heartbeats and terminating promptly on
/// client disconnect, stalled writes, or daemon shutdown drain.
pub(crate) async fn serve_sync_control_frame(
    stream: AsyncStream,
    frame: &ControlFrame,
    coordinator: Arc<SyncCoordinator>,
    worktrees: &Arc<crate::worktrees::Worktrees>,
    mut closing: tokio::sync::watch::Receiver<bool>,
    heartbeat_interval: Duration,
    write_timeout: Duration,
) -> Result<()> {
    let (mut read_half, mut write_half) = tokio::io::split(stream);

    async fn write_frame<W: tokio::io::AsyncWrite + Unpin>(
        writer: &mut W,
        frame: &SyncStreamFrame,
        timeout: Duration,
    ) -> Result<()> {
        let encoded = encode_control_line(frame);
        tokio::time::timeout(timeout, async {
            writer.write_all(encoded.as_bytes()).await?;
            writer.flush().await?;
            Ok::<(), std::io::Error>(())
        })
        .await
        .map_err(|_| anyhow::anyhow!("sync control client write timed out after {timeout:?}"))??;
        Ok(())
    }

    if *closing.borrow() {
        let _ = write_frame(
            &mut write_half,
            &SyncStreamFrame::Error {
                status: SyncErrorCode::Cancelled,
                message: "daemon is shutting down".to_string(),
                branch: None,
                region: None,
            },
            write_timeout,
        )
        .await;
        return Ok(());
    }

    let Some(worktree) = frame.worktree.clone() else {
        let _ = write_frame(
            &mut write_half,
            &SyncStreamFrame::Error {
                status: SyncErrorCode::InvalidRequest,
                message: "sync control frame must specify a worktree path".to_string(),
                branch: None,
                region: None,
            },
            write_timeout,
        )
        .await;
        return Ok(());
    };

    // Fail-closed region + store + child-layer check off the async executor
    // (`RegionGate::check_with_layer` reads git/layer metadata on disk).
    let gate_result = {
        let worktrees = Arc::clone(worktrees);
        let worktree = worktree.clone();
        tokio::task::spawn_blocking(move || worktrees.check_sync_gate(&worktree)).await
    };
    let is_child_layer = match gate_result {
        Ok(Ok(is_child)) => is_child,
        Ok(Err(refusal)) => {
            let (status, branch, region) = match refusal.wrong_region {
                Some((branch, region)) => (SyncErrorCode::WrongRegion, Some(branch), region),
                None => (SyncErrorCode::NotServed, None, None),
            };
            let _ = write_frame(
                &mut write_half,
                &SyncStreamFrame::Error {
                    status,
                    message: refusal.message,
                    branch,
                    region,
                },
                write_timeout,
            )
            .await;
            return Ok(());
        }
        Err(err) => {
            let _ = write_frame(
                &mut write_half,
                &SyncStreamFrame::Error {
                    status: SyncErrorCode::Failed,
                    message: format!("region gate task failed: {err}"),
                    branch: None,
                    region: None,
                },
                write_timeout,
            )
            .await;
            return Ok(());
        }
    };

    // Reject `--reanchor` on root worktrees BEFORE coalescing so an invalid
    // request never poisons a valid `reanchor = false` waiter in the same batch.
    if frame.reanchor && !is_child_layer {
        let _ = write_frame(
            &mut write_half,
            &SyncStreamFrame::Error {
                status: SyncErrorCode::InvalidRequest,
                message: format!(
                    "{} is the root of its index, which has no parent to re-anchor on; `rem-graph sync --reanchor` runs in a child layer's worktree",
                    worktree.display()
                ),
                branch: None,
                region: None,
            },
            write_timeout,
        )
        .await;
        return Ok(());
    }

    let mut sub = match coordinator.submit(&worktree, frame.reanchor) {
        Ok(sub) => sub,
        Err(SyncSubmitError::Cancelled) => {
            let _ = write_frame(
                &mut write_half,
                &SyncStreamFrame::Error {
                    status: SyncErrorCode::Cancelled,
                    message: "daemon is shutting down; sync request cancelled".to_string(),
                    branch: None,
                    region: None,
                },
                write_timeout,
            )
            .await;
            return Ok(());
        }
        Err(SyncSubmitError::QueueFull { limit }) => {
            let _ = write_frame(
                &mut write_half,
                &SyncStreamFrame::Error {
                    status: SyncErrorCode::QueueFull,
                    message: format!("daemon sync queue reached its {limit}-waiter limit"),
                    branch: None,
                    region: None,
                },
                write_timeout,
            )
            .await;
            return Ok(());
        }
        Err(SyncSubmitError::WorkerSpawnFailed(detail)) => {
            let _ = write_frame(
                &mut write_half,
                &SyncStreamFrame::Error {
                    status: SyncErrorCode::Failed,
                    message: format!("failed to spawn daemon sync worker: {detail}"),
                    branch: None,
                    region: None,
                },
                write_timeout,
            )
            .await;
            return Ok(());
        }
    };

    let (mut phase, mut position) = match sub.current() {
        SyncBatchState::Queued { position } => {
            if write_frame(
                &mut write_half,
                &SyncStreamFrame::Queued { position },
                write_timeout,
            )
            .await
            .is_err()
            {
                return Ok(());
            }
            (SyncPhase::Queued, Some(position))
        }
        SyncBatchState::Running { done, total } => {
            if write_frame(
                &mut write_half,
                &SyncStreamFrame::Progress { done, total },
                write_timeout,
            )
            .await
            .is_err()
            {
                return Ok(());
            }
            (SyncPhase::Running, None)
        }
        SyncBatchState::Done(outcome) => {
            let _ = write_frame(
                &mut write_half,
                &SyncStreamFrame::Done {
                    outcome: SyncWireOutcome::from_outcome(&outcome),
                },
                write_timeout,
            )
            .await;
            return Ok(());
        }
        SyncBatchState::Failed(err) => {
            let _ = write_frame(
                &mut write_half,
                &SyncStreamFrame::Error {
                    status: err.code,
                    message: err.message,
                    branch: err.branch,
                    region: err.region,
                },
                write_timeout,
            )
            .await;
            return Ok(());
        }
    };

    let mut heartbeat = tokio::time::interval(heartbeat_interval);
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    heartbeat.tick().await;
    let mut eof_buf = [0u8; 16];

    loop {
        if *closing.borrow() {
            let _ = write_frame(
                &mut write_half,
                &SyncStreamFrame::Error {
                    status: SyncErrorCode::Cancelled,
                    message: "daemon shutting down".to_string(),
                    branch: None,
                    region: None,
                },
                write_timeout,
            )
            .await;
            return Ok(());
        }

        tokio::select! {
            biased;
            changed = closing.changed() => {
                if changed.is_err() || *closing.borrow() {
                    let _ = write_frame(
                        &mut write_half,
                        &SyncStreamFrame::Error {
                            status: SyncErrorCode::Cancelled,
                            message: "daemon shutting down".to_string(),
                            branch: None,
                            region: None,
                        },
                        write_timeout,
                    )
                    .await;
                    return Ok(());
                }
            }
            next = sub.changed() => {
                match next {
                    Some(SyncBatchState::Queued { position: next_pos }) => {
                        phase = SyncPhase::Queued;
                        position = Some(next_pos);
                        if write_frame(
                            &mut write_half,
                            &SyncStreamFrame::Queued { position: next_pos },
                            write_timeout,
                        )
                        .await
                        .is_err()
                        {
                            return Ok(());
                        }
                    }
                    Some(SyncBatchState::Running { done, total }) => {
                        phase = SyncPhase::Running;
                        position = None;
                        if write_frame(
                            &mut write_half,
                            &SyncStreamFrame::Progress { done, total },
                            write_timeout,
                        )
                        .await
                        .is_err()
                        {
                            return Ok(());
                        }
                    }
                    Some(SyncBatchState::Done(outcome)) => {
                        let _ = write_frame(
                            &mut write_half,
                            &SyncStreamFrame::Done {
                                outcome: SyncWireOutcome::from_outcome(&outcome),
                            },
                            write_timeout,
                        )
                        .await;
                        return Ok(());
                    }
                    Some(SyncBatchState::Failed(err)) => {
                        let _ = write_frame(
                            &mut write_half,
                            &SyncStreamFrame::Error {
                                status: err.code,
                                message: err.message,
                                branch: err.branch,
                                region: err.region,
                            },
                            write_timeout,
                        )
                        .await;
                        return Ok(());
                    }
                    None => {
                        let _ = write_frame(
                            &mut write_half,
                            &SyncStreamFrame::Error {
                                status: SyncErrorCode::Failed,
                                message: "daemon sync coordinator closed unexpectedly".to_string(),
                                branch: None,
                                region: None,
                            },
                            write_timeout,
                        )
                        .await;
                        return Ok(());
                    }
                }
            }
            _ = heartbeat.tick() => {
                if write_frame(
                    &mut write_half,
                    &SyncStreamFrame::Heartbeat { phase, position },
                    write_timeout,
                )
                .await
                .is_err()
                {
                    return Ok(());
                }
            }
            read = read_half.read(&mut eof_buf) => {
                match read {
                    Ok(0) | Err(_) => {
                        // Client closed its socket (e.g. Ctrl-C): drop `sub` immediately
                        // so the coordinator decrements live waiter count in O(1).
                        debug!("sync control client disconnected while awaiting completion");
                        return Ok(());
                    }
                    Ok(_) => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod wire_tests {
    use std::io::Cursor;

    use super::*;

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
    fn read_line_bounded_rejects_oversized_wire_lines() {
        let mut reader = Cursor::new(b"abcdefghij\n".to_vec());
        let mut line = String::new();
        let err = read_line_bounded(&mut reader, &mut line, 5)
            .expect_err("line longer than limit must fail closed");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);

        let mut ok_reader = Cursor::new(b"abcde\n".to_vec());
        let n = read_line_bounded(&mut ok_reader, &mut line, 6).expect("line within limit");
        assert_eq!(n, 6);
        assert_eq!(line, "abcde\n");
    }
}

#[cfg(all(test, unix))]
mod sync_control_tests {
    use std::io::{BufRead, BufReader, Write};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};

    use interprocess::local_socket::traits::Listener as _;
    use interprocess::local_socket::traits::Stream as _;
    use interprocess::local_socket::traits::tokio::Listener as _;
    use rem_graph_watch::{SyncCancellation, SyncOutcome};

    use super::{DaemonSyncOutcome, SyncClientEvent, SyncStreamFrame, request_daemon_sync_at};
    use crate::control::{CONTROL_PROTOCOL, ControlAck, ControlFrame, encode_control_line};
    use crate::paths::DaemonHome;
    use crate::peer::EXPECTED_PROTOCOL;
    use crate::region::RegionGate;
    use crate::session::{ControlHandle, SessionRegistry, serve_session_async};
    use crate::sync_queue::{MAX_SYNC_WAITERS, SyncCoordinator, SyncErrorCode, SyncErrorInfo};
    use crate::transport::{Rendezvous, bind, bind_tokio, connect};
    use crate::worktrees::Worktrees;

    fn temp_dir(label: &str) -> PathBuf {
        static SEQ: AtomicUsize = AtomicUsize::new(1);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        // Keep Unix socket path comfortably below macOS's 104-byte `sun_path` limit.
        let dir = PathBuf::from("/tmp").join(format!("rgsc-{label}-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp project dir");
        dir.canonicalize().unwrap_or(dir)
    }

    fn spawn_test_server(
        socket_path: &Path,
        home: &DaemonHome,
        gate: RegionGate,
        cancel: SyncCancellation,
        coordinator: Arc<SyncCoordinator>,
        registry: SessionRegistry,
    ) -> tokio::task::JoinHandle<()> {
        let listener =
            bind_tokio(&Rendezvous::from_socket_path(socket_path)).expect("bind async socket");
        let worktrees = Arc::new(Worktrees::new(
            gate,
            crate::DaemonOptions {
                run_mcp: false,
                watch: false,
                ..crate::DaemonOptions::default()
            },
            cancel,
        ));
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let control = ControlHandle::new(&home.identity(), tx)
            .with_sync(coordinator)
            .with_heartbeat_interval(Duration::from_millis(25));
        let socket_display = socket_path.to_string_lossy().to_string();

        tokio::spawn(async move {
            while let Ok(stream) = listener.accept().await {
                let socket_display = socket_display.clone();
                let registry = registry.clone();
                let control = control.clone();
                let worktrees = Arc::clone(&worktrees);
                tokio::spawn(async move {
                    let _ = serve_session_async(
                        stream,
                        socket_display,
                        registry,
                        false,
                        None,
                        Some(control),
                        worktrees,
                    )
                    .await;
                });
            }
        })
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn sync_control_streams_queued_heartbeat_progress_and_done() {
        let project = temp_dir("stream-ok");
        let home = DaemonHome::resolve(&project).expect("resolve home");
        let socket = project.join("daemon.sock");
        let cancel = SyncCancellation::new();
        let registry = SessionRegistry::default();
        let coordinator = SyncCoordinator::with_runner(
            cancel.clone(),
            MAX_SYNC_WAITERS,
            Arc::new(|_wt, _cancel, _turn, _reanchor, on_progress| {
                on_progress(1, 4);
                thread::sleep(Duration::from_millis(80));
                on_progress(4, 4);
                Ok(SyncOutcome {
                    files_checked: 4,
                    files_reindexed: 4,
                    ..SyncOutcome::default()
                })
            }),
        );

        let server = spawn_test_server(
            &socket,
            &home,
            RegionGate::of(&home),
            cancel,
            coordinator,
            registry.clone(),
        );

        let identity = home.identity();
        let worktree = project.clone();
        let socket_clone = socket.clone();
        let (outcome, events) = tokio::task::spawn_blocking(move || {
            let mut events = Vec::new();
            let outcome = request_daemon_sync_at(
                &socket_clone,
                &identity,
                &worktree,
                false,
                Duration::from_secs(2),
                Duration::from_secs(10),
                |ev| events.push(ev),
            );
            (outcome, events)
        })
        .await
        .unwrap();

        match outcome {
            DaemonSyncOutcome::Done(done) => {
                assert_eq!(done.files_checked, 4);
                assert_eq!(done.files_reindexed, 4);
            }
            other => panic!("expected Done, got {other:?}"),
        }
        assert!(
            events
                .iter()
                .any(|e| matches!(e, SyncClientEvent::Heartbeat { .. })),
            "expected at least one heartbeat during 80ms sync: {events:?}"
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, SyncClientEvent::Progress { total: 4, .. })),
            "expected progress updates: {events:?}"
        );
        assert_eq!(
            registry.active_count(),
            0,
            "sync control frame must not hold a data-session guard"
        );

        server.abort();
        let _ = std::fs::remove_dir_all(&project);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn sync_control_refuses_wrong_region_wrong_identity_and_root_reanchor_fail_closed() {
        let project = temp_dir("gate-root");
        let other = temp_dir("gate-other");
        let home = DaemonHome::resolve(&project).expect("resolve home");
        let socket = project.join("daemon.sock");
        let cancel = SyncCancellation::new();
        let runs = Arc::new(AtomicUsize::new(0));
        let coordinator = SyncCoordinator::with_runner(cancel.clone(), MAX_SYNC_WAITERS, {
            let runs = Arc::clone(&runs);
            Arc::new(move |_wt, _cancel, _turn, _reanchor, _| {
                runs.fetch_add(1, Ordering::SeqCst);
                Ok(SyncOutcome::default())
            })
        });

        // First server: serves `project`'s root region.
        let server = spawn_test_server(
            &socket,
            &home,
            RegionGate::of(&home),
            cancel.clone(),
            Arc::clone(&coordinator),
            SessionRegistry::default(),
        );

        // 1. Wrong project identity -> refused before reaching coordinator.
        let s = socket.clone();
        let wt = project.clone();
        let wrong_id = tokio::task::spawn_blocking(move || {
            request_daemon_sync_at(
                &s,
                "0000000000000000000000000000000000000000000000000000000000000000",
                &wt,
                false,
                Duration::from_secs(2),
                Duration::from_secs(5),
                |_| {},
            )
        })
        .await
        .unwrap();
        assert!(
            matches!(wrong_id, DaemonSyncOutcome::Unsupported { .. }),
            "wrong identity must receive refusal ack, got {wrong_id:?}"
        );

        // 2. Other project's worktree -> NotServed.
        let s = socket.clone();
        let id = home.identity();
        let wt = other.clone();
        let not_served = tokio::task::spawn_blocking(move || {
            request_daemon_sync_at(
                &s,
                &id,
                &wt,
                false,
                Duration::from_secs(2),
                Duration::from_secs(5),
                |_| {},
            )
        })
        .await
        .unwrap();
        assert!(
            matches!(
                not_served,
                DaemonSyncOutcome::Failed {
                    code: SyncErrorCode::NotServed,
                    ..
                }
            ),
            "another project's worktree must fail closed with NotServed, got {not_served:?}"
        );

        // 3. `--reanchor` on root worktree -> InvalidRequest.
        let s = socket.clone();
        let id = home.identity();
        let wt = project.clone();
        let bad_reanchor = tokio::task::spawn_blocking(move || {
            request_daemon_sync_at(
                &s,
                &id,
                &wt,
                true,
                Duration::from_secs(2),
                Duration::from_secs(5),
                |_| {},
            )
        })
        .await
        .unwrap();
        assert!(
            matches!(
                bad_reanchor,
                DaemonSyncOutcome::Failed {
                    code: SyncErrorCode::InvalidRequest,
                    ..
                }
            ),
            "reanchor on root must fail closed with InvalidRequest, got {bad_reanchor:?}"
        );

        server.abort();

        // 4. Region mismatch: daemon bound to buffer region `refs/heads/feat`,
        //    asked to sync the root worktree -> WrongRegion.
        let wrong_region_socket = project.join("region.sock");
        let region_gate = RegionGate::of(&home).with_region(Some("refs/heads/feat".to_string()));
        let region_server = spawn_test_server(
            &wrong_region_socket,
            &home,
            region_gate,
            cancel,
            coordinator,
            SessionRegistry::default(),
        );

        let s = wrong_region_socket.clone();
        let id = home.identity();
        let wt = project.clone();
        let wrong_region = tokio::task::spawn_blocking(move || {
            request_daemon_sync_at(
                &s,
                &id,
                &wt,
                false,
                Duration::from_secs(2),
                Duration::from_secs(5),
                |_| {},
            )
        })
        .await
        .unwrap();
        assert!(
            matches!(wrong_region, DaemonSyncOutcome::WrongRegion { .. }),
            "region mismatch must return WrongRegion, got {wrong_region:?}"
        );
        assert_eq!(
            runs.load(Ordering::SeqCst),
            0,
            "refused sync frames must never execute a sync"
        );

        region_server.abort();
        let _ = std::fs::remove_dir_all(&project);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn sync_control_surfaces_post_turn_wrong_region_from_coordinator() {
        let project = temp_dir("post-turn-region");
        let home = DaemonHome::resolve(&project).expect("resolve home");
        let socket = project.join("daemon.sock");
        let cancel = SyncCancellation::new();
        // Simulate a worktree that passed the submit-time gate but switched
        // branches before its turn began, so the post-turn runner check fails
        // closed with WrongRegion carrying branch + region metadata.
        let coordinator = SyncCoordinator::with_runner(
            cancel.clone(),
            MAX_SYNC_WAITERS,
            Arc::new(|_wt, _cancel, _turn, _reanchor, _| {
                Err(SyncErrorInfo {
                    code: SyncErrorCode::WrongRegion,
                    message: "moved to another region while queued".to_string(),
                    branch: Some("refs/heads/feat".to_string()),
                    region: Some("refs/heads/feat".to_string()),
                })
            }),
        );
        let server = spawn_test_server(
            &socket,
            &home,
            RegionGate::of(&home),
            cancel,
            coordinator,
            SessionRegistry::default(),
        );

        let s = socket.clone();
        let id = home.identity();
        let wt = project.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            request_daemon_sync_at(
                &s,
                &id,
                &wt,
                false,
                Duration::from_secs(2),
                Duration::from_secs(5),
                |_| {},
            )
        })
        .await
        .unwrap();
        assert_eq!(
            outcome,
            DaemonSyncOutcome::WrongRegion {
                message: "moved to another region while queued".to_string(),
                branch: Some("refs/heads/feat".to_string()),
                region: Some("refs/heads/feat".to_string()),
            }
        );

        server.abort();
        let _ = std::fs::remove_dir_all(&project);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn sync_control_queue_full_and_client_disconnect_frees_waiter_slot() {
        let project = temp_dir("disconnect-slot");
        let home = DaemonHome::resolve(&project).expect("resolve home");
        let socket = project.join("daemon.sock");
        let cancel = SyncCancellation::new();
        let held_turn = cancel.acquire_turn();
        let coordinator = SyncCoordinator::with_runner(
            cancel.clone(),
            1, // Cap at 1 live waiter so disconnect vs QueueFull is deterministic.
            Arc::new(|_wt, _cancel, _turn, _reanchor, _| {
                Ok(SyncOutcome {
                    files_reindexed: 9,
                    ..SyncOutcome::default()
                })
            }),
        );
        let server = spawn_test_server(
            &socket,
            &home,
            RegionGate::of(&home),
            cancel.clone(),
            Arc::clone(&coordinator),
            SessionRegistry::default(),
        );

        // Client 1 connects manually, reads hello + Queued, then stays open.
        let s1 = socket.clone();
        let id1 = home.identity();
        let wt1 = project.clone();
        let raw_client1 = tokio::task::spawn_blocking(move || {
            let stream = connect(&Rendezvous::from_socket_path(&s1)).expect("connect c1");
            stream
                .set_recv_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(&stream);
            let mut hello = String::new();
            reader.read_line(&mut hello).unwrap();
            let frame = ControlFrame::sync(&id1, wt1, false);
            (&stream)
                .write_all(encode_control_line(&frame).as_bytes())
                .and_then(|()| (&stream).flush())
                .unwrap();
            let mut queued = String::new();
            reader.read_line(&mut queued).unwrap();
            assert!(
                matches!(
                    serde_json::from_str::<SyncStreamFrame>(queued.trim()).unwrap(),
                    SyncStreamFrame::Queued { .. }
                ),
                "expected Queued frame, got {queued}"
            );
            stream
        })
        .await
        .unwrap();

        // While client 1 holds the single waiter slot, client 2 receives QueueFull.
        let s2 = socket.clone();
        let id2 = home.identity();
        let wt2 = project.clone();
        let full = tokio::task::spawn_blocking(move || {
            request_daemon_sync_at(
                &s2,
                &id2,
                &wt2,
                false,
                Duration::from_secs(2),
                Duration::from_secs(5),
                |_| {},
            )
        })
        .await
        .unwrap();
        assert!(
            matches!(
                full,
                DaemonSyncOutcome::Failed {
                    code: SyncErrorCode::QueueFull,
                    ..
                }
            ),
            "expected QueueFull while cap=1 is occupied, got {full:?}"
        );

        // Dropping client 1's socket causes `read_half.read` to observe EOF,
        // dropping its `SyncSubscription` and freeing the slot for client 3.
        drop(raw_client1);
        tokio::time::sleep(Duration::from_millis(50)).await;

        let s3 = socket.clone();
        let id3 = home.identity();
        let wt3 = project.clone();
        let (queued_tx, queued_rx) = tokio::sync::oneshot::channel::<()>();
        let mut queued_tx = Some(queued_tx);
        let client3 = tokio::task::spawn_blocking(move || {
            request_daemon_sync_at(
                &s3,
                &id3,
                &wt3,
                false,
                Duration::from_secs(2),
                Duration::from_secs(5),
                move |ev| {
                    if matches!(ev, SyncClientEvent::Queued { .. })
                        && let Some(tx) = queued_tx.take()
                    {
                        let _ = tx.send(());
                    }
                },
            )
        });

        tokio::time::timeout(Duration::from_secs(2), queued_rx)
            .await
            .expect("client 3 should claim freed waiter slot promptly")
            .expect("client 3 ended before Queued");

        drop(held_turn);
        match client3.await.unwrap() {
            DaemonSyncOutcome::Done(done) => assert_eq!(done.files_reindexed, 9),
            other => panic!("expected Done for client 3, got {other:?}"),
        }

        server.abort();
        let _ = std::fs::remove_dir_all(&project);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn sync_control_shutdown_drain_interrupts_queued_waiter_without_deadlock() {
        let project = temp_dir("shutdown-drain");
        let home = DaemonHome::resolve(&project).expect("resolve home");
        let socket = project.join("daemon.sock");
        let cancel = SyncCancellation::new();
        let held_turn = cancel.acquire_turn();
        let registry = SessionRegistry::default();
        let coordinator = SyncCoordinator::with_runner(
            cancel.clone(),
            MAX_SYNC_WAITERS,
            Arc::new(|_wt, _cancel, _turn, _reanchor, _| Ok(SyncOutcome::default())),
        );
        let server = spawn_test_server(
            &socket,
            &home,
            RegionGate::of(&home),
            cancel.clone(),
            Arc::clone(&coordinator),
            registry.clone(),
        );

        let (queued_tx, queued_rx) = tokio::sync::oneshot::channel::<()>();
        let mut queued_tx = Some(queued_tx);
        let s = socket.clone();
        let id = home.identity();
        let wt = project.clone();
        let client = tokio::task::spawn_blocking(move || {
            request_daemon_sync_at(
                &s,
                &id,
                &wt,
                false,
                Duration::from_secs(5),
                Duration::from_secs(10),
                move |ev| {
                    if matches!(ev, SyncClientEvent::Queued { .. })
                        && let Some(tx) = queued_tx.take()
                    {
                        let _ = tx.send(());
                    }
                },
            )
        });

        // Wait boundedly until the client is confirmed parked in Queued (never
        // hang if connecting fails in a restricted environment).
        tokio::time::timeout(Duration::from_secs(2), queued_rx)
            .await
            .expect("timed out waiting for Queued event from daemon")
            .expect("client ended before reaching Queued");

        // Trigger the exact shutdown drain sequence from `run_accept_loop_async`.
        cancel.cancel();
        coordinator.cancel_pending();
        registry.close_all_sessions();

        let outcome = tokio::time::timeout(Duration::from_secs(2), client)
            .await
            .expect("shutdown drain must wake streaming waiter promptly")
            .unwrap();
        assert!(
            matches!(
                outcome,
                DaemonSyncOutcome::Failed {
                    code: SyncErrorCode::Cancelled,
                    ..
                }
            ),
            "shutdown drain must fail waiter with Cancelled, got {outcome:?}"
        );

        drop(held_turn);
        server.abort();
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn sync_client_classifies_older_foreign_unsupported_and_missed_heartbeat() {
        let dir = temp_dir("classify");

        // Helper: spawn a minimal fake daemon socket answering one connection.
        let run_fake = |name: &str,
                        hello: serde_json::Value,
                        reply: Option<String>,
                        hold_silent: bool|
         -> DaemonSyncOutcome {
            let socket = dir.join(format!("{name}.sock"));
            let listener = bind(&Rendezvous::from_socket_path(&socket)).expect("bind fake");
            let server = thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(3);
                loop {
                    match listener.accept() {
                        Ok(stream) => {
                            let mut stream = stream;
                            let _ = stream.set_nonblocking(false);
                            let _ = stream
                                .write_all(format!("{hello}\n").as_bytes())
                                .and_then(|()| stream.flush());
                            if let Some(reply_line) = reply {
                                let mut reader = BufReader::new(&stream);
                                let mut req = String::new();
                                let _ = reader.read_line(&mut req);
                                let _ = (&stream)
                                    .write_all(reply_line.as_bytes())
                                    .and_then(|()| (&stream).flush());
                            }
                            if hold_silent {
                                thread::sleep(Duration::from_millis(400));
                            }
                            return;
                        }
                        Err(_) if Instant::now() < deadline => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => return,
                    }
                }
            });

            let outcome = request_daemon_sync_at(
                &socket,
                "id-1",
                &dir,
                false,
                Duration::from_millis(120),
                Duration::from_secs(2),
                |_| {},
            );
            let _ = server.join();
            outcome
        };

        let older = run_fake(
            "older",
            serde_json::json!({ "rem-graph": "0.0.1", "protocol": EXPECTED_PROTOCOL }),
            None,
            false,
        );
        assert_eq!(
            older,
            DaemonSyncOutcome::OlderDaemon {
                version: "0.0.1".to_string()
            }
        );

        let foreign = run_fake(
            "foreign",
            serde_json::json!({ "rem-graph": "99.0.0", "protocol": EXPECTED_PROTOCOL }),
            None,
            false,
        );
        assert!(matches!(foreign, DaemonSyncOutcome::ForeignDaemon { .. }));

        let unsupported = run_fake(
            "unsupported",
            serde_json::json!({
                "rem-graph": env!("CARGO_PKG_VERSION"),
                "protocol": EXPECTED_PROTOCOL
            }),
            Some(encode_control_line(&ControlAck {
                rem_graph_control: CONTROL_PROTOCOL,
                action: "sync".to_string(),
                drained: false,
            })),
            false,
        );
        assert!(
            matches!(unsupported, DaemonSyncOutcome::Unsupported { .. }),
            "expected Unsupported, got {unsupported:?}"
        );

        let silent = run_fake(
            "silent",
            serde_json::json!({
                "rem-graph": env!("CARGO_PKG_VERSION"),
                "protocol": EXPECTED_PROTOCOL
            }),
            Some(encode_control_line(&SyncStreamFrame::Queued {
                position: 0,
            })),
            true,
        );
        match silent {
            DaemonSyncOutcome::Failed {
                code: SyncErrorCode::Failed,
                message,
            } => assert!(
                message.contains("missed heartbeat") || message.contains("reading daemon sync"),
                "unexpected timeout message: {message}"
            ),
            other => panic!("expected heartbeat timeout failure, got {other:?}"),
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
