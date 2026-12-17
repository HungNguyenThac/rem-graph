use std::fs::OpenOptions;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result};

use crate::REM_GRAPH_DAEMON_INTERNAL;

/// Env var the detached HTTP child reads to know it IS the background server and
/// must run the foreground serve path (NOT re-detach). Set on the spawned child
/// by [`spawn_detached_http`]; the CLI checks it before deciding to detach.
pub const REM_GRAPH_HTTP_DETACH_INTERNAL: &str = "REM_GRAPH_HTTP_DETACH_INTERNAL";

/// Env var the daemon child reads to disable its live file watcher. Kept in
/// sync with `rem_graph_watch::REM_GRAPH_NO_WATCH`; duplicated here so the
/// daemon crate does not need to depend on rem-graph-watch just for a string.
const REM_GRAPH_NO_WATCH: &str = "REM_GRAPH_NO_WATCH";

/// Internal marker used only when a lazy explicit-project service starts a
/// daemon. That caller performs the mandatory first catch-up synchronously, so
/// the daemon must subscribe its watcher but skip its usual duplicate startup
/// catch-up pass.
pub const REM_GRAPH_SKIP_STARTUP_CATCHUP: &str = "REM_GRAPH_SKIP_STARTUP_CATCHUP";

#[cfg(windows)]
const DETACHED_PROCESS: u32 = 0x0000_0008;
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// Spawn a detached background daemon by re-invoking `exe serve --mcp --path
/// <root>` with `REM_GRAPH_DAEMON_INTERNAL=1`. When the index root already exists,
/// stdout+stderr append to `.rem-graph/daemon.log`; otherwise they use the null
/// sink rather than creating an index namespace solely for logging. The child is
/// detached from this process group and a tiny reaper thread waits for its exit.
/// The executable path is a parameter so the daemon crate stays testable; the
/// CLI passes `std::env::current_exe()?`.
///
/// `no_watch` forwards the `--no-watch` intent to the detached child EXPLICITLY
/// via `Command.env` instead of mutating this process's global environment.
/// When `true`, the child sees `REM_GRAPH_NO_WATCH=1` and disables its live
/// file watcher, exactly as if the flag had been inherited — but without any
/// global-env mutation in the parent.
pub fn spawn_detached_daemon(exe: &Path, root: &Path, no_watch: bool) -> Result<()> {
    spawn_detached_daemon_inner(exe, root, no_watch, false).map(|_| ())
}

/// Like [`spawn_detached_daemon`], returning a flag that flips to `true`
/// (`Ordering::Release`) as soon as the existing reaper thread observes the
/// child exit. Spawns no extra thread.
pub fn spawn_detached_daemon_observed(
    exe: &Path,
    root: &Path,
    no_watch: bool,
) -> Result<Arc<AtomicBool>> {
    spawn_detached_daemon_inner(exe, root, no_watch, false)
}

/// Spawn a daemon for lazy explicit-`projectPath` services. The daemon owns the
/// watcher immediately but skips its background catch-up because the caller
/// waits for one synchronous catch-up before returning the first tool result.
pub fn spawn_detached_daemon_for_project_service(
    exe: &Path,
    root: &Path,
    no_watch: bool,
) -> Result<()> {
    spawn_detached_daemon_inner(exe, root, no_watch, true).map(|_| ())
}

