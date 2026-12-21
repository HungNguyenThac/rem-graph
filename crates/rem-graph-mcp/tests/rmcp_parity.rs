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
fn instructions_route_by_intent_and_follow_the_session() {
    let _env = lock_env();
    let project = setup_mini_project();
    let key = "REM_GRAPH_MCP_TOOLS";
    let previous = std::env::var_os(key);
    let session = |tools: &str| {
        // SAFETY: all tests in this binary hold the same environment lock.
        unsafe { std::env::set_var(key, tools) };
        let init = run_rmcp_stdio(project.path(), load_golden("initialize").0);
        let list = run_rmcp_stdio(project.path(), load_golden("tools_list").0);
        (
            init["result"]["instructions"].clone(),
            list["result"]["tools"].clone(),
        )
    };
    let all = "search,node,callers,explore,semantic,flow";
    let full = session(all);
    let reduced = session("search");
    let locators = session("search,semantic,explore,callers,callees");
    let again = session(all);
    // SAFETY: still holding the environment lock.
    unsafe {
        match previous {
            Some(value) => std::env::set_var(key, value),
            None => std::env::remove_var(key),
        }
    }
    assert_eq!(full, again);
    let guide = full.0.as_str().unwrap();
    for (example, intent, tool) in [
        ("Where is parseTide defined?", "Locate by name", "search"),
        (
            "Show the parseTide implementation",
            "Read a function body",
            "node",
        ),
        ("Who calls parseTide?", "Direct callers", "callers"),
        ("Map src/ocean", "Area structure", "explore"),
        ("Where are waves smoothed?", "Find by meaning", "semantic"),
        (
            "Outline the declared buoy deployment",
            "Declared business flow",
            "flow",
        ),
    ] {
        assert!(
            guide
                .lines()
                .any(|line| line.contains(intent) && line.contains(&format!("`rem_graph_{tool}`"))),
            "{example}"
        );
    }
    let text = reduced.0.as_str().unwrap();
    println!("{text}");
    assert!(text.contains("Locate by name") && text.contains("rem_graph_search"));
    assert!(text.contains("Use Read or `rg` for unsupported languages"));
    assert_eq!(reduced.1.as_array().unwrap().len(), 1);
    assert_eq!(reduced.1[0]["name"], "rem_graph_search");
    for hidden in ["node", "callers", "explore", "semantic", "flow"] {
        assert!(!text.contains(&format!("rem_graph_{hidden}")));
    }
    assert!(!locators.1.to_string().contains("rem_graph_node"));
    assert!(again.1.to_string().contains("rem_graph_node(symbols:"));
}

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
