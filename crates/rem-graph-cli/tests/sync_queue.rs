//! End-to-end integration tests for daemon-queued coalesced `rem-graph sync`,
//! `retain_project_daemon` (`projectPath` catch-up), and fail-fast fallback.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct TestDir(PathBuf);

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn test_dir(name: &str) -> TestDir {
    let dir = TestDir(std::env::temp_dir().join(format!(
        "rem-graph-sync-queue-{name}-{}-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )));
    fs::create_dir_all(&dir.0).expect("create test temp dir");
    dir
}

struct KillOnDrop(u32);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        rem_graph_daemon::terminate_pid(self.0);
    }
}

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn write_sample_project(root: &Path, file_count: usize) {
    let src = root.join("src");
    fs::create_dir_all(&src).expect("create src dir");
    for i in 0..file_count {
        fs::write(
            src.join(format!("mod_{i:02}.ts")),
            format!(
                "export function compute_{i}(x: number): number {{\n  return x + {i};\n}}\n\
                 export const VALUE_{i} = compute_{i}({i});\n"
            ),
        )
        .expect("write ts file");
    }
}

fn init_project(root: &Path) {
    let out = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["init", root.to_str().unwrap()])
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_NO_WATCH", "1")
        .env("REM_GRAPH_SEMANTIC", "0")
        .output()
        .expect("run rem-graph init");
    assert!(out.status.success(), "init failed: {out:?}");
}

fn wait_for_running_daemon(project: &Path) -> Option<u32> {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        let pid = fs::read_to_string(rem_graph_daemon::daemon_pid_path(project).ok()?)
            .ok()
            .and_then(|raw| rem_graph_daemon::decode_lock_info(&raw))
            .map(|info| info.pid)
            .filter(|&pid| pid > 0 && rem_graph_daemon::is_process_alive(pid));
        let socket = rem_graph_daemon::recorded_socket_path(project).ok();
        if let (Some(pid), Some(socket)) = (pid, socket)
            && rem_graph_daemon::rendezvous_accepts(&socket)
        {
            return Some(pid);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

fn spawn_test_daemon(
    root: &Path,
    no_watch: bool,
    hello_version_override: Option<&str>,
) -> (ChildGuard, KillOnDrop, u32) {
    let log_path = rem_graph_daemon::daemon_log_path(root).expect("resolve daemon log path");
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).expect("create daemons dir");
    }
    let log_file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .expect("open daemon log");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_rem-graph"));
    cmd.args(["serve", "--mcp", "--path", root.to_str().unwrap()])
        .env("REM_GRAPH_DAEMON_INTERNAL", "1")
        .env("REM_GRAPH_SEMANTIC", "0")
        .env("REM_GRAPH_DAEMON_IDLE_TIMEOUT_MS", "120000")
        .env("REM_GRAPH_STARTUP_HANDSHAKE_TIMEOUT_MS", "120000")
        .env_remove("REM_GRAPH_NO_DAEMON")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(log_file));
    if no_watch {
        cmd.env("REM_GRAPH_NO_WATCH", "1");
        // Its startup catch-up would race the test's own sync for the edits.
        cmd.env(rem_graph_daemon::REM_GRAPH_SKIP_STARTUP_CATCHUP, "1");
    } else {
        cmd.env_remove("REM_GRAPH_NO_WATCH");
        cmd.env("REM_GRAPH_WATCH_DEBOUNCE_MS", "50");
    }
    if let Some(version) = hello_version_override {
        cmd.env("REM_GRAPH_TEST_DAEMON_HELLO_VERSION", version);
    } else {
        cmd.env_remove("REM_GRAPH_TEST_DAEMON_HELLO_VERSION");
    }
    let child = cmd.spawn().expect("spawn test daemon");
    let pid = wait_for_running_daemon(root).expect("test daemon becomes ready");
    (ChildGuard(child), KillOnDrop(pid), pid)
}

fn daemon_log(root: &Path) -> String {
    rem_graph_daemon::daemon_log_path(root)
        .ok()
        .and_then(|p| fs::read_to_string(p).ok())
        .unwrap_or_default()
}

