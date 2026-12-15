//! Parity: the 16 golden MCP fixtures through the rmcp stdio handler.
//!
//! For EACH `reference/golden/mcp/*.json` fixture, drive the request through the
//! rmcp stdio handler and assert structural parity against the GOLDEN response
//! itself — `assert_parity(fixture, golden_response, run_rmcp_stdio(req))`. The
//! golden JSON is the baseline; both suites read the SAME golden files.

#[path = "support/explore_env.rs"]
mod explore_env;
#[path = "support/parity.rs"]
mod parity;

use explore_env::{ExploreModeEnvGuard, lock_env};
use parity::{GOLDEN_FIXTURES, assert_parity, load_golden, run_rmcp_stdio, setup_mini_project};

#[test]
fn all_16_golden_fixtures_reach_parity_over_rmcp_stdio() {
    let _env = lock_env();
    let project = setup_mini_project();
    for fixture in GOLDEN_FIXTURES {
        let (mut req, golden_resp) = load_golden(fixture);
        if fixture == "rem_graph_explore"
            && let Some(args) = req
                .get_mut("params")
                .and_then(|p| p.get_mut("arguments"))
                .and_then(serde_json::Value::as_object_mut)
        {
            args.insert("mode".to_string(), serde_json::json!("full"));
        }
        let new = run_rmcp_stdio(project.path(), req);
        assert_parity(fixture, &golden_resp, &new, fixture);
    }
}

#[test]
fn explore_default_skeleton_is_byte_identical_across_transports() {
    let _env = ExploreModeEnvGuard::unset();
    let project = setup_mini_project();
    let (mut req, _) = load_golden("rem_graph_explore");
    parity::rewrite_project(project.path(), &mut req);

    // 1. Handwritten McpServer
    let frame = serde_json::to_string(&req).unwrap();
    let mut out = Vec::new();
    let mut server = rem_graph_mcp::McpServer::new(Some(project.path().to_path_buf()));
    server
        .run_until_adoption(
            std::io::Cursor::new(format!("{frame}\n").into_bytes()),
            &mut out,
        )
        .expect("McpServer run");
    let server_resp: serde_json::Value =
        serde_json::from_str(String::from_utf8(out).unwrap().lines().next().unwrap()).unwrap();
    let server_text = server_resp["result"]["content"][0]["text"]
        .as_str()
        .expect("McpServer text");

    // 2. rmcp RemGraphHandler
    let rmcp_resp = run_rmcp_stdio(project.path(), req);
    let rmcp_text = rmcp_resp["result"]["content"][0]["text"]
        .as_str()
        .expect("RemGraphHandler text");

    assert_eq!(
        server_text, rmcp_text,
        "default explore skeleton must be byte-identical between McpServer and RemGraphHandler"
    );
    assert!(
        rmcp_text.len() <= 6_000,
        "default explore skeleton exceeded 6000 bytes: {}",
        rmcp_text.len()
    );
    assert!(
        !rmcp_text.contains("### Source Code"),
        "default skeleton must omit Source Code:\n{rmcp_text}"
    );
    for required in [
        "### Blast radius",
        "### Relationships",
        "### Relevant Files & Symbols",
        "Skeleton view (source omitted)",
        "rem_graph_node(symbols: [",
    ] {
        assert!(
            rmcp_text.contains(required),
            "default skeleton missing {required:?}:\n{rmcp_text}"
        );
    }
}

#[test]
fn explore_dir_fast_path_is_byte_identical_across_transports() {
    let _env = ExploreModeEnvGuard::unset();
    let project = setup_mini_project();
    let req = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 99,
        "method": "tools/call",
        "params": {
            "name": "rem_graph_explore",
            "arguments": {
                "query": "src/",
                "project": project.path().to_string_lossy()
            }
        }
    });

    // 1. Handwritten McpServer
    let frame = serde_json::to_string(&req).unwrap();
    let mut out = Vec::new();
    let mut server = rem_graph_mcp::McpServer::new(Some(project.path().to_path_buf()));
    server
        .run_until_adoption(
            std::io::Cursor::new(format!("{frame}\n").into_bytes()),
            &mut out,
        )
        .expect("McpServer run");
    let server_resp: serde_json::Value =
        serde_json::from_str(String::from_utf8(out).unwrap().lines().next().unwrap()).unwrap();
    let server_text = server_resp["result"]["content"][0]["text"]
        .as_str()
        .expect("McpServer text");

    // 2. rmcp RemGraphHandler
    let rmcp_resp = run_rmcp_stdio(project.path(), req);
    let rmcp_text = rmcp_resp["result"]["content"][0]["text"]
        .as_str()
        .expect("RemGraphHandler text");

    assert_eq!(
        server_text, rmcp_text,
        "directory explore fast-path must be byte-identical between McpServer and RemGraphHandler"
    );
    assert!(
        rmcp_text.contains("under `src/`") && rmcp_text.contains("Skeleton view"),
        "unexpected directory explore output:\n{rmcp_text}"
    );
}
