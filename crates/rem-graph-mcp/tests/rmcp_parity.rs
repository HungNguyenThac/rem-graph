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

struct ToolEnv {
    previous: Option<std::ffi::OsString>,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl ToolEnv {
    const KEY: &str = "REM_GRAPH_MCP_TOOLS";

    fn new() -> Self {
        let lock = lock_env();
        Self {
            previous: std::env::var_os(Self::KEY),
            _lock: lock,
        }
    }

    fn set(&self, tools: &str) {
        // SAFETY: all tests in this binary hold the same environment lock.
        unsafe { std::env::set_var(Self::KEY, tools) };
    }
}

impl Drop for ToolEnv {
    fn drop(&mut self) {
        // SAFETY: restore before releasing the lock, including on panic.
        unsafe {
            match &self.previous {
                Some(value) => std::env::set_var(Self::KEY, value),
                None => std::env::remove_var(Self::KEY),
            }
        }
    }
}

#[test]
#[cfg(unix)]
fn flow_permission_denied_is_not_an_empty_project() {
    use std::{fs, io::ErrorKind, os::unix::fs::PermissionsExt};
    let env = ToolEnv::new();
    env.set("flow");
    let project = setup_mini_project();
    let root = project.path();
    let index = root.join(".rem-graph");
    let parent = root.join("private");
    let dir = parent.join("flows");
    fs::create_dir_all(&dir).unwrap();
    fs::write(index.join("config.toml"), "[flows]\ndir='private/flows'\n").unwrap();
    let section = serde_json::from_value(serde_json::json!({"dir":"private/flows"})).unwrap();
    let original = parent.metadata().unwrap().permissions();
    fs::set_permissions(&parent, fs::Permissions::from_mode(0o0)).unwrap();
    let probe = dir.symlink_metadata();
    let loaded = rem_graph_core::flows::Flows::load_optional(Some(&section), root, &index);
    let response = run_rmcp_stdio(
        root,
        serde_json::json!({"jsonrpc":"2.0", "id":3,
        "method":"tools/call", "params":{"name":"rem_graph_flow", "arguments":{"id":"booking"}}}),
    );
    fs::set_permissions(parent, original).unwrap();
    let Err(error) = probe else {
        eprintln!("privileged process bypassed mode 000; permission fixture unavailable");
        return;
    };
    assert_eq!(error.kind(), ErrorKind::PermissionDenied);
    assert_eq!(
        loaded
            .unwrap_err()
            .downcast_ref::<std::io::Error>()
            .unwrap()
            .kind(),
        ErrorKind::PermissionDenied
    );
    assert_eq!(response["result"]["isError"], true, "{response}");
    assert!(
        !response
            .to_string()
            .contains("No business flows are declared")
    );
}

#[test]
fn flow_distinguishes_missing_declarations_from_read_failures() {
    use serde_json::json;
    use std::fs;

    let env = ToolEnv::new();
    env.set("flow,search");
    let project = setup_mini_project();
    let dir = project.path().join("declared");
    fs::write(
        project.path().join(".rem-graph/config.toml"),
        "[flows]\ndir = 'declared'\n",
    )
    .unwrap();
    let call = |args| {
        let request = json!({"jsonrpc":"2.0", "id":3, "method":"tools/call",
            "params":{"name":"rem_graph_flow", "arguments":args}});
        let response = run_rmcp_stdio(project.path(), request);
        response["result"].clone()
    };
    let text =
        |result: &serde_json::Value| result["content"][0]["text"].as_str().unwrap().to_owned();
    let missing = call(json!({}));
    assert_ne!(missing["isError"], true);
    assert_eq!(
        text(&missing),
        "No business flows are declared. Call `rem_graph_search` with the controller, service or step name you expect.\n\
         ⚠ [flows] dir declared does not exist"
    );
    assert!(!dir.exists());
    fs::create_dir(&dir).unwrap();
    assert_eq!(
        text(&call(json!({"id":"booking"}))),
        "No business flows are declared. Call `rem_graph_search` with the controller, service or step name you expect."
    );
    env.set("flow");
    assert!(text(&call(json!({"query":"booking"}))).ends_with("with `rg`."));
    fs::write(dir.join("broken.json"), "{").unwrap();
    let broken = text(&call(json!({})));
    assert!(
        broken.contains("could be loaded") && broken.contains("⚠ broken.json"),
        "{broken}"
    );
    let valid = json!({"id":"booking", "title":"Booking", "description":"Reserve room",
        "steps":[{"role":"logic", "symbol":"add", "file":"src/math.ts"}]});
    fs::write(dir.join("booking.json"), valid.to_string()).unwrap();
    let mixed = text(&call(json!({})));
    assert!(
        mixed.contains("`booking`") && mixed.contains("⚠ broken.json"),
        "{mixed}"
    );
    #[cfg(unix)]
    {
        let other = setup_mini_project();
        let outside = other.path().join("outside");
        fs::rename(&dir, &outside).unwrap();
        std::os::unix::fs::symlink(outside, dir).unwrap();
        let denied = call(json!({}));
        assert_eq!(denied["isError"], true, "{denied}");
        assert!(!text(&denied).contains("booking"));
    }
}

#[test]
fn flow_caps_only_ambiguous_queries_after_ranking() {
    use serde_json::json;

    let env = ToolEnv::new();
    env.set("flow");
    let project = setup_mini_project();
    let dir = project.path().join(".rem-graph/flows");
    std::fs::create_dir_all(&dir).unwrap();
    let call = |args| {
        let request = json!({"jsonrpc":"2.0", "id":3, "method":"tools/call",
            "params":{"name":"rem_graph_flow", "arguments":args}});
        let response = run_rmcp_stdio(project.path(), request);
        response["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let ids = |text: &str| {
        text.lines()
            .filter_map(|line| line.strip_prefix("- `"))
            .map(|line| line.split('`').next().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    for id in [
        "book-room",
        "desk-one",
        "desk-two",
        "desk-three",
        "desk-four",
    ] {
        let phrase = if id == "book-room" {
            "reserve room"
        } else {
            "desk"
        };
        let flow = json!({"id":id, "title":id.replace('-', " "), "description":"Booking",
            "phrases":[phrase], "steps":[{"role":"logic", "symbol":"add", "file":"src/math.ts"}]});
        std::fs::write(dir.join(format!("{id}.json")), flow.to_string()).unwrap();
        let expected = match id {
            "desk-two" => vec!["desk-one", "desk-two"],
            "desk-three" => vec!["desk-one", "desk-three", "desk-two"],
            "desk-four" => vec!["desk-four", "desk-one", "desk-three"],
            _ => continue,
        };
        let text = call(json!({"query":"desk"}));
        assert_eq!(ids(&text), expected, "{text}");
        assert!(!text.contains("## Flow:"));
        assert_eq!(text.contains("+1 more"), id == "desk-four");
        if id == "desk-four" {
            assert!(text.contains("(4/5)"));
        }
    }
    for args in [json!({}), json!({"detail":"outline"})] {
        assert_eq!(
            ids(&call(args)),
            [
                "book-room",
                "desk-four",
                "desk-one",
                "desk-three",
                "desk-two"
            ]
        );
    }
    for query in ["reserve room", "book room"] {
        let text = call(json!({"query":query}));
        assert!(text.starts_with("## Flow: book-room"), "{text}");
    }
    // Descriptions depend on all matches, not the three visible rows.
    for hits in 5..=12 {
        let id = format!("desk-z{hits}");
        let flow = json!({"id":id, "title":format!("desk z{hits}"), "description":"Booking",
            "phrases":["desk"], "steps":[{"role":"logic", "symbol":"add", "file":"src/math.ts"}]});
        std::fs::write(dir.join(format!("{id}.json")), flow.to_string()).unwrap();
        let text = call(json!({"query":"desk"}));
        assert_eq!(
            ids(&text),
            ["desk-four", "desk-one", "desk-three"],
            "{text}"
        );
        assert!(text.contains(&format!("({hits}/{})", hits + 1)), "{text}");
        assert!(
            text.contains(&format!("+{} more matching flows", hits - 3)),
            "{text}"
        );
        assert_eq!(
            text.matches(": Booking").count(),
            if hits <= 10 { 3 } else { 0 },
            "{text}"
        );
    }
}

#[test]
fn missing_symbols_only_suggest_search_when_listed() {
    let env = ToolEnv::new();
    let project = setup_mini_project();
    for tool in ["callers", "callees", "impact"] {
        for listed in [false, true] {
            env.set(&format!("{tool}{}", if listed { ",search" } else { "" }));
            let request = serde_json::json!({"jsonrpc":"2.0", "id":3, "method":"tools/call",
                "params":{"name":format!("rem_graph_{tool}"), "arguments":{"symbol":"missingTide"}}});
            let response = run_rmcp_stdio(project.path(), request);
            assert_eq!(response["result"]["isError"], true, "{response}");
            let text = response["result"]["content"][0]["text"].as_str().unwrap();
            assert!(text.contains("missingTide"), "{text}");
            assert_eq!(text.contains("rem_graph_search"), listed, "{text}");
        }
    }
}

#[test]
fn locator_results_only_suggest_listed_tools() {
    let env = ToolEnv::new();
    let project = setup_mini_project();
    for tools in [
        "search,explore,node",
        "search,explore",
        "search,explore,node",
    ] {
        env.set(tools);
        for (fixture, expected) in [
            ("rem_graph_search", "Counter (class)"),
            ("rem_graph_explore", "Skeleton view"),
        ] {
            let mut request = load_golden(fixture).0;
            if fixture == "rem_graph_explore" {
                request["params"]["arguments"]["mode"] = "skeleton".into();
            }
            let response = run_rmcp_stdio(project.path(), request);
            let text = response["result"]["content"][0]["text"].as_str().unwrap();
            assert!(text.contains(expected), "{text}");
            assert_eq!(
                text.contains("rem_graph_node"),
                tools.contains("node"),
                "{tools}: {text}"
            );
        }
    }
}

/// Checks the advertised routes. Only client traces can establish an agent's first choice.
#[test]
fn instructions_route_by_intent_and_follow_the_session() {
    let env = ToolEnv::new();
    let project = setup_mini_project();
    let session = |tools: &str| {
        env.set(tools);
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
    assert_eq!(full, again);
    let guide = full.0.as_str().unwrap();
    let tools = full.1.as_array().unwrap();
    assert_eq!(tools.len(), 6);
    let descriptions: usize = tools
        .iter()
        .map(|t| t["description"].as_str().unwrap().len())
        .sum();
    let schemas: usize = tools
        .iter()
        .map(|t| t["inputSchema"].to_string().len())
        .sum();
    eprintln!(
        "UTF-8 bytes: instructions={}, descriptions={descriptions}, schemas={schemas}",
        guide.len()
    );
    // UTF-8 bytes, excluding input schemas. The six-tool baseline was 3,824.
    assert!(
        guide.len() + descriptions <= 2_600,
        "{} + {descriptions}",
        guide.len()
    );
    // Keep the six-tool T6 schema budget independent of prose savings.
    assert!(schemas <= 3_394, "six input schemas: {schemas} bytes");
    // Strategy, not routing: when to call, reuse, check impact and stop.
    for rule in [
        "with these tools before shell",
        "Do required pre-reads",
        "make the ONE call for the missing fact and wait",
        "Known symbol: skip search",
        "Adding behavior: find what exists and extend it",
        "Changing a signature or shared code: check `rem_graph_callers` first",
        "Stop when answered",
        "A miss doesn't prove absence",
        "declared order, not runtime calls",
    ] {
        assert!(guide.contains(rule), "missing workflow rule: {rule}");
    }
    // Clients that read only `tools/list` need the same first steps.
    let description = |name: &str| {
        let tool = tools.iter().find(|t| t["name"] == name).unwrap();
        tool["description"].as_str().unwrap()
    };
    let flow = description("rem_graph_flow");
    assert!(flow.contains("query + outline alone first") && flow.contains("extend"));
    let explore = description("rem_graph_explore");
    assert!(explore.contains("directory") && explore.contains("full upfront"));
    assert!(description("rem_graph_node").contains("root-relative path"));
    for (example, intent, tool) in [
        ("Where is parseTide defined?", "Locate a name", "search"),
        ("Show the parseTide implementation", "Function body", "node"),
        ("Who calls parseTide?", "Direct callers", "callers"),
        ("Map src/ocean", "Area or path", "explore"),
        ("Where are waves smoothed?", "Behavior", "semantic"),
        (
            "Add a check to the buoy deployment",
            "Business process",
            "flow",
        ),
    ] {
        let name = format!("rem_graph_{tool}");
        let route = guide
            .lines()
            .find(|line| line.starts_with(&format!("- **{intent}")))
            .unwrap();
        assert!(route.contains(&format!("→ `{name}`")), "{example}: {route}");
        assert!(
            full.1.as_array().unwrap().iter().any(|t| t["name"] == name),
            "{example}: {name} not listed"
        );
    }
    let text = reduced.0.as_str().unwrap();
    assert!(!text.contains("[flow verified:]"));
    assert!(text.contains("Locate a name") && text.contains("rem_graph_search"));
    assert!(text.contains("Shell: literal text, unsupported files, stale or missing results"));
    assert_eq!(reduced.1.as_array().unwrap().len(), 1);
    assert_eq!(reduced.1[0]["name"], "rem_graph_search");
    for hidden in ["node", "callers", "explore", "semantic", "flow"] {
        assert!(!text.contains(&format!("rem_graph_{hidden}")));
    }
    assert!(!locators.1.to_string().contains("rem_graph_node"));
    assert!(again.1.to_string().contains("rem_graph_node via symbols"));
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

/// `initialize.json` has no declared flow, so its guide omits the flow route.
#[test]
fn initialize_with_a_declared_flow_matches_its_golden() {
    let _env = lock_env();
    let project = setup_mini_project();
    let dir = project.path().join(".rem-graph/flows");
    std::fs::create_dir_all(&dir).unwrap();
    let flow = serde_json::json!({"id":"add-up", "title":"Add up", "description":"Sum",
        "phrases":["add up"], "steps":[{"role":"logic", "symbol":"add", "file":"src/math.ts"}]});
    std::fs::write(dir.join("add-up.json"), flow.to_string()).unwrap();
    let (req, golden) = load_golden("initialize_flow");
    let actual = run_rmcp_stdio(project.path(), req);
    assert_eq!(
        golden["result"]["instructions"],
        actual["result"]["instructions"]
    );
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
