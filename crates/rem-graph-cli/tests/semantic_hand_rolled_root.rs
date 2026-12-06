//! The hand-written MCP loop (`McpServer::run_until_adoption`) seeds explore
//! from semantic search only for the project it was started for, as the rmcp
//! servers do (`semantic_explore.rs`).

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use serde_json::{Value, json};

#[path = "support/semantic_project.rs"]
mod semantic_project;
#[path = "support/synthetic_model.rs"]
mod synthetic_model;
use semantic_project::{QUESTION, write_project};

#[test]
fn the_hand_written_loop_seeds_only_the_project_it_serves() {
    let base: PathBuf = std::env::temp_dir().join(format!(
        "rem-graph-hand-rolled-root-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let model = base.join("model");
    synthetic_model::write_model(&model);
    let (root, other) = (base.join("p"), base.join("q"));
    for project in [&root, &other] {
        write_project(project);
        let status = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
            .args(["init"])
            .arg(project)
            .env("REM_GRAPH_NO_DAEMON", "1")
            .env("REM_GRAPH_NO_WATCH", "1")
            .env("REM_GRAPH_MODEL_PATH", &model)
            .env_remove("REM_GRAPH_SEMANTIC")
            .status()
            .unwrap();
        assert!(status.success());
    }
    // SAFETY: the only test in this binary, and nothing else is running.
    unsafe {
        std::env::set_var("REM_GRAPH_MODEL_PATH", &model);
        std::env::set_var("REM_GRAPH_NO_DAEMON", "1");
        std::env::set_var("REM_GRAPH_NO_WATCH", "1");
        std::env::remove_var("REM_GRAPH_SEMANTIC");
    }

    let call = |id: u64, project: Option<&PathBuf>| {
        let mut arguments = json!({"query": QUESTION});
        if let Some(project) = project {
            arguments["projectPath"] = json!(project);
        }
        json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
               "params": {"name": "rem_graph_explore", "arguments": arguments}})
    };
    let frames = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
               "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                          "clientInfo": {"name": "t", "version": "0"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        call(2, None),
        call(3, Some(&other)),
    ];
    let input: String = frames.iter().map(|f| format!("{f}\n")).collect();
    let mut out = Vec::<u8>::new();
    rem_graph_mcp::McpServer::new(Some(root.clone()))
        .run_until_adoption(std::io::Cursor::new(input.into_bytes()), &mut out)
        .unwrap();
    let answers: std::collections::HashMap<u64, String> = String::from_utf8(out)
        .unwrap()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter_map(|v| {
            Some((
                v["id"].as_u64()?,
                v["result"]["content"][0]["text"].as_str()?.to_string(),
            ))
        })
        .collect();

    assert!(answers[&2].contains("#### src/cache.ts"), "{}", answers[&2]);
    assert!(
        !answers[&3].contains("#### src/cache.ts"),
        "another projectPath answers from the graph path:\n{}",
        answers[&3]
    );
    assert!(root.join(".rem-graph/routing.jsonl").exists());
    assert!(!other.join(".rem-graph/routing.jsonl").exists());
    let _ = fs::remove_dir_all(&base);
}
