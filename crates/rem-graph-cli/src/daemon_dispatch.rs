//! CLI-to-daemon dispatch, lifecycle helpers, and fail-fast retry state machine.
//!
//! Short-lived CLI commands (`explore`, `semantic`, `prompt-hook`, `sync`) route through
//! the project's shared daemon when available so the static embedding model and
//! mmap vector segments stay warm across calls. Every failure mode is classified
//! explicitly so non-retryable errors (`ForeignDaemon`, `PermissionDenied`,
//! `DaemonRpcError`, timeout) fail fast on attempt 0 with zero sleeps, while
//! transient startup races use bounded backoff capped by `DAEMON_SPAWN_WAIT`.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::Value;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How long `explore` / `semantic` waits for the daemon's answer before
/// answering in-process instead.
pub(crate) const DAEMON_TOOL_TIMEOUT: Duration = Duration::from_secs(30);
/// The same wait for the prompt hook, which runs before every prompt and must
/// stay cheap: a daemon slower than this is skipped, not waited for.
pub(crate) const DAEMON_HOOK_TIMEOUT: Duration = Duration::from_secs(4);
/// Bounded ceiling CLI `explore`/`semantic` waits for a freshly spawned (or
/// newly replaced) daemon to bind its socket so parallel cold CLI calls share
/// one warm daemon instead of each scanning the DB in-process.
pub(crate) const DAEMON_SPAWN_WAIT: Duration = Duration::from_secs(2);
pub(crate) const DAEMON_READY_POLL: Duration = Duration::from_millis(25);
const MAX_CLI_DAEMON_ATTEMPTS: usize = 3;

/// What a session did about a running daemon of another build.
pub(crate) enum DaemonReplacement {
    /// The daemon of an older release drained on request; the project's
    /// rendezvous and writer slot are free for this install's daemon.
    Drained,
    /// The daemon keeps the project, for the reason given.
    Kept(String),
}

/// Replace a running daemon only when it is an OLDER plain `X.Y.Z` release
/// (upstream #2343): ask it to drain over its control channel, which is bound
/// to this project's identity, so nothing is ever signalled by pid. A daemon of
/// a newer release, a prerelease or an unknown version is never stopped, so two
/// installs cannot take turns replacing each other's daemon, and one that does
/// not acknowledge the drain keeps the project and its writer slot.
pub(crate) fn replace_older_daemon(project_root: &Path) -> DaemonReplacement {
    use rem_graph_daemon::{DaemonPeer, ShutdownOutcome};

    let hello = match rem_graph_daemon::recorded_socket_path(project_root)
        .and_then(|socket| rem_graph_daemon::attach_to_daemon(&socket))
    {
        Ok(client) => client.hello,
        Err(error) => {
            return DaemonReplacement::Kept(format!(
                "the project's daemon could not be reached ({error:#})"
            ));
        }
    };
    let version = match rem_graph_daemon::classify_daemon_hello(&hello) {
        DaemonPeer::OlderRelease { version } => version,
        DaemonPeer::Same => {
            return DaemonReplacement::Kept(
                "the project's daemon is this build but did not accept the session".to_string(),
            );
        }
        DaemonPeer::Foreign {
            version: Some(version),
        } => {
            return DaemonReplacement::Kept(format!(
                "the project's daemon runs rem-graph {version}, which rem-graph {VERSION} never \
                 replaces"
            ));
        }
        DaemonPeer::Foreign { version: None } => {
            return DaemonReplacement::Kept(
                "the project's daemon runs an unknown rem-graph version, which is never replaced"
                    .to_string(),
            );
        }
    };
    // The frame goes only to a daemon whose hello, on the shutdown connection
    // itself, is the older release classified above: a daemon that took the
    // project in between is never asked.
    let classified = version.clone();
    let is_classified = move |hello: &Value| {
        matches!(
            rem_graph_daemon::classify_daemon_hello(hello),
            DaemonPeer::OlderRelease { version } if version == classified
        )
    };
    // Bound to the region daemon's own identity (resolved inside), so a child
    // worktree replaces its region's older daemon like the root worktree does.
    match rem_graph_daemon::request_daemon_shutdown_of(project_root, is_classified) {
        Ok(ShutdownOutcome::Drained { pid }) => {
            tracing::info!(
                pid,
                %version,
                "replaced the daemon an older rem-graph install left running"
            );
            DaemonReplacement::Drained
        }
        Ok(ShutdownOutcome::NoDaemon) => DaemonReplacement::Drained,
        Ok(ShutdownOutcome::Unresponsive { pid, detail }) => DaemonReplacement::Kept(format!(
            "the rem-graph {version} daemon (pid {pid}) did not drain when asked ({detail})"
        )),
        Ok(ShutdownOutcome::Declined { pid, detail }) => DaemonReplacement::Kept(format!(
            "the project's daemon (pid {pid}) is no longer the rem-graph {version} one ({detail})"
        )),
        Err(error) => DaemonReplacement::Kept(format!(
            "the rem-graph {version} daemon could not be asked to drain ({error:#})"
        )),
    }
}

/// Fire-and-forget spawn of the shared daemon on a cold start so subsequent
/// sessions attach warm. Best-effort: errors are logged and swallowed (this
/// session serves direct regardless), and the daemon's own pid lock guarantees
/// N concurrent cold starts do not produce N daemons. Does NOT block on socket
/// readiness — that would reintroduce the handshake stall this fix removes.
pub(crate) fn spawn_shared_daemon_best_effort(project_root: &Path, no_watch: bool) -> bool {
    spawn_shared_daemon_observed_best_effort(project_root, no_watch).is_some()
}

