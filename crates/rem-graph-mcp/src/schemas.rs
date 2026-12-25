//! The MCP tool definitions (`tools/list` payload).
//!
//! The first 8 entries of `tools_list.json` take their names and order from the
//! upstream live `tools/list` response (`upstream mcp/tools.ts:378-568`);
//! their descriptions and some input schemas have since diverged
//! (`docs/equivalence.md`). `codegraph_trace`/`rem_graph_context` do NOT exist
//! in the pinned snapshot. `rem_graph_check` is an ADDITIVE, non-upstream
//! analysis tool (cycle detection) that runs ahead of the v1.0.1 pin; it is NOT
//! part of the default surface. `rem_graph_semantic` (Semble's search, the
//! locating half of explore) is additive too and IS listed by default, after the
//! upstream four, whose input schemas and annotations the golden pins.
//! `rem_graph_flow` (the project's declared business flows) is additive and
//! listed after it.

use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use std::sync::OnceLock;

/// The raw tool-definition array (8 upstream tools + additive
/// `rem_graph_check`, `rem_graph_export`, `rem_graph_semantic` and
/// `rem_graph_flow`).
const TOOLS_JSON: &str = include_str!("tools_list.json");

/// Every known tool name, in definition order. The first 8 are the upstream's
/// (`tools.ts:378-568`); `rem_graph_explore` is the PRIMARY tool.
/// `rem_graph_check` (cycle detection) and `rem_graph_export` (full node-link
/// graph dump) are additive, non-upstream analysis tools; `rem_graph_semantic`
/// is the additive semantic locator, `rem_graph_flow` reads declared flows.
pub const TOOL_NAMES: [&str; 12] = [
    "rem_graph_search",
    "rem_graph_callers",
    "rem_graph_callees",
    "rem_graph_impact",
    "rem_graph_node",
    "rem_graph_explore",
    "rem_graph_status",
    "rem_graph_files",
    "rem_graph_check",
    "rem_graph_export",
    "rem_graph_semantic",
    "rem_graph_flow",
];

/// Parsed [`TOOLS_JSON`] cached once per process so `tools/list` and
/// `initialize` never re-parse the embedded JSON on every request.
static PARSED_TOOLS: OnceLock<Vec<Value>> = OnceLock::new();

fn tool_definitions_cached() -> &'static [Value] {
    PARSED_TOOLS
        .get_or_init(|| {
            serde_json::from_str::<Vec<Value>>(TOOLS_JSON)
                .expect("embedded tools_list.json is a valid JSON array")
        })
        .as_slice()
}

/// Returns the `tools/list` array exactly as the upstream serves it.
///
/// Mirrors `ToolHandler.getTools()` → the static `tools` array
/// (`tools.ts:378`, dispatched by the session at `session.ts:197-202`).
pub fn tool_definitions() -> Value {
    Value::Array(
        tool_definitions_cached()
            .iter()
            .map(|tool| describe_tool(tool, true))
            .collect(),
    )
}

fn describe_tool(tool: &Value, node_visible: bool) -> Value {
    let mut definition = tool.clone();
    if node_visible
        && matches!(
            tool["name"].as_str(),
            Some("rem_graph_search" | "rem_graph_semantic" | "rem_graph_explore")
        )
    {
        let base = tool["description"]
            .as_str()
            .expect("embedded tool description");
        definition["description"] = Value::from(format!(
            "{base} Missing bodies? rem_graph_node via symbols."
        ));
    }
    definition
}

/// Short names of the tools served by DEFAULT (`DEFAULT_MCP_TOOLS`,
/// `tools.ts:740`, plus the additive `semantic`, and `flow` when the project
/// declares at least one flow). The other tools stay fully functional and
/// callable; they are just not LISTED unless re-enabled via
/// `REM_GRAPH_MCP_TOOLS`.
const DEFAULT_MCP_TOOLS: [&str; 6] = ["explore", "node", "search", "callers", "semantic", "flow"];

