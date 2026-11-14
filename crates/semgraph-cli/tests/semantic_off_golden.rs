//! `SEMGRAPH_SEMANTIC=0` turns semantic search off, and explore must then
//! print exactly what the graph-only build printed before semantic search
//! existed. The goldens under `tests/golden/semantic_off/` were captured from
//! that build (`main` @ 41b41e9) and are compared byte for byte, so even a
//! one-character change to an off-path answer fails here (explore's output
//! budget depends on text length, `docs/designs/T1-report.md` §8).
//!
//! Regenerate only for an intentional graph-path change:
//! `SEMGRAPH_BLESS=1 cargo test -p semgraph-rs --test semantic_off_golden`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const FIXTURES: [&str; 3] = ["typescript", "python", "rust"];

/// Name-bag, natural-language and mixed queries over the three corpora.
const QUERIES: [(&str, &str); 6] = [
    ("symbol_single", "callableSemanticsUniqueHelper"),
    ("symbol_bag", "runAll collisionTarget"),
    ("nl_delete", "delete an item from the list"),
    ("nl_generator", "how does the generator task run"),
    ("mixed_legacy", "where is runLegacy called from"),
    ("nl_miss", "skip unchanged files"),
];

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("semgraph-cli is under crates/")
        .to_path_buf()
}

fn copy_tree(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let (from, to) = (entry.path(), dst.join(entry.file_name()));
        if from.is_dir() {
            copy_tree(&from, &to);
        } else {
            fs::copy(&from, &to).unwrap();
        }
    }
}

struct TestDir(PathBuf);

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn project() -> TestDir {
    let dir = TestDir(std::env::temp_dir().join(format!(
        "semgraph-semantic-off-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )));
    for name in FIXTURES {
        copy_tree(
            &workspace().join("crates/semgraph-bench/fixtures").join(name),
            &dir.0.join(name),
        );
    }
    dir
}

fn cli(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_semgraph"))
        .args(args)
        .env("SEMGRAPH_NO_DAEMON", "1")
        .env("SEMGRAPH_NO_WATCH", "1")
        .env("SEMGRAPH_SEMANTIC", "0")
        .output()
        .expect("run semgraph binary");
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).expect("utf8 stdout")
}

#[test]
fn explore_with_semantic_off_matches_the_graph_only_goldens() {
    let project = project();
    let root = project.0.to_str().unwrap();
    cli(&["init", root]);
    let golden_dir = workspace().join("crates/semgraph-cli/tests/golden/semantic_off");
    let bless = std::env::var_os("SEMGRAPH_BLESS").is_some();
    for (name, query) in QUERIES {
        let actual = cli(&["explore", query, "-p", root]);
        let path = golden_dir.join(format!("{name}.txt"));
        if bless {
            fs::create_dir_all(&golden_dir).unwrap();
            fs::write(&path, &actual).unwrap();
            continue;
        }
        let golden = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        assert!(
            actual == golden,
            "{name} ({query:?}) differs from its graph-only golden\n--- golden\n{golden}\n--- actual\n{actual}"
        );
    }
}