/// Wait for the CLI process itself instead of EOF on stdout/stderr pipes
/// inherited by a detached replacement daemon (which blocks `.output()` on
/// Windows until the replacement daemon idle-exits).
fn run_cli_capture(cmd: &mut Command) -> (std::process::ExitStatus, String, String) {
    let capture = test_dir("cli-capture");
    let stdout = capture.0.join("stdout");
    let stderr = capture.0.join("stderr");
    let status = cmd
        .stdin(Stdio::null())
        .stdout(fs::File::create(&stdout).expect("create stdout capture"))
        .stderr(fs::File::create(&stderr).expect("create stderr capture"))
        .status()
        .expect("run rem-graph binary");
    (
        status,
        fs::read_to_string(&stdout).unwrap_or_default(),
        fs::read_to_string(&stderr).unwrap_or_default(),
    )
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_completed_batch_waiters(log: &str) -> Vec<usize> {
    strip_ansi(log)
        .lines()
        .filter(|line| line.contains("daemon sync batch completed"))
        .filter_map(|line| {
            let after = line.split("waiters=").nth(1)?;
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse::<usize>().ok()
        })
        .collect()
}

fn assert_symbol_indexed(root: &Path, symbol: &str) {
    let out = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["search", symbol, "-p", root.to_str().unwrap(), "--strict"])
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_NO_WATCH", "1")
        .env("REM_GRAPH_SEMANTIC", "0")
        .output()
        .expect("run rem-graph search");
    assert!(
        out.status.success(),
        "expected symbol {symbol} to be indexed; stdout={}, stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn parallel_cli_sync_coalesces_through_running_daemon() {
    let dir = test_dir("parallel");
    let root = dir.0.join("p");
    write_sample_project(&root, 40);
    init_project(&root);

    let (_child, _kill, _pid) = spawn_test_daemon(&root, true, None);

    fs::write(
        root.join("src/mod_00.ts"),
        "export function parallelSyncCoalescedMarker(): number { return 777; }\n",
    )
    .expect("edit file");

    let barrier = Arc::new(Barrier::new(5));
    let handles: Vec<_> = (0..5)
        .map(|_| {
            let root = root.clone();
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                Command::new(env!("CARGO_BIN_EXE_rem-graph"))
                    .args(["sync", root.to_str().unwrap()])
                    .env("REM_GRAPH_SEMANTIC", "0")
                    .env_remove("REM_GRAPH_NO_DAEMON")
                    .output()
                    .expect("run rem-graph sync")
            })
        })
        .collect();

    for handle in handles {
        let out = handle.join().expect("sync thread");
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success(),
            "parallel sync must succeed without timeout:\nstdout={stdout}\nstderr={stderr}"
        );
        assert!(
            stdout.contains("Synced:"),
            "expected Synced summary on stdout:\n{stdout}"
        );
        assert!(
            !stderr.contains("timed out"),
            "unexpected timeout in stderr:\n{stderr}"
        );
    }

    assert_symbol_indexed(&root, "parallelSyncCoalescedMarker");

    let log = daemon_log(&root);
    let batch_waiters = parse_completed_batch_waiters(&log);
    assert!(
        !batch_waiters.is_empty(),
        "expected daemon sync batches in daemon.log:\n{log}"
    );
    let total_waiters: usize = batch_waiters.iter().sum();
    assert_eq!(
        total_waiters, 5,
        "all 5 parallel CLI syncs must route through SyncCoordinator (batches={batch_waiters:?}):\n{log}"
    );
    assert!(
        batch_waiters.len() < 5,
        "5 parallel CLI syncs should coalesce into fewer than 5 batches (got {batch_waiters:?}):\n{log}"
    );
}

#[test]
fn cli_sync_with_live_watcher_succeeds_without_timeout() {
    let dir = test_dir("watcher");
    let root = dir.0.join("p");
    write_sample_project(&root, 20);
    init_project(&root);

    let (_child, _kill, _pid) = spawn_test_daemon(&root, false, None);

    // Trigger watcher activity, then write a new symbol and immediately run CLI sync.
    fs::write(
        root.join("src/mod_01.ts"),
        "export function watcherFirstEdit(): number { return 1; }\n",
    )
    .expect("first edit");
    std::thread::sleep(Duration::from_millis(60));
    fs::write(
        root.join("src/mod_02.ts"),
        "export function watcherConcurrentCliMarker(): number { return 2; }\n",
    )
    .expect("second edit");

    let out = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["sync", root.to_str().unwrap()])
        .env("REM_GRAPH_SEMANTIC", "0")
        .env_remove("REM_GRAPH_NO_DAEMON")
        .output()
        .expect("run rem-graph sync alongside live watcher");
    assert!(
        out.status.success(),
        "CLI sync alongside live watcher must succeed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_symbol_indexed(&root, "watcherConcurrentCliMarker");

    let log = daemon_log(&root);
    assert!(
        log.contains("daemon sync batch completed"),
        "CLI sync should route through daemon SyncCoordinator:\n{log}"
    );
}

