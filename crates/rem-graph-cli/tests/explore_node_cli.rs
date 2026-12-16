//! CLI integration tests for the `explore` and `node` subcommands, which reuse
//! the MCP `rem_graph_explore` / `rem_graph_node` engine.
//!
//! Drives the real `rem-graph` binary against the committed mini fixture
//! (`crates/rem-graph-bench/fixtures/mini`) in a private temp project.

use std::path::{Path, PathBuf};
use std::process::Command;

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

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "rem-graph-cli-en-{label}-{}-{}",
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

fn copy_tree(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for entry in std::fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to);
        } else {
            std::fs::copy(&from, &to).unwrap();
        }
    }
}

struct Run {
    stdout: String,
    stderr: String,
    ok: bool,
}

fn run_in(cwd: &Path, args: &[&str]) -> Run {
    let output = Command::new(bin())
        .args(args)
        .current_dir(cwd)
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env_remove("REM_GRAPH_EXPLORE_MODE")
        .output()
        .expect("run rem-graph binary");
    Run {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        ok: output.status.success(),
    }
}

fn indexed_project(dir: &TestDir) -> PathBuf {
    let project = dir.path().join("mini");
    copy_tree(&mini_fixture(), &project);
    let p = project.to_str().unwrap();
    let run = run_in(dir.path(), &["init", p]);
    assert!(run.ok, "init failed: {} {}", run.stdout, run.stderr);
    project
}

#[test]
fn help_lists_explore_and_node_subcommands() {
    let dir = TestDir::new("help");
    let run = run_in(dir.path(), &["--help"]);
    assert!(run.ok, "--help must succeed: {}", run.stderr);
    assert!(
        run.stdout.contains("explore"),
        "top-level --help must list `explore`: {}",
        run.stdout
    );
    assert!(
        run.stdout.contains("node"),
        "top-level --help must list `node`: {}",
        run.stdout
    );

    // Neither subcommand may report `unrecognized subcommand`.
    let eh = run_in(dir.path(), &["explore", "--help"]);
    assert!(eh.ok, "explore --help must succeed: {}", eh.stderr);
    assert!(
        !eh.stderr.contains("unrecognized subcommand"),
        "explore must be a real subcommand: {}",
        eh.stderr
    );
    let nh = run_in(dir.path(), &["node", "--help"]);
    assert!(nh.ok, "node --help must succeed: {}", nh.stderr);
    assert!(
        !nh.stderr.contains("unrecognized subcommand"),
        "node must be a real subcommand: {}",
        nh.stderr
    );
    assert!(
        nh.stdout.contains("exact node ID"),
        "node help must advertise search-result IDs: {}",
        nh.stdout
    );

    let sh = run_in(dir.path(), &["search", "--help"]);
    assert!(sh.ok, "search --help must succeed: {}", sh.stderr);
    assert!(
        sh.stdout.contains("-p/--path") && sh.stdout.contains("positional"),
        "query help must distinguish the project path option: {}",
        sh.stdout
    );

    let status_help = run_in(dir.path(), &["status", "--help"]);
    assert!(
        status_help.ok,
        "status --help must succeed: {}",
        status_help.stderr
    );
    assert!(
        status_help.stdout.contains("optional positional"),
        "lifecycle help must identify its positional path: {}",
        status_help.stdout
    );
}