fn spawn_detached_daemon_inner(
    exe: &Path,
    root: &Path,
    no_watch: bool,
    skip_startup_catch_up: bool,
) -> Result<Arc<AtomicBool>> {
    // Resolved once, fail-closed: the log target must be the project's own v2
    // rendezvous log, never a reconstructed path.
    let home = crate::paths::DaemonHome::resolve(root)?;
    // The log lives in the store's `daemons/`, which the first daemon would
    // only create after this redirect: make it now, inside an index root that
    // already exists.
    if home.index_paths().current_root().is_dir() {
        let _ = std::fs::create_dir_all(home.dir());
    }
    let log_path = home.log();
    // console-window-guard: `detach` starts it with no console (DETACHED_PROCESS).
    let mut command = Command::new(exe);
    command
        .arg("serve")
        .arg("--mcp")
        .arg("--path")
        .arg(root)
        .env(REM_GRAPH_DAEMON_INTERNAL, "1")
        // Never inherit a transient caller's session overrides into the
        // project-wide shared daemon; each client propagates its own
        // `REM_GRAPH_EXPLORE_MODE` / `REM_GRAPH_NODE_MAX_CHARS` per request
        // via `tool_client`.
        .env_remove(rem_graph_core::config::EXPLORE_MODE_ENV)
        .env_remove(rem_graph_core::config::NODE_MAX_CHARS_ENV)
        .stdin(Stdio::null())
        .stdout(log_target(&log_path))
        .stderr(log_target(&log_path));
    if no_watch {
        command.env(REM_GRAPH_NO_WATCH, "1");
    }
    if skip_startup_catch_up {
        command.env(REM_GRAPH_SKIP_STARTUP_CATCHUP, "1");
    }

    detach(&mut command);

    let mut child = command
        .spawn()
        .with_context(|| format!("spawning detached daemon via {}", exe.display()))?;
    let exited = Arc::new(AtomicBool::new(false));
    let reaper_exited = Arc::clone(&exited);
    let _reaper = std::thread::spawn(move || {
        let _ = child.wait();
        reaper_exited.store(true, Ordering::Release);
    });
    Ok(exited)
}

/// Open a project-local append target only when its parent is already a directory.
/// Falling back to the null sink keeps a failed background start from creating a
/// lockless index root merely to hold diagnostics.
fn log_target(path: &Path) -> Stdio {
    if !path.parent().is_some_and(Path::is_dir) {
        return Stdio::null();
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_or_else(|_| Stdio::null(), Stdio::from)
}

/// Spawn a detached background HTTP MCP server by re-invoking `exe serve --http
/// --http-addr <addr> [--path <project>]` with `REM_GRAPH_HTTP_DETACH_INTERNAL=1`
/// so the child runs the foreground serve path and does NOT re-detach. Stdout
/// and stderr are appended to `log_file`; the child is detached from this
/// process group (shared [`detach`] primitive) and a reaper thread waits on it.
/// Returns the child pid so the parent can write the registry entry.
pub fn spawn_detached_http(
    exe: &Path,
    addr: &str,
    project: Option<&Path>,
    log_file: &Path,
) -> Result<u32> {
    // console-window-guard: `detach` starts it with no console (DETACHED_PROCESS).
    let mut command = Command::new(exe);
    command
        .arg("serve")
        .arg("--http")
        .arg("--http-addr")
        .arg(addr)
        .env(REM_GRAPH_HTTP_DETACH_INTERNAL, "1")
        .stdin(Stdio::null())
        .stdout(open_log(log_file))
        .stderr(open_log(log_file));
    if let Some(project) = project {
        command.arg("--path").arg(project);
    }

    detach(&mut command);

    let mut child = command
        .spawn()
        .with_context(|| format!("spawning detached HTTP server via {}", exe.display()))?;
    let pid = child.id();
    let _reaper = std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(pid)
}

fn open_log(path: &Path) -> Stdio {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_or_else(|_| Stdio::null(), Stdio::from)
}

#[cfg(unix)]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt as _;

    // SAFETY / async-signal-safety contract: `pre_exec` runs in the forked child
    // AFTER fork() and BEFORE exec(). In that window only async-signal-safe work
    // is permitted (no heap allocation, no locks, no Rust std I/O) because the
    // child shares the parent's address space until exec and the runtime is in an
    // indeterminate state. The closure below calls EXACTLY ONE thing —
    // `setsid()`, a bare async-signal-safe syscall (rustix issues it directly,
    // no allocation) — and returns its result. Nothing else runs here.
    //
    // Why setsid: `process_group(0)` only put the daemon in a new process GROUP;
    // it stayed in the proxy's session. `setsid()` makes the daemon a SESSION
    // LEADER in a brand-new session, so terminal/session signals from the host do
    // not reach the shared daemon. Reaping is handled by `spawn_detached_daemon`'s
    // child-wait thread; setsid alone does not make a live parent stop owning the
    // child process table entry.
    unsafe {
        command.pre_exec(|| {
            rustix::process::setsid()?;
            Ok(())
        });
    }
}