pub(crate) fn spawn_shared_daemon_observed_best_effort(
    project_root: &Path,
    no_watch: bool,
) -> Option<Arc<AtomicBool>> {
    match std::env::current_exe() {
        Ok(exe) => {
            match rem_graph_daemon::spawn_detached_daemon_observed(&exe, project_root, no_watch) {
                Ok(exited) => {
                    tracing::debug!("spawned shared daemon");
                    Some(exited)
                }
                Err(err) => {
                    tracing::debug!(error = %err, "daemon spawn failed; serving direct only");
                    None
                }
            }
        }
        Err(err) => {
            tracing::debug!(error = %err, "current_exe unavailable; serving direct only");
            None
        }
    }
}

/// Self-heal a project's stale daemon artifacts on a failed daemon attach when
/// the recorded pid is not alive (Fix A): removes the dead daemon's leftover
/// `daemon.sock` + pid lock so the NEXT `serve --mcp` spawns a fresh daemon
/// instead of re-attaching to a socket that never answers. Liveness-gated — a
/// LIVE daemon's artifacts are preserved — so it is safe on any attach failure;
/// the session is served regardless.
pub(crate) fn heal_stale_daemon_if_dead(project_root: &Path) {
    if rem_graph_daemon::clear_stale_daemon_socket(project_root) {
        tracing::debug!("cleared stale daemon artifacts (dead pid) so the next start spawns fresh");
    }
}

pub(crate) fn daemon_already_running(project_root: &Path) -> bool {
    let Ok(pid_path) = rem_graph_daemon::daemon_pid_path(project_root) else {
        return false;
    };
    let Ok(raw) = fs::read_to_string(&pid_path) else {
        return false;
    };
    rem_graph_daemon::decode_lock_info(&raw)
        .filter(|info| info.pid > 0)
        .is_some_and(|info| rem_graph_daemon::is_process_alive(info.pid))
}

pub(crate) fn daemon_opt_out() -> bool {
    std::env::var(rem_graph_daemon::REM_GRAPH_NO_DAEMON).as_deref() == Ok("1")
}

pub(crate) fn is_daemon_internal() -> bool {
    std::env::var(rem_graph_daemon::REM_GRAPH_DAEMON_INTERNAL).as_deref() == Ok("1")
}

#[derive(Debug, PartialEq, Eq)]
pub enum ServeMode {
    Direct,
    BeDaemon,
    SpawnOrProxy,
}

pub fn select_serve_mode(
    no_daemon: bool,
    is_daemon_internal: bool,
    has_rem_graph: bool,
) -> ServeMode {
    if no_daemon {
        ServeMode::Direct
    } else if is_daemon_internal {
        ServeMode::BeDaemon
    } else if !has_rem_graph {
        ServeMode::Direct
    } else {
        ServeMode::SpawnOrProxy
    }
}

fn has_io_kind(error: &anyhow::Error, predicate: impl Fn(ErrorKind) -> bool) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<std::io::Error>()
            .is_some_and(|io_err| predicate(io_err.kind()))
    })
}

pub(crate) fn has_permission_denied(error: &anyhow::Error) -> bool {
    has_io_kind(error, |kind| kind == ErrorKind::PermissionDenied)
}

fn is_transient_transport_error(error: &anyhow::Error) -> bool {
    if has_io_kind(error, |kind| {
        matches!(
            kind,
            ErrorKind::NotFound
                | ErrorKind::ConnectionRefused
                | ErrorKind::ConnectionReset
                | ErrorKind::ConnectionAborted
                | ErrorKind::BrokenPipe
                | ErrorKind::UnexpectedEof
        )
    }) {
        return true;
    }
    error
        .to_string()
        .contains("daemon closed the session before answering")
}

/// Exponential backoff for transient connect races against a live daemon
/// (`25ms`, `50ms`, `100ms`), bounded by `remaining`.
fn transient_backoff(attempt: usize, remaining: Duration) -> Duration {
    let shift = u32::try_from(attempt.min(2)).unwrap_or(2);
    let base = DAEMON_READY_POLL.saturating_mul(1u32 << shift);
    base.min(remaining)
}

trait DispatchOps {
    fn is_running(&mut self, project: &Path) -> bool;
    fn heal_stale(&mut self, project: &Path);
    fn spawn_observed(&mut self, project: &Path) -> Option<Arc<AtomicBool>>;
    fn recorded_socket(&mut self, project: &Path) -> Option<PathBuf>;
    fn rendezvous_accepts(&mut self, socket: &Path) -> bool;
    fn replace_older(&mut self, project: &Path) -> DaemonReplacement;
    fn call_tool(
        &mut self,
        socket: &Path,
        project: &Path,
        tool: &str,
        args: Value,
        timeout: Duration,
    ) -> anyhow::Result<Value>;
    fn request_sync(
        &mut self,
        project: &Path,
        reanchor: bool,
        on_event: &mut dyn FnMut(rem_graph_daemon::SyncClientEvent),
    ) -> anyhow::Result<rem_graph_daemon::DaemonSyncOutcome>;
    fn now(&mut self) -> Instant {
        Instant::now()
    }
    fn sleep(&mut self, duration: Duration) {
        if !duration.is_zero() {
            std::thread::sleep(duration);
        }
    }
}

struct SystemDispatchOps;

impl DispatchOps for SystemDispatchOps {
    fn is_running(&mut self, project: &Path) -> bool {
        daemon_already_running(project)
    }

    fn heal_stale(&mut self, project: &Path) {
        heal_stale_daemon_if_dead(project);
    }