#[cfg(unix)]
#[test]
fn init_survives_a_one_mib_launcher_stack() {
    let dir = TestDir::new("small-launcher-stack");
    let project = dir.path().join("mini");
    copy_tree(&mini_fixture(), &project);

    let output = Command::new("sh")
        .arg("-c")
        .arg("ulimit -s 1024; exec \"$1\" init \"$2\"")
        .arg("rem-graph-small-stack")
        .arg(bin())
        .arg(&project)
        .current_dir(dir.path())
        .env("REM_GRAPH_NO_DAEMON", "1")
        .output()
        .expect("run rem-graph with a one MiB launcher stack");

    assert!(
        output.status.success(),
        "init must not depend on the platform main-thread stack size: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn explore_returns_nonempty_structured_output() {
    let dir = TestDir::new("explore");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();

    let run = run_in(dir.path(), &["explore", "Counter", "-p", p]);
    assert!(run.ok, "explore must succeed: {}", run.stderr);
    assert!(
        run.stdout.contains("## Exploration: Counter"),
        "explore output must carry the exploration header: {}",
        run.stdout
    );
    assert!(
        run.stdout.contains("Counter"),
        "explore output must mention the queried symbol: {}",
        run.stdout
    );
}

#[test]
fn explore_skeleton_and_max_chars_reach_the_engine() {
    let dir = TestDir::new("explore-skeleton");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();

    let help = run_in(dir.path(), &["explore", "--help"]);
    assert!(
        help.stdout.contains("--skeleton") && help.stdout.contains("--max-chars"),
        "explore --help must list both flags: {}",
        help.stdout
    );

    // Default (omitted mode) returns a bounded skeleton (<= 6,000 chars).
    let default_run = run_in(dir.path(), &["explore", "Counter", "-p", p]);
    assert!(
        default_run.ok,
        "default explore failed: {}",
        default_run.stderr
    );
    assert!(
        default_run.stdout.contains("Skeleton view")
            && default_run.stdout.contains("### Relevant Files & Symbols")
            && default_run.stdout.contains("rem_graph_node(symbols: [")
            && !default_run.stdout.contains("### Source Code"),
        "default explore must return skeleton:\n{}",
        default_run.stdout
    );
    assert!(
        default_run.stdout.len() <= 6_000,
        "default skeleton exceeded 6000 B: {}",
        default_run.stdout.len()
    );

    // Control: explicit `--full` carries source.
    let full = run_in(dir.path(), &["explore", "Counter", "-p", p, "--full"]);
    assert!(full.stdout.contains("```"), "full mode: {}", full.stdout);

    let run = run_in(
        dir.path(),
        &[
            "explore",
            "Counter",
            "-p",
            p,
            "--skeleton",
            "--max-chars",
            "4000",
        ],
    );
    assert!(run.ok, "explore --skeleton must succeed: {}", run.stderr);
    assert!(
        run.stdout.contains("### Relevant Files & Symbols") && !run.stdout.contains("```"),
        "skeleton lists symbols without source: {}",
        run.stdout
    );
    assert!(run.stdout.chars().count() <= 4000, "{}", run.stdout);

    // The engine owns validation, so its error proves the value was forwarded.
    let zero = run_in(
        dir.path(),
        &["explore", "Counter", "-p", p, "--max-chars", "0"],
    );
    assert!(
        !zero.ok && zero.stderr.contains("maxChars must be a positive integer"),
        "--max-chars 0 must fail closed: {} {}",
        zero.stdout,
        zero.stderr
    );
}

/// A project that defaults to a skeleton must still be able to ask for source,
/// and the prompt hook must not claim source it did not inject.
#[test]
fn a_skeleton_default_project_can_still_ask_for_source() {
    let dir = TestDir::new("explore-full");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();
    let config = project.join(".rem-graph/config.toml");
    let mut text = std::fs::read_to_string(&config).unwrap_or_default();
    text.push_str("\n[explore]\ndefault_mode = \"skeleton\"\n");
    std::fs::write(&config, text).unwrap();

    let by_default = run_in(dir.path(), &["explore", "Counter", "-p", p]);
    assert!(
        by_default.stdout.contains("(CLI `--full`)") && !by_default.stdout.contains("```"),
        "{}",
        by_default.stdout
    );
    let full = run_in(dir.path(), &["explore", "Counter", "-p", p, "--full"]);
    assert!(full.stdout.contains("```"), "{}", full.stdout);
    let both = run_in(
        dir.path(),
        &["explore", "Counter", "-p", p, "--full", "--skeleton"],
    );
    assert!(
        !both.ok && both.stderr.contains("cannot be used with"),
        "{}",
        both.stderr
    );

    let hook = run_in(
        dir.path(),
        &["prompt-hook", "-p", p, "how does Counter work"],
    );
    assert!(
        hook.stdout.contains("Skeleton view")
            && hook.stdout.contains("rem_graph_node(symbols: [...])")
            && !hook.stdout.contains("returned source"),
        "{} {}",
        hook.stdout,
        hook.stderr
    );
}

#[test]
fn explore_json_envelope_is_valid() {
    let dir = TestDir::new("explore-json");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();

    let run = run_in(dir.path(), &["explore", "Counter", "-p", p, "--json"]);
    assert!(run.ok, "explore --json must succeed: {}", run.stderr);
    let v: serde_json::Value = serde_json::from_str(&run.stdout).expect("explore emits JSON");
    assert_eq!(v["command"], serde_json::json!("explore"));
    assert_eq!(v["isError"], serde_json::json!(false));
    assert!(
        v["output"].as_str().unwrap().contains("Exploration"),
        "explore JSON output must carry the rendered text: {}",
        run.stdout
    );
}

#[test]
fn node_symbol_returns_source_and_trail() {
    let dir = TestDir::new("node-symbol");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();

    let run = run_in(dir.path(), &["node", "Counter", "-p", p]);
    assert!(run.ok, "node <symbol> must succeed: {}", run.stderr);
    assert!(
        run.stdout.contains("Counter"),
        "node output must name the symbol: {}",
        run.stdout
    );
    assert!(
        run.stdout.contains("Location:"),
        "node symbol output must carry the location line: {}",
        run.stdout
    );
}

#[test]
fn search_json_node_id_round_trips_through_node() {
    let dir = TestDir::new("node-id");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();

    let search = run_in(
        dir.path(),
        &["search", "Counter", "-p", p, "--json", "--strict"],
    );
    assert!(search.ok, "search --json must succeed: {}", search.stderr);
    let results: serde_json::Value =
        serde_json::from_str(&search.stdout).expect("search emits JSON");
    let id = results[0]["node"]["id"]
        .as_str()
        .expect("search result carries node.id");

    let node = run_in(dir.path(), &["node", id, "-p", p, "--strict"]);
    assert!(
        node.ok,
        "node <search-result-id> must succeed: {}",
        node.stderr
    );
    assert!(
        node.stdout.contains("## Counter (class)"),
        "node ID must render the named target, not the opaque ID: {}",
        node.stdout
    );
    assert!(
        node.stdout.contains("src/math.ts"),
        "node ID must preserve the target location: {}",
        node.stdout
    );
}

#[test]
fn node_file_returns_numbered_source() {
    let dir = TestDir::new("node-file");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();

    let run = run_in(dir.path(), &["node", "src/math.ts", "-p", p]);
    assert!(run.ok, "node <file> must succeed: {}", run.stderr);
    assert!(
        run.stdout.contains("src/math.ts"),
        "node file output must name the file: {}",
        run.stdout
    );
    assert!(
        run.stdout.contains("export function add"),
        "node file output must include the verbatim source: {}",
        run.stdout
    );
}

#[test]
fn node_file_accepts_pasted_line_and_range_selectors() {
    let dir = TestDir::new("node-file-ranges");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();

    // Full paths exercise file mode directly; basenames also prove the CLI does
    // not misroute a line-suffixed indexed file to symbol lookup.
    for target in [
        "src/math.ts:5-6",
        "math.ts:5-6",
        "src/math.ts#L5-L6",
        "math.ts#L5-6",
    ] {
        let run = run_in(dir.path(), &["node", target, "-p", p]);
        assert!(run.ok, "node {target} must succeed: {}", run.stderr);
        assert!(
            run.stdout.contains("5\texport class Counter {")
                && run.stdout.contains("6\t  private value = 0;"),
            "node {target} must render the inclusive requested range: {}",
            run.stdout
        );
        assert!(
            !run.stdout.contains("4\t") && !run.stdout.contains("7\t"),
            "node {target} must not leak adjacent lines: {}",
            run.stdout
        );
    }

    let pointer = run_in(dir.path(), &["node", "math.ts:8", "-p", p]);
    assert!(
        pointer.ok,
        "single-line pointer must succeed: {}",
        pointer.stderr
    );
    assert!(
        pointer
            .stdout
            .contains("8\t  increment(step: number = 1): number {")
            && !pointer.stdout.contains("7\t"),
        "a single-line suffix must start the read at that line: {}",
        pointer.stdout
    );
}

#[test]
fn node_accepts_inline_file_hash_symbol_pin_in_single_and_batch_mode() {
    let dir = TestDir::new("node-inline-pin");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();

    // Single target with `file#Symbol`
    let single = run_in(dir.path(), &["node", "src/math.ts#Counter", "-p", p]);
    assert!(single.ok, "single file#Symbol failed: {}", single.stderr);
    assert!(
        single.stdout.contains("## Counter (class)") && single.stdout.contains("src/math.ts:5"),
        "unexpected single output:\n{}",
        single.stdout
    );

    // Batch targets with `file#Symbol`
    let batch = run_in(
        dir.path(),
        &["node", "src/math.ts#Counter", "src/math.ts#add", "-p", p],
    );
    assert!(batch.ok, "batch file#Symbol failed: {}", batch.stderr);
    assert!(
        batch.stdout.contains("## Counter (class)") && batch.stdout.contains("## add (function)"),
        "unexpected batch output:\n{}",
        batch.stdout
    );
}

#[test]
fn explore_mode_env_precedence_respects_explicit_flags_and_config() {
    let dir = TestDir::new("explore-mode-env");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();

    // 1. `REM_GRAPH_EXPLORE_MODE=skeleton` beats `[explore] default_mode = "full"`.
    std::fs::write(
        project.join(".rem-graph/config.toml"),
        "[explore]\ndefault_mode = \"full\"\n",
    )
    .unwrap();
    let env_skel = Command::new(bin())
        .args(["explore", "Counter", "-p", p])
        .current_dir(dir.path())
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_SEMANTIC", "0")
        .env("REM_GRAPH_EXPLORE_MODE", "skeleton")
        .output()
        .expect("run explore with env=skeleton");
    assert!(env_skel.status.success());
    let skel_out = String::from_utf8_lossy(&env_skel.stdout);
    assert!(
        skel_out.contains("Skeleton view"),
        "REM_GRAPH_EXPLORE_MODE=skeleton must override config default_mode=full:\n{skel_out}"
    );
    assert!(!skel_out.contains("### Source Code"), "{skel_out}");

    // 2. Explicit `--full` beats `REM_GRAPH_EXPLORE_MODE=skeleton`.
    let flag_full = Command::new(bin())
        .args(["explore", "Counter", "--full", "-p", p])
        .current_dir(dir.path())
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_SEMANTIC", "0")
        .env("REM_GRAPH_EXPLORE_MODE", "skeleton")
        .output()
        .expect("run explore --full with env=skeleton");
    assert!(flag_full.status.success());
    let full_out = String::from_utf8_lossy(&flag_full.stdout);
    assert!(
        full_out.contains("### Source Code"),
        "explicit --full must beat REM_GRAPH_EXPLORE_MODE=skeleton:\n{full_out}"
    );

    // 3. `REM_GRAPH_EXPLORE_MODE=full` beats `[explore] default_mode = "skeleton"`.
    std::fs::write(
        project.join(".rem-graph/config.toml"),
        "[explore]\ndefault_mode = \"skeleton\"\n",
    )
    .unwrap();
    let env_full = Command::new(bin())
        .args(["explore", "Counter", "-p", p])
        .current_dir(dir.path())
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_SEMANTIC", "0")
        .env("REM_GRAPH_EXPLORE_MODE", "full")
        .output()
        .expect("run explore with env=full over config=skeleton");
    assert!(env_full.status.success());
    let env_full_out = String::from_utf8_lossy(&env_full.stdout);
    assert!(
        env_full_out.contains("### Source Code"),
        "REM_GRAPH_EXPLORE_MODE=full must override config default_mode=skeleton:\n{env_full_out}"
    );
}

#[test]
fn explore_directory_prefix_fast_path_supports_skeleton_and_full_modes() {
    let dir = TestDir::new("explore-dir");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();

    // Default skeleton mode on `src/` hits directory prefix fast-path.
    let skel = run_in(dir.path(), &["explore", "src/", "-p", p]);
    assert!(skel.ok, "explore src/ failed: {}", skel.stderr);
    assert!(
        skel.stdout.contains("indexed file")
            && skel.stdout.contains("under `src/`")
            && skel.stdout.contains("Skeleton view")
            && skel.stdout.contains("src/math.ts")
            && !skel.stdout.contains("### Source Code"),
        "unexpected skeleton directory explore output:\n{}",
        skel.stdout
    );

    // Explicit `--full` returns verbatim source for directory files without
    // leaking `NodeKind::File` into `####` headers.
    let full = run_in(dir.path(), &["explore", "src/", "--full", "-p", p]);
    assert!(full.ok, "explore src/ --full failed: {}", full.stderr);
    assert!(
        full.stdout.contains("under `src/`")
            && full.stdout.contains("### Source Code")
            && full.stdout.contains("export class Counter")
            && !full.stdout.contains("(file)"),
        "unexpected full directory explore output:\n{}",
        full.stdout
    );

    // Exact file path must NOT be hijacked into directory summary.
    let exact = run_in(dir.path(), &["explore", "src/math.ts", "-p", p]);
    assert!(exact.ok, "explore src/math.ts failed: {}", exact.stderr);
    assert!(
        !exact.stdout.contains("under `src/math.ts/`") && exact.stdout.contains("Counter"),
        "exact file query was misrouted:\n{}",
        exact.stdout
    );
}
