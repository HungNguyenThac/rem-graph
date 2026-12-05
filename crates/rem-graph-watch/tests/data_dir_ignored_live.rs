//! A live watcher ignores both builds' data directories (T1, isolation).
//!
//! rem-graph writes `.rem-graph/` (DB, locks, logs) inside the project it
//! watches, and a repository indexed by upstream CodeGraph also holds
//! `.codegraph/`. Neither may reach a sync: otherwise the watcher would index
//! its own data directory, or react to the other build's writes.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rem_graph_watch::{ProjectWatcher, WatchOptions, sync_project_once};

struct TestRoot(PathBuf);

impl TestRoot {
    fn new(label: &str) -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after the Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "rem-graph-watch-datadir-{label}-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create test project");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wait_for(synced: &Arc<Mutex<Vec<String>>>, wanted: &str, write: impl Fn(usize)) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut round = 0usize;
    while !synced.lock().unwrap().iter().any(|path| path == wanted) {
        assert!(
            Instant::now() < deadline,
            "the watcher never reported {wanted}"
        );
        round += 1;
        write(round);
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[test]
#[allow(clippy::field_reassign_with_default)] // WatchOptions has private test hooks.
fn writes_inside_either_data_directory_never_reach_a_sync() {
    let root = TestRoot::new("live");
    fs::create_dir_all(root.path().join("src")).unwrap();
    fs::write(root.path().join("src/keep.ts"), "export const keep = 1;\n").unwrap();
    // Builds the index, so `.rem-graph/` exists and is being written to.
    sync_project_once(root.path()).expect("build the index");
    assert!(
        root.path().join(".rem-graph").is_dir(),
        "the data dir is .rem-graph"
    );
    for dir in [".codegraph", ".rem-graph-wsl", ".codegraph-wsl"] {
        fs::create_dir_all(root.path().join(dir)).unwrap();
    }

    let synced: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&synced);
    let mut options = WatchOptions::default();
    options.debounce = Duration::from_millis(200);
    options.on_sync_complete = Some(Arc::new(move |outcome| {
        sink.lock().unwrap().extend(outcome.trigger_paths);
    }));
    let watcher = ProjectWatcher::start(root.path(), options)
        .expect("start the watcher")
        .expect("watching is enabled for a temporary project");

    // Positive control: a source edit is reported (FSEvents starts a moment late).
    wait_for(&synced, "src/canary.ts", |round| {
        fs::write(
            root.path().join("src/canary.ts"),
            format!("export const canary = {round};\n"),
        )
        .unwrap();
    });

    // Source-looking files and state files inside every data directory. The
    // selected root's own `config.toml` / `codegraph.json` are deliberately NOT
    // written: those are the watcher's control inputs and must trigger a reload.
    for dir in [
        ".rem-graph",
        ".codegraph",
        ".rem-graph-wsl",
        ".codegraph-wsl",
    ] {
        for name in ["stray.ts", "stray.py", "notes.json", "daemon.log"] {
            fs::write(
                root.path().join(dir).join(name),
                "export const stray = 1;\n",
            )
            .unwrap();
        }
    }
    for dir in [".codegraph", ".rem-graph-wsl", ".codegraph-wsl"] {
        for name in ["config.toml", "codegraph.json"] {
            fs::write(root.path().join(dir).join(name), "x = 1\n").unwrap();
        }
    }
    // A later source edit proves the strays had every chance to be reported first.
    wait_for(&synced, "src/after.ts", |round| {
        fs::write(
            root.path().join("src/after.ts"),
            format!("export const after = {round};\n"),
        )
        .unwrap();
    });
    watcher.stop();

    let seen = synced.lock().unwrap().clone();
    let leaked: Vec<&String> = seen
        .iter()
        .filter(|path| path.starts_with(".rem-graph") || path.starts_with(".codegraph"))
        .collect();
    assert!(
        leaked.is_empty(),
        "data-directory writes reached a sync: {leaked:?}"
    );
}
