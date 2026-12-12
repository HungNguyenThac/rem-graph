//! Deterministic acceptance tests for v2 reader/writer lease topology.

use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Mutex, MutexGuard, OnceLock, mpsc};
use std::time::{Duration, Instant};

use rem_graph_core::IndexPaths;
use rem_graph_store::{IndexLease, IndexLeaseError, Store, StoreError};

const CHILD_ACTION: &str = "REM_GRAPH_LEASE_LIFETIME_CHILD_ACTION";
const CHILD_PROJECT: &str = "REM_GRAPH_LEASE_LIFETIME_CHILD_PROJECT";
const BARRIER_ADDR: &str = "REM_GRAPH_TEST_LEASE_BARRIER_ADDR";
const BARRIER_MODE: &str = "REM_GRAPH_TEST_LEASE_BARRIER_MODE";
const WAIT: Duration = Duration::from_secs(10);
const PROBE_WAIT: Duration = Duration::from_millis(100);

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

fn copy_tree(source: &Path, target: &Path) {
    fs::create_dir_all(target).expect("create fixture target");
    for entry in fs::read_dir(source).expect("read fixture source") {
        let entry = entry.expect("fixture entry");
        let destination = target.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &destination);
        } else {
            fs::copy(entry.path(), destination).expect("copy fixture file");
        }
    }
}

struct TestProject(PathBuf);

impl TestProject {
    fn indexed(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "rem-graph-lease-lifetime-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system clock")
                .as_nanos()
        ));
        copy_tree(
            &workspace_root().join("crates/rem-graph-bench/fixtures/mini"),
            &path,
        );
        let output = Command::new(bin())
            .args(["init", path.to_str().expect("utf8 fixture path")])
            .env("REM_GRAPH_NO_DAEMON", "1")
            .output()
            .expect("run fixture init");
        assert!(
            output.status.success(),
            "fixture init failed: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn paths(&self) -> IndexPaths {
        IndexPaths::resolve(self.path(), None).expect("fixture IndexPaths")
    }

    fn http_registry_dir(&self) -> PathBuf {
        self.path().join("http-registry")
    }
}

impl Drop for TestProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct LeaseBarrier {
    address: SocketAddr,
    arrived: mpsc::Receiver<(u8, TcpStream)>,
}

impl LeaseBarrier {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind lease barrier");
        let address = listener.local_addr().expect("lease barrier address");
        let (arrived_tx, arrived_rx) = mpsc::channel();
        // Accept EVERY arrival, not just the first: one process can reach the
        // barrier more than once (a daemon takes a startup shared lease, then a
        // separate per-request shared lease), and each arrival must be releasable
        // in order rather than silently dropped.
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    return;
                };
                let _ = stream.set_read_timeout(Some(WAIT));
                let mut marker = [0_u8; 1];
                if stream.read_exact(&mut marker).is_err() {
                    return;
                }
                if marker[0] == b'C' {
                    return;
                }
                // The receiver can be gone during failure cleanup. That is not a
                // listener-thread failure and must not add a secondary panic.
                if arrived_tx.send((marker[0], stream)).is_err() {
                    return;
                }
            }
        });
        Self {
            address,
            arrived: arrived_rx,
        }
    }

    fn configure(&self, command: &mut Command, mode: &str) {
        command
            .env(BARRIER_ADDR, self.address.to_string())
            .env(BARRIER_MODE, mode);
    }

    fn child_command(&self, mode: &str) -> Command {
        let mut command = Command::new(bin());
        self.configure(&mut command, mode);
        command
    }

    fn wait(&self, expected: u8) -> TcpStream {
        match self.arrived.recv_timeout(WAIT) {
            Ok((actual, stream)) => {
                assert_eq!(actual, expected, "wrong lease mode reached barrier");
                stream
            }
            Err(error) => {
                // Unblock the bounded listener before failing. This cancellation
                // connection is harness cleanup, never lease-order evidence.
                if let Ok(mut cancel) = TcpStream::connect(self.address) {
                    let _ = cancel.write_all(b"C");
                }
                panic!("lease barrier was not reached before its finite deadline: {error}");
            }
        }
    }
}