#[cfg(windows)]
fn detach(command: &mut Command) {
    use std::os::windows::process::CommandExt as _;
    command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    use super::{spawn_detached_daemon, spawn_detached_daemon_observed};

    fn temp_root(label: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "rem-graph-spawn-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn zombie_children_of_current_process() -> usize {
        let parent_pid = std::process::id();
        let Ok(entries) = fs::read_dir("/proc") else {
            return 0;
        };

        entries
            .flatten()
            .filter_map(|entry| entry.file_name().to_string_lossy().parse::<u32>().ok())
            .filter_map(|pid| fs::read_to_string(format!("/proc/{pid}/stat")).ok())
            .filter(|stat| {
                let Some((_, rest)) = stat.rsplit_once(')') else {
                    return false;
                };
                let mut fields = rest.split_whitespace();
                let state = fields.next();
                let ppid = fields.next().and_then(|raw| raw.parse::<u32>().ok());
                state == Some("Z") && ppid == Some(parent_pid)
            })
            .count()
    }

    fn eventually_no_zombie_children(timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if zombie_children_of_current_process() == 0 {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        zombie_children_of_current_process() == 0
    }

    /// A `true` binary that exits 0 at once: `/bin/true` on Linux, only
    /// `/usr/bin/true` on macOS.
    fn true_bin() -> &'static Path {
        ["/bin/true", "/usr/bin/true"]
            .into_iter()
            .map(Path::new)
            .find(|exe| exe.exists())
            .expect("a `true` binary at /bin/true or /usr/bin/true")
    }

    #[test]
    fn spawn_detached_daemon_reaps_exited_child() {
        let exe = true_bin();
        let root = temp_root("reap-exited-child");

        spawn_detached_daemon(exe, &root, false).expect("spawn short-lived daemon command");

        assert!(
            eventually_no_zombie_children(Duration::from_secs(1)),
            "spawn_detached_daemon must reap an exited child instead of leaving a zombie"
        );

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn lockless_root_recovery_spawn_does_not_create_absent_index_root() {
        let exe = true_bin();
        let project = temp_root("lockless-absent-root");
        let log = crate::paths::daemon_log_path(&project).expect("resolve daemon log");
        let index_root = log.parent().expect("daemon log has an index root");
        assert!(!index_root.exists());

        spawn_detached_daemon(exe, &project, false).expect("spawn short-lived daemon command");

        assert!(project.is_dir());
        assert!(!index_root.exists());
        assert!(!log.exists());
        assert!(
            eventually_no_zombie_children(Duration::from_secs(1)),
            "spawn_detached_daemon must reap the absent-root control child"
        );
        let _ = fs::remove_dir_all(project);
    }

    #[test]
    fn lockless_root_recovery_spawn_keeps_existing_index_root_log() {
        let exe = true_bin();
        let project = temp_root("lockless-existing-root");
        let log = crate::paths::daemon_log_path(&project).expect("resolve daemon log");
        let index_root = log
            .parent()
            .and_then(Path::parent)
            .expect("daemon log is in the index root's daemons/");
        fs::create_dir(index_root).expect("create existing index root");

        spawn_detached_daemon(exe, &project, false).expect("spawn short-lived daemon command");

        assert!(fs::metadata(&log).is_ok_and(|metadata| metadata.is_file()));
        assert!(
            eventually_no_zombie_children(Duration::from_secs(1)),
            "spawn_detached_daemon must reap the existing-root control child"
        );
        let _ = fs::remove_dir_all(project);
    }

    #[test]
    fn spawn_detached_http_returns_pid_and_reaps_child() {
        let exe = true_bin();
        let root = temp_root("http-reap");
        let log = root.join("http.log");

        let pid = super::spawn_detached_http(exe, "127.0.0.1:0", Some(&root), &log)
            .expect("spawn short-lived http command");
        assert!(pid > 0, "spawn_detached_http must return the child pid");

        assert!(
            eventually_no_zombie_children(Duration::from_secs(1)),
            "spawn_detached_http must reap an exited child instead of leaving a zombie"
        );

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn spawn_detached_daemon_observed_flips_flag_on_early_exit() {
        let exe = true_bin();
        let root = temp_root("observed-early-exit");

        let exited = spawn_detached_daemon_observed(exe, &root, false)
            .expect("spawn short-lived observed daemon command");
        let deadline = Instant::now() + Duration::from_secs(1);
        while !exited.load(Ordering::Acquire) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            exited.load(Ordering::Acquire),
            "spawn_detached_daemon_observed must flip exited flag when child exits"
        );
        assert!(
            eventually_no_zombie_children(Duration::from_secs(1)),
            "spawn_detached_daemon_observed must reap exited child"
        );

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn spawn_detached_daemon_strips_explore_mode_env_from_child() {
        use std::os::unix::fs::PermissionsExt;

        static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        struct EnvGuard {
            _lock: std::sync::MutexGuard<'static, ()>,
            prev_explore: Option<std::ffi::OsString>,
            prev_node: Option<std::ffi::OsString>,
        }
        impl Drop for EnvGuard {
            fn drop(&mut self) {
                // SAFETY: serialized by ENV_LOCK across this test.
                unsafe {
                    match &self.prev_explore {
                        Some(val) => {
                            std::env::set_var(rem_graph_core::config::EXPLORE_MODE_ENV, val);
                        }
                        None => std::env::remove_var(rem_graph_core::config::EXPLORE_MODE_ENV),
                    }
                    match &self.prev_node {
                        Some(val) => {
                            std::env::set_var(rem_graph_core::config::NODE_MAX_CHARS_ENV, val);
                        }
                        None => std::env::remove_var(rem_graph_core::config::NODE_MAX_CHARS_ENV),
                    }
                }
            }
        }

        let lock = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let prev_explore = std::env::var_os(rem_graph_core::config::EXPLORE_MODE_ENV);
        let prev_node = std::env::var_os(rem_graph_core::config::NODE_MAX_CHARS_ENV);
        // SAFETY: serialized by ENV_LOCK.
        unsafe {
            std::env::set_var(rem_graph_core::config::EXPLORE_MODE_ENV, "full");
            std::env::set_var(rem_graph_core::config::NODE_MAX_CHARS_ENV, "7500");
        }
        let _guard = EnvGuard {
            _lock: lock,
            prev_explore,
            prev_node,
        };

        let project = temp_root("strip-explore-mode");
        let log = crate::paths::daemon_log_path(&project).expect("resolve daemon log");
        let index_root = log
            .parent()
            .and_then(Path::parent)
            .expect("daemon log lives inside index root");
        fs::create_dir_all(index_root).expect("create index root");

        let probe_exe = project.join("print-env.sh");
        fs::write(
            &probe_exe,
            "#!/bin/sh\nprintf 'EXPLORE_MODE=[%s]\\nNODE_MAX_CHARS=[%s]\\n' \"${REM_GRAPH_EXPLORE_MODE:-}\" \"${REM_GRAPH_NODE_MAX_CHARS:-}\"\n",
        )
        .expect("write probe script");
        fs::set_permissions(&probe_exe, fs::Permissions::from_mode(0o755))
            .expect("chmod probe script");

        let exited = spawn_detached_daemon_observed(&probe_exe, &project, false)
            .expect("spawn probe daemon");
        let deadline = Instant::now() + Duration::from_secs(2);
        while !exited.load(Ordering::Acquire) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(exited.load(Ordering::Acquire), "probe child must exit");

        let logged = fs::read_to_string(&log).expect("read daemon log");
        assert!(
            logged.contains("EXPLORE_MODE=[]") && logged.contains("NODE_MAX_CHARS=[]"),
            "detached daemon must NOT inherit REM_GRAPH_EXPLORE_MODE or REM_GRAPH_NODE_MAX_CHARS from spawner; log: {logged:?}"
        );
        let _ = fs::remove_dir_all(project);
    }
}
