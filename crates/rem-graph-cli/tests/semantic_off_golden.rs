//! `REM_GRAPH_SEMANTIC=0` turns semantic search off, and explore must then
//! print exactly what the graph-only build printed before semantic search
//! existed. The goldens under `tests/golden/semantic_off/` were captured from
//! that build (`main` @ 41b41e9) and are compared byte for byte, so even a
//! one-character change to an off-path answer fails here (explore's output
//! budget depends on text length, `docs/designs/T1-report.md` §8).
//!
//! Regenerate only for an intentional graph-path change:
//! `REM_GRAPH_BLESS=1 cargo test -p rem-graph-rs --test semantic_off_golden`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "support/synthetic_model.rs"]
mod synthetic_model;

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
        .expect("rem-graph-cli is under crates/")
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

/// Tests run in parallel and the clock may tick in microseconds, so a counter
/// keeps every test directory distinct.
static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct TestDir(PathBuf);

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn project() -> TestDir {
    let dir = TestDir(std::env::temp_dir().join(format!(
        "rem-graph-semantic-off-{}-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )));
    for name in FIXTURES {
        copy_tree(
            &workspace()
                .join("crates/rem-graph-bench/fixtures")
                .join(name),
            &dir.0.join("p").join(name),
        );
    }
    dir
}

/// How semantic search is set up for one run.
#[derive(Clone, Copy)]
enum Semantic<'a> {
    /// `REM_GRAPH_SEMANTIC=0`.
    Off,
    /// On, with the model in this directory.
    Model(&'a Path),
}

fn cli(args: &[&str], semantic: Semantic<'_>) -> String {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_rem-graph"));
    cmd.args(args)
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_NO_WATCH", "1")
        .env_remove("REM_GRAPH_SEMANTIC");
    match semantic {
        Semantic::Off => cmd.env("REM_GRAPH_SEMANTIC", "0"),
        Semantic::Model(dir) => cmd.env("REM_GRAPH_MODEL_PATH", dir),
    };
    let output = cmd.output().expect("run rem-graph binary");
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).expect("utf8 stdout")
}

/// Run every query with `semantic` and compare with (or, blessing, write)
/// the goldens.
fn check_goldens(root: &str, semantic: Semantic<'_>, label: &str) {
    let golden_dir = workspace().join("crates/rem-graph-cli/tests/golden/semantic_off");
    let bless = std::env::var_os("REM_GRAPH_BLESS").is_some();
    for (name, query) in QUERIES {
        let actual = cli(&["explore", "--full", query, "-p", root], semantic);
        let path = golden_dir.join(format!("{name}.txt"));
        if bless {
            fs::create_dir_all(&golden_dir).unwrap();
            fs::write(&path, &actual).unwrap();
            continue;
        }
        let golden =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        assert!(
            actual == golden,
            "{label}: {name} ({query:?}) differs from its graph-only golden\n--- golden\n{golden}\n--- actual\n{actual}"
        );
    }
}

#[test]
fn explore_with_semantic_off_matches_the_graph_only_goldens() {
    let project = project();
    let root = project.0.join("p");
    let root = root.to_str().unwrap();
    cli(&["init", root], Semantic::Off);
    check_goldens(root, Semantic::Off, "graph-only index, switch off");
}

/// A model but no chunks (an index built with semantic search off) seeds
/// nothing, so every query keeps the graph-only answer.
#[test]
fn explore_with_a_model_but_no_chunks_matches_the_goldens() {
    let project = project();
    let root = project.0.join("p");
    let root = root.to_str().unwrap();
    let model = project.0.join("model");
    synthetic_model::write_model(&model);
    cli(&["init", root], Semantic::Off);
    check_goldens(root, Semantic::Model(&model), "model, no chunks");
}

/// The switch overrides an index full of chunks and an installed model.
#[test]
fn the_switch_turns_off_semantic_search_over_a_chunked_index() {
    let project = project();
    let root = project.0.join("p");
    let root = root.to_str().unwrap();
    let model = project.0.join("model");
    synthetic_model::write_model(&model);
    cli(&["init", root], Semantic::Model(&model));
    let status = cli(&["status", "--json", root], Semantic::Model(&model));
    assert!(status.contains("\"chunkedFiles\""), "{status}");
    assert!(
        !status.contains("\"chunkedFiles\":0"),
        "the index must hold chunks: {status}"
    );
    check_goldens(root, Semantic::Off, "chunked index, switch off");
    assert!(
        !project.0.join("p/.rem-graph/routing.jsonl").exists(),
        "with the switch off nothing is classified or logged"
    );
}

/// Under `--skeleton`, `Semantic::Off` and `Semantic::Model` (with no chunks)
/// must still produce byte-identical output for every query.
#[test]
fn explore_skeleton_with_semantic_off_matches_model_without_chunks() {
    let project = project();
    let root = project.0.join("p");
    let root = root.to_str().unwrap();
    let model = project.0.join("model");
    synthetic_model::write_model(&model);
    cli(&["init", root], Semantic::Off);
    for (name, query) in QUERIES {
        let off = cli(&["explore", "--skeleton", query, "-p", root], Semantic::Off);
        let model_no_chunks = cli(
            &["explore", "--skeleton", query, "-p", root],
            Semantic::Model(&model),
        );
        assert_eq!(
            off, model_no_chunks,
            "skeleton parity failed for {name} ({query:?})"
        );
    }
}
