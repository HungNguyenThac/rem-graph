//! rem-graph-mcp — stdio JSON-RPC 2.0 MCP server.
//!
//! Implements `initialize` / `tools/list` / `tools/call` over newline-delimited
//! stdio (`upstream mcp/{session,transport}.ts`) and the 8 upstream
//! tools (`upstream mcp/tools.ts`): `rem_graph_search`,
//! `rem_graph_callers`, `rem_graph_callees`, `rem_graph_impact`,
//! `rem_graph_node`, `rem_graph_explore`, `rem_graph_status`,
//! `rem_graph_files`. Each tool delegates to the committed crates
//! (rem-graph-graph traversal/query, rem-graph-store) with tool logic kept
//! sync. Output is byte-aligned to the upstream at Tier-2 structural; the un-ported
//! explore heuristics are documented in `KNOWN_DIFFS.md`.

pub mod declarations;
pub mod dynamic_boundaries;
pub mod engine;
pub mod explore_budget;
pub mod flows;
pub mod instructions;
pub(crate) mod markdown;
pub(crate) mod node;
pub mod project_services;
pub mod protocol;
pub(crate) mod query_paths;
pub mod rmcp_handler;
pub mod rmcp_session;
pub(crate) mod roots;
pub mod schemas;
mod semantic;
pub mod server;

pub use engine::{
    RemGraphEngine, SearchWithTermsResult, disable_process_explore_mode_env,
    format_terms_applied_note, is_dir_explore_query, is_markdown_target, search_with_terms,
};
pub use project_services::{
    MAX_SESSION_PROJECT_SERVICES, ProjectService, ProjectServiceBroker, ProjectServiceHandle,
    ProjectServiceStarter,
};
pub use rmcp_handler::{
    REQUEST_REFUSED_CODE, RequestGate, RequestRefusal, SEMANTIC_OFF_META, TOOL_TIMEOUT_ENV,
    ToolForwarder, parse_tool_timeout, serve_http, serve_http_with_project_services,
    serve_stdio_rmcp, serve_stdio_rmcp_forwarding, serve_stdio_rmcp_with_project_services,
};
pub use roots::{ServerRootResolution, resolve_server_root};
pub use semantic::{
    VectorStatus, VectorStatusInput, release_held_vectors, share_embeddings_in_memory,
    vector_status, vector_status_from_input,
};
pub use server::{McpServer, RunUntilAdoption, initialize_result};
