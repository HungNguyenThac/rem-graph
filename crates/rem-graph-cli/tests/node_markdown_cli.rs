//! `rem-graph node` on Markdown documents. The real binary must print exactly
//! what the MCP `rem_graph_node` tool answers, and must route a Markdown
//! spelling to file mode without turning headings into file targets.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

struct TestDir {
    path: PathBuf,
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

struct Run {
    stdout: String,
    stderr: String,
    ok: bool,
}

fn run_in(cwd: &Path, args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(args)
        .current_dir(cwd)
        .env("REM_GRAPH_NO_DAEMON", "1")
        .output()
        .expect("run rem-graph binary");
    Run {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        ok: output.status.success(),
    }
}

/// An indexed project with a root `README.md`, `docs/X.md` and a `docs/ONLY.md`
/// that has no root-level namesake.
fn project(label: &str) -> TestDir {
    let dir = TestDir {
        path: std::env::temp_dir().join(format!(
            "rem-graph-node-md-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        )),
    };
    let root = &dir.path;
    std::fs::create_dir_all(root.join("docs")).unwrap();
    // Directories named like heading queries, to prove headings are not paths.
    std::fs::create_dir_all(root.join("api/auth")).unwrap();
    std::fs::write(root.join("lib.ts"), "export function a(): void {}\n").unwrap();
    std::fs::write(
        root.join("README.md"),
        "# Title\n\nbody\n\n## Usage\n\ntext\n",
    )
    .unwrap();
    std::fs::write(
        root.join("docs/X.md"),
        "# Guide\n\n## 4.10 Save\n\nSAVE_BODY\n\n## API / Auth\n\nAUTH_BODY\n\n## api/auth\n\nPATH_BODY\n",
    )
    .unwrap();
    std::fs::write(root.join("docs/ONLY.md"), "# Only\n").unwrap();
    let run = run_in(root, &["init", root.to_str().unwrap()]);
    assert!(run.ok, "init failed: {} {}", run.stdout, run.stderr);
    dir
}

/// Run `rem-graph node <cli> -p <root>` and require stdout to equal the engine's
/// answer to `args` byte for byte.
fn assert_same_as_mcp(root: &Path, cli: &[&str], args: Value) -> String {
    let engine = rem_graph_mcp::RemGraphEngine::open(root).unwrap();
    let result = engine.execute("rem_graph_node", &args);
    assert_ne!(result.is_error, Some(true), "engine refused {args}");
    let expected: Vec<&str> = result.content.iter().map(|c| c.text.as_str()).collect();

    let mut argv = vec!["node"];
    argv.extend_from_slice(cli);
    argv.extend(["-p", root.to_str().unwrap()]);
    let run = run_in(root, &argv);
    assert!(run.ok, "{cli:?} failed: {}", run.stderr);
    assert_eq!(run.stdout, format!("{}\n", expected.join("\n")), "{cli:?}");
    run.stdout
}

#[test]
fn file_forms_print_the_mcp_answer() {
    let dir = project("file");
    let root = &dir.path;
    let out = assert_same_as_mcp(root, &["README.md"], json!({"file": "README.md"}));
    assert!(out.contains("## Usage"), "{out}");
    for spec in ["README.md:1-3", "README.md#L1-L3", "docs/X.md:3-5"] {
        let out = assert_same_as_mcp(root, &[spec], json!({"file": spec}));
        assert!(!out.contains("not found"), "{spec}: {out}");
    }
    assert_same_as_mcp(
        root,
        &["docs/X.md", "--symbols-only"],
        json!({"file": "docs/X.md", "symbolsOnly": true}),
    );
    assert_same_as_mcp(
        root,
        &["docs/X.md", "--offset", "3", "--limit", "3"],
        json!({"file": "docs/X.md", "offset": 3, "limit": 3}),
    );
    // A root-level document with file flags: no path separator to lean on.
    assert_same_as_mcp(
        root,
        &["README.md", "--symbols-only"],
        json!({"file": "README.md", "symbolsOnly": true}),
    );
}

#[test]
fn heading_forms_print_the_mcp_answer() {
    let dir = project("heading");
    let root = &dir.path;
    let out = assert_same_as_mcp(
        root,
        &["4.10", "-f", "docs/X.md"],
        json!({"symbol": "4.10", "file": "docs/X.md"}),
    );
    assert!(out.contains("SAVE_BODY"), "{out}");
    let out = assert_same_as_mcp(
        root,
        &["4.10", "API / Auth", "-f", "docs/X.md"],
        json!({"symbols": ["4.10", "API / Auth"], "file": "docs/X.md"}),
    );
    assert!(
        out.contains("SAVE_BODY") && out.contains("AUTH_BODY"),
        "{out}"
    );
    // `api/auth` is also a directory under the working directory.
    let out = assert_same_as_mcp(
        root,
        &["api/auth", "4.10", "-f", "docs/X.md"],
        json!({"symbols": ["api/auth", "4.10"], "file": "docs/X.md"}),
    );
    assert!(out.contains("PATH_BODY"), "{out}");
}

#[test]
fn json_envelope_carries_the_same_text() {
    let dir = project("json");
    let root = &dir.path;
    let plain = run_in(root, &["node", "README.md", "-p", "."]);
    let run = run_in(root, &["node", "README.md", "-p", ".", "--json"]);
    assert!(run.ok, "{}", run.stderr);
    let envelope: Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(envelope["command"], "node");
    assert_eq!(envelope["query"], "README.md");
    assert_eq!(envelope["isError"], false);
    assert_eq!(
        format!("{}\n", envelope["output"].as_str().unwrap()),
        plain.stdout
    );
}

#[test]
fn basename_of_a_nested_document_asks_for_the_full_path() {
    let dir = project("basename");
    let run = run_in(&dir.path, &["node", "ONLY.md", "-p", "."]);
    assert!(
        run.stdout.contains("Pass a project-relative path"),
        "{} {}",
        run.stdout,
        run.stderr
    );
    let strict = run_in(&dir.path, &["node", "ONLY.md", "-p", ".", "--strict"]);
    assert!(!strict.ok, "{}", strict.stdout);
}

#[test]
fn several_targets_without_a_file_pin_must_be_symbols() {
    let dir = project("multi");
    for targets in [["README.md", "ONLY.md"], ["a", "README.md:1-3"]] {
        let run = run_in(&dir.path, &["node", targets[0], targets[1], "-p", "."]);
        assert!(!run.ok, "{targets:?}: {}", run.stdout);
        assert!(run.stderr.contains("looks like a file"), "{}", run.stderr);
    }
    // The forgotten-`-p` guardrail holds, with or without a file pin. A
    // Markdown pin relaxes it for headings only when `-p` is given, and never
    // for `.`/`..`.
    for argv in [
        vec!["node", "a", "."],
        vec!["node", "a", ".", "-f", "docs/X.md"],
        vec!["node", "a", ".", "-f", "docs/X.md", "-p", "."],
        vec!["node", "a", "..", "-f", "docs/X.md", "-p", "."],
        vec!["node", "api/auth", "4.10", "-f", "docs/X.md"],
    ] {
        let run = run_in(&dir.path, &argv);
        assert!(!run.ok, "{argv:?}: {}", run.stdout);
        assert!(run.stderr.contains("-p/--path"), "{}", run.stderr);
    }
}

#[test]
fn help_and_errors_name_markdown() {
    let dir = project("help");
    let help = run_in(&dir.path, &["node", "--help"]);
    assert!(help.stdout.contains("Markdown"), "{}", help.stdout);
    let run = run_in(&dir.path, &["node", "a", "--symbols-only", "-p", "."]);
    assert!(!run.ok);
    assert!(
        run.stderr.contains("is not an indexed or Markdown file"),
        "{}",
        run.stderr
    );
}
