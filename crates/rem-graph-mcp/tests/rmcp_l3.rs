//! Property / adversarial tests for the rmcp `RemGraphHandler`.
//!
//! Proofs for the risk areas:
//! (a) capabilities serialize to EXACTLY `{"tools":{}}`;
//! (b) the NEGOTIATED initialize protocolVersion is `2024-11-05`;
//! (c) an unknown tool → `error.code == -32602`;
//! (d) a handler whose engine call PANICS returns an `isError` result AND the
//!     runtime/process survives (Q5-unwind);
//! (e) dynamic tools/list: indexed default → full surface; no indexed default →
//!     the projectPath-required variant.
// rmcp is the sole MCP transport; this test exercises it unconditionally.

#[path = "support/parity.rs"]
mod parity;

use rem_graph_mcp::rmcp_handler::RemGraphHandler;
use rmcp::ServiceExt;
use rmcp::handler::server::ServerHandler;
use rmcp::model::{CallToolRequestParams, PaginatedRequestParams, ProtocolVersion};
use serde_json::json;

use parity::{TestProject, golden_client, setup_mini_project, workspace_root};

async fn connect(
    handler: RemGraphHandler,
) -> (
    rmcp::service::RunningService<rmcp::RoleClient, rmcp::model::ClientConfig>,
    tokio::task::JoinHandle<()>,
) {
    connect_with_protocol(handler, ProtocolVersion::V_2024_11_05).await
}

