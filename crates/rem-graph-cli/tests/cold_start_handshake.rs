//! Cold-start MCP handshake latency guard (fix/cli-cold-start-handshake-race).
//!
//! Regression guard for the cold-start handshake race: opencode marked
//! rem-graph `failed` because a COLD `serve --mcp` used to poll+proxy a
//! freshly-spawned shared daemon before answering `initialize`, and that
//! spawn→poll→proxy prelude blew past the MCP init timeout.
//!
//! The fix makes the COLD `SpawnOrProxy` path fire-and-forget the shared daemon
//! (`spawn_shared_daemon_best_effort`) and then serve THIS session DIRECT
//! immediately — so the handshake is answered fast, without blocking on daemon
//! socket readiness. This test exercises the real cold path (NO
//! `REM_GRAPH_NO_DAEMON`, so `serve_spawn_or_proxy` is not forced to direct
//! mode) and asserts:
//!
//!   (a) the `initialize` response arrives within a STRICT bound (< 2s),
//!   (b) the `tools/list` response arrives within the same strict bound and its
//!       tool list CONTAINS `rem_graph_search` AND `rem_graph_explore`.
//!
//! The 2s bound is the whole point of the fix: because the cold path no longer
//! blocks on the daemon prelude, the handshake must be near-instant. It is also
//! the same bound `catch_up.rs` uses for its forced-direct first-call latency,
//! so it is a proven, non-flaky ceiling on a loaded box.
//!
//! Teardown reaps BOTH the serve child (RAII `ServeProcess`) AND the shared
//! daemon the cold path fire-and-forget spawned: we read the daemon pid from
//! `<project>/.rem-graph/daemon.pid` and kill it, so no orphan `rem-graph`
//! daemon process leaks.

#![cfg(unix)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

/// Strict handshake latency bound. The cold path no longer blocks on the daemon
/// spawn→poll→proxy prelude, so both `initialize` and `tools/list` must return
/// near-instantly; 2s is the same proven ceiling `catch_up.rs` uses.
const HANDSHAKE_BOUND: Duration = Duration::from_secs(2);

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_rem-graph"))
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("rem-graph-cli is under crates/")
        .to_path_buf()
}

fn mini_fixture() -> PathBuf {
    workspace_root().join("crates/rem-graph-bench/fixtures/mini")
}

fn copy_tree(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to);
        } else {
            fs::copy(&from, &to).unwrap();
        }
    }
}

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "rem-graph-cli-coldstart-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn cli(args: &[&str]) -> (String, String, bool) {
    let output = Command::new(bin())
        .args(args)
        .output()
        .expect("run rem-graph binary");
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
        output.status.success(),
    )
}

/// A live COLD `serve --mcp` child driven over line-delimited JSON-RPC. Killed +
/// reaped on drop so no orphan serve process leaks. The `BufReader` is created
/// ONCE and held for the process lifetime (re-creating it per read would drop
/// buffered bytes). Modeled on `catch_up.rs`'s `ServeProcess`, but WITHOUT
/// `REM_GRAPH_NO_DAEMON` so it exercises the real cold `SpawnOrProxy` path.
struct ServeProcess {
    child: Child,
    stdin: ChildStdin,
    reader: BufReader<ChildStdout>,
}

impl ServeProcess {
    fn spawn(project: &Path) -> Self {
        Self::spawn_with_env(project, &[])
    }

    fn spawn_with_env(project: &Path, env: &[(&str, &str)]) -> Self {
        let mut cmd = Command::new(bin());
        cmd.envs(env.iter().copied())
            .arg("serve")
            .arg("--mcp")
            .arg("--path")
            .arg(project)
            // COLD start: NO REM_GRAPH_NO_DAEMON — we want serve_spawn_or_proxy
            // to take the real cold path (fire-and-forget daemon + serve direct),
            // NOT forced-direct mode. `--no-watch` keeps the fire-and-forget
            // daemon watcher-free so teardown is clean; it does not change the
            // cold decision (daemon still spawns, this session still serves
            // direct).
            .arg("--no-watch")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn().expect("spawn serve --mcp (cold)");
        let stdin = child.stdin.take().expect("serve stdin");
        let stdout = child.stdout.take().expect("serve stdout");
        Self {
            child,
            stdin,
            reader: BufReader::new(stdout),
        }
    }

    fn send(&mut self, line: &str) {
        self.stdin
            .write_all(line.as_bytes())
            .expect("write request");
        self.stdin.write_all(b"\n").expect("write newline");
        self.stdin.flush().expect("flush request");
    }