struct ChildGuard(Option<Child>);

impl ChildGuard {
    fn new(child: Child) -> Self {
        Self(Some(child))
    }

    fn child_mut(&mut self) -> &mut Child {
        self.0.as_mut().expect("child still owned")
    }

    fn finish(mut self) -> Output {
        wait_child(self.child_mut());
        self.0
            .take()
            .expect("child still owned")
            .wait_with_output()
            .expect("collect child output")
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(child) = self.0.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn wait_child(child: &mut Child) -> std::process::ExitStatus {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(status) = child.try_wait().expect("poll child status") {
            return status;
        }
        assert!(Instant::now() < deadline, "child exceeded finite deadline");
        std::thread::park_timeout(Duration::from_millis(5));
    }
}

fn run_probe(project: &Path, action: &str) -> String {
    let output = Command::new(std::env::current_exe().expect("current test binary"))
        .arg("--exact")
        .arg("lease_lifetime_child_process")
        .arg("--nocapture")
        .env_remove(BARRIER_ADDR)
        .env_remove(BARRIER_MODE)
        .env(CHILD_ACTION, action)
        .env(CHILD_PROJECT, project)
        .output()
        .expect("run lease probe child");
    assert!(
        output.status.success(),
        "lease probe child failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("probe utf8")
        .lines()
        .find(|line| matches!(*line, "ACQUIRED" | "TIMED_OUT"))
        .expect("probe result sentinel")
        .to_string()
}

fn assert_writer_blocked(project: &Path, context: &str) {
    assert_eq!(
        run_probe(project, "probe-exclusive"),
        "TIMED_OUT",
        "{context} must retain its shared lease through final result production"
    );
}

/// Release every shared lease that reaches `barrier`, each only after proving
/// that a writer needing the index to itself waits while it is held: a
/// catch-up sync's (a sync holds a shared lease) and then the reader's. At
/// least one must arrive.
fn release_shared_arrivals(barrier: &LeaseBarrier, project: &Path, context: &str) {
    let mut release = barrier.wait(b'S');
    loop {
        assert_writer_blocked(project, context);
        release.write_all(b"R").expect("release the shared lease");
        match barrier.arrived.recv_timeout(Duration::from_secs(3)) {
            Ok((marker, stream)) => {
                assert_eq!(marker, b'S', "{context}: only shared leases arrive");
                release = stream;
            }
            Err(_) => return,
        }
    }
}

fn mcp_frames(project: &Path) -> Vec<u8> {
    let project = project.to_str().expect("utf8 project path");
    format!(
        "{}\n{}\n{}\n",
        serde_json::json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"lease-test","version":"0"}}
        }),
        serde_json::json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        serde_json::json!({
            "jsonrpc":"2.0", "id":2, "method":"tools/call",
            "params":{"name":"rem_graph_search","arguments":{"query":"add","projectPath":project}}
        }),
    )
    .into_bytes()
}

fn spawn_stdio_reader(project: &Path, barrier: &LeaseBarrier) -> ChildGuard {
    let mut command = barrier.child_command("shared");
    command
        .args(["serve", "--mcp", "--path"])
        .arg(project)
        .arg("--no-watch")
        .env("REM_GRAPH_NO_DAEMON", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().expect("spawn stdio MCP reader");
    child
        .stdin
        .as_mut()
        .expect("stdio MCP stdin")
        .write_all(&mcp_frames(project))
        .expect("write stdio MCP frames");
    ChildGuard::new(child)
}

fn assert_successful_mcp_output(output: &Output, context: &str) {
    assert!(
        output.status.success(),
        "{context} failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("\"id\":2") && stdout.contains("add"),
        "{context} did not return the tool result: {stdout}"
    );
}

fn unused_loopback_addr() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("reserve HTTP port");
    let address = listener.local_addr().expect("reserved HTTP address");
    drop(listener);
    address
}

fn connect_http(address: SocketAddr) -> TcpStream {
    let deadline = Instant::now() + WAIT;
    loop {
        match TcpStream::connect_timeout(&address, Duration::from_millis(100)) {
            Ok(stream) => return stream,
            Err(error) if Instant::now() < deadline => {
                let _ = error;
                std::thread::park_timeout(Duration::from_millis(5));
            }
            Err(error) => panic!("HTTP server did not bind before deadline: {error}"),
        }
    }
}