/// Controls which optional schema adjustments apply to the listed MCP tool
/// surface. `REM_GRAPH_MCP_TOOLS` still overrides the tool list itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ToolSurfaceOptions {
    /// Mark `projectPath` required in every listed tool's `inputSchema`.
    pub require_project_path: bool,
    /// Include `rem_graph_flow` in the default surface (only when the active
    /// default project declares at least one valid flow).
    pub include_flow: bool,
}

impl ToolSurfaceOptions {
    /// Compact index (`0..4`) into the 4-slot static default-surface caches.
    pub(crate) fn cache_slot(self) -> usize {
        usize::from(self.include_flow) | (usize::from(self.require_project_path) << 1)
    }
}

/// Resolved visibility decision for a `tools/list` call, separating the 4
/// immutable default shapes (eligible for process-wide caching) from custom
/// `REM_GRAPH_MCP_TOOLS` allowlists.
pub(crate) enum ResolvedToolSurface {
    Default(ToolSurfaceOptions),
    Custom {
        allow: HashSet<String>,
        options: ToolSurfaceOptions,
    },
}

/// Cached JSON payloads for the 4 immutable default `(include_flow,
/// require_project_path)` surfaces so `tools/list` never re-runs
/// `with_required_project_path` or filters `PARSED_TOOLS` repeatedly.
static DEFAULT_TOOL_SURFACES: [OnceLock<Value>; 4] = [
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
];

pub(crate) fn short_name(name: &str) -> &str {
    name.strip_prefix(rem_graph_core::brand::TOOL_PREFIX)
        .unwrap_or(name)
}

/// Optional allowlist parsed from `REM_GRAPH_MCP_TOOLS` (comma-separated short
/// names). `None` when unset/empty. Ports `toolAllowlist` (`tools.ts:711`).
fn tool_allowlist() -> Option<HashSet<String>> {
    let raw = std::env::var("REM_GRAPH_MCP_TOOLS").ok()?;
    if raw.trim().is_empty() {
        return None;
    }
    let set: HashSet<String> = raw
        .split(',')
        .map(|s| short_name(s.trim()).to_string())
        .filter(|s| !s.is_empty())
        .collect();
    (!set.is_empty()).then_some(set)
}

fn is_tool_listed(short: &str, allow: Option<&HashSet<String>>, include_flow: bool) -> bool {
    match allow {
        Some(set) => set.contains(short),
        None => DEFAULT_MCP_TOOLS.contains(&short) && (include_flow || short != "flow"),
    }
}

/// Presentation only. Forward the session's hints, not the daemon's environment.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct ToolHints {
    pub(crate) node: bool,
    pub(crate) search: bool,
    pub(crate) explore: bool,
}

impl ToolHints {
    pub const META: &'static str = "rem-graph/toolHints";

    pub fn from_env() -> Self {
        let allow = tool_allowlist();
        let listed = |name| is_tool_listed(name, allow.as_ref(), false);
        Self {
            node: listed("node"),
            search: listed("search"),
            explore: listed("explore"),
        }
    }
}

fn has_declared_flows(paths: &rem_graph_core::IndexPaths) -> bool {
    rem_graph_core::config::Config::load_for_paths(None, paths)
        .ok()
        .is_some_and(|config| {
            rem_graph_core::flows::Flows::has_declared(
                config.flows.as_ref(),
                paths.project(),
                paths.current_root(),
            )
        })
}

fn default_tool_definitions_cached(options: ToolSurfaceOptions) -> &'static Value {
    DEFAULT_TOOL_SURFACES[options.cache_slot()]
        .get_or_init(|| visible_tool_definitions_with_allow(None, options))
}

/// Resolve the visibility decision from an already-checked published index
/// (`indexed`), skipping config/flow probing whenever `REM_GRAPH_MCP_TOOLS`
/// overrides the surface.
pub(crate) fn resolve_surface_for_indexed(
    indexed: Option<&rem_graph_core::IndexPaths>,
) -> ResolvedToolSurface {
    let allow = tool_allowlist();
    let require_project_path = indexed.is_none();
    match allow {
        Some(allow) => ResolvedToolSurface::Custom {
            allow,
            options: ToolSurfaceOptions {
                require_project_path,
                include_flow: false,
            },
        },
        None => ResolvedToolSurface::Default(ToolSurfaceOptions {
            require_project_path,
            include_flow: indexed.is_some_and(has_declared_flows),
        }),
    }
}

