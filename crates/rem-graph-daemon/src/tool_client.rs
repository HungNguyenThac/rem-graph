//! One tool call on a running daemon, for short-lived callers (`rem-graph
//! explore`, the prompt hook) that would otherwise open the project and load
//! the semantic model themselves. It speaks plain MCP to
//! the daemon: read the hello, `initialize`, `notifications/initialized`,
//! then one `tools/call`, and hang up.
//!
//! [`session_tool_forwarder`] is the same conversation kept open: a stdio
//! session answers its own handshake and sends each tool call to the daemon of
//! the project it addresses, whenever that daemon answers.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
#[cfg(unix)]
use interprocess::local_socket::traits::Stream as _;
use rem_graph_mcp::protocol::{ToolContent, ToolResult};
use serde_json::{Value, json};

use crate::peer::{DaemonPeer, classify_daemon_hello};
use crate::session::{DAEMON_HELLO_TIMEOUT_MS, read_daemon_hello};
use crate::transport::{Rendezvous, Stream, connect};

const CALL_ID: u64 = 2;

/// How many times one forwarded call follows a worktree to another region's
/// daemon before the session answers it itself (ARCHITECT 4.3).
const MAX_REGION_MOVES: usize = 3;

/// The client hello naming this process and the worktree its calls read.
fn client_hello(worktree: &Path) -> Value {
    json!({ "hostPid": std::process::id(), "worktree": worktree })
}

/// A daemon refused a call because another region's daemon serves the
/// worktree: look the daemon up again and ask that one.
#[derive(Debug)]
pub struct WrongRegion(pub String);

impl std::fmt::Display for WrongRegion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for WrongRegion {}

/// The running daemon is an older plain `X.Y.Z` release than this binary:
/// callers may ask it to drain and replace it with this build's daemon.
#[derive(Debug)]
pub struct OlderDaemon(pub String);

impl std::fmt::Display for OlderDaemon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "daemon is an older release: {}", self.0)
    }
}

impl std::error::Error for OlderDaemon {}

/// The running daemon is another build (newer release, prerelease, unknown
/// version, or different protocol): callers must not replace it and should not
/// retry against it.
#[derive(Debug)]
pub struct ForeignDaemon(pub String);

impl std::fmt::Display for ForeignDaemon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "daemon is another build: {}", self.0)
    }
}

impl std::error::Error for ForeignDaemon {}

/// The daemon answered the JSON-RPC call with a non-retryable JSON-RPC error
/// (anything other than [`WrongRegion`]). Callers should fail fast instead of
/// retrying the same request.
#[derive(Debug)]
pub struct DaemonRpcError(pub String);

impl std::fmt::Display for DaemonRpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "daemon answered with an error: {}", self.0)
    }
}

impl std::error::Error for DaemonRpcError {}

/// A JSON-RPC `error` as a typed error ([`WrongRegion`] or [`DaemonRpcError`]).
fn reply_error(error: &Value) -> anyhow::Error {
    if error.pointer("/data/rem-graph").and_then(Value::as_str) == Some("wrongRegion") {
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default();
        return WrongRegion(message.to_string()).into();
    }
    DaemonRpcError(error.to_string()).into()
}

/// Propagate a client-side `REM_GRAPH_EXPLORE_MODE` override into
/// `rem_graph_explore` arguments when the caller omitted `mode` (or passed
/// `null`), without leaking environment variables into a shared daemon.
fn apply_explore_mode_override(
    arguments: &mut Value,
    tool: &str,
    env_mode: Option<rem_graph_core::config::ExploreDefaultMode>,
) {
    if tool == "rem_graph_explore"
        && let Some(mode) = env_mode
        && let Some(obj) = arguments.as_object_mut()
        && obj.get("mode").is_none_or(Value::is_null)
    {
        obj.insert("mode".to_string(), json!(mode.as_str()));
    }
}