    fn spawn_observed(&mut self, project: &Path) -> Option<Arc<AtomicBool>> {
        spawn_shared_daemon_observed_best_effort(project, false)
    }

    fn recorded_socket(&mut self, project: &Path) -> Option<PathBuf> {
        rem_graph_daemon::recorded_socket_path(project).ok()
    }

    fn rendezvous_accepts(&mut self, socket: &Path) -> bool {
        rem_graph_daemon::rendezvous_accepts(socket)
    }

    fn replace_older(&mut self, project: &Path) -> DaemonReplacement {
        replace_older_daemon(project)
    }

    fn call_tool(
        &mut self,
        socket: &Path,
        project: &Path,
        tool: &str,
        args: Value,
        timeout: Duration,
    ) -> anyhow::Result<Value> {
        rem_graph_daemon::call_tool(socket, project, tool, args, timeout)
    }

    fn request_sync(
        &mut self,
        project: &Path,
        reanchor: bool,
        on_event: &mut dyn FnMut(rem_graph_daemon::SyncClientEvent),
    ) -> anyhow::Result<rem_graph_daemon::DaemonSyncOutcome> {
        rem_graph_daemon::request_daemon_sync(project, reanchor, on_event)
    }
}

/// Poll until the project's daemon is live and its recorded socket accepts,
/// bounded by `deadline`. When `child_exited` is provided and flips to `true`
/// while no live daemon holds the pid lock across one confirmation poll
/// (`DAEMON_READY_POLL`), bail early so sandboxed bind failures do not burn
/// the full `DAEMON_SPAWN_WAIT`.
fn wait_for_daemon_socket_with(
    ops: &mut impl DispatchOps,
    project: &Path,
    deadline: Instant,
    child_exited: Option<&AtomicBool>,
) -> Option<PathBuf> {
    let mut confirm_exit = false;
    loop {
        let running = ops.is_running(project);
        if running
            && let Some(socket) = ops.recorded_socket(project)
            && ops.rendezvous_accepts(&socket)
        {
            return Some(socket);
        }
        if child_exited.is_some_and(|flag| flag.load(Ordering::Acquire)) && !running {
            if confirm_exit {
                tracing::debug!(
                    reason = "spawn_exited",
                    "spawned daemon exited without publishing a live daemon; answering in-process"
                );
                return None;
            }
            confirm_exit = true;
        } else {
            confirm_exit = false;
        }
        let now = ops.now();
        if now >= deadline {
            tracing::debug!(
                reason = "spawn_timeout",
                "daemon socket did not become ready before deadline; answering in-process"
            );
            return None;
        }
        ops.sleep(DAEMON_READY_POLL.min(deadline.saturating_duration_since(now)));
    }
}

/// Drain an older release daemon once, spawn a replacement, and wait within
/// `spawn_wait` for its socket to accept connections.
fn replace_older_and_wait_with(
    ops: &mut impl DispatchOps,
    project: &Path,
    spawn_wait: Duration,
) -> Option<PathBuf> {
    if !matches!(ops.replace_older(project), DaemonReplacement::Drained) {
        return None;
    }
    let child_exited = ops.spawn_observed(project)?;
    let replace_deadline = ops.now() + spawn_wait;
    wait_for_daemon_socket_with(ops, project, replace_deadline, Some(&child_exited))
}

/// Run `tool` on the project's shared daemon, which keeps the semantic model
/// and chunk index loaded across calls, so a short-lived caller does not load
/// them each time. `None` means "answer in-process": daemons are opted out
/// (`REM_GRAPH_NO_DAEMON=1`); semantic search is off or has no model for this
/// caller (there is nothing to keep loaded, and the daemon reads its own
/// environment, not ours, so `REM_GRAPH_SEMANTIC=0` must not reach it); the
/// root is too broad for a daemon; the call failed; or no daemon came up within
/// `spawn_wait` (zero for the prompt hook, which stays fire-and-forget).
pub(crate) fn call_via_daemon(
    project: &Path,
    tool: &str,
    args: &Value,
    timeout: Duration,
    spawn_wait: Duration,
) -> Option<rem_graph_mcp::protocol::ToolResult> {
    if daemon_opt_out()
        || rem_graph_watch::chunks::semantic_model_dir().is_err()
        || rem_graph_watch::too_broad_root_reason(project).is_some()
    {
        return None;
    }
    let mut ops = SystemDispatchOps;
    call_via_daemon_with(&mut ops, project, tool, args, timeout, spawn_wait)
}