#[test]
fn cli_sync_no_daemon_debug_log_and_quiet_preserve_contract() {
    let dir = test_dir("flags");
    let root = dir.0.join("p");
    write_sample_project(&root, 4);
    init_project(&root);

    let (_child, _kill, _pid) = spawn_test_daemon(&root, true, None);

    // 1. REM_GRAPH_NO_DAEMON=1 runs directly without touching daemon SyncCoordinator.
    fs::write(
        root.join("src/mod_00.ts"),
        "export function noDaemonEdit(): number { return 10; }\n",
    )
    .expect("edit for no-daemon");
    let out = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["sync", root.to_str().unwrap()])
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_SEMANTIC", "0")
        .output()
        .expect("run no-daemon sync");
    assert!(out.status.success(), "no-daemon sync failed: {out:?}");
    assert_symbol_indexed(&root, "noDaemonEdit");

    // 2. --debug-log runs locally so per-file diagnostic JSONL is recorded.
    let debug_log = dir.0.join("sync-diag.jsonl");
    fs::write(
        root.join("src/mod_01.ts"),
        "export function debugLogEdit(): number { return 20; }\n",
    )
    .expect("edit for debug-log");
    let out = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args([
            "sync",
            root.to_str().unwrap(),
            "--debug-log",
            debug_log.to_str().unwrap(),
        ])
        .env("REM_GRAPH_SEMANTIC", "0")
        .env_remove("REM_GRAPH_NO_DAEMON")
        .output()
        .expect("run debug-log sync");
    assert!(out.status.success(), "debug-log sync failed: {out:?}");
    let diag_text = fs::read_to_string(&debug_log).expect("diagnostic log written");
    assert!(
        diag_text.contains("\"file_complete\"") && diag_text.contains("\"phase_end\""),
        "expected per-file diagnostics in JSONL:\n{diag_text}"
    );
    assert_symbol_indexed(&root, "debugLogEdit");

    // Neither REM_GRAPH_NO_DAEMON=1 nor --debug-log should have routed through daemon.
    let log = daemon_log(&root);
    assert!(
        !log.contains("daemon sync batch completed"),
        "local-only modes must bypass daemon SyncCoordinator:\n{log}"
    );

    // 3. --quiet via daemon suppresses stdout and stderr.
    let out = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["sync", root.to_str().unwrap(), "--quiet"])
        .env("REM_GRAPH_SEMANTIC", "0")
        .env_remove("REM_GRAPH_NO_DAEMON")
        .output()
        .expect("run quiet daemon sync");
    assert!(out.status.success(), "quiet sync failed: {out:?}");
    assert!(
        out.stdout.is_empty(),
        "quiet sync must emit empty stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let log = daemon_log(&root);
    assert!(
        log.contains("daemon sync batch completed"),
        "quiet sync should still route through daemon:\n{log}"
    );
}

#[test]
fn cli_sync_fails_fast_on_foreign_daemon_without_stopping_it() {
    let dir = test_dir("foreign");
    let root = dir.0.join("p");
    write_sample_project(&root, 3);
    init_project(&root);

    let (mut foreign, _kill, foreign_pid) = spawn_test_daemon(&root, true, Some("99.0.0"));

    fs::write(
        root.join("src/mod_00.ts"),
        "export function foreignFallbackMarker(): number { return 99; }\n",
    )
    .expect("edit");

    let out = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["sync", root.to_str().unwrap()])
        .env("REM_GRAPH_SEMANTIC", "0")
        .env("RUST_LOG", "rem_graph=debug")
        .env_remove("REM_GRAPH_NO_DAEMON")
        .output()
        .expect("run sync against foreign daemon");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "sync must fall back locally on foreign daemon:\nstderr={stderr}"
    );
    assert_eq!(
        stderr.matches("foreign_daemon").count(),
        1,
        "must fail fast once on ForeignDaemon:\n{stderr}"
    );
    assert!(
        foreign.0.try_wait().unwrap().is_none(),
        "foreign daemon (pid {foreign_pid}) must never be stopped"
    );
    assert_symbol_indexed(&root, "foreignFallbackMarker");
}

#[test]
fn cli_sync_replaces_older_release_daemon() {
    let dir = test_dir("older");
    let root = dir.0.join("p");
    write_sample_project(&root, 3);
    init_project(&root);

    let (_old_child, _old_kill, old_pid) = spawn_test_daemon(&root, true, Some("0.1.0"));

    fs::write(
        root.join("src/mod_00.ts"),
        "export function replacedOlderDaemonMarker(): number { return 1; }\n",
    )
    .expect("edit");

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_rem-graph"));
    cmd.args(["sync", root.to_str().unwrap()])
        .env("REM_GRAPH_SEMANTIC", "0")
        .env_remove("REM_GRAPH_NO_DAEMON");
    let (status, stdout, stderr) = run_cli_capture(&mut cmd);
    assert!(
        status.success(),
        "sync against older daemon must succeed:\nstdout={stdout}\nstderr={stderr}"
    );
    let new_pid = wait_for_running_daemon(&root).expect("replacement daemon should be live");
    let _new_kill = KillOnDrop(new_pid);
    assert_ne!(
        new_pid, old_pid,
        "older release daemon must be replaced by current install"
    );
    assert_symbol_indexed(&root, "replacedOlderDaemonMarker");
    let log = daemon_log(&root);
    assert!(
        log.contains("daemon sync batch completed"),
        "replacement daemon should have handled the sync:\n{log}"
    );
}