/// Inject the client session's `REM_GRAPH_NODE_MAX_CHARS` as an explicit
/// `maxChars` argument on `rem_graph_node` calls forwarded to a shared daemon,
/// keeping sibling sessions with different MCP client inline ceilings isolated.
fn apply_node_max_chars_override(
    arguments: &mut Value,
    tool: &str,
    env_override: Option<rem_graph_core::config::NodeMaxCharsOverride>,
) {
    if tool != "rem_graph_node" {
        return;
    }
    let Some(override_val) = env_override else {
        return;
    };
    if let Some(obj) = arguments.as_object_mut()
        && obj.get("maxChars").is_none_or(Value::is_null)
    {
        let value = match override_val {
            rem_graph_core::config::NodeMaxCharsOverride::Unlimited => 0,
            rem_graph_core::config::NodeMaxCharsOverride::Bytes(bytes) => bytes,
        };
        obj.insert("maxChars".to_string(), json!(value));
    }
}

/// Call `tool` with `arguments` on the daemon at `socket_path` and return the
/// JSON-RPC `result` object. Fails when the daemon is another build, does not
/// answer within `timeout` of its hello, or answers with a JSON-RPC error.
///
/// The exchange runs on a worker thread and only the wait for it is bounded:
/// Windows named pipes have no read timeout, and on Unix one never fires while
/// bytes keep coming. An abandoned worker owns nothing but its connection.
pub fn call_tool(
    socket_path: &Path,
    worktree: &Path,
    tool: &str,
    arguments: Value,
    timeout: Duration,
) -> Result<Value> {
    let (tx, rx) = std::sync::mpsc::channel();
    let (socket_path, worktree) = (socket_path.to_path_buf(), worktree.to_path_buf());
    let tool = tool.to_owned();
    std::thread::spawn(move || {
        let _ = tx.send(exchange_call(
            &socket_path,
            &worktree,
            &tool,
            arguments,
            timeout,
        ));
    });
    match rx.recv_timeout(Duration::from_millis(DAEMON_HELLO_TIMEOUT_MS) + timeout) {
        Ok(result) => result,
        Err(RecvTimeoutError::Timeout) => bail!("daemon did not answer within {timeout:?}"),
        Err(RecvTimeoutError::Disconnected) => bail!("the daemon call ended without a result"),
    }
}

fn exchange_call(
    socket_path: &Path,
    worktree: &Path,
    tool: &str,
    mut arguments: Value,
    timeout: Duration,
) -> Result<Value> {
    apply_explore_mode_override(
        &mut arguments,
        tool,
        rem_graph_core::config::explore_mode_from_env(),
    );
    apply_node_max_chars_override(
        &mut arguments,
        tool,
        rem_graph_core::config::node_max_chars_from_env(),
    );
    let mut stream = connect(&Rendezvous::from_socket_path(socket_path))
        .with_context(|| format!("connecting to daemon socket {}", socket_path.display()))?;
    let hello = read_daemon_hello(&mut stream)?;
    match classify_daemon_hello(&hello) {
        DaemonPeer::Same => {}
        DaemonPeer::OlderRelease { version } => return Err(OlderDaemon(version).into()),
        DaemonPeer::Foreign { .. } => return Err(ForeignDaemon(hello.to_string()).into()),
    }
    let frames = [
        client_hello(worktree),
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
               "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                          "clientInfo": {"name": "rem-graph-cli", "version": env!("CARGO_PKG_VERSION")}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": CALL_ID, "method": "tools/call",
               "params": {"name": tool, "arguments": arguments}}),
    ];
    let mut out = String::new();
    for frame in frames {
        out.push_str(&frame.to_string());
        out.push('\n');
    }
    (&stream).write_all(out.as_bytes())?;
    #[cfg(unix)]
    stream.set_recv_timeout(Some(timeout))?;
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    // The receive timeout bounds each read; the deadline bounds the whole call
    // when the daemon keeps sending frames that are not the answer.
    let deadline = std::time::Instant::now() + timeout;
    loop {
        if std::time::Instant::now() >= deadline {
            bail!("daemon did not answer within {timeout:?}");
        }
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            bail!("daemon closed the session before answering");
        }
        let Ok(reply) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        if reply.get("id").and_then(Value::as_u64) != Some(CALL_ID) {
            continue;
        }
        if let Some(error) = reply.get("error") {
            return Err(reply_error(error));
        }
        return reply
            .get("result")
            .cloned()
            .context("daemon reply has no result");
    }
}