    /// Read line-delimited JSON-RPC responses until one carries `want_id`,
    /// skipping notifications / blank lines. Returns `None` on EOF or `deadline`.
    fn read_response(&mut self, want_id: u64, deadline: Instant) -> Option<serde_json::Value> {
        loop {
            if Instant::now() > deadline {
                return None;
            }
            let mut line = String::new();
            match self.reader.read_line(&mut line) {
                Ok(0) => return None,
                Ok(_) => {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed)
                        && value.get("id").and_then(serde_json::Value::as_u64) == Some(want_id)
                    {
                        return Some(value);
                    }
                }
                Err(_) => return None,
            }
        }
    }
}

impl Drop for ServeProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Read the live daemon pid recorded in the project's v2 rendezvous, if any. The
/// cold path fire-and-forget spawns this daemon; we reap it in teardown so no
/// orphan `rem-graph` daemon process survives the test.
fn recorded_daemon_pid(project: &Path) -> Option<u32> {
    let pid_path = rem_graph_daemon::daemon_pid_path(project).ok()?;
    let raw = fs::read_to_string(&pid_path).ok()?;
    rem_graph_daemon::decode_lock_info(&raw)
        .filter(|info| info.pid > 0)
        .map(|info| info.pid)
}

/// Poll for the fire-and-forget daemon to record a live pid, up to `timeout`.
fn poll_for_daemon_pid(project: &Path, timeout: Duration) -> Option<u32> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Some(pid) = recorded_daemon_pid(project)
            && rem_graph_daemon::is_process_alive(pid)
        {
            return Some(pid);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    recorded_daemon_pid(project)
}

fn kill_pid(pid: u32) {
    let _ = Command::new("kill").arg("-9").arg(pid.to_string()).status();
}

#[test]
fn cold_start_serve_answers_handshake_within_bound() {
    let dir = TestDir::new("handshake");
    let project = dir.path().join("mini");
    copy_tree(&mini_fixture(), &project);

    // Index the project so the served graph is ready (no daemon involved yet).
    let (out, err, ok) = cli(&["init", project.to_str().unwrap()]);
    assert!(ok, "init failed: stdout={out} stderr={err}");
    let (out, err, ok) = cli(&["index", "--force", project.to_str().unwrap()]);
    assert!(ok, "index --force failed: stdout={out} stderr={err}");

    // COLD start: no shared daemon is live yet, so serve_spawn_or_proxy takes
    // the cold path (fire-and-forget daemon spawn + serve THIS session direct).
    let mut serve = ServeProcess::spawn(&project);

    // (a) initialize must return within the strict bound.
    serve.send(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"cold-start-test","version":"0"}}}"#);
    let init_started = Instant::now();
    let init = serve
        .read_response(1, init_started + HANDSHAKE_BOUND)
        .expect("initialize must respond within the cold-start handshake bound");
    let init_latency = init_started.elapsed();
    assert!(
        init_latency < HANDSHAKE_BOUND,
        "cold-start initialize must not block on the daemon prelude; took {init_latency:?}"
    );
    assert_eq!(
        init["result"]["serverInfo"]["name"],
        serde_json::json!("rem-graph"),
        "cold-start serve must identify as rem-graph: {init}"
    );

    // MCP spec: send the initialized notification after initialize.
    serve.send(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);

    // (b) tools/list must return within the strict bound AND expose the
    // rem-graph tools (registered without a server prefix in the MCP engine).
    serve.send(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
    let list_started = Instant::now();
    let list = serve
        .read_response(2, list_started + HANDSHAKE_BOUND)
        .expect("tools/list must respond within the cold-start handshake bound");
    let list_latency = list_started.elapsed();
    assert!(
        list_latency < HANDSHAKE_BOUND,
        "cold-start tools/list must not block on the daemon prelude; took {list_latency:?}"
    );

    let names: Vec<String> = list["result"]["tools"]
        .as_array()
        .expect("tools/list result must carry a tools array")
        .iter()
        .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
        .collect();
    assert!(
        names.iter().any(|n| n == "rem_graph_search"),
        "tools/list must include rem_graph_search; got {names:?}"
    );
    assert!(
        names.iter().any(|n| n == "rem_graph_explore"),
        "tools/list must include rem_graph_explore; got {names:?}"
    );

    // TEARDOWN: reap the fire-and-forget shared daemon the cold path spawned so
    // no orphan `rem-graph` daemon process leaks. The daemon binds its socket +
    // writes its pid asynchronously; poll briefly for it, then kill by pid.
    if let Some(daemon_pid) = poll_for_daemon_pid(&project, Duration::from_secs(3)) {
        kill_pid(daemon_pid);
    }
    // The serve child is killed+reaped by ServeProcess::drop; the temp project
    // tree (incl. .rem-graph/) is removed by TestDir::drop.
}