async fn connect_with_protocol(
    handler: RemGraphHandler,
    protocol_version: ProtocolVersion,
) -> (
    rmcp::service::RunningService<rmcp::RoleClient, rmcp::model::ClientConfig>,
    tokio::task::JoinHandle<()>,
) {
    let (client_io, server_io) = tokio::io::duplex(1024 * 1024);
    let server_task = tokio::spawn(async move {
        if let Ok(running) = handler.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    let client = golden_client()
        .with_protocol_version(protocol_version)
        .serve(client_io)
        .await
        .expect("rmcp client handshake");
    (client, server_task)
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime")
}

fn call(
    name: &str,
    arguments: Option<serde_json::Map<String, serde_json::Value>>,
) -> CallToolRequestParams {
    let params = CallToolRequestParams::new(name.to_string());
    match arguments {
        Some(map) => params.with_arguments(map),
        None => params,
    }
}

fn paginated() -> Option<PaginatedRequestParams> {
    Some(PaginatedRequestParams::default())
}

/// (a) capabilities from `get_info()` serialize to EXACTLY `{"tools":{}}`.
#[test]
fn get_info_capabilities_serialize_to_exactly_tools_empty() {
    let handler = RemGraphHandler::new(None);
    let info = handler.get_info();
    let value = serde_json::to_value(&info).expect("serialize server info");
    assert_eq!(
        value["capabilities"],
        json!({ "tools": {} }),
        "capabilities must be exactly {{\"tools\":{{}}}}, got {}",
        value["capabilities"]
    );
}

/// (b) the NEGOTIATED initialize protocolVersion (from the real handshake, not
/// just get_info) is `2024-11-05`.
#[test]
fn negotiated_protocol_version_is_2024_11_05() {
    rt().block_on(async {
        let project = setup_mini_project();
        let handler = RemGraphHandler::new(Some(project.path().to_path_buf()));
        let (client, task) = connect(handler).await;
        let info = client.peer_info().expect("negotiated server info");
        let value = serde_json::to_value(&*info).expect("serialize");
        assert_eq!(
            value["protocolVersion"],
            json!("2024-11-05"),
            "negotiated protocolVersion must be 2024-11-05, got {}",
            value["protocolVersion"]
        );
        let _ = client.cancel().await;
        let _ = task.await;
    });
}

/// `initialize` echoes every known revision that has the handshake. 2026-07-28
/// has none (rmcp 3.5: it is served statelessly per request, see
/// `rmcp_http.rs`), so an `initialize` asking for it gets the 2024-11-05
/// fallback.
#[test]
fn initialize_echoes_each_handshake_revision_and_falls_back_for_2026() {
    rt().block_on(async {
        for (requested, expected) in [
            (ProtocolVersion::V_2024_11_05, "2024-11-05"),
            (ProtocolVersion::V_2025_03_26, "2025-03-26"),
            (ProtocolVersion::V_2025_06_18, "2025-06-18"),
            (ProtocolVersion::V_2025_11_25, "2025-11-25"),
            (ProtocolVersion::V_2026_07_28, "2024-11-05"),
        ] {
            let project = setup_mini_project();
            let handler = RemGraphHandler::new(Some(project.path().to_path_buf()));
            let (client, task) = connect_with_protocol(handler, requested).await;
            let info = client.peer_info().expect("negotiated server info");
            let value = serde_json::to_value(&*info).expect("serialize");
            assert_eq!(
                value["protocolVersion"],
                json!(expected),
                "negotiated protocolVersion must echo {expected}, got {}",
                value["protocolVersion"]
            );
            let _ = client.cancel().await;
            let _ = task.await;
        }
    });
}

/// The structural goldens never compare top-level `resultType`, so explicitly
/// lock its omission before 2026 for both tool result shapes. Its 2026
/// presence needs stateless 2026-07-28 requests, which `rmcp_http.rs` sends.
#[test]
fn pre_2026_tool_results_omit_result_type() {
    rt().block_on(async {
        for (requested, expected) in [
            (ProtocolVersion::V_2024_11_05, None),
            (ProtocolVersion::V_2025_03_26, None),
            (ProtocolVersion::V_2025_06_18, None),
            (ProtocolVersion::V_2025_11_25, None),
        ] {
            let project = setup_mini_project();
            let handler = RemGraphHandler::new(Some(project.path().to_path_buf()));
            let (client, task) = connect_with_protocol(handler, requested.clone()).await;

            let listed = client.list_tools(paginated()).await.expect("list_tools");
            let listed = serde_json::to_value(&listed).expect("serialize tools/list result");
            assert_result_type(&listed, expected, &requested, "tools/list");

            let called = client
                .call_tool(call(
                    "rem_graph_search",
                    json!({ "query": "add" }).as_object().cloned(),
                ))
                .await
                .expect("tools/call");
            let called = serde_json::to_value(&called).expect("serialize tools/call result");
            assert_result_type(&called, expected, &requested, "tools/call");

            let _ = client.cancel().await;
            let _ = task.await;
        }
    });
}

fn assert_result_type(
    result: &serde_json::Value,
    expected: Option<&str>,
    protocol_version: &ProtocolVersion,
    method: &str,
) {
    match expected {
        Some(expected) => assert_eq!(
            result.get("resultType"),
            Some(&json!(expected)),
            "{method} at {protocol_version} must carry resultType={expected}: {result}"
        ),
        None => assert!(
            result.get("resultType").is_none(),
            "{method} at {protocol_version} must omit resultType entirely: {result}"
        ),
    }
}

/// (c) an unknown tool → JSON-RPC `-32602` (invalid_params), NOT the built-in
/// `-32601` method-not-found.
#[test]
fn unknown_tool_returns_minus_32602() {
    rt().block_on(async {
        let project = setup_mini_project();
        let handler = RemGraphHandler::new(Some(project.path().to_path_buf()));
        let (client, task) = connect(handler).await;
        let err = client
            .call_tool(call("nonexistent_tool", None))
            .await
            .expect_err("unknown tool must be an error");
        let code = match &err {
            rmcp::ServiceError::McpError(data) => i64::from(data.code.0),
            other => panic!("expected McpError, got {other:?}"),
        };
        assert_eq!(code, -32602, "unknown tool must map to -32602");
        let _ = client.cancel().await;
        let _ = task.await;
    });
}

/// (d) Q5-unwind: a tool whose engine work PANICS returns an `isError` result
/// (or an error) AND the runtime survives to serve the next call.
#[test]
fn panicking_tool_returns_error_and_runtime_survives() {
    rt().block_on(async {
        let project = setup_mini_project();
        let handler = RemGraphHandler::new(Some(project.path().to_path_buf()));
        let (client, task) = connect(handler).await;

        // `__panic__` is a test-only tool name the handler treats as "known" and
        // panics inside its spawn_blocking closure; the handler must map the
        // JoinError to an isError result instead of aborting the process.
        let result = client.call_tool(call("__panic__", None)).await;
        match result {
            Ok(tool_result) => assert_eq!(
                tool_result.is_error,
                Some(true),
                "a panicking tool must return an isError result"
            ),
            Err(rmcp::ServiceError::McpError(_)) => {}
            Err(other) => panic!("unexpected transport error: {other:?}"),
        }

        // The runtime survived: a NORMAL call still works after the panic.
        let ok = client
            .call_tool(call(
                "rem_graph_search",
                json!({ "query": "add" }).as_object().cloned(),
            ))
            .await
            .expect("post-panic call must succeed (runtime alive)");
        assert_ne!(ok.is_error, Some(true), "post-panic search must not error");
        let _ = client.cancel().await;
        let _ = task.await;
    });
}

/// (e1) dynamic tools/list: an INDEXED default project → the full 5-tool default
/// surface with projectPath OPTIONAL.
#[test]
fn tools_list_indexed_default_serves_optional_project_path() {
    rt().block_on(async {
        let project = setup_mini_project();
        let handler = RemGraphHandler::new(Some(project.path().to_path_buf()));
        let (client, task) = connect(handler).await;
        let listed = client.list_tools(paginated()).await.expect("list_tools");
        let value = serde_json::to_value(&listed).expect("serialize");
        let tools = value["tools"].as_array().expect("tools array");
        assert_eq!(
            tools.len(),
            5,
            "indexed default with 0 flows → 5-tool default surface"
        );
        assert!(
            !tools.iter().any(|t| t["name"] == "rem_graph_flow"),
            "0-flow project must omit rem_graph_flow from tools/list"
        );
        let info = client.peer_info().expect("server info");
        let instructions = info.instructions.as_deref().unwrap_or("");
        assert!(
            !instructions.contains("rem_graph_flow"),
            "0-flow project must omit rem_graph_flow from initialize instructions"
        );
        // Direct tools/call rem_graph_flow still works (never -32602).
        let flow_call = client
            .call_tool(call("rem_graph_flow", None))
            .await
            .expect("direct rem_graph_flow call must succeed even when unlisted");
        assert_ne!(flow_call.is_error, Some(true));
        for tool in tools {
            let has_pp = tool["inputSchema"]["required"]
                .as_array()
                .map(|r| r.iter().any(|v| v == "projectPath"))
                .unwrap_or(false);
            assert!(
                !has_pp,
                "indexed default keeps projectPath OPTIONAL for {}",
                tool["name"]
            );
        }
        let _ = client.cancel().await;
        let _ = task.await;
    });
}

/// (e2) dynamic tools/list: NO indexed default → the same 5 tools with
/// projectPath REQUIRED in each schema.
#[test]
fn tools_list_no_indexed_default_marks_project_path_required() {
    rt().block_on(async {
        let base = std::env::temp_dir().join(format!(
            "cg-mcp-l3-noidx-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        let guard = TestProject::from_path(base.clone());
        let handler = RemGraphHandler::new(Some(base));
        let (client, task) = connect(handler).await;
        let listed = client.list_tools(paginated()).await.expect("list_tools");
        let value = serde_json::to_value(&listed).expect("serialize");
        let tools = value["tools"].as_array().expect("tools array");
        assert_eq!(tools.len(), 5, "unindexed default lists 5 tools (no flow)");
        for tool in tools {
            let required = tool["inputSchema"]["required"]
                .as_array()
                .unwrap_or_else(|| panic!("tool {} has required array", tool["name"]));
            assert!(
                required.iter().any(|v| v == "projectPath"),
                "tool {} must mark projectPath required when unindexed",
                tool["name"]
            );
        }
        let _ = client.cancel().await;
        let _ = task.await;
        drop(guard);
    });
}

/// (e3) dynamic tools/list + initialize: an indexed default project that
/// declares at least one valid flow exposes `rem_graph_flow` (6 tools) and
/// advertises it in `initialize.instructions` with McpServer parity.
#[test]
fn tools_list_and_initialize_expose_flow_when_project_declares_one() {
    rt().block_on(async {
        let project = setup_mini_project();
        let flows_dir = project.path().join(".rem-graph/flows");
        std::fs::create_dir_all(&flows_dir).unwrap();
        std::fs::write(
            flows_dir.join("greet.json"),
            r#"{"id":"greet","title":"Greet","description":"Greet user.","steps":[{"role":"entry","symbol":"add"}]}"#,
        )
        .unwrap();

        let handler = RemGraphHandler::new(Some(project.path().to_path_buf()));
        let (client, task) = connect(handler).await;
        let info = client.peer_info().expect("server info");
        let instructions = info.instructions.as_deref().unwrap_or("").to_string();
        assert!(
            instructions.contains("rem_graph_flow"),
            "project with flows must advertise rem_graph_flow in initialize.instructions"
        );

        let listed = client.list_tools(paginated()).await.expect("list_tools");
        let value = serde_json::to_value(&listed).expect("serialize");
        let tools = value["tools"].as_array().expect("tools array");
        assert_eq!(tools.len(), 6, "project with declared flows → 6 tools");
        assert_eq!(tools[5]["name"], "rem_graph_flow");

        // Verify parity with handwritten McpServer on the same project.
        let mut server = rem_graph_mcp::McpServer::new(Some(project.path().to_path_buf()));
        let init_frame = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2024-11-05", "capabilities": {} }
        }))
        .unwrap();
        let list_frame = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {}
        }))
        .unwrap();
        let mut out = Vec::new();
        server
            .run_until_adoption(
                std::io::Cursor::new(format!("{init_frame}\n{list_frame}\n").into_bytes()),
                &mut out,
            )
            .expect("server run");
        let lines: Vec<serde_json::Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(
            lines[0]["result"]["instructions"].as_str().unwrap(),
            instructions,
            "McpServer and RemGraphHandler must render identical initialize instructions"
        );
        let server_names: Vec<&str> = lines[1]["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        let rmcp_names: Vec<&str> = tools
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(server_names, rmcp_names, "McpServer ≡ RemGraphHandler tools/list");

        let _ = client.cancel().await;
        let _ = task.await;
    });
}

