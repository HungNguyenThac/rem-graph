use std::collections::HashMap;
use std::io::{BufRead, BufReader, Cursor, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::Result;
#[cfg(unix)]
use interprocess::local_socket::traits::Stream as _;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::debug;

use crate::control::{
    ControlAck, ControlFrame, SYNC_HEARTBEAT_INTERVAL, SyncPhase, SyncStreamFrame, SyncWireOutcome,
    encode_control_line, parse_control_frame,
};
use crate::sync_queue::{SyncBatchState, SyncCoordinator, SyncErrorCode, SyncSubmitError};
use crate::transport::{AsyncStream, Stream};

/// Max milliseconds the PROXY waits for the daemon's one-line versioned hello
/// after connecting, before giving up so the caller falls back to direct
/// serving. Without this bound a stale/wedged `daemon.sock` (a crashed daemon
/// that left its socket, or a daemon that accepted the connection but is stuck
/// before writing its hello) makes the proxy's `read_line` block forever —
/// which surfaces to an MCP host such as Kiro as a 60s "connection timed out"
/// on the `initialize` handshake. On timeout the hello read returns `Err`,
/// which `spawn_or_proxy` maps to direct serving.
#[cfg(unix)]
pub const DAEMON_HELLO_TIMEOUT_MS: u64 = 2000;

/// Hard cap on the OPTIONAL client-hello line length (mirrors colby
/// `MAX_HELLO_LINE_BYTES`). A first line longer than this is treated as "not a
/// hello" — its bytes are still handed intact to the JSON-RPC layer, never
/// dropped.
pub const MAX_HELLO_LINE_BYTES: usize = 4096;

/// The OPTIONAL hello a client (the proxy) MAY send back AFTER reading the
/// daemon hello and BEFORE any JSON-RPC: it announces the host process pid so
/// the daemon can reap the session if that pid dies (colby `DaemonClientHello`).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DaemonClientHello {
    pub host_pid: u32,
    /// The worktree the session asks for (protocol 2): every call of the
    /// session reads that worktree's layer, as the region gate allows. Absent:
    /// the worktree the daemon was started for.
    #[serde(default)]
    pub worktree: Option<PathBuf>,
}

/// Try to parse one already-read line as a [`DaemonClientHello`], returning the
/// announced host pid. A line that is too long, is not JSON, or lacks `hostPid`
/// is NOT a hello (`None`) — the caller must then treat the line as the first
/// JSON-RPC frame and never drop it.
pub fn parse_client_hello_line(line: &str) -> Option<u32> {
    parse_client_hello(line).map(|hello| hello.host_pid)
}

/// [`parse_client_hello_line`], keeping the whole hello.
pub fn parse_client_hello(line: &str) -> Option<DaemonClientHello> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_HELLO_LINE_BYTES {
        return None;
    }
    serde_json::from_str::<DaemonClientHello>(trimmed).ok()
}

/// A session's force-close handle. Dropping the [`SessionGuard`] removes the
/// session from the registry; the sweep additionally calls
/// [`SessionRegistry::shutdown_session`] to force the session thread (blocked in
/// the rmcp session serve loop) to EOF by half/full-closing its socket.
#[derive(Clone)]
struct SessionEntry {
    pid: Option<u32>,
    #[cfg(unix)]
    recv_fd: Option<std::os::fd::RawFd>,
}

/// Tracks live client sessions (each with an OPTIONAL host pid + a shutdown
/// handle) plus a shared last-active instant bumped on BOTH connect and
/// disconnect, so the accept loop can measure idle time AND reap dead peers.
#[derive(Clone)]
pub struct SessionRegistry {
    sessions: Arc<Mutex<HashMap<u64, SessionEntry>>>,
    next_id: Arc<AtomicU64>,
    last_active: Arc<Mutex<Instant>>,
    /// Cross-platform "stop serving" signal for EVERY data session. A `watch`
    /// channel (not a raw-fd shutdown, which exists only on Unix) is what lets the
    /// control-frame drain actively close long-lived rmcp sessions on Windows too;
    /// its retained value also refuses a session that connects after the signal.
    closing: Arc<tokio::sync::watch::Sender<bool>>,
}

impl std::fmt::Debug for SessionRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionRegistry")
            .field("active", &self.active_count())
            .finish_non_exhaustive()
    }
}

impl Default for SessionRegistry {
    fn default() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            next_id: Arc::new(AtomicU64::new(1)),
            last_active: Arc::new(Mutex::new(Instant::now())),
            closing: Arc::new(tokio::sync::watch::channel(false).0),
        }
    }
}

impl SessionRegistry {
    pub fn active_count(&self) -> usize {
        self.sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }

    /// Milliseconds since the last connect-or-disconnect edge.
    pub fn millis_since_active(&self) -> u128 {
        let last = bump_or_read(&self.last_active, false);
        last.elapsed().as_millis()
    }