/// An indexed copy of the mini fixture.
fn indexed_project(dir: &TestDir) -> PathBuf {
    let project = dir.path().join("mini");
    copy_tree(&mini_fixture(), &project);
    let (out, err, ok) = cli(&["init", project.to_str().unwrap()]);
    assert!(ok, "init failed: stdout={out} stderr={err}");
    let (out, err, ok) = cli(&["index", "--force", project.to_str().unwrap()]);
    assert!(ok, "index --force failed: stdout={out} stderr={err}");
    project
}

fn handshake(serve: &mut ServeProcess) {
    serve.send(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"cold-start-test","version":"0"}}}"#);
    serve
        .read_response(1, Instant::now() + HANDSHAKE_BOUND)
        .expect("initialize must respond within the cold-start handshake bound");
    serve.send(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
}

/// One `rem_graph_search`; returns its result text.
fn search(serve: &mut ServeProcess, id: u64) -> String {
    serve.send(&format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"rem_graph_search","arguments":{{"query":"main"}}}}}}"#
    ));
    let reply = serve
        .read_response(id, Instant::now() + Duration::from_secs(20))
        .expect("tools/call must be answered");
    assert_ne!(
        reply["result"]["isError"],
        serde_json::json!(true),
        "{reply}"
    );
    reply["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("tools/call result has no text: {reply}"))
        .to_owned()
}

/// How many tool calls the daemon has completed, read from the debug lines its
/// stderr appends to the project's daemon log (`REM_GRAPH_DEBUG=1`).
fn daemon_tool_calls(project: &Path) -> usize {
    let log = rem_graph_daemon::daemon_log_path(project).expect("daemon log path");
    fs::read_to_string(log)
        .unwrap_or_default()
        .matches("tool call complete")
        .count()
}

/// Search until the daemon's log shows it answered a call, up to `timeout`.
fn search_until_daemon_answers(
    serve: &mut ServeProcess,
    project: &Path,
    first_id: u64,
    timeout: Duration,
) -> bool {
    let before = daemon_tool_calls(project);
    let deadline = Instant::now() + timeout;
    let mut id = first_id;
    while Instant::now() < deadline {
        search(serve, id);
        if daemon_tool_calls(project) > before {
            return true;
        }
        id += 1;
        std::thread::sleep(Duration::from_millis(200));
    }
    false
}

#[test]
fn cold_start_session_moves_tool_calls_to_the_daemon_and_survives_its_death() {
    let dir = TestDir::new("forward");
    let project = indexed_project(&dir);
    let mut serve = ServeProcess::spawn_with_env(&project, &[("REM_GRAPH_DEBUG", "1")]);
    handshake(&mut serve);

    // Whether or not the daemon is up yet, the first call is answered.
    let direct = search(&mut serve, 10);

    assert!(
        search_until_daemon_answers(&mut serve, &project, 100, Duration::from_secs(15)),
        "once the spawned daemon is ready, the cold session's tool calls must be answered by it"
    );
    assert_eq!(
        search(&mut serve, 11),
        direct,
        "the daemon's answer must equal the session's own"
    );

    // The daemon dies mid-session: the very next call is still answered.
    let daemon_pid = recorded_daemon_pid(&project).expect("daemon pid recorded");
    kill_pid(daemon_pid);
    while rem_graph_daemon::is_process_alive(daemon_pid) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(search(&mut serve, 12), direct);

    if let Some(pid) = recorded_daemon_pid(&project) {
        kill_pid(pid);
    }
}

#[test]
fn no_daemon_opt_out_serves_every_call_in_process() {
    let dir = TestDir::new("optout");
    let project = indexed_project(&dir);
    let mut serve = ServeProcess::spawn_with_env(
        &project,
        &[("REM_GRAPH_NO_DAEMON", "1"), ("REM_GRAPH_DEBUG", "1")],
    );
    handshake(&mut serve);
    let first = search(&mut serve, 10);
    assert_eq!(search(&mut serve, 11), first);
    assert_eq!(
        recorded_daemon_pid(&project).filter(|pid| rem_graph_daemon::is_process_alive(*pid)),
        None,
        "REM_GRAPH_NO_DAEMON=1 must not start a daemon"
    );
    assert_eq!(daemon_tool_calls(&project), 0);
}