fn call_via_daemon_with(
    ops: &mut impl DispatchOps,
    project: &Path,
    tool: &str,
    args: &Value,
    timeout: Duration,
    spawn_wait: Duration,
) -> Option<rem_graph_mcp::protocol::ToolResult> {
    let spawn_deadline = ops.now() + spawn_wait;
    let mut next_socket = if !ops.is_running(project) {
        ops.heal_stale(project);
        let child_exited = ops.spawn_observed(project)?;
        if spawn_wait.is_zero() {
            return None;
        }
        Some(wait_for_daemon_socket_with(
            ops,
            project,
            spawn_deadline,
            Some(&child_exited),
        )?)
    } else {
        None
    };

    let mut replaced_older = false;
    for attempt in 0..MAX_CLI_DAEMON_ATTEMPTS {
        let socket = match next_socket.take() {
            Some(socket) => socket,
            // When a daemon is already running, try `recorded_socket` directly
            // without pre-probing via `rendezvous_accepts` so `PermissionDenied`
            // (sandboxed UDS on Unix or ACL/sandbox on Windows) surfaces on
            // attempt 0 with zero polling.
            None => match ops.recorded_socket(project) {
                Some(socket) => socket,
                None if !spawn_wait.is_zero() => {
                    wait_for_daemon_socket_with(ops, project, spawn_deadline, None)?
                }
                None => return None,
            },
        };

        match ops.call_tool(&socket, project, tool, args.clone(), timeout) {
            Ok(reply) => {
                let text = reply["content"]
                    .as_array()?
                    .iter()
                    .filter_map(|c| c["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                let mut result = rem_graph_mcp::protocol::ToolResult::text(text);
                result.is_error = reply["isError"].as_bool().filter(|e| *e);
                return Some(result);
            }
            Err(error) if error.is::<rem_graph_daemon::ForeignDaemon>() => {
                tracing::debug!(
                    reason = "foreign_daemon",
                    %error,
                    "foreign daemon running; answering in-process"
                );
                return None;
            }
            Err(error) if has_permission_denied(&error) => {
                tracing::debug!(
                    reason = "permission_denied",
                    error = %format!("{error:#}"),
                    "daemon socket permission denied; answering in-process"
                );
                return None;
            }
            Err(error) if error.is::<rem_graph_daemon::DaemonRpcError>() => {
                tracing::debug!(
                    reason = "rpc_error",
                    %error,
                    "daemon returned a non-retryable JSON-RPC error; answering in-process"
                );
                return None;
            }
            Err(error) if error.is::<rem_graph_daemon::OlderDaemon>() => {
                if spawn_wait.is_zero() {
                    tracing::debug!(
                        reason = "older_daemon_hook_skip",
                        %error,
                        "older daemon running during fire-and-forget call; answering in-process"
                    );
                    return None;
                }
                if replaced_older {
                    tracing::debug!(
                        reason = "older_daemon_persisted",
                        %error,
                        "older daemon still running after replacement; answering in-process"
                    );
                    return None;
                }
                replaced_older = true;
                if let Some(socket) = replace_older_and_wait_with(ops, project, spawn_wait) {
                    next_socket = Some(socket);
                    continue;
                }
                tracing::debug!(%error, "older daemon not replaced; answering in-process");
                return None;
            }
            Err(error) if error.is::<rem_graph_daemon::WrongRegion>() => {
                if !ops.is_running(project) && !spawn_wait.is_zero() && ops.now() < spawn_deadline {
                    ops.heal_stale(project);
                    if let Some(child_exited) = ops.spawn_observed(project) {
                        next_socket = wait_for_daemon_socket_with(
                            ops,
                            project,
                            spawn_deadline,
                            Some(&child_exited),
                        );
                    }
                }
                continue;
            }
            Err(error) if is_transient_transport_error(&error) => {
                // Handle a stale socket or a daemon still binding/listening on
                // its socket during a concurrent cold start.
                let now = ops.now();
                if attempt + 1 < MAX_CLI_DAEMON_ATTEMPTS
                    && !spawn_wait.is_zero()
                    && now < spawn_deadline
                {
                    if !ops.is_running(project) {
                        ops.heal_stale(project);
                        let Some(exited) = ops.spawn_observed(project) else {
                            tracing::debug!(%error, "daemon tool call failed; answering in-process");
                            return None;
                        };
                        if let Some(socket) =
                            wait_for_daemon_socket_with(ops, project, spawn_deadline, Some(&exited))
                        {
                            next_socket = Some(socket);
                            continue;
                        }
                    } else {
                        // Daemon pid is live (e.g., socket file created before
                        // `listen()` completes): back off before retrying so we
                        // never tight-spin across all attempts in <1ms.
                        let remaining = spawn_deadline.saturating_duration_since(now);
                        ops.sleep(transient_backoff(attempt, remaining));
                        if let Some(socket) =
                            wait_for_daemon_socket_with(ops, project, spawn_deadline, None)
                        {
                            next_socket = Some(socket);
                            continue;
                        }
                    }
                }
                tracing::debug!(
                    reason = "transient_transport_exhausted",
                    %error,
                    "daemon tool call failed; answering in-process"
                );
                return None;
            }
            Err(error) => {
                tracing::debug!(
                    reason = "call_failed",
                    %error,
                    "daemon tool call failed; answering in-process"
                );
                return None;
            }
        }
    }
    None
}

/// Route `rem-graph sync` through the project's already-running daemon so
/// concurrent callers and watcher batches coalesce on the daemon's 2-slot
/// `SyncCoordinator` instead of contending on `sync.lock`.
///
/// Returns:
/// - `Ok(Some(outcome))` when the daemon ran (or coalesced) the sync.
/// - `Ok(None)` when the caller should fall back to a direct local sync
///   (no live daemon, `REM_GRAPH_NO_DAEMON=1`, broad root, `PermissionDenied`,
///   `ForeignDaemon`, `Unsupported`, `Unavailable`, or an older daemon that
///   could not be replaced).
/// - `Err(err)` when the daemon rejected or failed the sync closed
///   (`Paused`, `InvalidRequest`, `NotServed`, `QueueFull`, `Cancelled`, or a
///   sync/heartbeat failure).
pub(crate) fn sync_via_daemon(
    project: &Path,
    reanchor: bool,
    on_event: &mut dyn FnMut(rem_graph_daemon::SyncClientEvent),
) -> anyhow::Result<Option<rem_graph_watch::SyncOutcome>> {
    if daemon_opt_out() || rem_graph_watch::too_broad_root_reason(project).is_some() {
        return Ok(None);
    }
    let mut ops = SystemDispatchOps;
    sync_via_daemon_with(&mut ops, project, reanchor, DAEMON_SPAWN_WAIT, on_event)
}

fn sync_via_daemon_with(
    ops: &mut impl DispatchOps,
    project: &Path,
    reanchor: bool,
    spawn_wait: Duration,
    on_event: &mut dyn FnMut(rem_graph_daemon::SyncClientEvent),
) -> anyhow::Result<Option<rem_graph_watch::SyncOutcome>> {
    use rem_graph_daemon::DaemonSyncOutcome;

    if !ops.is_running(project) {
        return Ok(None);
    }

    let mut replaced_older = false;
    for _attempt in 0..MAX_CLI_DAEMON_ATTEMPTS {
        match ops.request_sync(project, reanchor, on_event)? {
            DaemonSyncOutcome::Done(outcome) => return Ok(Some(outcome)),
            DaemonSyncOutcome::ForeignDaemon { detail } => {
                tracing::debug!(
                    reason = "foreign_daemon",
                    %detail,
                    "foreign daemon running; falling back to direct sync"
                );
                return Ok(None);
            }
            DaemonSyncOutcome::Unsupported { detail } => {
                tracing::debug!(
                    reason = "unsupported_sync_control",
                    %detail,
                    "daemon does not support streaming sync; falling back to direct sync"
                );
                return Ok(None);
            }
            DaemonSyncOutcome::Unavailable {
                detail,
                permission_denied: true,
            } => {
                tracing::debug!(
                    reason = "permission_denied",
                    %detail,
                    "daemon socket permission denied; falling back to direct sync"
                );
                return Ok(None);
            }
            DaemonSyncOutcome::Unavailable {
                detail,
                permission_denied: false,
            } => {
                if !ops.is_running(project) {
                    ops.heal_stale(project);
                }
                tracing::debug!(
                    reason = "daemon_unavailable",
                    %detail,
                    "daemon unavailable for sync; falling back to direct sync"
                );
                return Ok(None);
            }
            DaemonSyncOutcome::OlderDaemon { version } => {
                if replaced_older {
                    tracing::debug!(
                        reason = "older_daemon_persisted",
                        %version,
                        "older daemon still running after replacement; falling back to direct sync"
                    );
                    return Ok(None);
                }
                replaced_older = true;
                if replace_older_and_wait_with(ops, project, spawn_wait).is_some() {
                    continue;
                }
                tracing::debug!(
                    reason = "older_daemon_not_replaced",
                    %version,
                    "older daemon not replaced; falling back to direct sync"
                );
                return Ok(None);
            }
            DaemonSyncOutcome::WrongRegion {
                message,
                branch,
                region,
            } => {
                tracing::debug!(
                    reason = "wrong_region",
                    %message,
                    ?branch,
                    ?region,
                    "daemon reported wrong region for sync; re-resolving"
                );
                continue;
            }
            DaemonSyncOutcome::Failed { code, message } => {
                tracing::debug!(
                    reason = "daemon_sync_failed",
                    ?code,
                    %message,
                    "daemon sync failed closed"
                );
                anyhow::bail!("{message}");
            }
        }
    }
    tracing::debug!(
        reason = "wrong_region_exhausted",
        "daemon sync exhausted region retries; falling back to direct sync"
    );
    Ok(None)
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use serde_json::json;

    use super::*;

    struct FakeOps {
        running: bool,
        running_after_polls: Option<(usize, bool)>,
        accepts: bool,
        accepts_after_polls: Option<(usize, bool)>,
        socket: Option<PathBuf>,
        replace_result: fn() -> DaemonReplacement,
        call_results: VecDeque<anyhow::Result<Value>>,
        sync_results: VecDeque<anyhow::Result<rem_graph_daemon::DaemonSyncOutcome>>,
        spawn_exited: Option<Arc<AtomicBool>>,
        now: Instant,
        polls: usize,
        call_count: usize,
        sync_count: usize,
        replace_count: usize,
        spawn_count: usize,
        heal_stale_count: usize,
        sleeps: Vec<Duration>,
    }

    impl FakeOps {
        fn new() -> Self {
            Self {
                running: true,
                running_after_polls: None,
                accepts: true,
                accepts_after_polls: None,
                socket: Some(PathBuf::from("/tmp/fake-rem-graph.sock")),
                replace_result: || DaemonReplacement::Drained,
                call_results: VecDeque::new(),
                sync_results: VecDeque::new(),
                spawn_exited: Some(Arc::new(AtomicBool::new(false))),
                now: Instant::now(),
                polls: 0,
                call_count: 0,
                sync_count: 0,
                replace_count: 0,
                spawn_count: 0,
                heal_stale_count: 0,
                sleeps: Vec::new(),
            }
        }
    }

    impl DispatchOps for FakeOps {
        fn is_running(&mut self, _project: &Path) -> bool {
            self.polls += 1;
            if let Some((threshold, value)) = self.running_after_polls
                && self.polls >= threshold
            {
                self.running = value;
            }
            self.running
        }

        fn heal_stale(&mut self, _project: &Path) {
            self.heal_stale_count += 1;
        }

        fn spawn_observed(&mut self, _project: &Path) -> Option<Arc<AtomicBool>> {
            self.spawn_count += 1;
            self.spawn_exited.clone()
        }

        fn recorded_socket(&mut self, _project: &Path) -> Option<PathBuf> {
            self.socket.clone()
        }

        fn rendezvous_accepts(&mut self, _socket: &Path) -> bool {
            if let Some((threshold, value)) = self.accepts_after_polls
                && self.polls >= threshold
            {
                self.accepts = value;
            }
            self.accepts
        }

        fn replace_older(&mut self, _project: &Path) -> DaemonReplacement {
            self.replace_count += 1;
            (self.replace_result)()
        }

        fn call_tool(
            &mut self,
            _socket: &Path,
            _project: &Path,
            _tool: &str,
            _args: Value,
            _timeout: Duration,
        ) -> anyhow::Result<Value> {
            self.call_count += 1;
            self.call_results
                .pop_front()
                .unwrap_or_else(|| anyhow::bail!("unexpected extra call_tool attempt"))
        }

        fn request_sync(
            &mut self,
            _project: &Path,
            _reanchor: bool,
            _on_event: &mut dyn FnMut(rem_graph_daemon::SyncClientEvent),
        ) -> anyhow::Result<rem_graph_daemon::DaemonSyncOutcome> {
            self.sync_count += 1;
            self.sync_results
                .pop_front()
                .unwrap_or_else(|| anyhow::bail!("unexpected extra request_sync attempt"))
        }

        fn now(&mut self) -> Instant {
            self.now
        }

        fn sleep(&mut self, duration: Duration) {
            self.sleeps.push(duration);
            self.now += duration;
        }
    }

    fn ok_reply(text: &str) -> anyhow::Result<Value> {
        Ok(json!({ "content": [{ "type": "text", "text": text }] }))
    }

    #[test]
    fn has_permission_denied_detects_nested_io_error() {
        let eperm = anyhow::Error::new(std::io::Error::new(
            ErrorKind::PermissionDenied,
            "Operation not permitted",
        ))
        .context("connecting to daemon socket");
        assert!(has_permission_denied(&eperm));

        let refused = anyhow::Error::new(std::io::Error::new(
            ErrorKind::ConnectionRefused,
            "connection refused",
        ))
        .context("connecting to daemon socket");
        assert!(!has_permission_denied(&refused));
    }

    #[test]
    fn call_via_daemon_fails_fast_on_permission_denied_with_zero_retries_and_zero_sleeps() {
        let mut ops = FakeOps::new();
        // Even if `rendezvous_accepts` would return false (e.g. Windows
        // connect EPERM or unreadable socket parent), `call_tool` is attempted
        // directly and fails fast on attempt 0.
        ops.accepts = false;
        ops.call_results
            .push_back(Err(anyhow::Error::new(std::io::Error::new(
                ErrorKind::PermissionDenied,
                "Operation not permitted",
            ))
            .context("connecting to daemon socket")));

        let res = call_via_daemon_with(
            &mut ops,
            Path::new("/tmp/project"),
            "rem_graph_semantic",
            &json!({"query": "q"}),
            DAEMON_TOOL_TIMEOUT,
            DAEMON_SPAWN_WAIT,
        );
        assert!(res.is_none());
        assert_eq!(ops.call_count, 1, "PermissionDenied must never be retried");
        assert!(
            ops.sleeps.is_empty(),
            "PermissionDenied must not sleep or poll: {:?}",
            ops.sleeps
        );
        assert_eq!(ops.spawn_count, 0);
    }

    #[test]
    fn call_via_daemon_fails_fast_on_foreign_daemon_and_rpc_error() {
        for err in [
            anyhow::Error::from(rem_graph_daemon::ForeignDaemon("99.0.0".into())),
            anyhow::Error::from(rem_graph_daemon::DaemonRpcError("invalid params".into())),
            anyhow::Error::new(std::io::Error::new(ErrorKind::TimedOut, "timed out")),
        ] {
            let mut ops = FakeOps::new();
            ops.call_results.push_back(Err(err));
            let res = call_via_daemon_with(
                &mut ops,
                Path::new("/tmp/project"),
                "rem_graph_semantic",
                &json!({"query": "q"}),
                DAEMON_TOOL_TIMEOUT,
                DAEMON_SPAWN_WAIT,
            );
            assert!(res.is_none());
            assert_eq!(ops.call_count, 1);
            assert!(ops.sleeps.is_empty());
            assert_eq!(ops.replace_count, 0);
        }
    }

    #[test]
    fn call_via_daemon_backs_off_on_live_daemon_connection_refused_and_recovers() {
        let mut ops = FakeOps::new();
        ops.call_results
            .push_back(Err(anyhow::Error::new(std::io::Error::new(
                ErrorKind::ConnectionRefused,
                "refused",
            ))));
        ops.call_results.push_back(ok_reply("hit"));

        let res = call_via_daemon_with(
            &mut ops,
            Path::new("/tmp/project"),
            "rem_graph_semantic",
            &json!({"query": "q"}),
            DAEMON_TOOL_TIMEOUT,
            DAEMON_SPAWN_WAIT,
        )
        .expect("should recover after bounded backoff");
        assert_eq!(res.content[0].text, "hit");
        assert_eq!(ops.call_count, 2);
        assert_eq!(
            ops.sleeps,
            vec![DAEMON_READY_POLL],
            "transient connect failure against a live daemon must back off instead of tight-spinning"
        );
    }

    #[test]
    fn call_via_daemon_skips_synchronous_older_drain_when_spawn_wait_is_zero() {
        let mut ops = FakeOps::new();
        ops.call_results
            .push_back(Err(rem_graph_daemon::OlderDaemon("0.1.0".into()).into()));

        let res = call_via_daemon_with(
            &mut ops,
            Path::new("/tmp/project"),
            "rem_graph_explore",
            &json!({"query": "q"}),
            DAEMON_HOOK_TIMEOUT,
            Duration::ZERO,
        );
        assert!(res.is_none());
        assert_eq!(ops.call_count, 1);
        assert_eq!(
            ops.replace_count, 0,
            "fire-and-forget prompt hook must not block on synchronous older-daemon drain"
        );
        assert!(ops.sleeps.is_empty());
    }

    #[test]
    fn call_via_daemon_replaces_older_daemon_at_most_once() {
        let mut ops = FakeOps::new();
        ops.call_results
            .push_back(Err(rem_graph_daemon::OlderDaemon("0.1.0".into()).into()));
        ops.call_results
            .push_back(Err(rem_graph_daemon::OlderDaemon("0.1.0".into()).into()));

        let res = call_via_daemon_with(
            &mut ops,
            Path::new("/tmp/project"),
            "rem_graph_semantic",
            &json!({"query": "q"}),
            DAEMON_TOOL_TIMEOUT,
            DAEMON_SPAWN_WAIT,
        );
        assert!(res.is_none());
        assert_eq!(
            ops.replace_count, 1,
            "must replace older daemon at most once"
        );
        assert_eq!(ops.call_count, 2);
    }

    #[test]
    fn wait_for_daemon_socket_exits_early_when_spawned_child_exits_and_no_daemon_runs() {
        let mut ops = FakeOps::new();
        ops.running = false;
        ops.accepts = false;
        let exited = Arc::new(AtomicBool::new(true));
        let deadline = ops.now + DAEMON_SPAWN_WAIT;

        let socket = wait_for_daemon_socket_with(
            &mut ops,
            Path::new("/tmp/project"),
            deadline,
            Some(&exited),
        );
        assert!(socket.is_none());
        assert_eq!(
            ops.sleeps,
            vec![DAEMON_READY_POLL],
            "exits after exactly one confirmation poll instead of burning DAEMON_SPAWN_WAIT"
        );
    }

    #[test]
    fn wait_for_daemon_socket_does_not_bail_when_losing_child_exits_but_winner_holds_pid() {
        let mut ops = FakeOps::new();
        // Winning daemon already holds `daemon.pid`, but its socket is still
        // binding for 3 polls while this CLI's own losing child already exited.
        ops.running = true;
        ops.accepts = false;
        ops.accepts_after_polls = Some((4, true));
        let exited = Arc::new(AtomicBool::new(true));
        let deadline = ops.now + DAEMON_SPAWN_WAIT;

        let socket = wait_for_daemon_socket_with(
            &mut ops,
            Path::new("/tmp/project"),
            deadline,
            Some(&exited),
        );
        assert!(
            socket.is_some(),
            "losing child exit must not abort wait when a live winning daemon holds daemon.pid"
        );
        assert_eq!(ops.sleeps.len(), 3);
    }

    #[test]
    fn wait_for_daemon_socket_exits_early_with_real_thread_signal() {
        let dir =
            std::env::temp_dir().join(format!("rem-graph-wait-early-exit-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let exited = Arc::new(AtomicBool::new(false));
        let signal = Arc::clone(&exited);
        let flipper = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            signal.store(true, Ordering::Release);
        });

        let mut ops = SystemDispatchOps;
        let started = Instant::now();
        let socket = wait_for_daemon_socket_with(
            &mut ops,
            &dir,
            started + DAEMON_SPAWN_WAIT,
            Some(exited.as_ref()),
        );
        let elapsed = started.elapsed();
        flipper.join().unwrap();

        assert!(socket.is_none());
        assert!(
            elapsed < Duration::from_millis(500),
            "expected early exit well before 2s DAEMON_SPAWN_WAIT, took {elapsed:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_via_daemon_skips_without_spawning_when_no_daemon_runs() {
        let mut ops = FakeOps::new();
        ops.running = false;
        let res = sync_via_daemon_with(
            &mut ops,
            Path::new("/tmp/project"),
            false,
            DAEMON_SPAWN_WAIT,
            &mut |_| {},
        )
        .expect("no daemon falls back cleanly");
        assert!(res.is_none());
        assert_eq!(ops.sync_count, 0);
        assert_eq!(ops.spawn_count, 0);
        assert!(ops.sleeps.is_empty());
    }

    #[test]
    fn sync_via_daemon_fails_fast_on_permission_denied_foreign_and_unsupported() {
        use rem_graph_daemon::DaemonSyncOutcome;

        for outcome in [
            DaemonSyncOutcome::Unavailable {
                detail: "EPERM".into(),
                permission_denied: true,
            },
            DaemonSyncOutcome::ForeignDaemon {
                detail: "99.0.0".into(),
            },
            DaemonSyncOutcome::Unsupported {
                detail: "legacy ack".into(),
            },
            DaemonSyncOutcome::Unavailable {
                detail: "gone".into(),
                permission_denied: false,
            },
        ] {
            let mut ops = FakeOps::new();
            ops.sync_results.push_back(Ok(outcome));
            let res = sync_via_daemon_with(
                &mut ops,
                Path::new("/tmp/project"),
                false,
                DAEMON_SPAWN_WAIT,
                &mut |_| {},
            )
            .expect("fallback should return Ok(None)");
            assert!(res.is_none());
            assert_eq!(ops.sync_count, 1, "must not retry non-retryable fallback");
            assert_eq!(ops.replace_count, 0);
            assert_eq!(ops.spawn_count, 0);
            assert!(ops.sleeps.is_empty());
        }
    }

    #[test]
    fn sync_via_daemon_replaces_older_daemon_once_and_recovers() {
        use rem_graph_daemon::DaemonSyncOutcome;

        let mut ops = FakeOps::new();
        ops.sync_results
            .push_back(Ok(DaemonSyncOutcome::OlderDaemon {
                version: "0.1.0".into(),
            }));
        let expected = rem_graph_watch::SyncOutcome {
            files_checked: 3,
            files_reindexed: 1,
            ..Default::default()
        };
        ops.sync_results
            .push_back(Ok(DaemonSyncOutcome::Done(expected.clone())));

        let res = sync_via_daemon_with(
            &mut ops,
            Path::new("/tmp/project"),
            false,
            DAEMON_SPAWN_WAIT,
            &mut |_| {},
        )
        .expect("replacement should succeed")
        .expect("should return daemon outcome");
        assert_eq!(res, expected);
        assert_eq!(ops.replace_count, 1);
        assert_eq!(ops.spawn_count, 1);
        assert_eq!(ops.sync_count, 2);

        // If the replacement daemon still reports OlderDaemon, stop after 1 replacement.
        let mut ops2 = FakeOps::new();
        ops2.sync_results
            .push_back(Ok(DaemonSyncOutcome::OlderDaemon {
                version: "0.1.0".into(),
            }));
        ops2.sync_results
            .push_back(Ok(DaemonSyncOutcome::OlderDaemon {
                version: "0.1.0".into(),
            }));
        let res2 = sync_via_daemon_with(
            &mut ops2,
            Path::new("/tmp/project"),
            false,
            DAEMON_SPAWN_WAIT,
            &mut |_| {},
        )
        .expect("persistent older daemon falls back");
        assert!(res2.is_none());
        assert_eq!(ops2.replace_count, 1);
        assert_eq!(ops2.sync_count, 2);
    }

    #[test]
    fn sync_via_daemon_retries_wrong_region_bounded_and_fails_closed_on_errors() {
        use rem_graph_daemon::{DaemonSyncOutcome, SyncErrorCode};

        let mut ops = FakeOps::new();
        for _ in 0..MAX_CLI_DAEMON_ATTEMPTS {
            ops.sync_results
                .push_back(Ok(DaemonSyncOutcome::WrongRegion {
                    message: "wrong region".into(),
                    branch: Some("feat".into()),
                    region: Some("buf".into()),
                }));
        }
        let res = sync_via_daemon_with(
            &mut ops,
            Path::new("/tmp/project"),
            false,
            DAEMON_SPAWN_WAIT,
            &mut |_| {},
        )
        .expect("exhausted wrong region falls back");
        assert!(res.is_none());
        assert_eq!(ops.sync_count, MAX_CLI_DAEMON_ATTEMPTS);

        for code in [
            SyncErrorCode::Paused,
            SyncErrorCode::InvalidRequest,
            SyncErrorCode::NotServed,
            SyncErrorCode::QueueFull,
            SyncErrorCode::Cancelled,
            SyncErrorCode::Failed,
        ] {
            let mut ops = FakeOps::new();
            ops.sync_results.push_back(Ok(DaemonSyncOutcome::Failed {
                code,
                message: format!("refused {code:?}"),
            }));
            let err = sync_via_daemon_with(
                &mut ops,
                Path::new("/tmp/project"),
                false,
                DAEMON_SPAWN_WAIT,
                &mut |_| {},
            )
            .expect_err("daemon error must fail closed");
            assert_eq!(ops.sync_count, 1, "must not retry failed sync");
            assert!(err.to_string().contains("refused"), "{err}");
        }
    }

    #[test]
    fn sync_via_daemon_heals_stale_only_when_daemon_is_no_longer_running() {
        use rem_graph_daemon::DaemonSyncOutcome;

        // Live daemon returns Unavailable(permission_denied=false): must NOT unlink its socket.
        let mut live_ops = FakeOps::new();
        live_ops
            .sync_results
            .push_back(Ok(DaemonSyncOutcome::Unavailable {
                detail: "transient refusal".into(),
                permission_denied: false,
            }));
        let res = sync_via_daemon_with(
            &mut live_ops,
            Path::new("/tmp/project"),
            false,
            DAEMON_SPAWN_WAIT,
            &mut |_| {},
        )
        .expect("unavailable falls back");
        assert!(res.is_none());
        assert_eq!(
            live_ops.heal_stale_count, 0,
            "must never heal stale socket while daemon is still running"
        );

        // Daemon died between initial is_running() check and request_sync(): MUST heal stale socket.
        let mut dead_ops = FakeOps::new();
        dead_ops.running = true;
        dead_ops.running_after_polls = Some((2, false));
        dead_ops
            .sync_results
            .push_back(Ok(DaemonSyncOutcome::Unavailable {
                detail: "connection refused".into(),
                permission_denied: false,
            }));
        let res = sync_via_daemon_with(
            &mut dead_ops,
            Path::new("/tmp/project"),
            false,
            DAEMON_SPAWN_WAIT,
            &mut |_| {},
        )
        .expect("dead daemon falls back");
        assert!(res.is_none());
        assert_eq!(
            dead_ops.heal_stale_count, 1,
            "must clean stale socket once daemon is confirmed dead"
        );

        // Sandbox EPERM: must NEVER call heal_stale even if pid disappears.
        let mut eperm_ops = FakeOps::new();
        eperm_ops.running = true;
        eperm_ops.running_after_polls = Some((2, false));
        eperm_ops
            .sync_results
            .push_back(Ok(DaemonSyncOutcome::Unavailable {
                detail: "Operation not permitted".into(),
                permission_denied: true,
            }));
        let res = sync_via_daemon_with(
            &mut eperm_ops,
            Path::new("/tmp/project"),
            false,
            DAEMON_SPAWN_WAIT,
            &mut |_| {},
        )
        .expect("EPERM falls back");
        assert!(res.is_none());
        assert_eq!(
            eperm_ops.heal_stale_count, 0,
            "EPERM must fail fast without touching daemon socket"
        );
    }
}
