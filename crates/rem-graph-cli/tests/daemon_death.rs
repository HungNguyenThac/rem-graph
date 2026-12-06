//! A `serve --mcp` session outlives the shared daemon, however it goes, and never
//! outlives its host.
//!
//! A session that met a running daemon used to be a byte proxy: when the daemon
//! died (killed, crashed, or replaced by an upgrade) the next request was
//! written into the dead socket and dropped, and the client waited for an answer
//! until its own idle timeout (30 minutes in Claude Code).

#![cfg(unix)]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const DEADLINE: Duration = Duration::from_secs(30);

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_rem-graph")
}

/// An indexed one-file project with its own registries, removed on drop.
struct Project {
    base: PathBuf,
    root: PathBuf,
}

impl Project {
    fn new(label: &str) -> Self {
        let base =
            std::env::temp_dir().join(format!("rem-graph-death-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("p");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.ts"), "export function alpha() { return 1; }\n").unwrap();
        let root = std::fs::canonicalize(root).unwrap();
        let project = Self { base, root };
        let init = project
            .command(bin())
            .args(["init", "."])
            .env("REM_GRAPH_NO_DAEMON", "1")
            .output()
            .expect("run rem-graph init");
        assert!(init.status.success(), "{init:?}");
        project
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(&self.root)
            .env("REM_GRAPH_MCP_REGISTRY_DIR", self.base.join("mcp-registry"))
            .env(
                "REM_GRAPH_HTTP_REGISTRY_DIR",
                self.base.join("http-registry"),
            )
            .env("REM_GRAPH_SEMANTIC", "0")
            // No session restarts the daemon this test kills, and one left over
            // exits soon after its last client.
            .env("REM_GRAPH_DAEMON_RETRY_MS", "0")
            .env("REM_GRAPH_DAEMON_IDLE_TIMEOUT_MS", "2000")
            .env_remove("REM_GRAPH_NO_DAEMON")
            .env_remove("RUST_LOG");
        command
    }

    /// The pid of the daemon whose socket accepts, once there is one.
    fn daemon_pid(&self) -> u32 {
        let deadline = Instant::now() + DEADLINE;
        loop {
            let up = rem_graph_daemon::recorded_socket_path(&self.root)
                .is_ok_and(|socket| rem_graph_daemon::rendezvous_accepts(&socket));
            let pid = std::fs::read(self.root.join(".rem-graph/daemons/root.pid"))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                .and_then(|record| record.get("pid")?.as_u64());
            if let (true, Some(pid)) = (up, pid) {
                return u32::try_from(pid).unwrap();
            }
            assert!(Instant::now() < deadline, "the daemon never came up");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

struct Session {
    child: Child,
    stdin: ChildStdin,
    replies: mpsc::Receiver<Value>,
    next_id: u64,
}

impl Session {
    fn start(project: &Project) -> Self {
        Self::start_with(project, &[])
    }

    fn start_with(project: &Project, env: &[(&str, &str)]) -> Self {
        let mut child = project
            .command(bin())
            .envs(env.iter().copied())
            .args(["serve", "--mcp"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("start serve --mcp");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, replies) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Ok(value) = serde_json::from_str::<Value>(&line)
                    && tx.send(value).is_err()
                {
                    break;
                }
            }
        });
        let mut session = Self {
            child,
            stdin,
            replies,
            next_id: 0,
        };
        session.request(
            "initialize",
            json!({"protocolVersion": "2024-11-05", "capabilities": {},
                   "clientInfo": {"name": "daemon-death", "version": "1"}}),
        );
        writeln!(
            session.stdin,
            "{}",
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
        )
        .unwrap();
        session
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        let frame = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(self.stdin, "{frame}").unwrap();
        loop {
            let reply = self
                .replies
                .recv_timeout(DEADLINE)
                .unwrap_or_else(|error| panic!("request {id} ({method}) got no reply: {error}"));
            if reply["id"] == id {
                return reply;
            }
        }
    }

    fn assert_search_answers(&mut self) {
        let reply = self.request(
            "tools/call",
            json!({"name": "rem_graph_search", "arguments": {"query": "alpha"}}),
        );
        assert!(
            reply["result"].to_string().contains("a.ts"),
            "search reply: {reply}"
        );
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn every_call_is_answered_after_the_daemon_dies() {
    let project = Project::new("calls");
    let mut cold = Session::start(&project);
    let daemon = project.daemon_pid();
    let mut warm = Session::start(&project);
    cold.assert_search_answers();
    warm.assert_search_answers();

    let killed = Command::new("kill")
        .args(["-9", &daemon.to_string()])
        .status()
        .expect("run kill");
    assert!(killed.success());
    // The killed daemon leaves its socket file; wait until nothing answers on it.
    let socket = rem_graph_daemon::recorded_socket_path(&project.root).unwrap();
    let deadline = Instant::now() + DEADLINE;
    while UnixStream::connect(&socket).is_ok() {
        assert!(Instant::now() < deadline, "the killed daemon still accepts");
        std::thread::sleep(Duration::from_millis(20));
    }

    for session in [&mut warm, &mut cold] {
        session.assert_search_answers();
        session.assert_search_answers();
    }
}

/// A daemon over `[daemon] memory_limit_mb` exits to release its memory; the
/// session keeps answering and starts the next one.
#[test]
fn a_daemon_over_its_memory_limit_is_replaced() {
    let project = Project::new("memory");
    std::fs::write(
        project.root.join(".rem-graph/config.toml"),
        "[daemon]\nmemory_limit_mb = 1\n",
    )
    .unwrap();
    let mut session = Session::start_with(
        &project,
        &[
            ("REM_GRAPH_DAEMON_MEMORY_CHECK_MS", "200"),
            ("REM_GRAPH_DAEMON_MEMORY_MIN_UPTIME_MS", "1500"),
            ("REM_GRAPH_DAEMON_RETRY_MS", "100"),
        ],
    );
    let first = project.daemon_pid();
    session.assert_search_answers();
    let deadline = Instant::now() + DEADLINE;
    while project.daemon_pid() == first {
        assert!(Instant::now() < deadline, "the daemon was never replaced");
        session.assert_search_answers();
        std::thread::sleep(Duration::from_millis(100));
    }
    session.assert_search_answers();
    let log = std::fs::read_to_string(project.root.join(".rem-graph/daemons/root.log")).unwrap();
    assert!(log.contains("over [daemon] memory_limit_mb"), "{log}");
}

/// A host killed outright need not close the session's stdin (another process may
/// hold the write end), so the session watches its parent.
#[test]
fn a_session_whose_host_died_exits_with_stdin_still_open() {
    let project = Project::new("orphan");
    // The shell is the host: it starts the session on the shell's own stdin,
    // which this test keeps open, then exits.
    let mut host = project
        .command("sh")
        .args([
            "-c",
            "exec 3<&0; \"$0\" serve --mcp <&3 >/dev/null 2>&1 & echo $!; sleep 2",
            bin(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start the host shell");
    let _stdin = host.stdin.take().unwrap();
    let mut line = String::new();
    BufReader::new(host.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let session: u32 = line.trim().parse().expect("session pid");
    assert!(rem_graph_daemon::is_process_alive(session));
    assert!(host.wait().unwrap().success());

    let deadline = Instant::now() + DEADLINE;
    while rem_graph_daemon::is_process_alive(session) {
        if Instant::now() >= deadline {
            let _ = Command::new("kill")
                .args(["-9", &session.to_string()])
                .status();
            panic!("the session outlived its host");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