/// (e4) unpublished bare db (#1895) with a flow file stays fail-closed on both
/// `initialize.instructions` and `tools/list` (`projectPath` required, 5 tools,
/// no `rem_graph_flow`), matching `McpServer` and `tools/call`.
#[test]
fn unpublished_db_with_flows_fails_closed_on_both_transports() {
    rt().block_on(async {
        let base = std::env::temp_dir().join(format!(
            "cg-mcp-l3-unpub-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(base.join(".rem-graph/flows")).unwrap();
        std::fs::write(base.join(".rem-graph/rem-graph.db"), b"").unwrap();
        std::fs::write(
            base.join(".rem-graph/flows/greet.json"),
            r#"{"id":"greet","title":"Greet","description":"Greet user.","steps":[{"role":"entry","symbol":"add"}]}"#,
        )
        .unwrap();
        let guard = TestProject::from_path(base.clone());

        let handler = RemGraphHandler::new(Some(base.clone()));
        let (client, task) = connect(handler).await;
        let info = client.peer_info().expect("server info");
        let instructions = info.instructions.as_deref().unwrap_or("");
        assert!(
            !instructions.contains("rem_graph_flow"),
            "unpublished db must not advertise rem_graph_flow in initialize.instructions"
        );
        let listed = client.list_tools(paginated()).await.expect("list_tools");
        let value = serde_json::to_value(&listed).expect("serialize");
        let tools = value["tools"].as_array().expect("tools array");
        assert_eq!(tools.len(), 5);
        assert!(!tools.iter().any(|t| t["name"] == "rem_graph_flow"));
        for tool in tools {
            let required = tool["inputSchema"]["required"].as_array().unwrap();
            assert!(required.iter().any(|v| v == "projectPath"));
        }

        // Parity with handwritten McpServer.
        let mut server = rem_graph_mcp::McpServer::new(Some(base));
        let frames = format!(
            "{}\n{}\n",
            serde_json::to_string(&json!({
                "jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": { "protocolVersion": "2024-11-05", "capabilities": {} }
            }))
            .unwrap(),
            serde_json::to_string(&json!({
                "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}
            }))
            .unwrap(),
        );
        let mut out = Vec::new();
        server
            .run_until_adoption(std::io::Cursor::new(frames.into_bytes()), &mut out)
            .expect("server run");
        let lines: Vec<serde_json::Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(
            lines[0]["result"]["instructions"].as_str().unwrap(),
            instructions
        );
        let server_tools = lines[1]["result"]["tools"].as_array().unwrap();
        assert_eq!(server_tools.len(), 5);
        assert!(!server_tools.iter().any(|t| t["name"] == "rem_graph_flow"));

        let _ = client.cancel().await;
        let _ = task.await;
        drop(guard);
    });
}

#[test]
fn workspace_root_exists() {
    assert!(workspace_root().join("reference/golden/mcp").is_dir());
}

/// Serializes the two tests that mutate the process-global
/// `REM_GRAPH_MCP_TOOL_TIMEOUT_SECS`, so a value set by one never bleeds into
/// the other under nextest's in-process parallelism.
static TIMEOUT_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// (f) Per-request timeout: a tool whose engine work SLEEPS past the configured
/// timeout returns an `isError` "timed out" result QUICKLY (not hanging), AND
/// the runtime survives to serve the next call. RED before the fix: the slow
/// call has no wall-clock bound and hangs. GREEN: bounded by ~the timeout.
#[test]
fn slow_tool_times_out_and_runtime_survives() {
    let _env = TIMEOUT_ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    rt().block_on(async {
        // Given: a 1s per-call timeout and a __sleep__ tool that sleeps 10s.
        unsafe {
            std::env::set_var("REM_GRAPH_MCP_TOOL_TIMEOUT_SECS", "1");
        }
        let project = setup_mini_project();
        let handler = RemGraphHandler::new(Some(project.path().to_path_buf()));
        let (client, task) = connect(handler).await;

        // When: the slow tool is called, bounded by the overall test await.
        let started = std::time::Instant::now();
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(6),
            client.call_tool(call(
                "__sleep__",
                json!({ "seconds": 10 }).as_object().cloned(),
            )),
        )
        .await
        .expect("slow call must return within the client bound, not hang");
        let elapsed = started.elapsed();

        // Then: it returned an isError "timed out" result well under the sleep.
        let tool_result = result.expect("timed-out call returns a result, not a transport error");
        assert_eq!(
            tool_result.is_error,
            Some(true),
            "a timed-out tool must return an isError result"
        );
        let text: String = tool_result
            .content
            .iter()
            .filter_map(|c| c.as_text().map(|t| t.text.clone()))
            .collect();
        assert!(
            text.contains("timed out"),
            "timeout result must say 'timed out', got: {text}"
        );
        assert!(
            elapsed < std::time::Duration::from_secs(3),
            "timeout must fire near the 1s bound, took {elapsed:?}"
        );

        // Then: the runtime survived — a normal call still works.
        let ok = client
            .call_tool(call(
                "rem_graph_search",
                json!({ "query": "add" }).as_object().cloned(),
            ))
            .await
            .expect("post-timeout call must succeed (runtime alive)");
        assert_ne!(
            ok.is_error,
            Some(true),
            "post-timeout search must not error: {:?}",
            ok.content
        );

        let _ = client.cancel().await;
        let _ = task.await;
        unsafe {
            std::env::remove_var("REM_GRAPH_MCP_TOOL_TIMEOUT_SECS");
        }
    });
}

/// (g) Regression: a NORMAL fast tool call still returns its real result
/// (isError=false) with a low timeout configured — the timeout never interferes
/// with sub-second work.
#[test]
fn fast_tool_call_unaffected_by_timeout() {
    let _env = TIMEOUT_ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    rt().block_on(async {
        // Given: a 5s timeout — generous for a mini-project search.
        unsafe {
            std::env::set_var("REM_GRAPH_MCP_TOOL_TIMEOUT_SECS", "5");
        }
        let project = setup_mini_project();
        let handler = RemGraphHandler::new(Some(project.path().to_path_buf()));
        let (client, task) = connect(handler).await;

        // When: a normal fast search runs.
        let ok = client
            .call_tool(call(
                "rem_graph_search",
                json!({ "query": "add" }).as_object().cloned(),
            ))
            .await
            .expect("fast call succeeds");

        // Then: it returns its real (non-error) result.
        assert_ne!(
            ok.is_error,
            Some(true),
            "fast call must not be flagged isError by the timeout"
        );

        let _ = client.cancel().await;
        let _ = task.await;
        unsafe {
            std::env::remove_var("REM_GRAPH_MCP_TOOL_TIMEOUT_SECS");
        }
    });
}