    pub(crate) fn start_session(&self) -> SessionGuard {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                id,
                SessionEntry {
                    pid: None,
                    #[cfg(unix)]
                    recv_fd: None,
                },
            );
        bump_or_read(&self.last_active, true);
        SessionGuard {
            id,
            sessions: Arc::clone(&self.sessions),
            last_active: Arc::clone(&self.last_active),
        }
    }

    /// Record the OPTIONAL host pid parsed from a session's client-hello.
    pub(crate) fn set_pid(&self, session_id: u64, pid: u32) {
        if let Some(entry) = self
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_mut(&session_id)
        {
            entry.pid = Some(pid);
        }
    }

    /// Record a session's recv-side socket fd so the sweep can force EOF by
    /// shutting it down (unix only).
    #[cfg(unix)]
    pub(crate) fn set_recv_fd(&self, session_id: u64, fd: std::os::fd::RawFd) {
        if let Some(entry) = self
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_mut(&session_id)
        {
            entry.recv_fd = Some(fd);
        }
    }

    /// Return the ids of sessions whose host pid is KNOWN and NOT alive,
    /// per `is_alive`. Sessions with no announced pid are never returned (never
    /// swept).
    pub(crate) fn dead_session_ids(&self, is_alive: impl Fn(u32) -> bool) -> Vec<u64> {
        self.sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .filter_map(|(id, entry)| match entry.pid {
                Some(pid) if !is_alive(pid) => Some(*id),
                _ => None,
            })
            .collect()
    }

    /// Whether ANY connected session's host pid is KNOWN and provably alive per
    /// `is_alive`. A session with no announced pid is the sole class the sweep
    /// cannot verify (a phantom client whose socket-close was never delivered),
    /// so it never counts as provably alive. Backs the #1200 inactivity-backstop
    /// gate: the daemon must keep running while at least one client is provably
    /// alive, no matter how long that client has been quiet.
    pub(crate) fn has_provably_alive_client(&self, is_alive: impl Fn(u32) -> bool) -> bool {
        self.sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .any(|entry| matches!(entry.pid, Some(pid) if is_alive(pid)))
    }

    /// Signal every data session — current and future — to stop serving. Each
    /// session races its serve loop against this signal, so its transport is
    /// dropped and its socket closed on every platform. Idempotent.
    pub(crate) fn close_all_sessions(&self) {
        // `send_replace`, not `send`: `send` FAILS (and stores nothing) when no
        // receiver exists yet, which would let a session accepted after the signal
        // start serving. `send_replace` always updates the retained value.
        self.closing.send_replace(true);
        #[cfg(unix)]
        {
            // Additionally force EOF on the recorded recv fds: a session blocked in
            // a read that has not yet reached an await point observes the close
            // immediately rather than at its next poll.
            let ids = self
                .sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .keys()
                .copied()
                .collect::<Vec<_>>();
            for id in ids {
                self.shutdown_session(id);
            }
        }
    }

    /// Whether [`close_all_sessions`](Self::close_all_sessions) has fired.
    pub(crate) fn is_closing(&self) -> bool {
        *self.closing.borrow()
    }

    fn closing_signal(&self) -> tokio::sync::watch::Receiver<bool> {
        self.closing.subscribe()
    }

    /// Force a dead session's reader to EOF by half-closing the read direction
    /// of its socket. The session thread, blocked in the rmcp serve loop, then sees
    /// EOF, returns, and drops its [`SessionGuard`] (which removes the entry +
    /// bumps last-active). No-op when the fd is unknown or on non-unix.
    pub(crate) fn shutdown_session(&self, session_id: u64) {
        #[cfg(unix)]
        {
            let fd = self
                .sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(&session_id)
                .and_then(|entry| entry.recv_fd);
            if let Some(fd) = fd {
                use std::os::fd::BorrowedFd;
                // SAFETY: `fd` is the live recv socket fd recorded by the session
                // thread, which owns the socket and outlives the sweep call (the
                // session only drops AFTER its reader EOFs, which this shutdown
                // triggers). We only issue shutdown(SHUT_RDWR); no ownership is
                // taken and the fd is not closed here.
                let borrowed = unsafe { BorrowedFd::borrow_raw(fd) };
                let _ = rustix::net::shutdown(borrowed, rustix::net::Shutdown::Both);
            }
        }
        #[cfg(not(unix))]
        {
            let _ = session_id;
        }
    }
}

/// Bump the shared instant to now (when `bump`) or just read it. A poisoned
/// lock is recovered in place — the only datum behind it is one `Instant`.
fn bump_or_read(slot: &Mutex<Instant>, bump: bool) -> Instant {
    let mut guard = slot
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if bump {
        *guard = Instant::now();
    }
    *guard
}

pub(crate) struct SessionGuard {
    id: u64,
    sessions: Arc<Mutex<HashMap<u64, SessionEntry>>>,
    last_active: Arc<Mutex<Instant>>,
}

impl SessionGuard {
    pub(crate) fn session_id(&self) -> u64 {
        self.id
    }
}

impl Drop for SessionGuard {
    fn drop(&mut self) {
        self.sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.id);
        // Bump on disconnect so the linger window starts at the LAST client leaving.
        bump_or_read(&self.last_active, true);
    }
}