#[test]
fn retain_project_daemon_catches_up_via_daemon_sync_coordinator() {
    let dir = test_dir("project-service");
    let root = dir.0.join("p");
    write_sample_project(&root, 4);
    init_project(&root);

    let (_child, _kill, _pid) = spawn_test_daemon(&root, true, None);

    fs::write(
        root.join("src/mod_00.ts"),
        "export function projectPathCoalescedMarker(): number { return 55; }\n",
    )
    .expect("edit before retain_project_daemon");

    let lease = rem_graph_daemon::retain_project_daemon(&root, true)
        .expect("retain_project_daemon should catch up via running daemon");
    assert_symbol_indexed(&root, "projectPathCoalescedMarker");
    drop(lease);

    let log = daemon_log(&root);
    assert!(
        log.contains("daemon sync batch completed"),
        "retain_project_daemon catch-up should route through SyncCoordinator:\n{log}"
    );
}

fn hold_sync_lock(root: &Path) -> fs::File {
    let lock_path = root.join(".rem-graph/sync.lock");
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .expect("open sync.lock");
    file.try_lock().expect("acquire sync.lock in test");
    file
}

#[test]
fn direct_sync_wait_timeout_reports_sync_lock_not_permanent_index_lock() {
    let dir = test_dir("direct-timeout");
    let root = dir.0.join("p");
    write_sample_project(&root, 2);
    init_project(&root);

    let held = hold_sync_lock(&root);
    let started = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["sync", root.to_str().unwrap(), "--wait-timeout", "1"])
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_SEMANTIC", "0")
        .output()
        .expect("run direct sync with 1s wait-timeout");
    let elapsed = started.elapsed();
    let _ = held.unlock();

    assert!(!out.status.success(), "contended sync must time out");
    assert!(
        elapsed >= Duration::from_millis(800) && elapsed < Duration::from_secs(10),
        "expected ~1s bounded wait, took {elapsed:?}"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("sync.lock") && stderr.contains("--wait-timeout"),
        "timeout error should name sync.lock and --wait-timeout:\n{stderr}"
    );
    assert!(
        !stderr.contains("permanent index lock"),
        "sync.lock timeout must not mention permanent index lock:\n{stderr}"
    );
}

#[test]
fn direct_sync_waits_for_sync_lock_release_and_succeeds() {
    let dir = test_dir("direct-wait-recover");
    let root = dir.0.join("p");
    write_sample_project(&root, 2);
    init_project(&root);

    fs::write(
        root.join("src/mod_00.ts"),
        "export function waitedForSyncLockMarker(): number { return 300; }\n",
    )
    .expect("edit");

    let held = hold_sync_lock(&root);
    let releaser = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        let _ = held.unlock();
        drop(held);
    });

    let out = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["sync", root.to_str().unwrap(), "--wait-timeout", "30"])
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_SEMANTIC", "0")
        .output()
        .expect("run waiting direct sync");
    releaser.join().unwrap();

    assert!(
        out.status.success(),
        "direct sync must succeed once sync.lock releases:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_symbol_indexed(&root, "waitedForSyncLockMarker");
}

#[cfg(unix)]
#[test]
fn direct_sync_cancels_promptly_on_sigint() {
    let dir = test_dir("direct-sigint");
    let root = dir.0.join("p");
    write_sample_project(&root, 2);
    init_project(&root);

    let held = hold_sync_lock(&root);
    let mut child = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["sync", root.to_str().unwrap(), "--wait-timeout", "300"])
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_SEMANTIC", "0")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn waiting direct sync");

    // Let the process enter the sync.lock wait loop, then deliver SIGINT (Ctrl-C).
    std::thread::sleep(Duration::from_millis(200));
    let started = Instant::now();
    let kill_status = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .expect("deliver SIGINT");
    assert!(kill_status.success(), "kill -INT failed: {kill_status:?}");

    let status = child.wait().expect("wait for interrupted sync");
    let elapsed = started.elapsed();
    let _ = held.unlock();

    assert!(!status.success(), "SIGINT must abort waiting sync");
    assert!(
        elapsed < Duration::from_secs(3),
        "Ctrl-C must cancel promptly instead of waiting 300s (took {elapsed:?})"
    );
}