fn explore(serve: &mut ServeProcess, id: u64, query: &str) -> String {
    serve.send(&format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"rem_graph_explore","arguments":{{"query":"{query}"}}}}}}"#
    ));
    let reply = serve
        .read_response(id, Instant::now() + Duration::from_secs(20))
        .expect("explore tools/call must be answered");
    assert_ne!(
        reply["result"]["isError"],
        serde_json::json!(true),
        "{reply}"
    );
    reply["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("explore result has no text: {reply}"))
        .to_owned()
}

#[test]
fn shared_daemon_keeps_node_hints_per_session() {
    let dir = TestDir::new("tool-hint-isolation");
    let project = indexed_project(&dir);
    let start = |tools| {
        let mut session = ServeProcess::spawn_with_env(
            &project,
            &[
                ("REM_GRAPH_MCP_TOOLS", tools),
                ("REM_GRAPH_DEBUG", "1"),
                ("REM_GRAPH_EXPLORE_MODE", "skeleton"),
            ],
        );
        handshake(&mut session);
        session
    };
    let mut a = start("search,explore");
    assert!(search_until_daemon_answers(
        &mut a,
        &project,
        100,
        Duration::from_secs(15)
    ));
    let pid = recorded_daemon_pid(&project).unwrap();
    let mut b = start("search,explore,node");
    let check = |session: &mut ServeProcess, id, listed| {
        let before = daemon_tool_calls(&project);
        let text = explore(session, id, "add");
        assert!(daemon_tool_calls(&project) > before);
        assert_eq!(recorded_daemon_pid(&project), Some(pid));
        assert!(text.contains("Skeleton view"), "{text}");
        assert_eq!(text.contains("rem_graph_node"), listed, "{text}");
    };
    check(&mut a, 200, false);
    check(&mut b, 300, true);
    check(&mut a, 400, false);
    drop((a, b));
    kill_pid(pid);
}

/// Regression: a shared daemon spawned by a session with
/// `REM_GRAPH_EXPLORE_MODE=full` must NEVER inherit that env var or leak `full`
/// mode to subsequent sessions with `REM_GRAPH_EXPLORE_MODE` unset.
#[test]
fn daemon_spawned_under_explore_mode_full_does_not_leak_to_other_sessions() {
    let dir = TestDir::new("explore-mode-isolation");
    let project = indexed_project(&dir);

    // Session A runs with `REM_GRAPH_EXPLORE_MODE=full` and cold-spawns the
    // shared project daemon.
    let mut session_a = ServeProcess::spawn_with_env(
        &project,
        &[("REM_GRAPH_EXPLORE_MODE", "full"), ("REM_GRAPH_DEBUG", "1")],
    );
    handshake(&mut session_a);
    assert!(
        search_until_daemon_answers(&mut session_a, &project, 100, Duration::from_secs(15)),
        "shared daemon must come up and answer forwarded calls"
    );
    // Session A's own explore call forwards `mode: "full"` per-request.
    let from_a = explore(&mut session_a, 200, "add");
    assert!(
        from_a.contains("### Source Code"),
        "session A with REM_GRAPH_EXPLORE_MODE=full must still receive full mode:\n{from_a}"
    );

    // Session B connects to the SAME shared daemon WITHOUT `REM_GRAPH_EXPLORE_MODE`.
    let mut cmd_b = Command::new(bin());
    cmd_b
        .env_remove(rem_graph_core::config::EXPLORE_MODE_ENV)
        .env("REM_GRAPH_DEBUG", "1")
        .arg("serve")
        .arg("--mcp")
        .arg("--path")
        .arg(&project)
        .arg("--no-watch")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child_b = cmd_b.spawn().expect("spawn session B");
    let stdin_b = child_b.stdin.take().expect("session B stdin");
    let stdout_b = child_b.stdout.take().expect("session B stdout");
    let mut session_b = ServeProcess {
        child: child_b,
        stdin: stdin_b,
        reader: BufReader::new(stdout_b),
    };
    handshake(&mut session_b);

    let calls_before = daemon_tool_calls(&project);
    let from_b = explore(&mut session_b, 300, "add");
    assert!(
        daemon_tool_calls(&project) > calls_before,
        "session B's explore call must be served by the shared daemon"
    );
    assert!(
        !from_b.contains("### Source Code") && from_b.contains("> Skeleton view (source omitted)."),
        "session B without REM_GRAPH_EXPLORE_MODE must receive default skeleton, never session A's leaked full mode:\n{from_b}"
    );

    drop(session_b);
    drop(session_a);
    if let Some(pid) = recorded_daemon_pid(&project) {
        kill_pid(pid);
    }
}