/// One accepted control-frame shutdown, handed from a session task to the accept
/// loop. `ack` is signalled by the accept loop AFTER it has stopped accepting,
/// cancelled its watcher lease loops, drained, and removed its own rendezvous;
/// the session then writes the wire ACK and reports completion through `done` so
/// the loop never tears its runtime down mid-write.
pub(crate) struct ShutdownRequest {
    /// Carries the DRAIN RESULT, not merely a wake: `false` means the bounded
    /// drain did not complete, and the session must then answer with an UNDRAINED
    /// ack so `uninit --force` fails closed instead of deleting children behind a
    /// daemon that still holds work.
    pub(crate) ack: tokio::sync::oneshot::Sender<bool>,
    pub(crate) done: tokio::sync::oneshot::Receiver<()>,
}

/// The session-side capability for the control channel: the FULL project identity
/// a frame must name, plus the sender the accept loop listens on.
#[derive(Clone)]
pub(crate) struct ControlHandle {
    identity: Arc<str>,
    tx: tokio::sync::mpsc::UnboundedSender<ShutdownRequest>,
    /// The daemon's live status, for a status frame.
    status: Option<Arc<dyn Fn() -> serde_json::Value + Send + Sync>>,
    /// Coalesced sync coordinator for `action = "sync"` streaming frames.
    sync: Option<Arc<SyncCoordinator>>,
    /// Heartbeat cadence for streaming sync control frames.
    heartbeat_interval: Duration,
}

impl ControlHandle {
    pub(crate) fn new(
        identity: &str,
        tx: tokio::sync::mpsc::UnboundedSender<ShutdownRequest>,
    ) -> Self {
        Self {
            identity: Arc::from(identity),
            tx,
            status: None,
            sync: None,
            heartbeat_interval: SYNC_HEARTBEAT_INTERVAL,
        }
    }

    /// Answer status frames with `status`.
    pub(crate) fn with_status(
        mut self,
        status: Arc<dyn Fn() -> serde_json::Value + Send + Sync>,
    ) -> Self {
        self.status = Some(status);
        self
    }

    /// Answer `action = "sync"` streaming frames through `coordinator`.
    pub(crate) fn with_sync(mut self, coordinator: Arc<SyncCoordinator>) -> Self {
        self.sync = Some(coordinator);
        self
    }

    #[cfg(test)]
    pub(crate) fn with_heartbeat_interval(mut self, interval: Duration) -> Self {
        self.heartbeat_interval = interval;
        self
    }

    fn authorizes(&self, frame: &ControlFrame) -> bool {
        frame.authorizes_shutdown_of(&self.identity)
    }
}

/// The version this daemon announces in its hello: its own build's. A
/// `test-hooks` build may announce `REM_GRAPH_TEST_DAEMON_HELLO_VERSION`
/// instead, so a test can stand up a daemon that claims to be an older or a
/// newer release.
fn hello_version() -> String {
    #[cfg(feature = "test-hooks")]
    if let Ok(version) = std::env::var("REM_GRAPH_TEST_DAEMON_HELLO_VERSION") {
        return version;
    }
    env!("CARGO_PKG_VERSION").to_string()
}

/// Whether a `test-hooks` build was asked (`REM_GRAPH_TEST_DAEMON_IGNORE_CONTROL`)
/// to close every control frame's connection without an answer, the way a
/// wedged or pre-control-protocol daemon fails to drain. Always false in a
/// normal build.
fn ignores_control_frames() -> bool {
    #[cfg(feature = "test-hooks")]
    if std::env::var_os("REM_GRAPH_TEST_DAEMON_IGNORE_CONTROL").is_some() {
        return true;
    }
    false
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DaemonHello<'a> {
    #[serde(rename = "rem-graph")]
    pub rem_graph: &'a str,
    pub pid: u32,
    pub socket_path: String,
    pub protocol: u8,
}