/// Materialize the JSON `tools/list` array for a [`ResolvedToolSurface`].
pub(crate) fn tool_definitions_for_surface(surface: &ResolvedToolSurface) -> Value {
    match surface {
        ResolvedToolSurface::Default(options) => default_tool_definitions_cached(*options).clone(),
        ResolvedToolSurface::Custom { allow, options } => {
            visible_tool_definitions_with_allow(Some(allow), *options)
        }
    }
}

fn visible_tool_names_with_allow(
    allow: Option<&HashSet<String>>,
    include_flow: bool,
) -> HashSet<String> {
    let mut names = HashSet::with_capacity(TOOL_NAMES.len());
    for full in TOOL_NAMES {
        let short = short_name(full);
        if is_tool_listed(short, allow, include_flow) {
            names.insert(short.to_string());
        }
    }
    names
}

fn visible_tool_definitions_with_allow(
    allow: Option<&HashSet<String>>,
    options: ToolSurfaceOptions,
) -> Value {
    let cached = tool_definitions_cached();
    let node_visible = is_tool_listed("node", allow, options.include_flow);
    let mut visible = Vec::with_capacity(cached.len());
    for tool in cached {
        let name = tool
            .get("name")
            .and_then(Value::as_str)
            .map(short_name)
            .unwrap_or("");
        if is_tool_listed(name, allow, options.include_flow) {
            visible.push(describe_tool(tool, node_visible));
        }
    }
    let defs = Value::Array(visible);
    if options.require_project_path {
        with_required_project_path(defs)
    } else {
        defs
    }
}

/// Resolve the visible short-name set for `default_project` (used by
/// `initialize` / `get_info` to render server instructions). Avoids cloning any
/// schema `Value` and skips all filesystem I/O when `REM_GRAPH_MCP_TOOLS` is
/// set; otherwise checks the published index authority (#1895) and
/// `Flows::has_declared` without opening SQLite or acquiring an `IndexLease`.
pub(crate) fn resolve_visible_tool_names(default_project: Option<&Path>) -> HashSet<String> {
    let allow = tool_allowlist();
    if allow.is_some() {
        return visible_tool_names_with_allow(allow.as_ref(), false);
    }
    let include_flow = default_project
        .and_then(crate::roots::indexed_paths_for)
        .is_some_and(|paths| has_declared_flows(&paths));
    visible_tool_names_with_allow(None, include_flow)
}

/// Resolve the `tools/list` payload from an already-checked published index
/// (`indexed`), avoiding duplicate `IndexPaths::resolve` calls and skipping
/// config/flow probing when `REM_GRAPH_MCP_TOOLS` overrides the surface.
pub(crate) fn resolve_tool_definitions_for_indexed(
    indexed: Option<&rem_graph_core::IndexPaths>,
) -> Value {
    tool_definitions_for_surface(&resolve_surface_for_indexed(indexed))
}

/// The `tools/list` surface without project-specific flows: the default 5-tool
/// set, or — when `REM_GRAPH_MCP_TOOLS` is set — exactly that allowlist.
pub fn visible_tool_definitions() -> Value {
    let allow = tool_allowlist();
    visible_tool_definitions_with_allow(allow.as_ref(), ToolSurfaceOptions::default())
}

/// Short names of the tools [`visible_tool_definitions`] lists.
pub(crate) fn visible_tool_short_names() -> HashSet<String> {
    let allow = tool_allowlist();
    visible_tool_names_with_allow(allow.as_ref(), false)
}

/// True if `name` is one of the known tools. Used to reject unknown tool
/// names with a JSON-RPC `-32602` error (`session.ts:217-225`).
pub fn is_known_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

