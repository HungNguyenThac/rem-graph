//! Integration tests for CLI `rem-graph search` with `terms.json` expansion,
//! qualified B-Tree seek (`Type::method`), `--json` stdout purity, and `--strict`.

use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_rem-graph"))
}

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "rem-graph-search-terms-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn run(cwd: &Path, args: &[&str]) -> (bool, String, String) {
    let output = Command::new(bin())
        .args(args)
        .current_dir(cwd)
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_SEMANTIC", "0")
        .output()
        .expect("run rem-graph binary");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn cli_search_applies_terms_json_preserves_json_stdout_and_finds_qualified_overloads() {
    let dir = TestDir::new("terms-and-qualified");
    let root = dir.path();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("src/broadcast.rs"),
        r#"
pub struct Receiver;
impl Receiver {
    pub fn recv_ref(&self) -> usize { 1 }
}

pub struct Sender;
impl Sender {
    pub fn send(&self) -> usize { 1 }
}
"#,
    )
    .unwrap();
    std::fs::write(
        root.join("src/bounded.rs"),
        r#"
pub struct Sender;
impl Sender {
    pub fn send(&self) -> usize { 2 }
}
"#,
    )
    .unwrap();

    let p = root.to_str().unwrap();
    let (ok, out, err) = run(root, &["init", p]);
    assert!(ok, "init failed:\nstdout={out}\nstderr={err}");

    std::fs::write(
        root.join(".rem-graph/terms.json"),
        r#"{"terms": {"slow consumer": ["Receiver::recv_ref", "GhostSymbol"]}}"#,
    )
    .unwrap();

    // 1. Human text search hits term target on turn 1 with `> Terms applied:` note.
    let (ok, out, err) = run(root, &["search", "slow consumer", "-p", p]);
    assert!(ok, "search failed:\nstdout={out}\nstderr={err}");
    assert!(
        out.contains("> Terms applied:"),
        "expected Terms applied note, got:\n{out}"
    );
    assert!(
        out.contains("recv_ref"),
        "expected Receiver::recv_ref hit, got:\n{out}"
    );
    assert!(
        out.contains("GhostSymbol"),
        "expected stale target notice, got:\n{out}"
    );

    // 2. `--json` keeps top-level JSON array pure on stdout and routes stale warning to stderr.
    let (ok, out, err) = run(root, &["search", "slow consumer", "-p", p, "--json"]);
    assert!(ok, "search --json failed:\nstdout={out}\nstderr={err}");
    let parsed: serde_json::Value =
        serde_json::from_str(&out).expect("stdout must be pure JSON array");
    let arr = parsed.as_array().expect("top-level JSON array");
    assert!(!arr.is_empty(), "expected term hit in JSON array");
    assert_eq!(arr[0]["node"]["name"], "recv_ref");
    assert!(
        err.contains("GhostSymbol"),
        "expected stale target warning on stderr, got:\n{err}"
    );

    // 3. Qualified B-Tree seek finds both Sender::send definitions on search & node.
    let (ok, out, err) = run(root, &["search", "Sender::send", "-p", p, "--json"]);
    assert!(ok, "qualified search failed:\nstdout={out}\nstderr={err}");
    let parsed: serde_json::Value = serde_json::from_str(&out).unwrap();
    let files: Vec<&str> = parsed
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v["node"]["filePath"].as_str())
        .collect();
    assert!(files.contains(&"src/broadcast.rs"), "got {files:?}");
    assert!(files.contains(&"src/bounded.rs"), "got {files:?}");

    // 4. `--strict` still fails on genuine miss.
    let (ok, _, _) = run(
        root,
        &["search", "totally_missing_xyz", "-p", p, "--strict"],
    );
    assert!(!ok, "--strict must exit non-zero on empty search");
}
