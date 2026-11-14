//! One explore call locates a natural-language question with semantic search
//! and traces it through the graph (design R-AUTO): no second tool call, no
//! agent orchestration. Semantic seeds apply only to the project a server was
//! started for; another `projectPath` gets the graph-only answer.
//!
//! The model is the synthetic one (every token embeds alike), so the semantic
//! channel cannot tell chunks apart and BM25 does the locating. That is enough
//! to prove the wiring; ranking quality is the parity tests' and G0's job.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

#[path = "support/synthetic_model.rs"]
mod synthetic_model;

struct TestDir(PathBuf);

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn test_dir() -> TestDir {
    let dir = TestDir(std::env::temp_dir().join(format!(
        "semgraph-semantic-explore-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )));
    synthetic_model::write_model(&dir.0.join("model"));
    dir
}

/// A cache-pruning function whose name shares no word with the question, its
/// caller, and two unrelated files.
fn write_project(root: &Path) {
    let files = [
        (
            "src/cache.ts",
            "export function pruneLru(list: Item[], now: number) {\n  // keep what has not expired yet\n  return list.filter((e) => e.deadline > now);\n}\n",
        ),
        (
            "src/tick.ts",
            "import { pruneLru } from './cache';\nexport function tick(items: Item[]) {\n  return pruneLru(items, Date.now());\n}\n",
        ),
        (
            "src/user.ts",
            "export function loadUser(id: string) {\n  return db.find(id);\n}\n",
        ),
        (
            "src/router.ts",
            "export function route(path: string) {\n  return handlers[path];\n}\n",
        ),
    ];
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

fn cli(dir: &TestDir, args: &[&str], semantic: bool) -> String {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_semgraph"));
    cmd.args(args)
        .env("SEMGRAPH_NO_DAEMON", "1")
        .env("SEMGRAPH_NO_WATCH", "1")
        .env("SEMGRAPH_MODEL_PATH", dir.0.join("model"))
        .env_remove("SEMGRAPH_SEMANTIC");
    if !semantic {
        cmd.env("SEMGRAPH_SEMANTIC", "0");
    }
    let output = cmd.output().expect("run semgraph binary");
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).expect("utf8 stdout")
}

const QUESTION: &str = "drop entries past their deadline";

fn routing_log(root: &Path) -> Vec<Value> {
    fs::read_to_string(root.join(".semgraph/routing.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn one_explore_call_locates_a_question_and_traces_its_callers() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);

    let on = cli(&dir, &["explore", QUESTION, "-p", root_str], true);
    let first_file = on.lines().find(|l| l.starts_with("#### ")).unwrap_or("");
    assert!(
        first_file.starts_with("#### src/cache.ts"),
        "the located file leads:\n{on}"
    );
    assert!(
        on.contains("#### src/tick.ts"),
        "its caller is traced in the same call:\n{on}"
    );

    let off = cli(&dir, &["explore", QUESTION, "-p", root_str], false);
    assert!(
        !off.contains("#### src/cache.ts"),
        "the graph-only path cannot locate it, or this test proves nothing:\n{off}"
    );

    let log = routing_log(&root);
    assert_eq!(log.len(), 1, "{log:?}");
    assert_eq!(log[0]["route"], "nl");
    assert_eq!(log[0]["query"], QUESTION);
    assert!(log[0]["seeds"].as_u64().unwrap() >= 1);
}

#[test]
fn a_name_bag_keeps_the_graph_path_and_is_logged_as_such() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);
    let on = cli(
        &dir,
        &["explore", "pruneLru loadUser", "-p", root_str],
        true,
    );
    let off = cli(
        &dir,
        &["explore", "pruneLru loadUser", "-p", root_str],
        false,
    );
    assert_eq!(on, off);
    let log = routing_log(&root);
    assert_eq!(log[0]["route"], "symbol");
    assert_eq!(log[0]["nameRatio"], 1.0);
    assert_eq!(log[0]["seeds"], 0);
}

/// Serve `root` over stdio, ask the question of it and of `other` by
/// `projectPath`, and return both answers.
fn serve_and_ask(dir: &TestDir, root: &Path, other: &Path) -> (String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_semgraph"))
        .args(["serve", "--mcp", "--path"])
        .arg(root)
        .env("SEMGRAPH_NO_DAEMON", "1")
        .env("SEMGRAPH_NO_WATCH", "1")
        .env("SEMGRAPH_MODEL_PATH", dir.0.join("model"))
        .env_remove("SEMGRAPH_SEMANTIC")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn serve --mcp");
    let call = |id: u64, args: Value| {
        json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
               "params": {"name": "semgraph_explore", "arguments": args}})
    };
    let frames = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
               "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                          "clientInfo": {"name": "t", "version": "0"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        call(2, json!({"query": QUESTION})),
        call(3, json!({"query": QUESTION, "projectPath": other})),
    ];
    let mut stdin = child.stdin.take().unwrap();
    for frame in frames {
        writeln!(stdin, "{frame}").unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    let mut answers = std::collections::HashMap::new();
    for line in String::from_utf8(output.stdout).unwrap().lines() {
        let v: Value = serde_json::from_str(line).unwrap();
        if let Some(text) = v["result"]["content"][0]["text"].as_str() {
            answers.insert(v["id"].as_u64().unwrap(), text.to_string());
        }
    }
    (
        answers.remove(&2).expect("root answer"),
        answers.remove(&3).expect("other answer"),
    )
}

#[test]
fn only_the_served_root_gets_semantic_seeds() {
    let dir = test_dir();
    let (root, other) = (dir.0.join("p"), dir.0.join("q"));
    write_project(&root);
    write_project(&other);
    cli(&dir, &["init", root.to_str().unwrap()], true);
    cli(&dir, &["init", other.to_str().unwrap()], true);

    let (root_answer, other_answer) = serve_and_ask(&dir, &root, &other);
    assert!(root_answer.contains("#### src/cache.ts"), "{root_answer}");
    let graph_only = cli(
        &dir,
        &["explore", QUESTION, "-p", other.to_str().unwrap()],
        false,
    );
    assert_eq!(
        other_answer.trim_end(),
        graph_only.trim_end(),
        "another projectPath answers as the graph-only path"
    );
    assert_eq!(routing_log(&root).len(), 1);
    assert!(
        routing_log(&other).is_empty(),
        "nothing routed for the other project"
    );
}