/// Serve one async session over the daemon's tokio local-socket `stream`
/// through the rmcp handler: daemon hello on accept, optional client-hello pid
/// parse recorded BEFORE serving, force-close reap via the recorded recv fd
/// (unix), and no lost/duplicated bytes at the hello seam.
///
/// The handshake consumes only the first line; rmcp receives the same duplex
/// stream positioned at the next frame.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn serve_session_async(
    mut stream: AsyncStream,
    socket_path: String,
    registry: SessionRegistry,
    run_mcp: bool,
    project_services: Option<rem_graph_mcp::ProjectServiceBroker>,
    control: Option<ControlHandle>,
    worktrees: Arc<crate::worktrees::Worktrees>,
) -> Result<()> {
    let guard = registry.start_session();
    let session_id = guard.session_id();

    #[cfg(unix)]
    {
        use std::os::fd::{AsFd, AsRawFd};
        #[allow(irrefutable_let_patterns)]
        if let AsyncStream::UdSocket(uds) = &stream {
            registry.set_recv_fd(session_id, uds.as_fd().as_raw_fd());
        }
    }

    let version = hello_version();
    let hello = DaemonHello {
        rem_graph: &version,
        pid: std::process::id(),
        socket_path,
        protocol: crate::peer::EXPECTED_PROTOCOL as u8,
    };
    let hello_line = format!("{}\n", serde_json::to_string(&hello)?);
    stream.write_all(hello_line.as_bytes()).await?;
    stream.flush().await?;

    if !run_mcp && control.is_none() {
        return Ok(());
    }

    // The first-line read parks until the peer speaks, so it must observe the
    // registry's closing signal too — otherwise a connected-but-silent client would
    // keep the session count nonzero for the whole drain budget on platforms with
    // no raw-fd half-close.
    if registry.is_closing() {
        return Ok(());
    }
    let mut closing = registry.closing_signal();
    // Mark the current value seen so `changed()` awaits the NEXT edge.
    let _ = closing.borrow_and_update();
    let first = tokio::select! {
        read = read_first_line_bounded_async(&mut stream, MAX_HELLO_LINE_BYTES + 1) => read,
        _ = closing.changed() => {
            debug!("daemon session closed by shutdown drain before its first frame");
            return Ok(());
        }
    };
    let line = String::from_utf8_lossy(&first);

    // A CONTROL frame never reaches the request executor, so it never takes a
    // data-request shared index lease — that is what lets it be answered while
    // `uninit --force` holds the namespace's exclusive lease.
    if let Some(frame) = parse_control_frame(&line) {
        drop(guard);
        if ignores_control_frames() {
            debug!("test hook: closing a control frame's connection unanswered");
            return Ok(());
        }
        return serve_control_frame(stream, &frame, control.as_ref(), &worktrees, closing).await;
    }
    if !run_mcp {
        return Ok(());
    }
    // Protocol 2: a data session opens with a client hello naming the
    // worktree it reads. Without one there is no layer to answer from (the
    // worktree that started a region's daemon is any of the region's), so the
    // session is refused, never guessed.
    let Some(DaemonClientHello {
        host_pid,
        worktree: Some(project_root),
    }) = parse_client_hello(&line)
    else {
        tracing::warn!(
            "daemon session refused: its first line is not a client hello naming a worktree"
        );
        stream
            .write_all(unnamed_worktree_refusal().as_bytes())
            .await?;
        stream.flush().await?;
        return Ok(());
    };
    registry.set_pid(session_id, host_pid);
    // The worktree stays live (watched, synced) while the session lasts; the
    // gate checks every call. Starting a watcher touches the disk, so not on
    // the executor.
    let gate = worktrees.request_gate();
    let _live = {
        let worktree = project_root.clone();
        tokio::task::spawn_blocking(move || worktrees.attach(&worktree))
            .await
            .ok()
    };
    // Race the session against the registry's closing signal so a shutdown
    // control frame ACTIVELY ends this session (dropping the transport closes the
    // socket) instead of waiting for the client to disconnect.
    tokio::select! {
        served = rem_graph_mcp::rmcp_session::serve_session_rmcp_async_gated(
            stream,
            project_root,
            project_services,
            Some(gate),
        ) => {
            served?;
        }
        _ = closing.changed() => {
            debug!("daemon session closed by shutdown drain");
        }
    }
    Ok(())
}

/// The JSON-RPC error a data session gets when its first line names no
/// worktree (`notServed`, as a region gate's refusal).
fn unnamed_worktree_refusal() -> String {
    let error = serde_json::json!({
        "jsonrpc": "2.0",
        "id": null,
        "error": {
            "code": rem_graph_mcp::REQUEST_REFUSED_CODE,
            "message": "a daemon session must open with a client hello naming its worktree: {\"hostPid\": <pid>, \"worktree\": <path>}",
            "data": {"rem-graph": "notServed"},
        },
    });
    format!("{error}\n")
}

/// Answer one control frame on its own connection.
///
/// An unauthorized frame (foreign protocol version, unknown action, or another
/// project's identity) is refused with an undrained ACK and changes nothing. An
/// authorized frame hands the request to the accept loop, waits for the loop's
/// post-drain signal, writes the ACK, and reports completion.
async fn serve_control_frame(
    mut send: AsyncStream,
    frame: &ControlFrame,
    control: Option<&ControlHandle>,
    worktrees: &Arc<crate::worktrees::Worktrees>,
    closing: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    // A status frame changes nothing and answers at once.
    if let Some(status) = control
        .filter(|control| frame.asks_status_of(&control.identity))
        .and_then(|control| control.status.as_ref())
    {
        send.write_all(encode_control_line(&status()).as_bytes())
            .await?;
        send.flush().await?;
        return Ok(());
    }
    // A coalesced sync frame streams queued/heartbeat/progress/done frames
    // without entering the MCP data-session path or taking a reader lease.
    if let Some((coordinator, heartbeat_interval)) = control
        .filter(|control| frame.asks_sync_of(&control.identity))
        .and_then(|control| {
            control
                .sync
                .as_ref()
                .map(|sync| (Arc::clone(sync), control.heartbeat_interval))
        })
    {
        return serve_sync_control_frame(
            send,
            frame,
            coordinator,
            worktrees,
            closing,
            heartbeat_interval,
        )
        .await;
    }
    let Some(control) = control.filter(|control| control.authorizes(frame)) else {
        send.write_all(refusal_line(frame).as_bytes()).await?;
        send.flush().await?;
        return Ok(());
    };

    let (ack_tx, ack_rx) = tokio::sync::oneshot::channel();
    let (done_tx, done_rx) = tokio::sync::oneshot::channel();
    if control
        .tx
        .send(ShutdownRequest {
            ack: ack_tx,
            done: done_rx,
        })
        .is_err()
    {
        anyhow::bail!("daemon accept loop is gone; shutdown control frame cannot be served");
    }
    let drained = ack_rx
        .await
        .map_err(|_| anyhow::anyhow!("daemon drain ended without acknowledging shutdown"))?;
    // An incomplete drain answers with `drained: false`, which the caller treats as
    // unresponsive and therefore fail-closed. A success ack is emitted ONLY when
    // every session and lease loop actually finished.
    send.write_all(shutdown_reply_line(drained).as_bytes())
        .await?;
    send.flush().await?;
    let _ = done_tx.send(());
    Ok(())
}