/// How long a forwarded call waits for the daemon's hello and `initialize`
/// reply. A daemon that is up answers both at once; one still starting is not
/// waited for, the session answers the call itself.
#[cfg(unix)]
const ATTACH_TIMEOUT: Duration = Duration::from_millis(250);

/// How long a session that failed to attach answers by itself before it tries
/// the daemon again, so a starting, foreign or absent daemon costs a call at
/// most one attempt per interval.
const ATTACH_RETRY_INTERVAL: Duration = Duration::from_secs(1);

/// Added to the daemon's own per-call timeout: a daemon that hits it answers
/// with its timeout result, and that answer must still be read.
#[cfg(unix)]
const REPLY_MARGIN: Duration = Duration::from_secs(5);

/// One initialized MCP session on the daemon.
struct DaemonSession {
    reader: BufReader<Stream>,
    next_id: u64,
}

impl DaemonSession {
    /// Connect, check the hello is this build's, and complete the handshake.
    fn open(socket_path: &Path, worktree: &Path) -> Result<Self> {
        let stream = connect(&Rendezvous::from_socket_path(socket_path))
            .with_context(|| format!("connecting to daemon socket {}", socket_path.display()))?;
        #[cfg(unix)]
        stream.set_recv_timeout(Some(ATTACH_TIMEOUT))?;
        let mut session = Self {
            reader: BufReader::new(stream),
            next_id: 1,
        };
        let mut hello = String::new();
        session.reader.read_line(&mut hello)?;
        let hello: Value = serde_json::from_str(hello.trim()).context("reading daemon hello")?;
        if classify_daemon_hello(&hello) != DaemonPeer::Same {
            bail!("daemon is another build: {hello}");
        }
        // The client hello names this process: the daemon reaps the session
        // when it is gone.
        session.send(&client_hello(worktree))?;
        session.request(
            "initialize",
            json!({"protocolVersion": "2024-11-05", "capabilities": {},
                   "clientInfo": {"name": "rem-graph-session", "version": env!("CARGO_PKG_VERSION")}}),
        )?;
        session.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        // The daemon answers a call within its own tool timeout; unbounded when
        // that is switched off.
        #[cfg(unix)]
        session.reader.get_ref().set_recv_timeout(
            rem_graph_mcp::parse_tool_timeout(
                std::env::var(rem_graph_mcp::TOOL_TIMEOUT_ENV)
                    .ok()
                    .as_deref(),
            )
            .map(|timeout| timeout + REPLY_MARGIN),
        )?;
        Ok(session)
    }

    fn send(&mut self, frame: &Value) -> Result<()> {
        let mut stream = self.reader.get_ref();
        stream.write_all(format!("{frame}\n").as_bytes())?;
        stream.flush()?;
        Ok(())
    }

    /// Send one request and return its `result`; a JSON-RPC error, a closed
    /// session and a read timeout are all errors.
    fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        let mut line = String::new();
        loop {
            line.clear();
            if self.reader.read_line(&mut line)? == 0 {
                bail!("daemon closed the session before answering");
            }
            let Ok(mut reply) = serde_json::from_str::<Value>(line.trim()) else {
                continue;
            };
            if reply.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if let Some(error) = reply.get("error") {
                return Err(reply_error(error));
            }
            return reply
                .get_mut("result")
                .map(Value::take)
                .context("daemon reply has no result");
        }
    }
}

