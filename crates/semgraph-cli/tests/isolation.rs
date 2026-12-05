//! Isolation from upstream CodeGraph (T1, step D1).
//!
//! semgraph runs on the same machine and repository as the global CodeGraph
//! (TypeScript 1.6.2 and the Rust `codegraph`). These tests compute every path
//! and name semgraph owns for one fixed project and assert the set is DISJOINT
//! from upstream's. Upstream's values are spelled out literally below — never
//! read from `brand` — so a regression that points a constant back at them fails.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use semgraph_core::{IndexPaths, brand};

/// Env mutation is process-global; serialise the tests that do it.
static ENV: Mutex<()> = Mutex::new(());

fn fixed_project(label: &str) -> (PathBuf, PathBuf) {
    // A deep path so the daemon socket falls back to the tmpdir name on every OS.
    let base = std::env::temp_dir().join(format!("sg-isolation-{label}-{}", std::process::id()));
    let project = base.join("p".repeat(110));
    std::fs::create_dir_all(&project).unwrap();
    (
        base.canonicalize().unwrap(),
        project.canonicalize().unwrap(),
    )
}

fn components(path: &Path) -> Vec<String> {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn project_state_paths_are_disjoint_from_upstream_codegraph() {
    let (base, project) = fixed_project("paths");
    let paths = IndexPaths::resolve(&project, None).unwrap();

    // Upstream CodeGraph's per-project state (TS 1.6.2 and the Rust port agree).
    let upstream_root = project.join(".codegraph");
    let upstream: BTreeSet<PathBuf> = [
        "codegraph.db",
        "index.lock",
        "daemon.pid",
        "daemon.log",
        "daemon.sock",
        "writer.pid",
        "writer.json",
        "config.toml",
    ]
    .iter()
    .map(|name| upstream_root.join(name))
    .chain([upstream_root.clone(), project.join(".codegraph-wsl")])
    .collect();

    let ours: BTreeSet<PathBuf> = [
        paths.current_root().to_path_buf(),
        paths.current_db(),
        paths.permanent_lock(),
        paths.daemon_pid(),
        paths.daemon_log(),
        paths.daemon_socket(),
        paths.config_toml(),
        paths.state_slots()[0].clone(),
        paths.state_slots()[1].clone(),
        semgraph_daemon::writer_pid_path(&project).unwrap(),
        semgraph_daemon::daemon_pid_path(&project).unwrap(),
        semgraph_daemon::daemon_log_path(&project).unwrap(),
    ]
    .into_iter()
    .collect();

    assert!(
        ours.is_disjoint(&upstream),
        "semgraph and codegraph share paths: {:?}",
        ours.intersection(&upstream).collect::<Vec<_>>()
    );
    for path in &ours {
        assert!(path.starts_with(project.join(".semgraph")), "{path:?}");
        assert!(
            !components(path).iter().any(|c| c.starts_with(".codegraph")),
            "{path:?} sits under an upstream data dir"
        );
    }
    assert_eq!(brand::DATA_DIR, ".semgraph");
    assert_eq!(brand::WSL_DATA_DIR, ".semgraph-wsl");
    let _ = std::fs::remove_dir_all(&base);
}

#[cfg(unix)]
#[test]
fn daemon_socket_name_is_not_upstream_s() {
    let (base, project) = fixed_project("socket");
    let socket = semgraph_daemon::daemon_socket_path(&project).unwrap();
    assert!(
        socket.starts_with(std::env::temp_dir()),
        "a long path falls back to the tmpdir socket: {socket:?}"
    );
    let name = socket.file_name().unwrap().to_string_lossy().into_owned();
    // Upstream: `codegraph-v2-<hash>.sock` (Rust) / `codegraph-<hash>.sock` (TS).
    assert!(
        name.starts_with("semgraph-v2-") && name.ends_with(".sock"),
        "{name}"
    );
    assert!(!name.starts_with("codegraph-"), "{name}");
    assert_ne!(socket, project.join(".codegraph").join("daemon.sock"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn global_registries_are_disjoint_from_upstream_codegraph() {
    let _guard = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = std::env::temp_dir().join(format!("sg-isolation-home-{}", std::process::id()));
    let xdg = home.join("xdg-state");
    let saved: Vec<(&str, Option<std::ffi::OsString>)> = [
        "HOME",
        #[cfg(windows)]
        "LOCALAPPDATA",
        "XDG_STATE_HOME",
        brand::ENV_DIR,
        "SEMGRAPH_MCP_REGISTRY_DIR",
        "SEMGRAPH_HTTP_REGISTRY_DIR",
        "CODEGRAPH_MCP_REGISTRY_DIR",
        "CODEGRAPH_HTTP_REGISTRY_DIR",
    ]
    .into_iter()
    .map(|key| (key, std::env::var_os(key)))
    .collect();

    // SAFETY: serialised by ENV; restored below.
    unsafe {
        std::env::set_var("HOME", &home);
        #[cfg(windows)]
        std::env::set_var("LOCALAPPDATA", home.join("local"));
        std::env::remove_var("SEMGRAPH_MCP_REGISTRY_DIR");
        std::env::remove_var("SEMGRAPH_HTTP_REGISTRY_DIR");
        // An upstream override exported by the user must not move OUR registries.
        std::env::set_var("CODEGRAPH_MCP_REGISTRY_DIR", home.join("their-mcp"));
        std::env::set_var("CODEGRAPH_HTTP_REGISTRY_DIR", home.join("their-http"));
        std::env::remove_var("XDG_STATE_HOME");
    }
    let default_home = (
        semgraph_daemon::mcp_registry::registry_dir(),
        semgraph_daemon::http_registry::registry_dir(),
    );
    unsafe { std::env::set_var("XDG_STATE_HOME", &xdg) };
    let with_xdg = (
        semgraph_daemon::mcp_registry::registry_dir(),
        semgraph_daemon::http_registry::registry_dir(),
    );
    unsafe {
        for (key, value) in saved {
            match value {
                Some(value) => std::env::set_var(key, value),
                None => std::env::remove_var(key),
            }
        }
    }

    let upstream: BTreeSet<PathBuf> = [
        #[cfg(windows)]
        home.join("local/codegraph/mcp"),
        #[cfg(windows)]
        home.join("local/codegraph/http"),
        home.join(".local/state/codegraph/mcp"),
        home.join(".local/state/codegraph/http"),
        xdg.join("codegraph/mcp"),
        xdg.join("codegraph/http"),
        home.join(".codegraph/daemons"), // TS 1.6.2
        home.join("their-mcp"),
        home.join("their-http"),
    ]
    .into_iter()
    .collect();
    #[cfg(unix)]
    let bases = [home.join(".local/state"), xdg];
    #[cfg(windows)]
    let bases = [home.join("local"), home.join("local")];
    for ((mcp, http), base) in [&default_home, &with_xdg].into_iter().zip(bases) {
        assert_eq!(mcp, &base.join("semgraph/mcp"));
        assert_eq!(http, &base.join("semgraph/http"));
    }
    let ours: BTreeSet<PathBuf> = [default_home.0, default_home.1, with_xdg.0, with_xdg.1]
        .into_iter()
        .collect();

    assert!(ours.is_disjoint(&upstream), "{ours:?} vs {upstream:?}");
}

#[test]
fn names_that_an_agent_or_a_shell_sees_are_semgraph() {
    assert_eq!(brand::MCP_SERVER_NAME, "semgraph");
    assert_eq!(brand::BIN_NAME, "semgraph");
    assert_eq!(brand::ENV_DIR, "SEMGRAPH_DIR");
    for tool in semgraph_mcp::schemas::TOOL_NAMES {
        assert!(tool.starts_with("semgraph_"), "{tool}");
    }
    // The env var names the daemon and watcher read.
    assert_eq!(semgraph_daemon::SEMGRAPH_NO_DAEMON, "SEMGRAPH_NO_DAEMON");
    assert_eq!(semgraph_watch::SEMGRAPH_NO_WATCH, "SEMGRAPH_NO_WATCH");
    assert_eq!(
        semgraph_daemon::mcp_registry::SEMGRAPH_MCP_REGISTRY_DIR,
        "SEMGRAPH_MCP_REGISTRY_DIR"
    );
    assert_eq!(
        semgraph_daemon::http_registry::SEMGRAPH_HTTP_REGISTRY_DIR,
        "SEMGRAPH_HTTP_REGISTRY_DIR"
    );
}