/// Stream one `ControlFrame` `action = "sync"` request through `RegionGate` and
/// [`SyncCoordinator`], emitting periodic heartbeats and terminating promptly on
/// client disconnect or daemon shutdown drain.
async fn serve_sync_control_frame(
    stream: AsyncStream,
    frame: &ControlFrame,
    coordinator: Arc<SyncCoordinator>,
    worktrees: &Arc<crate::worktrees::Worktrees>,
    mut closing: tokio::sync::watch::Receiver<bool>,
    heartbeat_interval: Duration,
) -> Result<()> {
    let (mut read_half, mut write_half) = tokio::io::split(stream);

    async fn write_frame<W: tokio::io::AsyncWrite + Unpin>(
        writer: &mut W,
        frame: &SyncStreamFrame,
    ) -> Result<()> {
        writer
            .write_all(encode_control_line(frame).as_bytes())
            .await?;
        writer.flush().await?;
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
        )
        .await;
        return Ok(());
    }

    let Some(worktree) = frame.worktree.clone() else {
        write_frame(
            &mut write_half,
            &SyncStreamFrame::Error {
                status: SyncErrorCode::InvalidRequest,
                message: "sync control frame must specify a worktree path".to_string(),
                branch: None,
                region: None,
            },
        )
        .await?;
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
            write_frame(
                &mut write_half,
                &SyncStreamFrame::Error {
                    status,
                    message: refusal.message,
                    branch,
                    region,
                },
            )
            .await?;
            return Ok(());
        }
        Err(err) => {
            write_frame(
                &mut write_half,
                &SyncStreamFrame::Error {
                    status: SyncErrorCode::Failed,
                    message: format!("region gate task failed: {err}"),
                    branch: None,
                    region: None,
                },
            )
            .await?;
            return Ok(());
        }
    };

    // Reject `--reanchor` on root worktrees BEFORE coalescing so an invalid
    // request never poisons a valid `reanchor = false` waiter in the same batch.
    if frame.reanchor && !is_child_layer {
        write_frame(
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
        )
        .await?;
        return Ok(());
    }

    let mut sub = match coordinator.submit(&worktree, frame.reanchor) {
        Ok(sub) => sub,
        Err(SyncSubmitError::Cancelled) => {
            write_frame(
                &mut write_half,
                &SyncStreamFrame::Error {
                    status: SyncErrorCode::Cancelled,
                    message: "daemon is shutting down; sync request cancelled".to_string(),
                    branch: None,
                    region: None,
                },
            )
            .await?;
            return Ok(());
        }
        Err(SyncSubmitError::QueueFull { limit }) => {
            write_frame(
                &mut write_half,
                &SyncStreamFrame::Error {
                    status: SyncErrorCode::QueueFull,
                    message: format!("daemon sync queue reached its {limit}-waiter limit"),
                    branch: None,
                    region: None,
                },
            )
            .await?;
            return Ok(());
        }
    };

    let (mut phase, mut position) = match sub.current() {
        SyncBatchState::Queued { position } => {
            write_frame(&mut write_half, &SyncStreamFrame::Queued { position }).await?;
            (SyncPhase::Queued, Some(position))
        }
        SyncBatchState::Running { done, total } => {
            write_frame(&mut write_half, &SyncStreamFrame::Progress { done, total }).await?;
            (SyncPhase::Running, None)
        }
        SyncBatchState::Done(outcome) => {
            write_frame(
                &mut write_half,
                &SyncStreamFrame::Done {
                    outcome: SyncWireOutcome::from_outcome(&outcome),
                },
            )
            .await?;
            return Ok(());
        }
        SyncBatchState::Failed(err) => {
            write_frame(
                &mut write_half,
                &SyncStreamFrame::Error {
                    status: err.code,
                    message: err.message,
                    branch: None,
                    region: None,
                },
            )
            .await?;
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
                                branch: None,
                                region: None,
                            },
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

/// The wire reply for a completed (`true`) or INCOMPLETE (`false`) drain.
fn shutdown_reply_line(drained: bool) -> String {
    encode_control_line(&ControlAck::for_drain(drained))
}

/// The wire reply for an UNAUTHORIZED control frame: never drained, and the
/// frame's own action is echoed so the caller can see what was refused. Nothing
/// is mutated and no shutdown is scheduled.
fn refusal_line(frame: &ControlFrame) -> String {
    encode_control_line(&ControlAck {
        rem_graph_control: crate::control::CONTROL_PROTOCOL,
        action: frame.action.clone(),
        drained: false,
    })
}

/// Async analog of [`read_first_line_bounded`]: read from `recv` up to and
/// including the first `\n`, or `max` bytes, whichever comes first. Returns the
/// raw bytes read without consuming bytes from the following frame.
async fn read_first_line_bounded_async(recv: &mut AsyncStream, max: usize) -> Vec<u8> {
    let mut buf = Vec::with_capacity(64);
    let mut byte = [0u8; 1];
    while buf.len() < max {
        match recv.read(&mut byte).await {
            Ok(0) => break,
            Ok(_) => {
                buf.push(byte[0]);
                if byte[0] == b'\n' {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    buf
}

/// The session reader/writer bounds. The rmcp path (`serve_session_rmcp`) moves
/// the halves into a tokio runtime, so it needs `Send + Unpin + 'static`. A
/// blanket impl keeps these as zero-cost aliases over the real traits.
pub trait SessionReader: BufRead + Send + Unpin + 'static {}
impl<T: BufRead + Send + Unpin + 'static> SessionReader for T {}
pub trait SessionWriter: Write + Send + Unpin + 'static {}
impl<T: Write + Send + Unpin + 'static> SessionWriter for T {}

/// Buffer-safe generic recv seam (the T9 GENERIC SEAM): read the OPTIONAL
/// client-hello line from `reader`, surface the parsed host pid via
/// `on_client_pid` BEFORE blocking, then hand the SAME logical stream to
/// `serve_session_rmcp(reader, writer, ...)`. Also returns the parsed host pid (`Some`)
/// when the first line was a [`DaemonClientHello`], else `None`.
///
/// `on_client_pid` is invoked exactly once, immediately after the hello phase
/// and BEFORE the (blocking) rmcp serve loop, so a long-lived daemon can record
/// the pid in time for its dead-client sweep. Tests that only care about the
/// return value pass a no-op.
///
/// BUFFER SAFETY: there is exactly ONE reader. We read the first line's bytes
/// once. If they parse as a client-hello we consume them and continue with the
/// remaining `reader`. If they do NOT (a normal client whose first line is its
/// first JSON-RPC frame, OR a timed-out/partial read), we PREPEND the bytes we
/// already read back in front of `reader` via `Cursor::chain`, so the session
/// sees the complete, in-order stream and no byte is ever lost.
pub fn run_session_recv<R: SessionReader, W: SessionWriter>(
    reader: R,
    writer: W,
    project_root: PathBuf,
    run_mcp: bool,
) -> Result<Option<u32>> {
    run_session_recv_with(reader, writer, project_root, run_mcp, |_| {})
}

/// [`run_session_recv`] plus an `on_client_pid` hook fired right after the hello
/// phase and before the blocking run. See [`run_session_recv`] for the buffer
/// safety contract.
pub fn run_session_recv_with<R, W, F>(
    mut reader: R,
    writer: W,
    project_root: PathBuf,
    run_mcp: bool,
    on_client_pid: F,
) -> Result<Option<u32>>
where
    R: SessionReader,
    W: SessionWriter,
    F: FnOnce(Option<u32>),
{
    if !run_mcp {
        on_client_pid(None);
        return Ok(None);
    }

    // Read the first line's bytes ONCE, bounded by MAX_HELLO_LINE_BYTES + 1 (the
    // trailing newline). A timeout/partial read leaves whatever arrived in
    // `first`, which is then prepended intact below.
    let first = read_first_line_bounded(&mut reader, MAX_HELLO_LINE_BYTES + 1);

    let line = String::from_utf8_lossy(&first);
    if let Some(pid) = parse_client_hello_line(&line) {
        // It WAS a client-hello: surface the pid BEFORE blocking, then consume
        // it and serve the rest from the same reader (no bytes to prepend — the
        // hello line is fully consumed).
        on_client_pid(Some(pid));
        serve_stream(reader, writer, project_root)?;
        return Ok(Some(pid));
    }

    // NOT a hello: `first` is the first JSON-RPC frame (or partial bytes). We
    // must not lose it — prepend it in front of the remaining reader so the
    // session sees one continuous, in-order stream.
    on_client_pid(None);
    let chained = BufReader::new(std::io::Read::chain(Cursor::new(first), reader));
    serve_stream(chained, writer, project_root)?;
    Ok(None)
}

/// Serve one session's (hello-consumed) stream to EOF through the rmcp
/// [`RemGraphHandler`] (the sole MCP transport). Blocks until the reader hits
/// EOF (socket half/full-close), so the session thread returns and its
/// [`SessionGuard`] drops — preserving the dead-client reap contract.
fn serve_stream<R, W>(reader: R, writer: W, project_root: PathBuf) -> Result<()>
where
    R: SessionReader,
    W: SessionWriter,
{
    rem_graph_mcp::rmcp_session::serve_session_rmcp(reader, writer, project_root)
}

/// Read bytes from `reader` up to and including the first `\n`, or until `max`
/// bytes have been read, whichever comes first. Returns the raw bytes read
/// (which may be empty on immediate EOF/timeout, or a partial line on a bounded
/// stop). Uses one-byte reads so it consumes EXACTLY the first line and not a
/// byte more — the rest stays buffered in `reader` for the JSON-RPC layer.
fn read_first_line_bounded<R: BufRead>(reader: &mut R, max: usize) -> Vec<u8> {
    let mut buf = Vec::with_capacity(64);
    let mut byte = [0u8; 1];
    while buf.len() < max {
        match reader.read(&mut byte) {
            Ok(0) => break, // EOF
            Ok(_) => {
                buf.push(byte[0]);
                if byte[0] == b'\n' {
                    break;
                }
            }
            // Timeout (WouldBlock/TimedOut) or any read error: stop and hand
            // back whatever we have. Nothing is lost — partial bytes are
            // prepended by the caller.
            Err(_) => break,
        }
    }
    buf
}

pub fn read_daemon_hello(stream: &mut Stream) -> Result<serde_json::Value> {
    #[cfg(unix)]
    let _ = stream.set_recv_timeout(Some(std::time::Duration::from_millis(
        DAEMON_HELLO_TIMEOUT_MS,
    )));
    let result = (|| {
        let mut reader = BufReader::new(&*stream);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        Ok(serde_json::from_str(line.trim())?)
    })();
    #[cfg(unix)]
    let _ = stream.set_recv_timeout(None);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_client_hello_line_extracts_host_pid_from_valid_json() {
        assert_eq!(parse_client_hello_line("{\"hostPid\":4242}"), Some(4242));
        assert_eq!(parse_client_hello_line("  {\"hostPid\": 7}  \n"), Some(7));
    }

    #[test]
    fn parse_client_hello_line_rejects_non_hello_lines() {
        assert_eq!(parse_client_hello_line(""), None);
        assert_eq!(parse_client_hello_line("   "), None);
        assert_eq!(parse_client_hello_line("not json"), None);
        assert_eq!(
            parse_client_hello_line("{\"jsonrpc\":\"2.0\",\"id\":1}"),
            None
        );
        let too_long = format!(
            "{{\"hostPid\":1,\"pad\":\"{}\"}}",
            "x".repeat(MAX_HELLO_LINE_BYTES)
        );
        assert_eq!(parse_client_hello_line(&too_long), None);
    }

    #[test]
    fn run_session_recv_with_run_mcp_false_fires_none_pid_and_returns_none() {
        let reader = std::io::Cursor::new(Vec::<u8>::new());
        let writer = Vec::<u8>::new();
        let mut fired: Option<Option<u32>> = None;
        let result =
            run_session_recv_with(reader, writer, PathBuf::from("/tmp/unused"), false, |pid| {
                fired = Some(pid)
            })
            .expect("run_mcp=false short-circuits without serving");
        assert_eq!(result, None);
        assert_eq!(fired, Some(None));
    }

    #[test]
    fn session_registry_tracks_active_count_and_pid_and_dead_ids() {
        let registry = SessionRegistry::default();
        assert_eq!(registry.active_count(), 0);

        let guard = registry.start_session();
        let id = guard.session_id();
        assert_eq!(registry.active_count(), 1);

        registry.set_pid(id, 1234);
        let dead = registry.dead_session_ids(|pid| pid != 1234);
        assert_eq!(dead, vec![id]);
        let alive = registry.dead_session_ids(|_| true);
        assert!(alive.is_empty());

        drop(guard);
        assert_eq!(registry.active_count(), 0);
    }

    #[test]
    fn has_provably_alive_client_only_counts_known_live_pids() {
        let registry = SessionRegistry::default();
        // No sessions: nothing is provably alive.
        assert!(!registry.has_provably_alive_client(|_| true));

        // A session with NO announced pid is never provably alive (the phantom
        // class the sweep cannot verify) — even under an all-alive probe.
        let no_pid = registry.start_session();
        assert!(!registry.has_provably_alive_client(|_| true));

        // A session whose pid the probe reports dead is not provably alive.
        let dead = registry.start_session();
        registry.set_pid(dead.session_id(), 4242);
        assert!(!registry.has_provably_alive_client(|pid| pid != 4242));

        // A session whose pid the probe reports alive IS provably alive.
        let alive = registry.start_session();
        registry.set_pid(alive.session_id(), 1234);
        assert!(registry.has_provably_alive_client(|pid| pid == 1234));

        drop((no_pid, dead, alive));
    }

    #[test]
    fn shutdown_reply_reports_the_drain_result_and_a_refusal_is_never_drained() {
        let completed: ControlAck =
            serde_json::from_str(shutdown_reply_line(true).trim()).expect("ack json");
        assert!(
            completed.accepted(),
            "a completed drain acknowledges success"
        );

        let incomplete: ControlAck =
            serde_json::from_str(shutdown_reply_line(false).trim()).expect("ack json");
        assert!(
            !incomplete.accepted(),
            "an incomplete drain must NOT be acknowledged as success"
        );

        let foreign = ControlFrame::shutdown("another-project");
        let refusal: ControlAck =
            serde_json::from_str(refusal_line(&foreign).trim()).expect("refusal json");
        assert!(!refusal.accepted());
        assert_eq!(refusal.action, foreign.action);
    }

    #[test]
    fn close_all_sessions_is_observable_and_idempotent() {
        let registry = SessionRegistry::default();
        assert!(!registry.is_closing());
        let guard = registry.start_session();
        registry.close_all_sessions();
        assert!(
            registry.is_closing(),
            "the closing signal must be observable by every session"
        );
        // Idempotent: a second call is a no-op and a session that connects AFTER
        // the signal still observes it.
        registry.close_all_sessions();
        assert!(registry.is_closing());
        let late = registry.start_session();
        assert!(registry.is_closing());
        drop((guard, late));
    }

    #[test]
    fn session_registry_millis_since_active_advances_over_time() {
        let registry = SessionRegistry::default();
        let first = registry.millis_since_active();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let later = registry.millis_since_active();
        assert!(later >= first);
    }

    #[test]
    fn session_registry_start_bumps_last_active_to_recent() {
        let registry = SessionRegistry::default();
        std::thread::sleep(std::time::Duration::from_millis(10));
        let guard = registry.start_session();
        assert!(
            registry.millis_since_active() < 10,
            "starting a session resets last-active to now"
        );
        drop(guard);
    }

    #[test]
    fn session_registry_debug_reports_active_count() {
        let registry = SessionRegistry::default();
        let debug = format!("{registry:?}");
        assert!(debug.contains("SessionRegistry"));
        assert!(debug.contains("active"));
    }

    #[test]
    fn set_pid_on_unknown_session_is_a_noop() {
        let registry = SessionRegistry::default();
        registry.set_pid(9999, 1);
        assert_eq!(registry.active_count(), 0);
    }

    #[test]
    fn read_first_line_bounded_stops_at_newline_and_on_eof() {
        use std::io::BufReader;
        let mut reader = BufReader::new(std::io::Cursor::new(b"hello\nworld".to_vec()));
        let first = read_first_line_bounded(&mut reader, 64);
        assert_eq!(first, b"hello\n");
        let mut empty = BufReader::new(std::io::Cursor::new(Vec::<u8>::new()));
        assert!(read_first_line_bounded(&mut empty, 64).is_empty());
    }
}

#[cfg(all(test, unix))]
mod hello_timeout_tests {
    use std::thread;
    use std::time::{Duration, Instant};

    use interprocess::local_socket::traits::Listener as _;

    use crate::transport::{Rendezvous, bind, connect};

    #[test]
    fn read_daemon_hello_times_out_on_silent_socket() {
        let dir = std::env::temp_dir().join(format!(
            "cg-hello-timeout-{}-{}",
            std::process::id(),
            Instant::now().elapsed().as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let socket_path = dir.join("daemon.sock");
        let rendezvous = Rendezvous::from_socket_path(&socket_path);

        let listener = bind(&rendezvous).expect("bind listener");
        let acceptor = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                match listener.accept() {
                    Ok(stream) => {
                        thread::sleep(Duration::from_secs(4));
                        drop(stream);
                        return;
                    }
                    Err(_) if Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => return,
                }
            }
        });

        let mut stream = connect(&rendezvous).expect("connect to listener");
        let started = Instant::now();
        let result = super::read_daemon_hello(&mut stream);
        let elapsed = started.elapsed();

        assert!(
            result.is_err(),
            "a daemon that never sends a hello must surface as Err, not a value"
        );
        assert!(
            elapsed < Duration::from_millis(super::DAEMON_HELLO_TIMEOUT_MS + 1500),
            "hello read must give up near the bound, not hang (elapsed {elapsed:?})"
        );

        drop(stream);
        let _ = acceptor.join();
        let _ = std::fs::remove_dir_all(&dir);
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

    use super::{ControlHandle, SessionRegistry, serve_session_async};
    use crate::control::{
        CONTROL_PROTOCOL, ControlAck, DaemonSyncOutcome, SyncClientEvent, SyncStreamFrame,
        encode_control_line, request_daemon_sync_at,
    };
    use crate::paths::DaemonHome;
    use crate::peer::EXPECTED_PROTOCOL;
    use crate::region::RegionGate;
    use crate::sync_queue::{MAX_SYNC_WAITERS, SyncCoordinator, SyncErrorCode};
    use crate::transport::{Rendezvous, bind, bind_tokio};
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