/// Clone `tools` and ensure every tool's `inputSchema.required` array contains
/// `"projectPath"`. Used when no default project is resolved so a roots-less
/// client's agent is nudged to supply the path per call. Ports colby
/// `withRequiredProjectPath` (`tools.ts:736-746`, #993 / PR#1007). Pure +
/// idempotent: applying twice equals applying once (never duplicates
/// `"projectPath"`). Does NOT mutate the embedded `tools_list.json` or the
/// caller's value — operates on a clone.
fn with_required_project_path(tools: Value) -> Value {
    let Value::Array(arr) = tools else {
        return tools;
    };
    let mapped: Vec<Value> = arr
        .into_iter()
        .map(|mut tool| {
            if let Some(schema) = tool.get_mut("inputSchema").and_then(Value::as_object_mut) {
                match schema.get_mut("required").and_then(Value::as_array_mut) {
                    Some(required) => {
                        if !required.iter().any(|v| v == "projectPath") {
                            required.push(Value::String("projectPath".to_string()));
                        }
                    }
                    None => {
                        schema.insert(
                            "required".to_string(),
                            Value::Array(vec![Value::String("projectPath".to_string())]),
                        );
                    }
                }
            }
            tool
        })
        .collect();
    Value::Array(mapped)
}

/// The visible tool surface with `projectPath` marked required in every tool's
/// `inputSchema.required` — served when no default project is resolved (#94 /
/// colby #964 always-expose + #993 required-projectPath).
pub fn visible_tool_definitions_requiring_project_path() -> Value {
    with_required_project_path(visible_tool_definitions())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Serializes tests that read or mutate the process-global
    /// `REM_GRAPH_MCP_TOOLS`, so an env value one test sets never bleeds into a
    /// reader running in parallel under nextest's in-process threads.
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// RAII guard restoring `REM_GRAPH_MCP_TOOLS` on drop (including panics)
    /// while holding [`ENV_LOCK`].
    pub(crate) struct McpToolsEnvGuard {
        _lock: std::sync::MutexGuard<'static, ()>,
        prev: Option<std::ffi::OsString>,
    }

    impl McpToolsEnvGuard {
        pub(crate) fn unset() -> Self {
            let lock = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
            let prev = std::env::var_os("REM_GRAPH_MCP_TOOLS");
            // SAFETY: serialized by ENV_LOCK across all env readers/writers in this module.
            unsafe {
                std::env::remove_var("REM_GRAPH_MCP_TOOLS");
            }
            Self { _lock: lock, prev }
        }

        fn set(value: &str) -> Self {
            let guard = Self::unset();
            guard.set_value(value);
            guard
        }

        fn set_value(&self, value: &str) {
            // SAFETY: still holding ENV_LOCK in `self._lock`.
            unsafe {
                std::env::set_var("REM_GRAPH_MCP_TOOLS", value);
            }
        }
    }

    impl Drop for McpToolsEnvGuard {
        fn drop(&mut self) {
            // SAFETY: still holding ENV_LOCK in `self._lock`.
            unsafe {
                match &self.prev {
                    Some(val) => std::env::set_var("REM_GRAPH_MCP_TOOLS", val),
                    None => std::env::remove_var("REM_GRAPH_MCP_TOOLS"),
                }
            }
        }
    }

    #[test]
    fn tools_list_has_upstream_eight_plus_additive_check() {
        let tools = tool_definitions();
        let arr = tools.as_array().expect("tools is an array");
        assert_eq!(
            arr.len(),
            12,
            "8 verbatim upstream tools + additive check, export, semantic, flow"
        );
        let names: Vec<&str> = arr
            .iter()
            .map(|t| t["name"].as_str().expect("each tool has a name"))
            .collect();
        assert_eq!(names, TOOL_NAMES);
        assert_eq!(
            &names[..8],
            &TOOL_NAMES[..8],
            "first 8 stay byte-identical to the golden pinned tools/list"
        );
        assert!(
            !DEFAULT_MCP_TOOLS.contains(&"check"),
            "rem_graph_check is additive, not part of the default surface"
        );
        let node = arr
            .iter()
            .find(|tool| tool["name"] == "rem_graph_node")
            .expect("node tool exists");
        assert!(
            node["inputSchema"]["properties"]["symbol"]["description"]
                .as_str()
                .expect("node symbol description")
                .contains("exact node ID"),
            "the public schema must advertise exact-ID lookup"
        );
        assert!(
            node["description"]
                .as_str()
                .expect("node description")
                .contains("take a heading or its number"),
            "the public schema must say how to read Markdown sections"
        );
    }

    /// Listed definitions are loaded into every session's context, and
    /// `REM_GRAPH_MCP_TOOLS` can list any of them, so this counts all of them:
    /// raise it only for a new tool or parameter.
    #[test]
    fn tool_definitions_stay_within_their_size_budget() {
        let bytes = tool_definitions().to_string().len();
        assert!(bytes <= 11_000, "tools_list.json grew to {bytes} bytes");
    }

    /// The default 5-tool surface (0-flow repo) must stay within the compressed
    /// schema budget (<= 4,600 bytes compact JSON) and keep all three Turn-1
    /// tools pointing at the `symbols` batch parameter of `rem_graph_node`.
    ///
    /// Uses the pure internal helper (`allow = None`) so external
    /// `REM_GRAPH_MCP_TOOLS` env settings cannot flake this contract gate.
    #[test]
    fn default_five_tool_surface_stays_within_size_budget_and_turn2_contracts() {
        let visible = visible_tool_definitions_with_allow(None, ToolSurfaceOptions::default());
        let arr = visible.as_array().unwrap();
        assert_eq!(arr.len(), 5, "default 0-flow surface has 5 tools");
        let bytes = visible.to_string().len();
        assert!(
            bytes <= 4_600,
            "default 5-tool surface grew to {bytes} bytes (budget <= 4600)"
        );
        for name in [
            "rem_graph_search",
            "rem_graph_semantic",
            "rem_graph_explore",
        ] {
            let tool = arr
                .iter()
                .find(|t| t["name"] == name)
                .unwrap_or_else(|| panic!("{name} must be in default surface"));
            let desc = tool["description"].as_str().unwrap();
            assert!(
                desc.contains("Missing bodies? rem_graph_node via symbols"),
                "{name} description must guide callers to batch rem_graph_node(symbols: [...]): {desc}"
            );
        }
        let semantic = arr
            .iter()
            .find(|t| t["name"] == "rem_graph_semantic")
            .unwrap();
        assert!(
            !semantic["description"]
                .as_str()
                .unwrap()
                .contains("and a snippet"),
            "rem_graph_semantic must not advertise snippets by default"
        );
        assert_eq!(
            semantic["inputSchema"]["properties"]["maxSnippetLines"]["default"],
            serde_json::json!(0),
            "rem_graph_semantic maxSnippetLines default must be 0"
        );
    }

    /// No golden holds `rem_graph_flow`, so nothing else notices a dropped input.
    #[test]
    fn flow_advertises_the_detail_values_the_engine_accepts() {
        let tools = tool_definitions();
        let flow = tools
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["name"] == "rem_graph_flow")
            .expect("flow tool exists");
        assert_eq!(
            flow["inputSchema"]["properties"]["detail"]["enum"],
            serde_json::json!(["full", "outline"])
        );
        assert_eq!(
            flow["inputSchema"]["properties"]["query"]["type"],
            serde_json::json!("string")
        );
        assert!(
            flow["description"]
                .as_str()
                .expect("flow description")
                .contains("query"),
            "rem_graph_flow description must advertise query filtering"
        );
        assert!(
            flow["inputSchema"]["properties"]["id"]["description"]
                .as_str()
                .expect("flow id description")
                .contains("query"),
            "rem_graph_flow id description must note query exclusivity"
        );
    }

    #[test]
    fn trace_and_context_tools_do_not_exist() {
        let tools = tool_definitions();
        let arr = tools.as_array().unwrap();
        for forbidden in ["rem_graph_trace", "rem_graph_context"] {
            assert!(
                !arr.iter().any(|t| t["name"] == forbidden),
                "{forbidden} must NOT exist in the pinned snapshot"
            );
        }
    }

    fn required_of<'a>(tools: &'a Value, name: &str) -> &'a Vec<Value> {
        tools
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == name)
            .unwrap_or_else(|| panic!("{name} present"))["inputSchema"]["required"]
            .as_array()
            .unwrap_or_else(|| panic!("{name} has a required array"))
    }

    #[test]
    fn with_required_project_path_covers_all_three_shapes() {
        let fixture = serde_json::json!([
            { "name": "with_keys", "inputSchema": { "type": "object", "required": ["query"] } },
            { "name": "empty", "inputSchema": { "type": "object", "required": [] } },
            { "name": "absent", "inputSchema": { "type": "object" } }
        ]);
        let out = with_required_project_path(fixture);

        let with_keys = required_of(&out, "with_keys");
        assert!(with_keys.iter().any(|v| v == "query"), "keeps existing key");
        assert!(with_keys.iter().any(|v| v == "projectPath"), "appends");

        assert_eq!(
            required_of(&out, "empty"),
            &vec![Value::String("projectPath".to_string())],
            "empty required gains projectPath"
        );
        assert_eq!(
            required_of(&out, "absent"),
            &vec![Value::String("projectPath".to_string())],
            "absent required key is inserted as [\"projectPath\"]"
        );
    }

    #[test]
    fn with_required_project_path_is_idempotent() {
        let _lock = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let once = with_required_project_path(visible_tool_definitions());
        let twice = with_required_project_path(once.clone());
        assert_eq!(once, twice, "applying twice equals applying once");
        for tool in twice.as_array().unwrap() {
            let count = tool["inputSchema"]["required"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| *v == "projectPath")
                .count();
            assert_eq!(count, 1, "no duplicate projectPath in {}", tool["name"]);
        }
    }

    #[test]
    fn visible_definitions_unchanged_by_required_transform() {
        let _lock = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let plain = visible_tool_definitions();
        let _ = visible_tool_definitions_requiring_project_path();
        assert_eq!(
            plain,
            visible_tool_definitions(),
            "the transform must not mutate the embedded definitions"
        );
        for tool in plain.as_array().unwrap() {
            let has_pp = tool["inputSchema"]["required"]
                .as_array()
                .map(|r| r.iter().any(|v| v == "projectPath"))
                .unwrap_or(false);
            assert!(
                !has_pp,
                "plain visible tool {} keeps projectPath OPTIONAL",
                tool["name"]
            );
        }
    }

    #[test]
    fn explore_always_load_metadata_survives_every_schema_surface() {
        let _lock = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        for surface in [
            tool_definitions(),
            visible_tool_definitions(),
            visible_tool_definitions_requiring_project_path(),
        ] {
            let explore = surface
                .as_array()
                .unwrap()
                .iter()
                .find(|tool| tool["name"] == "rem_graph_explore")
                .expect("explore remains visible");
            assert_eq!(
                explore["_meta"]["anthropic/alwaysLoad"],
                serde_json::json!(true)
            );
        }
    }

    #[test]
    fn is_known_tool_rejects_unknown_and_accepts_known() {
        assert!(is_known_tool("rem_graph_search"));
        assert!(is_known_tool("rem_graph_export"));
        assert!(!is_known_tool("rem_graph_trace"));
        assert!(!is_known_tool(""));
    }

    #[test]
    fn short_name_strips_prefix_and_passes_through() {
        assert_eq!(short_name("rem_graph_explore"), "explore");
        assert_eq!(short_name("explore"), "explore");
    }

    #[test]
    fn allowlist_env_restricts_visible_tools() {
        let _env = McpToolsEnvGuard::set("status,files");
        let visible = visible_tool_definitions();
        let names: Vec<&str> = visible
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["rem_graph_status", "rem_graph_files"]);
    }

    #[test]
    fn allowlist_env_accepts_full_names_and_ignores_blanks() {
        let _env = McpToolsEnvGuard::set(" rem_graph_search , , explore ");
        let visible = visible_tool_definitions();
        let names: Vec<&str> = visible
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert!(names.contains(&"rem_graph_search"));
        assert!(names.contains(&"rem_graph_explore"));
        assert_eq!(names.len(), 2, "blanks dropped, only the two listed");
    }

    #[test]
    fn blank_allowlist_env_falls_back_to_default_surface() {
        let _env = McpToolsEnvGuard::set("   ");
        let visible = visible_tool_definitions();
        assert_eq!(
            visible.as_array().unwrap().len(),
            5,
            "blank allowlist → default 5-tool surface without declared flows"
        );
        let with_flow =
            tool_definitions_for_surface(&ResolvedToolSurface::Default(ToolSurfaceOptions {
                require_project_path: false,
                include_flow: true,
            }));
        assert_eq!(with_flow.as_array().unwrap().len(), 6);
        assert!(
            with_flow
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["name"] == "rem_graph_flow")
        );
    }

    #[test]
    fn resolve_tool_surface_toggles_flow_by_declared_flows_and_allowlist_wins() {
        let env = McpToolsEnvGuard::unset();
        let base = std::env::temp_dir().join(format!(
            "cg-schema-surface-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let resolve = |project: Option<&Path>| {
            let indexed = project.and_then(crate::roots::indexed_paths_for);
            (
                resolve_tool_definitions_for_indexed(indexed.as_ref()),
                resolve_visible_tool_names(project),
            )
        };

        // Unpublished bare rem-graph.db without state slots (#1895) must fail
        // closed to require_project_path = true and omit rem_graph_flow even
        // when a valid flow file sits alongside it.
        std::fs::create_dir_all(base.join(".rem-graph/flows")).unwrap();
        std::fs::write(base.join(".rem-graph/rem-graph.db"), b"").unwrap();
        std::fs::write(
            base.join(".rem-graph/flows/checkout.json"),
            r#"{"id":"checkout","title":"Checkout","description":"Pay.","steps":[{"role":"entry","symbol":"pay"}]}"#,
        )
        .unwrap();
        let (unpub_tools, unpub_names) = resolve(Some(&base));
        assert_eq!(unpub_tools.as_array().unwrap().len(), 5);
        assert!(!unpub_names.contains("flow"));
        assert!(
            required_of(&unpub_tools, "rem_graph_search")
                .iter()
                .any(|v| v == "projectPath"),
            "unpublished db (#1895) must keep projectPath required"
        );

        // Reset to a properly published index fixture with 0 flows.
        let _ = std::fs::remove_dir_all(&base);
        crate::roots::write_index_fixture(&base, b"");

        // None / unindexed → 5 tools with projectPath required, no flow.
        let (none_tools, none_names) = resolve(None);
        assert_eq!(none_tools.as_array().unwrap().len(), 5);
        assert!(!none_names.contains("flow"));
        assert!(
            required_of(&none_tools, "rem_graph_search")
                .iter()
                .any(|v| v == "projectPath")
        );

        // Indexed with 0 flows → 5 tools, projectPath optional, no flow.
        let (no_flow_tools, no_flow_names) = resolve(Some(&base));
        assert_eq!(no_flow_tools.as_array().unwrap().len(), 5);
        assert!(!no_flow_names.contains("flow"));
        assert!(
            !required_of(&no_flow_tools, "rem_graph_search")
                .iter()
                .any(|v| v == "projectPath")
        );

        // Add one valid flow → 6 tools, includes flow.
        let flows_dir = base.join(".rem-graph/flows");
        std::fs::create_dir_all(&flows_dir).unwrap();
        std::fs::write(
            flows_dir.join("checkout.json"),
            r#"{"id":"checkout","title":"Checkout","description":"Pay.","steps":[{"role":"entry","symbol":"pay"}]}"#,
        )
        .unwrap();
        let (with_flow_tools, with_flow_names) = resolve(Some(&base));
        assert_eq!(with_flow_tools.as_array().unwrap().len(), 6);
        assert!(with_flow_names.contains("flow"));

        // REM_GRAPH_MCP_TOOLS overrides in both directions (adds flow on None,
        // hides flow on a project that declares flows).
        env.set_value("search,flow");
        let (override_none, override_names) = resolve(None);
        assert_eq!(override_none.as_array().unwrap().len(), 2);
        assert!(override_names.contains("flow"));
        assert!(override_names.contains("search"));

        env.set_value("search");
        let (override_hide, override_hide_names) = resolve(Some(&base));
        assert_eq!(override_hide.as_array().unwrap().len(), 1);
        assert!(!override_hide_names.contains("flow"));
        assert!(override_hide_names.contains("search"));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn with_required_project_path_non_array_passthrough() {
        let value = serde_json::json!({ "not": "an array" });
        assert_eq!(
            with_required_project_path(value.clone()),
            value,
            "non-array input is returned unchanged"
        );
    }
}