fn send_http_tool_call(stream: &mut TcpStream, address: SocketAddr, project: &Path) {
    stream
        .set_read_timeout(Some(WAIT))
        .expect("set HTTP read timeout");
    stream
        .set_write_timeout(Some(WAIT))
        .expect("set HTTP write timeout");
    let body = serde_json::json!({
        "jsonrpc":"2.0", "id":7, "method":"tools/call",
        "params":{"name":"rem_graph_search","arguments":{"query":"add","projectPath":project}}
    })
    .to_string();
    write!(
        stream,
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .expect("send HTTP MCP request");
    stream.flush().expect("flush HTTP MCP request");
}

fn wait_for_daemon(project: &Path) {
    let deadline = Instant::now() + WAIT;
    loop {
        let socket = rem_graph_daemon::recorded_socket_path(project)
            .expect("resolve the recorded v2 rendezvous socket");
        if rem_graph_daemon::attach_to_daemon(&socket).is_ok() {
            return;
        }
        assert!(Instant::now() < deadline, "daemon did not become ready");
        std::thread::park_timeout(Duration::from_millis(5));
    }
}

fn test_serial_guard() -> MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct LeaseHookEnv {
    old_addr: Option<std::ffi::OsString>,
    old_mode: Option<std::ffi::OsString>,
}

impl LeaseHookEnv {
    fn shared(barrier: &LeaseBarrier) -> Self {
        let guard = Self {
            old_addr: std::env::var_os(BARRIER_ADDR),
            old_mode: std::env::var_os(BARRIER_MODE),
        };
        // SAFETY: both named tests are serialized by `test_serial_guard`; child
        // processes receive explicit env values and no other test mutates them.
        unsafe {
            std::env::set_var(BARRIER_ADDR, barrier.address.to_string());
            std::env::set_var(BARRIER_MODE, "shared");
        }
        guard
    }
}

impl Drop for LeaseHookEnv {
    fn drop(&mut self) {
        // SAFETY: serialized by `test_serial_guard`, as above.
        unsafe {
            match self.old_addr.take() {
                Some(value) => std::env::set_var(BARRIER_ADDR, value),
                None => std::env::remove_var(BARRIER_ADDR),
            }
            match self.old_mode.take() {
                Some(value) => std::env::set_var(BARRIER_MODE, value),
                None => std::env::remove_var(BARRIER_MODE),
            }
        }
    }
}

#[test]
fn reader_lease_spans_stamp_check_through_last_row() {
    let _serial = test_serial_guard();
    let project = TestProject::indexed("reader-topologies");

    // CLI query.
    {
        let barrier = LeaseBarrier::new();
        let mut command = barrier.child_command("shared");
        command
            .args(["query", "add", "--path"])
            .arg(project.path())
            .arg("--json")
            .env("REM_GRAPH_NO_DAEMON", "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let reader = ChildGuard::new(command.spawn().expect("spawn CLI reader"));
        release_shared_arrivals(&barrier, project.path(), "CLI query");
        let output = reader.finish();
        assert!(output.status.success(), "CLI reader failed after release");
    }

    // Direct stdio MCP.
    {
        let barrier = LeaseBarrier::new();
        let mut reader = spawn_stdio_reader(project.path(), &barrier);
        release_shared_arrivals(&barrier, project.path(), "stdio MCP");
        // EOF shuts down the server, including its background catch-up thread.
        // Keep it alive until every lease reported by that process was probed.
        drop(reader.child_mut().stdin.take());
        assert_successful_mcp_output(&reader.finish(), "stdio MCP reader");
    }

    // A tool call on a real daemon session.
    {
        let barrier = LeaseBarrier::new();
        let mut daemon_command = Command::new(bin());
        daemon_command
            .args(["serve", "--mcp", "--path"])
            .arg(project.path())
            .arg("--no-watch")
            .env(rem_graph_daemon::REM_GRAPH_DAEMON_INTERNAL, "1")
            .env("REM_GRAPH_NO_WATCH", "1")
            // With a model installed the daemon warms its semantic index after
            // catch-up, one more shared lease that would reach this barrier
            // ahead of the request lease the test counts.
            .env("REM_GRAPH_SEMANTIC", "0")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        barrier.configure(&mut daemon_command, "shared");
        let mut daemon = ChildGuard::new(daemon_command.spawn().expect("spawn daemon reader"));
        // The daemon's STARTUP shared lease (state/owner/tombstone validation held
        // across pid/socket publication) reaches the same barrier first. Release it
        // so the rendezvous can be published; the next arrival is the per-request
        // lease this test is about, which proves the two acquisitions are distinct.
        let mut startup_release = barrier.wait(b'S');
        startup_release
            .write_all(b"R")
            .expect("release the daemon startup lease");
        wait_for_daemon(project.path());

        let socket = rem_graph_daemon::recorded_socket_path(project.path())
            .expect("resolve the recorded v2 rendezvous socket");
        // `projectPath` makes the daemon finish its catch-up before it answers,
        // so the kill below leaves no write-ahead log behind.
        let arguments = serde_json::json!({"query": "add", "projectPath": project.path()});
        let (done_tx, done_rx) = mpsc::channel();
        let worktree = project.path().to_path_buf();
        std::thread::spawn(move || {
            let result = rem_graph_daemon::call_tool(
                &socket,
                &worktree,
                "rem_graph_search",
                arguments,
                WAIT,
            );
            let _ = done_tx.send(result);
        });

        release_shared_arrivals(&barrier, project.path(), "daemon session MCP");
        done_rx
            .recv_timeout(WAIT)
            .expect("daemon call completed before deadline")
            .expect("daemon call answered");
        let _ = daemon.child_mut().kill();
        let _ = daemon.child_mut().wait();
    }

    // Streamable HTTP MCP.
    {
        let barrier = LeaseBarrier::new();
        let address = unused_loopback_addr();
        let registry_dir = project.http_registry_dir();
        assert!(
            registry_dir.starts_with(project.path()),
            "HTTP registry must be owned by the fixture"
        );
        let mut command = barrier.child_command("shared");
        command
            .args(["serve", "--http", "--path"])
            .arg(project.path())
            .arg("--http-addr")
            .arg(address.to_string())
            .env("REM_GRAPH_HTTP_REGISTRY_DIR", &registry_dir)
            .env("REM_GRAPH_NO_DAEMON", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut reader = ChildGuard::new(command.spawn().expect("spawn HTTP MCP reader"));
        let mut stream = connect_http(address);
        send_http_tool_call(&mut stream, address, project.path());
        release_shared_arrivals(&barrier, project.path(), "HTTP MCP");
        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .expect("read HTTP MCP response");
        assert!(response.contains("200 OK"), "HTTP response: {response}");
        assert!(response.contains("add"), "HTTP tool response: {response}");
        let _ = reader.child_mut().kill();
        let _ = reader.child_mut().wait();
        fs::remove_dir_all(&registry_dir).expect("remove fixture-owned HTTP registry");
        match fs::symlink_metadata(&registry_dir) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Ok(_) => panic!("fixture-owned HTTP registry survived explicit cleanup"),
            Err(error) => panic!("inspect cleaned HTTP registry failed: {error}"),
        }
    }

    // Status uses the same retained shared lease as ordinary reads (both
    // `--json` full path and default compact fast path).
    {
        let barrier = LeaseBarrier::new();
        let mut command = barrier.child_command("shared");
        command
            .args(["status", "--json"])
            .arg(project.path())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let reader = ChildGuard::new(command.spawn().expect("spawn status reader"));
        release_shared_arrivals(&barrier, project.path(), "status");
        let output = reader.finish();
        assert!(output.status.success(), "status failed after release");
        let value: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("status JSON response");
        assert_eq!(value["initialized"], serde_json::Value::Bool(true));
    }
    {
        let barrier = LeaseBarrier::new();
        let mut command = barrier.child_command("shared");
        command
            .arg("status")
            .arg(project.path())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let reader = ChildGuard::new(command.spawn().expect("spawn compact status reader"));
        release_shared_arrivals(&barrier, project.path(), "compact status");
        let output = reader.finish();
        assert!(
            output.status.success(),
            "compact status failed after release"
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(
            stdout.trim(),
            "OK (details: status -v | commands: --help)",
            "compact status output: {stdout}"
        );
    }
}

/// A sync never blocks a reader: held right after it took its shared lease
/// and the sync lock, a new reader opens the index at once, `status` reports
/// it readable, and only a writer that needs the index to itself waits.
#[test]
fn a_running_sync_never_blocks_new_reads() {
    let _serial = test_serial_guard();
    let project = TestProject::indexed("sync-and-readers");
    let paths = project.paths();
    let source = project.path().join("src/math.ts");
    fs::write(
        &source,
        "export function add(a: number, b: number) { return a + b + 1; }\n",
    )
    .expect("change watched source");

    let barrier = LeaseBarrier::new();
    let _env = LeaseHookEnv::shared(&barrier);
    let root = project.path().to_path_buf();
    let db = paths.current_db();
    let changed = source.clone();
    let (done_tx, done_rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = rem_graph_watch::sync_changed_paths(&root, &db, [changed]);
        let _ = done_tx.send(result);
    });

    let mut release = barrier.wait(b'S');
    assert_eq!(
        run_probe(project.path(), "probe-read"),
        "ACQUIRED",
        "a new reader passes a running sync"
    );
    let output = Command::new(bin())
        .args(["status", "--json"])
        .arg(project.path())
        .env_remove(BARRIER_ADDR)
        .env_remove(BARRIER_MODE)
        .output()
        .expect("run status during the sync");
    assert!(output.status.success(), "status during a sync must succeed");
    let status: serde_json::Value = serde_json::from_slice(&output.stdout).expect("status JSON");
    assert_eq!(
        status["initialized"],
        serde_json::Value::Bool(true),
        "{status}"
    );
    assert_ne!(
        status.get("rebuilding"),
        Some(&serde_json::Value::Bool(true)),
        "{status}"
    );
    let compact_output = Command::new(bin())
        .arg("status")
        .arg(project.path())
        .env_remove(BARRIER_ADDR)
        .env_remove(BARRIER_MODE)
        .output()
        .expect("run compact status during the sync");
    assert!(
        compact_output.status.success(),
        "compact status during a sync must succeed"
    );
    let compact_stdout = String::from_utf8_lossy(&compact_output.stdout);
    assert!(
        !compact_stdout.contains("State:   rebuilding"),
        "compact status must not report rebuilding during an incremental sync: {compact_stdout}"
    );
    assert_writer_blocked(project.path(), "a running sync");

    release.write_all(b"R").expect("release the sync");
    done_rx
        .recv_timeout(WAIT)
        .expect("sync completed before deadline")
        .expect("sync succeeded after release");
}

#[test]
fn lease_lifetime_child_process() {
    let Ok(action) = std::env::var(CHILD_ACTION) else {
        return;
    };
    let project = PathBuf::from(std::env::var_os(CHILD_PROJECT).expect("child project env"));
    let paths = IndexPaths::resolve(&project, None).expect("child IndexPaths");
    match action.as_str() {
        "probe-exclusive" => match IndexLease::acquire_exclusive_existing(
            &paths,
            Instant::now() + PROBE_WAIT,
            || false,
        ) {
            Ok(lease) => {
                println!("ACQUIRED");
                drop(lease);
            }
            Err(IndexLeaseError::TimedOut { .. }) => println!("TIMED_OUT"),
            Err(error) => panic!("unexpected exclusive probe error: {error}"),
        },
        "probe-read" => match Store::open_for_read(&paths, Instant::now() + PROBE_WAIT, || false) {
            Ok(store) => {
                println!("ACQUIRED");
                drop(store);
            }
            Err(StoreError::Lease(IndexLeaseError::TimedOut { .. })) => println!("TIMED_OUT"),
            Err(error) => panic!("unexpected read probe error: {error}"),
        },
        other => panic!("unknown lease-lifetime child action {other}"),
    }
}