/// A `tools/call` result as the engine's own [`ToolResult`]; `None` for any
/// shape the engine does not produce.
fn tool_result_from_reply(reply: &Value) -> Option<ToolResult> {
    let content = reply
        .get("content")?
        .as_array()?
        .iter()
        .map(|block| {
            (block.get("type")? == "text").then_some(())?;
            Some(ToolContent {
                content_type: "text",
                text: block.get("text")?.as_str()?.to_owned(),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(ToolResult {
        content,
        is_error: reply.get("isError").and_then(Value::as_bool).filter(|e| *e),
        not_found: None,
    })
}

/// What a session keeps for one project's daemon.
#[derive(Default)]
struct ForwarderState {
    /// A session no call is using. A call takes it and returns it after a
    /// clean answer, so concurrent calls each hold their own and a failed one
    /// is simply dropped.
    idle: Option<DaemonSession>,
    /// No attach is attempted before this instant.
    retry_at: Option<Instant>,
}

type Projects = Mutex<HashMap<PathBuf, ForwarderState>>;

fn with_state<T>(
    projects: &Projects,
    project: &Path,
    use_state: impl FnOnce(&mut ForwarderState) -> T,
) -> T {
    let mut projects = projects.lock().unwrap_or_else(PoisonError::into_inner);
    use_state(projects.entry(project.to_path_buf()).or_default())
}

/// Forward a stdio session's tool calls to the shared daemon of the project
/// each one addresses, for
/// [`rem_graph_mcp::RemGraphHandler::with_tool_forwarder`], so one process
/// holds a project's index in memory for every session.
///
/// A call is forwarded when that daemon is up and is this build, and is
/// answered by the session itself (`None`) otherwise: no daemon yet, one that
/// is still starting, another build, a session that broke mid-call, a JSON-RPC
/// error, or a project whose `[daemon] share_queries` is off. A session kept
/// from an earlier call that fails is replaced once first, so a daemon
/// restarted in between still answers. Tool calls only read, so answering a
/// call the daemon may have started is safe, and the host gets one answer
/// either way. The daemon runs the call against its own pinned project, which
/// is why `projectPath` is not sent.
#[must_use]
pub fn session_tool_forwarder() -> rem_graph_mcp::ToolForwarder {
    forwarder_to(crate::recorded_socket_path)
}

/// [`session_tool_forwarder`] with a project's daemon rendezvous looked up by
/// `socket_path` before each attach.
fn forwarder_to(
    socket_path: impl Fn(&Path) -> Result<PathBuf> + Send + Sync + 'static,
) -> rem_graph_mcp::ToolForwarder {
    // The daemon reads its own environment, so this session's switches ride on
    // each call.
    let env_semantic_off = std::env::var_os("REM_GRAPH_SEMANTIC").is_some_and(|v| v == "0");
    let env_explore_mode = rem_graph_core::config::explore_mode_from_env();
    let env_node_max_chars = rem_graph_core::config::node_max_chars_from_env();
    use rem_graph_mcp::schemas::ToolHints;
    let hints = ToolHints::from_env();
    let projects = Arc::new(Projects::default());
    Arc::new(move |project, tool, arguments, semantic_off| {
        if !crate::project_settings(project).0.share_queries {
            return None;
        }
        let mut params =
            json!({"name": tool, "arguments": arguments, "_meta": {ToolHints::META: hints}});
        if let Some(arguments) = params["arguments"].as_object_mut() {
            arguments.remove("projectPath");
        }
        apply_explore_mode_override(&mut params["arguments"], tool, env_explore_mode);
        apply_node_max_chars_override(&mut params["arguments"], tool, env_node_max_chars);
        if semantic_off || env_semantic_off {
            params["_meta"][rem_graph_mcp::SEMANTIC_OFF_META] = Value::Bool(true);
        }
        // A kept session may belong to a daemon replaced since its last call,
        // so its failure earns one fresh attach. A daemon that says another
        // region serves the worktree (a `git switch`, a new parent) is left
        // for that region's daemon, looked up again, up to MAX_REGION_MOVES.
        let mut session = with_state(&projects, project, |state| state.idle.take());
        let mut fresh = false;
        let mut moves = 0;
        let (session, reply) = loop {
            let mut current = match session.take() {
                Some(current) => current,
                None if fresh => return None,
                None => {
                    fresh = true;
                    attach(&projects, project, &socket_path)?
                }
            };
            match current.request("tools/call", params.clone()) {
                Ok(reply) => break (current, reply),
                Err(error) if error.is::<WrongRegion>() && moves < MAX_REGION_MOVES => {
                    moves += 1;
                    fresh = false;
                    tracing::debug!(error = %error, moves, "the worktree moved region; asking its daemon");
                }
                Err(error) => {
                    tracing::debug!(error = %format!("{error:#}"), "daemon tool call failed");
                    if error.is::<WrongRegion>() {
                        tracing::warn!(error = %error, moves, "the worktree kept moving region; answering in-process");
                        return None;
                    }
                }
            }
        };
        let result = tool_result_from_reply(&reply)?;
        with_state(&projects, project, |state| {
            state.idle.get_or_insert(session);
        });
        Some(result)
    })
}

/// A new session, unless an attach failed within the last
/// [`ATTACH_RETRY_INTERVAL`].
fn attach(
    projects: &Projects,
    project: &Path,
    socket_path: &impl Fn(&Path) -> Result<PathBuf>,
) -> Option<DaemonSession> {
    let retry_at = with_state(projects, project, |state| state.retry_at);
    if retry_at.is_some_and(|at| Instant::now() < at) {
        return None;
    }
    match socket_path(project).and_then(|socket| DaemonSession::open(&socket, project)) {
        Ok(session) => Some(session),
        Err(error) => {
            tracing::debug!(error = %format!("{error:#}"), "no daemon session; answering in-process");
            with_state(projects, project, |state| {
                state.retry_at = Some(Instant::now() + ATTACH_RETRY_INTERVAL);
            });
            None
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    use interprocess::local_socket::traits::Listener as _;

    use super::*;
    use crate::transport::bind;

    /// A daemon stand-in on a real socket: says `hello`, then answers every
    /// request with a text result naming the request's params, until it has
    /// answered `calls` tool calls and hangs up. Counts the frames it read.
    struct FakeDaemon {
        dir: PathBuf,
        socket: PathBuf,
        frames: Arc<AtomicUsize>,
    }

    impl FakeDaemon {
        fn start(tag: &str, version: &str, calls: usize) -> Self {
            Self::start_refusing(tag, version, calls, false)
        }

        /// A stand-in that refuses every tool call as another region's.
        fn start_refusing(tag: &str, version: &str, calls: usize, wrong_region: bool) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "sg-fwd-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            let socket = dir.join("d.sock");
            let listener = bind(&Rendezvous::from_socket_path(&socket)).expect("bind");
            let frames = Arc::new(AtomicUsize::new(0));
            let seen = Arc::clone(&frames);
            let hello = json!({"rem-graph": version, "protocol": crate::peer::EXPECTED_PROTOCOL})
                .to_string();
            thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(10);
                let stream = loop {
                    match listener.accept() {
                        Ok(stream) => break stream,
                        Err(_) if Instant::now() < deadline => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => return,
                    }
                };
                // The listener is non-blocking; its streams must not be.
                stream.set_nonblocking(false).unwrap();
                let _ = (&stream).write_all(format!("{hello}\n").as_bytes());
                let mut answered = 0;
                for line in BufReader::new(&stream).lines() {
                    let Ok(line) = line else { return };
                    seen.fetch_add(1, Ordering::SeqCst);
                    let frame: Value = serde_json::from_str(&line).unwrap();
                    let Some(id) = frame.get("id") else { continue };
                    if frame["method"] == "tools/call" {
                        if answered == calls {
                            return;
                        }
                        answered += 1;
                    }
                    let text = frame["params"].to_string();
                    let reply = if wrong_region && frame["method"] == "tools/call" {
                        json!({"jsonrpc": "2.0", "id": id, "error": {
                            "code": rem_graph_mcp::REQUEST_REFUSED_CODE, "message": "moved",
                            "data": {"rem-graph": "wrongRegion", "branch": "b", "region": null}}})
                    } else {
                        json!({"jsonrpc": "2.0", "id": id,
                            "result": {"content": [{"type": "text", "text": text}]}})
                    };
                    let _ = (&stream).write_all(format!("{reply}\n").as_bytes());
                }
            });
            Self {
                dir,
                socket,
                frames,
            }
        }

        fn forwarder(&self) -> rem_graph_mcp::ToolForwarder {
            let socket = self.socket.clone();
            forwarder_to(move |_| Ok(socket.clone()))
        }
    }

    impl Drop for FakeDaemon {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn text(result: Option<ToolResult>) -> Option<String> {
        result.map(|result| result.content[0].text.clone())
    }

    #[test]
    fn a_ready_daemon_answers_calls_over_one_session_without_the_project_path() {
        let daemon = FakeDaemon::start("ready", env!("CARGO_PKG_VERSION"), 2);
        let forward = daemon.forwarder();
        let args = json!({"query": "q", "projectPath": daemon.dir});
        for off in [false, true] {
            let frame = text(forward(&daemon.dir, "rem_graph_search", &args, off)).unwrap();
            let params: Value = serde_json::from_str(&frame).unwrap();
            assert_eq!(params["arguments"], json!({"query":"q"}));
            assert_eq!(params["name"], "rem_graph_search");
            assert_eq!(
                params["_meta"]["rem-graph/toolHints"],
                json!({"node":true,"search":true,"explore":true})
            );
            assert_eq!(
                params["_meta"]["rem-graph/semanticOff"].as_bool(),
                off.then_some(true)
            );
        }
        // The stand-in accepts one connection: both calls used it.
    }

    #[test]
    fn a_daemon_that_hangs_up_mid_call_leaves_the_call_to_the_session() {
        let daemon = FakeDaemon::start("dies", env!("CARGO_PKG_VERSION"), 1);
        let forward = daemon.forwarder();
        let args = json!({});
        assert!(forward(&daemon.dir, "rem_graph_search", &args, false).is_some());
        assert!(forward(&daemon.dir, "rem_graph_search", &args, false).is_none());
        // Nothing listens any more: still answered in-process, at once.
        let started = Instant::now();
        assert!(forward(&daemon.dir, "rem_graph_search", &args, false).is_none());
        assert!(started.elapsed() < ATTACH_TIMEOUT);
    }

    #[test]
    fn a_session_kept_from_a_daemon_since_replaced_is_reopened() {
        let old = FakeDaemon::start("old", env!("CARGO_PKG_VERSION"), 1);
        let new = FakeDaemon::start("new", env!("CARGO_PKG_VERSION"), 1);
        let sockets = [old.socket.clone(), new.socket.clone()];
        let attaches = AtomicUsize::new(0);
        let forward = forwarder_to(move |_| {
            Ok(sockets[attaches.fetch_add(1, Ordering::SeqCst).min(1)].clone())
        });
        assert!(forward(&old.dir, "rem_graph_search", &json!({}), false).is_some());
        // The old daemon hangs up on this one; the new daemon answers it.
        assert!(forward(&old.dir, "rem_graph_search", &json!({}), false).is_some());
        assert!(new.frames.load(Ordering::SeqCst) > 0);
    }

    /// ARCHITECT 4.3: a daemon that says another region serves the worktree
    /// is left for the daemon looked up again; one that keeps saying it gets
    /// at most MAX_REGION_MOVES more attempts, then the session answers.
    #[test]
    fn a_call_follows_its_worktree_to_another_regions_daemon() {
        let old = FakeDaemon::start_refusing("region-old", env!("CARGO_PKG_VERSION"), 1, true);
        let new = FakeDaemon::start("region-new", env!("CARGO_PKG_VERSION"), 1);
        let sockets = [old.socket.clone(), new.socket.clone()];
        let attaches = AtomicUsize::new(0);
        let forward = forwarder_to(move |_| {
            Ok(sockets[attaches.fetch_add(1, Ordering::SeqCst).min(1)].clone())
        });
        assert!(forward(&old.dir, "rem_graph_search", &json!({}), false).is_some());
        assert!(new.frames.load(Ordering::SeqCst) > 0);

        let refusing: Vec<_> = (0..=MAX_REGION_MOVES)
            .map(|n| {
                FakeDaemon::start_refusing(
                    &format!("region-loop-{n}"),
                    env!("CARGO_PKG_VERSION"),
                    1,
                    true,
                )
            })
            .collect();
        let sockets: Vec<_> = refusing.iter().map(|d| d.socket.clone()).collect();
        let attaches = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&attaches);
        let forward = forwarder_to(move |_| {
            let n = counted.fetch_add(1, Ordering::SeqCst);
            sockets.get(n).cloned().context("no more daemons")
        });
        assert!(forward(&refusing[0].dir, "rem_graph_search", &json!({}), false).is_none());
        assert_eq!(attaches.load(Ordering::SeqCst), MAX_REGION_MOVES + 1);
    }

    #[test]
    fn a_daemon_of_another_build_is_never_sent_a_call() {
        let daemon = FakeDaemon::start("foreign", "0.0.0-other", 1);
        let forward = daemon.forwarder();
        assert!(forward(&daemon.dir, "rem_graph_search", &json!({}), false).is_none());
        thread::sleep(Duration::from_millis(50));
        assert_eq!(daemon.frames.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn call_tool_classifies_older_release_as_older_daemon() {
        let older = FakeDaemon::start("older-cli", "0.1.0", 1);
        let err = call_tool(
            &older.socket,
            &older.dir,
            "rem_graph_semantic",
            json!({"query": "test"}),
            Duration::from_secs(2),
        )
        .expect_err("older daemon must be rejected");
        assert!(
            err.is::<OlderDaemon>(),
            "expected OlderDaemon error, got: {err:#}"
        );
        assert!(
            !err.is::<ForeignDaemon>(),
            "older release must not be classified as ForeignDaemon: {err:#}"
        );

        let newer = FakeDaemon::start("newer-cli", "99.0.0", 1);
        let err = call_tool(
            &newer.socket,
            &newer.dir,
            "rem_graph_semantic",
            json!({"query": "test"}),
            Duration::from_secs(2),
        )
        .expect_err("newer daemon must be rejected");
        assert!(
            err.is::<ForeignDaemon>(),
            "expected ForeignDaemon error for newer daemon, got: {err:#}"
        );
        assert!(
            !err.is::<OlderDaemon>(),
            "newer daemon must not be classified as OlderDaemon: {err:#}"
        );

        let prerelease = FakeDaemon::start("prerelease-cli", "0.0.0-other", 1);
        let err = call_tool(
            &prerelease.socket,
            &prerelease.dir,
            "rem_graph_semantic",
            json!({"query": "test"}),
            Duration::from_secs(2),
        )
        .expect_err("prerelease daemon must be rejected");
        assert!(
            err.is::<ForeignDaemon>(),
            "expected ForeignDaemon error for prerelease daemon, got: {err:#}"
        );
        assert!(
            !err.is::<OlderDaemon>(),
            "prerelease daemon must not be classified as OlderDaemon: {err:#}"
        );
    }

    #[test]
    fn each_project_is_sent_to_its_own_daemon() {
        let first = FakeDaemon::start("first", env!("CARGO_PKG_VERSION"), 2);
        let second = FakeDaemon::start("second", env!("CARGO_PKG_VERSION"), 1);
        let sockets = HashMap::from([
            (first.dir.clone(), first.socket.clone()),
            (second.dir.clone(), second.socket.clone()),
        ]);
        let forward =
            forwarder_to(move |project| sockets.get(project).cloned().context("no daemon"));
        for project in [&first.dir, &second.dir, &first.dir] {
            assert!(forward(project, "rem_graph_search", &json!({}), false).is_some());
        }
        assert!(second.frames.load(Ordering::SeqCst) > 0);
        // A project with no daemon is answered by the session.
        let none = std::env::temp_dir();
        assert!(forward(&none, "rem_graph_search", &json!({}), false).is_none());
    }

    #[test]
    fn a_project_that_does_not_share_queries_is_never_sent_one() {
        let daemon = FakeDaemon::start("unshared", env!("CARGO_PKG_VERSION"), 1);
        let index = daemon.dir.join(".rem-graph");
        std::fs::create_dir_all(&index).unwrap();
        std::fs::write(
            index.join("config.toml"),
            "[daemon]\nshare_queries = false\n",
        )
        .unwrap();
        let forward = daemon.forwarder();
        assert!(forward(&daemon.dir, "rem_graph_search", &json!({}), false).is_none());
        assert_eq!(daemon.frames.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn reply_error_classifies_wrong_region_and_daemon_rpc_error() {
        let wrong = reply_error(&json!({
            "code": -32000,
            "message": "worktree belongs to region B",
            "data": { "rem-graph": "wrongRegion" }
        }));
        assert!(wrong.is::<WrongRegion>());
        assert!(!wrong.is::<DaemonRpcError>());

        let rpc = reply_error(&json!({
            "code": -32602,
            "message": "invalid params"
        }));
        assert!(rpc.is::<DaemonRpcError>());
        assert!(!rpc.is::<WrongRegion>());
        assert!(rpc.to_string().contains("daemon answered with an error:"));
    }

    #[test]
    fn apply_explore_mode_override_injects_only_when_omitted_on_explore() {
        use rem_graph_core::config::ExploreDefaultMode;

        let mut omitted = json!({"query": "foo"});
        apply_explore_mode_override(
            &mut omitted,
            "rem_graph_explore",
            Some(ExploreDefaultMode::Skeleton),
        );
        assert_eq!(omitted["mode"], json!("skeleton"));

        let mut null_mode = json!({"query": "foo", "mode": null});
        apply_explore_mode_override(
            &mut null_mode,
            "rem_graph_explore",
            Some(ExploreDefaultMode::Full),
        );
        assert_eq!(null_mode["mode"], json!("full"));

        // Explicit caller mode MUST win over env override.
        let mut explicit = json!({"query": "foo", "mode": "full"});
        apply_explore_mode_override(
            &mut explicit,
            "rem_graph_explore",
            Some(ExploreDefaultMode::Skeleton),
        );
        assert_eq!(explicit["mode"], json!("full"));

        // Other tools are never touched.
        let mut other = json!({"query": "foo"});
        apply_explore_mode_override(
            &mut other,
            "rem_graph_search",
            Some(ExploreDefaultMode::Skeleton),
        );
        assert!(other.get("mode").is_none());
    }

    #[test]
    fn apply_node_max_chars_override_injects_only_when_omitted_on_node() {
        use rem_graph_core::config::NodeMaxCharsOverride;

        let mut omitted = json!({"symbol": "foo"});
        apply_node_max_chars_override(
            &mut omitted,
            "rem_graph_node",
            Some(NodeMaxCharsOverride::Bytes(8_000)),
        );
        assert_eq!(omitted["maxChars"], json!(8_000));

        let mut null_cap = json!({"symbol": "foo", "maxChars": null});
        apply_node_max_chars_override(
            &mut null_cap,
            "rem_graph_node",
            Some(NodeMaxCharsOverride::Unlimited),
        );
        assert_eq!(null_cap["maxChars"], json!(0));

        // Explicit caller `maxChars` MUST win over session env override.
        let mut explicit = json!({"symbol": "foo", "maxChars": 12_000});
        apply_node_max_chars_override(
            &mut explicit,
            "rem_graph_node",
            Some(NodeMaxCharsOverride::Bytes(8_000)),
        );
        assert_eq!(explicit["maxChars"], json!(12_000));

        // Other tools are never touched.
        let mut other = json!({"query": "foo"});
        apply_node_max_chars_override(
            &mut other,
            "rem_graph_search",
            Some(NodeMaxCharsOverride::Bytes(8_000)),
        );
        assert!(other.get("maxChars").is_none());
    }
}

#[cfg(test)]
mod deadline_tests {
    use interprocess::local_socket::traits::Listener as _;
    #[cfg(windows)]
    use interprocess::local_socket::traits::Stream as _;

    use super::*;
    use crate::transport::bind;

    /// The daemon sends bytes but never a whole line, so neither a read timeout
    /// nor a check between lines can end the call.
    #[test]
    fn a_call_ends_at_its_deadline_when_the_daemon_never_answers() {
        let dir = std::env::temp_dir().join(format!("sg-deadline-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Windows names a pipe, not a file (see `Rendezvous`).
        let socket = if cfg!(windows) {
            PathBuf::from(format!("rem-graph-deadline-{}", std::process::id()))
        } else {
            dir.join("d.sock")
        };
        let listener = bind(&Rendezvous::from_socket_path(&socket)).expect("bind");
        std::thread::spawn(move || {
            let stop = Instant::now() + Duration::from_secs(15);
            while Instant::now() < stop {
                let Ok(stream) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
                let hello = json!({"rem-graph": env!("CARGO_PKG_VERSION"),
                    "protocol": crate::peer::EXPECTED_PROTOCOL});
                (&stream)
                    .write_all(format!("{hello}\n").as_bytes())
                    .unwrap();
                while Instant::now() < stop && (&stream).write_all(b" ").is_ok() {
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        });
        let started = Instant::now();
        let error = call_tool(
            &socket,
            &dir,
            "rem_graph_search",
            json!({}),
            Duration::from_millis(300),
        )
        .expect_err("no answer came");
        let elapsed = started.elapsed();
        assert!(
            elapsed < Duration::from_secs(10),
            "the call took {elapsed:?}: {error:#}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
