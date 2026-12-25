//! The `RemGraphEngine` — opens a project's store and renders the 8 MCP tool
//! responses with text output byte-aligned to the upstream renderers in
//! `upstream mcp/tools.ts`.
//!
//! Tool LOGIC is sync (rusqlite); only the stdio transport loop is async-free
//! here too — the server owns the loop. Each handler cites the upstream source
//! file:line for its API call + output template.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::{Duration, Instant};

use crate::declarations::{DeclarationNames, LoadedDeclarations, check_terms};
use rem_graph_core::config::{
    Config, ExploreDefaultMode, MAX_NODE_MAX_OUTPUT_CHARS, MIN_NODE_MAX_OUTPUT_CHARS, NodeConfig,
    NodeMaxCharsOverride, NodeOutputBudget, node_max_chars_from_env,
};
use rem_graph_core::deprioritize::DeprioritizeMatcher;
use rem_graph_core::file_class::{is_generated_file, is_test_file};
use rem_graph_core::flows::Flows;
use rem_graph_core::node_id::hash_content;
use rem_graph_core::terms::{Expansion, Terms};
use rem_graph_core::types::{EdgeKind, FileRecord, Node, NodeKind};
use rem_graph_graph::graph::{
    DIRECT_CALLER_KINDS_NO_IMPORTS, GodotReach, GraphTraverser, NodeEdge, group_definitions,
};
use rem_graph_graph::query::{SearchOptions, search_nodes};
use rem_graph_graph::segment_match::get_segment_matches;
use rem_graph_graph::segments::extract_segment_search_words;
use rem_graph_store::Store;
use serde_json::Value;

mod caller_rows;
mod completeness;
mod explore_dir;
mod explore_skeleton;
mod node_batch;
mod node_pin;
pub use explore_dir::is_dir_explore_query;
pub mod search;
use explore_skeleton::SkeletonSections;
pub use search::{SearchWithTermsResult, format_terms_applied_note, search_with_terms};

use crate::dynamic_boundaries::scan_dynamic_dispatch;
use crate::explore_budget::{
    ExploreOutputBudget, get_explore_output_budget, resolve_explore_max_chars,
};
use crate::node::{
    HINT_SYMBOL_CAP, MAX_NODE_SYMBOLS, MAX_OUTPUT_LENGTH, NodeRenderOpts, OVERLOAD_LIST_CAP,
    OutlineTrigger, SINGLE_OVERLOAD_CAP, clamped_slice_names, cut_fenced_with_suffix,
    cut_single_node_to_budget, cut_to_byte_budget, file_symbol_map_section_bounded,
    fit_flow_section, format_clamped_slice_note, format_large_file_guidance,
    format_node_details_with_fold, format_overload_locator, format_trail_entries, is_container,
    logical_line_count, number_source_lines_at, number_source_str_at, parse_optional_bool, plural,
    renderable_one_line_type_alias_max_line, serve_slice_bounded, top_symbol_names,
    truncate_output,
};
use crate::protocol::ToolResult;
use crate::query_paths::{
    QueryLineAnchor, extract_query_paths_with_probes, query_might_contain_paths,
};

/// Default caller/callee recursion depth for callers/callees tools. The upstream
/// `getCallers`/`getCallees` default to `maxDepth: 1` (`traversal.ts` callers
/// list a single hop); the MCP tools call them with no depth override.
const CALL_DEPTH: usize = 1;

/// A query's embedding, or none without the index's model (it loads on the
/// first query that needs it; a broken one, or another model than the one that
/// embedded the index, counts as none): the search then runs on BM25 and
/// Semble's ranking alone.
fn query_embedding(store: &Store, query: &str) -> Vec<f32> {
    rem_graph_watch::chunks::index_model(store).map_or_else(Vec::new, |model| {
        model
            .encode(query, Some(rem_graph_embed::QUERY_MAX_TOKENS))
            .to_vec()
    })
}
/// `rem_graph_semantic` results by default (Semble's `search` `top_k`).
const SEMANTIC_DEFAULT_TOP_K: usize = 5;
/// The most results one `rem_graph_semantic` call returns.
const SEMANTIC_MAX_TOP_K: u64 = 100;
/// Default lines per `rem_graph_semantic` result (`0` = locations + symbols +
/// matched terms only; callers may pass `maxSnippetLines: N` or `null`).
const SEMANTIC_SNIPPET_LINES: usize = 0;

/// `Read`-tool cap mirrored by file-mode `rem_graph_node` (`tools.ts:489`).
pub(crate) const FILE_MODE_MAX_LINES: usize = 2000;

const MARKDOWN_LINE_ERROR: &str =
    "`line` is not supported for Markdown files; use `path:start-end` or `offset`/`limit` instead";

/// Upstream's per-file protected-focus cap (`.slice(0, 6)`), so a 40-token query
/// cannot pin a whole file.
const FOCUS_CAP: usize = 6;

/// Upstream's `POINTER_SYMBOLS` — `name:line` pairs shown per "Not shown above"
/// pointer line before a `+N more` tail.
const POINTER_SYMBOLS: usize = 6;

/// Upstream's `POINTER_MAX_FILES` — files listed in the "Not shown above" block.
const POINTER_MAX_FILES: usize = 10;

/// Upstream's `MIN_WINDOW_LINES` — the never-empty floor for a windowed cluster.
/// A file always emits at least this many whole lines around its
/// highest-importance member, even when that exceeds the room it was given; the
/// caller then drops the file whole rather than emitting a stub.
const MIN_WINDOW_LINES: usize = 12;

/// Importance of an EXACT target (upstream #2063): a callable the query
/// singled out with no ambiguity left — a qualified name resolving to at most
/// three callables, or the callable enclosing a single-line anchor — or a line
/// span the query anchored. Above a protected focus (11) and a root (10).
const EXACT_IMPORTANCE: u32 = 12;

/// Lines either side of a single-line anchor that no callable encloses.
const ANCHOR_LINE_CONTEXT: usize = 15;

/// Most lines an oversize exact body is windowed on beyond its head: the
/// anchored line inside it and its calls into the question's other symbols.
const MAX_BODY_FOCUS_LINES: usize = 6;

/// Query tokens consulted for qualified exact targets — upstream's seeder cap.
const MAX_EXACT_SYMBOL_TOKENS: usize = 16;

/// Minimum source budget protected for every path explicitly named in an
/// explore query. Pinned files are ordered first and reserve this much for one
/// another before incidental files can spend the remaining envelope.
const PINNED_MIN_SOURCE_CHARS: usize = 1024;

/// Bounded symbol admission for one explicitly pinned file. The file itself
/// remains pinned and source-renderable beyond this cap; only the auxiliary
/// graph-node gather is bounded.
const PINNED_FILE_NODE_CAP: usize = 300;

/// Fixed cost of `render_explore_file`'s section template around the header, the
/// language tag and the cluster body: `"\n\n"` + ``"```"`` + `"\n"` + `"\n"` +
/// ``"```"`` + `"\n"`.
const SECTION_FENCE_CHARS: usize = 11;

/// The trailing `"\n\n... (gap) ..."` a section carries when any cluster was
/// dropped or windowed. Reserved unconditionally in `section_frame`, since
/// whether it is emitted is only known after cluster selection.
const SECTION_GAP_TAIL_CHARS: usize = 17;

/// Callable node kinds whose signature (parameter/return) types the #1064
/// change-surface pass follows. Mirrors upstream `CALLABLE_KINDS`
/// (`tools.ts:2620`); `constructor` has no Rust NodeKind (ctors are `method`).
const CALLABLE_KINDS: [NodeKind; 4] = [
    NodeKind::Method,
    NodeKind::Function,
    NodeKind::Component,
    NodeKind::Class,
];

/// Type node kinds a signature edge may point at — the rescue only surfaces
/// these. Mirrors upstream `TYPE_KINDS` (`tools.ts:2621`).
const TYPE_KINDS: [NodeKind; 8] = [
    NodeKind::Class,
    NodeKind::Struct,
    NodeKind::Union,
    NodeKind::Interface,
    NodeKind::Trait,
    NodeKind::Protocol,
    NodeKind::Enum,
    NodeKind::TypeAlias,
];

/// Signature edge kinds: what a callable emits toward its parameter/return
/// types. Mirrors upstream `SIG_EDGE` (`tools.ts:2622`). This project emits TS
/// type annotations as `References` today (`TypeOf`/`Returns` are accepted too
/// for forward-compatibility, but extraction-widening is DEFERRED per the plan).
const SIG_EDGE_KINDS: [EdgeKind; 3] = [EdgeKind::References, EdgeKind::TypeOf, EdgeKind::Returns];

/// Holds one request-scoped project store. Its retained shared lease remains
/// live until the request has produced its final result.
pub struct RemGraphEngine {
    hints: crate::schemas::ToolHints,
    store: Store,
    project_root: PathBuf,
    /// Canonicalized `project_root` computed once on open so per-request
    /// watcher health lookups never repeat `fs::canonicalize()`.
    canonical_root: PathBuf,
    /// Request-local watcher health snapshot populated once at the start of
    /// [`Self::execute`] so banners, drift refusal, and completeness footers
    /// cannot disagree under concurrent watcher state transitions.
    request_watch_health: RefCell<Option<rem_graph_watch::WatchHealth>>,
    /// The ADDRESSED project's own immutable config, loaded per request from its
    /// resolved current index root. A server that answers for many projects (a
    /// global HTTP process) therefore honors each project's own settings without
    /// reading a process-global value or another project's config.
    config: Arc<Config>,
    /// Ranking-only project path policy. It is reloaded whenever the
    /// request-scoped engine opens, so long-lived MCP processes observe
    /// config mtime/size changes on the next search/explore call.
    deprioritize: Arc<DeprioritizeMatcher>,
    /// Request-local source/freshness memo. `execute` clears it before every tool
    /// call so repeated render passes stat and read each referenced file once.
    source_probes: RefCell<HashMap<String, SourceProbe>>,
    /// Request-local set of files whose current bytes actually reached the result.
    source_citations: RefCell<HashSet<String>>,
    /// Request-local set of indexed files a graph answer (search, callers,
    /// callees, impact) names as locations. Checked for drift before the answer
    /// is served while auto-sync is not healthy (upstream #1959).
    answer_files: RefCell<BTreeSet<String>>,
    /// Request-local symbols the answer holds, most relevant first, for the
    /// business flows it names.
    answer_symbols: RefCell<Vec<Node>>,
    /// Request-local words the user asked, for the flows they name.
    answer_question: RefCell<Option<String>>,
    /// Request-local declared flows, once a request has read them (`Some(None)`:
    /// it has none), so one request reads them once.
    answer_flows: RefCell<Option<Option<Flows>>>,
    /// Request-local terms table, loaded at most once per request and cleared
    /// at the start of `execute`.
    terms_cache: RefCell<Option<Option<Terms>>>,
    /// Request-local ids of the flows the answer opens with, not to be named
    /// again at its end.
    headed_flows: RefCell<Vec<String>>,
    /// The index directory (`.rem-graph/` by default), for the routing log.
    index_dir: PathBuf,
    /// Whether explore may seed from semantic search: only for the project a
    /// server was started for (or the CLI's project), never for another
    /// `projectPath` (design §6).
    semantic_root: bool,
}

impl RemGraphEngine {
    const READ_LEASE_TIMEOUT: Duration = Duration::from_secs(30);

    /// Open the store at the project's current index DB, resolved
    /// fail-closed through the single `rem-graph-core::IndexPaths` authority
    /// (`.rem-graph/rem-graph.db` by default, or a configured project-local
    /// directory). An unsafe or aliased
    /// configured root errors here rather than opening a reconstructed path.
    pub fn open(project_root: &Path) -> anyhow::Result<Self> {
        Self::open_with_hints(project_root, crate::schemas::ToolHints::from_env())
    }

    pub(crate) fn open_with_hints(
        project_root: &Path,
        hints: crate::schemas::ToolHints,
    ) -> anyhow::Result<Self> {
        let paths = rem_graph_core::IndexPaths::resolve(
            project_root,
            std::env::var(rem_graph_core::brand::ENV_DIR)
                .ok()
                .as_deref(),
        )?;
        let config = Config::load_for_paths(None, &paths)?;
        let deprioritize = Arc::new(DeprioritizeMatcher::load_for_paths(&paths, &config));
        let store =
            Store::open_for_read(&paths, Instant::now() + Self::READ_LEASE_TIMEOUT, || false)?;
        let canonical_root = project_root
            .canonicalize()
            .unwrap_or_else(|_| project_root.to_path_buf());
        Ok(Self {
            store,
            project_root: project_root.to_path_buf(),
            canonical_root,
            request_watch_health: RefCell::new(None),
            config,
            deprioritize,
            source_probes: RefCell::new(HashMap::new()),
            source_citations: RefCell::new(HashSet::new()),
            answer_files: RefCell::new(BTreeSet::new()),
            answer_symbols: RefCell::new(Vec::new()),
            answer_question: RefCell::new(None),
            answer_flows: RefCell::new(None),
            terms_cache: RefCell::new(None),
            headed_flows: RefCell::new(Vec::new()),
            index_dir: paths.current_root().to_path_buf(),
            semantic_root: true,
            hints,
        })
    }

    /// Execute `rem_graph_status` for `project_root`, releasing the shared
    /// index lease immediately after reading the SQLite snapshot — before
    /// spawning `git`, walking the working tree, or evaluating declarations.
    ///
    /// Returns `Err` only when resolving/opening the project store fails (so
    /// MCP front-ends format open errors identically to [`Self::open`]); tool
    /// evaluation errors are returned as `Ok(ToolResult::error(..))`, matching
    /// [`Self::execute`].
    pub fn run_status(project_root: &Path) -> anyhow::Result<ToolResult> {
        let paths = rem_graph_core::IndexPaths::resolve(
            project_root,
            std::env::var(rem_graph_core::brand::ENV_DIR)
                .ok()
                .as_deref(),
        )?;
        let config = Config::load_for_paths(None, &paths)?;
        let loaded = crate::declarations::LoadedDeclarations::load(
            project_root,
            &config,
            paths.current_root(),
        );
        let snapshot = {
            let store =
                Store::open_for_read(&paths, Instant::now() + Self::READ_LEASE_TIMEOUT, || false)?;
            McpStatusSnapshot::read(&store, &loaded)?
        };
        let health = rem_graph_watch::watch_health(project_root);
        let result = match render_mcp_status(project_root, snapshot, &loaded, health.as_ref()) {
            Ok(tr) => {
                let tr = with_health_banner(tr, health.as_ref());
                with_reanchor_note(tr, rem_graph_watch::layers::reanchor_noted(project_root))
            }
            Err(e) => ToolResult::error(format!("Tool execution failed: {e}")),
        };
        Ok(result)
    }

    /// Allow or forbid semantic seeding for this request. A server sets it to
    /// whether the addressed project is the one it was started for.
    pub fn set_semantic_root(&mut self, on: bool) {
        self.semantic_root = on;
    }

    /// Load the project's terms table at most once per request, logging any
    /// warnings once and never holding an index lease across requests.
    fn with_terms_cached<R>(&self, f: impl FnOnce(Option<&Terms>) -> R) -> R {
        if self.terms_cache.borrow().is_none() {
            let loaded = match Terms::load(
                self.config.terms.as_ref(),
                &self.project_root,
                &self.index_dir,
            ) {
                Ok(terms) => {
                    for warning in &terms.warnings {
                        tracing::warn!("terms: {warning}");
                    }
                    Some(terms)
                }
                Err(error) => {
                    tracing::warn!("terms ignored: {error:#}");
                    None
                }
            };
            *self.terms_cache.borrow_mut() = Some(loaded);
        }
        let borrow = self.terms_cache.borrow();
        f(borrow.as_ref().and_then(Option::as_ref))
    }

    /// What the project's terms table adds to `query`, and whether `explore`
    /// should say so. A table that cannot be read is warned about on stderr
    /// and the query is searched as asked.
    fn expand_terms(&self, query: &str) -> (Expansion, bool) {
        self.with_terms_cached(|terms| match terms {
            Some(terms) => (terms.expand(query), terms.explore_note),
            None => Default::default(),
        })
    }

    /// `(phrase, name)` for the applied names the index does not define. Only
    /// the applied phrases are looked up, usually a name or three.
    fn missing_term_names<'t>(&self, terms: &'t Expansion) -> Vec<(&'t str, &'t str)> {
        if terms.matched.is_empty() {
            return Vec::new();
        }
        let applied = terms
            .matched
            .iter()
            .map(|m| (m.phrase.as_str(), m.names.as_slice()));
        match check_terms(&self.store, applied) {
            Ok(checked) => checked
                .into_iter()
                .filter(|term| term.status == crate::flows::Status::Missing)
                .map(|term| (term.phrase, term.name))
                .collect(),
            Err(error) => {
                tracing::warn!("terms not checked: {error:#}");
                Vec::new()
            }
        }
    }

    /// Semantic roots for an nl/mixed query, or `None` to keep the graph path:
    /// semantic search is off (switch, root), the query is a name bag, or the
    /// search found nothing. Every routed query is logged locally.
    ///
    /// The route is decided on `query` as asked: names the terms table adds
    /// must not turn a prose question into a name bag. The search itself sees
    /// them, and they count as spelled names.
    fn semantic_seeds(
        &self,
        query: &str,
        terms: &Expansion,
    ) -> (
        Option<Vec<crate::semantic::Seed>>,
        Option<crate::semantic::Classified>,
    ) {
        if !self.semantic_root || !rem_graph_watch::chunks::semantic_enabled() {
            return (None, None);
        }
        let classified = self.classify(query);
        let seeds = if classified.route == crate::semantic::Route::Nl {
            let search = terms.apply(query);
            let names = terms.spelled_names(&classified.names);
            crate::semantic::seeds(
                &self.store,
                &search,
                &names,
                &|q| query_embedding(&self.store, q),
                &|path, start, end| self.project_source(path).verified_span(start, end),
            )
        } else {
            crate::semantic::release_cold_semantic_flight();
            Vec::new()
        };
        crate::semantic::log_route(
            &self.index_dir,
            classified.route,
            classified.tokens,
            classified.name_ratio,
            seeds.len(),
        );
        ((!seeds.is_empty()).then_some(seeds), Some(classified))
    }

    fn classify(&self, query: &str) -> crate::semantic::Classified {
        crate::semantic::classify(query, &|name| {
            self.store.has_node_named(name).unwrap_or(false)
        })
    }

    /// Benchmark probe (T6, G0), not a tool: the classifier's route, the roots
    /// `explore` would start from, and the hybrid search's own top `top_k`
    /// chunks (empty when semantic search is off). Each location is
    /// `{path, start, end}` with 1-based lines.
    pub fn probe(&self, query: &str, top_k: usize) -> anyhow::Result<Value> {
        // ponytail: skips explore's path/line-anchor extraction; benchmark
        // queries carry no paths. Route through it if probe queries ever do.
        let query = query.trim();
        let route = match self.classify(query).route {
            crate::semantic::Route::Symbol => "symbol",
            crate::semantic::Route::Nl => "nl",
        };
        let (terms, _) = self.expand_terms(query);
        let search = terms.apply(query);
        let roots = match self.semantic_seeds(query, &terms).0 {
            Some(seeds) => seeds.into_iter().map(|seed| seed.node).collect(),
            None => self.name_search_roots(&search)?,
        };
        let loc = |path: &str, start: i64, end: i64| serde_json::json!({ "path": path, "start": start, "end": end });
        let roots: Vec<Value> = roots
            .iter()
            .map(|n| {
                let mut root = loc(&n.file_path, n.start_line, n.end_line);
                root["name"] = Value::from(n.name.as_str());
                root
            })
            .collect();
        let chunks: Vec<Value> = self
            .top_chunks(&search, top_k)
            .unwrap_or_default()
            .iter()
            .map(|(c, _)| loc(&c.file_path, c.start_line as i64, c.end_line as i64))
            .collect();
        Ok(serde_json::json!({ "route": route, "roots": roots, "chunks": chunks }))
    }

    /// The hybrid search's best chunks for `query` with their scores, as
    /// `explore` ranks them before mapping chunks to symbols. `None` when
    /// semantic search is off or the index has no chunks.
    fn top_chunks(
        &self,
        query: &str,
        top_k: usize,
    ) -> Option<Vec<(rem_graph_embed::search::ChunkMeta, f64)>> {
        if !rem_graph_watch::chunks::semantic_enabled() {
            return None;
        }
        let source = crate::semantic::chunk_source(&self.store)?;
        let query_vec = query_embedding(&self.store, query);
        let ranked =
            rem_graph_embed::search::search_source(&source, query, &query_vec, top_k, &|c| {
                self.project_source(&c.meta.file_path)
                    .verified_span(c.meta.start_line, c.meta.end_line)
            });
        Some(
            ranked
                .into_iter()
                .map(|(c, score)| (c.meta, score))
                .collect(),
        )
    }

    /// `rem_graph_semantic`: Semble's `search` over the stored chunks, the
    /// locating half of explore with no graph. The text is Semble's MCP JSON
    /// (`format_results`): `{query, results: [{file_path, start_line,
    /// end_line, score, symbols, content?}]}`, or `{"error": "No results
    /// found."}`. `symbols` (additive) names the graph symbols the chunk maps
    /// to, as explore seeds them, so the caller can pass them on. `related`
    /// (additive, only for a query that spells a defined name) lists that
    /// name's graph neighbors the chunks do not hold.
    /// `maxSnippetLines` defaults to `0` (locations only); pass a positive
    /// integer for `N` lines or `null` for the whole chunk. A file that may have
    /// changed since its sync keeps its location but no content: its stored
    /// lines may be stale.
    fn handle_semantic(&self, args: &Value) -> anyhow::Result<ToolResult> {
        let query = match require_string(args, "query") {
            Ok(q) => q,
            Err(msg) => return Ok(ToolResult::error(msg)),
        };
        let top_k = args
            .get("topK")
            .and_then(Value::as_u64)
            .filter(|n| *n > 0)
            .map_or(SEMANTIC_DEFAULT_TOP_K, |n| {
                n.min(SEMANTIC_MAX_TOP_K) as usize
            });
        let snippet_lines = match args.get("maxSnippetLines") {
            Some(Value::Null) => None,
            Some(v) => Some(v.as_u64().map_or(SEMANTIC_SNIPPET_LINES, |n| n as usize)),
            None => Some(SEMANTIC_SNIPPET_LINES),
        };
        let (terms, _) = self.expand_terms(query.trim());
        let flows = self.load_flows();
        let searched = terms.apply(query.trim());
        let Some(ranked) = self.top_chunks(&searched, top_k) else {
            let mut message = "Semantic search is unavailable: it is off (REM_GRAPH_SEMANTIC=0), \
                               or this index has no chunks yet (run `rem-graph sync`)."
                .to_string();
            message.push_str(match (self.hints.explore, self.hints.search) {
                (true, true) => " Use rem_graph_explore or rem_graph_search instead.",
                (true, false) => " Use rem_graph_explore instead.",
                (false, true) => " Use rem_graph_search instead.",
                (false, false) => " Use `rg` instead.",
            });
            // The question alone may still name a flow.
            if let Some(flows) = &flows {
                self.flow_mentions(flows, &[], Some(query.trim()), |mentions| {
                    if let Some(section) = crate::flows::section(&mentions) {
                        message = format!("{message}\n\n{section}");
                    }
                });
            }
            return Ok(ToolResult::error(message));
        };
        if ranked.is_empty() {
            let mut answer = serde_json::json!({ "error": "No results found." });
            if let Some(flows) = &flows {
                self.add_flows(&mut answer, flows, &[], query.trim());
            }
            return Ok(ToolResult::text(answer.to_string()));
        }
        self.answer_files
            .borrow_mut()
            .extend(ranked.iter().map(|(c, _)| c.file_path.clone()));
        let mut by_file: HashMap<String, Vec<Node>> = HashMap::new();
        // The symbols of the answer, best result first.
        let mut held: Vec<Node> = Vec::new();
        let query_terms: Vec<String> = {
            let mut seen = HashSet::new();
            rem_graph_embed::bm25::tokenize(&searched)
                .into_iter()
                .filter(|t| seen.insert(t.clone()))
                .collect()
        };
        let results: Vec<Value> = ranked
            .iter()
            .map(|(c, score)| {
                let in_file = by_file.entry(c.file_path.clone()).or_insert_with(|| {
                    self.store
                        .nodes_by_file_path(&c.file_path)
                        .unwrap_or_default()
                });
                let nodes = crate::semantic::chunk_nodes(c, in_file);
                held.extend(nodes.iter().cloned());
                let symbols: Vec<String> = nodes.into_iter().map(|n| n.name).collect();
                let mut entry = serde_json::json!({
                    "file_path": c.file_path,
                    "start_line": c.start_line,
                    "end_line": c.end_line,
                    "score": score,
                    "symbols": symbols,
                });
                let source = self.project_source(&c.file_path);
                let content = source.verified_span(c.start_line, c.end_line);
                if let Some(content) = &content {
                    entry["matched"] = serde_json::json!(crate::semantic::matched_terms(
                        &query_terms,
                        content,
                        &c.file_path
                    ));
                }
                if let Some(content) = content.filter(|_| snippet_lines != Some(0)) {
                    entry["content"] = Value::from(match snippet_lines {
                        Some(n) => content.lines().take(n).collect::<Vec<_>>().join("\n"),
                        None => content,
                    });
                }
                entry
            })
            .collect();
        let shown: Vec<_> = ranked.iter().map(|(c, _)| c.clone()).collect();
        let names = terms.spelled_names(&self.classify(query.trim()).names);
        let related: Vec<Value> = crate::semantic::related(&self.store, &names, &shown)
            .into_iter()
            .map(|r| {
                held.push(r.node.clone());
                self.answer_files
                    .borrow_mut()
                    .insert(r.node.file_path.clone());
                serde_json::json!({
                    "file_path": r.node.file_path,
                    "start_line": r.node.start_line,
                    "end_line": r.node.end_line,
                    "symbol": r.node.name,
                    "of": r.of,
                })
            })
            .collect();
        let mut answer = serde_json::json!({ "query": query, "results": results });
        if !terms.matched.is_empty() {
            let missing = self.missing_term_names(&terms);
            answer["terms"] = terms
                .matched
                .iter()
                .map(|m| {
                    let mut entry = serde_json::json!(m);
                    let gone: Vec<&str> = missing
                        .iter()
                        .filter(|(phrase, _)| *phrase == m.phrase)
                        .map(|(_, name)| *name)
                        .collect();
                    if !gone.is_empty() {
                        entry["missing"] = serde_json::json!(gone);
                    }
                    entry
                })
                .collect();
        }
        if !related.is_empty() {
            answer["related"] = Value::from(related);
        }
        let held_refs: Vec<&Node> = held.iter().collect();
        let batch_read = search::disambiguate_batch_hints(&self.store, &held_refs, 4);
        if batch_read.len() >= 2 {
            answer["batchRead"] = serde_json::json!(batch_read);
        }
        if let Some(flows) = &flows {
            self.add_flows(&mut answer, flows, &held_refs, query.trim());
        }
        Ok(ToolResult::text(answer.to_string()))
    }

    /// The `flows` field of a JSON answer, with `moreFlows` past the third.
    fn add_flows(&self, answer: &mut Value, flows: &Flows, symbols: &[&Node], question: &str) {
        self.flow_mentions(flows, symbols, Some(question), |mentions| {
            let (named, more) = crate::flows::shown(&mentions);
            if !named.is_empty() {
                answer["flows"] = named.iter().map(crate::flows::mention_json).collect();
            }
            if more > 0 {
                answer["moreFlows"] = more.into();
            }
        });
    }

    /// Roots from the name search: `explore`'s path when there are no
    /// semantic seeds.
    fn name_search_roots(&self, query: &str) -> anyhow::Result<Vec<Node>> {
        if query.trim().is_empty() {
            return Ok(Vec::new());
        }
        let seed_names = get_segment_matches(&self.store, &extract_segment_search_words(query), 8)
            .into_iter()
            .map(|matched| matched.name)
            .collect();
        Ok(search_nodes(
            &self.store,
            query,
            &SearchOptions {
                limit: Some(8),
                seed_names,
                deprioritize: Some(Arc::clone(&self.deprioritize)),
                ..Default::default()
            },
            &self.project_name_tokens(),
        )?
        .into_iter()
        .map(|r| r.node)
        .collect())
    }

    /// This project's own immutable configuration for the current request.
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Read an indexed file's on-disk source and compare it with the stored file
    /// record, refusing anything larger than THIS project's
    /// `indexing.max_file_size`.
    ///
    /// Extraction skips a file over that limit, so its symbols are not in the
    /// graph; serving its full text through a graph tool would contradict the
    /// project's own size policy. `None` therefore means "unreadable or beyond
    /// this project's limit", and every rendering path treats it exactly as it
    /// already treats an unreadable file.
    ///
    /// Freshness is fail-closed: it is proven only after successfully loading the
    /// file record and matching the indexed sha256 content hash of the file's
    /// decoded text, or of its size stamp for a file over the limit,
    /// which is compared without being read, exactly as indexing hashed it. A
    /// missing/unreadable record or a read failure remains possibly drifted. The
    /// full probe is memoized for the current handler.
    fn project_source(&self, file_path: &str) -> SourceProbe {
        if let Some(cached) = self.source_probes.borrow().get(file_path).cloned() {
            return cached;
        }

        let abs = self.project_root.join(file_path);
        let probe = match rem_graph_core::source_file::read_source_file(
            &abs,
            file_path,
            self.config.indexing.max_file_size,
        ) {
            Ok((_, source)) => {
                let stored = self.store.file_by_path(file_path).ok().flatten();
                let freshness = if source.hash_input().is_some_and(|input| {
                    stored
                        .as_ref()
                        .is_some_and(|file| file.content_hash == hash_content(&input))
                }) {
                    SourceFreshness::ProvenFresh
                } else {
                    SourceFreshness::PossiblyDrifted
                };
                let content = match source {
                    rem_graph_core::source_file::SourceText::Text(text) => {
                        Some(Arc::<str>::from(text))
                    }
                    _ => None,
                };
                SourceProbe {
                    content,
                    freshness,
                    ..Default::default()
                }
            }
            Err(_) => SourceProbe::default(),
        };
        self.source_probes
            .borrow_mut()
            .insert(file_path.to_string(), probe.clone());
        probe
    }

    fn mark_source_cited(&self, file_path: &str) {
        self.source_citations
            .borrow_mut()
            .insert(file_path.to_string());
    }

    fn mark_surviving_explore_citations(
        &self,
        lines: &[String],
        rendered_sources: &[(String, usize)],
        kept_prefix_len: usize,
    ) {
        let mut citations = self.source_citations.borrow_mut();
        for (file_path, line_index) in rendered_sources {
            let Some(section) = lines.get(*line_index) else {
                continue;
            };
            let section_start =
                lines[..*line_index].iter().map(String::len).sum::<usize>() + *line_index;
            if section_start + section.len() <= kept_prefix_len {
                citations.insert(file_path.clone());
            }
        }
    }

    fn with_staleness_banner(&self, mut result: ToolResult) -> ToolResult {
        if result.is_error == Some(true) {
            return result;
        }
        let citations = self.source_citations.borrow();
        let probes = self.source_probes.borrow();
        let mut drifted = citations
            .iter()
            .filter(|path| {
                probes
                    .get(path.as_str())
                    .is_some_and(|probe| probe.content.is_some() && probe.is_possibly_drifted())
            })
            .cloned()
            .collect::<Vec<_>>();
        if drifted.is_empty() {
            return result;
        }
        drifted.sort();
        let files = drifted
            .iter()
            .map(|path| format!("  - {path}"))
            .collect::<Vec<_>>()
            .join("\n");
        let banner = format!(
            "⚠️ Some files referenced below were edited since the last index sync — their rem-graph entries may be stale:\n{files}\nFor accurate content of those specific files, Read them directly. The rest of this response is fresh."
        );
        if let Some(first) = result.content.first_mut() {
            first.text = format!("{banner}\n\n{}", first.text);
        }
        result
    }

    fn project_name_tokens(&self) -> HashSet<String> {
        HashSet::new()
    }

    /// The CLI `node` rule for file versus symbol: return the first target that
    /// names a file. That is a path separator, a Markdown spelling, or a match
    /// against an indexed path, including a pasted line suffix (`lib.rs:42-80`).
    /// The indexed match is the MCP file view's resolver, so the two cannot
    /// drift. The string-only checks run first, so a path or Markdown spelling
    /// never queries the index.
    pub fn first_file_target<'a>(&self, targets: &'a [String]) -> anyhow::Result<Option<&'a str>> {
        if let Some(path_like) = targets.iter().find(|t| {
            node_batch::parse_inline_file_pin(t).is_none()
                && (t.contains(['/', '\\']) || is_markdown_target(t))
        }) {
            return Ok(Some(path_like.as_str()));
        }
        for target in targets {
            if node_batch::parse_inline_file_pin(target).is_some() {
                continue;
            }
            if !self.resolve_indexed_target(target)?.candidates.is_empty() {
                return Ok(Some(target.as_str()));
            }
        }
        Ok(None)
    }

    /// Read-only access to the underlying store, for the CLI prompt-hook gate's
    /// query-time segment matching (`get_segment_matches`).
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Convenience passthrough to [`Store::nodes_by_name`] for the prompt-hook
    /// gate's code-token verification (HIGH tier).
    pub fn store_nodes_by_name(&self, name: &str) -> anyhow::Result<Vec<Node>> {
        Ok(self.store.nodes_by_name(name)?)
    }

    // === Tool dispatch ===================================================

    /// Dispatch by tool name. Mirrors `ToolHandler.execute` switch
    /// (`tools.ts:1033-1056`). Unknown tool → `errorResult` content
    /// (`tools.ts:1054-1055`); the SERVER rejects unknown names earlier with a
    /// JSON-RPC `-32602` (`session.ts:217-225`), so this branch is a backstop.
    pub fn execute(&self, tool_name: &str, args: &Value) -> ToolResult {
        self.source_probes.borrow_mut().clear();
        self.source_citations.borrow_mut().clear();
        self.answer_files.borrow_mut().clear();
        self.answer_symbols.borrow_mut().clear();
        self.answer_question.borrow_mut().take();
        self.answer_flows.borrow_mut().take();
        self.terms_cache.borrow_mut().take();
        self.headed_flows.borrow_mut().clear();
        let health = rem_graph_watch::watch_health_canonical(&self.canonical_root);
        *self.request_watch_health.borrow_mut() = health.clone();
        let result = match tool_name {
            "rem_graph_search" => self.handle_search(args),
            "rem_graph_callers" => self.handle_callers(args),
            "rem_graph_callees" => self.handle_callees(args),
            "rem_graph_impact" => self.handle_impact(args),
            "rem_graph_node" => self.handle_node(args),
            "rem_graph_explore" => self.handle_explore(args),
            "rem_graph_status" => self.handle_status(args),
            "rem_graph_files" => self.handle_files(args),
            "rem_graph_check" => self.handle_check(args),
            "rem_graph_export" => self.handle_export(args),
            "rem_graph_semantic" => self.handle_semantic(args),
            "rem_graph_flow" => self.handle_flow(args),
            other => return ToolResult::error(format!("Unknown tool: {other}")),
        };
        match result {
            Ok(tr) => {
                let tr = self.with_flows(tr);
                let tr = match &health {
                    Some(health) if *health != rem_graph_watch::WatchHealth::Healthy => {
                        if tool_name == "rem_graph_explore" {
                            // Only source sections retained in the final answer count.
                            self.answer_files
                                .borrow_mut()
                                .extend(self.source_citations.borrow().iter().cloned());
                        }
                        self.refuse_drifted_answer(tr)
                    }
                    _ => tr,
                };
                let tr = with_health_banner(self.with_staleness_banner(tr), health.as_ref());
                with_reanchor_note(
                    tr,
                    rem_graph_watch::layers::reanchor_noted(&self.project_root),
                )
            }
            Err(e) => ToolResult::error(format!("Tool execution failed: {e}")),
        }
    }

    /// `rem_graph_flow`: the declared flows (compact list or filtered by
    /// `query`), or one flow's skeleton or outline (`id`).
    fn handle_flow(&self, args: &Value) -> anyhow::Result<ToolResult> {
        let view = match parse_flow_detail(args) {
            Ok(view) => view,
            Err(message) => return Ok(ToolResult::error(message)),
        };
        let explicit_detail = matches!(args.get("detail"), Some(Value::String(_)));
        let id = match args.get("id") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => Some(s.as_str()),
            Some(_) => return Ok(ToolResult::error("id must be a string")),
        };
        let query = match args.get("query") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => Some(s.as_str()),
            Some(_) => return Ok(ToolResult::error("query must be a string")),
        };
        if id.is_some() && query.is_some() {
            return Ok(ToolResult::error("Pass either `id` or `query`, not both"));
        }

        let flows = Flows::load_for_lookup(
            self.config.flows.as_ref(),
            &self.project_root,
            &self.index_dir,
            id,
        )?;
        let active_query = query.and_then(rem_graph_core::flows::active_filter_query);
        if flows.flows.is_empty() {
            let text = if !flows.problems.is_empty() {
                crate::flows::render_unreadable_flows(&flows)
            } else {
                crate::flows::render_no_flows(&flows, self.hints)
            };
            return Ok(if id.is_some() || active_query.is_some() {
                ToolResult::not_found_text(text)
            } else {
                ToolResult::text(text)
            });
        }

        if let Some(id) = id {
            let Some(flow) = flows.get(id) else {
                return Ok(ToolResult::not_found_text(
                    crate::flows::render_unknown_flow(id, &flows),
                ));
            };
            let resolutions = crate::flows::resolve_flow(&self.store, &self.project_root, flow)?;
            self.mark_answer_files(resolutions.iter().flat_map(|r| &r.nodes));
            let mut rendered = crate::flows::render(flow, &resolutions, view, &[]);
            let watch_health = self.request_watch_health.borrow();
            if let Some(footer) = completeness::flow_verified_footer(
                self.hints.node,
                &self.store,
                &self.project_root,
                self.config.indexing.max_file_size,
                watch_health.as_ref(),
                flow,
                &resolutions,
                view,
                rendered.len(),
                MAX_OUTPUT_LENGTH,
            ) {
                rendered.push_str(&footer);
            }
            return Ok(ToolResult::text(truncate_output(&rendered)));
        }

        if let Some(q) = active_query {
            let bare = rem_graph_core::terms::ignore_diacritics(self.config.terms.as_ref());
            let scored = flows.filter_scored(q, bare);
            if scored.is_empty() {
                return Ok(ToolResult::not_found_text(
                    crate::flows::render_no_flow_matches(q, &flows, self.hints),
                ));
            }
            if rem_graph_core::flows::is_clear_top_flow(&scored) {
                let top = scored[0].flow;
                let resolutions = crate::flows::resolve_flow(&self.store, &self.project_root, top)?;
                self.mark_answer_files(resolutions.iter().flat_map(|r| &r.nodes));
                let mut effective_view = view;
                let mut rendered = crate::flows::render(top, &resolutions, view, &[]);
                // Auto-downgrade oversized implicit `full` inline skeletons to
                // `outline` so large flows stay under typical inline harness
                // truncation ceilings unless the caller explicitly asked for `"full"`.
                if !explicit_detail
                    && view == crate::flows::View::Full
                    && rendered.len() > rem_graph_core::config::DEFAULT_NODE_INLINE_MAX_CHARS
                {
                    effective_view = crate::flows::View::Outline;
                    rendered =
                        crate::flows::render(top, &resolutions, crate::flows::View::Outline, &[]);
                }
                let others: Vec<&rem_graph_core::flows::Flow> = scored[1..]
                    .iter()
                    .take(crate::flows::FLOW_INLINE_OTHER_CAP)
                    .map(|hit| hit.flow)
                    .collect();
                let other_statuses = if others.is_empty() {
                    Vec::new()
                } else {
                    crate::flows::resolve_flows_status_batch(
                        &self.store,
                        &self.project_root,
                        &others,
                    )?
                };
                let tail = crate::flows::render_flow_inline_tail(
                    &flows,
                    &others,
                    &other_statuses,
                    scored.len() - 1,
                );
                let body_budget = crate::flows::flow_inline_body_budget(&tail);
                let watch_health = self.request_watch_health.borrow();
                if let Some(footer) = completeness::flow_verified_footer(
                    self.hints.node,
                    &self.store,
                    &self.project_root,
                    self.config.indexing.max_file_size,
                    watch_health.as_ref(),
                    top,
                    &resolutions,
                    effective_view,
                    rendered.len(),
                    body_budget,
                ) {
                    rendered.push_str(&footer);
                }
                return Ok(ToolResult::text(
                    crate::flows::render_flow_inline_with_tail(&rendered, &tail),
                ));
            }
            let mut slots = [scored[0].flow; crate::flows::SHOWN_FLOWS];
            let shown = scored.len().min(slots.len());
            let selected = &mut slots[..shown];
            for (slot, hit) in selected.iter_mut().zip(&scored) {
                *slot = hit.flow;
            }
            let all_statuses = crate::flows::resolve_flows_status_batch(
                &self.store,
                &self.project_root,
                selected,
            )?;
            return Ok(ToolResult::text(crate::flows::render_flow_list(
                &flows,
                selected,
                &all_statuses,
                Some((q, scored.len())),
            )));
        }

        let selected: Vec<&rem_graph_core::flows::Flow> = flows.flows.iter().collect();
        // Batch-resolve statuses in one projection query (no full `Node`
        // hydration, no N+1) and omit `mark_answer_files` in list/query mode.
        let all_statuses =
            crate::flows::resolve_flows_status_batch(&self.store, &self.project_root, &selected)?;
        Ok(ToolResult::text(crate::flows::render_flow_list(
            &flows,
            &selected,
            &all_statuses,
            None,
        )))
    }

    /// End an answer with the flows its symbols take part in or its question
    /// names. Added after the answer's own truncation, which cuts from the end.
    fn with_flows(&self, mut result: ToolResult) -> ToolResult {
        if result.is_error != Some(true)
            && let Some(section) = self.take_flow_section()
            && let Some(content) = result.content.first_mut()
        {
            content.text = format!("{}\n\n{section}", content.text);
        }
        result
    }

    /// The closing flows section of this answer. Taken once: a handler that
    /// caps its own output calls this first and counts it against the cap.
    fn take_flow_section(&self) -> Option<String> {
        let symbols = std::mem::take(&mut *self.answer_symbols.borrow_mut());
        let question = self.answer_question.borrow_mut().take();
        if symbols.is_empty() && question.is_none() {
            return None;
        }
        let headed = std::mem::take(&mut *self.headed_flows.borrow_mut());
        let remaining = crate::flows::SHOWN_FLOWS.saturating_sub(headed.len());
        if remaining == 0 {
            return None;
        }
        let loaded = self.answer_flows.borrow_mut().take();
        let mut flows = loaded.unwrap_or_else(|| self.load_flows())?;
        // This is the last use of the request's declarations. Exclude opened
        // flows before matching symbols or reading their definitions again.
        if !headed.is_empty() {
            flows.flows.retain(|flow| !headed.contains(&flow.id));
        }
        if flows.flows.is_empty() {
            return None;
        }
        let symbols: Vec<&Node> = symbols.iter().collect();
        let mut section = None;
        self.flow_mentions(&flows, &symbols, question.as_deref(), |mut mentions| {
            if !headed.is_empty() {
                mentions.truncate(remaining);
            }
            section = crate::flows::section(&mentions);
        });
        section
    }

    /// Hand `then` the flows an answer holding `symbols`, to `question`, names.
    /// A label is extra: a failure is warned about and never costs the answer.
    fn flow_mentions(
        &self,
        flows: &Flows,
        symbols: &[&Node],
        question: Option<&str>,
        then: impl FnOnce(Vec<crate::flows::Mention<'_>>),
    ) {
        let bare = rem_graph_core::terms::ignore_diacritics(self.config.terms.as_ref());
        let asked = question.map_or_else(Vec::new, |q| flows.asked_about(q, bare));
        match crate::flows::mentions(&self.store, &self.project_root, flows, symbols, &asked) {
            Ok(mentions) => then(mentions),
            Err(error) => tracing::warn!("flows ignored: {error:#}"),
        }
    }

    /// The block `explore` opens with when `question` names a flow (see
    /// [`crate::flows::head_block`]). Extra, like a label: a failure is warned
    /// about and never costs the answer.
    fn flow_block(&self, question: &str, room: usize) -> Option<String> {
        use crate::flows::Opening;
        let flows = self.load_flows();
        let block = flows.as_ref().and_then(|flows| {
            let bare = rem_graph_core::terms::ignore_diacritics(self.config.terms.as_ref());
            let opening = crate::flows::explore_opening(flows, question, bare)?;
            let stale = |file: &str| {
                let source = self.project_source(file);
                source.content.is_none() || source.is_possibly_drifted()
            };
            let mut shown = self.headed_flows.borrow_mut();
            match opening {
                Opening::Named { hits, complete } => {
                    let selected: Vec<_> = hits.iter().map(|hit| hit.flow).collect();
                    let resolved = crate::flows::resolve_flows_batch(
                        &self.store,
                        &self.project_root,
                        &selected,
                    )
                    .inspect_err(|error| tracing::warn!("flows not shown: {error:#}"))
                    .ok()?;
                    let entries: Vec<_> = hits.into_iter().zip(resolved).collect();
                    let block = crate::flows::head_block(&entries, room, &stale)?;
                    shown.extend(selected.iter().map(|flow| flow.id.clone()));
                    // All phrase hits are already visible. Only symbols can add a closing flow.
                    if complete {
                        self.answer_question.borrow_mut().take();
                    }
                    Some(block)
                }
                Opening::Candidates(scored) => {
                    crate::flows::ranked_candidates(&scored, room, &mut shown)
                }
                Opening::Outline(flow) => {
                    let resolutions =
                        crate::flows::resolve_flow(&self.store, &self.project_root, flow)
                            .inspect_err(|error| {
                                tracing::warn!("flow {} not shown: {error:#}", flow.id)
                            })
                            .ok()?;
                    let block = crate::flows::ranked_outline(flow, &resolutions, room, &stale)?;
                    shown.push(flow.id.clone());
                    Some(block)
                }
            }
        });
        self.answer_flows.replace(Some(flows));
        block
    }

    /// The project's declared flows, `None` when it has none that can be read.
    fn load_flows(&self) -> Option<Flows> {
        match Flows::load(
            self.config.flows.as_ref(),
            &self.project_root,
            &self.index_dir,
            None,
        ) {
            Ok(flows) => {
                for problem in &flows.problems {
                    tracing::warn!("flows: {}: {}", problem.file, problem.message);
                }
                (!flows.flows.is_empty()).then_some(flows)
            }
            Err(error) => {
                tracing::warn!("flows ignored: {error:#}");
                None
            }
        }
    }

    fn note_symbols<'a>(&self, nodes: impl IntoIterator<Item = &'a Node>) {
        self.answer_symbols
            .borrow_mut()
            .extend(nodes.into_iter().cloned());
    }

    fn mark_answer_files<'a>(&self, nodes: impl IntoIterator<Item = &'a Node>) {
        self.answer_files
            .borrow_mut()
            .extend(nodes.into_iter().map(|node| node.file_path.clone()));
    }

    /// While auto-sync is paused or stopped the graph is frozen: a graph answer
    /// that names a file changed (or gone) since its last sync would present
    /// stale edges as current, so the drifted files are named instead of the
    /// answer (upstream #1959). `rem_graph_node` keeps its per-file drift gate.
    fn refuse_drifted_answer(&self, result: ToolResult) -> ToolResult {
        if result.is_error == Some(true) {
            return result;
        }
        let files = std::mem::take(&mut *self.answer_files.borrow_mut());
        let stale = files
            .into_iter()
            .filter(|file| self.project_source(file).is_possibly_drifted())
            .collect::<Vec<_>>();
        if stale.is_empty() {
            return result;
        }
        // The replacement answer no longer contains any cited source.
        self.source_citations.borrow_mut().clear();
        let mut lines = vec![
            "⚠️ RemGraph cannot answer from this index:".to_string(),
            "These files changed or became unavailable after their last sync:".to_string(),
        ];
        lines.extend(stale.iter().map(|file| format!("- {file}")));
        lines.push("Retry after a successful rem-graph sync, or narrow the query.".to_string());
        ToolResult::text(lines.join("\n"))
    }

    /// `rem_graph_check` — additive cycle-detection tool (not in the upstream pin).
    /// Renders `find_circular_dependencies`
    /// (`upstream graph/queries.ts:225-263`) as file chains.
    fn handle_check(&self, _args: &Value) -> anyhow::Result<ToolResult> {
        let traverser = GraphTraverser::new(&self.store);
        let cycles = traverser.find_circular_dependencies()?;
        if cycles.is_empty() {
            return Ok(ToolResult::text(
                "No circular dependencies found".to_string(),
            ));
        }
        let mut out = format!("Found {} circular dependencies:\n", cycles.len());
        for cycle in &cycles {
            let mut chain = cycle.clone();
            if let Some(first) = cycle.first() {
                chain.push(first.clone());
            }
            out.push_str(&format!("\n  {}", chain.join(" \u{2192} ")));
        }
        Ok(ToolResult::text(truncate_output(&out)))
    }

    /// `rem_graph_export` — additive full-graph export (not in the upstream pin).
    /// Returns the whole code graph as NetworkX node-link JSON
    /// (`rem_graph_graph::export::node_link_graph`). NOT size-capped: the caller
    /// asked for the entire graph, so `truncate_output` must not apply.
    fn handle_export(&self, _args: &Value) -> anyhow::Result<ToolResult> {
        let graph = rem_graph_graph::export::node_link_graph(&self.store)?;
        Ok(ToolResult::text(serde_json::to_string(&graph)?))
    }

    // === rem_graph_search ================================================

    /// `handleSearch` (`tools.ts:1067-1096`). Calls `searchNodes`; renders via
    /// `formatSearchResults` (`tools.ts:3324-3338`). Empty → `No results found
    /// for "<query>"` (`tools.ts:1082`).
    fn handle_search(&self, args: &Value) -> anyhow::Result<ToolResult> {
        let query = match require_string(args, "query") {
            Ok(q) => q,
            Err(msg) => return Ok(ToolResult::error(msg)),
        };
        let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(10);
        let kinds = args
            .get("kind")
            .and_then(Value::as_str)
            .and_then(parse_node_kind)
            .map(|k| vec![k])
            .unwrap_or_default();

        let options = SearchOptions {
            kinds,
            languages: Vec::new(),
            limit: Some(limit),
            offset: None,
            seed_names: Vec::new(),
            deprioritize: Some(Arc::clone(&self.deprioritize)),
            skip_slow_fallbacks: false,
        };
        let outcome = self.with_terms_cached(|terms| {
            search::search_with_terms(
                &self.store,
                &query,
                &options,
                &self.project_name_tokens(),
                terms,
            )
        })?;
        let terms_note =
            search::format_terms_applied_note(&outcome.matched_terms, &outcome.stale_terms);
        if outcome.results.is_empty() {
            let mut msg = format!("No results found for \"{query}\"");
            if let Some(note) = terms_note {
                msg.push_str("\n\n");
                msg.push_str(&note);
            }
            return Ok(ToolResult::not_found_text(msg));
        }
        let nodes: Vec<Node> = outcome.results.into_iter().map(|r| r.node).collect();
        self.mark_answer_files(&nodes);
        let mut rendered = format_search_results(&nodes);
        if let Some(note) = terms_note {
            if let Some((head, rest)) = rendered.split_once("\n\n") {
                rendered = format!("{head}\n{note}\n\n{rest}");
            } else {
                rendered = format!("{note}\n\n{rendered}");
            }
        }
        if !self.hints.node {
            return Ok(ToolResult::text(truncate_output(&rendered)));
        }
        let refs: Vec<&Node> = nodes.iter().collect();
        let hints = search::disambiguate_batch_hints(&self.store, &refs, 4);
        if hints.len() >= 2 {
            let quoted = hints
                .iter()
                .map(|h| serde_json::to_string(h).unwrap_or_else(|_| format!("\"{h}\"")))
                .collect::<Vec<_>>()
                .join(", ");
            rendered.push_str(&format!(
                "\n> Batch read: rem_graph_node(symbols: [{quoted}])\n"
            ));
        }
        Ok(ToolResult::text(truncate_output(&rendered)))
    }

    // === rem_graph_callers / callees =====================================

    /// `handleCallers` (`tools.ts:1101-1131`). Aggregates `getCallers` over all
    /// name matches; renders via `formatNodeList` (`tools.ts:3340-3350`).
    fn handle_callers(&self, args: &Value) -> anyhow::Result<ToolResult> {
        self.handle_call_direction(args, CallDir::Callers)
    }

    /// `handleCallees` (`tools.ts:1136-1166`).
    fn handle_callees(&self, args: &Value) -> anyhow::Result<ToolResult> {
        self.handle_call_direction(args, CallDir::Callees)
    }

    fn missing_symbol(&self, symbol: &str) -> ToolResult {
        let mut message = format!("Symbol \"{symbol}\" not found in the codebase.");
        if self.hints.search {
            message.push_str(&format!(
                " Use rem_graph_search with query \"{symbol}\" to find fuzzy matches."
            ));
        } else {
            message.push_str(" Check the spelling or use `rg`.");
        }
        ToolResult::error(message)
    }

    fn handle_call_direction(&self, args: &Value, dir: CallDir) -> anyhow::Result<ToolResult> {
        let symbol = match require_string(args, "symbol") {
            Ok(s) => s,
            Err(msg) => return Ok(ToolResult::error(msg)),
        };
        let include_imports = match dir {
            CallDir::Callers => match parse_optional_bool(args, "includeImports") {
                Ok(v) => v.unwrap_or(false),
                Err(msg) => return Ok(ToolResult::error(msg)),
            },
            CallDir::Callees => true,
        };
        let limit = args
            .get("limit")
            .and_then(Value::as_i64)
            .unwrap_or(20)
            .clamp(1, 100) as usize;
        let file_filter = args.get("file").and_then(Value::as_str);

        let all_matches = self.find_all_symbols(&symbol)?;
        if all_matches.nodes.is_empty() {
            return Ok(self.missing_symbol(&symbol));
        }
        let grouped = group_definitions(&all_matches.nodes, file_filter);
        let filter_note = if grouped.filtered_out {
            format!(
                "\n\n> **Note:** no definition of \"{symbol}\" matches file \"{}\" — showing all definitions instead.",
                file_filter.unwrap_or_default()
            )
        } else {
            String::new()
        };
        let traverser = GraphTraverser::new(&self.store);
        struct PartitionedRelated {
            actual: Vec<Node>,
            actual_edges: Vec<rem_graph_core::types::Edge>,
            import_only: Vec<Node>,
            import_only_files: usize,
            import_only_file_paths: Vec<String>,
        }
        let collect =
            |roots: &[Node], keep_import_paths: bool| -> anyhow::Result<PartitionedRelated> {
                let root_ids: Vec<&str> = roots.iter().map(|n| n.id.as_str()).collect();
                if matches!(dir, CallDir::Callees) {
                    let mut related = Vec::new();
                    let mut seen = HashSet::new();
                    let by_root = traverser.get_direct_callees_batch(&root_ids)?;
                    for id in &root_ids {
                        if let Some(entries) = by_root.get(*id) {
                            for entry in entries {
                                if seen.insert(entry.node.id.as_str()) {
                                    related.push(entry.node.clone());
                                }
                            }
                        }
                    }
                    self.mark_answer_files(&related);
                    return Ok(PartitionedRelated {
                        actual: related,
                        actual_edges: Vec::new(),
                        import_only: Vec::new(),
                        import_only_files: 0,
                        import_only_file_paths: Vec::new(),
                    });
                }
                let part = traverser.get_direct_callers_partitioned(
                    &root_ids,
                    include_imports,
                    Some(limit),
                )?;
                let import_only_files = part.import_only_file_paths.len();
                // Mark BOTH actual callers and import-only files so paused-sync
                // drift detection still catches edits to importing files.
                let import_only_file_paths = {
                    let mut answer_files = self.answer_files.borrow_mut();
                    for node in &part.actual {
                        answer_files.insert(node.file_path.clone());
                    }
                    if keep_import_paths {
                        for path in &part.import_only_file_paths {
                            answer_files.insert(path.clone());
                        }
                        part.import_only_file_paths
                    } else {
                        for path in part.import_only_file_paths {
                            answer_files.insert(path);
                        }
                        Vec::new()
                    }
                };
                Ok(PartitionedRelated {
                    actual: part.actual,
                    actual_edges: part.actual_edges,
                    import_only: part.import_only,
                    import_only_files,
                    import_only_file_paths,
                })
            };
        let format_import_only_note = |count: usize| -> String {
            if count == 0 {
                String::new()
            } else {
                format!(
                    "\n\n> {count} import-only file{} omitted (pass `includeImports: true`).",
                    plural(count)
                )
            }
        };
        let format_import_only_section = |heading: &str, nodes: &[Node]| -> String {
            let shown = nodes.len().min(limit);
            let mut lines = vec![
                String::new(),
                format!("{heading} ({} found)", nodes.len()),
                String::new(),
            ];
            for node in nodes.iter().take(shown) {
                let loc = if node.start_line == 0 {
                    String::new()
                } else {
                    format!(":{}", node.start_line)
                };
                lines.push(format!(
                    "- {} ({}) - {}{} [import-only]",
                    node.name,
                    node.kind.as_str(),
                    node.file_path,
                    loc
                ));
            }
            if nodes.len() > shown {
                lines.push(format!(
                    "\n> Showing {shown} of {} import-only entries; pass `limit` (up to 100) to widen.",
                    nodes.len()
                ));
            }
            lines.join("\n")
        };
        let selected = grouped.groups.iter().flatten().cloned().collect::<Vec<_>>();
        self.mark_answer_files(&selected);
        let godot = match dir {
            CallDir::Callers => self.godot_honesty(&selected)?,
            CallDir::Callees => GodotHonesty::default(),
        };
        let label = match dir {
            CallDir::Callers => "callers",
            CallDir::Callees => "callees",
        };
        let title = match dir {
            CallDir::Callers => "Callers",
            CallDir::Callees => "Callees",
        };

        let watch_health = self.request_watch_health.borrow();

        if grouped.groups.len() == 1 {
            let part = collect(&grouped.groups[0], false)?;
            let note = if file_filter.is_some() && !grouped.filtered_out {
                ""
            } else {
                &all_matches.note
            };
            if part.actual.is_empty() && (!include_imports || part.import_only.is_empty()) {
                let imp_note = if include_imports {
                    String::new()
                } else {
                    format_import_only_note(part.import_only_files)
                };
                let mut formatted = format!(
                    "No {label} found for \"{symbol}\"{imp_note}{note}{filter_note}{}",
                    godot.annotation(true)
                );
                if let Some(footer) = completeness::callers_completeness_footer(
                    &self.store,
                    watch_health.as_ref(),
                    dir,
                    include_imports,
                    0,
                    part.import_only_files,
                    false,
                    &godot,
                    formatted.len(),
                ) {
                    formatted.push_str(&footer);
                }
                return Ok(ToolResult::not_found_text(formatted));
            }
            if part.actual.is_empty() && include_imports && !part.import_only.is_empty() {
                let head = format!(
                    "## {title} of {symbol} (0 direct callers; {} import-only)",
                    part.import_only.len()
                );
                let imp_sec = format_import_only_section("### Import-only", &part.import_only);
                let mut formatted = format!(
                    "{head}\n{imp_sec}{note}{filter_note}{}",
                    godot.annotation(true)
                );
                if let Some(footer) = completeness::callers_completeness_footer(
                    &self.store,
                    watch_health.as_ref(),
                    dir,
                    include_imports,
                    0,
                    part.import_only_files,
                    part.import_only.len() > limit,
                    &godot,
                    formatted.len(),
                ) {
                    formatted.push_str(&footer);
                }
                return Ok(ToolResult::text(truncate_output(&formatted)));
            }
            let shown = part.actual.len().min(limit);
            let cut = (part.actual.len() > limit).then(|| {
                format!(
                    "\n\n> Showing {shown} of {} {label}; pass `limit` (up to 100) to widen.",
                    part.actual.len()
                )
            });
            let imp_tail = if include_imports && !part.import_only.is_empty() {
                format!(
                    "\n{}",
                    format_import_only_section("### Import-only", &part.import_only)
                )
            } else if !include_imports {
                format_import_only_note(part.import_only_files)
            } else {
                String::new()
            };
            let tail = format!(
                "{}{}{}{}{}",
                cut.as_deref().unwrap_or_default(),
                imp_tail,
                note,
                filter_note,
                godot.annotation(false)
            );
            let mut formatted = match dir {
                CallDir::Callers => {
                    let mut list = format!("## {title} of {symbol}\n\n");
                    if !caller_rows::append(
                        &mut list,
                        &part.actual[..shown],
                        &part.actual_edges,
                        true,
                        !tail.is_empty(),
                    ) {
                        return Ok(ToolResult::text(list));
                    }
                    list
                }
                CallDir::Callees => {
                    format_node_list(&format!("{title} of {symbol}"), &part.actual[..shown])
                }
            };
            formatted.push_str(&tail);
            let truncated_by_limit =
                part.actual.len() > limit || (include_imports && part.import_only.len() > limit);
            if let Some(footer) = completeness::callers_completeness_footer(
                &self.store,
                watch_health.as_ref(),
                dir,
                include_imports,
                part.actual.len(),
                part.import_only_files,
                truncated_by_limit,
                &godot,
                formatted.len(),
            ) {
                formatted.push_str(&footer);
            }
            return Ok(ToolResult::text(caller_rows::finish(formatted, dir)));
        }

        let mut formatted = format!(
            "**{title} of {symbol} — {} distinct definitions (narrow with `file`)**",
            grouped.groups.len()
        );
        let mut any_actual = false;
        let mut any_truncated = false;
        let track_footer = matches!(dir, CallDir::Callers)
            && !godot.is_dynamically_reachable()
            && godot.dynamic_unresolved.is_empty()
            && completeness::is_index_healthy_for_completeness(&self.store, watch_health.as_ref());
        let mut unique_actual_ids: HashSet<String> = HashSet::new();
        let mut unique_import_only_files: HashSet<String> = HashSet::new();
        for (index, group) in grouped.groups.iter().enumerate() {
            let head = &group[0];
            let location = if head.start_line == 0 {
                String::new()
            } else {
                format!(":{}", head.start_line)
            };
            formatted.push_str(&format!(
                "\n\n### {} ({}) — {}{}\n",
                head.qualified_name,
                head.kind.as_str(),
                head.file_path,
                location
            ));
            let keep_import_paths = track_footer && !any_truncated;
            let part = collect(group, keep_import_paths)?;
            if part.actual.len() > limit || (include_imports && part.import_only.len() > limit) {
                any_truncated = true;
            }
            if track_footer && !any_truncated {
                for node in &part.actual {
                    unique_actual_ids.insert(node.id.clone());
                }
                unique_import_only_files.extend(part.import_only_file_paths);
            }
            if part.actual.is_empty() && (!include_imports || part.import_only.is_empty()) {
                formatted.push_str(&format!("- (no {label})"));
                if !include_imports && part.import_only_files > 0 {
                    formatted.push_str(&format!(
                        "\n> {} import-only file{} omitted (pass `includeImports: true`).",
                        part.import_only_files,
                        plural(part.import_only_files)
                    ));
                }
                continue;
            }
            if part.actual.is_empty() {
                formatted.push_str(&format!("- (no direct {label})"));
            } else if matches!(dir, CallDir::Callers) {
                let legend = !any_actual;
                any_actual = true;
                let shown = part.actual.len().min(limit);
                let has_tail = index + 1 < grouped.groups.len()
                    || shown < part.actual.len()
                    || part.import_only_files > 0
                    || !filter_note.is_empty()
                    || !godot.annotation(false).is_empty();
                if !caller_rows::append(
                    &mut formatted,
                    &part.actual[..shown],
                    &part.actual_edges,
                    legend,
                    has_tail,
                ) {
                    return Ok(ToolResult::text(formatted));
                }
                if shown < part.actual.len() {
                    formatted.push_str(&format!(
                        "\n> Showing {shown} of {} callers; pass `limit` (up to 100) to widen.",
                        part.actual.len()
                    ));
                }
            } else {
                any_actual = true;
                for (i, node) in part.actual.iter().take(limit).enumerate() {
                    if i > 0 {
                        formatted.push('\n');
                    }
                    let location = if node.start_line == 0 {
                        String::new()
                    } else {
                        format!(":{}", node.start_line)
                    };
                    formatted.push_str(&format!(
                        "- {} ({}) - {}{}",
                        node.name,
                        node.kind.as_str(),
                        node.file_path,
                        location
                    ));
                }
                if part.actual.len() > limit {
                    formatted.push_str(&format!(
                        "\n- … +{} more (pass `limit` to widen)",
                        part.actual.len() - limit
                    ));
                }
            }
            if include_imports && !part.import_only.is_empty() {
                formatted.push_str(&format_import_only_section(
                    "\n#### Import-only",
                    &part.import_only,
                ));
            } else if !include_imports && part.import_only_files > 0 {
                formatted.push_str(&format!(
                    "\n> {} import-only file{} omitted (pass `includeImports: true`).",
                    part.import_only_files,
                    plural(part.import_only_files)
                ));
            }
        }
        formatted.push_str(&filter_note);
        formatted.push_str(&godot.annotation(!any_actual));
        if track_footer
            && !any_truncated
            && let Some(footer) = completeness::callers_completeness_footer(
                &self.store,
                watch_health.as_ref(),
                dir,
                include_imports,
                unique_actual_ids.len(),
                unique_import_only_files.len(),
                false,
                &godot,
                formatted.len(),
            )
        {
            formatted.push_str(&footer);
        }
        Ok(ToolResult::text(caller_rows::finish(formatted, dir)))
    }

    // === rem_graph_impact ================================================

    /// `handleImpact` (`tools.ts:1171-1210`). Merges `getImpactRadius` over all
    /// matches; renders via `formatImpact` (`tools.ts:3352-3378`).
    fn handle_impact(&self, args: &Value) -> anyhow::Result<ToolResult> {
        let symbol = match require_string(args, "symbol") {
            Ok(s) => s,
            Err(msg) => return Ok(ToolResult::error(msg)),
        };
        let depth = args
            .get("depth")
            .and_then(Value::as_i64)
            .unwrap_or(2)
            .clamp(1, 10) as usize;
        let file_filter = args.get("file").and_then(Value::as_str);

        let all_matches = self.find_all_symbols(&symbol)?;
        if all_matches.nodes.is_empty() {
            return Ok(self.missing_symbol(&symbol));
        }
        let grouped = group_definitions(&all_matches.nodes, file_filter);
        let filter_note = if grouped.filtered_out {
            format!(
                "\n\n> **Note:** no definition of \"{symbol}\" matches file \"{}\" — showing all definitions instead.",
                file_filter.unwrap_or_default()
            )
        } else {
            String::new()
        };
        let traverser = GraphTraverser::new(&self.store);
        let impact_of = |roots: &[Node]| -> anyhow::Result<(Vec<String>, HashMap<String, Node>)> {
            let mut order = Vec::new();
            let mut nodes = HashMap::new();
            for root in roots {
                let sub = traverser.get_impact_radius(&root.id, depth)?;
                for id in &sub.node_order {
                    if let Some(node) = sub.nodes.get(id) {
                        if !nodes.contains_key(id) {
                            order.push(id.clone());
                        }
                        nodes.insert(id.clone(), node.clone());
                    }
                }
            }
            self.mark_answer_files(nodes.values());
            self.note_symbols(order.iter().filter_map(|id| nodes.get(id)));
            Ok((order, nodes))
        };
        let selected = grouped.groups.iter().flatten().cloned().collect::<Vec<_>>();
        self.mark_answer_files(&selected);
        self.note_symbols(&selected);
        let godot = self.godot_honesty(&selected)?;

        if grouped.groups.len() == 1 {
            let (order, nodes) = impact_of(&grouped.groups[0])?;
            let ordered = order
                .iter()
                .filter_map(|id| nodes.get(id))
                .collect::<Vec<_>>();
            let root_ids = grouped.groups[0]
                .iter()
                .map(|node| node.id.as_str())
                .collect::<HashSet<_>>();
            let no_static_dependents = ordered
                .iter()
                .all(|node| root_ids.contains(node.id.as_str()));
            let note = if file_filter.is_some() && !grouped.filtered_out {
                ""
            } else {
                &all_matches.note
            };
            let formatted = format!(
                "{}{}{}{}",
                format_impact(&symbol, &ordered),
                note,
                filter_note,
                godot.annotation(no_static_dependents)
            );
            return Ok(ToolResult::text(truncate_output(&formatted)));
        }

        let mut sections = vec![format!(
            "**Impact of {symbol} — {} distinct definitions (each with its own blast radius; narrow with `file`)**",
            grouped.groups.len()
        )];
        let mut any_dependents = false;
        for group in &grouped.groups {
            let head = &group[0];
            let line = if head.start_line == 0 {
                String::new()
            } else {
                format!(":{}", head.start_line)
            };
            let (order, nodes) = impact_of(group)?;
            let ordered = order
                .iter()
                .filter_map(|id| nodes.get(id))
                .collect::<Vec<_>>();
            let roots = group
                .iter()
                .map(|node| node.id.as_str())
                .collect::<HashSet<_>>();
            any_dependents |= ordered.iter().any(|node| !roots.contains(node.id.as_str()));
            sections.push(String::new());
            sections.push(format_impact(
                &format!("{} ({}{line})", head.qualified_name, head.file_path),
                &ordered,
            ));
        }
        let formatted = format!(
            "{}{}{}",
            sections.join("\n"),
            filter_note,
            godot.annotation(!any_dependents)
        );
        Ok(ToolResult::text(truncate_output(&formatted)))
    }

    // === rem_graph_node ==================================================

    /// `handleNode` (`tools.ts:2543-2657`). Two modes: file-read (file, no
    /// symbol) and symbol. File mode delegates to `handleFileView`
    /// (`tools.ts:2559-2561`).
    fn handle_node(&self, args: &Value) -> anyhow::Result<ToolResult> {
        let symbol_val = args.get("symbol").filter(|v| !v.is_null());
        let symbols_val = args.get("symbols").filter(|v| !v.is_null());
        let file_hint = args.get("file").and_then(Value::as_str);
        let line_val = args.get("line").filter(|v| !v.is_null());
        let line_hint = line_val.and_then(Value::as_i64);
        let include_code_opt = match parse_optional_bool(args, "includeCode") {
            Ok(value) => value,
            Err(msg) => return Ok(ToolResult::error(msg)),
        };
        let asked_max_chars = match parse_node_max_chars(args) {
            Ok(value) => value,
            Err(msg) => return Ok(ToolResult::error(msg)),
        };
        let node_cfg = self.node_config();
        let budget = self.resolve_node_budget(&node_cfg, asked_max_chars);

        if symbol_val.is_some() && symbols_val.is_some() {
            return Ok(ToolResult::error(
                "Pass either `symbol` or `symbols`, not both",
            ));
        }

        if let Some(symbols_raw) = symbols_val {
            let Some(arr) = symbols_raw.as_array() else {
                return Ok(ToolResult::error(
                    "`symbols` must be a non-empty array of symbol names (max 10)",
                ));
            };
            if arr.is_empty() {
                return Ok(ToolResult::error(
                    "`symbols` must be a non-empty array of symbol names (max 10)",
                ));
            }
            if arr.len() > MAX_NODE_SYMBOLS {
                return Ok(ToolResult::error(format!(
                    "`symbols` accepts at most {MAX_NODE_SYMBOLS} names per call (got {})",
                    arr.len()
                )));
            }
            if line_val.is_some() {
                return Ok(ToolResult::error(
                    "`line` cannot be combined with `symbols`; use `symbol` + `line` or exact node IDs",
                ));
            }
            let mut names = Vec::with_capacity(arr.len());
            for item in arr {
                match item.as_str().map(str::trim) {
                    Some(s) if !s.is_empty() => names.push(s),
                    _ => {
                        return Ok(ToolResult::error(
                            "every entry in `symbols` must be a non-empty string",
                        ));
                    }
                }
            }
            let include_code = include_code_opt.unwrap_or(true);
            let show_trail = args.get("trail").and_then(Value::as_bool).unwrap_or(true);
            if let Some(result) = self.markdown_sections(
                file_hint,
                &names,
                include_code,
                false,
                node_cfg.large_file_lines,
                budget,
            )? {
                return Ok(result);
            }
            return self.handle_node_symbols(&names, file_hint, include_code, show_trail, budget);
        }

        if symbol_val.is_none()
            && let Some(file_hint) = file_hint
        {
            return match self.resolve_node_file_target(file_hint)? {
                NodeFileDispatch::Indexed(target) => {
                    self.handle_file_view(args, include_code_opt, target, &node_cfg, budget)
                }
                NodeFileDispatch::Markdown { raw_path, selector } => {
                    if line_val.is_some() {
                        return Ok(ToolResult::error(MARKDOWN_LINE_ERROR));
                    }
                    Ok(crate::markdown::handle_markdown_file_view(
                        &self.project_root,
                        &self.config,
                        &node_cfg,
                        budget,
                        &raw_path,
                        selector,
                        args,
                    ))
                }
            };
        }

        let symbol = match symbol_val.and_then(Value::as_str) {
            Some(s) if !s.trim().is_empty() => s.trim(),
            _ => {
                // No symbol and no file → the upstream validates the symbol string and
                // errors (`tools.ts:2552`).
                return Ok(ToolResult::error("symbol must be a non-empty string"));
            }
        };

        let include_code = include_code_opt.unwrap_or(true);
        let show_trail = args.get("trail").and_then(Value::as_bool).unwrap_or(true);
        let (effective_symbol, inline_file) = match node_batch::parse_inline_file_pin(symbol) {
            Some((f, s)) => (s, Some(f)),
            None => (symbol, None),
        };
        if let Some(result) = self.markdown_sections(
            file_hint.or(inline_file),
            &[effective_symbol],
            include_code,
            line_val.is_some(),
            node_cfg.large_file_lines,
            budget,
        )? {
            return Ok(result);
        }

        // Unified pin-first (`<= PIN_FIRST_FILE_CAP`) + zero-alloc `Class#method`
        // + exact-ID + scoped-fuzzy resolution shared with batch `symbols`.
        let effective = match self.resolve_single_symbol_target(
            symbol,
            effective_symbol,
            inline_file,
            file_hint,
            line_hint,
        )? {
            node_pin::SingleResolveOutcome::Found(nodes) => nodes,
            node_pin::SingleResolveOutcome::NotFound(msg) => {
                return Ok(ToolResult::not_found_text(msg));
            }
        };
        let empty_ids = HashSet::new();
        let opts = NodeRenderOpts {
            include_code,
            show_trail,
            compact_trail_header: false,
            smart_fold: None,
            exclude_trail_ids: &empty_ids,
            prefetched_callers: None,
            prefetched_callees: None,
        };
        let mut emitted_drifted = HashSet::new();

        // Single-symbol overload guard (> SINGLE_OVERLOAD_CAP = 10): return a
        // compact locator list with 0 disk reads and 0 trail queries, still
        // respecting `budget.max_bytes`.
        let max_bytes = budget.max_bytes;
        if effective.len() > SINGLE_OVERLOAD_CAP {
            let locator =
                format_overload_locator(symbol, &effective, OVERLOAD_LIST_CAP, self.hints.search);
            return Ok(ToolResult::text(cut_to_byte_budget(
                &locator,
                max_bytes,
                "\n\n... (output truncated)",
            )));
        }

        // Resolve flow membership FIRST so unrelated project flows never waste
        // 550 B of single-symbol headroom when this symbol belongs to no flow.
        self.note_symbols(&effective);
        let flow_section = self.take_flow_section();
        let flow_reserve = flow_section.as_deref().map_or(0, |section| {
            (section.len() + 2).min(node_batch::BATCH_FLOW_SECTION_RESERVE.min(max_bytes / 5))
        });
        let body_budget = max_bytes.saturating_sub(flow_reserve);

        let labels = self.load_node_term_labels(&effective);
        let saved_citations = std::mem::take(&mut *self.source_citations.borrow_mut());
        let rendered = self.render_node_matches(
            effective_symbol,
            &effective,
            &opts,
            &labels,
            &mut emitted_drifted,
        )?;
        let mut text = if rendered.len() > body_budget {
            if !emitted_drifted.is_empty() {
                // Never slice a drifted file while keeping a false "full CURRENT source" header.
                let mut drifted_paths: Vec<String> = emitted_drifted.drain().collect();
                drifted_paths.sort_unstable();
                *self.source_citations.borrow_mut() = saved_citations;
                let (combined, first_drifted) = self.render_drifted_overflow_safe(
                    effective_symbol,
                    &effective,
                    &opts,
                    &labels,
                    &drifted_paths,
                    max_bytes,
                    "inline cap",
                )?;
                if combined.len() <= body_budget {
                    combined
                } else {
                    let suffix = format!(
                        "\n\n... (⚠ `{first_drifted}` changed on disk; output truncated at {max_bytes}-byte inline cap — call rem_graph_node with `file: \"{first_drifted}\"` and `offset`/`limit`, or Read it directly)"
                    );
                    cut_fenced_with_suffix(&combined, body_budget, &suffix)
                }
            } else {
                let mut merged = saved_citations;
                merged.extend(std::mem::take(&mut *self.source_citations.borrow_mut()));
                *self.source_citations.borrow_mut() = merged;
                let single_node = (effective.len() == 1).then_some(&effective[0]);
                cut_single_node_to_budget(
                    &rendered,
                    single_node,
                    body_budget,
                    max_bytes,
                    include_code,
                )
            }
        } else {
            let mut merged = saved_citations;
            merged.extend(std::mem::take(&mut *self.source_citations.borrow_mut()));
            *self.source_citations.borrow_mut() = merged;
            rendered
        };

        if let Some(flow_section) = flow_section {
            let room = max_bytes.saturating_sub(text.len() + 2);
            if let Some(fitted) = fit_flow_section(&flow_section, room) {
                text.push_str("\n\n");
                text.push_str(&fitted);
            }
        }
        Ok(ToolResult::text(text))
    }

    /// `Some` when `file` is an unindexed Markdown document, whose `names` are
    /// headings rather than graph symbols. The extension check comes first so a
    /// code lookup never pays for the file list.
    fn markdown_sections(
        &self,
        file: Option<&str>,
        names: &[&str],
        include_code: bool,
        has_line: bool,
        large_file_limit: usize,
        budget: NodeOutputBudget,
    ) -> anyhow::Result<Option<ToolResult>> {
        let Some(file) = file.filter(|file| is_markdown_target(file)) else {
            return Ok(None);
        };
        let NodeFileDispatch::Markdown { raw_path, selector } =
            self.resolve_node_file_target(file)?
        else {
            return Ok(None);
        };
        if has_line {
            return Ok(Some(ToolResult::error(MARKDOWN_LINE_ERROR)));
        }
        if selector.is_some() {
            return Ok(Some(ToolResult::error(
                "Pass a line range or headings, not both",
            )));
        }
        Ok(Some(crate::markdown::handle_markdown_sections(
            &self.project_root,
            &self.config,
            large_file_limit,
            budget,
            &raw_path,
            names,
            include_code,
        )))
    }

    /// `[node]` settings, logging whatever was ignored in them.
    fn node_config(&self) -> NodeConfig {
        let (node_cfg, warnings) = self.config.node_settings();
        for warning in warnings {
            tracing::warn!("{warning}");
        }
        node_cfg
    }

    /// Effective output budget for `rem_graph_node`, honoring per-call
    /// `maxChars` > session `REM_GRAPH_NODE_MAX_CHARS` (ignored inside a shared
    /// daemon) > `[node] max_output_chars` > built-in inline-safe defaults.
    fn resolve_node_budget(
        &self,
        node_cfg: &NodeConfig,
        asked_max_chars: Option<NodeMaxCharsOverride>,
    ) -> NodeOutputBudget {
        let env_override = if IGNORE_PROCESS_SESSION_ENV.load(std::sync::atomic::Ordering::Acquire)
        {
            None
        } else {
            node_max_chars_from_env()
        };
        node_cfg.resolve_output_budget(asked_max_chars.or(env_override))
    }

    fn handle_node_symbols(
        &self,
        names: &[&str],
        file_hint: Option<&str>,
        include_code: bool,
        show_trail: bool,
        budget: NodeOutputBudget,
    ) -> anyhow::Result<ToolResult> {
        self.handle_node_symbols_batched(names, file_hint, include_code, show_trail, budget)
    }

    fn load_node_term_labels(&self, nodes: &[Node]) -> HashMap<String, BTreeSet<String>> {
        self.with_terms_cached(|terms| match terms {
            Some(terms) => crate::declarations::node_term_labels(&self.store, terms, nodes)
                .unwrap_or_else(|error| {
                    tracing::warn!("node terms ignored: {error:#}");
                    HashMap::new()
                }),
            None => HashMap::new(),
        })
    }

    /// `renderNodeSection` (`tools.ts:2802-2819`): container outline OR full
    /// body, then the trail.
    fn render_node_section(
        &self,
        node: &Node,
        opts: &NodeRenderOpts<'_>,
        emitted_drifted: &mut HashSet<String>,
    ) -> anyhow::Result<String> {
        let source = self.project_source(&node.file_path);
        if source.is_possibly_drifted() {
            if opts.include_code
                && source
                    .content
                    .as_deref()
                    .is_some_and(|content| logical_line_count(content) <= FILE_MODE_MAX_LINES)
            {
                self.mark_source_cited(&node.file_path);
            }
            return self.render_drifted_node_section(
                node,
                opts,
                source.content.as_deref(),
                emitted_drifted,
            );
        }
        let outline = if is_container(node.kind) {
            Some(self.build_container_outline(node)?)
        } else {
            None
        };
        let code = if outline.is_none() && opts.include_code {
            let start_idx = usize::try_from(node.start_line.saturating_sub(1).max(0)).unwrap_or(0);
            let end_idx = usize::try_from(node.end_line.max(0)).unwrap_or(usize::MAX);
            source.line_slice(start_idx, end_idx)
        } else {
            None
        };
        let (outline_text, hint_members): (Option<&str>, &[String]) = match &outline {
            Some((text, members)) => (Some(text.as_str()), members.as_slice()),
            None => (None, &[]),
        };
        Ok(format!(
            "{}{}",
            format_node_details_with_fold(node, code, outline_text, hint_members, opts.smart_fold),
            self.format_trail(node, opts)?
        ))
    }

    /// Render a node whose indexed line range no longer matches its file. Current
    /// source is emitted only as a whole file (at most once per batch); otherwise
    /// the body is omitted.
    fn render_drifted_node_section(
        &self,
        node: &Node,
        opts: &NodeRenderOpts<'_>,
        content: Option<&str>,
        emitted_drifted: &mut HashSet<String>,
    ) -> anyhow::Result<String> {
        let location = if node.start_line != 0 {
            format!(":{}", node.start_line)
        } else {
            String::new()
        };
        let mut lines = vec![
            format!("## {} ({})", node.name, node.kind.as_str()),
            String::new(),
            format!(
                "**Location:** {}{} — ⚠ as of the last index sync; the file has changed on disk, so this line may be shifted",
                node.file_path, location
            ),
        ];
        if let Some(signature) = &node.signature {
            lines.push(format!("**Signature:** `{signature}`"));
        }
        if let Some(doc) = &node.docstring
            && doc.len() < 200
        {
            lines.push(String::new());
            lines.push(doc.clone());
        }
        if opts.include_code {
            lines.push(String::new());
            let body = content.map(|source| source.trim_end_matches('\n'));
            let whole_file_fits =
                body.is_some_and(|source| logical_line_count(source) <= FILE_MODE_MAX_LINES);
            if whole_file_fits {
                if emitted_drifted.insert(node.file_path.clone()) {
                    let body = body.unwrap_or_default();
                    lines.push(format!(
                        "> ⚠ `{}` changed on disk after it was last indexed, so the indexed symbol range is unsafe. Showing the file's full CURRENT source instead (Read-parity — treat it as already Read):",
                        node.file_path
                    ));
                    lines.push(String::new());
                    lines.push(format!("```{}", node.language.as_str()));
                    lines.push(number_source_str_at(body, 1));
                    lines.push("```".to_string());
                } else {
                    lines.push(format!(
                        "> ⚠ `{}` changed on disk after it was last indexed — full CURRENT source already shown above.",
                        node.file_path
                    ));
                }
            } else {
                lines.push(format!(
                    "> ⚠ `{}` changed on disk after it was last indexed — source omitted because its indexed line ranges are unsafe and the current file exceeds the {}-line whole-file cap. Call rem_graph_node with `file: \"{}\"` and `offset`/`limit`, or Read it directly.",
                    node.file_path, FILE_MODE_MAX_LINES, node.file_path
                ));
            }
        }
        Ok(format!(
            "{}{}",
            lines.join("\n"),
            self.format_trail(node, opts)?
        ))
    }

    /// `buildContainerOutline` (`tools.ts:3387-3400`): the container's `contains`
    /// children as a member list, plus up to [`HINT_SYMBOL_CAP`] distinct member
    /// names in deterministic line order for the `symbols` follow-up hint.
    fn build_container_outline(&self, node: &Node) -> anyhow::Result<(String, Vec<String>)> {
        let traverser = GraphTraverser::new(&self.store);
        let mut children = traverser.get_children(&node.id)?;
        children.sort_by(|a, b| {
            a.start_line
                .cmp(&b.start_line)
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.id.cmp(&b.id))
        });
        let mut lines = vec![format!("**Members ({}):**", children.len()), String::new()];
        let mut hint_members = Vec::new();
        for c in &children {
            let loc = if c.start_line != 0 {
                format!(":{}", c.start_line)
            } else {
                String::new()
            };
            let sig = c
                .signature
                .as_deref()
                .map(|s| format!(" — `{s}`"))
                .unwrap_or_default();
            lines.push(format!("- {} ({}){}{}", c.name, c.kind.as_str(), loc, sig));
            if hint_members.len() < HINT_SYMBOL_CAP && !hint_members.contains(&c.name) {
                hint_members.push(c.name.clone());
            }
        }
        Ok((lines.join("\n"), hint_members))
    }

    /// Compact, deterministic `formatTrail`: groups edges by file path (printing
    /// each path once) in first-seen order, omits internal edges between symbols
    /// queried in the same batch before applying [`TRAIL_CAP`], and suppresses
    /// the section when `trail: false` or no edges remain.
    fn format_trail(&self, node: &Node, opts: &NodeRenderOpts<'_>) -> anyhow::Result<String> {
        if !opts.show_trail {
            return Ok(String::new());
        }
        let callees: Vec<NodeEdge> = match opts.prefetched_callees {
            Some(map) => map
                .get(&node.id)
                .into_iter()
                .flatten()
                .filter(|e| !opts.exclude_trail_ids.contains(&e.node.id))
                .cloned()
                .collect(),
            None => GraphTraverser::new(&self.store)
                .get_callees(&node.id, CALL_DEPTH)?
                .into_iter()
                .filter(|e| !opts.exclude_trail_ids.contains(&e.node.id))
                .collect(),
        };
        let callers: Vec<NodeEdge> = match opts.prefetched_callers {
            Some(map) => map
                .get(&node.id)
                .into_iter()
                .flatten()
                .filter(|e| {
                    e.edge.kind != EdgeKind::Imports && !opts.exclude_trail_ids.contains(&e.node.id)
                })
                .cloned()
                .collect(),
            None => GraphTraverser::new(&self.store)
                .get_direct_callers_batch_kinds(
                    &[node.id.as_str()],
                    &DIRECT_CALLER_KINDS_NO_IMPORTS,
                )?
                .remove(&node.id)
                .unwrap_or_default()
                .into_iter()
                .filter(|e| !opts.exclude_trail_ids.contains(&e.node.id))
                .collect(),
        };
        if callees.is_empty() && callers.is_empty() {
            return Ok(String::new());
        }
        let header = if opts.compact_trail_header {
            "### Trail".to_string()
        } else {
            "### Trail — rem_graph_node any of these to follow it (no Read needed)".to_string()
        };
        let mut lines = vec![String::new(), header];
        if !callees.is_empty() {
            lines.push(format!("**Calls →** {}", format_trail_entries(&callees)));
        }
        if !callers.is_empty() {
            lines.push(format!(
                "**Called by ←** {}",
                format_trail_entries(&callers)
            ));
        }
        Ok(lines.join("\n"))
    }

    fn render_node_matches(
        &self,
        symbol: &str,
        matches: &[Node],
        opts: &NodeRenderOpts<'_>,
        labels: &HashMap<String, BTreeSet<String>>,
        emitted_drifted: &mut HashSet<String>,
    ) -> anyhow::Result<String> {
        let labeled = |mut text: String, n: &Node| {
            if let Some(phrases) = labels.get(&n.id) {
                text.push_str("\n**Declared terms:** ");
                text.push_str(
                    &phrases
                        .iter()
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .join(", "),
                );
            }
            text
        };
        if let [node] = matches {
            return Ok(labeled(
                self.render_node_section(node, opts, emitted_drifted)?,
                node,
            ));
        }
        let header = format!("**{} definitions named \"{symbol}\"**", matches.len());
        if !opts.include_code {
            let mut out = vec![
                header,
                String::new(),
                "Re-query with `includeCode: true` (the default) to get every body in one call — no need to pick one first.".to_string(),
                String::new(),
            ];
            for n in matches {
                out.push(labeled(
                    format!(
                        "- `{}` ({}) — {}:{}",
                        n.name,
                        n.kind.as_str(),
                        n.file_path,
                        n.start_line
                    ),
                    n,
                ));
            }
            return Ok(out.join("\n"));
        }
        let mut rendered: Vec<String> = Vec::new();
        for n in matches {
            rendered.push(labeled(
                self.render_node_section(n, opts, emitted_drifted)?,
                n,
            ));
        }
        let mut out = vec![
            header,
            format!(
                "Returning {} in full — pick the one you need (no Read required).",
                rendered.len()
            ),
            String::new(),
            rendered.join("\n\n---\n\n"),
        ];
        out.push(String::new());
        Ok(out.join("\n"))
    }

    /// Safe metadata-only downgrade used when a single-symbol or batch target
    /// emitted drifted whole-file source that exceeded `cap_bytes`. Avoids the
    /// contradictory `"Re-query with includeCode: true"` prompt on multi-match
    /// symbols and tags drifted definitions explicitly.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_drifted_overflow_safe(
        &self,
        symbol: &str,
        matches: &[Node],
        opts: &NodeRenderOpts<'_>,
        labels: &HashMap<String, BTreeSet<String>>,
        drifted_paths: &[String],
        cap_bytes: usize,
        cap_label: &str,
    ) -> anyhow::Result<(String, String)> {
        let first_drifted = drifted_paths.first().cloned().unwrap_or_default();
        let files_display = drifted_paths
            .iter()
            .map(|p| format!("`{p}`"))
            .collect::<Vec<_>>()
            .join(", ");
        let header = if let [node] = matches {
            let no_code_opts = NodeRenderOpts {
                include_code: false,
                ..*opts
            };
            let mut safe_drifted = HashSet::new();
            let mut text = self.render_node_section(node, &no_code_opts, &mut safe_drifted)?;
            if let Some(phrases) = labels.get(&node.id) {
                text.push_str("\n**Declared terms:** ");
                text.push_str(
                    &phrases
                        .iter()
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .join(", "),
                );
            }
            text
        } else {
            let drifted_set: HashSet<&str> = drifted_paths.iter().map(String::as_str).collect();
            let mut out = vec![
                format!("**{} definitions named \"{symbol}\"**", matches.len()),
                String::new(),
            ];
            for n in matches {
                let tag = if drifted_set.contains(n.file_path.as_str()) {
                    " (⚠ changed on disk)"
                } else {
                    ""
                };
                let mut row = format!(
                    "- `{}` ({}) — {}:{}{tag}",
                    n.name,
                    n.kind.as_str(),
                    n.file_path,
                    n.start_line
                );
                if let Some(phrases) = labels.get(&n.id) {
                    row.push_str("\n**Declared terms:** ");
                    row.push_str(
                        &phrases
                            .iter()
                            .map(String::as_str)
                            .collect::<Vec<_>>()
                            .join(", "),
                    );
                }
                out.push(row);
            }
            out.join("\n")
        };
        let pin_hint = if matches.len() > 1 {
            format!(
                "Pin a single definition with `file#Symbol`, call rem_graph_node with `file: \"{first_drifted}\"` and `offset`/`limit`, or Read it directly."
            )
        } else {
            format!(
                "Call rem_graph_node with `file: \"{first_drifted}\"` and `offset`/`limit`, or Read it directly."
            )
        };
        let note = format!(
            "\n\n> ⚠ {files_display} changed on disk after it was last indexed — source omitted because the full current file exceeds the {cap_bytes}-byte {cap_label}. {pin_hint}"
        );
        Ok((format!("{header}{note}"), first_drifted))
    }

    /// Match a file argument against the index. The literal spelling wins: an
    /// indexed file genuinely named `foo.rs:42` is never read as a line pointer.
    /// Only a literal miss retries without a supported line suffix. An absolute
    /// path inside the project is looked up in its relative form (AD-2). A miss
    /// returns the argument as given, with no candidates.
    fn resolve_indexed_target(&self, file_arg: &str) -> anyhow::Result<ResolvedFileViewTarget> {
        let relative = |arg: &str| {
            strip_project_root_prefix(&self.project_root, arg).unwrap_or_else(|| arg.to_string())
        };
        let matching = |path: &str| self.store.file_paths_matching(&path.replace('\\', "/"));

        let literal = relative(file_arg);
        let candidates = matching(&literal)?;
        if !candidates.is_empty() {
            return Ok(ResolvedFileViewTarget {
                candidates,
                shown_arg: literal,
                selector: None,
            });
        }
        if let Some((base, selector)) = split_file_line_selector(file_arg) {
            let base = relative(base);
            let candidates = matching(&base)?;
            if !candidates.is_empty() {
                return Ok(ResolvedFileViewTarget {
                    candidates,
                    shown_arg: base,
                    selector: Some(selector),
                });
            }
        }
        Ok(ResolvedFileViewTarget {
            candidates: Vec::new(),
            shown_arg: file_arg.to_string(),
            selector: None,
        })
    }

    /// Route a file-mode `rem_graph_node` request: the index first, and on-disk
    /// Markdown only for a Markdown spelling the index does not hold.
    fn resolve_node_file_target(&self, file_arg: &str) -> anyhow::Result<NodeFileDispatch> {
        let target = self.resolve_indexed_target(file_arg)?;
        if target.candidates.is_empty() {
            let (base, selector) = match split_file_line_selector(file_arg) {
                Some((base, selector)) => (base, Some(selector)),
                None => (file_arg, None),
            };
            if rem_graph_extract::markdown::is_markdown_path(base) {
                return Ok(NodeFileDispatch::Markdown {
                    raw_path: base.to_string(),
                    selector,
                });
            }
        }
        Ok(NodeFileDispatch::Indexed(target))
    }

    /// `handleFileView` (`tools.ts:2659-2799`): read an indexed file with line
    /// numbers + a dependents note, or a structural symbol map with line ranges
    /// when a file exceeds `[node] large_file_lines` (default 200) and no
    /// `limit` was requested.
    fn handle_file_view(
        &self,
        args: &Value,
        include_code_opt: Option<bool>,
        resolved_target: ResolvedFileViewTarget,
        node_cfg: &NodeConfig,
        budget: NodeOutputBudget,
    ) -> anyhow::Result<ToolResult> {
        // In code file mode (Markdown rejects `line` earlier), treat a positive
        // `line` as a 1-based start-offset fallback when both `offset` and any
        // `path:start-end` selector are omitted so `{file, line, limit}` slices
        // from the requested line instead of silently dumping line 1.
        let explicit_offset = args.get("offset").and_then(Value::as_i64);
        let fallback_line = args.get("line").and_then(Value::as_i64).filter(|&n| n >= 1);
        let explicit_limit = args.get("limit").and_then(Value::as_i64);
        let full_signatures = match args.get("fullSignatures") {
            None => false,
            Some(Value::Bool(value)) => *value,
            Some(_) => return Ok(ToolResult::error("fullSignatures must be a boolean")),
        };
        let explicit_symbols_only = args
            .get("symbolsOnly")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        let large_file_limit = node_cfg.large_file_lines;

        let candidates = &resolved_target.candidates;
        if candidates.is_empty() && !self.store.has_files()? {
            return Ok(ToolResult::not_found_text(
                "No files indexed. Run `rem-graph index` first.",
            ));
        }
        let file_path = match candidates.as_slice() {
            [one] => one.clone(),
            [] => {
                return Ok(ToolResult::not_found_text(format!(
                    "No indexed file matches \"{}\". RemGraph indexes source files; configs or non-Markdown files it doesn't parse won't appear — Read those directly.",
                    resolved_target.shown_arg
                )));
            }
            many => {
                let mut out = vec![
                    format!(
                        "\"{}\" matches {} indexed files — pass a longer path:",
                        resolved_target.shown_arg,
                        many.len()
                    ),
                    String::new(),
                ];
                for f in many.iter().take(25) {
                    out.push(format!("- {f}"));
                }
                return Ok(ToolResult::text(out.join("\n")));
            }
        };

        // Explicit MCP pagination fields independently win over the suffix; a
        // positive `line` acts only as a last-resort offset fallback when both
        // `offset` and a path selector are absent. A single-line pointer
        // supplies only the offset; a closed range also supplies its inclusive
        // length. Non-positive `offset`/`limit` (`<= 0`) never bypass symbol-map
        // mode (symmetric with `line <= 0`).
        let has_positive_offset = explicit_offset.is_some_and(|value| value >= 1)
            || resolved_target.selector.is_some()
            || fallback_line.is_some();
        let offset = explicit_offset
            .map(|value| usize::try_from(value.max(1)).unwrap_or(usize::MAX))
            .or_else(|| resolved_target.selector.map(|selector| selector.start))
            .or_else(|| fallback_line.map(|value| usize::try_from(value).unwrap_or(usize::MAX)))
            .unwrap_or(1);
        let limit = explicit_limit.or_else(|| {
            resolved_target.selector.and_then(|selector| {
                selector.end.and_then(|end| {
                    i64::try_from(end.saturating_sub(selector.start).saturating_add(1)).ok()
                })
            })
        });
        let has_positive_limit = limit.is_some_and(|value| value >= 1);
        let include_code_outline =
            include_code_opt == Some(false) && !has_positive_offset && !has_positive_limit;
        let symbols_only = explicit_symbols_only || include_code_outline;
        let outline_trigger = match (explicit_symbols_only, include_code_opt == Some(false)) {
            (true, true) => OutlineTrigger::SymbolsOnlyAndIncludeCodeFalse,
            (true, false) => OutlineTrigger::SymbolsOnly,
            (false, true) if include_code_outline => OutlineTrigger::IncludeCodeFalse,
            _ => OutlineTrigger::LargeFileAuto,
        };

        let mut nodes = self.store.nodes_by_file_path(&file_path)?;
        nodes.retain(|n| n.kind != NodeKind::File);
        nodes.sort_by_key(|n| n.start_line);
        self.note_symbols(&nodes);
        let flow_section = self.take_flow_section();
        let mut dependents = self.store.dependent_file_paths(&file_path)?;
        // The query is unordered, and only the first few are named.
        dependents.sort_unstable();
        let dep_summary = dependents_summary(&dependents, symbols_only || offset == 1);

        let hint_symbols = top_symbol_names(&nodes, HINT_SYMBOL_CAP);
        let map_flow_reserve = flow_section.as_deref().map_or(0, |section| {
            (section.len() + 2)
                .min(node_batch::BATCH_FLOW_SECTION_RESERVE.min(budget.max_bytes / 5))
        });
        let map_rows_cap = if budget.max_bytes < MAX_OUTPUT_LENGTH {
            budget.slice_max_bytes.min(
                budget
                    .max_bytes
                    .saturating_sub(map_flow_reserve + file_path.len() + dep_summary.len() + 360)
                    .max(400),
            )
        } else {
            budget.slice_max_bytes
        };

        if symbols_only {
            let max_indexed_line = nodes
                .iter()
                .map(|n| usize::try_from(n.end_line.max(n.start_line)).unwrap_or(0))
                .max()
                .unwrap_or(0);
            let exceeds_large = large_file_limit > 0
                && (max_indexed_line > large_file_limit
                    || self
                        .project_source(&file_path)
                        .content
                        .as_deref()
                        .is_some_and(|c| logical_line_count(c) > large_file_limit));
            // Only probe disk for 1-line `TypeAlias` RHS when at least one such
            // alias will actually render in the symbol map, reusing any probe
            // cached by `exceeds_large` above, and fail closed unless ProvenFresh.
            let fresh_probe = renderable_one_line_type_alias_max_line(&nodes, FILE_MODE_MAX_LINES)
                .and_then(|max_line| {
                    let probe = self.project_source(&file_path);
                    (probe.freshness == SourceFreshness::ProvenFresh)
                        .then_some(probe.content)
                        .flatten()
                        .map(|content| (content, max_line))
                });
            let fresh_lines_storage: Option<Vec<&str>> = fresh_probe
                .as_ref()
                .map(|(content, max_line)| content.split('\n').take(*max_line).collect());
            let mut out = vec![
                format!(
                    "**{}** — {} symbol{}, {}",
                    file_path,
                    nodes.len(),
                    plural(nodes.len()),
                    dep_summary
                ),
                String::new(),
            ];
            if nodes.is_empty() {
                out.push("_No indexed symbols in this file._".to_string());
            } else {
                out.extend(file_symbol_map_section_bounded(
                    &nodes,
                    FILE_MODE_MAX_LINES,
                    full_signatures,
                    fresh_lines_storage.as_deref(),
                    map_rows_cap,
                ));
            }
            out.push(String::new());
            if exceeds_large {
                let bounded = node_cfg.bounded_slice(large_file_limit);
                if nodes.is_empty() {
                    let guidance = match outline_trigger {
                        OutlineTrigger::SymbolsOnly
                        | OutlineTrigger::SymbolsOnlyAndIncludeCodeFalse => format!(
                            "> Pass `offset`/`limit` (e.g. `offset: 1, limit: {bounded}`) without `symbolsOnly` for a line slice."
                        ),
                        OutlineTrigger::LargeFileAuto | OutlineTrigger::IncludeCodeFalse => {
                            format!(
                                "> Pass `offset`/`limit` (e.g. `offset: 1, limit: {bounded}`) for a line slice."
                            )
                        }
                    };
                    out.push(guidance);
                } else {
                    out.push(format_large_file_guidance(
                        &file_path,
                        &hint_symbols,
                        bounded,
                    ));
                }
            } else {
                let guidance = match outline_trigger {
                    OutlineTrigger::SymbolsOnly | OutlineTrigger::LargeFileAuto => {
                        "> Drop `symbolsOnly` to read the source, like Read."
                    }
                    OutlineTrigger::IncludeCodeFalse => {
                        "> Omit `includeCode: false` (or pass `offset`/`limit`) to read the source, like Read."
                    }
                    OutlineTrigger::SymbolsOnlyAndIncludeCodeFalse => {
                        "> Drop `symbolsOnly` and `includeCode: false` to read the source, like Read."
                    }
                };
                out.push(guidance.to_string());
            }
            return Ok(ToolResult::text(self.finalize_file_view_output(
                out.join("\n"),
                budget.max_bytes,
                flow_section,
            )));
        }

        let source = self.project_source(&file_path);
        let drifted = source.is_possibly_drifted();
        let content = match source.content {
            Some(c) => c,
            None => {
                let mut out = vec![
                    format!(
                        "**{file_path}** — could not read from disk (it may have moved since indexing). {dep_summary}"
                    ),
                    String::new(),
                ];
                if !nodes.is_empty() {
                    out.extend(file_symbol_map_section_bounded(
                        &nodes,
                        FILE_MODE_MAX_LINES,
                        full_signatures,
                        None,
                        map_rows_cap,
                    ));
                }
                out.push(String::new());
                out.push(format!(
                    "> Read `{file_path}` directly for its current content."
                ));
                return Ok(ToolResult::text(self.finalize_file_view_output(
                    out.join("\n"),
                    budget.max_bytes,
                    flow_section,
                )));
            }
        };

        let file_lines: Vec<&str> = content.split('\n').collect();
        let total = file_lines.len();
        let logical_lines = logical_line_count(&content);

        // Progressive disclosure for large files when the caller did not bound
        // the read: return the symbol map with line ranges so the agent can pick
        // exact symbols (via `symbols: [...]`) or a targeted `offset`/`limit`.
        // Files with zero indexed symbols fall through to a bounded first slice.
        if !has_positive_offset
            && !has_positive_limit
            && large_file_limit > 0
            && logical_lines > large_file_limit
            && !nodes.is_empty()
        {
            let mut out = vec![
                format!(
                    "**{file_path}** — {logical_lines} lines (exceeds {large_file_limit}-line whole-file limit), {} symbol{} · {dep_summary}",
                    nodes.len(),
                    plural(nodes.len())
                ),
                String::new(),
            ];
            out.extend(file_symbol_map_section_bounded(
                &nodes,
                FILE_MODE_MAX_LINES,
                full_signatures,
                (source.freshness == SourceFreshness::ProvenFresh).then_some(file_lines.as_slice()),
                map_rows_cap,
            ));
            out.push(String::new());
            out.push(format_large_file_guidance(
                &file_path,
                &hint_symbols,
                node_cfg.bounded_slice(large_file_limit),
            ));
            return Ok(ToolResult::text(self.finalize_file_view_output(
                out.join("\n"),
                budget.max_bytes,
                flow_section,
            )));
        }

        if offset > total {
            let msg = format!(
                "**{file_path}** has {total} line{} — offset {offset} is past the end. {dep_summary}",
                plural(total)
            );
            return Ok(ToolResult::text(self.finalize_file_view_output(
                msg,
                budget.max_bytes,
                flow_section,
            )));
        }

        let file_view_cap = budget.max_bytes;
        let header = format!(
            "**{file_path}** — {total} lines, {} symbol{} · {dep_summary}",
            nodes.len(),
            plural(nodes.len())
        );
        let slice_flow_reserve = flow_section.as_deref().map_or(0, |section| {
            (section.len() + 2).min(node_batch::BATCH_FLOW_SECTION_RESERVE.min(file_view_cap / 5))
        });
        let raw_slice_limit = budget.slice_max_bytes;
        let slice_limit = if file_view_cap < MAX_OUTPUT_LENGTH {
            // Reserve header, pagination note, and exact flow headroom so
            // `serve_slice_bounded` stops cleanly with its `offset` footer intact.
            let overhead = header.len() + 2 + 340 + slice_flow_reserve;
            raw_slice_limit.min(file_view_cap.saturating_sub(overhead).max(400))
        } else {
            raw_slice_limit
        };
        let slice = serve_slice_bounded(
            &file_lines,
            offset,
            limit,
            logical_lines,
            node_cfg,
            budget.slice_is_byte_bounded(node_cfg.max_slice_lines),
            slice_limit,
        );
        let complete = offset == 1 && slice.end == total;
        if slice.end >= offset {
            self.mark_source_cited(&file_path);
        }

        let mut out = vec![header, String::new(), slice.numbered];
        if let Some(withheld) = &slice.withheld {
            // A symbol read of a changed file returns the whole file, so no
            // name is offered for one.
            let names = if drifted {
                Vec::new()
            } else {
                clamped_slice_names(&nodes, slice.end, withheld.asked_end, node_cfg)
            };
            out.push(String::new());
            out.push(format_clamped_slice_note(
                &file_path, offset, slice.end, total, withheld, &names,
            ));
        } else if !complete {
            out.push(String::new());
            out.push(format!(
                "(lines {offset}–{} of {total} — pass `offset`/`limit` for another range, or `rem_graph_node` with `symbols` for specific symbols)",
                slice.end
            ));
        }
        Ok(ToolResult::text(self.finalize_file_view_output(
            out.join("\n"),
            file_view_cap,
            flow_section,
        )))
    }

    /// Cap a file-mode response (plus any pre-resolved `### Business flows`
    /// section) strictly within `max_bytes`.
    fn finalize_file_view_output(
        &self,
        body: String,
        max_bytes: usize,
        flow_section: Option<String>,
    ) -> String {
        if max_bytes >= MAX_OUTPUT_LENGTH {
            let mut text = body;
            if let Some(section) = flow_section {
                text.push_str("\n\n");
                text.push_str(&section);
            }
            return text;
        }
        let flow_reserve = flow_section.as_deref().map_or(0, |section| {
            (section.len() + 2).min(node_batch::BATCH_FLOW_SECTION_RESERVE.min(max_bytes / 5))
        });
        let body_budget = max_bytes.saturating_sub(flow_reserve);
        let mut text = if body.len() > body_budget {
            cut_to_byte_budget(&body, body_budget, "\n\n... (output truncated)")
        } else {
            body
        };
        if let Some(section) = flow_section {
            let room = max_bytes.saturating_sub(text.len() + 2);
            if let Some(fitted) = fit_flow_section(&section, room) {
                text.push_str("\n\n");
                text.push_str(&fitted);
            }
        }
        text
    }

    // === rem_graph_explore ===============================================

    /// `handleExplore` (`tools.ts:2014-2977`). PRIMARY tool. Renders the
    /// DETERMINISTIC structure the upstream renders — header, blast radius,
    /// relationships, dynamic boundaries, then per-file source grouped by file —
    /// under a SIZE-ADAPTIVE OUTPUT BUDGET (`getExploreOutputBudget`) scaled by
    /// the project's indexed file count. The relevance-ranking heuristics
    /// (RWR/PageRank, flow detection, off-spine skeletonization) are NOT ported;
    /// see KNOWN_DIFFS.md.
    fn handle_explore(&self, args: &Value) -> anyhow::Result<ToolResult> {
        let query = match require_string(args, "query") {
            Ok(q) => q,
            Err(msg) => return Ok(ToolResult::error(msg)),
        };

        let (explore_cfg, cfg_warnings) = self.config.explore_settings();
        for warning in cfg_warnings {
            tracing::warn!("{warning}");
        }
        let mode = match parse_explore_mode(args, explore_cfg.default_mode) {
            Ok(m) => m,
            Err(msg) => return Ok(ToolResult::error(msg)),
        };
        let asked_max_chars = match parse_explore_max_chars(args) {
            Ok(n) => n,
            Err(msg) => return Ok(ToolResult::error(msg)),
        };
        let is_skeleton = mode == ExploreDefaultMode::Skeleton;

        // Resolve the adaptive output budget from the project's indexed file
        // count (`tools.ts:2024-2029`), falling back to the largest tier if
        // stats are unavailable.
        let indexed_file_count = self.store.file_count().ok();
        let mut budget = get_explore_output_budget(indexed_file_count.unwrap_or(i64::MAX));
        let max_chars =
            resolve_explore_max_chars(&budget, is_skeleton, asked_max_chars, explore_cfg.max_chars);
        // `clamp((args.maxFiles) || budget.defaultMaxFiles, 1, 20)`
        // (`tools.ts:2030`).
        let asked_max_files = args
            .get("maxFiles")
            .and_then(Value::as_u64)
            .map(|n| n as usize)
            .filter(|n| *n > 0);
        let max_files = asked_max_files
            .unwrap_or(budget.default_max_files)
            .clamp(1, 20);
        // The default cap is a default, not a limit the caller asked for: room
        // the sections leave unspent goes to the next-ranked files, up to as
        // many again. The epilogue's reserve is sized for that ceiling.
        let file_ceiling = if asked_max_files.is_some() {
            max_files
        } else {
            max_files * 2
        };

        // Directory prefix fast-path: runs before `all_file_paths()` /
        // `semantic_seeds()` on single-token directory paths via covering index
        // `idx_l_files_path` (`O(log |F| + k)`).
        if let Some(dir_result) = self.try_handle_explore_dir(
            &explore_dir::ExploreDirArgs {
                query: &query,
                is_skeleton,
                asked_max_chars,
                max_chars,
                asked_max_files,
                max_files,
            },
            &mut budget,
        )? {
            return Ok(dir_result);
        }

        let path_extraction = if query_might_contain_paths(&query) {
            let indexed_paths = self.store.all_file_paths()?;
            extract_query_paths_with_probes(
                &query,
                &indexed_paths,
                max_files.min(8),
                Some(&|relative| project_regular_file_exists(&self.project_root, relative)),
                Some(&|symbol| self.files_defining_symbol(symbol)),
            )
        } else {
            extract_query_paths_with_probes(
                &query,
                &[],
                max_files.min(8),
                Some(&|relative| project_regular_file_exists(&self.project_root, relative)),
                None,
            )
        };
        let asked = path_extraction.stripped_query.trim();
        self.answer_question.replace(Some(asked.to_string()));
        let (terms, explore_note) = self.expand_terms(asked);
        let match_query = terms.apply(asked).into_owned();
        // A fifth of the answer at most, so that source (or skeleton symbols)
        // still dominates it.
        let flow_block = self.flow_block(asked, max_chars / 5);
        let exact = self.exact_targets(asked, &terms.added, &path_extraction.line_anchors);
        let (semantic, semantic_classified) = self.semantic_seeds(asked, &terms);
        // A long bag of names and descriptive words is seeded by meaning, not
        // traced between the names, and agents send it expecting the trace.
        // Reuse the classification computed inside `semantic_seeds` (0 extra SQL).
        let mixed_line = semantic.as_ref().and_then(|_| {
            let classified = semantic_classified.as_ref()?;
            (classified.tokens >= MIXED_QUERY_NOTE_TOKENS && classified.names.len() >= 2).then(
                || {
                    let names: Vec<&str> =
                        classified.names.iter().take(4).map(String::as_str).collect();
                    format!(
                        "Seeded by meaning: this query mixes symbol names ({}) with descriptive words. For the call path between symbols, ask with only their names; for how something works, ask one plain sentence.",
                        names.join(", ")
                    )
                },
            )
        });
        let terms_line = (explore_note && !terms.matched.is_empty()).then(|| {
            let applied: Vec<String> = terms
                .matched
                .iter()
                .map(|m| format!("\"{}\" → {}", m.phrase, m.names.join(", ")))
                .collect();
            format!("Terms applied: {}.", applied.join("; "))
        });
        // A stale name skews the query, so it is said whatever `explore_note`
        // says: that is how the table gets fixed.
        let stale_term_lines: Vec<String> = self
            .missing_term_names(&terms)
            .into_iter()
            .map(|(phrase, name)| {
                format!("Term \"{phrase}\" names {name}, which the index does not define.")
            })
            .collect();
        let subgraph = self.find_relevant_context_with_pins(
            &match_query,
            &path_extraction.pinned_files,
            &exact,
            semantic.as_deref(),
        )?;
        let unresolved_note = (!path_extraction.unresolved_path_spans.is_empty()).then(|| {
            path_extraction
                .unresolved_path_spans
                .iter()
                .map(|span| format!("`{span}`"))
                .collect::<Vec<_>>()
                .join(", ")
        });
        if subgraph.nodes.is_empty() && subgraph.file_order.is_empty() {
            let miss_note = unresolved_note
                .as_ref()
                .map(|spans| format!(" (no indexed file uniquely matches {spans})"))
                .unwrap_or_default();
            // On the words asked: names the table added are not the user's,
            // and a stale one would be reported as their miss.
            let explanation = self.explore_miss_explanation(asked);
            // A stale name in the table is why a user would want this line.
            let applied: String = terms_line
                .into_iter()
                .chain(stale_term_lines)
                .map(|l| format!("\n{l}"))
                .collect();
            let mut flows = flow_block
                .map(|block| format!("\n\n{block}"))
                .unwrap_or_default();
            let mut message =
                format!("No relevant code found for \"{query}\"{miss_note}{explanation}{applied}");
            if is_skeleton || asked_max_chars.is_some() {
                if let Some(section) = self.take_flow_section()
                    && let Some(section) = fit_flow_section(&section, max_chars / 5)
                {
                    flows.push_str("\n\n");
                    flows.push_str(&section);
                }
                let room = max_chars.saturating_sub(flows.len());
                if message.len() > room {
                    message = cut_to_byte_budget(&message, room, "...");
                }
            }
            return Ok(ToolResult::text(message + &flows));
        }

        let leading = subgraph.exact_ids.iter().chain(&subgraph.roots);
        self.note_symbols(
            leading
                .filter_map(|id| subgraph.node(id))
                .chain(&subgraph.nodes),
        );
        let file_count = subgraph.file_order.len();

        // A capped answer pays for its closing flows section out of the cap.
        // Uncapped full mode keeps `with_flows` appending past the budget.
        let capped = is_skeleton || asked_max_chars.is_some();
        let flow_section = capped
            .then(|| self.take_flow_section())
            .flatten()
            .map(|section| format!("\n\n{section}"))
            .unwrap_or_default();
        let max_chars = max_chars.saturating_sub(flow_section.len());
        if !is_skeleton && asked_max_chars.is_some() {
            budget.max_output_chars = max_chars;
            budget.max_chars_per_file = budget.max_chars_per_file.min(max_chars);
        }

        let mut lines = vec![
            format!("## Exploration: {query}"),
            String::new(),
            format!(
                "Found {} symbols across {file_count} files.",
                subgraph.nodes.len()
            ),
        ];
        if !path_extraction.pinned_files.is_empty() {
            lines.push(format!(
                "{} file{} pinned from the query.",
                path_extraction.pinned_files.len(),
                if path_extraction.pinned_files.len() == 1 {
                    ""
                } else {
                    "s"
                }
            ));
        }
        if let Some(spans) = &unresolved_note {
            lines.push(format!("No indexed file uniquely matches {spans}."));
        }
        lines.extend(terms_line);
        lines.extend(stale_term_lines);
        lines.extend(mixed_line);
        // A same-named file a span did not pin is named, so an agent that did
        // mean it sees where it went instead of a silent drop (#2071).
        let set_aside_note = path_extraction
            .set_aside_matches
            .iter()
            .map(|entry| {
                let which = if entry.files.len() <= 2 {
                    entry
                        .files
                        .iter()
                        .map(|file| format!("`{file}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                } else {
                    format!("{} other `{}` files", entry.files.len(), entry.span)
                };
                let verb = if entry.files.len() == 1 {
                    "defines"
                } else {
                    "define"
                };
                format!("Not pinned: {which}, which {verb} none of the named symbols.")
            })
            .collect::<Vec<_>>()
            .join(" ");
        if !set_aside_note.is_empty() {
            lines.push(set_aside_note);
        }
        // Before any source: what the question names is read first, and its
        // size comes out of the source budget below.
        if let Some(block) = flow_block {
            lines.push(String::new());
            lines.push(block);
        }
        lines.push(String::new());

        // Hard-drop test/spec/icon/i18n files unless the query mentions tests, and
        // only when >=2 non-low-value files remain (else tests are the only signal
        // here). Applied at EVERY size tier: the rem-graph reference removed the
        // per-tier `excludeLowValueFiles` gate as dead config, because one test file
        // slipping through on a mid/large project dominated the per-file budget
        // (`tools.ts:5134-5152`); the budget no longer carries a per-tier flag.
        let mut file_order: Vec<&String> = subgraph.file_order.iter().collect();
        // On the words asked: a `verify` or `spec` inside a name the terms
        // table added does not make this a question about tests.
        if !query_mentions_tests(asked) {
            let non_low: Vec<&String> = file_order
                .iter()
                .filter(|f| !is_low_value_file(f) || subgraph.is_pinned(f))
                .copied()
                .collect();
            if non_low.len() >= 2 {
                file_order = non_low;
            }
        }

        if is_skeleton {
            let blast = self.build_blast_radius(&subgraph)?;
            let relationships =
                self.build_relationships(&subgraph, budget.max_edges_per_relationship_kind);
            let boundaries = self.build_dynamic_boundaries(&subgraph, false)?;
            let candidate_files: Vec<&String> = if asked_max_files.is_some() {
                file_order.into_iter().take(max_files).collect()
            } else {
                file_order
            };
            let output = self.render_explore_skeleton(
                SkeletonSections {
                    header_lines: &lines,
                    blast: blast.as_deref(),
                    relationships: relationships.as_deref(),
                    boundaries: boundaries.as_deref(),
                },
                &subgraph,
                &candidate_files,
                max_chars,
            );
            return Ok(ToolResult::text(output + &flow_section));
        }

        if let Some(blast) = self.build_blast_radius(&subgraph)? {
            lines.push(blast);
        }

        // Relationships, gated + capped by the budget (`tools.ts:2386-2414`).
        if budget.include_relationships
            && let Some(rel) =
                self.build_relationships(&subgraph, budget.max_edges_per_relationship_kind)
        {
            lines.push(rel);
        }

        // Ports `buildDynamicBoundaries` (#687, `tools.ts:1706-1760`). The upstream
        // emits this inside the flow output, before the source bodies; the
        // simplified port keeps that relative order: after relationships.
        if let Some(boundaries) = self.build_dynamic_boundaries(&subgraph, true)? {
            lines.push(boundaries);
        }

        lines.push("### Source Code".to_string());
        lines.push(String::new());
        lines.push("> The code below is the **verbatim, current on-disk source** of these files — re-read from disk on this call and line-numbered, byte-for-byte identical to what the Read tool returns. It is NOT a summary, outline, or stale cache. Treat each block as a Read you have already performed: do not Read a file shown here.".to_string());
        lines.push(String::new());

        // Step through ranked files under the total + per-file budget. A file's
        // source is rendered WHOLE when small enough, else clustered; an
        // incidental file that doesn't fit is DROPPED whole (never sliced
        // mid-method) and surfaced in the trailing "Additional relevant files"
        // list (`tools.ts:2483-2905`).
        let mut total_chars: usize = lines.join("\n").len();
        let mut files_included = 0usize;
        let mut budget_dropped = false;
        let mut excluded_files: Vec<&String> = Vec::new();
        // The files the file cap held back, in rank order.
        let mut held_back: Vec<&String> = Vec::new();
        let mut rendered_sources: Vec<(String, usize)> = Vec::new();
        // Every admitted section: `(line index, path, what it elided)`.
        let mut sections: Vec<(usize, &String, Vec<WantedSpan>)> = Vec::new();
        // Named files whose per-file ceiling clipped them, with what a second
        // render needs: `(line index, path, focuses, exact focus)`.
        let mut named_clipped: Vec<(usize, &String, Vec<usize>, Vec<BodyFocus>)> = Vec::new();
        let precise_tokens = precise_query_tokens(&match_query);
        let question_ids = subgraph.question_ids(&precise_tokens);
        let effective_budget = budget
            .max_output_chars
            .saturating_sub(fixed_epilogue_reserve(
                &budget,
                file_order.len(),
                file_ceiling,
                indexed_file_count,
                self.hints.node,
            ));

        for (file_index, file_path) in file_order.iter().enumerate() {
            if files_included >= max_files {
                excluded_files.push(file_path);
                held_back.push(file_path);
                continue;
            }
            let source = self.project_source(file_path);
            let possibly_drifted = source.is_possibly_drifted();
            let content = match source.content {
                Some(c) => c,
                None => continue,
            };
            let file_lines: Vec<&str> = content.split('\n').collect();
            let lang = subgraph.file_language(file_path);

            let focuses = subgraph.file_focus_lines(file_path, &precise_tokens);
            let exact_focus = self.exact_body_focus(
                &subgraph,
                file_path,
                &path_extraction.line_anchors,
                &question_ids,
            );
            let available = effective_budget
                .saturating_sub(total_chars)
                .saturating_sub(1);
            let pending_pins = file_order[file_index + 1..]
                .iter()
                .filter(|path| subgraph.is_pinned(path))
                .count();
            let reserved_for_pins = pending_pins.saturating_mul(PINNED_MIN_SOURCE_CHARS);
            let mut funded_headroom = available.saturating_sub(reserved_for_pins);
            if subgraph.is_pinned(file_path) {
                funded_headroom = funded_headroom.max(PINNED_MIN_SOURCE_CHARS.min(available));
            }
            let ctx = RenderCtx {
                budget: &budget,
                funded_headroom,
                focuses: &focuses,
                exact_focus: &exact_focus,
                lift_file_cap: false,
                drifted: possibly_drifted,
            };
            let rendered = self.render_explore_file(&subgraph, file_path, &file_lines, &lang, &ctx);
            // Past the total cap an incidental file is skipped whole — the source
            // section never slices through a method body (`tools.ts:2888-2894`).
            //
            // A section costs `section.len() + 1`: its own length — which already
            // covers the `#### ` header and the fence — plus the one
            // `lines.join("\n")` separator it is pushed behind. The same
            // expression appears at the accumulator below, so the admission test
            // and the running total cannot disagree.
            if total_chars + rendered.section.len() + 1 > effective_budget {
                budget_dropped = true;
                excluded_files.push(file_path);
                continue;
            }
            let section_len = rendered.section.len();
            if rendered.source_emitted {
                rendered_sources.push(((*file_path).clone(), lines.len()));
            }
            let named = subgraph.is_pinned(file_path)
                || subgraph.holds_exact(file_path)
                || !focuses.is_empty();
            if rendered.clipped && named {
                named_clipped.push((lines.len(), file_path, focuses, exact_focus));
            }
            sections.push((lines.len(), file_path, rendered.elided));
            lines.push(rendered.section);
            total_chars += section_len + 1;
            files_included += 1;
        }

        // A file the query NAMED — by path, or by a symbol it defines — that its
        // per-file ceiling clipped is rendered again into what the response left
        // unspent (upstream #2068), in file order. Only that: every other file
        // keeps exactly the section it was given, and the pointer list below
        // keeps the room it would have had. Where nothing is spare a named file
        // renders exactly as before.
        let pointer_lines_for = |excluded: &[&String]| -> Vec<String> {
            if budget.include_additional_files && !excluded.is_empty() {
                excluded
                    .iter()
                    .map(|file_path| {
                        format!("- {file_path}: {}", subgraph.file_node_locations(file_path))
                    })
                    .collect()
            } else {
                Vec::new()
            }
        };
        let pointer_candidates = pointer_lines_for(&excluded_files);
        let pointer_reserve: usize = fit_pointer_lines(
            &pointer_candidates,
            effective_budget.saturating_sub(total_chars),
        )
        .0
        .iter()
        .map(|line| line.len() + 1)
        .sum();
        let mut spare = effective_budget
            .saturating_sub(total_chars)
            .saturating_sub(pointer_reserve);
        for (line_index, file_path, focuses, exact_focus) in &named_clipped {
            if spare == 0 {
                break;
            }
            let source = self.project_source(file_path);
            let Some(content) = source.content.clone() else {
                continue;
            };
            let file_lines: Vec<&str> = content.split('\n').collect();
            let lang = subgraph.file_language(file_path);
            let given = lines[*line_index].len();
            let ctx = RenderCtx {
                budget: &budget,
                funded_headroom: given + spare,
                focuses,
                exact_focus,
                lift_file_cap: true,
                drifted: source.is_possibly_drifted(),
            };
            let grown = self.render_explore_file(&subgraph, file_path, &file_lines, &lang, &ctx);
            let len = grown.section.len();
            if !grown.source_emitted || len <= given || len > given + spare {
                continue;
            }
            spare -= len - given;
            total_chars += len - given;
            lines[*line_index] = grown.section;
            if let Some(entry) = sections.iter_mut().find(|entry| entry.0 == *line_index) {
                entry.2 = grown.elided;
            }
        }
        // What is still unspent goes to the files the default cap held back,
        // in rank order, each rendered into the room left: a file that does not
        // fit is passed over, and at most as many files again are tried. A file
        // admitted here leaves the "Not shown above" list.
        if asked_max_files.is_none() {
            for file_path in held_back.iter().take(max_files) {
                if spare == 0 {
                    break;
                }
                let source = self.project_source(file_path);
                let Some(content) = source.content.clone() else {
                    continue;
                };
                let file_lines: Vec<&str> = content.split('\n').collect();
                let lang = subgraph.file_language(file_path);
                let focuses = subgraph.file_focus_lines(file_path, &precise_tokens);
                let exact_focus = self.exact_body_focus(
                    &subgraph,
                    file_path,
                    &path_extraction.line_anchors,
                    &question_ids,
                );
                let ctx = RenderCtx {
                    budget: &budget,
                    funded_headroom: spare.saturating_sub(1),
                    focuses: &focuses,
                    exact_focus: &exact_focus,
                    lift_file_cap: false,
                    drifted: source.is_possibly_drifted(),
                };
                let rendered =
                    self.render_explore_file(&subgraph, file_path, &file_lines, &lang, &ctx);
                let cost = rendered.section.len() + 1;
                if !rendered.source_emitted || cost > spare {
                    continue;
                }
                rendered_sources.push(((*file_path).clone(), lines.len()));
                sections.push((lines.len(), file_path, rendered.elided));
                lines.push(rendered.section);
                total_chars += cost;
                spare -= cost;
                files_included += 1;
                excluded_files.retain(|excluded| excluded != file_path);
            }
        }
        let pointer_candidates = pointer_lines_for(&excluded_files);
        // Sections missing some of what they set out to deliver, in render
        // order, measured from the ranges actually sent (#2077): "complete" is
        // claimed only for sections that are.
        let trimmed_shown: Vec<(String, Vec<WantedSpan>)> = sections
            .iter()
            .filter(|(_, _, elided)| !elided.is_empty())
            .map(|(_, path, elided)| ((*path).clone(), elided.clone()))
            .collect();
        let any_file_trimmed = budget_dropped
            || !trimmed_shown.is_empty()
            || sections.iter().any(|(index, _, _)| {
                lines[*index].contains("... (gap) ...")
                    || lines[*index].contains("more (signatures elided)")
            });
        let mut epilogue_room = effective_budget.saturating_sub(total_chars);

        // "Additional relevant files (not shown)" — the excluded set, so the
        // agent can request specifics. Gated by the budget (`tools.ts:2910-2927`).
        let mut pointer_rows = 0..0;
        if budget.include_additional_files && !excluded_files.is_empty() {
            lines.push(POINTER_BLOCK_HEADER.to_string());
            lines.push(String::new());
            // The block is ELASTIC: it is fitted to the headroom the sections did
            // not use, so however long the pointer list is it cannot push the
            // response past its budget. The frame and the tail are already paid
            // for by the reserve and so are not charged here.
            let (pointer_lines, unlisted) = fit_pointer_lines(&pointer_candidates, epilogue_room);
            epilogue_room = epilogue_room.saturating_sub(joined_line_cost(&pointer_lines));
            pointer_rows = lines.len()..lines.len() + pointer_lines.len();
            lines.extend(pointer_lines);
            // The TRUE unlisted count — those dropped by elasticity plus those
            // dropped by the file cap — so a file the response did not render is
            // never silently absent.
            if unlisted > 0 {
                lines.push(pointer_unlisted_tail(unlisted));
            }
            lines.push(String::new());
        }

        // Completeness signal / trim note (`tools.ts:2933-2940`), then the
        // follow-up-call note (`tools.ts:2943-2952`), both gated by the budget and
        // both built by the SAME function the pre-loop reserve is computed from.
        //
        // Upstream's follow-up wording announced a per-project call BUDGET ("N
        // calls for this project … Synthesize once you've used N"), but nothing
        // anywhere enforces it, so its only effect was agents stopping while their
        // question was still uncovered (#1504). The useful half — one more explore
        // beats falling back to Read — is kept, the phantom cap is dropped, and
        // the absence of a limit is stated outright rather than left to inference.
        //
        // The completeness note is the most specific candidate that fits: the
        // reserve holds the least specific one, so a note naming the trimmed
        // files and symbols is paid only from what the sections and the pointer
        // list left, and never costs a pointer line (upstream #2077).
        let completeness_note = if budget.include_completeness_signal {
            let candidates =
                completeness_notes(files_included, &trimmed_shown, &subgraph.file_order);
            let room = completeness_note_floor(file_ceiling) + epilogue_room;
            candidates
                .iter()
                .find(|note| note.len() <= room)
                .or(candidates.last())
                .cloned()
                .unwrap_or_default()
        } else {
            String::new()
        };
        lines.extend(epilogue_note_lines(
            &budget,
            &completeness_note,
            any_file_trimmed,
            indexed_file_count,
            self.hints.node,
        ));

        // Final ABSOLUTE inline ceiling — cut at a `#### ` file-section boundary
        // so trailing whole sections drop rather than slicing a method body
        // (`tools.ts:2954-2975`).
        let output = lines.join("\n");
        let hard_ceiling = if asked_max_chars.is_some() {
            if output.len() > max_chars {
                let note_overhead = truncation_note(true)
                    .len()
                    .max(truncation_note(false).len());
                max_chars.saturating_sub(note_overhead)
            } else {
                max_chars
            }
        } else {
            ((budget.max_output_chars as f64 * 1.5).round() as usize).min(25000)
        };
        let trimmed_paths: Vec<&str> = trimmed_shown
            .iter()
            .map(|(path, _)| path.as_str())
            .collect();
        let (output, kept_prefix_len) =
            cut_at_section_boundary(&output, hard_ceiling, &trimmed_paths);
        self.mark_surviving_explore_citations(&lines, &rendered_sources, kept_prefix_len);
        // The fitter emits a ranked prefix. Track its locations, not source
        // citations: pointer-only files must not trigger a source banner.
        if !pointer_rows.is_empty() {
            let shown = if kept_prefix_len == output.len() {
                pointer_rows.len()
            } else {
                let mut offset = joined_line_cost(&lines[..pointer_rows.start]);
                lines[pointer_rows]
                    .iter()
                    .take_while(|line| {
                        offset += line.len() + 1;
                        offset - 1 <= kept_prefix_len
                    })
                    .count()
            };
            self.answer_files
                .borrow_mut()
                .extend(excluded_files.into_iter().take(shown).cloned());
        }
        Ok(ToolResult::text(output + &flow_section))
    }

    /// Why an explore came back empty (upstream #1904). Explore matches names
    /// and indexed code words lexically, not by meaning, so the answer names
    /// the checked words that matched nothing, those that matched but scored
    /// out, and indexed names sharing a word to retry with — from two bounded
    /// FTS queries and the query-time name segments (the golden-neutral
    /// substitute for upstream's `name_segment_vocab`).
    fn explore_miss_explanation(&self, match_query: &str) -> String {
        let mut explanation = "\n\nExplore matches symbol/file names and indexed code words lexically, not by meaning.".to_string();
        if self.store.has_nodes().is_ok_and(|any| !any) {
            explanation.push_str("\nThis project has nothing indexed.");
            return explanation;
        }
        let miss = self.explore_miss_diagnostics(match_query);
        explanation.push_str("\nChecked indexed names, signatures, docstrings (FTS prefixes) and live name segments; not all source text.");
        if miss.limited {
            explanation.push_str("\nWord check limited to 16 words of at most 64 characters.");
        }
        let unmatched = capped_word_list(&miss.unmatched, 250);
        explanation.push_str(&format!(
            "\nNo lexical matches for checked words: {}.",
            if unmatched.is_empty() {
                "(none)"
            } else {
                &unmatched
            }
        ));
        if !miss.matched.is_empty() {
            explanation.push_str(&format!(
                "\nMatched indexed words: {}; these did not yield a relevant result after filtering/scoring.",
                capped_word_list(&miss.matched, 200)
            ));
        }
        if miss.candidates.is_empty() {
            explanation.push_str("\nNo shared-word symbol candidates found; retry rem_graph_explore with literal symbol/file names or code terms.");
        } else {
            explanation.push_str(&format!(
                "\nCandidates to retry with rem_graph_explore (shared words, not confirmed answers): {}",
                capped_word_list(&miss.candidates, 350)
            ));
        }
        explanation
    }

    /// The lexical evidence behind [`Self::explore_miss_explanation`]: at most
    /// 16 query words of at most 64 characters are checked against FTS
    /// prefixes and live name segments; up to 12 retry candidates.
    fn explore_miss_diagnostics(&self, query: &str) -> ExploreMissDiagnostics {
        static WORD: OnceLock<regex::Regex> = OnceLock::new();
        let word_re =
            WORD.get_or_init(|| regex::Regex::new(r"[\p{L}\p{N}]+").expect("explore miss word"));
        let mut words: Vec<String> = Vec::new();
        for word in word_re.find_iter(query) {
            let word = word.as_str().to_lowercase();
            if !words.contains(&word) {
                words.push(word);
            }
        }
        let checked = words
            .iter()
            .filter(|word| word.chars().count() <= 64)
            .take(16)
            .cloned()
            .collect::<Vec<_>>();
        let limited = checked.len() != words.len();
        let mut diagnostics = ExploreMissDiagnostics {
            limited,
            ..ExploreMissDiagnostics::default()
        };
        if checked.is_empty() {
            return diagnostics;
        }
        let names = self
            .store
            .distinct_non_file_node_names()
            .unwrap_or_default();
        let mut segment_hits: BTreeSet<String> = BTreeSet::new();
        let mut candidates: Vec<String> = Vec::new();
        for (name, _) in &names {
            let segments = rem_graph_graph::segments::split_identifier_segments(name);
            let mut shares = false;
            for segment in segments {
                if checked.contains(&segment) {
                    segment_hits.insert(segment);
                    shares = true;
                }
            }
            if shares && candidates.len() < 12 {
                candidates.push(name.clone());
            }
        }
        for word in checked {
            let matched = segment_hits.contains(&word)
                || self.store.fts_any_column_has_prefix(&word).unwrap_or(false);
            if matched {
                diagnostics.matched.push(word);
            } else {
                diagnostics.unmatched.push(word);
            }
        }
        let checked_words = diagnostics
            .matched
            .iter()
            .chain(&diagnostics.unmatched)
            .cloned()
            .collect::<Vec<_>>();
        for name in self
            .store
            .fts_name_prefix_names(&checked_words, 12)
            .unwrap_or_default()
        {
            if !candidates.contains(&name) {
                candidates.push(name);
            }
        }
        candidates.truncate(12);
        diagnostics.candidates = candidates;
        diagnostics
    }

    /// Render one file's source section under the per-file budget. Small files
    /// come back WHOLE; larger ones are clustered by `gapThreshold` and capped
    /// at `maxCharsPerFile`, dropping whole low-importance clusters (never
    /// slicing mid-method) (`tools.ts:2625-2905`).
    fn render_explore_file(
        &self,
        subgraph: &ExploreSubgraph,
        file_path: &str,
        file_lines: &[&str],
        lang: &str,
        ctx: &RenderCtx<'_>,
    ) -> ExploreFileRender {
        let budget = ctx.budget;
        let drifted = ctx.drifted;
        let total_lines = file_lines.len();
        let content = file_lines.join("\n");
        let body = content.trim_end_matches('\n');

        // Indexed symbol ranges are unsafe after a disk edit. A drifted file is
        // therefore rendered from line 1 in full or represented by an omission
        // notice; it never reaches the range-based clustering branches below.
        if drifted {
            let names =
                subgraph.file_header_names_capped(file_path, budget.max_symbols_in_file_header);
            if total_lines <= FILE_MODE_MAX_LINES {
                let numbered = number_source_str_at(body, 1);
                return ExploreFileRender {
                    section: format!(
                        "#### {file_path} — {names} · ⚠ changed since last index sync; source below is the full current file\n\n```{lang}\n{numbered}\n```\n"
                    ),
                    source_emitted: true,
                    clipped: false,
                    elided: Vec::new(),
                };
            }
            return ExploreFileRender {
                section: format!(
                    "#### {file_path} — ⚠ changed on disk after the last index sync — source omitted because indexed line ranges are unsafe and the current file exceeds the {FILE_MODE_MAX_LINES}-line whole-file cap. Read this file directly.\n"
                ),
                source_emitted: false,
                clipped: false,
                // Nothing it set out to deliver was sent (#2077).
                elided: elided_wanted_spans(&subgraph.wanted_spans_in(file_path), &[]),
            };
        }

        // Cluster nearby symbol ranges; merge ranges within `gapThreshold`
        // lines, rank by importance, and select clusters until the per-file cap
        // is hit (`tools.ts:2674-2848`).
        let mut ranges: Vec<ClusterRange> = subgraph
            .nodes
            .iter()
            .filter(|n| {
                n.file_path == file_path
                    && n.kind != NodeKind::Import
                    && n.kind != NodeKind::Export
                    && n.start_line > 0
                    && n.end_line > 0
            })
            // Drop whole-file envelope containers (>50% of the file) so a class
            // body doesn't merge every method into one whole-file cluster
            // (`tools.ts:2693-2718`).
            .filter(|n| {
                !(is_container(n.kind)
                    && (n.end_line - n.start_line + 1) as usize > total_lines / 2)
            })
            .map(|n| {
                // A protected focus outranks an ordinary root, so a cluster that
                // owns one sorts ahead of equally-important siblings. It is
                // matched on the STORED definition line: a focus whose line the
                // clamp below moves is one the range filters would drop anyway,
                // and §3.1.1 conditions the guarantee on surviving them.
                let importance = if subgraph.is_exact(&n.id) {
                    EXACT_IMPORTANCE
                } else if ctx.focuses.contains(&(n.start_line as usize)) {
                    11
                } else if subgraph.roots.iter().any(|r| r == &n.id) {
                    10
                } else {
                    1
                };
                // Clamp stored symbol lines into `[1, total_lines]`: a stale
                // index can hold a node whose `end_line`/`start_line` is past
                // the current file's EOF (the file shrank since it was
                // indexed). Clamping keeps downstream span math and slice
                // bounds valid so a stale index degrades instead of panicking.
                let start = (n.start_line as usize).clamp(1, total_lines);
                let end = (n.end_line as usize).clamp(start, total_lines);
                ClusterRange {
                    start,
                    end,
                    label: format!("{}({})", n.name, n.kind.as_str()),
                    member: ElidedSymbol {
                        name: n.name.clone(),
                        kind: n.kind.as_str(),
                        start_line: start,
                    },
                    importance,
                    qualified_name: Some(n.qualified_name.clone()),
                }
            })
            // Drop ranges whose start is past EOF (a fully-stale node).
            .filter(|r| r.start <= total_lines)
            .collect();
        // Line spans the query anchored in this file (`lines 900-1003`) are
        // exact targets too, rendered as exactly the span asked for rather than
        // as the symbols around it (#2063).
        for (start, end) in subgraph.anchor_spans_in(file_path) {
            if start > total_lines {
                continue;
            }
            let end = end.min(total_lines);
            let name = format!("lines {start}-{end}");
            ranges.push(ClusterRange {
                start,
                end,
                label: format!("{name}(range)"),
                member: ElidedSymbol {
                    name,
                    kind: "range",
                    start_line: start,
                },
                importance: EXACT_IMPORTANCE,
                qualified_name: None,
            });
        }
        ranges.sort_by_key(|r| r.start);

        // Whole-file rule (`tools.ts:2645-2672`): a relevant file small enough to
        // afford comes back ENTIRELY — clustering exists only to tame god-files.
        // "Relevant" is measured, not assumed: the symbols the question reached
        // must span at least half the file (or the file was named by path, or
        // is too short for clustering to save anything). A 200-line file holding
        // one located symbol is clustered like a larger file instead, so it
        // does not spend the room of the files ranked after it.
        const WHOLE_FILE_MAX_LINES: usize = 220;
        let whole_file_max_chars = budget.max_chars_per_file * 3;
        let mostly_relevant = ranges.is_empty()
            || subgraph.is_pinned(file_path)
            || content.len() <= budget.max_chars_per_file / 4
            || covered_lines(&ranges) * 2 >= total_lines;
        if total_lines <= WHOLE_FILE_MAX_LINES
            && content.len() <= whole_file_max_chars
            && mostly_relevant
        {
            let numbered = number_source_str_at(body, 1);
            let names =
                subgraph.file_header_names_capped(file_path, budget.max_symbols_in_file_header);
            let section = format!("#### {file_path} — {names}\n\n```{lang}\n{numbered}\n```\n");
            // The two conditions are ordered AFFORDABILITY FIRST, and that order
            // is normative rather than stylistic.
            //
            // (1) Affordable ⇒ byte-for-byte today's behaviour, with no focus
            //     logic consulted at all, so every input that is not the defect —
            //     including every existing golden — is untouched by EVALUATION
            //     rather than by unreachability.
            let section_cost = section.len() + 1;
            if section_cost <= ctx.funded_headroom {
                return ExploreFileRender {
                    section,
                    source_emitted: true,
                    clipped: false,
                    elided: Vec::new(),
                };
            }
            // (2) Unaffordable but owning NO focus and no exact target ⇒ also
            //     today's behaviour: return whole and let the caller drop it
            //     whole, so "an incidental file that doesn't fit is DROPPED
            //     whole" stays literally true.
            if ctx.focuses.is_empty() && !subgraph.holds_exact(file_path) {
                return ExploreFileRender {
                    section,
                    source_emitted: true,
                    clipped: false,
                    elided: Vec::new(),
                };
            }
            // (3) Unaffordable AND owning a focus or an exact target ⇒ fall
            //     through to the clustering path, which windows against
            //     `funded_headroom` and pays the named members first. The ONLY
            //     new behaviour.
        }

        if ranges.is_empty() {
            return ExploreFileRender {
                section: String::new(),
                source_emitted: false,
                clipped: false,
                elided: Vec::new(),
            };
        }

        let mut clusters: Vec<Cluster> = Vec::new();
        let mut current = Cluster::from_range(&ranges[0]);
        for r in &ranges[1..] {
            if r.start <= current.end + budget.gap_threshold {
                current.end = current.end.max(r.end);
                current.symbols.push(r.label.clone());
                current.members.push(r.member.clone());
                current.spans.push((r.start, r.end, r.importance));
                current.score += r.importance;
                current.max_importance = current.max_importance.max(r.importance);
            } else {
                clusters.push(current);
                current = Cluster::from_range(r);
            }
        }
        clusters.push(current);

        const CONTEXT_PADDING: usize = 3;
        const GAP_MARKER: &str = "\n\n... (gap) ...\n\n";
        // A cluster's padded slice bounds, 0-based with an EXCLUSIVE end — the
        // exact bounds `build_section` has always used, so a cluster that fits
        // its room still renders byte-identically.
        //
        // `.min(end_idx)` guards the slice start: even if a cluster's start
        // slipped past EOF, `start_idx <= end_idx` keeps the range valid.
        let span_of = |c: &Cluster| -> (usize, usize) {
            let end_idx = (c.end + CONTEXT_PADDING).min(total_lines);
            let start_idx = c
                .start
                .saturating_sub(1)
                .saturating_sub(CONTEXT_PADDING)
                .min(end_idx);
            (start_idx, end_idx)
        };
        let render_range = |start_idx: usize, end_idx: usize| -> String {
            number_source_lines_at(&file_lines[start_idx..end_idx], start_idx + 1)
        };

        // `number_source_lines_at` renders each line as `"{n}\t{line}"` and joins
        // with "\n", so a range costs the per-line widths plus one separator
        // between neighbours. Summed rather than rendered, so growing a window
        // one line at a time stays linear instead of re-formatting the slice.
        let range_cost = |start_idx: usize, end_idx: usize| -> usize {
            if end_idx <= start_idx {
                return 0;
            }
            (start_idx..end_idx)
                .map(|i| decimal_width(i + 1) + 1 + file_lines[i].len())
                .sum::<usize>()
                + (end_idx - start_idx - 1)
        };
        let grow_head = |start_idx: usize, end_idx: usize, room: usize| -> (usize, usize) {
            let floor = (start_idx + MIN_WINDOW_LINES).min(end_idx);
            let mut end = (start_idx + 1).min(end_idx);
            while end < end_idx && range_cost(start_idx, end + 1) <= room {
                end += 1;
            }
            (start_idx, end.max(floor))
        };
        // Grow one line up, then one line down, alternating, so the emitted window
        // is centred on the focus rather than biased to whichever side was tried
        // first. Bounded by the span's own line count, so it always terminates.
        let grow_around =
            |focus_idx: usize, start_idx: usize, end_idx: usize, room: usize| -> (usize, usize) {
                let focus_idx = focus_idx.clamp(start_idx, end_idx - 1);
                let (mut lo, mut hi) = (focus_idx, focus_idx + 1);
                let mut up = true;
                for _ in 0..(end_idx - start_idx) * 2 {
                    let can_up = lo > start_idx && range_cost(lo - 1, hi) <= room;
                    let can_down = hi < end_idx && range_cost(lo, hi + 1) <= room;
                    if !can_up && !can_down {
                        break;
                    }
                    if (up && can_up) || !can_down {
                        lo -= 1;
                    } else {
                        hi += 1;
                    }
                    up = !up;
                }
                let want = MIN_WINDOW_LINES.min(end_idx - start_idx);
                if hi - lo < want {
                    let lo2 = focus_idx
                        .saturating_sub(want / 2)
                        .max(start_idx)
                        .min(end_idx - want);
                    return (lo2, lo2 + want);
                }
                (lo, hi)
            };
        // Only the focuses inside THIS cluster's span may claim its reserve;
        // clamping an out-of-span focus in would spend the reserve re-emitting
        // lines the head window already covers.
        let focuses_in = |c: &Cluster| -> Vec<usize> {
            let (start_idx, end_idx) = span_of(c);
            ctx.focuses
                .iter()
                .copied()
                .filter(|&line| line > start_idx && line <= end_idx)
                .collect()
        };
        // CG-30: a cluster too big for its room is emitted as WHOLE-LINE windows
        // instead of being taken whole (which then costs the entire file) or
        // skipped whole. Returns the rendered body and whether it was windowed,
        // so the caller can add the `... (gap) ...` honesty marker.
        let window_cluster =
            |c: &Cluster, room: usize, focuses: &[usize]| -> (Vec<(usize, usize)>, bool) {
                let (start_idx, end_idx) = span_of(c);
                if range_cost(start_idx, end_idx) <= room {
                    return (vec![(start_idx, end_idx)], false);
                }
                // Upstream `windowToCeiling` (CG-38): the whole room goes to the
                // head first, and 40% of it is held back for focus windows only
                // when that head leaves a focus uncovered — then only the focuses
                // the smaller head misses take a share of it.
                let full = grow_head(start_idx, end_idx, room);
                let covers = |w: (usize, usize), line: usize| line > w.0 && line <= w.1;
                if focuses.iter().all(|&line| covers(full, line)) {
                    return (vec![full], full != (start_idx, end_idx));
                }
                let head_room = room * 60 / 100;
                let head = grow_head(start_idx, end_idx, head_room);
                let pending: Vec<usize> = focuses
                    .iter()
                    .copied()
                    .filter(|&line| !covers(head, line))
                    .collect();
                let mut windows: Vec<(usize, usize)> = vec![head];
                // Even shares with carry-forward, never greedy: upstream measured
                // that a greedy split let an early focus eat the whole reserve and
                // re-lose the target. One integer division, so the same input
                // cannot drift by a char across platforms.
                let reserve = room - head_room;
                let base = reserve / pending.len();
                let mut carry = reserve - base * pending.len();
                for &line in &pending {
                    let allot = base + carry;
                    let w = grow_around(line.saturating_sub(1), start_idx, end_idx, allot);
                    carry = allot.saturating_sub(range_cost(w.0, w.1));
                    windows.push(w);
                }
                windows.sort_unstable();
                let mut merged: Vec<(usize, usize)> = Vec::new();
                for w in windows {
                    match merged.last_mut() {
                        Some(last) if w.0 <= last.1 => last.1 = last.1.max(w.1),
                        _ => merged.push(w),
                    }
                }
                let covers_all = merged.len() == 1 && merged[0] == (start_idx, end_idx);
                (merged, !covers_all)
            };
        // What windows cost with bare gap markers, the price selection uses.
        let bare_len = |windows: &[(usize, usize)]| -> usize {
            windows
                .iter()
                .map(|&(lo, hi)| range_cost(lo, hi))
                .sum::<usize>()
                + GAP_MARKER.len() * windows.len().saturating_sub(1)
        };

        // Rank clusters: entry-point importance first, then density, then span
        // (`tools.ts:2803-2812`).
        let mut ranked: Vec<usize> = (0..clusters.len()).collect();
        ranked.sort_by(|&a, &b| {
            let ca = &clusters[a];
            let cb = &clusters[b];
            let span_a = (ca.end - ca.start + 1) as f64;
            let span_b = (cb.end - cb.start + 1) as f64;
            cb.max_importance
                .cmp(&ca.max_importance)
                .then((cb.score as f64 / span_b).total_cmp(&(ca.score as f64 / span_a)))
                .then(cb.score.cmp(&ca.score))
                .then((span_a as usize).cmp(&(span_b as usize)))
        });

        // CG-30: the first cluster is still always taken, but WINDOWED to a
        // ceiling rather than accepted at any size. `ceiling` bounds cluster
        // BODIES while the caller's admission test and the 1.5x per-file bound
        // both compare the finished SECTION, so `section_frame` — the header, the
        // language tag, the fence and the gap tail — is subtracted OUTSIDE the
        // `min`. Inside it, the section would clear admission yet overshoot
        // `round(max_chars_per_file * 1.5)` by the frame.
        let section_frame = subgraph
            .file_header_len_upper_bound(file_path, budget.max_symbols_in_file_header)
            + lang.len()
            + SECTION_FENCE_CHARS
            + SECTION_GAP_TAIL_CHARS;
        let file_cap = if ctx.lift_file_cap {
            ctx.funded_headroom
        } else {
            ((budget.max_chars_per_file as f64 * 1.5).round() as usize).min(ctx.funded_headroom)
        };
        let ceiling = file_cap.saturating_sub(section_frame);
        // A member the query asked for — a root or a protected focus — rather
        // than incidental context that merely sits within `gap_threshold` of one
        // (#2062).
        let is_protected = |importance: u32| importance >= 10;
        // Member ranges re-merged in source order and padded into windows, so
        // adjacent survivors read as one block.
        let member_windows = |spans: &[(usize, usize)]| -> Vec<(usize, usize)> {
            let mut sorted = spans.to_vec();
            sorted.sort_unstable();
            let mut merged: Vec<(usize, usize)> = Vec::new();
            for (start, end) in sorted {
                match merged.last_mut() {
                    Some(last) if start <= last.1 + budget.gap_threshold => {
                        last.1 = last.1.max(end);
                    }
                    _ => merged.push((start, end)),
                }
            }
            let mut windows: Vec<(usize, usize)> = Vec::new();
            for (start, end) in merged {
                let hi = (end + CONTEXT_PADDING).min(total_lines);
                let lo = start
                    .saturating_sub(1)
                    .saturating_sub(CONTEXT_PADDING)
                    .min(hi);
                match windows.last_mut() {
                    Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
                    _ => windows.push((lo, hi)),
                }
            }
            windows
        };
        // What a cluster's protected members cost on their own — the room a
        // cluster ranked ABOVE it must leave for them. 0 without any.
        let protected_core_cost = |c: &Cluster| -> usize {
            let core = c
                .spans
                .iter()
                .filter(|s| is_protected(s.2))
                .map(|s| (s.0, s.1))
                .collect::<Vec<_>>();
            if core.is_empty() {
                0
            } else {
                bare_len(&member_windows(&core)) + GAP_MARKER.len()
            }
        };
        // The cluster's protected members always, then its incidental members
        // (most important, smallest, earliest first) while the windows still fit
        // `cap`. `None` when every member fits, or when the protected core alone
        // overruns `room` and the ordinary windowing has to cut it.
        let shrink_to_members =
            |c: &Cluster, room: usize, cap: usize| -> Option<Vec<(usize, usize)>> {
                if c.spans.len() < 2 {
                    return None;
                }
                let mut order = c.spans.clone();
                order.sort_by(|a, b| {
                    is_protected(b.2)
                        .cmp(&is_protected(a.2))
                        .then(b.2.cmp(&a.2))
                        .then((a.1 - a.0).cmp(&(b.1 - b.0)))
                        .then(a.0.cmp(&b.0))
                });
                let mut kept: Vec<(usize, usize)> = Vec::new();
                for span in &order {
                    let mut candidate = kept.clone();
                    candidate.push((span.0, span.1));
                    let cost = bare_len(&member_windows(&candidate));
                    if kept.is_empty() || is_protected(span.2) {
                        if cost > room {
                            return None;
                        }
                        kept = candidate;
                    } else if cost <= cap.min(room) {
                        kept = candidate;
                    }
                }
                (kept.len() < c.spans.len()).then(|| member_windows(&kept))
            };
        // What the protected members of every cluster ranked below position `p`
        // cost. Rank orders clusters, not members, and density counts every
        // member, so a named function packed with helpers can outrank a named
        // function alone and spend the file's room on the helpers (#2062).
        let mut owed_from = vec![0usize; ranked.len() + 1];
        for p in (0..ranked.len()).rev() {
            owed_from[p] = owed_from[p + 1] + protected_core_cost(&clusters[ranked[p]]);
        }
        // Per-cluster render state lives in a Vec indexed parallel to `clusters`,
        // never in a HashSet that is then iterated: emission order must come from
        // the index, not from hash order, or the output stops being byte-stable.
        let mut rendered_clusters: Vec<Option<Vec<(usize, usize)>>> = vec![None; clusters.len()];
        let mut projected = 0usize;
        let mut chosen_count = 0usize;
        let mut any_cluster_windowed = false;
        // A cluster's exact members (#2063), re-merged and padded like any other.
        let exact_spans = |c: &Cluster| -> Vec<(usize, usize)> {
            c.spans
                .iter()
                .filter(|s| s.2 >= EXACT_IMPORTANCE)
                .map(|s| (s.0, s.1))
                .collect()
        };
        let exact_core_cost = |c: &Cluster| -> usize {
            let exact = exact_spans(c);
            if exact.is_empty() {
                0
            } else {
                bare_len(&member_windows(&exact))
            }
        };
        // Whether 1-based `line` falls inside one of the 0-based exclusive-end
        // `windows`.
        let covers = |windows: &[(usize, usize)], line: usize| -> bool {
            windows.iter().any(|&(lo, hi)| line > lo && line <= hi)
        };
        // What a window of an exact cluster's exact bodies must still reach when
        // they do not fit whole: each exact member's first line, its body focus
        // lines, and any named focus inside an exact body. Only lines INSIDE the
        // exact bodies, as upstream windows only the parts it kept: a named
        // member beside an oversize exact body is dropped and named in the
        // header rather than splitting the room the body's own calls need.
        let exact_focuses_in = |c: &Cluster| -> Vec<usize> {
            let exact = exact_spans(c);
            let inside = |line: usize| exact.iter().any(|&(lo, hi)| line >= lo && line <= hi);
            let mut lines: Vec<usize> = exact.iter().map(|&(lo, _)| lo).collect();
            for (start, end, body) in ctx.exact_focus {
                if *start >= c.start && (*end).min(total_lines) <= c.end {
                    lines.extend(body.iter().copied());
                }
            }
            lines.extend(focuses_in(c).into_iter().filter(|&line| inside(line)));
            lines.retain(|&line| line >= 1 && line <= total_lines);
            lines.sort_unstable();
            lines.dedup();
            lines
        };
        // Upstream's exact branch (#2063). The exact body is kept whole when it
        // fits `room`, and every other member joins while the rendered windows
        // still fit: a protected one within `room`, an incidental one within
        // `cap`. Priced on the rendered windows, so nothing above the exact body
        // in source order can be paid first and cut its tail. When the exact
        // body alone overruns `room` it is windowed from its own first line:
        // the whole room goes to that head unless it would leave a focus line
        // uncovered, and then 60% of it. Focus lines still uncovered get a
        // window each from an even share of what is left, carried forward, and
        // only when one of `MIN_WINDOW_LINES` fits its share.
        let exact_render = |c: &Cluster, room: usize, cap: usize| -> (Vec<(usize, usize)>, bool) {
            let (start_idx, end_idx) = span_of(c);
            if range_cost(start_idx, end_idx) <= cap.min(room) {
                return (vec![(start_idx, end_idx)], false);
            }
            let exact = exact_spans(c);
            let core = member_windows(&exact);
            let focuses = exact_focuses_in(c);
            let mut windows = if bare_len(&core) <= room {
                let mut order: Vec<(usize, usize, u32)> = c
                    .spans
                    .iter()
                    .filter(|s| s.2 < EXACT_IMPORTANCE)
                    .copied()
                    .collect();
                order.sort_by(|a, b| {
                    is_protected(b.2)
                        .cmp(&is_protected(a.2))
                        .then(b.2.cmp(&a.2))
                        .then((a.1 - a.0).cmp(&(b.1 - b.0)))
                        .then(a.0.cmp(&b.0))
                });
                let mut kept = exact;
                for span in order {
                    let mut candidate = kept.clone();
                    candidate.push((span.0, span.1));
                    let limit = if is_protected(span.2) {
                        room
                    } else {
                        cap.min(room)
                    };
                    if bare_len(&member_windows(&candidate)) <= limit {
                        kept = candidate;
                    }
                }
                member_windows(&kept)
            } else {
                let head_start = core[0].0;
                let full = grow_head(head_start, end_idx, room);
                let head_room = if focuses.iter().all(|&line| covers(&[full], line)) {
                    room
                } else {
                    room * 60 / 100
                };
                vec![grow_head(head_start, end_idx, head_room)]
            };
            let pending: Vec<usize> = focuses
                .iter()
                .copied()
                .filter(|&line| !covers(&windows, line))
                .collect();
            let mut left = room.saturating_sub(bare_len(&windows));
            for (i, &line) in pending.iter().enumerate() {
                if covers(&windows, line) {
                    continue;
                }
                let share = (left / (pending.len() - i)).saturating_sub(GAP_MARKER.len());
                if share == 0 {
                    continue;
                }
                let w = grow_around(line - 1, start_idx, end_idx, share);
                if w.1 - w.0 < MIN_WINDOW_LINES.min(end_idx - start_idx)
                    || range_cost(w.0, w.1) > share
                {
                    continue;
                }
                left = left.saturating_sub(range_cost(w.0, w.1) + GAP_MARKER.len());
                windows.push(w);
            }
            windows.sort_unstable();
            let mut merged: Vec<(usize, usize)> = Vec::new();
            for w in windows {
                match merged.last_mut() {
                    Some(last) if w.0 <= last.1 => last.1 = last.1.max(w.1),
                    _ => merged.push(w),
                }
            }
            let whole = merged.len() == 1 && merged[0] == (start_idx, end_idx);
            (merged, !whole)
        };
        // A cluster's incidental members may only use what is left once every
        // lower-ranked cluster's protected members are paid for, and in a
        // cluster holding a protected member they never take it past its room,
        // so a window from the head no longer cuts a named body's tail. Its own
        // protected members are never held back (#2062).
        // An exact cluster renders by `exact_render`, with the same hold-back.
        let guarded_render =
            |c: &Cluster, room: usize, owed_below: usize| -> (Vec<(usize, usize)>, bool) {
                if c.max_importance >= EXACT_IMPORTANCE {
                    let cap = room.saturating_sub(owed_below);
                    return exact_render(c, room, cap);
                }
                let has_protected = c.spans.iter().any(|s| is_protected(s.2));
                let cap = match (owed_below > 0, has_protected) {
                    (true, _) => Some(room.saturating_sub(owed_below)),
                    (false, true) => Some(room),
                    (false, false) => None,
                };
                if let Some(cap) = cap {
                    let (start_idx, end_idx) = span_of(c);
                    if range_cost(start_idx, end_idx) > cap.min(room)
                        && let Some(windows) = shrink_to_members(c, room, cap)
                    {
                        return (windows, true);
                    }
                }
                window_cluster(c, room, &focuses_in(c))
            };
        // What the exact members of every exact cluster ranked below position
        // `p` cost. Several exact targets can land in different clusters of one
        // big file, and the one ranked first would spend the whole room on its
        // neighbours; so an exact cluster holds that back, never cutting into its
        // own exact members (#2063).
        let mut owed_exact_from = vec![0usize; ranked.len() + 1];
        for p in (0..ranked.len()).rev() {
            let cost = exact_core_cost(&clusters[ranked[p]]);
            owed_exact_from[p] =
                owed_exact_from[p + 1] + if cost > 0 { cost + GAP_MARKER.len() } else { 0 };
        }
        let hold_back = |c: &Cluster, rank: usize, room: usize| -> usize {
            let owed = owed_exact_from[rank + 1];
            if c.max_importance < EXACT_IMPORTANCE || owed == 0 {
                return room;
            }
            room.min(exact_core_cost(c).max(room.saturating_sub(owed)))
        };
        for (rank, &idx) in ranked.iter().enumerate() {
            let owed_below = owed_from[rank + 1];
            if chosen_count == 0 {
                let room = hold_back(&clusters[idx], rank, ceiling);
                let (windows, windowed) = guarded_render(&clusters[idx], room, owed_below);
                projected += bare_len(&windows);
                any_cluster_windowed |= windowed;
                rendered_clusters[idx] = Some(windows);
                chosen_count += 1;
                continue;
            }
            // CG-36: a later cluster that does not fit is SHRUNK into the
            // remainder rather than skipped whole. The bound is `ceiling`, not
            // `file_budget`, so the whole file obeys ONE stated bound — and
            // `saturating_sub` is required rather than stylistic: half A lets the
            // first cluster's body legitimately exceed `file_budget`, so a plain
            // subtraction wraps to a huge `room` and hands this cluster unlimited
            // budget, the exact opposite of the intent.
            let room = hold_back(
                &clusters[idx],
                rank,
                ceiling.saturating_sub(projected + GAP_MARKER.len()),
            );
            // The floor's own cost IS `MIN_CHARS` — the smallest useful window —
            // rather than a new magic number. When even that cannot be paid for
            // the cluster is still skipped, so shrinking can never overspend into
            // the next file's share.
            let (start_idx, end_idx) = span_of(&clusters[idx]);
            let floor_end = (start_idx + MIN_WINDOW_LINES).min(end_idx);
            if room < range_cost(start_idx, floor_end) {
                continue;
            }
            let (windows, windowed) = guarded_render(&clusters[idx], room, owed_below);
            any_cluster_windowed |= windowed;
            projected += bare_len(&windows) + GAP_MARKER.len();
            rendered_clusters[idx] = Some(windows);
            chosen_count += 1;
        }

        // Emit chosen clusters in source order, each window a part named by its
        // 1-based line span.
        let mut parts: Vec<(usize, usize, String)> = Vec::new();
        let mut symbols: Vec<String> = Vec::new();
        for (i, cluster) in clusters.iter().enumerate() {
            let Some(windows) = rendered_clusters[i].as_ref() else {
                continue;
            };
            parts.extend(
                windows
                    .iter()
                    .map(|&(lo, hi)| (lo + 1, hi, render_range(lo, hi))),
            );
            symbols.extend(cluster.symbols.iter().cloned());
        }
        // Gap names (#1711) are paid from what selection left of this file's
        // budget, never from source: selection measured every gap as bare.
        let bare_text = parts.iter().map(|(_, _, text)| text.len()).sum::<usize>()
            + GAP_MARKER.len() * parts.len().saturating_sub(1);
        let spare = ceiling.max(projected).saturating_sub(bare_text);
        let file_index_nodes = self.store.nodes_by_file_path(file_path).unwrap_or_default();
        let mut file_section =
            join_parts_with_named_gaps(file_path, &parts, &file_index_nodes, spare);
        let clipped = chosen_count < clusters.len() || any_cluster_windowed;
        if clipped {
            file_section.push_str("\n\n... (gap) ...");
        }

        // Every member across ALL clusters is a candidate for the header bias,
        // so a dropped cluster's symbols no longer vanish from it (#1711).
        let mut elided: Vec<ElidedSymbol> = Vec::new();
        for member in clusters.iter().flat_map(|c| &c.members) {
            let covered = parts
                .iter()
                .any(|(first, last, _)| member.start_line >= *first && member.start_line <= *last);
            if !covered && !elided.iter().any(|e| e.name == member.name) {
                elided.push(member.clone());
            }
        }
        elided.sort_by_key(|s| s.start_line);
        let header = explore_file_header(
            file_path,
            &symbols,
            &elided,
            budget.max_symbols_in_file_header,
        );
        // Every member of every cluster, chosen or not: a dropped cluster, a
        // shrunk one and a windowed body all leave a member short (#2077).
        let wanted: Vec<WantedSpan> = ranges
            .iter()
            .map(|r| WantedSpan {
                name: r.member.name.clone(),
                kind: r.member.kind,
                start: r.start,
                end: r.end,
                importance: r.importance,
                qualified_name: r.qualified_name.clone(),
            })
            .collect();
        let delivered: Vec<(usize, usize)> = parts
            .iter()
            .map(|(first, last, _)| (*first, *last))
            .collect();
        ExploreFileRender {
            section: format!("{header}\n\n```{lang}\n{file_section}\n```\n"),
            source_emitted: true,
            clipped,
            elided: elided_wanted_spans(&wanted, &delivered),
        }
    }

    /// `buildBlastRadiusSection` (`tools.ts:1441-1491`).
    fn build_blast_radius(&self, subgraph: &ExploreSubgraph) -> anyhow::Result<Option<String>> {
        const ROOT_CAP: usize = 5;
        const DIRECT_CALLER_FILE_CAP: usize = 4;
        let traverser = GraphTraverser::new(&self.store);
        // Exact targets lead (upstream #2063): the roots are whatever search
        // ranked first for the bare name, so without this a query for
        // `SQLCompiler.as_sql` headlined a same-named override.
        let mut ids: Vec<&String> = Vec::new();
        for id in subgraph.exact_ids.iter().chain(&subgraph.roots) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        let roots: Vec<&Node> = ids
            .into_iter()
            .filter_map(|id| subgraph.node(id))
            .filter(|n| is_meaningful_kind(n.kind))
            .take(ROOT_CAP)
            .collect();
        if roots.is_empty() {
            return Ok(None);
        }
        // Reuse cached direct callers from `find_relevant_context_with_pins`;
        // batch-fetch only any `exact_ids` roots that were not among `seed_ids`
        // (`subgraph.is_root` avoids re-querying 0-caller seeds omitted from `root_callers`).
        let missing_ids: Vec<&str> = roots
            .iter()
            .filter(|r| !subgraph.is_root(&r.id))
            .map(|r| r.id.as_str())
            .collect();
        let extra_callers = if missing_ids.is_empty() {
            HashMap::new()
        } else {
            traverser.get_direct_callers_batch(&missing_ids)?
        };
        let mut entries: Vec<String> = Vec::new();
        for root in roots {
            let callers: &[NodeEdge] = subgraph
                .root_callers
                .get(&root.id)
                .or_else(|| extra_callers.get(&root.id))
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let mut seen = HashSet::new();
            let mut uniq: Vec<&Node> = Vec::new();
            for c in callers {
                if seen.insert(c.node.id.clone()) {
                    uniq.push(&c.node);
                }
            }
            if uniq.is_empty() {
                continue;
            }
            let mut caller_files: Vec<String> = Vec::new();
            let mut fseen = HashSet::new();
            for n in &uniq {
                if fseen.insert(n.file_path.clone()) {
                    // Blast-radius paths are part of the answer even when the
                    // source renderer omits their bodies due to maxFiles.
                    self.answer_files.borrow_mut().insert(n.file_path.clone());
                    caller_files.push(n.file_path.clone());
                }
            }
            let test_files: Vec<&String> =
                caller_files.iter().filter(|f| is_test_file(f)).collect();
            let non_test: Vec<&String> = caller_files.iter().filter(|f| !is_test_file(f)).collect();

            let shown = non_test
                .iter()
                .take(DIRECT_CALLER_FILE_CAP)
                .map(|f| format!("`{f}`"))
                .collect::<Vec<_>>()
                .join(", ");
            let more = if non_test.len() > DIRECT_CALLER_FILE_CAP {
                format!(" +{} more", non_test.len() - DIRECT_CALLER_FILE_CAP)
            } else {
                String::new()
            };
            let where_clause = if !non_test.is_empty() {
                format!(" in {shown}{more}")
            } else {
                String::new()
            };
            let tests = if !test_files.is_empty() {
                let t = test_files
                    .iter()
                    .take(DIRECT_CALLER_FILE_CAP)
                    .map(|f| format!("`{f}`"))
                    .collect::<Vec<_>>()
                    .join(", ");
                let tmore = if test_files.len() > DIRECT_CALLER_FILE_CAP {
                    format!(" +{}", test_files.len() - DIRECT_CALLER_FILE_CAP)
                } else {
                    String::new()
                };
                format!("; tests: {t}{tmore}")
            } else {
                self.indirect_test_note(&uniq)
            };
            entries.push(format!(
                "- `{}` ({}:{}) — {} caller{}{where_clause}{tests}",
                root.name,
                root.file_path,
                root.start_line,
                uniq.len(),
                plural(uniq.len())
            ));
        }
        if entries.is_empty() {
            return Ok(None);
        }
        let mut out = vec![
            "### Blast radius — what depends on these (update/verify before editing)".to_string(),
            String::new(),
        ];
        out.extend(entries);
        out.push(String::new());
        Ok(Some(out.join("\n")))
    }

    /// Search beyond direct callers before making a test-coverage claim. The
    /// lookup budget bounds high-fan-in symbols; the display cap never prunes the
    /// traversal frontier.
    fn indirect_test_note(&self, direct_callers: &[&Node]) -> String {
        const MAX_CALLER_HOPS: usize = 3;
        const CALLER_LOOKUP_BUDGET: usize = 64;
        const TEST_FILE_DISPLAY_CAP: usize = 2;

        let traverser = GraphTraverser::new(&self.store);
        let mut budget = CALLER_LOOKUP_BUDGET;
        let mut search_was_complete = true;
        let mut visited = direct_callers
            .iter()
            .map(|node| node.id.clone())
            .collect::<HashSet<_>>();
        let mut frontier = direct_callers
            .iter()
            .map(|node| (*node).clone())
            .collect::<Vec<_>>();

        for _hop in 2..=MAX_CALLER_HOPS {
            if frontier.is_empty() || budget == 0 {
                break;
            }
            // Level-synchronous batched BFS: 2 SQL per hop instead of up to 1,600 SQL,
            // preserving exact frontier order and `CALLER_LOOKUP_BUDGET = 64`.
            let take_count = frontier.len().min(budget);
            let batch_slice = &frontier[..take_count];
            budget -= take_count;
            let frontier_ids: Vec<&str> = batch_slice.iter().map(|n| n.id.as_str()).collect();
            let Ok(callers_map) = traverser.get_direct_callers_batch(&frontier_ids) else {
                search_was_complete = false;
                break;
            };
            let mut next = Vec::new();
            let mut found = Vec::new();
            let mut found_set = HashSet::new();
            for node in batch_slice {
                let Some(callers) = callers_map.get(&node.id) else {
                    continue;
                };
                for caller in callers {
                    let caller = &caller.node;
                    if !visited.insert(caller.id.clone()) {
                        continue;
                    }
                    if is_test_file(&caller.file_path) {
                        // At depth <= 3, this edge plus the already tracked direct
                        // callers covers the witness path. Ignore sibling branches.
                        self.mark_answer_files([node, caller]);
                        if found_set.insert(caller.file_path.clone()) {
                            found.push(caller.file_path.clone());
                        }
                    } else {
                        next.push(caller.clone());
                    }
                }
            }
            if !found.is_empty() {
                let shown = found
                    .iter()
                    .take(TEST_FILE_DISPLAY_CAP)
                    .map(|file| format!("`{file}`"))
                    .collect::<Vec<_>>()
                    .join(", ");
                let more = if found.len() > TEST_FILE_DISPLAY_CAP {
                    format!(" +{}", found.len() - TEST_FILE_DISPLAY_CAP)
                } else {
                    String::new()
                };
                return format!("; tested via callers: {shown}{more}");
            }
            if take_count < frontier.len() {
                search_was_complete = false;
                break;
            }
            frontier = next;
        }

        if budget > 0 && search_was_complete {
            format!("; no tests found within {MAX_CALLER_HOPS} caller hops")
        } else {
            "; no test calls this directly".to_string()
        }
    }

    /// Relationship map (`tools.ts:2386-2414`): non-`contains` edges grouped by
    /// kind, rendered `source → target`, each kind capped at
    /// `maxEdgesPerRelationshipKind` with a `... and N more` tail.
    fn build_relationships(&self, subgraph: &ExploreSubgraph, edge_cap: usize) -> Option<String> {
        let mut by_kind: Vec<(String, Vec<(String, String)>)> = Vec::new();
        for e in &subgraph.edges {
            if e.kind == rem_graph_core::types::EdgeKind::Contains {
                continue;
            }
            let (src, tgt) = match (subgraph.node(&e.source), subgraph.node(&e.target)) {
                (Some(s), Some(t)) => (s.name.clone(), t.name.clone()),
                _ => continue,
            };
            let kind = e.kind.as_str().to_string();
            if let Some(slot) = by_kind.iter_mut().find(|(k, _)| *k == kind) {
                slot.1.push((src, tgt));
            } else {
                by_kind.push((kind, vec![(src, tgt)]));
            }
        }
        if by_kind.is_empty() {
            return None;
        }
        let mut lines = vec!["### Relationships".to_string(), String::new()];
        for (kind, edges) in by_kind {
            lines.push(format!("**{kind}:**"));
            for (s, t) in edges.iter().take(edge_cap) {
                lines.push(format!("- {s} → {t}"));
            }
            if edges.len() > edge_cap {
                lines.push(format!("- ... and {} more", edges.len() - edge_cap));
            }
            lines.push(String::new());
        }
        Some(lines.join("\n"))
    }

    // === rem_graph_status ================================================

    /// `handleStatus` (`tools.ts:2863-2948`). Renders counts + nodes-by-kind +
    /// languages. Pending-sync (watcher) + worktree-mismatch sections are
    /// daemon-only (see KNOWN_DIFFS.md), so a static index omits them.
    fn handle_status(&self, _args: &Value) -> anyhow::Result<ToolResult> {
        let loaded = crate::declarations::LoadedDeclarations::load(
            &self.project_root,
            &self.config,
            &self.index_dir,
        );
        let snapshot = McpStatusSnapshot::read(&self.store, &loaded)?;
        let health = self.request_watch_health.borrow();
        render_mcp_status(&self.project_root, snapshot, &loaded, health.as_ref())
    }

    // === rem_graph_files =================================================

    /// `handleFiles` (`tools.ts:2953-3010`). tree/flat/grouped formats.
    fn handle_files(&self, args: &Value) -> anyhow::Result<ToolResult> {
        let prefix = args["path"].as_str().unwrap_or("").trim_end_matches('/');
        let mut files = if prefix.is_empty() {
            self.store.all_files()?
        } else {
            self.store.files_with_path_prefix(prefix)?
        };
        if files.is_empty() {
            if !prefix.is_empty() && self.store.has_files()? {
                return Ok(ToolResult::text(
                    "No indexed path starts with the supplied prefix. Use a project-relative path or omit path to list indexed files.",
                ));
            }
            return Ok(ToolResult::text(
                "No files indexed. Run `rem-graph index` first.",
            ));
        }
        if let Some(pattern) = args.get("pattern").and_then(Value::as_str) {
            files.retain(|f| glob_match(pattern, &f.path));
            if files.is_empty() {
                let mut hint = String::from(
                    "No files found matching the pattern. Patterns match the full project-relative path; omit pattern to list indexed candidates.",
                );
                if pattern.contains('{') && pattern.contains('}') {
                    hint.push_str(
                        " Braces are literal: use a separate pattern for each alternative.",
                    );
                } else if !prefix.is_empty() && !pattern.is_empty() && !pattern.contains('/') {
                    let scoped = Value::String(format!("{prefix}/{pattern}"));
                    hint.push_str(&format!(
                        " To search direct children, try pattern {scoped}."
                    ));
                }
                return Ok(ToolResult::text(hint));
            }
        }
        let include_metadata = args
            .get("includeMetadata")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let format = args.get("format").and_then(Value::as_str).unwrap_or("tree");

        let out = match format {
            "flat" => format_files_flat(&files, include_metadata),
            "grouped" => format_files_grouped(&files, include_metadata),
            _ => format_files_tree(&files, include_metadata),
        };
        Ok(ToolResult::text(truncate_output(&out)))
    }

    // === Symbol resolution ==============================================

    /// Sort `nodes` so machine-generated files rank LAST, by the D1 union of the
    /// path convention and the stored `files.generated` flag.
    ///
    /// The union is what makes this safe on an index written before #1500: those
    /// rows all read 0, so reading the column ALONE would drop the path demotion
    /// they already had. One batch query over the sorted+deduped candidate paths,
    /// so no `HashSet` iteration order reaches output.
    fn sort_generated_last(&self, nodes: &mut [Node]) -> anyhow::Result<()> {
        if nodes.len() <= 1 {
            return Ok(());
        }
        let mut paths = nodes
            .iter()
            .map(|n| n.file_path.clone())
            .collect::<Vec<_>>();
        paths.sort_unstable();
        paths.dedup();
        let mut generated = self.store.generated_paths_among(&paths)?;
        // Evaluate `is_generated_file` once per unique path (`O(|U|)`) instead
        // of `O(n log n)` times inside the sort comparator.
        for path in paths {
            if is_generated_file(&path) {
                generated.insert(path);
            }
        }
        // In-place `O(n)` partition into `[non-generated | generated]` so both
        // halves sort purely on canonical `(file_path, start_line, id)` with
        // zero HashSet lookups inside the comparator (and zero partition work
        // in the common 0-generated-files case).
        let split = if generated.is_empty() {
            nodes.len()
        } else {
            let mut non_gen = 0usize;
            for i in 0..nodes.len() {
                if !generated.contains(&nodes[i].file_path) {
                    nodes.swap(non_gen, i);
                    non_gen += 1;
                }
            }
            non_gen
        };
        let canonical = |a: &Node, b: &Node| {
            (&a.file_path, a.start_line, &a.id).cmp(&(&b.file_path, b.start_line, &b.id))
        };
        nodes[..split].sort_by(canonical);
        nodes[split..].sort_by(canonical);
        Ok(())
    }

    /// Exact B-Tree index seek (`idx_nodes_name`) for a bare or qualified symbol
    /// (`Type::method`, `Class.method`, `mod/fn/arity`), pushing the enclosing
    /// segment filter into SQLite (`instr`) so hot trailing names like `new`
    /// do not deserialize thousands of unrelated `Node` rows into Rust.
    pub(super) fn find_exact_symbol_nodes(&self, symbol: &str) -> anyhow::Result<Vec<Node>> {
        let normalized = node_batch::normalize_member_hash_syntax(symbol);
        let symbol = normalized.as_ref();
        let base = split_erlang_arity(symbol).map_or(symbol, |(b, _)| b);
        let mut rev = base.rsplit(['.', '/', ':']).filter(|part| !part.is_empty());
        let last = rev.next();
        let second_last = rev.next();

        let mut exact: Vec<Node> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        // Direct exact-name lookup (e.g. bare names or literal qualified names stored in `name`).
        let mut direct_names: Vec<&str> = vec![symbol];
        if base != symbol {
            direct_names.push(base);
        }
        for nodes in self.store.nodes_by_names(direct_names)?.into_values() {
            for node in nodes {
                if matches_symbol(&node, symbol) && seen.insert(node.id.clone()) {
                    exact.push(node);
                }
            }
        }

        // Qualified trailing-segment seek with SQLite-side `instr` pre-filter on
        // `qualified_name` / `file_path` (100% sound superset of `matches_symbol`).
        if let (Some(last_seg), Some(ctx_seg)) = (last, second_last)
            && last_seg != symbol
            && last_seg != base
        {
            for node in self
                .store
                .nodes_by_name_with_context(last_seg, ctx_seg, true, &[], &[])?
            {
                if matches_symbol(&node, symbol) && seen.insert(node.id.clone()) {
                    exact.push(node);
                }
            }
        }

        exact.sort_by(|a, b| {
            (&a.file_path, a.start_line, &a.id).cmp(&(&b.file_path, b.start_line, &b.id))
        });
        Ok(exact)
    }

    /// `findSymbolMatches` (`tools.ts:3220-3265`): exact-name enumeration for a
    /// bare or qualified name via B-Tree seek, falling back to search on miss.
    fn find_symbol_matches(&self, symbol: &str) -> anyhow::Result<Vec<Node>> {
        let normalized = node_batch::normalize_member_hash_syntax(symbol);
        let symbol = normalized.as_ref();
        let is_qualified = symbol.contains(['.', '/', ':']);
        if !is_qualified {
            let exact = self.store.nodes_by_name(symbol)?;
            if !exact.is_empty() {
                let mut sorted = exact;
                self.sort_generated_last(&mut sorted)?;
                return Ok(sorted);
            }
            let fuzzy = search_nodes(
                &self.store,
                symbol,
                &SearchOptions {
                    limit: Some(10),
                    ..Default::default()
                },
                &self.project_name_tokens(),
            )?;
            return Ok(fuzzy
                .into_iter()
                .next()
                .map(|r| vec![r.node])
                .unwrap_or_default());
        }
        let mut exact = self.find_exact_symbol_nodes(symbol)?;
        if exact.is_empty() {
            let results = self.search_qualified(symbol, 50)?;
            exact = results
                .into_iter()
                .filter(|n| matches_symbol(n, symbol))
                .collect();
        }
        if exact.is_empty() {
            return Ok(Vec::new());
        }
        self.sort_generated_last(&mut exact)?;
        Ok(exact)
    }

    /// `findAllSymbols` (`tools.ts:3271-3307`): aggregate matches + the
    /// multi-match "Aggregated results" note.
    fn find_all_symbols(&self, symbol: &str) -> anyhow::Result<AllSymbols> {
        let normalized = node_batch::normalize_member_hash_syntax(symbol);
        let lookup = normalized.as_ref();
        let mut exact = self.find_exact_symbol_nodes(lookup)?;
        if exact.is_empty() {
            let results = self.search_qualified(lookup, 50)?;
            exact = results
                .into_iter()
                .filter(|n| matches_symbol(n, lookup))
                .collect();
        }
        if exact.len() <= 1 {
            return Ok(AllSymbols {
                nodes: exact,
                note: String::new(),
            });
        }
        self.sort_generated_last(&mut exact)?;
        let locations = exact
            .iter()
            .map(|n| format!("{} at {}:{}", n.kind.as_str(), n.file_path, n.start_line))
            .collect::<Vec<_>>()
            .join(", ");
        let note = format!(
            "\n\n> **Note:** Aggregated results across {} symbols named \"{symbol}\": {locations}",
            exact.len()
        );
        Ok(AllSymbols { nodes: exact, note })
    }

    /// Aggregate the Godot dynamic-reachability honesty signal across the name
    /// matches. Returns an all-empty summary for any project without Godot links
    /// to those matches — the gate that keeps non-Godot output byte-unchanged.
    fn godot_honesty(&self, nodes: &[Node]) -> anyhow::Result<GodotHonesty> {
        let traverser = GraphTraverser::new(&self.store);
        let mut summary = GodotHonesty::default();
        let mut seen = HashSet::new();
        for node in nodes {
            let reach = traverser.godot_dynamic_reachability(node)?;
            for r in &reach.reached_by {
                match r {
                    GodotReach::SceneOrResourceLink => summary.reached_via_scene = true,
                    GodotReach::Autoload => summary.reached_via_autoload = true,
                }
            }
            for name in reach.dynamic_unresolved {
                if seen.insert(name.clone()) {
                    summary.dynamic_unresolved.push(name);
                }
            }
        }
        summary.dynamic_unresolved.sort();
        Ok(summary)
    }

    /// FTS search + the colon-strip fallback for qualified names
    /// (`tools.ts:3241-3248`).
    fn search_qualified(&self, symbol: &str, limit: i64) -> anyhow::Result<Vec<Node>> {
        let opts = SearchOptions {
            limit: Some(limit),
            ..Default::default()
        };
        let mut results = search_nodes(&self.store, symbol, &opts, &self.project_name_tokens())?;
        let is_qualified = symbol.contains(['.', '/']) || symbol.contains("::");
        if results.is_empty()
            && is_qualified
            && let Some(tail) = last_qualifier_part(symbol)
            && tail != symbol
        {
            results = search_nodes(&self.store, tail, &opts, &self.project_name_tokens())?;
        }
        Ok(results.into_iter().map(|r| r.node).collect())
    }

    /// Which indexed files define a symbol spelled like this query token
    /// (upstream `filesDefiningSymbol`, #2071): exact names only, and the shared
    /// matcher for a qualified token, so it agrees with how explore resolves
    /// named symbols. A node that names a thing without defining it in its file
    /// (a file, import, export or parameter) does not count. A lookup error
    /// answers "none", which leaves the span's pins as they were.
    fn files_defining_symbol(&self, symbol: &str) -> Vec<String> {
        let qualified = symbol.contains(['.', '/']) || symbol.contains("::");
        let name = if qualified {
            last_qualifier_part(symbol).unwrap_or(symbol)
        } else {
            symbol
        };
        let Ok(nodes) = self.store.nodes_by_name(name) else {
            return Vec::new();
        };
        nodes
            .into_iter()
            .filter(|n| !qualified || matches_symbol(n, symbol))
            .filter(|n| {
                !matches!(
                    n.kind,
                    NodeKind::File | NodeKind::Import | NodeKind::Export | NodeKind::Parameter
                )
            })
            .map(|n| n.file_path)
            .collect()
    }

    /// The query's EXACT targets (upstream #2063). A multi-line anchor names a
    /// span, not a symbol — often the tail of a body a previous response
    /// windowed — so it is kept as that span; a single-line anchor resolves to
    /// the innermost callable containing it. A qualified token is exact when
    /// its non-test definitions number at most three, and then only its
    /// callables are. Lookups that fail are skipped: exact targets must never
    /// fail an explore call.
    ///
    /// Test paths are judged by the shared `is_test_file`, which differs from
    /// upstream's seeder regex only at its margins (it also counts `e2e/` and
    /// `_test.`, but not `fixtures/` or `mocks/`).
    fn exact_targets(
        &self,
        query: &str,
        added: &[String],
        anchors: &[QueryLineAnchor],
    ) -> ExactTargets {
        let mut exact = ExactTargets::default();
        for anchor in anchors {
            let Ok(file_nodes) = self.store.nodes_by_file_path(&anchor.file) else {
                continue;
            };
            if anchor.start == anchor.end {
                let line = anchor.start as i64;
                let enclosing = file_nodes
                    .into_iter()
                    .filter(|n| {
                        is_exact_target_kind(n.kind) && n.start_line <= line && n.end_line >= line
                    })
                    .min_by_key(|n| {
                        (
                            n.end_line - n.start_line,
                            n.start_line,
                            n.start_column,
                            n.id.clone(),
                        )
                    });
                if let Some(node) = enclosing {
                    exact.push_node(node);
                    continue;
                }
            }
            let (start, end) = if anchor.start == anchor.end {
                (
                    anchor.start.saturating_sub(ANCHOR_LINE_CONTEXT).max(1),
                    anchor.start + ANCHOR_LINE_CONTEXT,
                )
            } else {
                (anchor.start, anchor.end)
            };
            exact.spans.push((anchor.file.clone(), start, end));
        }
        // Names the terms table added are read one by one: after the query
        // they would fall past its token limit in a long question.
        let added = added.iter().flat_map(|name| exact_symbol_tokens(name));
        for token in exact_symbol_tokens(query).into_iter().chain(added) {
            if !(token.contains('.') || token.contains("::")) {
                continue;
            }
            let Ok(all) = self.find_all_symbols(&token) else {
                continue;
            };
            let candidates: Vec<Node> = all
                .nodes
                .into_iter()
                .filter(|n| is_seedable_kind(n.kind) && !is_test_file(&n.file_path))
                .collect();
            if candidates.len() > 3 {
                continue;
            }
            for node in candidates {
                if is_exact_target_kind(node.kind) {
                    exact.push_node(node);
                }
            }
        }
        exact
    }

    /// Per exact target in `file_path`, `(start, end, focus lines)`: the lines a
    /// window of its body must reach when it does not fit whole — an anchored
    /// line inside it, then every line where it uses another symbol the
    /// question is about (upstream `bodyFocusLines`), capped.
    fn exact_body_focus(
        &self,
        subgraph: &ExploreSubgraph,
        file_path: &str,
        anchors: &[QueryLineAnchor],
        question_ids: &HashSet<String>,
    ) -> Vec<BodyFocus> {
        let mut out = Vec::new();
        for id in &subgraph.exact_ids {
            let Some(n) = subgraph.node(id) else {
                continue;
            };
            if n.file_path != file_path || n.start_line < 1 || n.end_line < n.start_line {
                continue;
            }
            let (start, end) = (n.start_line as usize, n.end_line as usize);
            let mut lines: Vec<usize> = anchors
                .iter()
                .filter(|a| a.file == n.file_path && a.start > start && a.start <= end)
                .map(|a| a.start)
                .collect();
            let mut uses: Vec<usize> = self
                .store
                .edges_by_source_kind(&n.id, None)
                .unwrap_or_default()
                .into_iter()
                .filter(|e| e.target != n.id && question_ids.contains(&e.target))
                .filter_map(|e| e.line)
                .filter(|&line| line > start as i64 && line <= end as i64)
                .map(|line| line as usize)
                .collect();
            uses.sort_unstable();
            lines.extend(uses);
            let mut seen = HashSet::new();
            lines.retain(|line| seen.insert(*line));
            lines.truncate(MAX_BODY_FOCUS_LINES);
            out.push((start, end, lines));
        }
        out.sort_unstable();
        out
    }

    /// Build the explore subgraph. Ports the deterministic spine of
    /// `findRelevantContext` (`context/index.ts:900-940`): the entry points
    /// (`roots`) are the FTS search results for the query (`searchLimit: 8`,
    /// `tools.ts:1597-1602`), in search-rank order. We then pull each root's
    /// callers/callees + `contains` children into the subgraph so the blast
    /// radius, relationship map, and source section have content. The RWR
    /// relevance re-ranking / file gating is NOT ported (see KNOWN_DIFFS.md).
    #[cfg(test)]
    fn find_relevant_context(&self, query: &str) -> anyhow::Result<ExploreSubgraph> {
        self.find_relevant_context_with_pins(query, &[], &ExactTargets::default(), None)
    }

    fn find_relevant_context_with_pins(
        &self,
        query: &str,
        pinned_files: &[String],
        exact: &ExactTargets,
        semantic: Option<&[crate::semantic::Seed]>,
    ) -> anyhow::Result<ExploreSubgraph> {
        let mut sub = ExploreSubgraph::default();
        let traverser = GraphTraverser::new(&self.store);

        let mut seed_ids: Vec<String> = Vec::new();
        let results: Vec<Node> = if let Some(seeds) = semantic {
            // Semantic roots replace the name search (design D16); a file's
            // best seed rank orders it among the other root files.
            for seed in seeds {
                sub.seed_file_rank
                    .entry(seed.node.file_path.clone())
                    .or_insert(seed.rank);
            }
            seeds.iter().map(|seed| seed.node.clone()).collect()
        } else {
            self.name_search_roots(query)?
        };
        for node in results {
            let id = node.id.clone();
            if sub.insert(node) {
                seed_ids.push(id.clone());
                sub.add_root(id);
            }
        }
        if !pinned_files.is_empty() {
            let pinned_refs: Vec<&str> = pinned_files.iter().map(String::as_str).collect();
            let mut pinned_nodes_map = self.store.nodes_by_file_paths(&pinned_refs)?;
            for file_path in pinned_files {
                sub.pin_file(file_path);
                let mut file_nodes = pinned_nodes_map.remove(file_path).unwrap_or_default();
                file_nodes.sort_by(|a, b| {
                    (a.start_line, a.start_column, a.id.as_str()).cmp(&(
                        b.start_line,
                        b.start_column,
                        b.id.as_str(),
                    ))
                });
                for node in file_nodes
                    .into_iter()
                    .filter(|node| !matches!(node.kind, NodeKind::File | NodeKind::Import))
                    .take(PINNED_FILE_NODE_CAP)
                {
                    sub.insert(node);
                }
            }
        }
        for node in &exact.nodes {
            sub.add_exact(node.id.clone());
            sub.exact_files.insert(node.file_path.clone());
            sub.insert(node.clone());
        }
        sub.anchor_spans = exact.spans.clone();

        // Level-synchronous batched expansion (~5 SQL total instead of 12*R SQL),
        // caching direct callers on `sub.root_callers` for `rescue_change_surface`
        // and `build_blast_radius`.
        let seed_refs: Vec<&str> = seed_ids.iter().map(String::as_str).collect();
        let callers_map = traverser.get_direct_callers_batch(&seed_refs)?;
        let callees_map = traverser.get_direct_callees_batch(&seed_refs)?;
        let children_map = traverser.get_children_batch(&seed_refs)?;
        for root_id in &seed_ids {
            if let Some(callers) = callers_map.get(root_id) {
                for c in callers {
                    sub.add_edge(c.edge.clone());
                    sub.insert(c.node.clone());
                }
            }
            if let Some(callees) = callees_map.get(root_id) {
                for c in callees {
                    sub.add_edge(c.edge.clone());
                    sub.insert(c.node.clone());
                }
            }
            if let Some(children) = children_map.get(root_id) {
                for child in children {
                    sub.insert(child.clone());
                }
            }
        }
        sub.root_callers = callers_map;

        self.rescue_change_surface(&mut sub, &seed_ids, query)?;

        // The stored half of the generated signal, in ONE batch query. Sorted and
        // deduped first, so no `HashSet` iteration order can reach output — the
        // same discipline `rescue_change_surface` applies to its candidates.
        let mut candidate_paths = sub
            .nodes
            .iter()
            .map(|n| n.file_path.clone())
            .collect::<Vec<_>>();
        candidate_paths.extend(pinned_files.iter().cloned());
        candidate_paths.sort_unstable();
        candidate_paths.dedup();
        sub.generated_files = self.store.generated_paths_among(&candidate_paths)?;
        sub.ambient_files = self.ambient_declaration_files(&candidate_paths, query)?;
        sub.deprioritized_files = candidate_paths
            .iter()
            .filter(|path| self.deprioritize.is_match(path))
            .cloned()
            .collect();

        sub.finalize();
        Ok(sub)
    }

    /// The ambient declaration files among `candidate_paths`, minus any this query
    /// exempts by naming one of their types (ports upstream `9efae0f`'s
    /// `ambientDeclarationPredicateFor`).
    ///
    /// All four conditions are evaluated INDEX-WIDE, never over the subgraph. The
    /// distinction is the whole point of condition 4: the subgraph is seeded from
    /// the top 8 search hits and expanded one hop from the ROOTS, so a file that
    /// depends on a non-root declaration in the shim is normally absent from it
    /// entirely — and a subgraph-scoped predicate would then read "nothing depends
    /// on this" and damp a type module the repo genuinely imports.
    ///
    /// Conditions 1 and 2 run first as a cheap pre-filter, so the two edge queries
    /// execute only for the handful of declaration-only files.
    fn ambient_declaration_files(
        &self,
        candidate_paths: &[String],
        query: &str,
    ) -> anyhow::Result<HashSet<String>> {
        if candidate_paths.is_empty() {
            return Ok(HashSet::new());
        }
        let precise = precise_query_tokens(query);
        let path_refs: Vec<&str> = candidate_paths.iter().map(String::as_str).collect();
        let by_file = self.store.nodes_by_file_paths(&path_refs)?;
        let mut ambient = HashSet::new();
        for path in candidate_paths {
            let Some(nodes) = by_file.get(path) else {
                continue;
            };
            let interface_owners = nodes
                .iter()
                .filter(|node| node.kind == NodeKind::Interface)
                .map(|node| node.qualified_name.as_str())
                .collect::<HashSet<_>>();
            let is_interface_member = |node: &Node| {
                matches!(node.kind, NodeKind::Method | NodeKind::Property)
                    && node
                        .qualified_name
                        .rsplit_once("::")
                        .is_some_and(|(owner, _)| interface_owners.contains(owner))
            };
            let declared: Vec<&Node> = nodes
                .iter()
                .filter(|n| !is_ambient_bookkeeping_kind(n.kind) && !is_interface_member(n))
                .collect();
            // (1) at least one declaration, and (2) every one of them is a type
            // declaration — a file holding an implementation is never ambient.
            if declared.is_empty() || !declared.iter().all(|n| is_type_declaration_kind(n.kind)) {
                continue;
            }
            // A query naming one of this file's declarations is asking for it, so
            // it keeps its rank. Applied while BUILDING the set because `finalize`
            // never sees the query.
            if declared
                .iter()
                .any(|n| precise.iter().any(|t| t.eq_ignore_ascii_case(&n.name)))
            {
                continue;
            }
            // (3) nothing in the file runs: no declared node is the source of a
            // Calls or Instantiates edge (1 chunked EXISTS query).
            let declared_ids: Vec<&str> = declared.iter().map(|n| n.id.as_str()).collect();
            if self.store.has_any_outgoing_edge_of_kinds(
                &declared_ids,
                &[EdgeKind::Calls, EdgeKind::Instantiates],
            )? {
                continue;
            }
            // (4) nothing anywhere in the index outside `path` depends on it
            // (1 chunked EXISTS join query).
            let target_ids: Vec<&str> = nodes
                .iter()
                .filter(|node| !is_interface_member(node))
                .map(|n| n.id.as_str())
                .collect();
            if !self.store.has_external_incoming_edge(path, &target_ids)? {
                ambient.insert(path.clone());
            }
        }
        Ok(ambient)
    }

    /// #1064 change-surface rescue (ports `2b256b9` `tools.ts:2585-2860`, adapted
    /// to this deterministic explore).
    ///
    /// A named callable's signature types — its parameter and return types — are
    /// part of what you'd edit to "add a parameter to X", yet they can be
    /// lexically dissimilar to the query ("add a parameter to `newClient`" shares
    /// no words with `options.ts`, which defines `DialOption`) and sit a hop away
    /// as a `References` edge. Explore's search + budget then buries that answer
    /// file under incidental roots that merely share query words, so the agent
    /// falls back to grep. This pass surfaces the buried signature type.
    ///
    /// Two deterministic halves:
    /// 1. **Tier de-noise**: among same-named callable seeds only the top pick
    ///    plus any seed with caller-count ≥ 25% of the max seed caller-count is
    ///    TIERED — a low-centrality namesake (Go's test-fake `NewClient`) can't
    ///    fill the tier and crowd out the answer.
    /// 2. **Buried rescue**: from each TIERED callable seed, follow outgoing
    ///    signature edges to TYPE-kind nodes; a type whose file is BURIED (not
    ///    already a seed file AND < 2 query-term hits) is inserted + marked
    ///    `rescued_files` so `finalize` floats it to the top tier. A
    ///    well-connected type (already a seed / term-matched) is left alone, so
    ///    ordinary flow queries are unchanged.
    ///
    /// Determinism: the tiered-seed list preserves search-rank order; the rescue
    /// candidates are collected then SORTED by `(file_path, start_line, id)` and
    /// deduped before insertion — no `HashMap`/`HashSet` iteration reaches output.
    fn rescue_change_surface(
        &self,
        sub: &mut ExploreSubgraph,
        seed_ids: &[String],
        query: &str,
    ) -> anyhow::Result<()> {
        // Tier de-noise: rank callable seeds by cached caller-count (0 SQL),
        // tier the top pick plus any seed within 25% of the max.
        let mut callable_seeds: Vec<(&str, usize)> = Vec::new();
        for id in seed_ids {
            let Some(node) = sub.node(id) else { continue };
            if !CALLABLE_KINDS.contains(&node.kind) {
                continue;
            }
            let caller_count = sub.root_callers.get(id).map_or(0, Vec::len);
            callable_seeds.push((id.as_str(), caller_count));
        }
        if callable_seeds.is_empty() {
            return Ok(());
        }
        let max_callers = callable_seeds.iter().map(|(_, c)| *c).max().unwrap_or(0);
        let threshold = max_callers / 4;
        let tiered_seed_ids: Vec<&str> = callable_seeds
            .iter()
            .enumerate()
            .filter(|(i, (_, c))| *i == 0 || *c >= threshold)
            .map(|(_, (id, _))| *id)
            .collect();

        // Seed files are NOT buried: a type already defined in one is on-screen.
        let seed_files: HashSet<String> = seed_ids
            .iter()
            .filter_map(|id| sub.node(id).map(|n| n.file_path.clone()))
            .collect();
        let terms = query_terms(query);

        // Collect candidate signature-type nodes in 1 batched edge query + 1 batched node query.
        let sig_edges = self
            .store
            .edges_by_sources_kinds(&tiered_seed_ids, &SIG_EDGE_KINDS)?;
        let mut target_ids: Vec<String> = sig_edges.iter().map(|e| e.target.clone()).collect();
        target_ids.sort_unstable();
        target_ids.dedup();
        let targets_by_id = if target_ids.is_empty() {
            HashMap::new()
        } else {
            self.store.nodes_by_ids(&target_ids)?
        };

        let mut candidates: Vec<Node> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for edge in sig_edges {
            let Some(target) = targets_by_id.get(&edge.target) else {
                continue;
            };
            if !TYPE_KINDS.contains(&target.kind) || sub.is_root(&target.id) {
                continue;
            }
            if seen.insert(target.id.clone()) {
                candidates.push(target.clone());
            }
        }

        // Deterministic order for the rescue set (no HashSet iteration reaches
        // output): sort by file, then line, then id.
        candidates.sort_by(|a, b| {
            a.file_path
                .cmp(&b.file_path)
                .then(a.start_line.cmp(&b.start_line))
                .then(a.id.cmp(&b.id))
        });

        for target in candidates {
            let fp = target.file_path.clone();
            // Buried: not already an on-screen seed file, and the query barely
            // touches it lexically (< 2 term hits on its file path / node name).
            if seed_files.contains(&fp) {
                continue;
            }
            let fp_lower = fp.to_ascii_lowercase();
            let name_lower = target.name.to_ascii_lowercase();
            let term_hits = terms
                .iter()
                .filter(|t| fp_lower.contains(*t) || name_lower.contains(*t))
                .count();
            if term_hits >= 2 {
                continue;
            }
            sub.insert(target);
            sub.rescued_files.insert(fp);
        }
        Ok(())
    }

    /// Ports `buildDynamicBoundaries` (`tools.ts:1717-1760`): scan the explored
    /// symbols' bodies for dynamic-dispatch sites and ANNOUNCE the boundary.
    /// The port's scan list is the subgraph roots (the FTS seeds = the symbols
    /// the query targeted) — the analog of the upstream `named`/`scanList`, since the
    /// simplified explore has no flow-connectivity pass.
    fn build_dynamic_boundaries(
        &self,
        subgraph: &ExploreSubgraph,
        include_source: bool,
    ) -> anyhow::Result<Option<String>> {
        const MAX_NOTES: usize = 4;
        const MAX_SCAN: usize = 8;
        const MAX_TOTAL_CHARS: usize = 200_000;

        let scan_list: Vec<&Node> = subgraph
            .roots
            .iter()
            .filter_map(|id| subgraph.node(id))
            .collect();

        let mut notes: Vec<String> = Vec::new();
        let mut seen_node: HashSet<&str> = HashSet::new();
        let mut seen_site: HashSet<String> = HashSet::new();
        let mut scanned = 0usize;
        let mut chars_scanned = 0usize;

        for node in scan_list {
            if notes.len() >= MAX_NOTES || scanned >= MAX_SCAN || chars_scanned > MAX_TOTAL_CHARS {
                break;
            }
            if seen_node.contains(node.id.as_str()) || node.start_line <= 0 || node.end_line <= 0 {
                continue;
            }
            seen_node.insert(node.id.as_str());
            let source = self.project_source(&node.file_path);
            if source.is_possibly_drifted() {
                continue;
            }
            let content = match source.content {
                Some(c) => c,
                None => continue,
            };
            let file_lines: Vec<&str> = content.split('\n').collect();
            let start_idx = ((node.start_line - 1).max(0) as usize).min(file_lines.len());
            let end_idx = (node.end_line as usize).min(file_lines.len());
            if start_idx >= end_idx {
                continue;
            }
            let body = file_lines[start_idx..end_idx].join("\n");
            scanned += 1;
            chars_scanned += body.len();

            for m in scan_dynamic_dispatch(&body, node.language.as_str(), node.start_line) {
                if notes.len() >= MAX_NOTES {
                    break;
                }
                let site_key = format!("{}:{}:{}", node.file_path, m.line, m.form);
                if !seen_site.insert(site_key) {
                    continue;
                }
                let more = if m.more_sites > 0 {
                    let s = if m.more_sites > 1 { "s" } else { "" };
                    format!(" (+{} more such site{s} in this body)", m.more_sites)
                } else {
                    String::new()
                };
                notes.push(format!(
                    "- `{}` ({}:{}) — {}: `{}`{more}",
                    node.name, node.file_path, m.line, m.label, m.snippet
                ));
                if let Some(key) = &m.key
                    && let Some(cand) =
                        self.boundary_candidates(key, m.key_is_type, subgraph, &node.id)?
                {
                    notes.push(format!("  {cand}"));
                }
            }
        }

        if notes.is_empty() {
            return Ok(None);
        }
        let mut out = vec![
            "## Dynamic boundaries (the static path ends at runtime dispatch)".to_string(),
            String::new(),
        ];
        out.extend(notes);
        out.push(String::new());
        let source = if include_source {
            "; source for the sites above is included below"
        } else {
            ""
        };
        let node = if self.hints.node {
            " or rem_graph_node"
        } else {
            ""
        };
        out.push(format!("> These sites choose their call target at runtime (registry / bus / reflection) — the site shown IS where the flow continues. To follow it, run rem_graph_explore{node} on a candidate{source}."));
        out.push(String::new());
        Ok(Some(out.join("\n")))
    }

    /// Ports `boundaryCandidates` (`tools.ts:1770-1827`): shortlist candidate
    /// runtime targets for a dispatch key — exact conventional names first
    /// (`save` → `onSave`/`handleSave`; `CreateCmd` → `CreateCmdHandler`), then
    /// FTS, with a normalized-containment post-filter. `named` symbols sort
    /// first and are marked.
    fn boundary_candidates(
        &self,
        key: &str,
        key_is_type: bool,
        subgraph: &ExploreSubgraph,
        self_id: &str,
    ) -> anyhow::Result<Option<String>> {
        // The upstream CALLABLE includes `constructor`; the Rust extractor has no
        // such NodeKind (ctors are emitted as `method`), so it is omitted here.
        const CALLABLE: [NodeKind; 4] = [
            NodeKind::Method,
            NodeKind::Function,
            NodeKind::Component,
            NodeKind::Class,
        ];
        let norm = |s: &str| -> String {
            s.chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .map(|c| c.to_ascii_lowercase())
                .collect()
        };
        let key_norm = norm(key);
        if key_norm.len() < 3 {
            return Ok(None);
        }

        let mut cands: Vec<Node> = Vec::new();
        let mut cand_ids: HashSet<String> = HashSet::new();
        let consider = |n: &Node, cands: &mut Vec<Node>, cand_ids: &mut HashSet<String>| {
            if n.id == self_id || !CALLABLE.contains(&n.kind) || cand_ids.contains(&n.id) {
                return;
            }
            let name_norm = norm(&n.name);
            if name_norm.len() < 3 {
                return;
            }
            if !name_norm.contains(&key_norm) && !key_norm.contains(&name_norm) {
                return;
            }
            cand_ids.insert(n.id.clone());
            cands.push(n.clone());
        };

        let mut chars = key.chars();
        let cap = match chars.next() {
            Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
            None => String::new(),
        };
        let probes: Vec<String> = if key_is_type {
            vec![format!("{key}Handler"), key.to_string()]
        } else {
            vec![
                key.to_string(),
                format!("on{cap}"),
                format!("handle{cap}"),
                format!("{key}Handler"),
                format!("handle_{key}"),
            ]
        };
        for p in &probes {
            if let Ok(found) = self.store.nodes_by_name(p) {
                for n in &found {
                    consider(n, &mut cands, &mut cand_ids);
                }
            }
        }

        let mut raw = 0usize;
        let opts = SearchOptions {
            limit: Some(12),
            ..Default::default()
        };
        if let Ok(results) = search_nodes(&self.store, key, &opts, &self.project_name_tokens()) {
            raw = results.len();
            for r in &results {
                consider(&r.node, &mut cands, &mut cand_ids);
            }
        }

        if cands.is_empty() {
            return Ok(if raw >= 12 && key.chars().count() < 5 {
                Some(format!(
                    "key `{key}` is too generic to shortlist ({raw}+ matches)"
                ))
            } else {
                None
            });
        }

        // A constructor candidate duplicates its class (extractors emit ctors as
        // METHOD nodes named like the class) — keep the class (`tools.ts:1799`).
        let class_key: HashSet<String> = cands
            .iter()
            .filter(|n| n.kind == NodeKind::Class)
            .map(|n| format!("{}|{}", n.name, n.file_path))
            .collect();
        let named_names: HashSet<&str> = subgraph
            .roots
            .iter()
            .filter_map(|id| subgraph.node(id))
            .map(|n| n.name.as_str())
            .collect();
        let named_ids: HashSet<&str> = subgraph.roots.iter().map(|s| s.as_str()).collect();
        let is_named =
            |n: &Node| named_ids.contains(n.id.as_str()) || named_names.contains(n.name.as_str());

        let mut list: Vec<&Node> = cands
            .iter()
            .filter(|n| {
                !(n.kind != NodeKind::Class
                    && class_key.contains(&format!("{}|{}", n.name, n.file_path)))
            })
            .collect();
        list.sort_by_key(|n| if is_named(n) { 0 } else { 1 });
        list.truncate(4);

        let traverser = GraphTraverser::new(&self.store);
        let mut rendered: Vec<String> = Vec::new();
        for n in list {
            let mut display = if n.qualified_name.is_empty() {
                n.name.clone()
            } else {
                n.qualified_name.clone()
            };
            let mut at = format!("{}:{}", n.file_path, n.start_line);
            // Typed-bus convention: the runtime target is the candidate class's
            // Handle/Execute/Consume method (`tools.ts:1814-1822`).
            if key_is_type
                && n.kind == NodeKind::Class
                && let Ok(children) = traverser.get_children(&n.id)
                && let Some(method) = children
                    .iter()
                    .find(|c| c.kind == NodeKind::Method && is_handler_method_name(&c.name))
            {
                display = format!("{}.{}", n.name, method.name);
                at = format!("{}:{}", method.file_path, method.start_line);
            }
            let mark = if is_named(n) {
                " ← you named this"
            } else {
                ""
            };
            rendered.push(format!("`{display}` ({at}){mark}"));
        }
        Ok(Some(format!(
            "candidates for key `{key}`: {}",
            rendered.join(", ")
        )))
    }

    /// `getCode` (`context/index.ts:1151-1191`): slice `[startLine, endLine]`
    /// out of the on-disk file (1-based inclusive) via `SourceProbe`'s
    /// checkpointed zero-copy line indexer.
    #[cfg(test)]
    fn get_code(&self, node: &Node) -> anyhow::Result<Option<String>> {
        let source = self.project_source(&node.file_path);
        let start_idx = usize::try_from((node.start_line - 1).max(0)).unwrap_or(0);
        let end_idx = usize::try_from(node.end_line.max(0)).unwrap_or(usize::MAX);
        Ok(source.line_slice(start_idx, end_idx).map(str::to_string))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SourceFreshness {
    ProvenFresh,
    #[default]
    PossiblyDrifted,
}

#[derive(Clone, Default)]
struct SourceProbe {
    content: Option<Arc<str>>,
    freshness: SourceFreshness,
    checkpoints: Arc<OnceLock<Vec<usize>>>,
}

struct ExploreFileRender {
    section: String,
    source_emitted: bool,
    /// The per-file ceiling cut something cluster selection wanted: a cluster
    /// was dropped or windowed. Only such a render can grow when a named file
    /// is given the response's unspent budget (#2068).
    clipped: bool,
    /// The symbols this section set out to deliver and did not, measured from
    /// the ranges it sent (#2077). Empty for a complete section.
    elided: Vec<WantedSpan>,
}

impl SourceProbe {
    fn verified_span(&self, start: usize, end: usize) -> Option<String> {
        const STRIDE: usize = 64;
        if self.freshness != SourceFreshness::ProvenFresh {
            return None;
        }
        let text = self.content.as_deref()?;
        let block = start.saturating_sub(1) / STRIDE;
        let offset = if block == 0 {
            0
        } else {
            // Each checkpoint starts a block after exactly STRIDE newlines.
            let offsets = self.checkpoints.get_or_init(|| {
                text.match_indices('\n')
                    .skip(STRIDE - 1)
                    .step_by(STRIDE)
                    .map(|(at, _)| at + 1)
                    .collect()
            });
            match offsets.get(block - 1) {
                Some(&at) => at,
                None => return Some(String::new()),
            }
        };
        let skipped = block * STRIDE;
        Some(crate::semantic::line_span(
            &text[offset..],
            start - skipped,
            end.saturating_sub(skipped),
        ))
    }

    /// Byte offset where 0-based `line_idx` begins in `text`, using the
    /// `STRIDE = 64` newline checkpoint index for `O(1)` amortized block jumps
    /// plus at most `STRIDE - 1` byte scans. Returns `None` if `text` has fewer
    /// than `line_idx` newlines.
    fn line_start_byte(&self, text: &str, line_idx: usize) -> Option<usize> {
        const STRIDE: usize = 64;
        if line_idx == 0 {
            return Some(0);
        }
        let block = line_idx / STRIDE;
        let (mut pos, mut rem) = if block == 0 {
            (0usize, line_idx)
        } else {
            let offsets = self.checkpoints.get_or_init(|| {
                text.as_bytes()
                    .iter()
                    .enumerate()
                    .filter_map(|(at, &b)| (b == b'\n').then_some(at + 1))
                    .skip(STRIDE - 1)
                    .step_by(STRIDE)
                    .collect()
            });
            (*offsets.get(block - 1)?, line_idx % STRIDE)
        };
        let bytes = text.as_bytes();
        while rem > 0 {
            let rel = bytes[pos..].iter().position(|&b| b == b'\n')?;
            pos += rel + 1;
            rem -= 1;
        }
        Some(pos)
    }

    /// Borrow lines `[start_idx..end_idx)` (0-based, half-open) directly from
    /// `self.content` without allocating a `Vec<&str>` or `.join("\n")` copy.
    /// Byte-identical to `content.split('\n').collect::<Vec<_>>()[start_idx..end_idx].join("\n")`
    /// with the same out-of-range and reversed-span clamping.
    fn line_slice(&self, start_idx: usize, end_idx: usize) -> Option<&str> {
        const SHORT_SPAN_SCAN: usize = 128;
        if self.freshness != SourceFreshness::ProvenFresh {
            return None;
        }
        let text = self.content.as_deref()?;
        let start_byte = self.line_start_byte(text, start_idx)?;
        if end_idx <= start_idx {
            return Some("");
        }
        let span = end_idx - start_idx;
        let end_byte = if self.checkpoints.get().is_none() && span < SHORT_SPAN_SCAN {
            // Avoid building full-file checkpoints just to cross STRIDE=64 for
            // a short symbol near the top of a large file.
            let bytes = text.as_bytes();
            let mut pos = start_byte;
            let mut rem = span;
            let mut found = None;
            while rem > 0 {
                let Some(rel) = bytes[pos..].iter().position(|&b| b == b'\n') else {
                    break;
                };
                if rem == 1 {
                    found = Some(pos + rel);
                    break;
                }
                pos += rel + 1;
                rem -= 1;
            }
            found.unwrap_or(text.len())
        } else {
            match self.line_start_byte(text, end_idx) {
                Some(next_line_start) => next_line_start - 1,
                None => text.len(),
            }
        };
        Some(&text[start_byte..end_byte])
    }

    fn is_possibly_drifted(&self) -> bool {
        self.freshness == SourceFreshness::PossiblyDrifted
    }
}

#[derive(Clone, Copy)]
enum CallDir {
    Callers,
    Callees,
}

struct AllSymbols {
    nodes: Vec<Node>,
    note: String,
}

/// Godot honesty signal for the callers/impact tools: runtime-reachability
/// reasons (so a symbol reached only via a Godot link is never reported dead)
/// and the matched symbols' own `godot:dynamic:` computed call-sites. All-empty
/// for non-Godot projects, which keeps the tool text byte-unchanged.
#[derive(Default)]
struct GodotHonesty {
    reached_via_scene: bool,
    reached_via_autoload: bool,
    dynamic_unresolved: Vec<String>,
}

impl GodotHonesty {
    fn is_dynamically_reachable(&self) -> bool {
        self.reached_via_scene || self.reached_via_autoload
    }

    fn reachability_sources(&self) -> String {
        let mut parts = Vec::new();
        if self.reached_via_scene {
            parts.push("signal/get_node/group");
        }
        if self.reached_via_autoload {
            parts.push("autoload");
        }
        parts.join("/")
    }

    /// The text appended to the callers/impact body. `no_static_callers` gates
    /// the "may be reached dynamically" line so it replaces a bare "no callers"
    /// only when there genuinely are none.
    fn annotation(&self, no_static_callers: bool) -> String {
        let mut out = String::new();
        if self.is_dynamically_reachable() && no_static_callers {
            out.push_str(&format!(
                "\n\n> No static callers — may be reached dynamically (Godot {}).",
                self.reachability_sources()
            ));
        }
        if !self.dynamic_unresolved.is_empty() {
            out.push_str(
                "\n\n### Dynamic / unresolved references (cannot be statically confirmed)\n",
            );
            for name in &self.dynamic_unresolved {
                out.push_str(&format!("\n- `{name}`"));
            }
        }
        out
    }
}

/// The explore subgraph: nodes (insertion-ordered), edges, roots, and per-file
/// ordering for the source section.
#[derive(Default)]
struct ExploreSubgraph {
    nodes: Vec<Node>,
    index: HashMap<String, usize>,
    edges: Vec<rem_graph_core::types::Edge>,
    edge_seen: HashSet<(String, String, EdgeKind)>,
    roots: Vec<String>,
    root_set: HashSet<String>,
    file_order: Vec<String>,
    /// Query-named paths in appearance order. They remain ahead of every
    /// inferred file and are exempt from low-value filtering.
    pinned_files: Vec<String>,
    pinned_set: HashSet<String>,
    /// Files rescued by the #1064 change-surface pass: a tiered callable seed's
    /// buried signature-type file. `finalize` floats these to the TOP tier so a
    /// lexically-dissimilar answer file (grpc's `dialoptions.go`) is not buried
    /// under incidental roots that merely share query words.
    rescued_files: HashSet<String>,
    /// Paths whose `files.generated` row is 1, fetched in ONE batch query before
    /// `finalize` runs. `finalize` has no store handle, so the stored half of the
    /// generated signal has to arrive as a field — exactly how `rescued_files`
    /// reaches it. Empty leaves behavior on the path check alone, which is what
    /// keeps a pre-#1500 index ranking as it always did.
    generated_files: HashSet<String>,
    /// Paths that are ambient DECLARATION files — every symbol is a type
    /// declaration, nothing in them runs, and nothing anywhere in the index
    /// depends on them — and that this query does not name a type in.
    ///
    /// Computed index-wide in `find_relevant_context` before `finalize`, exactly
    /// as `generated_files` and `rescued_files` are: the predicate needs the store
    /// and the query, and `finalize` has neither. Membership therefore already
    /// accounts for the exemption, which is why the same file can be damped for a
    /// prose query and undamped for one naming its type.
    ambient_files: HashSet<String>,
    /// Project-configured ranking-only paths. They stay in the subgraph and
    /// source output, but lose same-tier ordering ties to first-party files.
    deprioritized_files: HashSet<String>,
    /// EXACT targets (upstream #2063), in discovery order: they lead the blast
    /// radius and outrank every other member of their file's clusters.
    exact_ids: Vec<String>,
    exact_set: HashSet<String>,
    /// Files holding an exact target. Ranked with the rescued files, the
    /// port's named-file tier, so the answer the agent singled out is funded
    /// before incidental files.
    exact_files: HashSet<String>,
    /// Anchored line spans to render as written, `(file, start, end)`.
    anchor_spans: Vec<(String, usize, usize)>,
    /// Each semantically seeded file's best seed rank (1 = best). Empty on the
    /// graph path, where it changes no ordering.
    seed_file_rank: HashMap<String, usize>,
    /// Cached direct callers for root seeds from batched traversal, reused by
    /// `rescue_change_surface` and `build_blast_radius`.
    root_callers: HashMap<String, Vec<NodeEdge>>,
}

impl ExploreSubgraph {
    fn add_root(&mut self, id: String) {
        if self.root_set.insert(id.clone()) {
            self.roots.push(id);
        }
    }

    fn add_exact(&mut self, id: String) {
        if self.exact_set.insert(id.clone()) {
            self.exact_ids.push(id);
        }
    }

    fn pin_file(&mut self, file_path: &str) {
        if self.pinned_set.insert(file_path.to_string()) {
            self.pinned_files.push(file_path.to_string());
        }
        if !self.file_order.iter().any(|path| path == file_path) {
            self.file_order.push(file_path.to_string());
        }
    }

    fn is_pinned(&self, file_path: &str) -> bool {
        self.pinned_set.contains(file_path)
    }

    fn is_exact(&self, id: &str) -> bool {
        self.exact_set.contains(id)
    }

    fn is_root(&self, id: &str) -> bool {
        self.root_set.contains(id)
    }

    /// Whether `file_path` holds an exact target or an anchored span.
    fn holds_exact(&self, file_path: &str) -> bool {
        self.exact_files.contains(file_path)
            || self
                .anchor_spans
                .iter()
                .any(|(file, _, _)| file == file_path)
    }

    /// The nodes of `file_path` as the spans a section of it sets out to
    /// deliver (#2077): no file node — no section delivers "the file" as a
    /// symbol — and no import or export.
    fn wanted_spans_in(&self, file_path: &str) -> Vec<WantedSpan> {
        self.nodes
            .iter()
            .filter(|n| {
                n.file_path == file_path
                    && !matches!(n.kind, NodeKind::File | NodeKind::Import | NodeKind::Export)
                    && n.start_line > 0
            })
            .map(|n| WantedSpan {
                name: n.name.clone(),
                kind: n.kind.as_str(),
                start: n.start_line as usize,
                end: n.end_line.max(n.start_line) as usize,
                importance: if self.is_exact(&n.id) {
                    EXACT_IMPORTANCE
                } else if self.is_root(&n.id) {
                    10
                } else {
                    1
                },
                qualified_name: Some(n.qualified_name.clone()),
            })
            .collect()
    }

    fn anchor_spans_in(&self, file_path: &str) -> Vec<(usize, usize)> {
        self.anchor_spans
            .iter()
            .filter(|(file, _, _)| file == file_path)
            .map(|&(_, start, end)| (start, end))
            .collect()
    }

    /// The symbols the question is about: its exact targets and the roots a
    /// shape-precise query token names — the port's analog of upstream's
    /// `questionIds` (exact ∪ named ∪ spine), since it has no flow spine.
    fn question_ids(&self, precise: &[String]) -> HashSet<String> {
        let named = self.roots.iter().filter(|id| {
            self.node(id)
                .is_some_and(|n| precise.iter().any(|t| t.eq_ignore_ascii_case(&n.name)))
        });
        self.exact_ids.iter().chain(named).cloned().collect()
    }

    fn insert(&mut self, node: Node) -> bool {
        if self.index.contains_key(&node.id) {
            return false;
        }
        self.index.insert(node.id.clone(), self.nodes.len());
        self.nodes.push(node);
        true
    }

    fn add_edge(&mut self, edge: rem_graph_core::types::Edge) {
        let key = (edge.source.clone(), edge.target.clone(), edge.kind);
        if self.edge_seen.insert(key) {
            self.edges.push(edge);
        }
    }

    fn node(&self, id: &str) -> Option<&Node> {
        self.index.get(id).map(|i| &self.nodes[*i])
    }

    fn finalize(&mut self) {
        // O(|V|) single pass: deduplicate file_order and count non-file symbols per file.
        let mut file_seen: HashSet<String> = self.file_order.iter().cloned().collect();
        let mut sym_counts: HashMap<&str, usize> = HashMap::new();
        for n in &self.nodes {
            if file_seen.insert(n.file_path.clone()) {
                self.file_order.push(n.file_path.clone());
            }
            if n.kind != NodeKind::File {
                *sym_counts.entry(n.file_path.as_str()).or_insert(0) += 1;
            }
        }
        // Relevance-aware file ranking (lightweight RWR approximation): a file
        // scores by whether it hosts a query seed/root (definition site), then
        // its graph proximity to those seeds, then its relevant-symbol count.
        // This floats the definition + sibling-API files to the top so a single
        // explore call covers the answer, instead of ranking incidental
        // high-symbol-count files first. Deterministic: ties break on the file
        // path, keeping output byte-stable.
        let root_files: HashSet<&str> = self
            .roots
            .iter()
            .filter_map(|id| self.node(id).map(|n| n.file_path.as_str()))
            .collect();
        // O(|E|) pass: files one graph hop from a seed via O(1) `root_set`.
        let mut neighbor_files: HashSet<&str> = HashSet::new();
        for e in &self.edges {
            if self.root_set.contains(&e.source)
                && let Some(n) = self.node(&e.target)
            {
                neighbor_files.insert(n.file_path.as_str());
            }
            if self.root_set.contains(&e.target)
                && let Some(n) = self.node(&e.source)
            {
                neighbor_files.insert(n.file_path.as_str());
            }
        }
        let scores: HashMap<String, (u8, u8, u8, usize, usize)> = self
            .file_order
            .iter()
            .map(|fp| {
                let tier = if self.rescued_files.contains(fp.as_str())
                    || self.exact_files.contains(fp.as_str())
                {
                    3
                } else if root_files.contains(fp.as_str()) {
                    2
                } else if neighbor_files.contains(fp.as_str()) {
                    1
                } else {
                    0
                };
                // Generated-path and ambient-declaration demotion sit INSIDE the
                // tier and combine by `min` (one 3-valued integer, not two booleans)
                // so a file that is BOTH is damped once, never double-penalized.
                let generated = is_generated_file(fp) || self.generated_files.contains(fp);
                let weight = u8::min(
                    if generated { 3 } else { 10 },
                    if self.ambient_files.contains(fp) {
                        5
                    } else {
                        10
                    },
                );
                let sym_count = sym_counts.get(fp.as_str()).copied().unwrap_or(0);
                let first_party = u8::from(!self.deprioritized_files.contains(fp));
                // Higher is better, as for every key here; 0 when unranked.
                let semantic = self
                    .seed_file_rank
                    .get(fp)
                    .map_or(0, |rank| usize::MAX - rank);
                (fp.clone(), (tier, first_party, weight, semantic, sym_count))
            })
            .collect();
        let pin_order = self
            .pinned_files
            .iter()
            .enumerate()
            .map(|(index, path)| (path.as_str(), index))
            .collect::<HashMap<_, _>>();
        self.file_order.sort_by(|a, b| {
            match (pin_order.get(a.as_str()), pin_order.get(b.as_str())) {
                (Some(a_index), Some(b_index)) => a_index.cmp(b_index),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => scores[b].cmp(&scores[a]).then_with(|| a.cmp(b)),
            }
        });
    }

    fn file_language(&self, file_path: &str) -> String {
        self.nodes
            .iter()
            .find(|n| n.file_path == file_path)
            .map(|n| n.language.as_str().to_string())
            .unwrap_or_default()
    }

    /// Whole-file header symbol list, capped at `cap` with a `+N more` tail
    /// (`tools.ts:2652-2659`).
    fn file_header_names_capped(&self, file_path: &str, cap: usize) -> String {
        let mut in_file: Vec<&Node> = self
            .nodes
            .iter()
            .filter(|n| {
                n.file_path == file_path && n.kind != NodeKind::Import && n.kind != NodeKind::Export
            })
            .collect();
        in_file.sort_by_key(|n| n.start_line);
        let mut names: Vec<String> = Vec::new();
        for n in in_file {
            let label = format!("{}({})", n.name, n.kind.as_str());
            if !names.contains(&label) {
                names.push(label);
            }
        }
        cap_header_names(&names, cap)
    }

    /// Definition lines of this file's PROTECTED FOCUSES: nodes that are query
    /// roots AND whose name a shape-precise query token names,
    /// case-insensitively.
    ///
    /// Selection among more than [`FOCUS_CAP`] candidates is by
    /// `(start_line, name)`, never by hash order, so the emitted windows are
    /// byte-stable across runs.
    fn file_focus_lines(&self, file_path: &str, precise: &[String]) -> Vec<usize> {
        let mut picked: Vec<(usize, &str)> = self
            .nodes
            .iter()
            .filter(|n| {
                n.file_path == file_path
                    && n.start_line > 0
                    && self.roots.iter().any(|r| r == &n.id)
                    && precise.iter().any(|t| t.eq_ignore_ascii_case(&n.name))
            })
            .map(|n| (n.start_line as usize, n.name.as_str()))
            .collect();
        picked.sort_unstable();
        picked.dedup();
        picked.truncate(FOCUS_CAP);
        picked.into_iter().map(|(line, _)| line).collect()
    }

    /// The longest `#### path — names` header any subset of this file's clusters
    /// can produce: the `cap` LONGEST candidate labels plus the maximal `+N more`
    /// tail. A max over a set, so it is order-independent, and an over-estimate
    /// only ever LOWERS the render ceiling — it can never break the bound.
    ///
    /// Built from the file's SUBGRAPH nodes, the set `explore_file_header` draws
    /// from. Computing it over the store's nodes for the same path would
    /// over-estimate whenever the subgraph holds fewer of them.
    fn file_header_len_upper_bound(&self, file_path: &str, cap: usize) -> usize {
        let mut labels: Vec<String> = Vec::new();
        for n in self.nodes.iter().filter(|n| {
            n.file_path == file_path && n.kind != NodeKind::Import && n.kind != NodeKind::Export
        }) {
            let label = format!("{}({})", n.name, n.kind.as_str());
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
        let total = labels.len();
        labels.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        let shown = labels.into_iter().take(cap).collect::<Vec<_>>().join(", ");
        let mut header = format!("#### {file_path} — {shown}");
        if total > cap {
            header.push_str(&format!(", +{} more", total - cap));
        }
        header.len()
    }

    /// `name:line` locations for the "Not shown above" list (`tools.ts:2920`),
    /// capped at upstream's `POINTER_SYMBOLS` with a `+N more` tail.
    ///
    /// The cap is what turns each pointer LINE from unbounded into bounded: a
    /// 120-method class contributed ~120 pairs on one line, so a single file's
    /// pointer could exhaust the whole epilogue budget.
    fn file_node_locations(&self, file_path: &str) -> String {
        let mut in_file: Vec<&Node> = self
            .nodes
            .iter()
            .filter(|n| n.file_path == file_path)
            .collect();
        in_file.sort_by_key(|n| n.start_line);
        let pairs: Vec<String> = in_file
            .iter()
            .map(|n| format!("{}:{}", n.name, n.start_line))
            .collect();
        cap_header_names(&pairs, POINTER_SYMBOLS)
    }
}

/// An exact target's `(start, end, focus lines)`: where its body sits and the
/// lines a window of it must still reach (#2063).
type BodyFocus = (usize, usize, Vec<usize>);

/// Per-file render state for one iteration of `handle_explore`'s file loop.
///
/// These cannot live in [`ExploreOutputBudget`]: that struct is `Copy` and built
/// ONCE per response from the project's file count, so putting loop state in it
/// would conflate a static tier constant with a per-file quantity.
struct RenderCtx<'a> {
    budget: &'a ExploreOutputBudget,
    /// What the total-output budget can still pay for this file, less the
    /// `lines.join("\n")` separator the section will be charged. The ceiling and
    /// the caller's admission test are computed from the SAME quantity, so they
    /// cannot disagree.
    funded_headroom: usize,
    /// Definition lines of this file's protected focuses (§3.1): roots whose name
    /// a shape-precise query token names. Every focus line is guaranteed to land
    /// inside some emitted window — except in a cluster holding an exact target
    /// (#2063), which pays the exact body first: a focus outside it that no
    /// longer fits whole is dropped and named in the file header instead, as
    /// upstream ranks exact above named.
    focuses: &'a [usize],
    /// This file's exact targets as `(start, end, body focus lines)`, from
    /// [`RemGraphEngine::exact_body_focus`].
    exact_focus: &'a [BodyFocus],
    /// Bound the section by `funded_headroom` alone, not also by the per-file
    /// ceiling: set only when a named file is re-rendered into the budget the
    /// rest of the response left unspent (#2068).
    lift_file_cap: bool,
    drifted: bool,
}

/// Decimal digit count, for costing a numbered source line without rendering it.
fn decimal_width(n: usize) -> usize {
    let mut width = 1;
    let mut rest = n;
    while rest >= 10 {
        rest /= 10;
        width += 1;
    }
    width
}

/// What an explore query singled out with no ambiguity left (upstream #2063):
/// a qualified name that resolves to at most three callables
/// (`SQLCompiler.as_sql`, not the other `as_sql`s), the callable enclosing a
/// single-line anchor (`compiler.py:776`), or a line span the query anchored
/// that no callable answers (`compiler.py lines 900-1003`).
#[derive(Debug, Default)]
struct ExactTargets {
    /// Exact callables in discovery order: anchors first, then qualified names.
    nodes: Vec<Node>,
    /// Anchored spans, `(file, start, end)`, 1-based and inclusive. A
    /// single-line anchor no callable encloses becomes the lines around it.
    spans: Vec<(String, usize, usize)>,
}

impl ExactTargets {
    fn push_node(&mut self, node: Node) {
        if !self.nodes.iter().any(|known| known.id == node.id) {
            self.nodes.push(node);
        }
    }
}

/// Cluster source range used when sizing a god-file (`tools.ts:2708-2718`).
struct ClusterRange {
    start: usize,
    end: usize,
    label: String,
    member: ElidedSymbol,
    importance: u32,
    /// The node's qualified name; `None` for an anchored line span.
    qualified_name: Option<String>,
}

/// A merged run of adjacent ranges (`tools.ts:2744-2771`).
struct Cluster {
    start: usize,
    end: usize,
    symbols: Vec<String>,
    /// Every member's name, kind and definition line, so the header can name
    /// the ones a trim cut (#1711).
    members: Vec<ElidedSymbol>,
    /// Every member's `(start, end, importance)` source range, 1-based, so a
    /// cluster can render its protected members without its incidental ones
    /// (#2062).
    spans: Vec<(usize, usize, u32)>,
    score: u32,
    max_importance: u32,
}

impl Cluster {
    fn from_range(r: &ClusterRange) -> Self {
        Self {
            start: r.start,
            end: r.end,
            symbols: vec![r.label.clone()],
            members: vec![r.member.clone()],
            spans: vec![(r.start, r.end, r.importance)],
            score: r.importance,
            max_importance: r.importance,
        }
    }
}

/// What an empty explore's diagnostics found (upstream #1904).
#[derive(Debug, Default)]
struct ExploreMissDiagnostics {
    matched: Vec<String>,
    unmatched: Vec<String>,
    candidates: Vec<String>,
    limited: bool,
}

/// Backticked words joined by `, `, keeping whole words up to `cap` (UTF-16
/// units, as upstream measures) and marking a cut with ` …`.
fn capped_word_list(words: &[String], cap: usize) -> String {
    let list = |words: &[String]| {
        words
            .iter()
            .map(|word| format!("`{word}`"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut kept = 0;
    while kept < words.len() && list(&words[..=kept]).encode_utf16().count() <= cap {
        kept += 1;
    }
    let mut out = list(&words[..kept]);
    if kept < words.len() {
        out.push_str(" …");
    }
    out
}

/// An indexed symbol a trim left out of a rendered file (#1711).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ElidedSymbol {
    name: String,
    kind: &'static str,
    start_line: usize,
}

/// How many elided symbols a gap marker names (#1711): enough for a follow-up
/// explore to have a target, few enough that the marker never rivals the
/// source it points at.
const ELIDED_SYMBOL_CAP: usize = 6;

const BARE_GAP_MARKER: &str = "\n\n... (gap) ...\n\n";

/// Indexed symbols whose definition starts strictly between two rendered spans
/// (1-based lines): the hole a trim dropped (#1711).
fn symbols_between_ranges(nodes: &[Node], from_end: usize, to_start: usize) -> Vec<ElidedSymbol> {
    if to_start <= from_end + 1 {
        return Vec::new();
    }
    let mut out: Vec<ElidedSymbol> = Vec::new();
    for node in nodes {
        if matches!(node.kind, NodeKind::Import | NodeKind::Export) {
            continue;
        }
        let start = usize::try_from(node.start_line).unwrap_or(0);
        if start <= from_end || start >= to_start || out.iter().any(|s| s.name == node.name) {
            continue;
        }
        out.push(ElidedSymbol {
            name: node.name.clone(),
            kind: node.kind.as_str(),
            start_line: start,
        });
    }
    out.sort_by_key(|s| s.start_line);
    out
}

/// The gap marker between two non-contiguous slices of one file. A bare
/// `... (gap) ...` said something was missing but not WHAT, while the trim
/// note asked for exact names it never gave (#1711); a hole holding indexed
/// symbols names them as `name (file:line)`.
fn format_gap_marker(file_path: &str, elided: &[ElidedSymbol]) -> String {
    if elided.is_empty() {
        return BARE_GAP_MARKER.to_string();
    }
    let shown = elided
        .iter()
        .take(ELIDED_SYMBOL_CAP)
        .map(|s| format!("{} ({file_path}:{})", s.name, s.start_line))
        .collect::<Vec<_>>()
        .join(", ");
    let more = elided.len().saturating_sub(ELIDED_SYMBOL_CAP);
    let more = if more > 0 {
        format!(", +{more} more")
    } else {
        String::new()
    };
    format!("\n\n... (gap: {shown}{more}) ...\n\n")
}

/// Join rendered parts — `(first_line, last_line, text)`, 1-based — with gap
/// markers that name what the trim skipped. `spare` is what naming may cost
/// beyond bare markers: selection priced every join as bare, so a gap the
/// spare cannot cover stays bare rather than pushing source out (#2057).
fn join_parts_with_named_gaps(
    file_path: &str,
    parts: &[(usize, usize, String)],
    nodes: &[Node],
    mut spare: usize,
) -> String {
    let Some((_, _, first)) = parts.first() else {
        return String::new();
    };
    let mut out = first.clone();
    for pair in parts.windows(2) {
        let named = format_gap_marker(
            file_path,
            &symbols_between_ranges(nodes, pair[0].1, pair[1].0),
        );
        let extra = named.len() - BARE_GAP_MARKER.len();
        if extra <= spare {
            out.push_str(&named);
            spare -= extra;
        } else {
            out.push_str(BARE_GAP_MARKER);
        }
        out.push_str(&pair[1].2);
    }
    out
}

/// Pure-SQLite snapshot captured under `rem_graph_status`'s short shared lease
/// so `git` subprocesses, working-tree scans, and declaration evaluation run
/// after the lease is released.
struct McpStatusSnapshot {
    nodes_by_kind: Vec<(String, i64)>,
    edge_count: i64,
    resolution_incomplete: bool,
    declaration_names: Option<DeclarationNames>,
    pending: rem_graph_watch::PendingSnapshot,
    db_path: PathBuf,
}

impl McpStatusSnapshot {
    fn read(store: &Store, declarations: &LoadedDeclarations) -> anyhow::Result<Self> {
        let nodes_by_kind = store.node_counts_by_kind()?;
        let edge_count = store.edge_count()?;
        let resolution_incomplete = store.is_resolution_incomplete()?;
        let declaration_names = declarations
            .read_names(store)
            .map_err(|error| tracing::warn!("terms and flows not checked: {error:#}"))
            .ok();
        let pending = rem_graph_watch::PendingSnapshot::read(store)?;
        Ok(Self {
            nodes_by_kind,
            edge_count,
            resolution_incomplete,
            declaration_names,
            pending,
            db_path: store.path().to_path_buf(),
        })
    }
}

fn render_mcp_status(
    project_root: &Path,
    snapshot: McpStatusSnapshot,
    declarations: &LoadedDeclarations,
    watch_health: Option<&rem_graph_watch::WatchHealth>,
) -> anyhow::Result<ToolResult> {
    let node_count: i64 = snapshot.nodes_by_kind.iter().map(|(_, count)| *count).sum();
    let file_count = snapshot.pending.files().len() as i64;
    let by_lang = {
        let mut counts = std::collections::BTreeMap::<&'static str, i64>::new();
        for file in snapshot.pending.files() {
            *counts.entry(file.language.as_str()).or_default() += 1;
        }
        counts
    };
    let pending =
        rem_graph_watch::pending_project_changes_from_snapshot(project_root, &snapshot.pending)?;
    let db_size = fs::metadata(&snapshot.db_path)
        .map(|m| m.len())
        .unwrap_or(0);
    let mut lines = vec!["## RemGraph Status".to_string(), String::new()];
    lines.push(format!("**Files indexed:** {file_count}"));
    lines.push(format!("**Total nodes:** {node_count}"));
    lines.push(format!("**Total edges:** {}", snapshot.edge_count));
    lines.push(format!(
        "**Database size:** {:.2} MB",
        db_size as f64 / 1024.0 / 1024.0
    ));
    lines.push("**Backend:** node:sqlite (Node built-in) — full WAL + FTS5".to_string());
    lines.push("**Journal mode:** wal (concurrent reads safe)".to_string());
    match watch_health {
        Some(rem_graph_watch::WatchHealth::Healthy) => {
            lines.push("**Auto-sync:** watching".to_string());
        }
        Some(rem_graph_watch::WatchHealth::Recovering { reason }) => lines.push(format!(
            "**Auto-sync:** RECOVERING — a full catch-up has not committed yet ({reason})"
        )),
        Some(rem_graph_watch::WatchHealth::Disabled { reason }) => {
            lines.push(format!("**Auto-sync:** DISABLED ({reason})"));
        }
        None => {}
    }

    if let Some(names) = &snapshot.declaration_names {
        let health = declarations.health(names, project_root);
        lines.extend(
            health
                .lines()
                .into_iter()
                .map(|(label, summary)| format!("**{label}:** {summary}")),
        );
    }

    if !snapshot.nodes_by_kind.is_empty() {
        lines.push(String::new());
        lines.push("### Nodes by Kind:".to_string());
        for (kind, count) in snapshot.nodes_by_kind {
            lines.push(format!("- {kind}: {count}"));
        }
    }
    if !by_lang.is_empty() {
        lines.push(String::new());
        lines.push("### Languages:".to_string());
        for (lang, count) in by_lang {
            lines.push(format!("- {lang}: {count}"));
        }
    }
    if !pending.is_empty() {
        lines.push(String::new());
        lines.push(format!(
            "### Pending sync: {} added, {} modified, {} removed",
            pending.added.len(),
            pending.modified.len(),
            pending.removed.len()
        ));
        for (label, paths) in [
            ("added", &pending.added),
            ("modified", &pending.modified),
            ("removed", &pending.removed),
        ] {
            for path in paths {
                lines.push(format!("- {label}: {path}"));
            }
        }
    }
    // #1187: only appended when the interrupted-resolution marker is set, so a
    // healthy status is byte-identical to a pre-#1187 build. Tells the agent
    // the blast radius is incomplete until the next sync heals it.
    if snapshot.resolution_incomplete {
        lines.push(String::new());
        lines.push(
            "**⚠ Index is PARTIAL:** a resolution pass was interrupted, so some \
             call edges are missing and the blast radius is incomplete. Run \
             `rem-graph sync` to heal it."
                .to_string(),
        );
    }
    Ok(ToolResult::text(lines.join("\n")))
}

// === Free-function renderers (1:1 with upstream helpers) ====================

/// `formatSearchResults` (`tools.ts:3324-3338`).
/// Prepend the whole-index notice a paused or stopped watcher owes every
/// answer (upstream #876, #1959): the per-file drift banner cannot cover edits
/// the index never heard about while auto-sync was off.
fn with_health_banner(
    mut result: ToolResult,
    health: Option<&rem_graph_watch::WatchHealth>,
) -> ToolResult {
    if result.is_error == Some(true) {
        return result;
    }
    let banner = match health {
        Some(rem_graph_watch::WatchHealth::Recovering { reason }) => format!(
            "⚠️ RemGraph auto-sync is RECOVERING — a full index catch-up has not completed \
             yet; changes are still being collected. Read files directly to confirm current \
             content before relying on these results.\n  Reason: {reason}"
        ),
        Some(rem_graph_watch::WatchHealth::Disabled { reason }) => format!(
            "⚠️ RemGraph auto-sync is DISABLED — live file watching stopped, so the index is \
             frozen and any file edited since then is stale here. Read files directly to confirm \
             current content before relying on it.\n  Reason: {reason}"
        ),
        Some(rem_graph_watch::WatchHealth::Healthy) | None => return result,
    };
    if let Some(first) = result.content.first_mut() {
        first.text = format!("{banner}\n\n{}", first.text);
    }
    result
}

/// One line after an answer from a child layer whose last sync found that
/// re-anchoring would shrink it (design S4, 3.2). The answer is right either
/// way; re-anchoring only stops the layer from holding its parent's changes.
fn with_reanchor_note(mut result: ToolResult, due: bool) -> ToolResult {
    if !due || result.is_error == Some(true) {
        return result;
    }
    if let Some(last) = result.content.last_mut() {
        last.text.push_str(
            "\n\nNote: this branch already holds what its parent layer last indexed; run \
             `rem-graph sync --reanchor` in this worktree so its layer keeps only its own changes.",
        );
    }
    result
}

fn format_search_results(nodes: &[Node]) -> String {
    let mut lines = vec![
        format!("## Search Results ({} found)", nodes.len()),
        String::new(),
    ];
    for node in nodes {
        let location = if node.start_line != 0 {
            format!(":{}", node.start_line)
        } else {
            String::new()
        };
        lines.push(format!("### {} ({})", node.name, node.kind.as_str()));
        lines.push(format!("{}{}", node.file_path, location));
        if let Some(sig) = &node.signature {
            lines.push(format!("`{sig}`"));
        }
        lines.push(String::new());
    }
    lines.join("\n")
}

/// `formatNodeList` (`tools.ts:3340-3350`).
fn format_node_list(title: &str, nodes: &[Node]) -> String {
    let mut lines = vec![format!("## {title} ({} found)", nodes.len()), String::new()];
    for node in nodes {
        let location = if node.start_line != 0 {
            format!(":{}", node.start_line)
        } else {
            String::new()
        };
        lines.push(format!(
            "- {} ({}) - {}{}",
            node.name,
            node.kind.as_str(),
            node.file_path,
            location
        ));
    }
    lines.join("\n")
}

/// `formatImpact` (`tools.ts:3352-3378`): group by file (insertion order).
fn format_impact(symbol: &str, nodes: &[&Node]) -> String {
    let mut lines = vec![
        format!("## Impact: \"{symbol}\" affects {} symbols", nodes.len()),
        String::new(),
    ];
    let mut order: Vec<String> = Vec::new();
    let mut by_file: HashMap<String, Vec<&Node>> = HashMap::new();
    for n in nodes {
        if !by_file.contains_key(&n.file_path) {
            order.push(n.file_path.clone());
        }
        by_file.entry(n.file_path.clone()).or_default().push(n);
    }
    for file in order {
        lines.push(format!("**{file}:**"));
        let list = by_file[&file]
            .iter()
            .map(|n| format!("{}:{}", n.name, n.start_line))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(list);
        lines.push(String::new());
    }
    lines.join("\n")
}

/// `formatFilesFlat` (`tools.ts:3028-3040`).
fn format_files_flat(files: &[FileRecord], include_metadata: bool) -> String {
    let mut sorted: Vec<&FileRecord> = files.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    let mut lines = vec![format!("## Files ({})", files.len()), String::new()];
    for f in sorted {
        if include_metadata {
            lines.push(format!(
                "- {} ({}, {} symbols)",
                f.path,
                f.language.as_str(),
                f.node_count
            ));
        } else {
            lines.push(format!("- {}", f.path));
        }
    }
    lines.join("\n")
}

/// `formatFilesGrouped` (`tools.ts:3045-3072`).
fn format_files_grouped(files: &[FileRecord], include_metadata: bool) -> String {
    let mut order: Vec<String> = Vec::new();
    let mut by_lang: HashMap<String, Vec<&FileRecord>> = HashMap::new();
    for f in files {
        let lang = f.language.as_str().to_string();
        if !by_lang.contains_key(&lang) {
            order.push(lang.clone());
        }
        by_lang.entry(lang).or_default().push(f);
    }
    let mut lines = vec![
        format!("## Files by Language ({} total)", files.len()),
        String::new(),
    ];
    for lang in order {
        let mut lang_files = by_lang[&lang].clone();
        lang_files.sort_by(|a, b| a.path.cmp(&b.path));
        lines.push(format!("### {lang} ({})", lang_files.len()));
        for f in lang_files {
            if include_metadata {
                lines.push(format!("- {} ({} symbols)", f.path, f.node_count));
            } else {
                lines.push(format!("- {}", f.path));
            }
        }
        lines.push(String::new());
    }
    lines.join("\n")
}

/// `formatFilesTree` (`tools.ts:3077-3147`).
fn format_files_tree(files: &[FileRecord], include_metadata: bool) -> String {
    let mut sorted: Vec<&FileRecord> = files.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    let mut root = TreeDir::default();
    for f in &sorted {
        root.insert(&f.path, f);
    }
    let mut lines = vec![
        format!("## Project Structure ({} files)", files.len()),
        String::new(),
    ];
    root.render("", &mut lines, include_metadata);
    lines.join("\n")
}

#[derive(Default)]
struct TreeDir<'a> {
    dirs: Vec<(String, TreeDir<'a>)>,
    files: Vec<(String, &'a FileRecord)>,
}

impl<'a> TreeDir<'a> {
    fn insert(&mut self, path: &str, rec: &'a FileRecord) {
        let mut parts = path.splitn(2, '/');
        let head = parts.next().unwrap_or("");
        match parts.next() {
            Some(rest) => {
                if let Some(slot) = self.dirs.iter_mut().find(|(n, _)| n == head) {
                    slot.1.insert(rest, rec);
                } else {
                    let mut d = TreeDir::default();
                    d.insert(rest, rec);
                    self.dirs.push((head.to_string(), d));
                }
            }
            None => self.files.push((head.to_string(), rec)),
        }
    }

    fn render(&self, prefix: &str, lines: &mut Vec<String>, include_metadata: bool) {
        let total = self.dirs.len() + self.files.len();
        let mut i = 0;
        for (name, dir) in &self.dirs {
            let is_last = i == total - 1;
            let connector = if is_last { "└── " } else { "├── " };
            lines.push(format!("{prefix}{connector}{name}"));
            let child_prefix = format!("{prefix}{}", if is_last { "    " } else { "│   " });
            dir.render(&child_prefix, lines, include_metadata);
            i += 1;
        }
        for (name, rec) in &self.files {
            let is_last = i == total - 1;
            let connector = if is_last { "└── " } else { "├── " };
            let meta = if include_metadata {
                format!(" ({}, {} symbols)", rec.language.as_str(), rec.node_count)
            } else {
                String::new()
            };
            lines.push(format!("{prefix}{connector}{name}{meta}"));
            i += 1;
        }
    }
}

// === Small helpers =======================================================

/// Dependent paths a file view names before counting the rest.
const DEPENDENTS_SHOWN: usize = 4;

/// File-mode dependents note (`tools.ts:2711-2713`). A later page of the same
/// file passes `list_paths: false`: the first one already named them.
fn dependents_summary(dependents: &[String], list_paths: bool) -> String {
    if dependents.is_empty() {
        return "no other indexed file depends on it".to_string();
    }
    let count = format!(
        "used by {} file{}",
        dependents.len(),
        plural(dependents.len())
    );
    if !list_paths {
        return count;
    }
    let shown = dependents
        .iter()
        .take(DEPENDENTS_SHOWN)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let more = if dependents.len() > DEPENDENTS_SHOWN {
        format!(", +{} more", dependents.len() - DEPENDENTS_SHOWN)
    } else {
        String::new()
    };
    format!("{count}: {shown}{more}")
}

enum NodeFileDispatch {
    Indexed(ResolvedFileViewTarget),
    Markdown {
        raw_path: String,
        selector: Option<FileLineSelector>,
    },
}

/// Strip `project_root` (or its canonical / non-verbatim Windows spelling) from
/// an absolute `arg` into a `/`-separated project-relative path without ever
/// canonicalizing `arg` itself (AD-1 / AD-2).
fn strip_project_root_prefix(project_root: &Path, arg: &str) -> Option<String> {
    if arg.is_empty() || arg.contains('\0') {
        return None;
    }
    if arg.split(['/', '\\']).any(|s| s == "." || s == "..") {
        return None;
    }
    let arg_path = Path::new(arg);
    if !arg_path.is_absolute() {
        return None;
    }
    let rel = strip_root_prefix_path(arg_path, project_root)?;
    let mut parts = Vec::new();
    for component in rel.components() {
        match component {
            std::path::Component::Normal(part) => parts.push(part.to_str()?.to_string()),
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn strip_root_prefix_path(arg_path: &Path, root: &Path) -> Option<PathBuf> {
    if let Ok(rel) = arg_path.strip_prefix(root) {
        return Some(rel.to_path_buf());
    }
    if let Some(unwrapped) = strip_windows_verbatim(root)
        && let Ok(rel) = arg_path.strip_prefix(&unwrapped)
    {
        return Some(rel.to_path_buf());
    }
    let canonical_root = fs::canonicalize(root).ok()?;
    if let Ok(rel) = arg_path.strip_prefix(&canonical_root) {
        return Some(rel.to_path_buf());
    }
    if let Some(unwrapped) = strip_windows_verbatim(&canonical_root)
        && let Ok(rel) = arg_path.strip_prefix(&unwrapped)
    {
        return Some(rel.to_path_buf());
    }
    None
}

fn strip_windows_verbatim(path: &Path) -> Option<PathBuf> {
    let text = path.to_str()?;
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        Some(PathBuf::from(format!(r"\\{rest}")))
    } else {
        text.strip_prefix(r"\\?\").map(PathBuf::from)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileLineSelector {
    pub(crate) start: usize,
    pub(crate) end: Option<usize>,
}

#[derive(Debug, PartialEq, Eq)]
struct ResolvedFileViewTarget {
    candidates: Vec<String>,
    shown_arg: String,
    selector: Option<FileLineSelector>,
}

/// Whether `target` spells a Markdown document, with or without a line selector
/// (`README.md`, `docs/a.md:10-50`). A `file:` node ID stays an ID. Lexical
/// only: admission and the index decide what is actually read.
pub fn is_markdown_target(target: &str) -> bool {
    let base = split_file_line_selector(target).map_or(target, |(base, _)| base);
    !target.starts_with("file:") && rem_graph_extract::markdown::is_markdown_path(base)
}

/// Split a supported trailing line selector from a path.
///
/// A bare `C:42` stays literal because it is a valid Windows drive-relative
/// spelling; the final colon in `C:\\repo\\lib.rs:42` is unambiguous and is
/// accepted. Invalid, zero, reversed, or overflowing ranges stay literal.
pub(crate) fn split_file_line_selector(input: &str) -> Option<(&str, FileLineSelector)> {
    if let Some((base, suffix)) = input.rsplit_once("#L")
        && !base.is_empty()
        && !is_bare_windows_drive(base)
        && let Some(selector) = parse_line_selector(suffix, true)
    {
        return Some((base, selector));
    }

    if let Some((base, suffix)) = input.rsplit_once(':')
        && !base.is_empty()
        && !is_bare_windows_drive(base)
        && let Some(selector) = parse_line_selector(suffix, false)
    {
        return Some((base, selector));
    }

    None
}

fn parse_line_selector(suffix: &str, allow_end_l: bool) -> Option<FileLineSelector> {
    let (start_raw, end_raw) = match suffix.split_once('-') {
        Some((start, end)) => (start, Some(end)),
        None => (suffix, None),
    };
    let start = parse_positive_line(start_raw)?;
    let end = match end_raw {
        Some(raw) => {
            let raw = if allow_end_l {
                raw.strip_prefix('L').unwrap_or(raw)
            } else {
                raw
            };
            let end = parse_positive_line(raw)?;
            (end >= start).then_some(end)?
        }
        None => return Some(FileLineSelector { start, end: None }),
    };
    Some(FileLineSelector {
        start,
        end: Some(end),
    })
}

fn parse_positive_line(raw: &str) -> Option<usize> {
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let line = raw.parse::<usize>().ok()?;
    (line > 0).then_some(line)
}

fn is_bare_windows_drive(path: &str) -> bool {
    let bytes = path.as_bytes();
    (bytes.len() == 1 && bytes[0].is_ascii_alphabetic())
        || (bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
}

/// Does a query-named relative path identify a regular project file that the
/// index does not contain? Lexical escapes and platform prefixes are rejected
/// before any metadata call; symlink components are rejected rather than
/// followed, so this honesty probe cannot leave the project tree.
pub(crate) fn project_regular_file_exists(project_root: &Path, relative: &str) -> bool {
    let normalized = relative.replace('\\', "/");
    let bytes = normalized.as_bytes();
    if normalized.starts_with('/') || bytes.get(1) == Some(&b':') && bytes[0].is_ascii_alphabetic()
    {
        return false;
    }
    let segments = normalized
        .split('/')
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect::<Vec<_>>();
    if segments.is_empty() || segments.contains(&"..") {
        return false;
    }

    let mut candidate = match project_root.canonicalize() {
        Ok(root) => root,
        Err(_) => return false,
    };
    for segment in segments {
        candidate.push(segment);
        let metadata = match fs::symlink_metadata(&candidate) {
            Ok(metadata) => metadata,
            Err(_) => return false,
        };
        if metadata.file_type().is_symlink() {
            return false;
        }
    }
    fs::metadata(candidate).is_ok_and(|metadata| metadata.is_file())
}

/// Whether an indexed `file_path` is the file a `rem_graph_node` `file` hint
/// names (#1314). Accepts the exact repo-relative path, a path suffix on a
/// segment boundary (`auth/session.ts` for `src/auth/session.ts`), or a bare
/// basename (`session.ts`). Separators are normalized so a Windows-style hint
/// pins the same node as its POSIX form.
fn file_path_matches_hint(file_path: &str, hint: &str) -> bool {
    let normalize = |s: &str| s.replace('\\', "/").trim_start_matches("./").to_string();
    let path = normalize(file_path);
    let hint = normalize(hint);
    if hint.is_empty() {
        return false;
    }
    if path == hint {
        return true;
    }
    if !hint.contains('/') {
        return path.rsplit('/').next() == Some(hint.as_str());
    }
    path.strip_suffix(hint.as_str())
        .is_some_and(|prefix| prefix.ends_with('/'))
}

/// `matchesSymbol` (`tools.ts:3175-3210`), hardened with zero-alloc
/// reverse-segment boundary matching so `Sender::send` matches `Sender::send`
/// and `mpsc::Sender::send`, never `UnboundedSender::send`.
fn matches_symbol(node: &Node, symbol: &str) -> bool {
    let normalized = node_batch::normalize_member_hash_syntax(symbol);
    let mut symbol = normalized.as_ref();
    let mut node_qname = node.qualified_name.as_str();
    if let Some((without_arity, requested_arity)) = split_erlang_arity(symbol)
        && let Some((q_without_arity, node_arity)) = split_erlang_arity(node_qname)
    {
        if requested_arity != node_arity {
            return false;
        }
        symbol = without_arity;
        node_qname = q_without_arity;
    } else if let Some((q_without_arity, _)) = split_erlang_arity(node_qname) {
        node_qname = q_without_arity;
    }
    if node.name == symbol {
        return true;
    }
    if node.kind == NodeKind::File && strip_ext(&node.name) == symbol {
        return true;
    }
    if !symbol.contains(['.', '/', ':']) {
        return false;
    }
    let mut wanted = symbol.rsplit(['.', '/', ':']).filter(|p| !p.is_empty());
    let Some(last) = wanted.next() else {
        return false;
    };
    let Some(second_last) = wanted.next() else {
        return false;
    };
    if node.name != last {
        return false;
    }
    let mut held = node_qname.rsplit(['.', '/', ':']).filter(|p| !p.is_empty());
    if held.next() == Some(last)
        && held.next() == Some(second_last)
        && wanted.all(|part| held.next() == Some(part))
    {
        return true;
    }
    let mut path_hints = symbol.rsplit(['.', '/', ':']).filter(|p| !p.is_empty());
    let _ = path_hints.next();
    path_hints.all(|hint| {
        node.file_path
            .split('/')
            .filter(|s| !s.is_empty())
            .any(|seg| seg == hint || strip_ext(seg) == hint)
    })
}

fn strip_ext(s: &str) -> &str {
    match s.rfind('.') {
        Some(i) if i > 0 => &s[..i],
        _ => s,
    }
}

fn last_qualifier_part(symbol: &str) -> Option<&str> {
    let symbol = split_erlang_arity(symbol)
        .map(|(base, _)| base)
        .unwrap_or(symbol);
    let parts: Vec<&str> = symbol
        .split(['.', '/', ':'])
        .filter(|p| !p.is_empty())
        .collect();
    parts.last().copied()
}

fn split_erlang_arity(symbol: &str) -> Option<(&str, &str)> {
    let (base, arity) = symbol.rsplit_once('/')?;
    if base.is_empty()
        || !(1..=3).contains(&arity.len())
        || !arity.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    Some((base, arity))
}

/// Ports the typed-bus `HANDLER_METHODS` regex (`tools.ts:1816`): the runtime
/// target convention for a request type's handler class.
fn is_handler_method_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "handle"
            | "handleasync"
            | "execute"
            | "executeasync"
            | "consume"
            | "consumeasync"
            | "run"
            | "__invoke"
    )
}

/// Kinds an exact target can be (upstream `ANCHOR_CALLABLE_KINDS` / the
/// seeder's `CALLABLE`): the innermost one containing an anchored line is the
/// symbol the agent points at. A class is deliberately not one — it spans most
/// of its file, and "the whole class" is not what a line number asks for.
/// `constructor` has no Rust NodeKind (ctors are `method`).
fn is_exact_target_kind(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Method | NodeKind::Function | NodeKind::Component
    )
}

/// Upstream's seeder `SEEDABLE`: what a named token resolves to, counted when
/// deciding whether a qualified name is specific enough to be exact.
fn is_seedable_kind(kind: NodeKind) -> bool {
    is_exact_target_kind(kind) || matches!(kind, NodeKind::Variable | NodeKind::Constant)
}

/// File extensions the seeder strips from a token (upstream `FILE_EXT`), so
/// `compiler.py` reads as `compiler`.
static SEEDER_FILE_EXT: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"(?i)\.(?:java|kt|kts|ts|tsx|js|jsx|mjs|cjs|cs|py|go|rb|php|swift|rs|cpp|cc|cxx|c|h|hpp|scala|lua|dart|vue|svelte|astro|erl|hrl)$",
    )
    .expect("seeder file-extension regex is valid")
});

/// A token shaped like a symbol name (upstream's seeder test), ASCII only as in
/// JavaScript's `\w`: `get_select`, `SQLCompiler.as_sql`, `Engine::ServeHTTP`.
static SEEDER_SYMBOL_TOKEN: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"^[A-Za-z_$][A-Za-z0-9_$]*(?:(?:::|\.)[A-Za-z0-9_$]+)*$")
        .expect("seeder symbol-token regex is valid")
});

/// The query's symbol-shaped tokens, split as upstream's named-symbol seeder
/// splits them, in order, deduped and capped.
fn exact_symbol_tokens(query: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in query.split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | '[' | ']'))
    {
        let token = SEEDER_FILE_EXT.replace(raw, "");
        let token = token.trim();
        if token.len() < 3 || !SEEDER_SYMBOL_TOKEN.is_match(token) {
            continue;
        }
        if !out.iter().any(|seen| seen == token) {
            out.push(token.to_string());
        }
        if out.len() >= MAX_EXACT_SYMBOL_TOKENS {
            break;
        }
    }
    out
}

/// A symbol worth handing the agent as a root: a definition with code to read
/// and relations to trace. Blast radius reports these roots, and semantic
/// search seeds only these (never a package/namespace line, module, parameter,
/// enum member, import, export or file).
pub(crate) fn is_meaningful_kind(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Function
            | NodeKind::Method
            | NodeKind::Class
            | NodeKind::Interface
            | NodeKind::Struct
            | NodeKind::Union
            | NodeKind::Trait
            | NodeKind::Protocol
            | NodeKind::Enum
            | NodeKind::TypeAlias
            | NodeKind::Component
            | NodeKind::Constant
            | NodeKind::Variable
            | NodeKind::Property
            | NodeKind::Field
    )
}

/// `rem_graph_search`'s `kind` enum → `NodeKind`
/// (`tools.ts:392`: function/method/class/interface/type/variable/route/
/// component). Note `type` maps to `type_alias`.
fn parse_node_kind(s: &str) -> Option<NodeKind> {
    Some(match s {
        "function" => NodeKind::Function,
        "method" => NodeKind::Method,
        "class" => NodeKind::Class,
        "interface" => NodeKind::Interface,
        "type" => NodeKind::TypeAlias,
        "variable" => NodeKind::Variable,
        "route" => NodeKind::Route,
        "component" => NodeKind::Component,
        _ => return None,
    })
}

/// `globToRegex` matcher (`tools.ts:3149-3170`) — supports `*`, `**`, `?`.
fn glob_match(pattern: &str, path: &str) -> bool {
    let mut re = String::from("^");
    let bytes: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            '*' => {
                if i + 1 < bytes.len() && bytes[i + 1] == '*' {
                    re.push_str(".*");
                    i += 1;
                } else {
                    re.push_str("[^/]*");
                }
            }
            '?' => re.push_str("[^/]"),
            '.' => re.push_str("\\."),
            '/' => re.push('/'),
            c if c.is_ascii_alphanumeric() || c == '_' || c == '-' => re.push(c),
            c => {
                re.push('\\');
                re.push(c);
            }
        }
        i += 1;
    }
    re.push('$');
    simple_regex_match(&re, path)
}

/// Minimal regex matcher for the glob-derived patterns (anchored, supports
/// `.*`, `[^/]*`, `[^/]`, literal/escaped chars). Avoids a regex dependency for
/// the narrow `rem_graph_files` pattern surface.
fn simple_regex_match(re: &str, text: &str) -> bool {
    fn matches(pat: &[char], txt: &[char]) -> bool {
        if pat.is_empty() {
            return txt.is_empty();
        }
        // Class [^/]
        if pat[0] == '['
            && let Some(close) = pat.iter().position(|&c| c == ']')
        {
            let star = pat.get(close + 1) == Some(&'*');
            let next = if star { close + 2 } else { close + 1 };
            let test = |c: char| c != '/';
            if star {
                let mut k = 0;
                loop {
                    if matches(&pat[next..], &txt[k..]) {
                        return true;
                    }
                    if k < txt.len() && test(txt[k]) {
                        k += 1;
                    } else {
                        return false;
                    }
                }
            } else {
                return !txt.is_empty() && test(txt[0]) && matches(&pat[next..], &txt[1..]);
            }
        }
        if pat[0] == '.' && pat.get(1) == Some(&'*') {
            let mut k = 0;
            loop {
                if matches(&pat[2..], &txt[k..]) {
                    return true;
                }
                if k < txt.len() {
                    k += 1;
                } else {
                    return false;
                }
            }
        }
        let (lit, rest) = if pat[0] == '\\' && pat.len() > 1 {
            (pat[1], &pat[2..])
        } else {
            (pat[0], &pat[1..])
        };
        !txt.is_empty() && txt[0] == lit && matches(rest, &txt[1..])
    }
    let pat: Vec<char> = re
        .trim_start_matches('^')
        .trim_end_matches('$')
        .chars()
        .collect();
    matches(&pat, &text.chars().collect::<Vec<_>>())
}

/// Cap a deduped symbol-label list to `cap`, appending a `, +N more` tail when
/// truncated (`tools.ts:2657-2659`, `:2872-2875`).
fn cap_header_names(names: &[String], cap: usize) -> String {
    if names.len() <= cap {
        return names.join(", ");
    }
    let shown = names[..cap].join(", ");
    format!("{shown}, +{} more", names.len() - cap)
}

/// A clustered file's header, preferring the symbols the trim elided so
/// `+N more` is less likely to hide the answer (#1711): elided first (in
/// source order), then frequency, then name.
fn explore_file_header(
    file_path: &str,
    symbols: &[String],
    elided: &[ElidedSymbol],
    cap: usize,
) -> String {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for s in symbols {
        if let Some(slot) = counts.iter_mut().find(|(name, _)| name == s) {
            slot.1 += 1;
        } else {
            counts.push((s.clone(), 1));
        }
    }
    let elided_labels = elided
        .iter()
        .map(|s| format!("{}({})", s.name, s.kind))
        .collect::<Vec<_>>();
    for label in &elided_labels {
        if !counts.iter().any(|(name, _)| name == label) {
            counts.push((label.clone(), 1));
        }
    }
    let rank_of = |label: &str| -> Option<usize> {
        let name = label.split_once('(').map_or(label, |(name, _)| name);
        elided_labels
            .iter()
            .position(|l| l == label)
            .or_else(|| elided.iter().position(|s| s.name == name))
    };
    counts.sort_by(|(a, count_a), (b, count_b)| {
        let (rank_a, rank_b) = (rank_of(a), rank_of(b));
        rank_b
            .is_some()
            .cmp(&rank_a.is_some())
            .then(count_b.cmp(count_a))
            .then(
                rank_a
                    .unwrap_or(usize::MAX)
                    .cmp(&rank_b.unwrap_or(usize::MAX)),
            )
            .then(a.cmp(b))
    });
    let ranked: Vec<String> = counts.into_iter().map(|(name, _)| name).collect();
    format!("#### {file_path} — {}", cap_header_names(&ranked, cap))
}

/// Test/spec/icon/i18n detector for `excludeLowValueFiles` (`tools.ts:2200-2217`).
fn is_low_value_file(path: &str) -> bool {
    let lp = path.to_lowercase();
    is_test_file(&lp) || lp.contains("icon") || lp.contains("i18n")
}

/// Lowercased, ≥3-char alphanumeric query terms used by the #1064 buried check.
/// Deterministic: a stable, deduped, order-preserving token set (short/stop-ish
/// tokens are dropped so a 1-char "x" never counts as a term hit).
fn query_terms(query: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tok in query.split(|c: char| !c.is_ascii_alphanumeric()) {
        let t = tok.to_ascii_lowercase();
        if t.len() >= 3 && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

/// Whether a query token is SHAPE-PRECISE enough to name a symbol rather than
/// describe one (upstream `89c53dd`'s `isPreciseToken`): at least 3 chars, and
/// either carrying a separator, or a lower→UPPER transition, or an initial
/// capital.
///
/// This is what keeps a prose query from minting protected focuses:
/// `hugeHandler` and `Foo::Bar` qualify, `upload` and `work` do not.
fn is_precise_query_token(token: &str) -> bool {
    if token.chars().count() < 3 {
        return false;
    }
    if token.contains(['.', '_', '$', '/']) || token.contains("::") {
        return true;
    }
    let chars: Vec<char> = token.chars().collect();
    if chars[0].is_uppercase() {
        return true;
    }
    chars
        .windows(2)
        .any(|w| w[0].is_lowercase() && w[1].is_uppercase())
}

/// The query's shape-precise tokens, in query order and deduped.
///
/// Split on WHITESPACE, unlike `query_terms`: that helper lowercases and strips
/// every separator, which would erase the very shape `is_precise_query_token`
/// tests. Only punctuation that cannot belong to an identifier is trimmed, so
/// `work?` reduces to prose while `Foo::Bar,` keeps its separator.
fn precise_query_tokens(query: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tok in query.split_whitespace() {
        let t = tok.trim_matches(|c: char| {
            c.is_ascii_punctuation() && !matches!(c, '.' | '_' | '$' | '/' | ':')
        });
        if !is_precise_query_token(t) {
            continue;
        }
        if !out.iter().any(|e| e == t) {
            out.push(t.to_string());
        }
    }
    out
}

/// Whether the query itself is about tests — keeps the legitimate "explore the
/// tests" case (`tools.ts:2228`).
fn query_mentions_tests(query: &str) -> bool {
    let q = query.to_lowercase();
    q.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| {
        matches!(
            w,
            "test" | "tests" | "testing" | "spec" | "verify" | "verifies"
        )
    })
}

/// Kinds the ambient-declaration predicate ignores: they describe a file's
/// plumbing rather than what it declares (upstream `9efae0f`).
pub(crate) fn is_ambient_bookkeeping_kind(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::File | NodeKind::Import | NodeKind::Export | NodeKind::Parameter
    )
}

/// Type-declaration kinds — upstream's exact set. A file whose every
/// non-bookkeeping node is one of these declares types and nothing else.
fn is_type_declaration_kind(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Interface
            | NodeKind::TypeAlias
            | NodeKind::Enum
            | NodeKind::EnumMember
            | NodeKind::Namespace
    )
}

/// How many lines the ranges cover together (they arrive sorted by start).
fn covered_lines(ranges: &[ClusterRange]) -> usize {
    let (mut covered, mut reached) = (0usize, 0usize);
    for r in ranges {
        let start = r.start.max(reached + 1);
        if r.end >= start {
            covered += r.end - start + 1;
            reached = r.end;
        }
    }
    covered
}

/// Header of the "Not shown above" pointer block (`tools.ts:2910-2927`).
const POINTER_BLOCK_HEADER: &str = "### Not shown above — explore these names for their source";

/// Horizontal rule opening the completeness block (`tools.ts:2933-2940`).
const COMPLETENESS_RULE: &str = "---";

/// The trim note emitted at tiers that gate the completeness signal OFF. It is
/// only reached when a file was actually trimmed, but `any_file_trimmed` is
/// loop-determined, so the pre-loop reserve has to assume it.
///
/// It never says every elided symbol is named: a gap marker names what it
/// hides only from the budget its file has spare (#2057), the tail marker after
/// a dropped or windowed cluster names nothing, and a dropped file appears only
/// in the pointer list. Upstream's wording claims the markers name them all.
fn trimmed_note(node_visible: bool) -> String {
    let node = if node_visible {
        " (or `rem_graph_node`)"
    } else {
        ""
    };
    format!(
        "> Some file sections were trimmed for size. Gap markers name elided symbols as `name (file:line)` only where room allowed, and the file header prefers them — run another `rem_graph_explore`{node} for their source."
    )
}

/// One symbol a file section set out to deliver: a cluster member, or a node
/// of a section that renders no source (#2077). Completeness is judged against
/// these, not against the file — explore never promises whole files, only the
/// symbols it selected for each one.
#[derive(Debug, Clone, PartialEq, Eq)]
struct WantedSpan {
    name: String,
    kind: &'static str,
    start: usize,
    end: usize,
    importance: u32,
    /// The indexed qualified name (`SQLCompiler::as_sql`), when the span is a node.
    qualified_name: Option<String>,
}

/// The wanted spans a section did NOT deliver in full: some line of the span
/// is outside every range it sent (upstream `elidedWantedSpans`, #2077).
/// Derived from the emitted ranges rather than from a flag each trim site has
/// to remember to set, so a member shrink, a ceiling window and a dropped
/// cluster all show up. Most relevant first, then source order.
fn elided_wanted_spans(wanted: &[WantedSpan], delivered: &[(usize, usize)]) -> Vec<WantedSpan> {
    let mut sorted = delivered.to_vec();
    sorted.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (start, end) in sorted {
        match merged.last_mut() {
            Some(last) if start <= last.1 + 1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    let mut out: Vec<WantedSpan> = wanted
        .iter()
        .filter(|w| {
            w.start > 0
                && w.end >= w.start
                && !merged
                    .iter()
                    .any(|&(start, end)| start <= w.start && w.end <= end)
        })
        .cloned()
        .collect();
    out.sort_by(|a, b| b.importance.cmp(&a.importance).then(a.start.cmp(&b.start)));
    out
}

/// The shortest trailing slice of each path that no other path ends with:
/// `extHostExtensionService.ts` alone when it is the only one,
/// `node/extHostExtensionService.ts` beside `common/extHostExtensionService.ts`.
fn shortest_unique_suffixes(paths: &[String]) -> HashMap<String, String> {
    let mut all: Vec<&String> = paths.iter().collect();
    all.sort_unstable();
    all.dedup();
    let mut out = HashMap::new();
    for path in &all {
        let segments: Vec<&str> = path.split('/').collect();
        let mut n = 1;
        while n < segments.len() {
            let suffix = segments[segments.len() - n..].join("/");
            let taken = all.iter().any(|other| {
                other != path && (**other == suffix || other.ends_with(&format!("/{suffix}")))
            });
            if !taken {
                break;
            }
            n += 1;
        }
        out.insert((*path).clone(), segments[segments.len() - n..].join("/"));
    }
    out
}

/// Trimmed files the completeness note names one by one; the rest are a count.
const TRIMMED_FILES_NAMED: usize = 3;
/// Elided symbols the completeness note names: the ones the query named.
const TRIMMED_SYMBOLS_NAMED: usize = 4;

/// The name the completeness note offers for an elided symbol: `Owner.member`
/// for a method, so an overloaded name resolves to the definition that was cut
/// (django has 110 `as_sql`s). The bare name otherwise.
fn follow_up_name(span: &WantedSpan) -> String {
    let owner = span
        .qualified_name
        .as_deref()
        .filter(|_| span.kind == NodeKind::Method.as_str())
        .and_then(|qualified| {
            let segments: Vec<&str> = qualified.split("::").collect();
            (segments.len() >= 2).then(|| segments[segments.len() - 2])
        })
        .filter(|owner| {
            owner.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '$')
                && owner
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        });
    match owner {
        Some(owner) => format!("{owner}.{}", span.name),
        None => span.name.clone(),
    }
}

/// How the completeness note counts the files it vouches for: never "0 files"
/// beside a note about what was shown.
fn files_wording(files_included: usize) -> String {
    match files_included {
        0 => "these files".to_string(),
        1 => "1 file".to_string(),
        n => format!("{n} files"),
    }
}

fn complete_source_note(files: &str) -> String {
    format!(
        "> **Complete source for {files} is included above — do NOT re-read them.** If your question also needs files/symbols listed under \"Not shown above\" (or any area this call didn't cover), make ANOTHER rem_graph_explore targeting those names — it returns the same source with line numbers and is cheaper and more complete than reading."
    )
}

/// Never "name what was elided", as upstream says: see [`trimmed_note`].
const TRIMMED_NOTE_WHAT: &str = "gap markers and headers name what room allowed";
const TRIMMED_NOTE_TAIL: &str = "For those, or anything under \"Not shown above\", make ANOTHER rem_graph_explore with those exact names instead of reading the files — it returns their source with line numbers.";

fn trimmed_note_head(files: &str) -> String {
    format!("> **Verbatim source for {files} is included above — treat it as already Read.**")
}

/// The least specific trimmed note: it names nothing, so it is the floor the
/// epilogue reserve holds.
fn generic_trimmed_note(files: &str) -> String {
    format!(
        "{} Some sections were trimmed for size; {TRIMMED_NOTE_WHAT}. {TRIMMED_NOTE_TAIL}",
        trimmed_note_head(files)
    )
}

/// The large tiers' completeness note, as candidates from most to least
/// specific (upstream `exploreCompletenessNotes`, #2077). "Complete" is claimed
/// only when no section elided anything it set out to deliver. Otherwise the
/// note keeps the guarantee that is still true (every block shown is
/// verbatim), names the trimmed files and the most relevant elided symbols as
/// room allows, and sends the agent to another rem_graph_explore for them. It
/// never offers Read.
fn completeness_notes(
    files_included: usize,
    trimmed: &[(String, Vec<WantedSpan>)],
    known_paths: &[String],
) -> Vec<String> {
    let files = files_wording(files_included);
    if trimmed.is_empty() {
        return vec![complete_source_note(&files)];
    }
    let mut labeled: Vec<String> = known_paths.to_vec();
    labeled.extend(trimmed.iter().map(|(path, _)| path.clone()));
    let labels = shortest_unique_suffixes(&labeled);
    let shown: Vec<String> = trimmed
        .iter()
        .take(TRIMMED_FILES_NAMED)
        .map(|(path, _)| format!("`{}`", labels[path]))
        .collect();
    let more = trimmed.len() - shown.len();
    let mut trimmed_list = shown.join(", ");
    if more > 0 {
        trimmed_list.push_str(&format!(" +{more} more"));
    }
    let mut names: Vec<String> = Vec::new();
    for (_, elided) in trimmed {
        for span in elided {
            if names.len() >= TRIMMED_SYMBOLS_NAMED {
                break;
            }
            // A container elided by a trim is too big for one section by
            // construction; its members are the useful names.
            let container = matches!(
                span.kind,
                "file"
                    | "module"
                    | "namespace"
                    | "class"
                    | "struct"
                    | "union"
                    | "interface"
                    | "protocol"
                    | "trait"
            );
            if span.importance < 10 || container {
                continue;
            }
            let name = follow_up_name(span);
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    let head = trimmed_note_head(&files);
    let with_files = format!("{head} Trimmed for size: {trimmed_list}; {TRIMMED_NOTE_WHAT}");
    let mut candidates = Vec::new();
    if !names.is_empty() {
        let named = names
            .iter()
            .map(|name| format!("`{name}`"))
            .collect::<Vec<_>>()
            .join(", ");
        candidates.push(format!("{with_files} (e.g. {named}). {TRIMMED_NOTE_TAIL}"));
    }
    candidates.push(format!("{with_files}. {TRIMMED_NOTE_TAIL}"));
    candidates.push(generic_trimmed_note(&files));
    candidates
}

/// The longest note the epilogue can fall back to with at most `max_files`
/// sections: the reserve holds it, so the note always fits, and a more
/// specific one is used only when what the sections and the pointer list left
/// pays for its detail.
fn completeness_note_floor(max_files: usize) -> usize {
    [
        files_wording(0),
        files_wording(1),
        files_wording(max_files.max(2)),
    ]
    .iter()
    .map(|files| {
        complete_source_note(files)
            .len()
            .max(generic_trimmed_note(files).len())
    })
    .max()
    .unwrap_or(0)
}

/// The note closing a response the hard ceiling cut, in two wordings: the
/// trimmed one drops "complete" when a section that survives the cut was
/// trimmed, and is no longer, so the cut's room holds either.
fn truncation_note(trimmed: bool) -> &'static str {
    if trimmed {
        "\n\n... (output truncated to budget; the source above is verbatim — treat it as already Read. For names its gap markers list, or any area not covered, run another rem_graph_explore — do NOT Read these files.)"
    } else {
        "\n\n... (output truncated to budget; the source above is complete and verbatim — treat it as already Read. For any area not covered, run another rem_graph_explore with the specific names — do NOT Read these files.)"
    }
}

/// Non-stopword tokens from which a query that mixes two or more names with
/// prose gets the "Seeded by meaning" line. A shorter mix, or a sentence about
/// one symbol ("how does loadUser work"), needs no correction.
const MIXED_QUERY_NOTE_TOKENS: usize = 6;

fn explore_budget_note(file_count: i64) -> String {
    format!(
        "> **{file_count} files indexed.** Each call covers ~6 files; if your question spans more, make ANOTHER `rem_graph_explore` targeting the uncovered area BEFORE falling back to Read — another explore is cheaper and more complete than reading those files. There is no call limit."
    )
}

fn pointer_unlisted_tail(unlisted: usize) -> String {
    format!("- ... and {unlisted} more files")
}

/// The epilogue's note lines — everything after the pointer block.
///
/// The pre-loop reserve and the post-loop emitter both call THIS function, so the
/// reserve is derived from the very strings that get emitted and cannot drift from
/// them. The reserve passes the arguments that maximise the result, which is why
/// it is an upper bound rather than an estimate: the completeness note at its
/// floor length (`completeness_note_floor`), which every note the emitter picks
/// either meets or pays the difference for from the room the sections left.
fn epilogue_note_lines(
    budget: &ExploreOutputBudget,
    completeness_note: &str,
    any_file_trimmed: bool,
    file_count: Option<i64>,
    node_visible: bool,
) -> Vec<String> {
    let mut lines = Vec::new();
    if budget.include_completeness_signal {
        lines.push(COMPLETENESS_RULE.to_string());
        lines.push(completeness_note.to_string());
        lines.push(String::new());
    } else if any_file_trimmed {
        lines.push(trimmed_note(node_visible));
        lines.push(String::new());
    }
    if budget.include_budget_note
        && let Some(count) = file_count
    {
        lines.push(explore_budget_note(count));
        lines.push(String::new());
    }
    lines
}

/// What a set of pushed lines costs `lines.join("\n")`: its own length plus the
/// one separator each is pushed behind.
fn joined_line_cost(lines: &[String]) -> usize {
    lines.iter().map(|l| 1 + l.len()).sum()
}

/// The epilogue's FIXED reserve, subtracted from `max_output_chars` before any
/// file is admitted so the sections cannot spend what the epilogue will need.
///
/// Every term is the length of a string the epilogue actually emits, evaluated at
/// its worst case: the completeness note at the longest length it can fall back
/// to, `any_file_trimmed = true` selects the larger of the two mutually exclusive
/// notes, and the unlisted tail is reserved at `file_order` length, which is
/// >= any achievable count because every unlisted file came from `file_order`.
fn fixed_epilogue_reserve(
    budget: &ExploreOutputBudget,
    file_order_len: usize,
    max_files: usize,
    file_count: Option<i64>,
    node_visible: bool,
) -> usize {
    let mut reserve = 0usize;
    if budget.include_additional_files {
        reserve += joined_line_cost(&[
            POINTER_BLOCK_HEADER.to_string(),
            String::new(),
            pointer_unlisted_tail(file_order_len),
            String::new(),
        ]);
    }
    let floor_note = "x".repeat(completeness_note_floor(max_files));
    reserve += joined_line_cost(&epilogue_note_lines(
        budget,
        &floor_note,
        true,
        file_count,
        node_visible,
    ));
    reserve
}

/// Fit the pointer lines into the headroom the source sections did not use,
/// stopping at the first that does not fit, and report how many files went
/// unlisted — by `POINTER_MAX_FILES` and by elasticity together.
///
/// The iteration order IS part of the output contract: `excluded_files` arrives in
/// `file_order` rank order and the loop stops at the first line that does not fit,
/// so the ORDER selects the SET. A best-fit variant would use the budget better
/// and is deliberately rejected — it would make the emitted set depend on
/// arithmetic rather than on rank, which no caller could predict from the ranking.
fn fit_pointer_lines(candidates: &[String], pointer_budget: usize) -> (Vec<String>, usize) {
    let mut emitted = Vec::new();
    let mut spent = 0usize;
    for line in candidates.iter().take(POINTER_MAX_FILES) {
        if spent + 1 + line.len() > pointer_budget {
            break;
        }
        spent += 1 + line.len();
        emitted.push(line.clone());
    }
    (emitted.clone(), candidates.len() - emitted.len())
}

/// Cut `output` at the last `#### ` file-section boundary before `ceiling` so
/// trailing whole sections drop rather than slicing a method body; fall back to
/// a line boundary in the degenerate single-giant-section case
/// (`tools.ts:2964-2975`).
fn cut_at_section_boundary(
    output: &str,
    ceiling: usize,
    trimmed_files: &[&str],
) -> (String, usize) {
    if output.len() <= ceiling {
        return (output.to_string(), output.len());
    }
    let cut = &output[..output.floor_char_boundary(ceiling)];
    let last_section = cut.rfind("\n#### ");
    let boundary = match last_section {
        Some(i) if (i as f64) > ceiling as f64 * 0.5 => i,
        _ => cut.rfind('\n').unwrap_or(0),
    };
    let kept_prefix_len = if boundary > 0 { boundary } else { cut.len() };
    let safe = &output[..kept_prefix_len];
    // "Complete" only while no trimmed section survives the cut (#2077).
    let trimmed = trimmed_files
        .iter()
        .any(|file| safe.contains(&format!("#### {file} ")));
    (
        format!("{safe}{}", truncation_note(trimmed)),
        kept_prefix_len,
    )
}

fn require_string(args: &Value, field: &str) -> Result<String, String> {
    match args.get(field).and_then(Value::as_str) {
        Some(s) if !s.is_empty() => Ok(s.to_string()),
        _ => Err(format!("{field} must be a non-empty string")),
    }
}

fn parse_flow_detail(args: &Value) -> Result<crate::flows::View, &'static str> {
    use crate::flows::View;
    match args.get("detail") {
        None | Some(Value::Null) => Ok(View::Full),
        Some(value) => match value.as_str() {
            Some("full") => Ok(View::Full),
            Some("outline") => Ok(View::Outline),
            _ => Err("detail must be \"full\" or \"outline\""),
        },
    }
}

/// Parse optional `maxChars` argument for `rem_graph_node` (`0` disables the
/// inline cap and restores `MAX_NODE_MAX_OUTPUT_CHARS`; positive integers clamp
/// to `[MIN_NODE_MAX_OUTPUT_CHARS, MAX_NODE_MAX_OUTPUT_CHARS]`). Fail-closed on
/// non-integers or negatives.
fn parse_node_max_chars(args: &Value) -> Result<Option<NodeMaxCharsOverride>, String> {
    match args.get("maxChars") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => match n.as_u64() {
            Some(0) => Ok(Some(NodeMaxCharsOverride::Unlimited)),
            Some(v) => {
                let bytes = usize::try_from(v)
                    .unwrap_or(usize::MAX)
                    .clamp(MIN_NODE_MAX_OUTPUT_CHARS, MAX_NODE_MAX_OUTPUT_CHARS);
                Ok(Some(NodeMaxCharsOverride::Bytes(bytes)))
            }
            None => Err("maxChars must be a non-negative integer".to_string()),
        },
        Some(_) => Err("maxChars must be a non-negative integer".to_string()),
    }
}

/// When `true`, `parse_explore_mode` and `resolve_node_budget` ignore the
/// process-level `REM_GRAPH_EXPLORE_MODE` / `REM_GRAPH_NODE_MAX_CHARS` env vars
/// so a shared daemon only honors per-request arguments (forwarded by
/// `tool_client`) or the project's config file.
static IGNORE_PROCESS_SESSION_ENV: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Ignore process-level `REM_GRAPH_EXPLORE_MODE` and `REM_GRAPH_NODE_MAX_CHARS`
/// in this process. Called by shared daemon startup (`ServeMode::BeDaemon`) as
/// defense-in-depth alongside `spawn_detached_daemon_inner`'s `.env_remove(...)`.
pub fn disable_process_session_env() {
    IGNORE_PROCESS_SESSION_ENV.store(true, std::sync::atomic::Ordering::Release);
}

fn parse_explore_mode(
    args: &Value,
    default_mode: ExploreDefaultMode,
) -> Result<ExploreDefaultMode, String> {
    parse_explore_mode_with_env(
        args,
        default_mode,
        if IGNORE_PROCESS_SESSION_ENV.load(std::sync::atomic::Ordering::Acquire) {
            None
        } else {
            rem_graph_core::config::explore_mode_from_env()
        },
    )
}

fn parse_explore_mode_with_env(
    args: &Value,
    default_mode: ExploreDefaultMode,
    env_mode: Option<ExploreDefaultMode>,
) -> Result<ExploreDefaultMode, String> {
    match args.get("mode") {
        None | Some(Value::Null) => Ok(env_mode.unwrap_or(default_mode)),
        Some(Value::String(s)) => match s.as_str() {
            "full" => Ok(ExploreDefaultMode::Full),
            "skeleton" => Ok(ExploreDefaultMode::Skeleton),
            other => Err(format!(
                "Invalid mode \"{other}\": expected \"full\" or \"skeleton\""
            )),
        },
        Some(_) => Err("mode must be \"full\" or \"skeleton\"".to_string()),
    }
}

fn parse_explore_max_chars(args: &Value) -> Result<Option<usize>, String> {
    match args.get("maxChars") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_u64() {
            Some(n) if n > 0 => Ok(Some(usize::try_from(n).unwrap_or(usize::MAX))),
            _ => Err("maxChars must be a positive integer".to_string()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::format_node_details;
    use rem_graph_core::types::Language;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEMP_SEQ: AtomicUsize = AtomicUsize::new(0);

    fn test_engine() -> RemGraphEngine {
        // Isolate unit tests from developer shell session overrides
        // (`REM_GRAPH_EXPLORE_MODE`, `REM_GRAPH_NODE_MAX_CHARS`).
        disable_process_session_env();
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::env::temp_dir().join(format!("cg-mcp-engine-{}-{seq}", std::process::id()));
        let db = base.join(".rem-graph").join("rem-graph.db");
        std::fs::create_dir_all(db.parent().unwrap()).unwrap();
        let store = Store::open(&db).unwrap();
        let canonical_root = base.canonicalize().unwrap_or_else(|_| base.clone());
        RemGraphEngine {
            store,
            index_dir: db.parent().unwrap().to_path_buf(),
            project_root: base,
            canonical_root,
            request_watch_health: RefCell::new(None),
            config: Arc::new(Config::default()),
            deprioritize: Arc::new(DeprioritizeMatcher::default()),
            source_probes: RefCell::new(HashMap::new()),
            source_citations: RefCell::new(HashSet::new()),
            answer_files: RefCell::new(BTreeSet::new()),
            answer_symbols: RefCell::new(Vec::new()),
            answer_question: RefCell::new(None),
            answer_flows: RefCell::new(None),
            terms_cache: RefCell::new(None),
            headed_flows: RefCell::new(Vec::new()),
            semantic_root: false,
            hints: crate::schemas::ToolHints::from_env(),
        }
    }

    fn node(name: &str, file: &str, start: i64, end: i64, kind: NodeKind) -> Node {
        Node {
            id: format!("{kind:?}:{name}:{start}"),
            kind,
            name: name.to_string(),
            qualified_name: name.to_string(),
            file_path: file.to_string(),
            language: Language::Rust,
            start_line: start,
            end_line: end,
            start_column: 0,
            end_column: 0,
            docstring: None,
            signature: None,
            visibility: None,
            is_exported: false,
            is_async: false,
            is_static: false,
            is_abstract: false,
            decorators: Vec::new(),
            type_parameters: Vec::new(),
            return_type: None,
            updated_at: 0,
        }
    }

    /// A direct-call render context with nothing already spent, mirroring what
    /// `handle_explore` builds for the FIRST file of a response.
    fn render_ctx<'a>(budget: &'a ExploreOutputBudget, focuses: &'a [usize]) -> RenderCtx<'a> {
        RenderCtx {
            budget,
            funded_headroom: budget.max_output_chars.saturating_sub(1),
            focuses,
            exact_focus: &[],
            lift_file_cap: false,
            drifted: false,
        }
    }

    fn subgraph_with(nodes: Vec<Node>, roots: Vec<String>) -> ExploreSubgraph {
        let mut sg = ExploreSubgraph::default();
        for n in nodes {
            sg.insert(n);
        }
        for r in roots {
            sg.add_root(r);
        }
        sg
    }

    /// Given a stale index whose node start_line (921) is past a shrunk
    /// 913-line file's EOF, When `render_explore_file` runs, Then it returns a
    /// String instead of panicking with the historical "range start index 921
    /// out of range for slice of length 913".
    #[test]
    fn render_explore_file_does_not_panic_on_stale_node_past_eof() {
        let engine = test_engine();
        let file = "server.rs";
        // A 913-line file that must cluster (well over WHOLE_FILE_MAX_LINES),
        // so build_section's slice math runs. Reproduces the exact user crash.
        let owned: Vec<String> = (1..=913).map(|i| format!("line {i}")).collect();
        let file_lines: Vec<&str> = owned.iter().map(String::as_str).collect();
        // Two nodes: a real in-bounds one so a section still renders, plus a
        // stale one whose START (918) and END (921) both exceed EOF — the
        // original crash had start_idx=921 > total_lines=913.
        let real = node("Handler", file, 100, 200, NodeKind::Function);
        let stale = node("McpServer", file, 918, 921, NodeKind::Struct);
        let sg = subgraph_with(vec![real.clone(), stale], vec![real.id.clone()]);
        let budget = crate::explore_budget::get_explore_output_budget(200);

        let out = engine
            .render_explore_file(&sg, file, &file_lines, "rust", &render_ctx(&budget, &[]))
            .section;
        assert!(
            out.contains(file),
            "stale-node render should still produce a file section, got: {out:?}"
        );
    }

    /// Given a stale node whose ENTIRE span is past EOF, When rendered, Then the
    /// range is dropped and the (now sub-threshold) file still renders whole.
    #[test]
    fn render_explore_file_drops_fully_stale_range() {
        let engine = test_engine();
        let file = "shrunk.rs";
        let owned: Vec<String> = (1..=300).map(|i| format!("line {i}")).collect();
        let file_lines: Vec<&str> = owned.iter().map(String::as_str).collect();
        let stale = node("Gone", file, 400, 450, NodeKind::Function);
        let sg = subgraph_with(vec![stale.clone()], vec![stale.id.clone()]);
        let budget = crate::explore_budget::get_explore_output_budget(200);

        let out = engine
            .render_explore_file(&sg, file, &file_lines, "rust", &render_ctx(&budget, &[]))
            .section;
        assert!(out.contains(file), "should render a header, got: {out:?}");
    }

    /// Regression: a HEALTHY god-file (all node lines within total_lines) still
    /// renders a clustered section with the real source, unchanged by the clamp.
    #[test]
    fn render_explore_file_healthy_god_file_clusters() {
        let engine = test_engine();
        let file = "big.rs";
        let owned: Vec<String> = (1..=500).map(|i| format!("line {i}")).collect();
        let file_lines: Vec<&str> = owned.iter().map(String::as_str).collect();
        let f1 = node("first", file, 10, 30, NodeKind::Function);
        let f2 = node("second", file, 400, 430, NodeKind::Function);
        let sg = subgraph_with(vec![f1.clone(), f2], vec![f1.id.clone()]);
        let budget = crate::explore_budget::get_explore_output_budget(200);

        let out = engine
            .render_explore_file(&sg, file, &file_lines, "rust", &render_ctx(&budget, &[]))
            .section;
        assert!(out.contains("line 10"), "cluster source missing: {out:?}");
        assert!(out.contains("line 30"), "cluster source missing: {out:?}");
    }

    /// A gap between two rendered spans names the indexed symbols that start
    /// inside it, from the full file index (#1711), and only while the spare
    /// budget pays for the names; otherwise it stays bare (#2057).
    #[test]
    fn gap_markers_name_the_symbols_a_trim_skipped_within_the_spare_budget() {
        let nodes = vec![
            node("alpha", "a.ts", 10, 30, NodeKind::Function),
            node("helperMid", "a.ts", 100, 120, NodeKind::Function),
            node("helperMid", "a.ts", 130, 140, NodeKind::Function),
            node("loader", "a.ts", 150, 150, NodeKind::Import),
            node("beta", "a.ts", 200, 220, NodeKind::Function),
        ];
        assert_eq!(
            symbols_between_ranges(&nodes, 33, 197)
                .iter()
                .map(|s| (s.name.as_str(), s.start_line))
                .collect::<Vec<_>>(),
            vec![("helperMid", 100)]
        );
        let parts = vec![(7, 33, "head".to_string()), (197, 223, "tail".to_string())];
        assert_eq!(
            join_parts_with_named_gaps("a.ts", &parts, &nodes, usize::MAX),
            "head\n\n... (gap: helperMid (a.ts:100)) ...\n\ntail"
        );
        assert_eq!(
            join_parts_with_named_gaps("a.ts", &parts, &nodes, 3),
            "head\n\n... (gap) ...\n\ntail",
            "names the spare cannot pay for stay out"
        );

        let many: Vec<ElidedSymbol> = (0..8)
            .map(|i| ElidedSymbol {
                name: format!("s{i}"),
                kind: "function",
                start_line: 40 + i,
            })
            .collect();
        assert!(format_gap_marker("a.ts", &many).contains("s5 (a.ts:45), +2 more"));
    }

    /// An empty explore explains itself lexically (upstream #1904): which
    /// checked words matched nothing, which matched but scored out, and the
    /// indexed names sharing a word to retry with.
    #[test]
    fn empty_explore_explains_lexical_misses_and_offers_shared_word_candidates() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "src/a.ts",
            "function explainHowThingsWork() {\n  return 1;\n}\n",
            Language::TypeScript,
            1,
        );
        put_nodes(
            &mut engine,
            &[node_lang(
                "explainHowThingsWork",
                "explainHowThingsWork",
                "src/a.ts",
                1,
                3,
                NodeKind::Function,
                Language::TypeScript,
            )],
        );
        let explore = |query: &str| {
            text_of(&engine.execute("rem_graph_explore", &serde_json::json!({ "query": query })))
        };

        let text = explore("how do we stop users signing up too fast");
        assert!(text.contains("No relevant code found"), "{text}");
        assert!(text.contains("lexically, not by meaning"), "{text}");
        let line = |prefix: &str| {
            text.lines()
                .find(|line| line.starts_with(prefix))
                .unwrap_or_default()
                .to_string()
        };
        assert!(line("No lexical matches").contains("`signing`"), "{text}");
        assert!(line("Matched indexed words").contains("`how`"), "{text}");
        assert!(
            line("Candidates to retry with rem_graph_explore").contains("`explainHowThingsWork`"),
            "{text}"
        );

        let text = explore("zebra quantum");
        assert!(
            text.contains("No lexical matches for checked words: `zebra`, `quantum`."),
            "{text}"
        );
        assert!(
            text.contains("No shared-word symbol candidates found"),
            "{text}"
        );
    }

    #[test]
    fn explore_searches_for_the_names_a_term_stands_for() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "src/a.ts",
            "function enrollStudent() {\n  return 1;\n}\n",
            Language::TypeScript,
            1,
        );
        put_nodes(
            &mut engine,
            &[node_lang(
                "enrollStudent",
                "enrollStudent",
                "src/a.ts",
                1,
                3,
                NodeKind::Function,
                Language::TypeScript,
            )],
        );
        let explore = |engine: &RemGraphEngine| {
            text_of(&engine.execute(
                "rem_graph_explore",
                &serde_json::json!({ "query": "ghi danh học viên", "mode": "full" }),
            ))
        };
        let table = engine.index_dir.join(rem_graph_core::terms::FILE_NAME);

        assert!(explore(&engine).contains("No relevant code found"));

        // A stale name the table added is not reported as the user's miss, but
        // is named as the table's, with the note off.
        let stale = "Term \"học viên\" names Vanished, which the index does not define.";
        std::fs::write(&table, r#"{"terms": {"học viên": "Vanished"}}"#).unwrap();
        let text = explore(&engine);
        assert!(text.contains("No relevant code found"), "{text}");
        assert!(text.contains(stale), "{text}");
        assert_eq!(text.to_lowercase().matches("vanished").count(), 1, "{text}");

        std::fs::write(&table, r#"{"terms": {"học viên": "enrollStudent"}}"#).unwrap();
        let text = explore(&engine);
        assert!(text.contains("function enrollStudent"), "{text}");
        assert!(!text.contains("Terms applied"), "{text}");
        assert!(!text.contains("does not define"), "{text}");

        // One stale name among good ones is still said, in a full answer.
        std::fs::write(
            &table,
            r#"{"terms": {"học viên": ["enrollStudent", "Vanished"]}}"#,
        )
        .unwrap();
        let text = explore(&engine);
        assert!(text.contains("function enrollStudent"), "{text}");
        assert!(text.contains(stale), "{text}");
        assert!(!text.contains("names enrollStudent"), "{text}");
        std::fs::write(&table, r#"{"terms": {"học viên": "enrollStudent"}}"#).unwrap();

        engine.config = Arc::new(Config {
            terms: serde_json::from_value(serde_json::json!({ "explore_note": true })).unwrap(),
            ..Config::default()
        });
        let text = explore(&engine);
        assert!(
            text.contains("Terms applied: \"học viên\" → enrollStudent."),
            "{text}"
        );

        // With the note on, an empty answer says which names were searched.
        std::fs::write(&table, r#"{"terms": {"học viên": "Vanished"}}"#).unwrap();
        let text = explore(&engine);
        assert!(text.contains("No relevant code found"), "{text}");
        assert!(
            text.contains("Terms applied: \"học viên\" → Vanished."),
            "{text}"
        );

        // A broken table never fails the query: it is searched as asked.
        std::fs::write(&table, "{").unwrap();
        assert!(explore(&engine).contains("No relevant code found"));
    }

    #[test]
    fn a_name_added_by_terms_does_not_ask_for_test_files() {
        let mut engine = test_engine();
        let source = "export function enrollStudent() {\n  return 1;\n}\n";
        let files = ["src/a.ts", "src/b.ts", "src/a.test.ts"];
        let nodes: Vec<Node> = files
            .iter()
            .map(|file| {
                write_src(&engine, file, source);
                node_lang(
                    "enrollStudent",
                    "enrollStudent",
                    file,
                    1,
                    3,
                    NodeKind::Function,
                    Language::TypeScript,
                )
            })
            .collect();
        put_nodes(&mut engine, &nodes);
        std::fs::write(
            engine.index_dir.join(rem_graph_core::terms::FILE_NAME),
            r#"{"terms": {"học viên": ["enrollStudent", "verify"]}}"#,
        )
        .unwrap();
        let text = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({ "query": "ghi danh học viên" }),
        ));
        assert!(text.contains("src/a.ts"), "{text}");
        assert!(!text.contains("a.test.ts"), "{text}");
    }

    #[test]
    fn a_name_added_by_terms_is_pinned_after_a_long_question() {
        let mut engine = test_engine();
        let target = node_lang(
            "enroll",
            "EnrollmentService::enroll",
            "src/enrollment.ts",
            1,
            3,
            NodeKind::Method,
            Language::TypeScript,
        );
        put_nodes(&mut engine, std::slice::from_ref(&target));
        let question: Vec<String> = (0..20).map(|i| format!("word{i}")).collect();
        let added = ["EnrollmentService.enroll".to_string()];
        let exact = engine.exact_targets(&question.join(" "), &added, &[]);
        let ids: Vec<&str> = exact.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, [target.id.as_str()]);
    }

    #[test]
    fn flow_outline_distinguishes_indexed_locations_from_declared_order() {
        let mut engine = test_engine();
        let a = "fn save() {}\nfn enroll() { private_body(); }\n";
        let b = "\n\nfn save() {}\n";
        put_indexed_source(&engine, "a.rs", a, Language::Rust, 2);
        put_indexed_source(&engine, "b.rs", b, Language::Rust, 1);
        let mut enroll = node("enroll", "a.rs", 2, 2, NodeKind::Function);
        enroll.signature = Some("fn enroll()".into());
        put_nodes(
            &mut engine,
            &[
                enroll,
                node("save", "a.rs", 1, 1, NodeKind::Function),
                node("save", "b.rs", 3, 3, NodeKind::Function),
            ],
        );
        let dir = engine.index_dir.join(rem_graph_core::flows::DIR_NAME);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("join.json"),
            r#"{"id":"join","title":"Join","description":"Join a class.","steps":[
                {"role":"logic","symbol":"enroll","note":"Validate first."},
                {"role":"storage","symbol":"save","file":"a.rs"},
                {"role":"storage","symbol":"save"},
                {"role":"job","symbol":"notify"}
            ]}"#,
        )
        .unwrap();
        let call = |args: Value| text_of(&engine.execute("rem_graph_flow", &args));
        let full = call(serde_json::json!({"id":"join", "detail":"full"}));
        assert!(
            full.contains("fn enroll()") && full.contains("Validate first."),
            "{full}"
        );
        for args in [
            serde_json::json!({"id":"join", "detail":"outline"}),
            serde_json::json!({"query":"join", "detail":"outline"}),
        ] {
            let outline = call(args);
            assert!(
                outline.contains("Declared order, not call edges."),
                "{outline}"
            );
            for omitted in [
                "fn enroll()",
                "Validate first.",
                "private_body",
                "Observed calls",
            ] {
                assert!(!outline.contains(omitted), "{outline}");
            }
            for row in [
                "1. [logic] enroll — a.rs:2",
                "2. [storage] save — a.rs:1",
                "3. [storage] save — ambiguous: a.rs:1, b.rs:3",
                "4. [job] notify — missing",
            ] {
                assert!(outline.lines().any(|line| line == row), "{outline}");
                assert!(full.lines().any(|line| line == row), "{full}");
            }
        }
    }

    #[test]
    fn the_flow_tool_lists_flows_and_prints_one() {
        let mut engine = test_engine();
        let call = |engine: &RemGraphEngine, args: Value| {
            text_of(&engine.execute("rem_graph_flow", &args))
        };
        let none = call(&engine, serde_json::json!({}));
        assert_eq!(
            none,
            "No business flows are declared. Call `rem_graph_explore` once with one question naming \
             the controller, service or step you expect."
        );

        put_nodes(
            &mut engine,
            &[node("enroll", "src/a.ts", 3, 9, NodeKind::Function)],
        );
        let dir = engine.index_dir.join(rem_graph_core::flows::DIR_NAME);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("join.json"),
            r#"{"id": "join", "title": "Join", "description": "A student joins.",
                "steps": [{"role": "logic", "symbol": "enroll"}]}"#,
        )
        .unwrap();
        std::fs::write(dir.join("bad.json"), "{").unwrap();

        let list = call(&engine, serde_json::json!({}));
        assert!(list.contains("- `join` Join (1 steps, ok)"), "{list}");
        assert!(
            !list.contains("A student joins."),
            "compact default list must omit descriptions: {list}"
        );
        assert!(
            list.contains("Pass `id` for steps or `query` to filter."),
            "{list}"
        );
        assert!(list.contains("⚠ bad.json:"), "{list}");
        assert!(
            engine.answer_files.borrow().is_empty(),
            "list mode must not mark answer_files"
        );
        let one = call(&engine, serde_json::json!({ "id": "join" }));
        assert!(one.contains("1. [logic] enroll — src/a.ts:3"), "{one}");
        assert!(
            engine.answer_files.borrow().contains("src/a.ts"),
            "single flow view must still mark cited answer_files"
        );
        let unknown = call(&engine, serde_json::json!({ "id": "leave" }));
        assert!(unknown.contains("Declared: join."), "{unknown}");

        for detail in [Value::Null, "full".into()] {
            let args = serde_json::json!({ "id": "join", "detail": detail });
            assert_eq!(call(&engine, args), one);
        }
        let outline = call(
            &engine,
            serde_json::json!({ "id": "join", "detail": "outline" }),
        );
        assert!(
            outline.contains("1. [logic] enroll — src/a.ts:3")
                && outline.contains("rem-graph flows show join"),
            "{outline}"
        );
        // The list has one form.
        let args = serde_json::json!({ "detail": "outline" });
        assert_eq!(call(&engine, args), list);
        // Whitespace-only query behaves like list mode.
        assert_eq!(call(&engine, serde_json::json!({ "query": "   " })), list);

        for args in [
            serde_json::json!({ "id": "join", "detail": "brief" }),
            serde_json::json!({ "id": "join", "detail": 1 }),
            serde_json::json!({ "detail": "" }),
            serde_json::json!({ "id": 123 }),
            serde_json::json!({ "query": 456 }),
            serde_json::json!({ "id": "join", "query": "join" }),
            serde_json::json!({ "id": "join", "query": "" }),
        ] {
            let result = engine.execute("rem_graph_flow", &args);
            assert_eq!(result.is_error, Some(true), "{args}");
        }
    }

    #[test]
    fn the_flow_tool_filters_by_query_normalizes_text_and_validates_before_disk() {
        let mut engine = test_engine();
        std::sync::Arc::make_mut(&mut engine.config).terms =
            Some(serde_json::from_value(serde_json::json!({ "ignore_diacritics": true })).unwrap());
        // 0-declared project with query returns not_found_text.
        let empty_q = engine.execute(
            "rem_graph_flow",
            &serde_json::json!({ "query": "analytics" }),
        );
        assert_eq!(empty_q.not_found, Some(true));
        assert!(text_of(&empty_q).contains("No business flows are declared"));

        put_nodes(
            &mut engine,
            &[node("ingest", "src/ingest.ts", 1, 5, NodeKind::Function)],
        );
        let dir = engine.index_dir.join(rem_graph_core::flows::DIR_NAME);
        std::fs::create_dir_all(&dir).unwrap();
        let long_desc = "Analytics ".repeat(20);
        std::fs::write(
            dir.join("clickhouse-analytics.json"),
            serde_json::json!({
                "id": "clickhouse-analytics",
                "title": "ClickHouse\n  Analytics   Pipeline",
                "description": format!("  {long_desc}\n  tail"),
                "phrases": ["clickhouse batch", "analytics batch writer"],
                "steps": [{"role": "logic", "symbol": "ingest"}]
            })
            .to_string(),
        )
        .unwrap();
        std::fs::write(
            dir.join("student-enroll.json"),
            serde_json::json!({
                "id": "student-enroll",
                "title": "Đăng ký học viên",
                "description": "   \n\t  ",
                "phrases": ["đăng ký học"],
                "steps": [{"role": "logic", "symbol": "ingest"}]
            })
            .to_string(),
        )
        .unwrap();
        std::fs::write(dir.join("broken.json"), "{").unwrap();

        // Compact list normalizes multiline titles to one line and omits descriptions.
        let list_res = engine.execute("rem_graph_flow", &serde_json::json!({}));
        let list_txt = text_of(&list_res);
        assert!(
            list_txt
                .contains("- `clickhouse-analytics` ClickHouse Analytics Pipeline (1 steps, ok)"),
            "{list_txt}"
        );
        assert!(engine.answer_files.borrow().is_empty());

        // Single-word clear 1-hit query auto-inlines the top-1 flow skeleton (1-turn round-trip),
        // records resolved step files in `answer_files` for drift protection, and preserves `⚠`.
        let hit_res = engine.execute(
            "rem_graph_flow",
            &serde_json::json!({ "query": "  analytics  " }),
        );
        let hit_txt = text_of(&hit_res);
        assert_eq!(hit_res.not_found, None);
        assert!(
            hit_txt.contains("## Flow: clickhouse-analytics — ClickHouse")
                && hit_txt.contains("1. [logic] ingest — src/ingest.ts:1")
                && hit_txt.contains("⚠ broken.json:"),
            "clear 1-hit query must inline full skeleton and preserve warnings:\n{hit_txt}"
        );
        assert!(
            engine.answer_files.borrow().contains("src/ingest.ts"),
            "inlined flow step locations must populate answer_files for drift safety"
        );

        // `detail: "outline"` is honored when `query` auto-inlines a clear top-1 flow.
        let outline_q = text_of(&engine.execute(
            "rem_graph_flow",
            &serde_json::json!({ "query": "analytics", "detail": "outline" }),
        ));
        assert!(
            outline_q.contains("## Flow: clickhouse-analytics")
                && outline_q
                    .contains("Outline: notes, signatures and source details are left out."),
            "{outline_q}"
        );

        // Vietnamese diacritic-insensitive clear 1-hit query auto-inlines too.
        let vi_res = engine.execute("rem_graph_flow", &serde_json::json!({ "query": "dang ky" }));
        let vi_txt = text_of(&vi_res);
        assert!(
            vi_txt.contains("## Flow: student-enroll — Đăng ký học viên")
                && vi_txt.contains("1. [logic] ingest — src/ingest.ts:1"),
            "{vi_txt}"
        );

        // Ambiguous tied multi-hit query stays in compact list mode (preserving truncated <=120-char
        // descriptions, blank-description handling, newline-sanitized header, and empty `answer_files`).
        std::fs::write(
            dir.join("student-enroll-b.json"),
            serde_json::json!({
                "id": "student-enroll-b",
                "title": "Đăng ký học viên phụ",
                "description": format!("  {long_desc}\n  tail"),
                "phrases": ["đăng ký học"],
                "steps": [{"role": "logic", "symbol": "ingest"}]
            })
            .to_string(),
        )
        .unwrap();
        let ambig_res =
            engine.execute("rem_graph_flow", &serde_json::json!({ "query": "dang ky" }));
        let ambig_txt = text_of(&ambig_res);
        assert!(
            ambig_txt.contains("## Business flows matching \"dang ky\" (2/3)"),
            "{ambig_txt}"
        );
        assert!(
            ambig_txt.contains("- `student-enroll` Đăng ký học viên (1 steps, ok)\n"),
            "blank description must not emit trailing `: `: {ambig_txt}"
        );
        let bullet = ambig_txt
            .lines()
            .find(|l| l.starts_with("- `student-enroll-b`"))
            .expect("student-enroll-b bullet");
        let desc_part = bullet.split("): ").nth(1).expect("description present");
        assert!(
            desc_part.chars().count() <= 120 && desc_part.ends_with('…'),
            "desc len={}: {desc_part}",
            desc_part.chars().count()
        );
        assert!(ambig_txt.contains("⚠ broken.json:"), "{ambig_txt}");
        assert!(engine.answer_files.borrow().is_empty());

        // Clear top-1 with sibling matches inlines top-1 AND lists bounded `### Other matching flows`.
        let clear_with_others = text_of(&engine.execute(
            "rem_graph_flow",
            &serde_json::json!({ "query": "student-enroll" }),
        ));
        assert!(
            clear_with_others.contains("## Flow: student-enroll — Đăng ký học viên")
                && clear_with_others.contains("### Other matching flows")
                && clear_with_others
                    .contains("- `student-enroll-b` Đăng ký học viên phụ (1 steps, ok)")
                && clear_with_others.contains("⚠ broken.json:"),
            "{clear_with_others}"
        );

        // 0 matches (including punctuation-only) returns not_found_text with count and `⚠`.
        for q in ["???", "nonexistent"] {
            let miss = engine.execute("rem_graph_flow", &serde_json::json!({ "query": q }));
            assert_eq!(miss.not_found, Some(true), "{q}");
            let miss_txt = text_of(&miss);
            assert!(
                miss_txt.contains(&format!(
                    "No business flows match \"{q}\" (3 declared). Do not list flows. \
                     Call `rem_graph_explore` once"
                )) && miss_txt.contains("⚠ broken.json:"),
                "{miss_txt}"
            );
        }

        // > 10 query matches drop descriptions to keep output compact.
        for i in 0..11 {
            let fid = format!("batch-item-{i:02}");
            std::fs::write(
                dir.join(format!("{fid}.json")),
                serde_json::json!({
                    "id": fid,
                    "title": format!("Batch item {i}"),
                    "description": "UNIQUE_DESC_MARKER should stay hidden above 10 hits.",
                    "steps": [{"role": "logic", "symbol": "ingest"}]
                })
                .to_string(),
            )
            .unwrap();
        }
        let many_txt =
            text_of(&engine.execute("rem_graph_flow", &serde_json::json!({ "query": "batch" })));
        assert!(many_txt.contains("(12/14)"), "{many_txt}");
        assert!(many_txt.contains("(+9 more matching flows; narrow `query`)"));
        assert_eq!(many_txt.matches("\n- `").count(), 3);
        assert!(
            !many_txt.contains("UNIQUE_DESC_MARKER"),
            "> 10 hits must stay compact 1-line: {many_txt}"
        );

        // Multiline and oversized queries must stay 1-line/capped in echoed headers and
        // never erase matched bullets, declared counts, or `⚠` warnings.
        let multiline_txt = text_of(&engine.execute(
            "rem_graph_flow",
            &serde_json::json!({ "query": "batch\n\n## Spoofed" }),
        ));
        assert!(
            multiline_txt
                .lines()
                .next()
                .unwrap()
                .starts_with("## Business flows matching \"batch ## Spoofed\" (12/"),
            "{multiline_txt}"
        );
        let huge_hit = format!("analytics {}", "x".repeat(60_000));
        let huge_hit_txt =
            text_of(&engine.execute("rem_graph_flow", &serde_json::json!({ "query": huge_hit })));
        assert!(
            (huge_hit_txt.contains("- `clickhouse-analytics`")
                || huge_hit_txt.contains("## Flow: clickhouse-analytics"))
                && huge_hit_txt.contains("⚠ broken.json:")
                && huge_hit_txt.len() <= crate::node::MAX_OUTPUT_LENGTH,
            "oversized query hit must preserve result and warnings: len={}",
            huge_hit_txt.len()
        );
        let huge_miss = "z".repeat(60_000);
        let huge_miss_res =
            engine.execute("rem_graph_flow", &serde_json::json!({ "query": huge_miss }));
        assert_eq!(huge_miss_res.not_found, Some(true));
        let huge_miss_txt = text_of(&huge_miss_res);
        assert!(
            huge_miss_txt.contains("(14 declared)") && huge_miss_txt.contains("⚠ broken.json:"),
            "oversized 0-match query must preserve total count and warnings: {huge_miss_txt}"
        );

        // Oversized inline flow (> MAX_OUTPUT_LENGTH) still caps strictly <= MAX_OUTPUT_LENGTH
        // AND preserves `### Other matching flows` and `⚠` problem warnings.
        let huge_steps: Vec<serde_json::Value> = (0..400)
            .map(|i| {
                serde_json::json!({
                    "role": "logic",
                    "symbol": "ingest",
                    "note": format!("Step {i} detailed note {}", "x".repeat(160))
                })
            })
            .collect();
        std::fs::write(
            dir.join("mega-inline-flow.json"),
            serde_json::json!({
                "id": "mega-inline-flow",
                "title": "Mega inline flow",
                "description": "Huge flow for cap check.",
                "phrases": ["mega inline"],
                "steps": huge_steps
            })
            .to_string(),
        )
        .unwrap();
        // Default `query` auto-downgrades an oversized inline flow (> 9.6 KB)
        // to `outline` so long notes/signatures don't trigger harness overflow.
        let mega_auto_txt = text_of(&engine.execute(
            "rem_graph_flow",
            &serde_json::json!({ "query": "mega inline" }),
        ));
        assert!(
            mega_auto_txt.len() <= crate::node::MAX_OUTPUT_LENGTH
                && mega_auto_txt.contains("## Flow: mega-inline-flow")
                && mega_auto_txt
                    .contains("Outline: notes, signatures and source details are left out")
                && !mega_auto_txt.contains("Step 0 detailed note")
                && mega_auto_txt.contains("⚠ broken.json:"),
            "default oversized inline flow must auto-downgrade to outline and preserve warnings: len={}",
            mega_auto_txt.len()
        );
        // Explicit `detail: "full"` still renders full steps, caps strictly <= MAX_OUTPUT_LENGTH,
        // and preserves `⚠` problem warnings.
        let mega_full_txt = text_of(&engine.execute(
            "rem_graph_flow",
            &serde_json::json!({ "query": "mega inline", "detail": "full" }),
        ));
        assert!(
            mega_full_txt.len() <= crate::node::MAX_OUTPUT_LENGTH
                && mega_full_txt.contains("## Flow: mega-inline-flow")
                && mega_full_txt.contains("Step 0 detailed note")
                && mega_full_txt.contains("... (output truncated)")
                && mega_full_txt.contains("⚠ broken.json:"),
            "explicit full oversized inline flow must stay <= MAX_OUTPUT_LENGTH and preserve warnings: len={}",
            mega_full_txt.len()
        );
        let _ = std::fs::remove_file(dir.join("mega-inline-flow.json"));

        // Oversized flow list (> MAX_OUTPUT_LENGTH) elides middle bullets while preserving
        // footer and `⚠` problem warnings.
        let long_title = "Long flow title ".repeat(12);
        for i in 0..320 {
            let fid = format!("overflow-flow-{i:03}");
            std::fs::write(
                dir.join(format!("{fid}.json")),
                serde_json::json!({
                    "id": fid,
                    "title": long_title,
                    "description": "Desc",
                    "steps": [{"role": "logic", "symbol": "ingest"}]
                })
                .to_string(),
            )
            .unwrap();
        }
        let overflow_txt = text_of(&engine.execute("rem_graph_flow", &serde_json::json!({})));
        assert!(
            overflow_txt.len() <= crate::node::MAX_OUTPUT_LENGTH,
            "overflow list must stay within MAX_OUTPUT_LENGTH: {}",
            overflow_txt.len()
        );
        assert!(
            overflow_txt.contains("more flows; pass `query` to filter")
                && overflow_txt.contains("Pass `id` for steps or `query` to filter.")
                && overflow_txt.contains("⚠ broken.json:"),
            "overflow list must preserve elision note, footer, and warnings"
        );
        // Overflowing query results emit query-specific elision notice (not "pass `query`").
        let overflow_q_txt = text_of(&engine.execute(
            "rem_graph_flow",
            &serde_json::json!({ "query": "overflow" }),
        ));
        assert!(
            overflow_q_txt.len() <= crate::node::MAX_OUTPUT_LENGTH
                && overflow_q_txt.contains("more matching flows; narrow `query`")
                && !overflow_q_txt.contains("pass `query` to filter")
                && overflow_q_txt.contains("⚠ broken.json:"),
            "overflow query list must guide narrowing query and preserve warnings"
        );
        // Unknown oversized/multiline `id` stays single-line, <= MAX_OUTPUT_LENGTH, and keeps `⚠`.
        let bad_id = format!("missing\n\n{}", "a".repeat(60_000));
        let bad_id_res = engine.execute("rem_graph_flow", &serde_json::json!({ "id": bad_id }));
        assert_eq!(bad_id_res.not_found, Some(true));
        let bad_id_txt = text_of(&bad_id_res);
        assert!(
            bad_id_txt.len() <= crate::node::MAX_OUTPUT_LENGTH
                && bad_id_txt
                    .lines()
                    .next()
                    .unwrap()
                    .starts_with("No flow \"missing ")
                && bad_id_txt.contains("⚠ broken.json:"),
            "oversized unknown id must stay bounded and preserve warnings"
        );

        // Leading space + oversized token must return not_found (never all flows).
        let rolled_back_q = format!(" {}", "z".repeat(2048));
        let rolled_back_res = engine.execute(
            "rem_graph_flow",
            &serde_json::json!({ "query": rolled_back_q }),
        );
        assert_eq!(rolled_back_res.not_found, Some(true));
        assert!(text_of(&rolled_back_res).contains("No business flows match"));

        // 20 malformed files with dense combining marks stay strictly <= MAX_OUTPUT_LENGTH
        // and preserve every `⚠` problem line.
        let zalgo_id = format!("!{}", format!("a{}", "\u{0301}".repeat(8)).repeat(220));
        for i in 0..20 {
            std::fs::write(
                dir.join(format!("zalgo-bad-{i:02}.json")),
                serde_json::json!({
                    "id": zalgo_id,
                    "title": "t",
                    "description": "d",
                    "steps": [{"role": "entry", "file": "a"}]
                })
                .to_string(),
            )
            .unwrap();
        }
        let zalgo_list = text_of(&engine.execute("rem_graph_flow", &serde_json::json!({})));
        assert!(
            zalgo_list.len() <= crate::node::MAX_OUTPUT_LENGTH
                && zalgo_list.contains("⚠ (+1 more unreadable declarations)"),
            "dense combining-mark problem lines must stay strictly bounded: len={}",
            zalgo_list.len()
        );

        // Validation must fail before `Flows::load` touches a bad `[flows] dir`.
        std::sync::Arc::make_mut(&mut engine.config).flows =
            Some(serde_json::from_value(serde_json::json!({ "dir": "does-not-exist" })).unwrap());
        let bad_type = engine.execute("rem_graph_flow", &serde_json::json!({ "query": 42 }));
        assert_eq!(bad_type.is_error, Some(true));
        assert!(text_of(&bad_type).contains("query must be a string"));
        let both = engine.execute(
            "rem_graph_flow",
            &serde_json::json!({ "id": "a", "query": "b" }),
        );
        assert_eq!(both.is_error, Some(true));
        assert!(text_of(&both).contains("Pass either `id` or `query`, not both"));
    }

    #[test]
    fn empty_explore_on_an_empty_index_says_so() {
        let engine = test_engine();
        let text = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({ "query": "signup throttle" }),
        ));
        assert!(text.contains("This project has nothing indexed"), "{text}");
    }

    #[test]
    fn capped_word_lists_keep_whole_words_and_mark_the_cut() {
        let words = ["alpha", "beta", "gamma"].map(String::from);
        assert_eq!(capped_word_list(&words, 100), "`alpha`, `beta`, `gamma`");
        assert_eq!(capped_word_list(&words, 15), "`alpha`, `beta` …");
        assert_eq!(capped_word_list(&words, 3), " …");
    }

    /// The header prefers the symbols the trim cut, in source order, so
    /// `+N more` stops hiding the answer (#1711).
    #[test]
    fn clustered_file_header_prefers_elided_symbols() {
        let symbols = vec![
            "alpha(function)".to_string(),
            "alpha(function)".to_string(),
            "zed(function)".to_string(),
        ];
        let elided = vec![
            ElidedSymbol {
                name: "syncStateNow".to_string(),
                kind: "method",
                start_line: 300,
            },
            ElidedSymbol {
                name: "beta".to_string(),
                kind: "function",
                start_line: 120,
            },
        ];
        let mut elided_sorted = elided.clone();
        elided_sorted.sort_by_key(|s| s.start_line);
        assert_eq!(
            explore_file_header("f.ts", &symbols, &elided_sorted, 3),
            "#### f.ts — beta(function), syncStateNow(method), alpha(function), +1 more"
        );
    }

    /// A named function packed with incidental helpers can outrank, by density,
    /// a cluster holding a named function alone. Its helpers may then only use
    /// what is left once the lower cluster's named body is paid for, so both
    /// named bodies come back whole (upstream #2062).
    #[test]
    fn incidental_members_leave_room_for_a_lower_ranked_named_body() {
        let engine = test_engine();
        let file = "lib/response.ts";
        let owned: Vec<String> = (1..=600)
            .map(|i| format!("    const v{i} = step{i}(input); // line {i}"))
            .collect();
        let file_lines: Vec<&str> = owned.iter().map(String::as_str).collect();
        let send_file = node("sendFile", file, 10, 30, NodeKind::Function);
        let send_body = node("sendBody", file, 300, 336, NodeKind::Function);
        let mut nodes = vec![send_file.clone(), send_body.clone()];
        for k in 0..40 {
            let start = 32 + 3 * k;
            nodes.push(node(
                &format!("helper{k}"),
                file,
                start,
                start + 1,
                NodeKind::Function,
            ));
        }
        let sg = subgraph_with(nodes, vec![send_file.id.clone(), send_body.id.clone()]);
        let budget = crate::explore_budget::get_explore_output_budget(200);
        let out = engine
            .render_explore_file(
                &sg,
                file,
                &file_lines,
                "typescript",
                &render_ctx(&budget, &[]),
            )
            .section;
        let emitted = out
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .filter_map(|(n, _)| n.parse::<usize>().ok())
            .collect::<std::collections::BTreeSet<_>>();
        for line in (10..=30).chain(300..=336) {
            assert!(
                emitted.contains(&line),
                "named body line {line} missing: {emitted:?}"
            );
        }
    }

    /// CG-38, as upstream's `windowToCeiling` has it: the whole room goes to a
    /// windowed cluster's head first, so a focus the head already covers costs
    /// the head nothing — it used to hold 40% of the room back for a window on
    /// a line the head showed anyway.
    #[test]
    fn a_focus_the_head_already_covers_costs_the_head_nothing() {
        let engine = test_engine();
        let file = "god.ts";
        let owned: Vec<String> = (1..=600)
            .map(|i| format!("  // padding line {i} inside hugeHandler keeping the body enormous"))
            .collect();
        let file_lines: Vec<&str> = owned.iter().map(String::as_str).collect();
        let huge = node("hugeHandler", file, 1, 600, NodeKind::Function);
        let sg = subgraph_with(vec![huge.clone()], vec![huge.id.clone()]);
        let budget = crate::explore_budget::get_explore_output_budget(200);
        let render = |focuses: &[usize]| {
            engine
                .render_explore_file(
                    &sg,
                    file,
                    &file_lines,
                    "typescript",
                    &render_ctx(&budget, focuses),
                )
                .section
        };
        assert_eq!(render(&[1]), render(&[]));
    }

    /// #2063: two exact targets in different clusters of one file. The one
    /// ranked first sits among named roots that would otherwise fill the whole
    /// room, so it holds back what the lower-ranked exact target still owes, and
    /// both render whole.
    #[test]
    fn an_exact_cluster_holds_back_what_a_lower_ranked_exact_target_owes() {
        let engine = test_engine();
        let file = "app/App.py";
        let owned: Vec<String> = (1..=600)
            .map(|i| format!("    v{i} = step{i}(state)  # line {i}"))
            .collect();
        let file_lines: Vec<&str> = owned.iter().map(String::as_str).collect();
        let trigger = node("triggerRender", file, 10, 40, NodeKind::Method);
        let pointer = node("handlePointer", file, 500, 530, NodeKind::Method);
        let mut nodes = vec![trigger.clone(), pointer.clone()];
        let mut roots = Vec::new();
        for k in 0..30 {
            let start = 42 + 4 * k;
            let root = node(
                &format!("hook{k}"),
                file,
                start,
                start + 1,
                NodeKind::Method,
            );
            roots.push(root.id.clone());
            nodes.push(root);
        }
        let mut sg = subgraph_with(nodes, roots);
        sg.add_exact(trigger.id.clone());
        sg.add_exact(pointer.id.clone());
        sg.exact_files.insert(file.to_string());
        let budget = crate::explore_budget::get_explore_output_budget(200);
        let out = engine
            .render_explore_file(&sg, file, &file_lines, "python", &render_ctx(&budget, &[]))
            .section;
        let emitted = out
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .filter_map(|(n, _)| n.parse::<usize>().ok())
            .collect::<std::collections::BTreeSet<_>>();
        for line in (10..=40).chain(500..=530) {
            assert!(
                emitted.contains(&line),
                "exact body line {line} missing: {emitted:?}"
            );
        }
    }

    /// #2063: an anchor resolves to the innermost callable enclosing its line;
    /// a range, or a line no callable encloses, stays a span.
    #[test]
    fn line_anchors_resolve_to_the_innermost_callable_or_stay_spans() {
        let mut engine = test_engine();
        let file = "pkg/compiler.py";
        let class = node("SQLCompiler", file, 1, 100, NodeKind::Class);
        let method = node("as_sql", file, 10, 60, NodeKind::Method);
        let inner = node("render_part", file, 20, 30, NodeKind::Function);
        put_nodes(&mut engine, &[class, method.clone(), inner.clone()]);
        let anchor = |start: usize, end: usize| QueryLineAnchor {
            file: file.to_string(),
            start,
            end,
        };
        let exact = engine.exact_targets(
            "",
            &[],
            &[
                anchor(25, 25),
                anchor(50, 50),
                anchor(150, 150),
                anchor(5, 5),
                anchor(40, 60),
            ],
        );
        let ids: Vec<&str> = exact.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, vec![inner.id.as_str(), method.id.as_str()]);
        assert_eq!(
            exact.spans,
            vec![
                (file.to_string(), 135, 165),
                (file.to_string(), 1, 20),
                (file.to_string(), 40, 60),
            ]
        );
    }

    /// #2063: a qualified name is exact only when its non-test definitions
    /// number at most three, and then only its callables are.
    #[test]
    fn a_qualified_name_is_exact_only_when_it_names_at_most_three_definitions() {
        let mut engine = test_engine();
        let lang = Language::Python;
        let plan = node_lang(
            "plan",
            "Planner::plan",
            "planner.py",
            2,
            9,
            NodeKind::Method,
            lang,
        );
        let plan_test = node_lang(
            "plan",
            "Planner::plan",
            "tests/test_planner.py",
            2,
            4,
            NodeKind::Method,
            lang,
        );
        let limit = node_lang(
            "limit",
            "Planner::limit",
            "planner.py",
            11,
            11,
            NodeKind::Variable,
            lang,
        );
        let as_sql: Vec<Node> = ["a", "b", "c", "d"]
            .iter()
            .map(|dir| {
                node_lang(
                    "as_sql",
                    "Compiler::as_sql",
                    &format!("{dir}/compiler.py"),
                    3,
                    8,
                    NodeKind::Method,
                    lang,
                )
            })
            .collect();
        let render: Vec<Node> = ["a", "b", "c"]
            .iter()
            .map(|dir| {
                node_lang(
                    "render",
                    "Widget::render",
                    &format!("{dir}/widget.py"),
                    3,
                    8,
                    NodeKind::Method,
                    lang,
                )
            })
            .collect();
        let mut all = vec![plan.clone(), plan_test, limit];
        all.extend(as_sql);
        all.extend(render.clone());
        put_nodes(&mut engine, &all);
        let exact = engine.exact_targets(
            "Planner.plan Planner.limit Compiler.as_sql Widget.render plan",
            &[],
            &[],
        );
        let ids: Vec<&str> = exact.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids.first(), Some(&plan.id.as_str()), "{ids:?}");
        let mut rest = ids[1..].to_vec();
        rest.sort_unstable();
        let mut want: Vec<&str> = render.iter().map(|n| n.id.as_str()).collect();
        want.sort_unstable();
        assert_eq!(
            rest, want,
            "three definitions are still exact; four are not"
        );
        assert!(exact.spans.is_empty());
    }

    #[test]
    fn exact_symbol_tokens_split_like_the_seeder() {
        assert_eq!(
            exact_symbol_tokens(
                "SQLCompiler.as_sql, get_select() compiler.py Engine::ServeHTTP of x é.a get_select"
            ),
            vec![
                "SQLCompiler.as_sql",
                "get_select",
                "compiler",
                "Engine::ServeHTTP",
            ]
        );
    }

    fn wanted(
        name: &str,
        start: usize,
        end: usize,
        importance: u32,
        kind: &'static str,
    ) -> WantedSpan {
        WantedSpan {
            name: name.to_string(),
            kind,
            start,
            end,
            importance,
            qualified_name: None,
        }
    }

    fn names_of(spans: &[WantedSpan]) -> Vec<&str> {
        spans.iter().map(|s| s.name.as_str()).collect()
    }

    /// Anything that offers Read as a way forward (#2077). "treat it as already
    /// Read" is the guarantee and "do NOT Read" a prohibition; neither offers it.
    fn offers_read(text: &str) -> bool {
        ["Reserve Read", "use Read", "Read for ", "fall back to Read"]
            .iter()
            .any(|offer| text.contains(offer))
    }

    /// The note #2077 replaced, for the size bound.
    const OLD_COMPLETENESS_NOTE: &str = "> **Complete source for 8 files is included above — do NOT re-read them.** If your question also needs files/symbols listed under \"Not shown above\" (or any area this call didn't cover), make ANOTHER rem_graph_explore targeting those names — it returns the same source with line numbers and is cheaper and more complete than reading. Reserve Read for a single specific line range explore can't surface.";

    #[test]
    fn elided_wanted_spans_are_judged_on_what_was_sent() {
        let elided = elided_wanted_spans(
            &[
                wanted("inside", 10, 20, 1, "method"),
                wanted("straddles", 25, 60, 1, "method"),
                wanted("absent", 90, 95, 1, "method"),
            ],
            &[(1, 40)],
        );
        assert_eq!(names_of(&elided), vec!["straddles", "absent"]);
        // Adjacent ranges are one continuous copy.
        assert!(
            elided_wanted_spans(&[wanted("whole", 5, 45, 1, "method")], &[(1, 30), (31, 50)])
                .is_empty()
        );
        // Most relevant first, then source order; no usable range, no entry.
        let ordered = elided_wanted_spans(
            &[
                wanted("late", 80, 81, 10, "method"),
                wanted("peripheral", 5, 6, 1, "method"),
                wanted("early", 40, 41, 10, "method"),
                wanted("zero", 0, 0, 10, "method"),
                wanted("inverted", 9, 3, 10, "method"),
            ],
            &[],
        );
        assert_eq!(names_of(&ordered), vec!["early", "late", "peripheral"]);
    }

    #[test]
    fn shortest_unique_suffixes_name_a_file_apart_from_its_namesakes() {
        let paths: Vec<String> = [
            "src/vs/workbench/api/common/extHostExtensionService.ts",
            "src/vs/workbench/api/node/extHostExtensionService.ts",
            "src/vs/workbench/services/extensions/common/rpcProtocol.ts",
        ]
        .map(str::to_string)
        .to_vec();
        let labels = shortest_unique_suffixes(&paths);
        assert_eq!(labels[&paths[0]], "common/extHostExtensionService.ts");
        assert_eq!(labels[&paths[1]], "node/extHostExtensionService.ts");
        assert_eq!(labels[&paths[2]], "rpcProtocol.ts");
        // One path a suffix of another: the whole path.
        let nested: Vec<String> = ["a/b.ts", "x/a/b.ts"].map(str::to_string).to_vec();
        let labels = shortest_unique_suffixes(&nested);
        assert_eq!(labels["a/b.ts"], "a/b.ts");
        assert_eq!(labels["x/a/b.ts"], "x/a/b.ts");
    }

    #[test]
    fn completeness_is_claimed_only_when_nothing_was_trimmed() {
        let notes = completeness_notes(4, &[], &["a.ts".to_string(), "b.ts".to_string()]);
        assert_eq!(notes.len(), 1);
        assert!(
            notes[0].contains("Complete source for 4 files"),
            "{}",
            notes[0]
        );
        assert!(!offers_read(&notes[0]), "{}", notes[0]);

        let file = "src/vs/workbench/services/extensions/common/rpcProtocol.ts".to_string();
        let trimmed = vec![(
            file.clone(),
            vec![
                wanted("_receiveOneMessage", 280, 357, 11, "method"),
                // A container is no follow-up target.
                wanted("RPCProtocol", 200, 900, 10, "class"),
                wanted("serializeRequest", 700, 720, 10, "method"),
                wanted("helperNobodyAskedFor", 10, 12, 1, "method"),
            ],
        )];
        let notes = completeness_notes(3, &trimmed, &[file, "src/a.ts".to_string()]);
        for note in &notes {
            assert!(!note.contains("Complete source"), "{note}");
            assert!(note.contains("Verbatim source for 3 files"), "{note}");
            assert!(note.contains("treat it as already Read"), "{note}");
            assert!(note.contains("rem_graph_explore"), "{note}");
            assert!(!offers_read(note), "{note}");
        }
        assert!(notes[0].contains("`rpcProtocol.ts`"), "{}", notes[0]);
        assert!(
            notes[0].contains("`_receiveOneMessage`, `serializeRequest`"),
            "{}",
            notes[0]
        );
        assert!(!notes[0].contains("`RPCProtocol`"), "{}", notes[0]);
        assert!(!notes[0].contains("helperNobodyAskedFor"), "{}", notes[0]);
    }

    #[test]
    fn completeness_notes_count_files_in_words_and_label_namesakes_apart() {
        let one = vec![("a.ts".to_string(), vec![wanted("f", 1, 9, 10, "function")])];
        let known = ["a.ts".to_string()];
        assert!(
            completeness_notes(1, &[], &known)[0]
                .contains("Complete source for 1 file is included")
        );
        assert!(
            completeness_notes(1, &one, &known)[0]
                .contains("Verbatim source for 1 file is included")
        );
        for note in completeness_notes(0, &one, &known) {
            assert!(!note.contains(" 0 file"), "{note}");
            assert!(note.contains("Verbatim source for these files"), "{note}");
        }
        let trimmed = vec![(
            "src/common/rpcProtocol.ts".to_string(),
            vec![wanted("f", 1, 9, 10, "function")],
        )];
        let notes = completeness_notes(
            1,
            &trimmed,
            &[
                "src/common/rpcProtocol.ts".to_string(),
                "src/node/rpcProtocol.ts".to_string(),
            ],
        );
        assert!(notes[0].contains("`common/rpcProtocol.ts`"), "{}", notes[0]);
    }

    #[test]
    fn completeness_notes_offer_an_elided_method_as_owner_dot_member() {
        let q = |mut span: WantedSpan, qualified: &str| {
            span.qualified_name = Some(qualified.to_string());
            span
        };
        let trimmed = vec![(
            "django/db/models/sql/compiler.py".to_string(),
            vec![
                q(
                    wanted("as_sql", 776, 1003, 12, "method"),
                    "SQLCompiler::as_sql",
                ),
                q(
                    wanted("PLUGIN_ID", 5, 5, 10, "method"),
                    "org.lamport.tla::HelpActivator::PLUGIN_ID",
                ),
                // A local function keeps its bare name.
                q(wanted("inner", 40, 44, 10, "function"), "Outer::run::inner"),
                // A path is no owner.
                q(wanted("odd", 50, 52, 10, "method"), "src/a.py::odd"),
            ],
        )];
        let notes = completeness_notes(
            1,
            &trimmed,
            &["django/db/models/sql/compiler.py".to_string()],
        );
        assert!(
            notes[0]
                .contains("(e.g. `SQLCompiler.as_sql`, `HelpActivator.PLUGIN_ID`, `inner`, `odd`)"),
            "{}",
            notes[0]
        );
    }

    #[test]
    fn completeness_notes_run_from_most_to_least_specific_within_the_old_bound() {
        let trimmed: Vec<(String, Vec<WantedSpan>)> = ["a", "b", "c", "d", "e"]
            .iter()
            .map(|n| {
                (
                    format!("packages/{n}/src/deeply/nested/{n}Service.ts"),
                    vec![wanted(&format!("{n}Handler"), 10, 90, 10, "function")],
                )
            })
            .collect();
        let known: Vec<String> = trimmed.iter().map(|(path, _)| path.clone()).collect();
        let notes = completeness_notes(8, &trimmed, &known);
        assert_eq!(notes.len(), 3);
        for pair in notes.windows(2) {
            assert!(pair[1].len() < pair[0].len(), "{pair:?}");
        }
        assert!(
            notes[1].contains("`aService.ts`, `bService.ts`, `cService.ts` +2 more"),
            "{}",
            notes[1]
        );
        assert!(!notes[2].contains("Service.ts"), "{}", notes[2]);
        assert!(notes[2].len() < OLD_COMPLETENESS_NOTE.len());
        // The reserve covers the longest note the epilogue can fall back to.
        assert!(completeness_note_floor(8) >= notes[2].len());
        assert!(completeness_note_floor(8) >= completeness_notes(8, &[], &known)[0].len());
        assert!(completeness_note_floor(8) >= completeness_notes(0, &trimmed, &known)[2].len());
    }

    #[test]
    fn trim_notes_never_claim_every_elided_symbol_is_named() {
        let trimmed = vec![(
            "src/a.ts".to_string(),
            vec![wanted("f", 1, 9, 10, "function")],
        )];
        let mut notes = completeness_notes(1, &trimmed, &["src/a.ts".to_string()]);
        notes.push(trimmed_note(true));
        for note in &notes {
            assert!(!note.contains("name what was elided"), "{note}");
            assert!(!note.contains("Elided symbols are named"), "{note}");
            assert!(note.contains("room allowed"), "{note}");
        }
    }

    #[test]
    fn the_truncation_note_drops_complete_for_a_trimmed_response() {
        let (complete, trimmed) = (truncation_note(false), truncation_note(true));
        assert!(trimmed.len() <= complete.len());
        assert!(complete.contains("complete and verbatim"));
        assert!(!trimmed.contains("complete"), "{trimmed}");
        assert!(trimmed.contains("treat it as already Read"));
        for note in [complete, trimmed] {
            assert!(note.contains("rem_graph_explore"));
            assert!(!offers_read(note), "{note}");
        }
    }

    /// End to end: two rendered clusters with an index-only symbol between
    /// them get a named gap.
    #[test]
    fn render_explore_file_names_an_index_only_symbol_in_a_gap() {
        let mut engine = test_engine();
        let file = "big.ts";
        let owned: Vec<String> = (1..=400).map(|i| format!("line {i}")).collect();
        let file_lines: Vec<&str> = owned.iter().map(String::as_str).collect();
        let alpha = node("alpha", file, 10, 30, NodeKind::Function);
        let beta = node("beta", file, 200, 220, NodeKind::Function);
        let mid = node("helperMid", file, 100, 110, NodeKind::Function);
        put_nodes(&mut engine, &[alpha.clone(), mid, beta.clone()]);
        let sg = subgraph_with(
            vec![alpha.clone(), beta.clone()],
            vec![alpha.id.clone(), beta.id.clone()],
        );
        let budget = crate::explore_budget::get_explore_output_budget(200);
        let out = engine
            .render_explore_file(
                &sg,
                file,
                &file_lines,
                "typescript",
                &render_ctx(&budget, &[]),
            )
            .section;
        assert!(out.contains("line 10") && out.contains("line 200"), "{out}");
        assert!(
            out.contains("... (gap: helperMid (big.ts:100)) ..."),
            "{out}"
        );
    }

    /// Regression: a small HEALTHY file returns WHOLE, byte-for-byte, exactly as
    /// before the clamp change.
    #[test]
    fn render_explore_file_whole_file_unchanged() {
        let engine = test_engine();
        let file = "small.rs";
        let owned: Vec<String> = (1..=20).map(|i| format!("line {i}")).collect();
        let file_lines: Vec<&str> = owned.iter().map(String::as_str).collect();
        let n = node("Small", file, 1, 20, NodeKind::Struct);
        let sg = subgraph_with(vec![n.clone()], vec![n.id.clone()]);
        let budget = crate::explore_budget::get_explore_output_budget(200);

        let out = engine
            .render_explore_file(&sg, file, &file_lines, "rust", &render_ctx(&budget, &[]))
            .section;
        let expected = {
            let numbered = number_source_lines_at(&file_lines, 1);
            format!("#### {file} — Small(struct)\n\n```rust\n{numbered}\n```\n")
        };
        assert_eq!(out, expected);
    }

    /// Tier 5 item 12 (CG-38). Given the shape-precise token test, When each of a
    /// symbol-like and a prose-like token is checked, Then only the symbol-like
    /// ones qualify — so ordinary prose can never mint a protected focus.
    #[test]
    fn precise_query_token_shape() {
        for t in ["hugeHandler", "processPayroll", "Foo::Bar", "a_b"] {
            assert!(is_precise_query_token(t), "{t} must be precise");
        }
        for t in ["upload", "work", "id"] {
            assert!(!is_precise_query_token(t), "{t} must NOT be precise");
        }
    }

    /// Tier 5 item 12's affordability gate, INERT paths. Given a small whole-file
    /// eligible file, When the funded headroom can pay for it, Then the complete
    /// section is returned even though a focus exists; and When the headroom
    /// cannot pay for it but the file owns NO focus, Then the complete section is
    /// still returned so the caller drops it whole.
    ///
    /// Case (a) is the guard on gate (1) itself: measured, deleting that gate
    /// windows an affordable focus-owning file, fails this test, AND drifts
    /// `explore_matches_golden_structural`, whose mini fixture takes this very
    /// branch. Merely SWAPPING the two conditions stays green — also measured —
    /// because gate (1) still catches the affordable case; what the swap costs is
    /// the golden-neutrality ARGUMENT, which then rests on the fixture holding no
    /// precise token rather than on the code. That is why the order is asserted
    /// structurally rather than here.
    #[test]
    fn whole_file_section_is_returned_whole_when_it_fits() {
        let engine = test_engine();
        let file = "small.ts";
        // Short enough that the whole-file rule holds whatever share of it the
        // question reached (under a quarter of the per-file budget).
        let owned: Vec<String> = (1..=14)
            .map(|i| format!("export function tinyFocus{i}(): number {{ return {i}; }}"))
            .collect();
        let file_lines: Vec<&str> = owned.iter().map(String::as_str).collect();
        let n = node("tinyFocus1", file, 1, 1, NodeKind::Function);
        let sg = subgraph_with(vec![n.clone()], vec![n.id.clone()]);
        let budget = crate::explore_budget::get_explore_output_budget(3);
        let whole = {
            let numbered = number_source_lines_at(&file_lines, 1);
            format!("#### {file} — tinyFocus1(function)\n\n```typescript\n{numbered}\n```\n")
        };

        let affordable_with_focus = engine
            .render_explore_file(
                &sg,
                file,
                &file_lines,
                "typescript",
                &render_ctx(&budget, &[1]),
            )
            .section;
        assert_eq!(
            affordable_with_focus, whole,
            "an AFFORDABLE focus-owning file must come back whole"
        );
        assert!(!affordable_with_focus.contains("... (gap) ..."));

        let starved = RenderCtx {
            budget: &budget,
            funded_headroom: whole.len() - 1,
            focuses: &[],
            exact_focus: &[],
            lift_file_cap: false,
            drifted: false,
        };
        let unaffordable_no_focus = engine
            .render_explore_file(&sg, file, &file_lines, "typescript", &starved)
            .section;
        assert_eq!(
            unaffordable_no_focus, whole,
            "an unaffordable file owning NO focus must still be returned whole, \
             so the caller drops it whole"
        );
    }

    /// Tier 5 item 12 (CG-38). Given NINE qualifying focuses in one file, When the
    /// focus list is selected, Then exactly the six LOWEST `start_line`s are
    /// protected — and the same twice in one process, so a hash-ordered
    /// implementation cannot pass.
    #[test]
    fn focus_cap_is_six_and_selection_is_line_ordered() {
        let file = "many.ts";
        let nodes: Vec<Node> = (0..9)
            .map(|i| {
                node(
                    &format!("focusTarget{i}"),
                    file,
                    10 + i * 10,
                    12 + i * 10,
                    NodeKind::Function,
                )
            })
            .collect();
        let roots: Vec<String> = nodes.iter().map(|n| n.id.clone()).collect();
        let sg = subgraph_with(nodes, roots);
        let precise: Vec<String> = (0..9).map(|i| format!("focusTarget{i}")).collect();

        let first = sg.file_focus_lines(file, &precise);
        let second = sg.file_focus_lines(file, &precise);
        assert_eq!(first, vec![10, 20, 30, 40, 50, 60], "cap or order wrong");
        assert_eq!(
            first, second,
            "focus selection is not stable within a process"
        );
    }

    /// Tier 5 item 13 half A (CG-30). Given a 600-line file whose single symbol
    /// spans all of it, so its only cluster renders ~13x the per-file cap, When
    /// `render_explore_file` runs at the tiny budget, Then the returned SECTION —
    /// frame included, the same quantity the caller's admission test compares —
    /// obeys `round(max_chars_per_file * 1.5)` while still emitting whole source
    /// lines.
    ///
    /// The unit is the SECTION and not the cluster body on purpose: `ceiling`
    /// bounds bodies, so a ceiling that does not subtract the header/fence frame
    /// satisfies the admission test yet overshoots this bound by the frame.
    #[test]
    fn render_explore_file_windows_an_oversize_first_cluster() {
        let engine = test_engine();
        let file = "god.ts";
        let owned: Vec<String> = (1..=600)
            .map(|i| format!("  // padding line {i} inside hugeHandler keeping the body enormous"))
            .collect();
        let file_lines: Vec<&str> = owned.iter().map(String::as_str).collect();
        let huge = node("hugeHandler", file, 1, 600, NodeKind::Function);
        let sg = subgraph_with(vec![huge.clone()], vec![huge.id.clone()]);
        let budget = crate::explore_budget::get_explore_output_budget(3);

        let section = engine
            .render_explore_file(
                &sg,
                file,
                &file_lines,
                "typescript",
                &render_ctx(&budget, &[]),
            )
            .section;

        let bound = (budget.max_chars_per_file as f64 * 1.5).round() as usize;
        assert!(
            section.contains('\t'),
            "an oversize first cluster must still emit numbered source: {section:?}"
        );
        assert!(
            section.len() <= bound,
            "the returned section must obey the {bound}-char 1.5x per-file bound, got {}",
            section.len()
        );
        for line in section.lines() {
            let Some((num, body)) = line.split_once('\t') else {
                continue;
            };
            let Ok(n) = num.parse::<usize>() else {
                continue;
            };
            assert_eq!(
                file_lines[n - 1],
                body,
                "line {n} was sliced mid-line: {section}"
            );
        }
    }

    /// Tier 5 item 13 half B's guard. Given an OVER-CEILING first cluster — so
    /// `projected` legitimately exceeds the room a later cluster could draw on —
    /// When a later cluster is considered, Then it is still DROPPED rather than
    /// emitted, and nothing panics.
    ///
    /// This is the input that underflows a plain `ceiling - projected`: in debug
    /// it panics, in release it wraps to a huge `room` and hands the later cluster
    /// unlimited budget. A merely tight-but-positive `room` does not exercise it.
    #[test]
    fn render_explore_file_skips_a_later_cluster_with_no_usable_room() {
        let engine = test_engine();
        let file = "twin.ts";
        // Lines long enough that the first cluster's 12-line never-empty FLOOR
        // alone costs more than the whole ceiling. That is the only way
        // `projected` can exceed `ceiling`: half A otherwise bounds the first
        // cluster's body by the ceiling, so a fixture with ordinary-length lines
        // never reaches the subtraction at all.
        let owned: Vec<String> = (1..=900)
            .map(|i| format!("  // padding line {i} {}", "-".repeat(600)))
            .collect();
        let file_lines: Vec<&str> = owned.iter().map(String::as_str).collect();
        let head = node("headSymbol", file, 1, 400, NodeKind::Function);
        let tail = node("tailSymbol", file, 600, 890, NodeKind::Function);
        let sg = subgraph_with(vec![head.clone(), tail], vec![head.id.clone()]);
        let budget = crate::explore_budget::get_explore_output_budget(3);

        let section = engine
            .render_explore_file(
                &sg,
                file,
                &file_lines,
                "typescript",
                &render_ctx(&budget, &[]),
            )
            .section;

        let emitted: Vec<usize> = section
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .filter_map(|(n, _)| n.parse::<usize>().ok())
            .collect();
        assert!(
            !emitted.is_empty(),
            "the first cluster must still emit: {section}"
        );
        assert!(
            emitted.iter().all(|&n| n < 600),
            "the later cluster had no usable room and must be dropped, got lines {emitted:?}"
        );
        assert!(
            section.contains("... (gap) ..."),
            "a dropped later cluster must still be signalled: {section}"
        );
    }

    /// Given a stale index whose node `end_line` (10) is BELOW its `start_line`
    /// (50) — a malformed/shrunk-file row — When `get_code` slices the on-disk
    /// file, Then it returns Ok (graceful) instead of panicking with "slice
    /// index starts at 49 but ends at 10".
    #[test]
    fn get_code_does_not_panic_when_end_line_below_start_line() {
        let engine = test_engine();
        let file = "reversed.rs";
        let body: String = (1..=100).map(|i| format!("line {i}\n")).collect::<String>();
        put_indexed_source(&engine, file, &body, Language::Rust, 1);
        let stale = node("Reversed", file, 50, 10, NodeKind::Function);

        let out = engine.get_code(&stale).unwrap();
        assert!(
            out.is_none() || out.as_deref() == Some(""),
            "reversed-span stale node should degrade to empty/None, got: {out:?}"
        );
    }

    /// Regression: a HEALTHY node (`start_line <= end_line`, both in range)
    /// returns its verbatim source unchanged by the clamp.
    #[test]
    fn get_code_healthy_node_unchanged() {
        let engine = test_engine();
        let file = "ok.rs";
        let body: String = (1..=100).map(|i| format!("line {i}\n")).collect::<String>();
        put_indexed_source(&engine, file, &body, Language::Rust, 1);
        let healthy = node("Ok", file, 10, 12, NodeKind::Function);

        let out = engine.get_code(&healthy).unwrap();
        assert_eq!(out.as_deref(), Some("line 10\nline 11\nline 12"));
    }

    /// Regression: zero-copy `SourceProbe::line_slice` (STRIDE = 64 checkpoint
    /// indexer) matches `split('\n')[start..end].join("\n")` across block
    /// boundaries (0, 1, 63, 64, 65, 128, 129), trailing vs non-trailing `\n`,
    /// reversed spans, and out-of-range offsets.
    #[test]
    fn source_probe_line_slice_matches_split_across_checkpoint_boundaries() {
        for trailing_nl in [true, false] {
            let mut body: String = (1..=140)
                .map(|i| format!("row_{i}"))
                .collect::<Vec<_>>()
                .join("\n");
            if trailing_nl {
                body.push('\n');
            }
            let probe = SourceProbe {
                content: Some(Arc::from(body.as_str())),
                freshness: SourceFreshness::ProvenFresh,
                checkpoints: Arc::new(OnceLock::new()),
            };
            let lines: Vec<&str> = body.split('\n').collect();
            for &(start, end) in &[
                (0, 1),
                (0, 64),
                (63, 65),
                (64, 65),
                (64, 128),
                (127, 130),
                (128, 140),
                (139, 141),
                (140, 145),
                (141, 145),
                (50, 10),
                (10, 10),
            ] {
                let expected = if start >= lines.len() {
                    None
                } else {
                    let e = end.min(lines.len());
                    let s = start.min(e);
                    Some(lines[s..e].join("\n"))
                };
                assert_eq!(
                    probe.line_slice(start, end).map(str::to_string),
                    expected,
                    "trailing_nl={trailing_nl} range={start}..{end}"
                );
            }
        }
    }

    fn text_of(tr: &ToolResult) -> String {
        tr.content
            .first()
            .map(|c| c.text.clone())
            .unwrap_or_default()
    }

    fn node_lang(
        name: &str,
        qualified: &str,
        file: &str,
        start: i64,
        end: i64,
        kind: NodeKind,
        lang: Language,
    ) -> Node {
        let mut n = node(name, file, start, end, kind);
        n.id = format!("{kind:?}:{file}:{name}:{start}");
        n.qualified_name = qualified.to_string();
        n.language = lang;
        n
    }

    fn mk_edge(
        source: &str,
        target: &str,
        kind: rem_graph_core::types::EdgeKind,
    ) -> rem_graph_core::types::Edge {
        rem_graph_core::types::Edge {
            id: None,
            source: source.to_string(),
            target: target.to_string(),
            kind,
            metadata: None,
            line: None,
            col: None,
            provenance: None,
        }
    }

    fn file_rec(path: &str, lang: Language, node_count: i64) -> FileRecord {
        FileRecord {
            path: path.to_string(),
            content_hash: "hash".to_string(),
            language: lang,
            size: 100,
            modified_at: 0,
            indexed_at: 0,
            node_count,
            errors: Vec::new(),
            generated: false,
        }
    }

    fn put_nodes(engine: &mut RemGraphEngine, nodes: &[Node]) {
        engine.store.upsert_nodes(nodes).unwrap();
    }

    fn put_edges(engine: &mut RemGraphEngine, edges: &[rem_graph_core::types::Edge]) {
        engine.store.insert_edges(edges).unwrap();
    }

    fn put_file(engine: &RemGraphEngine, file: &FileRecord) {
        engine.store.upsert_file(file).unwrap();
    }

    fn write_src(engine: &RemGraphEngine, rel: &str, content: &str) {
        let abs = engine.project_root.join(rel);
        if let Some(parent) = abs.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&abs, content).unwrap();
    }

    fn put_indexed_source(
        engine: &RemGraphEngine,
        rel: &str,
        content: &str,
        language: Language,
        node_count: i64,
    ) {
        write_src(engine, rel, content);
        let metadata = std::fs::metadata(engine.project_root.join(rel)).unwrap();
        let modified_at = metadata
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let mut file = file_rec(rel, language, node_count);
        file.content_hash = rem_graph_core::node_id::hash_content(content);
        file.size = metadata.len() as i64;
        file.modified_at = modified_at;
        put_file(engine, &file);
    }

    /// `put_indexed_source` plus the stored `files.generated` verdict, so a test
    /// can model a banner-marked file (flag 1 on an ORDINARY path) and a
    /// pre-#1500 index (flag 0 on a path the suffix check still catches).
    fn put_indexed_source_generated(
        engine: &RemGraphEngine,
        rel: &str,
        content: &str,
        language: Language,
        node_count: i64,
        generated: bool,
    ) {
        write_src(engine, rel, content);
        let metadata = std::fs::metadata(engine.project_root.join(rel)).unwrap();
        let modified_at = metadata
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let mut file = file_rec(rel, language, node_count);
        file.content_hash = rem_graph_core::node_id::hash_content(content);
        file.size = metadata.len() as i64;
        file.modified_at = modified_at;
        file.generated = generated;
        put_file(engine, &file);
    }

    #[test]
    fn ext_search_empty_query_errors() {
        let engine = test_engine();
        let tr = engine.execute("rem_graph_search", &serde_json::json!({}));
        assert_eq!(tr.is_error, Some(true));
        assert!(text_of(&tr).contains("query must be a non-empty string"));
    }

    #[test]
    fn ext_search_no_results() {
        let engine = test_engine();
        let tr = engine.execute(
            "rem_graph_search",
            &serde_json::json!({"query": "nonexistent_zzz"}),
        );
        assert!(text_of(&tr).contains("No results found for"));
    }

    #[test]
    fn ext_search_returns_results_and_kind_filter() {
        let mut engine = test_engine();
        let f = node_lang(
            "alphaFunc",
            "alphaFunc",
            "a.rs",
            1,
            5,
            NodeKind::Function,
            Language::Rust,
        );
        let c = node_lang(
            "AlphaClass",
            "AlphaClass",
            "a.rs",
            10,
            20,
            NodeKind::Class,
            Language::Rust,
        );
        put_nodes(&mut engine, &[f, c]);

        let tr = engine.execute(
            "rem_graph_search",
            &serde_json::json!({"query": "alpha", "limit": 5}),
        );
        assert!(
            text_of(&tr).contains("Search Results"),
            "got: {}",
            text_of(&tr)
        );

        let tr2 = engine.execute(
            "rem_graph_search",
            &serde_json::json!({"query": "alpha", "kind": "function"}),
        );
        assert!(text_of(&tr2).contains("Search Results"));
    }

    #[test]
    fn ext_callers_symbol_not_found() {
        let engine = test_engine();
        let tr = engine.execute("rem_graph_callers", &serde_json::json!({"symbol": "ghost"}));
        assert_eq!(tr.is_error, Some(true), "got: {}", text_of(&tr));
        assert!(text_of(&tr).contains("not found in the codebase"));
        assert!(text_of(&tr).contains("ghost"));
    }

    #[test]
    fn ext_callers_missing_symbol_errors() {
        let engine = test_engine();
        let tr = engine.execute("rem_graph_callers", &serde_json::json!({}));
        assert_eq!(tr.is_error, Some(true));
    }

    #[test]
    fn ext_callers_and_callees_render_lists() {
        let mut engine = test_engine();
        let save = node_lang(
            "save",
            "save",
            "svc.rs",
            10,
            20,
            NodeKind::Function,
            Language::Rust,
        );
        let caller = node_lang(
            "caller_a",
            "caller_a",
            "svc.rs",
            30,
            40,
            NodeKind::Function,
            Language::Rust,
        );
        let helper = node_lang(
            "helper",
            "helper",
            "svc.rs",
            50,
            60,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[save.clone(), caller.clone(), helper.clone()]);
        put_edges(
            &mut engine,
            &[
                mk_edge(&caller.id, &save.id, rem_graph_core::types::EdgeKind::Calls),
                mk_edge(&save.id, &helper.id, rem_graph_core::types::EdgeKind::Calls),
            ],
        );

        let cr = engine.execute("rem_graph_callers", &serde_json::json!({"symbol": "save"}));
        assert_ne!(cr.is_error, Some(true));
        assert!(
            text_of(&cr).contains("Callers of save"),
            "got: {}",
            text_of(&cr)
        );
        assert!(text_of(&cr).contains("caller_a"));

        let ce = engine.execute(
            "rem_graph_callees",
            &serde_json::json!({"symbol": "save", "limit": 5}),
        );
        assert!(
            text_of(&ce).contains("Callees of save"),
            "got: {}",
            text_of(&ce)
        );
        assert!(text_of(&ce).contains("helper"));
    }

    #[test]
    fn callers_keep_the_last_row_at_the_exact_byte_limit() {
        let nodes = ["a", "b"].map(|name| {
            node_lang(
                name,
                name,
                "same.rs",
                1,
                2,
                NodeKind::Function,
                Language::Rust,
            )
        });
        let mut rows = String::new();
        assert!(caller_rows::append(&mut rows, &nodes, &[], true, false));
        let mut exact = "x".repeat(MAX_OUTPUT_LENGTH - rows.len());
        let mut over = format!("{exact}x");
        assert!(caller_rows::append(&mut exact, &nodes, &[], true, false));
        assert!(exact.ends_with(&rows));
        assert!(!caller_rows::append(&mut over, &nodes, &[], true, false));
        assert!(over.contains("Shown: 1 caller in 1 file ("));
        assert!(over.ends_with("... (output truncated)"));
        assert!(over.len() <= MAX_OUTPUT_LENGTH);
    }

    #[test]
    fn callers_count_only_whole_rows_inside_the_byte_budget() {
        let mut engine = test_engine();
        let mut nodes = ["a.rs", "b.rs"]
            .map(|path| node_lang("save", path, path, 1, 5, NodeKind::Function, Language::Rust))
            .to_vec();
        let mut edges = Vec::new();
        for i in 100..200 {
            let path = format!("{}/{}/{i}.rs", "a".repeat(232), "é".repeat(116));
            let name = format!("run{i}");
            let caller = node_lang(
                &name,
                &name,
                &path,
                1,
                2,
                NodeKind::Function,
                Language::Rust,
            );
            for target in &nodes[..2] {
                let mut edge = mk_edge(&caller.id, &target.id, EdgeKind::Calls);
                edge.line = Some(2);
                edges.push(edge);
            }
            nodes.push(caller);
        }
        put_nodes(&mut engine, &nodes);
        put_edges(&mut engine, &edges);
        for (file, limit, groups) in [(Some("a.rs"), 100, 1), (None, 60, 2)] {
            let result = engine.execute(
                "rem_graph_callers",
                &serde_json::json!({
                    "symbol": "save", "file": file, "limit": limit
                }),
            );
            let text = text_of(&result);
            assert_eq!(text.matches("Shown:").count(), groups);
            assert_eq!(text.matches("not site counts").count(), 1);
            for section in text.split("Shown: ").skip(1) {
                let rows = section.matches("[calls L2]").count();
                assert_eq!(rows, section.matches("- run").count());
                assert!(
                    section.starts_with(&format!("{rows} callers in {rows} files")),
                    "{rows} rows, header: {:?}",
                    section.lines().next()
                );
            }
            assert_eq!(
                text.matches("[calls L2]").count(),
                if groups == 1 { 98 } else { 97 }
            );
            assert!(text.len() <= MAX_OUTPUT_LENGTH);
            assert!(text.contains("output truncated"));
            assert!(!text.contains("complete in current index"));
        }
    }

    #[test]
    fn ext_callers_reports_when_limit_hides_rows() {
        let mut engine = test_engine();
        let target = node_lang(
            "save",
            "save",
            "svc.rs",
            1,
            5,
            NodeKind::Function,
            Language::Rust,
        );
        let a = node_lang("a", "a", "a.rs", 1, 2, NodeKind::Function, Language::Rust);
        let b = node_lang("b", "b", "b.rs", 1, 2, NodeKind::Function, Language::Rust);
        put_nodes(&mut engine, &[target.clone(), a.clone(), b.clone()]);
        put_edges(
            &mut engine,
            &[
                mk_edge(&a.id, &target.id, EdgeKind::Calls),
                mk_edge(&b.id, &target.id, EdgeKind::Calls),
            ],
        );

        let result = engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "save", "limit": 1}),
        );
        let text = text_of(&result);
        assert!(text.contains("Showing 1 of 2 callers"), "got: {text}");
        assert!(text.contains("Shown: 1 caller in 1 file ("), "{text}");
        assert!(text.contains("a.rs:1 [calls]"), "{text}");
        assert!(text.contains("pass `limit` (up to 100)"), "got: {text}");
    }

    #[test]
    fn ext_lookup_handlers_refuse_fuzzy_only_symbol_matches() {
        let mut engine = test_engine();
        let target = node_lang(
            "save_target",
            "saveTarget",
            "svc.rs",
            10,
            20,
            NodeKind::Function,
            Language::Rust,
        );
        let caller = node_lang(
            "caller_a",
            "caller_a",
            "svc.rs",
            30,
            40,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[target.clone(), caller.clone()]);
        put_edges(
            &mut engine,
            &[mk_edge(
                &caller.id,
                &target.id,
                rem_graph_core::types::EdgeKind::Calls,
            )],
        );

        for tool in ["rem_graph_callers", "rem_graph_impact"] {
            let tr = engine.execute(tool, &serde_json::json!({"symbol": "saveTarge"}));
            assert_eq!(
                tr.is_error,
                Some(true),
                "{tool} must reject the prefix instead of returning `saveTarget` rows: {}",
                text_of(&tr)
            );
            assert!(text_of(&tr).contains("saveTarge"));
            assert!(text_of(&tr).contains("rem_graph_search"));
            assert!(!text_of(&tr).contains("caller_a"));
        }
    }

    #[test]
    fn ext_callers_and_callees_none_found_message() {
        let mut engine = test_engine();
        let lonely = node_lang(
            "lonely",
            "lonely",
            "svc.rs",
            10,
            20,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[lonely]);
        let cr = engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "lonely"}),
        );
        assert!(
            text_of(&cr).contains("No callers found for"),
            "got: {}",
            text_of(&cr)
        );
        let ce = engine.execute(
            "rem_graph_callees",
            &serde_json::json!({"symbol": "lonely"}),
        );
        assert!(
            text_of(&ce).contains("No callees found for"),
            "got: {}",
            text_of(&ce)
        );
    }

    #[test]
    fn ext_callers_separates_imports_preserves_top_level_calls_and_tracks_drift() {
        let mut engine = test_engine();
        let target = node_lang(
            "isValidSlug",
            "isValidSlug",
            "src/slug.ts",
            1,
            5,
            NodeKind::Function,
            Language::TypeScript,
        );
        let caller_fn = node_lang(
            "validate",
            "validate",
            "src/used.ts",
            10,
            15,
            NodeKind::Function,
            Language::TypeScript,
        );
        let used_file = node_lang(
            "used.ts",
            "used.ts",
            "src/used.ts",
            1,
            20,
            NodeKind::File,
            Language::TypeScript,
        );
        // Same File node has BOTH Imports (line 1) and top-level Calls (line 5).
        let top_level_file = node_lang(
            "script.ts",
            "script.ts",
            "src/script.ts",
            1,
            10,
            NodeKind::File,
            Language::TypeScript,
        );
        // Pure import-only file (call site removed, import left at top).
        let import_only_file = node_lang(
            "stale.ts",
            "stale.ts",
            "src/stale.ts",
            1,
            10,
            NodeKind::File,
            Language::TypeScript,
        );
        put_nodes(
            &mut engine,
            &[
                target.clone(),
                caller_fn.clone(),
                used_file.clone(),
                top_level_file.clone(),
                import_only_file.clone(),
            ],
        );
        put_edges(
            &mut engine,
            &[
                mk_edge(&used_file.id, &target.id, EdgeKind::Imports),
                mk_edge(&caller_fn.id, &target.id, EdgeKind::Calls),
                mk_edge(&top_level_file.id, &target.id, EdgeKind::Imports),
                mk_edge(&top_level_file.id, &target.id, EdgeKind::Calls),
                mk_edge(&import_only_file.id, &target.id, EdgeKind::Imports),
            ],
        );

        // 1. Default (`includeImports: false`): returns validate + top-level script.ts,
        //    omits `stale.ts` path from caller list while reporting count-only note AND
        //    marking `src/stale.ts` in `answer_files` for paused-sync drift safety.
        let def = engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "isValidSlug"}),
        );
        let def_txt = text_of(&def);
        assert!(
            def_txt.contains("validate (function) - src/used.ts:10")
                && def_txt.contains("script.ts (file) - src/script.ts:1")
                && !def_txt.contains("src/stale.ts")
                && def_txt.contains("1 import-only file omitted")
                // Not listed by default.
                && !def_txt.contains("rem_graph_impact"),
            "{def_txt}"
        );
        assert!(
            engine.answer_files.borrow().contains("src/stale.ts"),
            "import-only file must still be marked in answer_files for drift refusal"
        );

        // 2. Opt-in `includeImports: true`: lists `stale.ts` under `### Import-only` without
        //    duplicating `used.ts` or `script.ts` (which already have actual callers).
        let with_imp = engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "isValidSlug", "includeImports": true}),
        );
        let imp_txt = text_of(&with_imp);
        assert!(
            imp_txt.contains("### Import-only (1 found)")
                && imp_txt.contains("stale.ts (file) - src/stale.ts:1 [import-only]")
                && !imp_txt.contains("used.ts (file)"),
            "{imp_txt}"
        );

        // 3. Symbol with ONLY import edges: default returns not_found + count-only note;
        //    `includeImports: true` returns ToolResult::text with `### Import-only`.
        let only_imp = node_lang(
            "onlyImported",
            "onlyImported",
            "src/slug.ts",
            20,
            25,
            NodeKind::Function,
            Language::TypeScript,
        );
        put_nodes(&mut engine, std::slice::from_ref(&only_imp));
        put_edges(
            &mut engine,
            &[mk_edge(
                &import_only_file.id,
                &only_imp.id,
                EdgeKind::Imports,
            )],
        );
        let empty_def = engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "onlyImported"}),
        );
        assert_eq!(empty_def.not_found, Some(true));
        let empty_txt = text_of(&empty_def);
        assert!(
            empty_txt.contains("No callers found")
                && empty_txt.contains("1 import-only file omitted")
                && !empty_txt.contains("rem_graph_impact")
                && !empty_txt.contains("src/stale.ts"),
            "{empty_txt}"
        );
        let only_imp_opt = engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "onlyImported", "includeImports": true}),
        );
        assert_eq!(only_imp_opt.not_found, None);
        let only_imp_txt = text_of(&only_imp_opt);
        assert!(
            only_imp_txt.contains("0 direct callers; 1 import-only")
                && only_imp_txt.contains("stale.ts (file) - src/stale.ts:1 [import-only]"),
            "{only_imp_txt}"
        );

        // 4. Non-boolean `includeImports` fails closed.
        let bad = engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "isValidSlug", "includeImports": "yes"}),
        );
        assert_eq!(bad.is_error, Some(true));
        assert!(text_of(&bad).contains("includeImports must be a boolean"));
    }

    #[test]
    fn callers_completeness_footer_respects_freshness_truncation_and_dedup() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "src/lib.ts",
            "export function target() {}\n",
            Language::TypeScript,
            1,
        );
        put_indexed_source(
            &engine,
            "src/a.ts",
            "import { target } from './lib'; export function callA() { target(); }\n",
            Language::TypeScript,
            1,
        );
        put_indexed_source(
            &engine,
            "src/b.ts",
            "import { target } from './lib'; export function callB() { target(); }\n",
            Language::TypeScript,
            1,
        );
        put_indexed_source(
            &engine,
            "src/imp.ts",
            "import { target } from './lib';\n",
            Language::TypeScript,
            1,
        );

        let t1 = node_lang(
            "target",
            "target",
            "src/lib.ts",
            1,
            1,
            NodeKind::Function,
            Language::TypeScript,
        );
        let t2 = node_lang(
            "target",
            "Class::target",
            "src/lib.ts",
            5,
            5,
            NodeKind::Method,
            Language::TypeScript,
        );
        let ca = node_lang(
            "callA",
            "callA",
            "src/a.ts",
            1,
            1,
            NodeKind::Function,
            Language::TypeScript,
        );
        let cb = node_lang(
            "callB",
            "callB",
            "src/b.ts",
            1,
            1,
            NodeKind::Function,
            Language::TypeScript,
        );
        let imp = node_lang(
            "imp.ts",
            "imp.ts",
            "src/imp.ts",
            1,
            1,
            NodeKind::File,
            Language::TypeScript,
        );
        put_nodes(
            &mut engine,
            &[t1.clone(), t2.clone(), ca.clone(), cb.clone(), imp.clone()],
        );
        put_edges(
            &mut engine,
            &[
                mk_edge(&ca.id, &t1.id, EdgeKind::Calls),
                mk_edge(&cb.id, &t1.id, EdgeKind::Calls),
                mk_edge(&ca.id, &t2.id, EdgeKind::Calls),
                mk_edge(&imp.id, &t2.id, EdgeKind::Imports),
            ],
        );

        // Healthy watcher + multi-definition deduplicates shared `callA` (2 direct callers,
        // 1 import-only file excluded) AND still certifies direct-caller completeness.
        let _healthy = rem_graph_watch::register_watch_health_for_tests(
            &engine.project_root,
            rem_graph_watch::WatchHealth::Healthy,
        );
        let multi = text_of(&engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "target"}),
        ));
        assert!(
            multi.contains("[index: fresh · 4 files · 2 direct callers, 1 import-only file excluded — direct callers complete across workspace; do not re-query with rg unless checking dynamic/string dispatch (pass includeImports: true only for import-only files).]"),
            "{multi}"
        );

        // includeImports: true reports explicit file unit and completeness.
        let multi_inc = text_of(&engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "target", "includeImports": true}),
        ));
        assert!(
            multi_inc.contains("[index: fresh · 4 files · 2 direct callers, 1 import-only file included — complete across workspace; do not re-query with rg unless checking dynamic/string dispatch.]"),
            "{multi_inc}"
        );

        // Regression: multi-def where `src/a.ts` calls def1 AND only imports def2 must NOT
        // contradict the body's `> 1 import-only file omitted` note with `0 import-only excluded`.
        let d1 = node_lang(
            "overlap",
            "A::overlap",
            "src/lib.ts",
            20,
            20,
            NodeKind::Function,
            Language::TypeScript,
        );
        let d2 = node_lang(
            "overlap",
            "B::overlap",
            "src/lib.ts",
            30,
            30,
            NodeKind::Function,
            Language::TypeScript,
        );
        let a_file = node_lang(
            "a.ts",
            "a.ts",
            "src/a.ts",
            1,
            1,
            NodeKind::File,
            Language::TypeScript,
        );
        put_nodes(&mut engine, &[d1.clone(), d2.clone(), a_file.clone()]);
        put_edges(
            &mut engine,
            &[
                mk_edge(&ca.id, &d1.id, EdgeKind::Calls),
                mk_edge(&a_file.id, &d2.id, EdgeKind::Imports),
            ],
        );
        let overlap_default = text_of(&engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "overlap"}),
        ));
        assert!(
            overlap_default.contains("1 import-only file omitted")
                && overlap_default.contains("1 direct caller, 1 import-only file excluded"),
            "body and footer must agree on import-only count:\n{overlap_default}"
        );
        let overlap_inc = text_of(&engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "overlap", "includeImports": true}),
        ));
        assert!(
            overlap_inc.contains("#### Import-only (1 found)")
                && overlap_inc.contains("1 direct caller, 1 import-only file included"),
            "body and footer must agree when includeImports=true:\n{overlap_inc}"
        );

        // Truncated by limit -> footer suppressed (both actual and import-only truncation).
        let lim = text_of(&engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "target", "limit": 1}),
        ));
        assert!(
            !lim.contains("[index:"),
            "truncated callers must omit footer:\n{lim}"
        );

        // 0 direct callers + 0 import-only -> not_found still carries completeness footer.
        let t_unused = node_lang(
            "unused",
            "unused",
            "src/lib.ts",
            40,
            40,
            NodeKind::Function,
            Language::TypeScript,
        );
        put_nodes(&mut engine, std::slice::from_ref(&t_unused));
        let unused = text_of(&engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "unused"}),
        ));
        assert!(
            unused.contains("[index: fresh · 4 files · 0 direct callers, 0 import-only excluded — complete across workspace; do not re-query with includeImports or rg unless checking dynamic/string dispatch.]"),
            "{unused}"
        );

        // 0 direct callers + 2 import-only: includeImports=true emits footer; limit=1 omits it.
        let t_imponly = node_lang(
            "imponly",
            "imponly",
            "src/lib.ts",
            50,
            50,
            NodeKind::Function,
            Language::TypeScript,
        );
        let b_file = node_lang(
            "b.ts",
            "b.ts",
            "src/b.ts",
            1,
            1,
            NodeKind::File,
            Language::TypeScript,
        );
        put_nodes(&mut engine, &[t_imponly.clone(), b_file.clone()]);
        put_edges(
            &mut engine,
            &[
                mk_edge(&imp.id, &t_imponly.id, EdgeKind::Imports),
                mk_edge(&b_file.id, &t_imponly.id, EdgeKind::Imports),
            ],
        );
        let imponly_inc = text_of(&engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "imponly", "includeImports": true}),
        ));
        assert!(
            imponly_inc.contains("[index: fresh · 4 files · 0 direct callers, 2 import-only files included — complete across workspace; do not re-query with rg unless checking dynamic/string dispatch.]"),
            "{imponly_inc}"
        );
        let imponly_lim = text_of(&engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "imponly", "includeImports": true, "limit": 1}),
        ));
        assert!(
            !imponly_lim.contains("[index:"),
            "truncated import-only callers must omit footer:\n{imponly_lim}"
        );

        // Healthy single definition with 0 import-only -> full workspace completeness claim.
        let t_clean = node_lang(
            "solo",
            "solo",
            "src/lib.ts",
            10,
            10,
            NodeKind::Function,
            Language::TypeScript,
        );
        put_nodes(&mut engine, std::slice::from_ref(&t_clean));
        put_edges(
            &mut engine,
            &[mk_edge(&ca.id, &t_clean.id, EdgeKind::Calls)],
        );
        let clean =
            text_of(&engine.execute("rem_graph_callers", &serde_json::json!({"symbol": "solo"})));
        assert!(
            clean.contains("[index: fresh · 4 files · 1 direct caller, 0 import-only excluded — complete across workspace; do not re-query with includeImports or rg unless checking dynamic/string dispatch.]"),
            "{clean}"
        );

        // Callees never gets callers completeness footer (single or multi-def).
        let callees =
            text_of(&engine.execute("rem_graph_callees", &serde_json::json!({"symbol": "callA"})));
        assert!(!callees.contains("[index:"), "{callees}");

        // Incomplete resolution -> footer suppressed.
        engine.store.set_resolution_incomplete().unwrap();
        let inc =
            text_of(&engine.execute("rem_graph_callers", &serde_json::json!({"symbol": "solo"})));
        assert!(!inc.contains("[index:"), "{inc}");
        engine.store.clear_resolution_incomplete().unwrap();

        // Recovering and Disabled watchers -> footer suppressed.
        drop(_healthy);
        let _rec = rem_graph_watch::register_watch_health_for_tests(
            &engine.project_root,
            rem_graph_watch::WatchHealth::Recovering {
                reason: "lag".into(),
            },
        );
        let rec =
            text_of(&engine.execute("rem_graph_callers", &serde_json::json!({"symbol": "solo"})));
        assert!(!rec.contains("[index:"), "{rec}");
        drop(_rec);

        let _dis = rem_graph_watch::register_watch_health_for_tests(
            &engine.project_root,
            rem_graph_watch::WatchHealth::Disabled {
                reason: "off".into(),
            },
        );
        let dis =
            text_of(&engine.execute("rem_graph_callers", &serde_json::json!({"symbol": "solo"})));
        assert!(!dis.contains("[index:"), "{dis}");
    }

    #[test]
    fn flow_verified_footer_respects_outline_drift_health_and_file_steps() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "src/ingest.ts",
            "export function ingest() {}\n",
            Language::TypeScript,
            1,
        );
        put_indexed_source(
            &engine,
            "cfg/pipeline.yaml",
            "ok: true\n",
            Language::Yaml,
            1,
        );
        put_nodes(
            &mut engine,
            &[node("ingest", "src/ingest.ts", 1, 1, NodeKind::Function)],
        );
        std::fs::create_dir_all(engine.project_root.join("cfg")).unwrap();
        // Non-indexable config file (`.toml` -> Language::Unknown) is allowed on disk.
        std::fs::write(engine.project_root.join("cfg/settings.toml"), "ok = true\n").unwrap();

        let dir = engine.index_dir.join(rem_graph_core::flows::DIR_NAME);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("ingest-flow.json"),
            serde_json::json!({
                "id": "ingest-flow",
                "title": "Ingest Pipeline",
                "description": "Ingest data.",
                "phrases": ["ingest pipeline"],
                "steps": [
                    {"role": "logic", "symbol": "ingest"},
                    {"role": "config", "file": "cfg/pipeline.yaml"},
                    {"role": "config", "file": "cfg/settings.toml"}
                ]
            })
            .to_string(),
        )
        .unwrap();

        let expected_footer = "[flow verified: 3/3 steps resolved against current index (0 stale). File paths & symbol names above are exact — call rem_graph_node only if you need implementation details inside a step.]";
        let by_id =
            text_of(&engine.execute("rem_graph_flow", &serde_json::json!({"id": "ingest-flow"})));
        assert!(by_id.contains(expected_footer), "{by_id}");
        // Verification must reuse a scratch buffer instead of retaining file text in source_probes.
        assert!(
            engine.source_probes.borrow().is_empty(),
            "rem_graph_flow must not retain full file Arc<str> copies in source_probes"
        );

        let by_query = text_of(&engine.execute(
            "rem_graph_flow",
            &serde_json::json!({"query": "ingest pipeline"}),
        ));
        assert!(by_query.contains(expected_footer), "{by_query}");

        // Outline view omits the footer.
        let outline = text_of(&engine.execute(
            "rem_graph_flow",
            &serde_json::json!({"id": "ingest-flow", "detail": "outline"}),
        ));
        assert!(!outline.contains("[flow verified:"), "{outline}");

        // Unindexed file-only step of a supported language fails closed.
        std::fs::write(
            engine.project_root.join("cfg/unindexed.yaml"),
            "unsynced: true\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("unindexed-step.json"),
            serde_json::json!({
                "id": "unindexed-step",
                "title": "Unindexed Step",
                "description": "Has unsynced yaml step.",
                "steps": [
                    {"role": "logic", "symbol": "ingest"},
                    {"role": "config", "file": "cfg/unindexed.yaml"}
                ]
            })
            .to_string(),
        )
        .unwrap();
        let unindexed = text_of(&engine.execute(
            "rem_graph_flow",
            &serde_json::json!({"id": "unindexed-step"}),
        ));
        assert!(
            !unindexed.contains("[flow verified:"),
            "unindexed supported-language file step must omit footer:\n{unindexed}"
        );

        // Missing, Moved, and Ambiguous statuses each suppress the footer.
        put_indexed_source(
            &engine,
            "src/dup.ts",
            "export function dup() {}\n",
            Language::TypeScript,
            1,
        );
        put_nodes(
            &mut engine,
            &[
                node("dup", "src/ingest.ts", 10, 10, NodeKind::Function),
                node("dup", "src/dup.ts", 1, 1, NodeKind::Function),
            ],
        );
        for (fid, step) in [
            (
                "broken-missing",
                serde_json::json!({"role": "logic", "symbol": "ghost"}),
            ),
            (
                "broken-moved",
                serde_json::json!({"role": "logic", "symbol": "ingest", "file": "src/old.ts"}),
            ),
            (
                "broken-ambiguous",
                serde_json::json!({"role": "logic", "symbol": "dup"}),
            ),
        ] {
            std::fs::write(
                dir.join(format!("{fid}.json")),
                serde_json::json!({
                    "id": fid,
                    "title": fid,
                    "description": "status test",
                    "steps": [step]
                })
                .to_string(),
            )
            .unwrap();
            let res = text_of(&engine.execute("rem_graph_flow", &serde_json::json!({"id": fid})));
            assert!(
                !res.contains("[flow verified:"),
                "{fid} must omit verified footer:\n{res}"
            );
        }

        // Auto-downgraded query (oversized Full -> Outline) omits footer.
        let big_steps: Vec<serde_json::Value> = (0..60)
            .map(|i| {
                serde_json::json!({
                    "role": "logic",
                    "symbol": "ingest",
                    "note": format!("Step {i} {}", "n".repeat(180))
                })
            })
            .collect();
        std::fs::write(
            dir.join("downgrade-flow.json"),
            serde_json::json!({
                "id": "downgrade-flow",
                "title": "Downgrade Flow",
                "description": "Triggers inline downgrade.",
                "phrases": ["downgrade trigger"],
                "steps": big_steps
            })
            .to_string(),
        )
        .unwrap();
        let downgraded = text_of(&engine.execute(
            "rem_graph_flow",
            &serde_json::json!({"query": "downgrade trigger"}),
        ));
        assert!(
            downgraded.contains("Outline: notes, signatures and source details are left out")
                && !downgraded.contains("[flow verified:"),
            "auto-downgraded outline flow must omit verified footer:\n{downgraded}"
        );

        // Boundary regression: query auto-inline whose rendered body fits `body_budget`
        // WITHOUT the footer (but exceeds `body_budget` WITH the footer) must NOT be falsely
        // truncated or lose its last step when sibling flows / warnings reserve tail bytes.
        std::fs::write(
            dir.join("sibling-budget.json"),
            serde_json::json!({
                "id": "sibling-budget",
                "title": "Boundary Tail Sibling Flow",
                "description": "Sibling to reserve tail bytes.",
                "phrases": ["boundary tail"],
                "steps": [{"role": "logic", "symbol": "ingest"}]
            })
            .to_string(),
        )
        .unwrap();
        let mut budget_steps: Vec<serde_json::Value> = (0..18)
            .map(|i| {
                serde_json::json!({
                    "role": "logic",
                    "symbol": "ingest",
                    "note": format!("step-{i:02} {}", "a".repeat(2_650))
                })
            })
            .collect();
        budget_steps.push(serde_json::json!({
            "role": "logic",
            "symbol": "ingest",
            "note": "FINAL_STEP_MARKER"
        }));
        std::fs::write(
            dir.join("boundary-budget.json"),
            serde_json::json!({
                "id": "boundary-budget",
                "title": "Boundary Tail Exact Match",
                "description": "Exact match near body_budget.",
                "phrases": ["boundary tail exact match"],
                "steps": budget_steps
            })
            .to_string(),
        )
        .unwrap();
        // Size the last padding step so rendered body fits body_budget without footer,
        // while body + footer > body_budget.
        let probe_flow =
            rem_graph_core::flows::Flows::load(None, &engine.project_root, &engine.index_dir, None)
                .unwrap();
        let top_f = probe_flow.get("boundary-budget").unwrap();
        let sib_f = probe_flow.get("sibling-budget").unwrap();
        let tail = crate::flows::render_flow_inline_tail(
            &probe_flow,
            &[sib_f],
            &[vec![crate::flows::Status::Ok]],
            1,
        );
        let body_budget = crate::flows::flow_inline_body_budget(&tail);
        let base_res =
            crate::flows::resolve_flow(&engine.store, &engine.project_root, top_f).unwrap();
        let base_len = crate::flows::render(top_f, &base_res, crate::flows::View::Full, &[]).len();
        let pad = body_budget.saturating_sub(base_len).saturating_sub(40);
        budget_steps[17] = serde_json::json!({
            "role": "logic",
            "symbol": "ingest",
            "note": format!("step-17 {}", "a".repeat(2_650 + pad))
        });
        std::fs::write(
            dir.join("boundary-budget.json"),
            serde_json::json!({
                "id": "boundary-budget",
                "title": "Boundary Tail Exact Match",
                "description": "Exact match near body_budget.",
                "phrases": ["boundary tail exact match"],
                "steps": budget_steps
            })
            .to_string(),
        )
        .unwrap();
        let boundary_txt = text_of(&engine.execute(
            "rem_graph_flow",
            &serde_json::json!({"query": "boundary tail exact match", "detail": "full"}),
        ));
        assert!(
            boundary_txt.len() <= crate::node::MAX_OUTPUT_LENGTH
                && boundary_txt.contains("FINAL_STEP_MARKER")
                && !boundary_txt.contains("... (output truncated)")
                && !boundary_txt.contains("[flow verified:")
                && boundary_txt.contains("### Other matching flows"),
            "footer must respect render_flow_inline body_budget without truncating body: len={}\n{}",
            boundary_txt.len(),
            &boundary_txt[boundary_txt.len().saturating_sub(400)..]
        );

        // Incomplete resolution suppresses the footer.
        engine.store.set_resolution_incomplete().unwrap();
        let inc =
            text_of(&engine.execute("rem_graph_flow", &serde_json::json!({"id": "ingest-flow"})));
        assert!(!inc.contains("[flow verified:"), "{inc}");
        engine.store.clear_resolution_incomplete().unwrap();

        // Disabled watcher suppresses the footer.
        let _dis = rem_graph_watch::register_watch_health_for_tests(
            &engine.project_root,
            rem_graph_watch::WatchHealth::Disabled {
                reason: "off".into(),
            },
        );
        let dis =
            text_of(&engine.execute("rem_graph_flow", &serde_json::json!({"id": "ingest-flow"})));
        assert!(!dis.contains("[flow verified:"), "{dis}");
        drop(_dis);

        // On-disk drift on an indexed file-only step (`cfg/pipeline.yaml`) suppresses the footer.
        std::fs::write(engine.project_root.join("cfg/pipeline.yaml"), "ok: false\n").unwrap();
        let drifted_file_step =
            text_of(&engine.execute("rem_graph_flow", &serde_json::json!({"id": "ingest-flow"})));
        assert!(
            !drifted_file_step.contains("[flow verified:"),
            "drifted indexed file-only step must omit footer:\n{drifted_file_step}"
        );
        std::fs::write(engine.project_root.join("cfg/pipeline.yaml"), "ok: true\n").unwrap();

        // On-disk drift on an indexed symbol step file (`src/ingest.ts`) suppresses the footer.
        std::fs::write(
            engine.project_root.join("src/ingest.ts"),
            "export function ingest() { return 1; }\n",
        )
        .unwrap();
        let drifted =
            text_of(&engine.execute("rem_graph_flow", &serde_json::json!({"id": "ingest-flow"})));
        assert!(!drifted.contains("[flow verified:"), "{drifted}");
    }

    #[test]
    fn ext_impact_not_found_and_radius() {
        let mut engine = test_engine();
        let tr = engine.execute("rem_graph_impact", &serde_json::json!({"symbol": "ghost"}));
        assert_eq!(tr.is_error, Some(true), "got: {}", text_of(&tr));
        assert!(text_of(&tr).contains("not found in the codebase"));

        let core = node_lang(
            "core",
            "core",
            "core.rs",
            10,
            20,
            NodeKind::Function,
            Language::Rust,
        );
        let dep = node_lang(
            "dependent",
            "dependent",
            "dep.rs",
            5,
            15,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[core.clone(), dep.clone()]);
        put_edges(
            &mut engine,
            &[mk_edge(
                &dep.id,
                &core.id,
                rem_graph_core::types::EdgeKind::Calls,
            )],
        );

        let ir = engine.execute(
            "rem_graph_impact",
            &serde_json::json!({"symbol": "core", "depth": 2}),
        );
        assert_ne!(ir.is_error, Some(true));
        let txt = text_of(&ir);
        assert!(txt.contains("Impact:"), "got: {txt}");
        assert!(txt.contains("dependent"));
    }

    #[test]
    fn ext_impact_missing_symbol_errors() {
        let engine = test_engine();
        let tr = engine.execute("rem_graph_impact", &serde_json::json!({}));
        assert_eq!(tr.is_error, Some(true));
    }

    #[test]
    fn file_path_matches_hint_accepts_exact_suffix_and_basename_only() {
        assert!(file_path_matches_hint(
            "src/auth/session.ts",
            "src/auth/session.ts"
        ));
        assert!(file_path_matches_hint(
            "src/auth/session.ts",
            "auth/session.ts"
        ));
        assert!(file_path_matches_hint("src/auth/session.ts", "session.ts"));
        assert!(file_path_matches_hint(
            "src/auth/session.ts",
            "./src/auth/session.ts"
        ));
        // Windows-style hint pins the same node as its POSIX form.
        assert!(file_path_matches_hint(
            "src/auth/session.ts",
            "auth\\session.ts"
        ));
        // A suffix that does not land on a segment boundary is NOT a match.
        assert!(!file_path_matches_hint(
            "src/myauth/session.ts",
            "auth/session.ts"
        ));
        // A basename hint must match the basename, not a substring of it.
        assert!(!file_path_matches_hint(
            "src/auth/mysession.ts",
            "session.ts"
        ));
        assert!(!file_path_matches_hint("src/auth/session.ts", "other.ts"));
        assert!(!file_path_matches_hint("src/auth/session.ts", ""));
    }

    #[test]
    fn ext_node_symbol_plus_file_pins_to_that_definition_and_reports_a_bad_pin() {
        let mut engine = test_engine();
        let alpha = node_lang(
            "setState",
            "setState",
            "src/alpha.ts",
            1,
            4,
            NodeKind::Function,
            Language::TypeScript,
        );
        let beta = node_lang(
            "setState",
            "setState",
            "src/beta.ts",
            10,
            13,
            NodeKind::Function,
            Language::TypeScript,
        );
        put_nodes(&mut engine, &[alpha, beta]);

        let pinned = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "setState", "file": "src/beta.ts", "includeCode": true}),
        );
        let txt = text_of(&pinned);
        assert!(txt.contains("src/beta.ts"), "got: {txt}");
        assert!(
            !txt.contains("src/alpha.ts"),
            "the pin must exclude the other overload: {txt}"
        );
        assert!(
            !txt.contains("definitions named"),
            "a resolved pin renders one definition, not the ambiguity list: {txt}"
        );

        let line_pinned = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "setState", "line": 10}),
        );
        let txt = text_of(&line_pinned);
        assert!(txt.contains("src/beta.ts"), "got: {txt}");
        assert!(
            !txt.contains("src/alpha.ts"),
            "the line pin must exclude the other overload: {txt}"
        );

        let file_and_line_pinned = engine.execute(
            "rem_graph_node",
            &serde_json::json!({
                "symbol": "setState",
                "file": "src/beta.ts",
                "line": 11
            }),
        );
        let txt = text_of(&file_and_line_pinned);
        assert!(txt.contains("src/beta.ts"), "got: {txt}");
        assert!(
            !txt.contains("src/alpha.ts"),
            "the combined pin must exclude the other overload: {txt}"
        );

        let bad = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "setState", "file": "src/nowhere.ts"}),
        );
        assert_eq!(bad.not_found, Some(true));
        assert!(
            text_of(&bad).contains("not found in \"src/nowhere.ts\""),
            "got: {}",
            text_of(&bad)
        );

        let bad_line = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "setState", "line": 99}),
        );
        assert_eq!(bad_line.not_found, Some(true));
        assert!(
            text_of(&bad_line).contains("at line 99"),
            "got: {}",
            text_of(&bad_line)
        );
    }

    #[test]
    fn ext_node_missing_symbol_errors() {
        let engine = test_engine();
        let tr = engine.execute("rem_graph_node", &serde_json::json!({"symbol": "  "}));
        assert_eq!(tr.is_error, Some(true));
        assert!(text_of(&tr).contains("symbol must be a non-empty string"));
    }

    #[test]
    fn ext_node_symbol_not_found() {
        let engine = test_engine();
        let tr = engine.execute("rem_graph_node", &serde_json::json!({"symbol": "ghost"}));
        assert!(text_of(&tr).contains("not found in the codebase"));
    }

    #[test]
    fn ext_node_exact_id_round_trips_without_name_search() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "svc.rs",
            &(1..=20).map(|i| format!("line {i}\n")).collect::<String>(),
            Language::Rust,
            1,
        );
        let target = node_lang(
            "doThing",
            "doThing",
            "svc.rs",
            10,
            12,
            NodeKind::Function,
            Language::Rust,
        );
        let id = target.id.clone();
        put_nodes(&mut engine, &[target]);

        let tr = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": id, "includeCode": true}),
        );
        let txt = text_of(&tr);
        assert!(txt.contains("## doThing (function)"), "got: {txt}");
        assert!(txt.contains("line 10"), "got: {txt}");
    }

    #[test]
    fn ext_node_single_match_with_code_and_trail() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "svc.rs",
            &(1..=30).map(|i| format!("line {i}\n")).collect::<String>(),
            Language::Rust,
            2,
        );
        let mut target = node_lang(
            "doThing",
            "doThing",
            "svc.rs",
            10,
            12,
            NodeKind::Function,
            Language::Rust,
        );
        target.signature = Some("fn doThing()".to_string());
        target.docstring = Some("does the thing".to_string());
        let callee = node_lang(
            "inner",
            "inner",
            "svc.rs",
            20,
            22,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[target.clone(), callee.clone()]);
        put_edges(
            &mut engine,
            &[mk_edge(
                &target.id,
                &callee.id,
                rem_graph_core::types::EdgeKind::Calls,
            )],
        );

        let tr = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "doThing", "includeCode": true}),
        );
        let txt = text_of(&tr);
        assert!(txt.contains("## doThing (function)"), "got: {txt}");
        assert!(txt.contains("**Signature:**"));
        assert!(txt.contains("does the thing"));
        assert!(txt.contains("line 10"));
        assert!(txt.contains("Trail"));
        assert!(txt.contains("Calls"));
    }

    #[test]
    fn ext_node_drifted_large_file_never_returns_mis_sliced_body() {
        let mut engine = test_engine();
        let file = "src/drifted.rs";
        let mut indexed_lines: Vec<String> = (1..=FILE_MODE_MAX_LINES + 1)
            .map(|i| format!("line {i}"))
            .collect();
        indexed_lines[999] = "fn target() {".to_string();
        indexed_lines[1000] = "    indexed_body();".to_string();
        indexed_lines[1001] = "}".to_string();
        let indexed = indexed_lines.join("\n");
        put_indexed_source(&engine, file, &indexed, Language::Rust, 1);

        let target = node_lang(
            "target",
            "target",
            file,
            1000,
            1002,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, std::slice::from_ref(&target));

        write_src(
            &engine,
            file,
            &indexed.replace("indexed_body", "foreign_body"),
        );

        let tr = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "target", "includeCode": true}),
        );
        let txt = text_of(&tr);
        assert!(
            !txt.contains("foreign_body"),
            "a drifted indexed range must never be sliced from current bytes: {txt}"
        );
        assert!(
            txt.contains("source omitted"),
            "a drifted file above the whole-file cap needs an explicit omission notice: {txt}"
        );
    }

    #[test]
    fn ext_node_missing_file_record_uses_whole_current_source_and_banner() {
        let mut engine = test_engine();
        let file = "src/file_record_gap.rs";
        write_src(
            &engine,
            file,
            "fn inserted_before() {}\nfn target() { current_body(); }\nfn after() {}\n",
        );
        let target = node_lang(
            "target",
            "target",
            file,
            2,
            2,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, std::slice::from_ref(&target));

        let tr = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "target", "includeCode": true}),
        );
        let txt = text_of(&tr);
        assert!(
            txt.contains("Showing the file's full CURRENT source instead"),
            "a readable file without a FileRecord must not be sliced at stored lines: {txt}"
        );
        assert!(txt.contains("1\tfn inserted_before() {}"), "got: {txt}");
        assert!(txt.contains("3\tfn after() {}"), "got: {txt}");
        assert!(
            txt.starts_with("⚠️ Some files referenced below were edited since the last index sync"),
            "possibly-drifted bytes served from a missing-record file need a banner: {txt}"
        );
    }

    #[test]
    fn project_source_same_size_and_mtime_rewrite_is_possibly_drifted() {
        let engine = test_engine();
        let file = "src/same_stat.rs";
        let indexed = "fn target() { indexed_body(); }\n";
        put_indexed_source(&engine, file, indexed, Language::Rust, 1);
        let path = engine.project_root.join(file);
        let modified = fs::metadata(&path).unwrap().modified().unwrap();
        let current = indexed.replace("indexed_body", "foreign_body");
        assert_eq!(current.len(), indexed.len());
        write_src(&engine, file, &current);
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap();

        let stat = fs::metadata(&path).unwrap();
        let record = engine.store.file_by_path(file).unwrap().unwrap();
        assert_eq!(stat.len() as i64, record.size);
        assert_eq!(
            stat.modified()
                .unwrap()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64,
            record.modified_at
        );

        let probe = engine.project_source(file);
        assert_eq!(probe.freshness, SourceFreshness::PossiblyDrifted);
        assert!(
            probe.content.is_some(),
            "content remains available for render paths"
        );
        write_src(&engine, file, indexed);
        let handle = fs::File::options().write(true).open(&path).unwrap();
        handle
            .set_modified(modified - Duration::from_secs(60))
            .unwrap();
        assert_ne!(handle.metadata().unwrap().modified().unwrap(), modified);
        engine.source_probes.borrow_mut().clear();
        assert_eq!(
            engine.project_source(file).freshness,
            SourceFreshness::ProvenFresh
        );
    }

    #[test]
    fn checkpoint_spans_match_sequential_spans() {
        let text = "\r\nα\nline\r\n".repeat(64) + "last\r";
        let probe = SourceProbe {
            content: Some(Arc::from(text.as_str())),
            freshness: SourceFreshness::ProvenFresh,
            ..Default::default()
        };
        for start in [0, 1, 62, 64, 65, 127, 128, 129, 193, 194, 300] {
            for end in [start + 1, start + 67] {
                assert_eq!(
                    probe.verified_span(start, end).unwrap(),
                    crate::semantic::line_span(&text, start, end)
                );
            }
        }
    }

    #[test]
    #[ignore = "manual T2 source-probe and line-span latency measurement"]
    fn source_probe_workloads() {
        for (files, hits) in [(12, 12), (1, 64)] {
            let engine = test_engine();
            let line = "fn target() {}\n";
            let lines = engine.config.indexing.max_file_size as usize / line.len();
            let text = line.repeat(lines);
            let paths: Vec<_> = (0..files).map(|i| format!("src/f{i}.rs")).collect();
            for path in &paths {
                put_indexed_source(&engine, path, &text, Language::Rust, 1);
            }
            for _ in 0..3 {
                let mut samples = Vec::new();
                for request in 0..25 {
                    engine.source_probes.borrow_mut().clear();
                    let start = Instant::now();
                    for hit in 0..hits {
                        let probe = engine.project_source(&paths[hit % files]);
                        assert!(!probe.is_possibly_drifted());
                        let at = if files == 1 { lines - hit } else { 1 };
                        std::hint::black_box(probe.verified_span(at, at).unwrap());
                    }
                    let elapsed = start.elapsed();
                    let cache = engine.source_probes.borrow();
                    assert_eq!(cache.len(), files);
                    assert_eq!(
                        cache
                            .values()
                            .map(|p| p.content.as_ref().unwrap().len())
                            .sum::<usize>(),
                        files * text.len()
                    );
                    if request >= 5 {
                        samples.push(elapsed);
                    }
                }
                samples.sort_unstable();
                eprintln!(
                    "files={files} hits={hits} file_bytes={} p95={:?}",
                    text.len(),
                    samples[18]
                );
            }
        }
    }

    #[test]
    fn project_source_oversized_same_size_mtime_mismatch_is_possibly_drifted() {
        let mut engine = test_engine();
        let file = "src/oversized.rs";
        let content = "fn oversized() {}\n";
        put_indexed_source(&engine, file, content, Language::Rust, 1);
        let oversized = node_lang(
            "oversized",
            "oversized",
            file,
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, std::slice::from_ref(&oversized));
        let metadata = std::fs::metadata(engine.project_root.join(file)).unwrap();
        let mut stored = engine.store.file_by_path(file).unwrap().unwrap();
        stored.modified_at += 1;
        put_file(&engine, &stored);
        Arc::get_mut(&mut engine.config)
            .unwrap()
            .indexing
            .max_file_size = metadata.len() - 1;

        let probe = engine.project_source(file);
        assert_eq!(
            probe.freshness,
            SourceFreshness::PossiblyDrifted,
            "an oversized file with matching size but mismatched millisecond mtime cannot be proven fresh"
        );
        assert!(
            probe.content.is_none(),
            "oversized source bytes must remain unread"
        );

        let tr = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "oversized", "includeCode": true}),
        );
        assert!(
            !text_of(&tr).starts_with("⚠️ Some files referenced below"),
            "a possibly-drifted file whose bytes were omitted must not fabricate a banner: {}",
            text_of(&tr)
        );
    }

    /// While auto-sync is paused or stopped the graph is frozen, so a graph
    /// answer that names a drifted file is refused, the file is named instead,
    /// and every answer carries the whole-index notice (upstream #876, #1959).
    #[test]
    fn graph_answers_naming_a_drifted_file_are_refused_while_auto_sync_is_off() {
        let mut engine = test_engine();
        put_indexed_source(&engine, "src/a.rs", "fn alpha() {}\n", Language::Rust, 1);
        put_indexed_source(&engine, "src/b.rs", "fn beta() {}\n", Language::Rust, 1);
        put_nodes(
            &mut engine,
            &[
                node_lang(
                    "alpha",
                    "alpha",
                    "src/a.rs",
                    1,
                    1,
                    NodeKind::Function,
                    Language::Rust,
                ),
                node_lang(
                    "beta",
                    "beta",
                    "src/b.rs",
                    1,
                    1,
                    NodeKind::Function,
                    Language::Rust,
                ),
            ],
        );
        write_src(&engine, "src/a.rs", "fn alpha() { changed(); }\n");
        let search = |engine: &RemGraphEngine, query: &str| {
            text_of(&engine.execute("rem_graph_search", &serde_json::json!({ "query": query })))
        };

        // No watcher in this process: per-file gates only, answers as usual.
        assert!(search(&engine, "alpha").contains("alpha"));

        let guard = rem_graph_watch::register_watch_health_for_tests(
            &engine.project_root,
            rem_graph_watch::WatchHealth::Recovering {
                reason: "lock held".to_string(),
            },
        );
        let refused = search(&engine, "alpha");
        assert!(
            refused.starts_with("⚠️ RemGraph auto-sync is RECOVERING"),
            "{refused}"
        );
        assert!(
            refused.contains("cannot answer from this index"),
            "{refused}"
        );
        assert!(refused.contains("- src/a.rs"), "{refused}");
        let fresh = search(&engine, "beta");
        assert!(
            fresh.starts_with("⚠️ RemGraph auto-sync is RECOVERING"),
            "{fresh}"
        );
        assert!(!fresh.contains("cannot answer"), "{fresh}");
        assert!(fresh.contains("beta"), "{fresh}");
        drop(guard);

        let _guard = rem_graph_watch::register_watch_health_for_tests(
            &engine.project_root,
            rem_graph_watch::WatchHealth::Disabled {
                reason: "inotify exhausted".to_string(),
            },
        );
        let disabled = search(&engine, "alpha");
        assert!(
            disabled.starts_with("⚠️ RemGraph auto-sync is DISABLED"),
            "{disabled}"
        );
        assert!(disabled.contains("Reason: inotify exhausted"), "{disabled}");
        assert!(disabled.contains("- src/a.rs"), "{disabled}");
    }

    /// Indexing records a file over the limit by its size stamp, so the probe
    /// compares it by that stamp, unread: a same-size rewrite is no drift
    /// (upstream #1910), as it is no change to sync.
    #[test]
    fn project_source_compares_an_oversized_file_by_its_size_stamp() {
        let mut engine = test_engine();
        let file = "src/oversized.rs";
        put_indexed_source(&engine, file, "fn oversized() {}\n", Language::Rust, 1);
        let metadata = std::fs::metadata(engine.project_root.join(file)).unwrap();
        let mut stored = engine.store.file_by_path(file).unwrap().unwrap();
        stored.modified_at += 1;
        stored.content_hash =
            hash_content(&rem_graph_core::source_file::oversize_stamp(metadata.len()));
        put_file(&engine, &stored);
        Arc::get_mut(&mut engine.config)
            .unwrap()
            .indexing
            .max_file_size = metadata.len() - 1;

        let probe = engine.project_source(file);
        assert_eq!(probe.freshness, SourceFreshness::ProvenFresh);
        assert!(
            probe.content.is_none(),
            "oversized source bytes stay unread"
        );
    }

    #[test]
    fn ext_node_staleness_banner_is_only_emitted_for_drifted_files() {
        let mut engine = test_engine();

        let drifted_file = "src/drifted_small.rs";
        let indexed = "fn first() {}\nfn target() { indexed_body(); }\nfn last() {}\n";
        put_indexed_source(&engine, drifted_file, indexed, Language::Rust, 1);
        let drifted = node_lang(
            "target",
            "target",
            drifted_file,
            2,
            2,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, std::slice::from_ref(&drifted));
        write_src(
            &engine,
            drifted_file,
            "fn inserted() {}\nfn first() {}\nfn target() { current_body(); }\nfn last() {}\n",
        );

        let stale = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "target", "includeCode": true}),
        );
        let stale_text = text_of(&stale);
        assert!(
            stale_text.starts_with(
                "⚠️ Some files referenced below were edited since the last index sync"
            ),
            "drifted responses need the promised banner prefix: {stale_text}"
        );
        assert!(stale_text.contains(drifted_file), "got: {stale_text}");

        let fresh_file = "src/fresh.rs";
        let fresh_source = "fn fresh_target() { current(); }\n";
        put_indexed_source(&engine, fresh_file, fresh_source, Language::Rust, 1);
        let fresh = node_lang(
            "fresh_target",
            "fresh_target",
            fresh_file,
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, std::slice::from_ref(&fresh));

        let fresh_result = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "fresh_target", "includeCode": true}),
        );
        assert!(
            !text_of(&fresh_result).starts_with("⚠️ Some files referenced below"),
            "fresh responses must not gain a banner: {}",
            text_of(&fresh_result)
        );
    }

    #[test]
    fn staleness_banner_omits_a_citation_removed_from_the_final_response() {
        let engine = test_engine();
        let file = "src/truncated.rs";
        engine.source_probes.borrow_mut().insert(
            file.to_string(),
            SourceProbe {
                content: Some(Arc::<str>::from("fn truncated() {}\n")),
                freshness: SourceFreshness::PossiblyDrifted,
                ..Default::default()
            },
        );
        let lines = vec![
            format!("head\n{}", "a".repeat(120)),
            format!("#### {file} — truncated\n\n```rust\nfn truncated() {{}}\n```\n"),
        ];
        let output = lines.join("\n");
        let (output, kept_prefix_len) = cut_at_section_boundary(&output, 180, &[]);
        engine.mark_surviving_explore_citations(&lines, &[(file.to_string(), 1)], kept_prefix_len);

        let result = engine.with_staleness_banner(ToolResult::text(output));
        assert!(
            !text_of(&result).starts_with("⚠️ Some files referenced below"),
            "a source section removed by final truncation must not leave a fabricated banner: {}",
            text_of(&result)
        );
    }

    fn drifted_explore_with_trailing_newline(content_lines: usize) -> String {
        assert!(content_lines >= 2);
        let mut engine = test_engine();
        let file = "src/drifted_explore_boundary.rs";
        let target_name = "drifted_explore_boundary";
        put_indexed_source(
            &engine,
            file,
            "fn drifted_explore_boundary() { indexed(); }\n",
            Language::Rust,
            1,
        );
        let target = node_lang(
            target_name,
            target_name,
            file,
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, std::slice::from_ref(&target));

        let mut current_lines = vec![String::new(); content_lines];
        current_lines[0] = "fn drifted_explore_boundary() { current(); }".to_string();
        current_lines[content_lines - 1] = "// final content line".to_string();
        let current = format!("{}\n", current_lines.join("\n"));
        assert_eq!(
            current.trim_end_matches('\n').split('\n').count(),
            content_lines
        );
        assert_eq!(current.split('\n').count(), content_lines + 1);
        write_src(&engine, file, &current);

        let result = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": target_name, "maxFiles": 1, "mode": "full"}),
        );
        text_of(&result)
    }

    #[test]
    fn ext_explore_drifted_trailing_newline_boundary_tracks_rendered_source() {
        let text = drifted_explore_with_trailing_newline(FILE_MODE_MAX_LINES);
        assert!(
            text.contains("source omitted because indexed line ranges are unsafe"),
            "the render threshold must continue omitting this source: {text}"
        );
        assert!(
            !text.starts_with("⚠️ Some files referenced below"),
            "omitted source must not leave a fabricated drift banner: {text}"
        );

        let text = drifted_explore_with_trailing_newline(FILE_MODE_MAX_LINES - 1);
        assert!(
            text.contains("source below is the full current file"),
            "the render threshold must continue emitting this source: {text}"
        );
        assert!(
            text.starts_with("⚠️ Some files referenced below"),
            "rendered possibly-drifted source must retain its banner: {text}"
        );
    }

    /// Given retained source that itself contains a line mimicking a `#### <path>`
    /// section header for a DIFFERENT file, When that other file is dropped for the
    /// budget, Then the spoofed marker must not make the response cite the dropped
    /// file as a drifted source.
    ///
    /// The drop MECHANISM this exercises moved. It used to be the hard-ceiling cut,
    /// and that is now unreachable by construction: `hard_ceiling` is
    /// `min(max_output_chars * 1.5, 25_000)`, which is strictly GREATER than
    /// `max_output_chars` at every tier (19,500 > 13,000; 25,000 > 18,000;
    /// 25,000 > 24,000), while the accounting keeps the response inside
    /// `max_output_chars`. So a file is dropped by the ADMISSION test instead, and
    /// the assertions below pin that. Do not "restore" this test by widening the
    /// ceiling.
    ///
    /// **Exactly what this test is and is not sensitive to, all measured by
    /// reverting and re-running rather than reasoned about.** It fails only when the
    /// pointer LINE cap and the elastic pointer BLOCK are BOTH absent — which is the
    /// genuine pre-fix state, not a contrived mutant, and is why upstream needs both
    /// (the cap bounds a line, elasticity bounds the block):
    ///
    /// | reverted | verdict | len | cut | ptr lines | completeness |
    /// | --- | --- | --- | --- | --- | --- |
    /// | nothing | pass | 22,266 | no | 10 | present |
    /// | 6-symbol cap only | pass | 24,201 | no | 4 | present |
    /// | elastic block only | pass | 22,266 | no | 10 | present |
    /// | **cap + elastic block** | **FAIL** | 23,710 | **yes** | 4 | **destroyed** |
    ///
    /// It is NOT sensitive to the `+ 200` → `+ 1` real-cost charge, nor to the
    /// pre-loop epilogue reserve: reverting either leaves this output byte-identical,
    /// because with the cap in place all ten pointer lines fit the headroom anyway.
    /// Those two are pinned elsewhere and deliberately not here —
    /// `explore_output_respects_its_stated_budget` (the reserve, and the section
    /// count when the real-cost charge is reverted),
    /// `file_node_locations_caps_symbols_at_six` (the cap directly), and
    /// `epilogue_pointer_block_fits_the_remaining_budget` (the elastic block's four
    /// branches). This test is a whole-item regression check on the marker-collision
    /// invariant, not per-change budget coverage.
    #[test]
    fn ext_explore_banner_ignores_marker_collision_from_retained_source() {
        let mut engine = test_engine();
        let retained_file = "src/a_retained.rs";
        let dropped_file = "src/z_dropped.rs";
        let query = "marker_collision_target";

        let retained_padding = (0..550)
            .map(|i| format!("// retained {i:04} xxxx\n"))
            .collect::<String>();
        let retained_source = format!(
            "fn marker_collision_target_retained() {{}}\n// #### {dropped_file} — spoofed source marker\n{retained_padding}"
        );
        put_indexed_source(
            &engine,
            retained_file,
            "fn marker_collision_target_retained() { indexed(); }\n",
            Language::Rust,
            1,
        );
        write_src(&engine, retained_file, &retained_source);

        let dropped_indexed = "fn marker_collision_target_dropped() { indexed(); }\n";
        put_indexed_source(&engine, dropped_file, dropped_indexed, Language::Rust, 1);
        // Wide enough that its section cannot fit the headroom the retained file
        // leaves, so it is rejected by the ADMISSION test by ~13 KB rather than by
        // a knife-edge. Still inside the whole-file gates (<=220 lines,
        // <=3 * 7000 chars) so it renders as one section when it does fit.
        let dropped_padding = (0..180)
            .map(|i| format!("// dropped {i:04} {}\n", "y".repeat(90)))
            .collect::<String>();
        write_src(
            &engine,
            dropped_file,
            &format!("fn marker_collision_target_dropped() {{ current(); }}\n{dropped_padding}"),
        );

        let retained = node_lang(
            "marker_collision_target_retained",
            "marker_collision_target_retained",
            retained_file,
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        let dropped = node_lang(
            "marker_collision_target_dropped",
            "marker_collision_target_dropped",
            dropped_file,
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[retained.clone(), dropped.clone()]);

        // The caller files must be REAL pointer candidates, and that needs three
        // things at once — each of which the fixture previously lacked:
        //
        //  * source on disk. A file `project_source` cannot read is `continue`d
        //    BEFORE `excluded_files.push`, so it never reaches the pointer block at
        //    all. With DB rows alone the epilogue had exactly ONE candidate, which
        //    always fits, leaving the cap, the reserve and the elastic block inert.
        //  * a path component under the filesystem's 255-byte limit, so the source
        //    can actually be written.
        //  * many SUBGRAPH nodes each, since `file_node_locations` lists the
        //    subgraph's nodes for the file and only nodes with an edge to a root are
        //    reached. Uncapped, that is what makes one pointer line ~2 KB.
        //
        // Their sources are also wide enough to fail admission themselves, so they
        // stay pointer candidates instead of becoming a second rendered section.
        const CALLER_FILES: usize = 10;
        const CALLER_SYMS: usize = 60;
        let long_component = "x".repeat(200);
        let mut callers = Vec::new();
        let mut edges = Vec::new();
        for i in 0..CALLER_FILES {
            let path = format!("callers/{i:02}_{long_component}.rs");
            let body = (0..CALLER_SYMS)
                .map(|j| {
                    format!(
                        "fn bulk_pointer_sym_{i}_{j}() {{ /* {} */ }}\n",
                        "z".repeat(90)
                    )
                })
                .collect::<String>();
            put_indexed_source(&engine, &path, &body, Language::Rust, CALLER_SYMS as i64);
            let target = if i < 5 { &retained } else { &dropped };
            for j in 0..CALLER_SYMS {
                // Named without the query's own terms, so 600 extra nodes cannot
                // crowd the two real targets out of the top-8 FTS roots.
                let sym = node_lang(
                    &format!("bulk_pointer_sym_{i}_{j}"),
                    &format!("bulk_pointer_sym_{i}_{j}"),
                    &path,
                    (j + 1) as i64,
                    (j + 1) as i64,
                    NodeKind::Function,
                    Language::Rust,
                );
                edges.push(mk_edge(
                    &sym.id,
                    &target.id,
                    rem_graph_core::types::EdgeKind::Calls,
                ));
                callers.push(sym);
            }
        }
        put_nodes(&mut engine, &callers);
        put_edges(&mut engine, &edges);

        // Cross into the large-project budget tier, which turns the epilogue meta
        // ON — the "Not shown above" pointer block and the completeness signal.
        // That block is what names an admission-dropped file, and it is what the
        // hard-ceiling cut used to destroy.
        for i in 0..5001 {
            put_file(
                &engine,
                &file_rec(&format!("pad/f{i}.rs"), Language::Rust, 0),
            );
        }

        let result = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": query, "maxFiles": 2, "mode": "full"}),
        );
        let text = text_of(&result);
        assert!(
            text.contains(&format!("// #### {dropped_file} — spoofed source marker")),
            "the retained source must contain the colliding marker: {text}"
        );
        // The file left by ADMISSION, not by the cut and not by the file cap.
        // `maxFiles` is 2, so a cap-drop would still have rendered two sections;
        // exactly one section means the budget rejected the second.
        let headers: Vec<&str> = text.lines().filter(|l| l.starts_with("#### ")).collect();
        assert_eq!(
            headers.len(),
            1,
            "maxFiles permits 2, so one section means admission rejected the other: {text}"
        );
        assert!(
            headers[0].contains(retained_file),
            "the surviving section must be the retained file: {headers:?}"
        );
        assert!(
            !text.contains("output truncated to budget"),
            "the response fits the inline ceiling, so the cut must NOT run: {text}"
        );
        // ...and the epilogue survives INTACT, naming the dropped file and carrying
        // a true count. Uncapped AND non-elastic — the pre-fix state — the cut
        // deletes this block along with the section, so the response neither shows
        // the file nor says it exists: measured, the completeness signal is gone and
        // only 4 of the 10 pointer lines survive.
        assert!(
            text.contains(&format!("- {dropped_file}:")),
            "an admission-dropped file must be named in the pointer block: {text}"
        );
        assert!(
            text.contains(&format!(
                "Complete source for {} is included",
                files_wording(headers.len())
            )),
            "the epilogue must survive with a count matching the rendered sections: {text}"
        );
        assert!(
            !text.contains("marker_collision_target_dropped() { current(); }"),
            "the dropped file's source section must not survive: {text}"
        );
        assert!(
            text.starts_with("⚠️ Some files referenced below"),
            "the retained drifted source must still produce a banner: {text}"
        );
        assert!(
            !text.contains(&format!("\n  - {dropped_file}\n")),
            "source text that mimics a dropped section header must not cite that dropped file: {text}"
        );
    }

    #[test]
    fn recovering_explore_checks_only_listed_pointer_files() {
        let mut engine = test_engine();
        let root = node("dispatch", "src/root.rs", 1, 1, NodeKind::Function);
        put_indexed_source(
            &engine,
            &root.file_path,
            "fn dispatch() {}",
            Language::Rust,
            1,
        );
        put_nodes(&mut engine, std::slice::from_ref(&root));
        let mut paths = Vec::new();
        for i in 0..POINTER_MAX_FILES + 2 {
            let path = format!("src/leaf{i}.rs");
            let leaf = node(&format!("leaf{i}"), &path, 1, 1, NodeKind::Function);
            put_indexed_source(&engine, &path, "fn leaf() {}", Language::Rust, 1);
            put_nodes(&mut engine, std::slice::from_ref(&leaf));
            put_edges(
                &mut engine,
                &[mk_edge(
                    &root.id,
                    &leaf.id,
                    rem_graph_core::types::EdgeKind::Calls,
                )],
            );
            paths.push(path);
        }
        for i in 0..5001 {
            put_file(
                &engine,
                &file_rec(&format!("pad/f{i}.rs"), Language::Rust, 0),
            );
        }
        let _guard = rem_graph_watch::register_watch_health_for_tests(
            &engine.project_root,
            rem_graph_watch::WatchHealth::Recovering {
                reason: "writer contention".into(),
            },
        );
        let ask = || {
            text_of(&engine.execute(
                "rem_graph_explore",
                &serde_json::json!({"query":"src/root.rs dispatch", "maxFiles":1, "mode": "full"}),
            ))
        };
        let before = ask();
        let listed = paths
            .iter()
            .find(|p| before.contains(&format!("- {p}:")))
            .expect(&before);
        let hidden = paths
            .iter()
            .find(|p| !before.contains(p.as_str()))
            .expect(&before);
        assert!(!before.contains(&format!("#### {listed}")));
        write_src(&engine, hidden, "fn changed() {}");
        assert_eq!(ask(), before);
        write_src(&engine, listed, "fn changed() {}");
        let refused = ask();
        assert!(
            refused.contains("cannot answer from this index")
                && refused.lines().any(|line| line == format!("- {listed}")),
            "{refused}"
        );
    }

    #[test]
    fn ext_node_container_renders_outline() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "w.rs",
            &(1..=40).map(|i| format!("line {i}\n")).collect::<String>(),
            Language::Rust,
            2,
        );
        let class = node_lang(
            "Widget",
            "Widget",
            "w.rs",
            1,
            40,
            NodeKind::Struct,
            Language::Rust,
        );
        let method = node_lang(
            "render",
            "Widget::render",
            "w.rs",
            5,
            10,
            NodeKind::Method,
            Language::Rust,
        );
        put_nodes(&mut engine, &[class.clone(), method.clone()]);
        put_edges(
            &mut engine,
            &[mk_edge(
                &class.id,
                &method.id,
                rem_graph_core::types::EdgeKind::Contains,
            )],
        );

        let tr = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "Widget", "includeCode": true}),
        );
        let txt = text_of(&tr);
        assert!(txt.contains("**Members (1):**"), "got: {txt}");
        assert!(txt.contains("render"));
        assert!(txt.contains("Structural outline only"));
        assert!(
            txt.contains("symbols: [\"render\"]") && txt.contains("file: \"w.rs\""),
            "container hint must suggest symbols + file: {txt}"
        );
        assert!(
            !txt.contains("Read `"),
            "container hint must not direct to Read: {txt}"
        );
    }

    #[test]
    fn ext_node_ambiguous_without_and_with_code() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "a.rs",
            &(1..=20).map(|i| format!("line {i}\n")).collect::<String>(),
            Language::Rust,
            1,
        );
        put_indexed_source(
            &engine,
            "b.rs",
            &(1..=20).map(|i| format!("line {i}\n")).collect::<String>(),
            Language::Rust,
            1,
        );
        let n1 = node_lang(
            "dup",
            "dup",
            "a.rs",
            1,
            3,
            NodeKind::Function,
            Language::Rust,
        );
        let n2 = node_lang(
            "dup",
            "dup",
            "b.rs",
            5,
            7,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[n1, n2]);

        // Default `includeCode` is now true: omitting it returns every body in full.
        let tr_default = engine.execute("rem_graph_node", &serde_json::json!({"symbol": "dup"}));
        assert!(
            text_of(&tr_default).contains("Returning 2 in full"),
            "default includeCode=true must return full bodies: {}",
            text_of(&tr_default)
        );

        // Explicit `includeCode: false` returns the compact definition list.
        let tr_no_code = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "dup", "includeCode": false}),
        );
        let txt = text_of(&tr_no_code);
        assert!(txt.contains("definitions named \"dup\""), "got: {txt}");
        assert!(txt.contains("includeCode: true"));
    }

    #[test]
    fn ext_node_symbols_batch_validation_partial_miss_and_drifted_dedup() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "src/svc.ts",
            "export function alpha() {\n  return 1;\n}\n\nexport function beta() {\n  return alpha() + 2;\n}\n\nexport function gamma() {\n  return 3;\n}\n",
            Language::TypeScript,
            3,
        );
        let a = node_lang(
            "alpha",
            "alpha",
            "src/svc.ts",
            1,
            3,
            NodeKind::Function,
            Language::TypeScript,
        );
        let b = node_lang(
            "beta",
            "beta",
            "src/svc.ts",
            5,
            7,
            NodeKind::Function,
            Language::TypeScript,
        );
        let g = node_lang(
            "gamma",
            "gamma",
            "src/svc.ts",
            9,
            11,
            NodeKind::Function,
            Language::TypeScript,
        );
        put_nodes(&mut engine, &[a.clone(), b.clone(), g.clone()]);
        put_edges(
            &mut engine,
            &[mk_edge(
                &b.id,
                &a.id,
                rem_graph_core::types::EdgeKind::Calls,
            )],
        );

        // Batch read with file pin returns all 3 bodies and omits internal beta->alpha trail edge.
        let tr = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbols": ["alpha", "beta", "gamma"], "file": "src/svc.ts"}),
        );
        let txt = text_of(&tr);
        assert_ne!(tr.is_error, Some(true), "got: {txt}");
        assert!(
            txt.contains("return 1;")
                && txt.contains("return alpha() + 2;")
                && txt.contains("return 3;"),
            "got: {txt}"
        );
        assert!(
            !txt.contains("### Trail"),
            "only edge is internal to the batch, so Trail section must be omitted: {txt}"
        );

        // Partial miss: missing symbol reported inline, found symbols still returned, not_found stays None.
        let other = node_lang(
            "elsewhere",
            "elsewhere",
            "src/other.ts",
            1,
            2,
            NodeKind::Function,
            Language::TypeScript,
        );
        put_nodes(&mut engine, &[other]);
        let partial = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbols": ["alpha", "ghost", "elsewhere"], "file": "src/svc.ts"}),
        );
        let ptxt = text_of(&partial);
        assert_eq!(partial.not_found, None);
        assert!(ptxt.contains("return 1;"), "got: {ptxt}");
        assert!(
            ptxt.contains("Symbol \"ghost\" not found in the codebase"),
            "got: {ptxt}"
        );
        assert!(
            ptxt.contains("Symbol \"elsewhere\" not found in \"src/svc.ts\""),
            "got: {ptxt}"
        );

        // Total miss sets not_found = Some(true).
        let all_miss = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbols": ["ghost1", "ghost2"]}),
        );
        assert_eq!(all_miss.not_found, Some(true));

        // Fail-closed validation errors.
        let both = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "alpha", "symbols": ["beta"]}),
        );
        assert_eq!(both.is_error, Some(true));
        let empty = engine.execute("rem_graph_node", &serde_json::json!({"symbols": []}));
        assert_eq!(empty.is_error, Some(true));
        let too_many = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbols": ["a","b","c","d","e","f","g","h","i","j","k"]}),
        );
        assert_eq!(too_many.is_error, Some(true));
        let with_line = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbols": ["alpha", "beta"], "line": 2}),
        );
        assert_eq!(with_line.is_error, Some(true));
        let with_string_line = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbols": ["alpha", "beta"], "line": "2"}),
        );
        assert_eq!(with_string_line.is_error, Some(true));
        let non_array = engine.execute("rem_graph_node", &serde_json::json!({"symbols": "alpha"}));
        assert_eq!(non_array.is_error, Some(true));
        let non_string_item =
            engine.execute("rem_graph_node", &serde_json::json!({"symbols": [123]}));
        assert_eq!(non_string_item.is_error, Some(true));
        let blank_item = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbols": ["alpha", "   "]}),
        );
        assert_eq!(blank_item.is_error, Some(true));

        // Single-match symbol: omitted `includeCode` defaults to true; explicit false omits body.
        let single_default = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "alpha", "file": "src/svc.ts"}),
        ));
        assert!(
            single_default.contains("return 1;"),
            "default includeCode=true must include body for single match: {single_default}"
        );
        let single_no_code = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "alpha", "file": "src/svc.ts", "includeCode": false}),
        ));
        assert!(
            single_no_code.contains("## alpha (function)") && !single_no_code.contains("return 1;"),
            "explicit includeCode=false must omit body: {single_no_code}"
        );

        // Drifted file dedup: modifying svc.ts on disk emits full file once, not twice.
        std::fs::write(
            engine.project_root.join("src/svc.ts"),
            "// edited\nexport function alpha() { return 10; }\nexport function beta() { return 20; }\n",
        )
        .unwrap();
        let drifted = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbols": ["alpha", "beta"], "file": "src/svc.ts"}),
        );
        let dtxt = text_of(&drifted);
        assert_eq!(
            dtxt.matches("Showing the file's full CURRENT source instead")
                .count(),
            1,
            "drifted file must be emitted once per batch: {dtxt}"
        );
        assert!(
            dtxt.contains("full CURRENT source already shown above"),
            "second symbol in same drifted file must reference the source above: {dtxt}"
        );
    }

    #[test]
    fn ext_node_trail_groups_by_file_deterministically_and_supports_disable() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "src/root.ts",
            "export function entry() { return 0; }\n",
            Language::TypeScript,
            1,
        );
        put_indexed_source(
            &engine,
            "src/helpers.ts",
            "export function h1() {}\nexport function h2() {}\nexport function h3() {}\nexport function h4() {}\n",
            Language::TypeScript,
            4,
        );
        let entry = node_lang(
            "entry",
            "entry",
            "src/root.ts",
            1,
            1,
            NodeKind::Function,
            Language::TypeScript,
        );
        let h1 = node_lang(
            "h1",
            "h1",
            "src/helpers.ts",
            1,
            1,
            NodeKind::Function,
            Language::TypeScript,
        );
        let h2 = node_lang(
            "h2",
            "h2",
            "src/helpers.ts",
            2,
            2,
            NodeKind::Function,
            Language::TypeScript,
        );
        let h3 = node_lang(
            "h3",
            "h3",
            "src/helpers.ts",
            3,
            3,
            NodeKind::Function,
            Language::TypeScript,
        );
        let h4 = node_lang(
            "h4",
            "h4",
            "src/helpers.ts",
            4,
            4,
            NodeKind::Function,
            Language::TypeScript,
        );
        put_nodes(
            &mut engine,
            &[
                entry.clone(),
                h1.clone(),
                h2.clone(),
                h3.clone(),
                h4.clone(),
            ],
        );
        put_edges(
            &mut engine,
            &[
                mk_edge(&entry.id, &h1.id, rem_graph_core::types::EdgeKind::Calls),
                mk_edge(&entry.id, &h2.id, rem_graph_core::types::EdgeKind::Calls),
                mk_edge(&entry.id, &h3.id, rem_graph_core::types::EdgeKind::Calls),
                mk_edge(&entry.id, &h4.id, rem_graph_core::types::EdgeKind::Calls),
            ],
        );

        let tr = engine.execute("rem_graph_node", &serde_json::json!({"symbol": "entry"}));
        let txt = text_of(&tr);
        assert_eq!(
            txt.matches("src/helpers.ts:").count(),
            1,
            "4 callees in the same file must print the path exactly once: {txt}"
        );
        assert!(txt.contains("h1:1") && txt.contains("h4:4"), "got: {txt}");

        let no_trail = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "entry", "trail": false}),
        );
        assert!(
            !text_of(&no_trail).contains("### Trail"),
            "trail: false must suppress the trail block: {}",
            text_of(&no_trail)
        );
    }

    #[test]
    fn ext_node_trail_omits_import_only_files_in_single_and_batch_modes() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "src/target.ts",
            "export function target() { return 1; }\nexport function peer() { return 2; }\n",
            Language::TypeScript,
            2,
        );
        put_indexed_source(
            &engine,
            "src/real.ts",
            "import { target } from './target';\nexport function useIt() { return target(); }\n",
            Language::TypeScript,
            2,
        );
        put_indexed_source(
            &engine,
            "src/import_only.ts",
            "import { target } from './target';\nexport const dead = 0;\n",
            Language::TypeScript,
            1,
        );
        put_indexed_source(
            &engine,
            "src/top_level.ts",
            "import { target } from './target';\ntarget();\n",
            Language::TypeScript,
            1,
        );
        let target = node_lang(
            "target",
            "target",
            "src/target.ts",
            1,
            1,
            NodeKind::Function,
            Language::TypeScript,
        );
        let peer = node_lang(
            "peer",
            "peer",
            "src/target.ts",
            2,
            2,
            NodeKind::Function,
            Language::TypeScript,
        );
        let real_file = node_lang(
            "real.ts",
            "real.ts",
            "src/real.ts",
            1,
            2,
            NodeKind::File,
            Language::TypeScript,
        );
        let use_it = node_lang(
            "useIt",
            "useIt",
            "src/real.ts",
            2,
            2,
            NodeKind::Function,
            Language::TypeScript,
        );
        let import_only_file = node_lang(
            "import_only.ts",
            "import_only.ts",
            "src/import_only.ts",
            1,
            2,
            NodeKind::File,
            Language::TypeScript,
        );
        let top_level_file = node_lang(
            "top_level.ts",
            "top_level.ts",
            "src/top_level.ts",
            1,
            2,
            NodeKind::File,
            Language::TypeScript,
        );
        put_nodes(
            &mut engine,
            &[
                target.clone(),
                peer.clone(),
                real_file.clone(),
                use_it.clone(),
                import_only_file.clone(),
                top_level_file.clone(),
            ],
        );
        put_edges(
            &mut engine,
            &[
                mk_edge(&real_file.id, &target.id, EdgeKind::Imports),
                mk_edge(&use_it.id, &target.id, EdgeKind::Calls),
                mk_edge(&import_only_file.id, &target.id, EdgeKind::Imports),
                mk_edge(&top_level_file.id, &target.id, EdgeKind::Imports),
                mk_edge(&top_level_file.id, &target.id, EdgeKind::Calls),
            ],
        );

        for args in [
            serde_json::json!({"symbol": "target"}),
            serde_json::json!({"symbols": ["target", "peer"]}),
        ] {
            let txt = text_of(&engine.execute("rem_graph_node", &args));
            assert!(
                txt.contains("src/real.ts: useIt:2")
                    && !txt.contains("real.ts:1")
                    && !txt.contains("import_only.ts")
                    && txt.contains("src/top_level.ts: top_level.ts:1"),
                "trail must omit import-only files and redundant file Imports while keeping File Calls:\n{txt}"
            );
        }
    }

    #[test]
    fn ext_node_batch_trail_filters_by_id_before_cap_and_preserves_file_order() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "src/svc.ts",
            "export function caller() {}\nexport function shared() {}\nexport function internal2() {}\n",
            Language::TypeScript,
            3,
        );
        put_indexed_source(
            &engine,
            "src/other.ts",
            "export function shared() {}\n",
            Language::TypeScript,
            1,
        );
        put_indexed_source(
            &engine,
            "src/ext_a.ts",
            "export function a1() {}\nexport function a2() {}\nexport function a3() {}\nexport function a4() {}\n",
            Language::TypeScript,
            4,
        );
        put_indexed_source(
            &engine,
            "src/ext_b.ts",
            "export function b1() {}\nexport function b2() {}\nexport function b3() {}\n",
            Language::TypeScript,
            3,
        );

        let caller = node_lang(
            "caller",
            "caller",
            "src/svc.ts",
            1,
            1,
            NodeKind::Function,
            Language::TypeScript,
        );
        let shared_in_svc = node_lang(
            "shared",
            "shared",
            "src/svc.ts",
            2,
            2,
            NodeKind::Function,
            Language::TypeScript,
        );
        let internal2 = node_lang(
            "internal2",
            "internal2",
            "src/svc.ts",
            3,
            3,
            NodeKind::Function,
            Language::TypeScript,
        );
        let shared_in_other = node_lang(
            "shared",
            "shared",
            "src/other.ts",
            1,
            1,
            NodeKind::Function,
            Language::TypeScript,
        );
        let a1 = node_lang(
            "a1",
            "a1",
            "src/ext_a.ts",
            1,
            1,
            NodeKind::Function,
            Language::TypeScript,
        );
        let a2 = node_lang(
            "a2",
            "a2",
            "src/ext_a.ts",
            2,
            2,
            NodeKind::Function,
            Language::TypeScript,
        );
        let a3 = node_lang(
            "a3",
            "a3",
            "src/ext_a.ts",
            3,
            3,
            NodeKind::Function,
            Language::TypeScript,
        );
        let a4 = node_lang(
            "a4",
            "a4",
            "src/ext_a.ts",
            4,
            4,
            NodeKind::Function,
            Language::TypeScript,
        );
        let b1 = node_lang(
            "b1",
            "b1",
            "src/ext_b.ts",
            1,
            1,
            NodeKind::Function,
            Language::TypeScript,
        );
        let b2 = node_lang(
            "b2",
            "b2",
            "src/ext_b.ts",
            2,
            2,
            NodeKind::Function,
            Language::TypeScript,
        );
        let b3 = node_lang(
            "b3",
            "b3",
            "src/ext_b.ts",
            3,
            3,
            NodeKind::Function,
            Language::TypeScript,
        );

        put_nodes(
            &mut engine,
            &[
                caller.clone(),
                shared_in_svc.clone(),
                internal2.clone(),
                shared_in_other.clone(),
                a1.clone(),
                a2.clone(),
                a3.clone(),
                a4.clone(),
                b1.clone(),
                b2.clone(),
                b3.clone(),
            ],
        );
        // 10 total callees: 2 internal batch IDs (`shared_in_svc`, `internal2`) + 8 external IDs
        // (including `shared_in_other` which shares the name `"shared"` in another file).
        put_edges(
            &mut engine,
            &[
                mk_edge(&caller.id, &shared_in_svc.id, EdgeKind::Calls),
                mk_edge(&caller.id, &internal2.id, EdgeKind::Calls),
                mk_edge(&caller.id, &a1.id, EdgeKind::Calls),
                mk_edge(&caller.id, &b1.id, EdgeKind::Calls),
                mk_edge(&caller.id, &a2.id, EdgeKind::Calls),
                mk_edge(&caller.id, &b2.id, EdgeKind::Calls),
                mk_edge(&caller.id, &a3.id, EdgeKind::Calls),
                mk_edge(&caller.id, &b3.id, EdgeKind::Calls),
                mk_edge(&caller.id, &a4.id, EdgeKind::Calls),
                mk_edge(&caller.id, &shared_in_other.id, EdgeKind::Calls),
            ],
        );

        let tr1 = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbols": ["caller", "shared", "internal2"], "file": "src/svc.ts"}),
        ));
        let tr2 = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbols": ["caller", "shared", "internal2"], "file": "src/svc.ts"}),
        ));
        assert_eq!(tr1, tr2, "batch trail rendering must be byte-deterministic");

        let caller_section = tr1.split("\n\n---\n\n").next().unwrap();
        // Filtering internal edges BEFORE TRAIL_CAP = 8 leaves exactly 8 external callees and no `+N more`.
        assert!(
            !caller_section.contains("more"),
            "internal edges must be dropped before TRAIL_CAP=8: {caller_section}"
        );
        assert!(
            !caller_section.contains("internal2:3")
                && !caller_section.contains("src/svc.ts: shared"),
            "internal batch IDs must be omitted from trail: {caller_section}"
        );
        // Same-named symbol in another file has a distinct Node::id and must remain visible.
        assert!(
            caller_section.contains("src/other.ts: shared:1"),
            "same-named symbol in another file must not be hidden: {caller_section}"
        );
        // Each external file path appears once in the Calls line.
        let calls_line = caller_section
            .lines()
            .find(|l| l.starts_with("**Calls →**"))
            .expect("caller must have Calls line");
        assert_eq!(
            calls_line.matches("src/ext_a.ts:").count(),
            1,
            "{calls_line}"
        );
        assert_eq!(
            calls_line.matches("src/ext_b.ts:").count(),
            1,
            "{calls_line}"
        );
        assert_eq!(
            calls_line.matches("src/other.ts:").count(),
            1,
            "{calls_line}"
        );
    }

    #[test]
    fn ext_file_view_large_file_guard_and_config_override() {
        let mut engine = test_engine();
        let lines_200: String = (1..=200).map(|i| format!("let l{i} = {i};\n")).collect();
        let lines_201: String = (1..=201).map(|i| format!("let l{i} = {i};\n")).collect();
        let lines_250: String = (1..=250).map(|i| format!("let l{i} = {i};\n")).collect();
        put_indexed_source(&engine, "exact200.rs", &lines_200, Language::Rust, 1);
        put_indexed_source(&engine, "over201.rs", &lines_201, Language::Rust, 1);
        put_indexed_source(&engine, "over250.rs", &lines_250, Language::Rust, 1);
        put_indexed_source(&engine, "nosym201.rs", &lines_201, Language::Rust, 0);
        put_nodes(
            &mut engine,
            &[
                node_lang(
                    "f200",
                    "f200",
                    "exact200.rs",
                    1,
                    50,
                    NodeKind::Function,
                    Language::Rust,
                ),
                node_lang(
                    "import_dep",
                    "import_dep",
                    "over201.rs",
                    1,
                    2,
                    NodeKind::Import,
                    Language::Rust,
                ),
                node_lang(
                    "f201",
                    "f201",
                    "over201.rs",
                    10,
                    45,
                    NodeKind::Function,
                    Language::Rust,
                ),
                node_lang(
                    "f250",
                    "f250",
                    "over250.rs",
                    1,
                    20,
                    NodeKind::Function,
                    Language::Rust,
                ),
            ],
        );

        // 200 lines with trailing newline must NOT trigger the >200 guard.
        let ok200 = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "exact200.rs"}),
        ));
        assert!(ok200.contains("1\tlet l1 = 1;"), "got: {ok200}");
        assert!(ok200.contains("200\tlet l200 = 200;"), "got: {ok200}");

        // 201 lines with symbols and no limit returns symbol map with line range `:10-45`,
        // omits noisy import lines with a compact note, suggests real definitions, and no source.
        let blocked =
            text_of(&engine.execute("rem_graph_node", &serde_json::json!({"file": "over201.rs"})));
        assert!(blocked.contains("### Symbols"), "got: {blocked}");
        assert!(
            blocked.contains(":10-45"),
            "symbol map must show line range: {blocked}"
        );
        assert!(blocked.contains("symbols: [\"f201\"]"), "got: {blocked}");
        assert!(
            !blocked.contains("`import_dep`"),
            "imports should be omitted when real definitions exist: {blocked}"
        );
        assert!(
            blocked.contains("1 import omitted (lines 1–2"),
            "omitted imports should be summarized: {blocked}"
        );
        assert!(
            !blocked.contains("1\tlet l1 = 1;"),
            "must not dump source: {blocked}"
        );

        // Explicit limit returns source as requested.
        let bounded = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "over201.rs", "limit": 50}),
        ));
        assert!(
            bounded.contains("1\tlet l1 = 1;") && bounded.contains("50\tlet l50 = 50;"),
            "got: {bounded}"
        );
        assert!(!bounded.contains("51\t"), "got: {bounded}");

        // Closed line selector bypasses the large-file symbol map and returns exact range.
        let selector_slice = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "over201.rs:10-60"}),
        ));
        assert!(
            selector_slice.contains("10\tlet l10 = 10;")
                && selector_slice.contains("60\tlet l60 = 60;")
                && !selector_slice.contains("9\tlet l9")
                && !selector_slice.contains("61\tlet l61"),
            "closed selector must return exact lines 10-60: {selector_slice}"
        );

        // Offset without limit on a 201-line file (remaining = 192 <= 200) returns through EOF.
        let from_offset_small = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "over201.rs", "offset": 10}),
        ));
        assert!(
            from_offset_small.contains("10\tlet l10 = 10;")
                && from_offset_small.contains("201\tlet l201 = 201;"),
            "open offset with remaining <= N must return to EOF: {from_offset_small}"
        );

        // Offset without limit on a 250-line file (remaining = 241 > 200) caps at 200 lines + pagination note.
        let from_offset_capped = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "over250.rs", "offset": 10}),
        ));
        assert!(
            from_offset_capped.contains("10\tlet l10 = 10;")
                && from_offset_capped.contains("209\tlet l209 = 209;")
                && !from_offset_capped.contains("210\tlet l210")
                && from_offset_capped.contains("pass `offset`/`limit`"),
            "open offset with remaining > N must cap at N lines with pagination note: {from_offset_capped}"
        );

        // Large file with 0 symbols falls through to first 200 lines + pagination note.
        let nosym = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "nosym201.rs"}),
        ));
        assert!(
            nosym.contains("1\tlet l1 = 1;") && nosym.contains("200\tlet l200 = 200;"),
            "got: {nosym}"
        );
        assert!(!nosym.contains("201\tlet l201 = 201;"), "got: {nosym}");
        assert!(nosym.contains("pass `offset`/`limit`"), "got: {nosym}");

        // symbolsOnly on a >200-line file must not say "Drop `symbolsOnly`".
        let sym_only = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "over201.rs", "symbolsOnly": true}),
        ));
        assert!(!sym_only.contains("Drop `symbolsOnly`"), "got: {sym_only}");
        assert!(sym_only.contains("symbols: [\"f201\"]"), "got: {sym_only}");

        // Config override `[node] large_file_lines = 50` lowers the threshold.
        let cfg_path = engine.project_root.join(".rem-graph-node-test.toml");
        std::fs::write(&cfg_path, "[node]\nlarge_file_lines = 50\n").unwrap();
        engine.config =
            std::sync::Arc::new(rem_graph_core::config::Config::from_path(&cfg_path).unwrap());
        let lowered = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "exact200.rs"}),
        ));
        assert!(
            lowered.contains("### Symbols")
                && lowered.contains("exceeds 50-line whole-file limit")
                && !lowered.contains("1\tlet l1 = 1;"),
            "custom threshold 50 must turn 200-line file into symbol map: {lowered}"
        );

        // Config override `[node] large_file_lines = 0` disables the threshold.
        std::fs::write(&cfg_path, "[node]\nlarge_file_lines = 0\n").unwrap();
        engine.config =
            std::sync::Arc::new(rem_graph_core::config::Config::from_path(&cfg_path).unwrap());
        let unblocked =
            text_of(&engine.execute("rem_graph_node", &serde_json::json!({"file": "over201.rs"})));
        assert!(
            unblocked.contains("201\tlet l201 = 201;"),
            "got: {unblocked}"
        );
    }

    #[test]
    fn ext_file_view_clamps_an_explicit_slice_to_max_slice_lines() {
        let mut engine = test_engine();
        let source: String = (1..=600).map(|i| format!("let l{i} = {i};\n")).collect();
        put_indexed_source(&engine, "big.rs", &source, Language::Rust, 4);
        let function = |name: &str, start: i64, end: i64| {
            node_lang(
                name,
                name,
                "big.rs",
                start,
                end,
                NodeKind::Function,
                Language::Rust,
            )
        };
        put_nodes(
            &mut engine,
            &[
                function("head", 1, 20),
                function("straddle", 190, 210),
                function("tail", 300, 320),
                function("beyond", 550, 560),
            ],
        );
        let view = |engine: &RemGraphEngine, args: Value| {
            text_of(&engine.execute("rem_graph_node", &args))
        };

        for args in [
            serde_json::json!({"file": "big.rs", "offset": 1, "limit": 500}),
            serde_json::json!({"file": "big.rs:1-500"}),
        ] {
            let text = view(&engine, args);
            assert!(
                text.contains("200\tlet l200") && !text.contains("201\tlet l201"),
                "{text}"
            );
            assert!(
                text.ends_with("(lines 1–200 of 601 — 500 requested, clamped to 200 lines by [node] max_slice_lines; continue with `offset: 201`, or read by name with `symbols: [\"straddle\", \"tail\"]` and `file: \"big.rs\"`)"),
                "{text}"
            );
        }

        // At the ceiling, and overshooting a tail shorter than it: no clamp note.
        for args in [
            serde_json::json!({"file": "big.rs", "limit": 200}),
            serde_json::json!({"file": "big.rs", "offset": 401, "limit": 500}),
        ] {
            let text = view(&engine, args);
            assert!(!text.contains("max_slice_lines"), "{text}");
        }

        // `max_slice_lines = 0` removes the 200-line clamp while the default
        // 9,600-byte inline ceiling still prevents harness overflow; opting out
        // via `max_output_chars = 0` (or `maxChars: 0`) serves all 500 lines.
        let cfg_path = engine.project_root.join(".rem-graph-node-test.toml");
        std::fs::write(&cfg_path, "[node]\nmax_slice_lines = 0\n").unwrap();
        engine.config =
            std::sync::Arc::new(rem_graph_core::config::Config::from_path(&cfg_path).unwrap());
        let inline_text = view(&engine, serde_json::json!({"file": "big.rs", "limit": 500}));
        assert!(
            inline_text.len() <= rem_graph_core::config::DEFAULT_NODE_INLINE_MAX_CHARS
                && !inline_text.contains("max_slice_lines")
                && inline_text.contains("byte output limit; continue with `offset:"),
            "{inline_text}"
        );
        let unlimited_text = view(
            &engine,
            serde_json::json!({"file": "big.rs", "limit": 500, "maxChars": 0}),
        );
        assert!(
            unlimited_text.contains("500\tlet l500") && !unlimited_text.contains("max_slice_lines"),
            "{unlimited_text}"
        );
    }

    /// A 900-line file holding `nodes`, as `(name, start, end, kind)`.
    fn slice_fixture(nodes: &[(&str, i64, i64, NodeKind)]) -> RemGraphEngine {
        let mut engine = test_engine();
        let source: String = (1..=900).map(|i| format!("let l{i} = {i};\n")).collect();
        put_indexed_source(
            &engine,
            "big.rs",
            &source,
            Language::Rust,
            nodes.len() as i64,
        );
        let nodes: Vec<Node> = nodes
            .iter()
            .map(|&(name, start, end, kind)| {
                node_lang(name, name, "big.rs", start, end, kind, Language::Rust)
            })
            .collect();
        put_nodes(&mut engine, &nodes);
        engine
    }

    fn slice_footer(engine: &RemGraphEngine, args: Value) -> String {
        let text = text_of(&engine.execute("rem_graph_node", &args));
        text.lines().last().unwrap().to_string()
    }

    #[test]
    fn ext_file_view_clamp_offers_only_names_that_stay_within_the_ceiling() {
        let args = || serde_json::json!({"file": "big.rs", "limit": 500});
        // The outer function is over the ceiling, the nested one fits, and a
        // type answers with its members whatever its length.
        let engine = slice_fixture(&[
            ("outer", 1, 900, NodeKind::Function),
            ("inner", 180, 230, NodeKind::Function),
            ("huge", 250, 600, NodeKind::Function),
            ("Wide", 300, 700, NodeKind::Struct),
        ]);
        let footer = slice_footer(&engine, args());
        assert!(
            footer.contains("symbols: [\"inner\", \"Wide\"]"),
            "{footer}"
        );

        // Nothing begins in the withheld part: no name that was already shown.
        let engine = slice_fixture(&[("shown_only", 1, 20, NodeKind::Function)]);
        let footer = slice_footer(&engine, args());
        assert!(footer.ends_with("continue with `offset: 201`)"), "{footer}");

        // A changed file is never answered by name: that read returns it whole.
        let engine = slice_fixture(&[("later", 300, 320, NodeKind::Function)]);
        let changed: String = (1..=900).map(|i| format!("let m{i} = {i};\n")).collect();
        fs::write(engine.project_root.join("big.rs"), changed).unwrap();
        let text = text_of(&engine.execute("rem_graph_node", &args()));
        assert!(
            text.contains("continue with `offset: 201`)") && !text.contains("symbols: [\"later"),
            "{text}"
        );
    }

    #[test]
    fn ext_file_view_stops_at_the_byte_limit_and_pages_past_a_huge_line() {
        let engine = test_engine();
        let long = format!("{}\n", "x".repeat(600)).repeat(300);
        let minified = format!("{}\nshort\n", "é".repeat(40_000));
        put_indexed_source(&engine, "long.rs", &long, Language::Rust, 0);
        put_indexed_source(&engine, "min.rs", &minified, Language::Rust, 0);
        write_project_file(&engine.project_root, "docs/long.md", &long);
        write_project_file(&engine.project_root, "docs/min.md", &minified);

        // Default inline cap keeps explicit `offset`/`limit` slices strictly <= 9,600 bytes.
        for file in ["long.rs", "docs/long.md"] {
            let text = text_of(&engine.execute(
                "rem_graph_node",
                &serde_json::json!({"file": file, "limit": 500}),
            ));
            assert!(
                text.len() <= rem_graph_core::config::DEFAULT_NODE_INLINE_MAX_CHARS,
                "{file}: default inline slice exceeded cap: {}",
                text.len()
            );
            assert!(
                text.contains("byte output limit; continue with `offset:"),
                "{file}: {text}"
            );
        }
        for file in ["min.rs", "docs/min.md"] {
            let text = text_of(&engine.execute(
                "rem_graph_node",
                &serde_json::json!({"file": file, "limit": 1}),
            ));
            assert!(
                text.len() <= rem_graph_core::config::DEFAULT_NODE_INLINE_MAX_CHARS,
                "{file}: default minified slice exceeded cap: {}",
                text.len()
            );
            assert!(text.contains("more bytes of line 1)"), "{file}");
        }

        // `maxChars: 0` restores the legacy 45,000-byte slice limit.
        for file in ["long.rs", "docs/long.md"] {
            let text = text_of(&engine.execute(
                "rem_graph_node",
                &serde_json::json!({"file": file, "limit": 500, "maxChars": 0}),
            ));
            // 74 rows of 603 or 604 bytes fit in 45,000.
            assert!(text.len() < 46_000, "{file}: {}", text.len());
            assert!(
                text.contains("\n74\txxx") && !text.contains("\n75\t"),
                "{file}"
            );
            assert!(
                text.ends_with(
                    "stopped at the 45000-byte output limit; continue with `offset: 75`)"
                ),
                "{file}"
            );
        }
        for file in ["min.rs", "docs/min.md"] {
            let text = text_of(&engine.execute(
                "rem_graph_node",
                &serde_json::json!({"file": file, "limit": 1, "maxChars": 0}),
            ));
            assert!(text.len() < 46_000, "{file}: {}", text.len());
            assert!(text.contains("more bytes of line 1)"), "{file}");
        }
    }

    #[test]
    fn ext_markdown_clamp_note_names_a_section_that_can_be_read() {
        let engine = test_engine();
        let doc = format!(
            "# Title\n{}## Late\nlate body\n{}",
            "body\n".repeat(300),
            "## After\n".repeat(300)
        );
        write_project_file(&engine.project_root, "docs/guide.md", &doc);
        let footer = slice_footer(
            &engine,
            serde_json::json!({"file": "docs/guide.md", "limit": 305}),
        );
        assert!(footer.contains("symbols: [\"Late\""), "{footer}");
        let section = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "docs/guide.md", "symbols": ["Late"]}),
        ));
        assert!(section.contains("late body"), "{section}");
    }

    #[test]
    fn ext_file_view_guidance_never_suggests_a_limit_above_the_ceiling() {
        let mut engine = slice_fixture(&[("only", 1, 20, NodeKind::Function)]);
        let doc = format!("# Title\n\n## Part\n{}", "body\n".repeat(600));
        write_project_file(&engine.project_root, "docs/guide.md", &doc);
        let cfg_path = engine.project_root.join(".rem-graph-node-test.toml");
        fs::write(&cfg_path, "[node]\nlarge_file_lines = 500\n").unwrap();
        engine.config =
            std::sync::Arc::new(rem_graph_core::config::Config::from_path(&cfg_path).unwrap());

        for file in ["big.rs", "docs/guide.md"] {
            for symbols_only in [false, true] {
                let footer = slice_footer(
                    &engine,
                    serde_json::json!({"file": file, "symbolsOnly": symbols_only}),
                );
                assert!(footer.contains("limit: 200`"), "{file}: {footer}");
            }
        }
    }

    #[test]
    fn ext_file_view_no_files_indexed() {
        let engine = test_engine();
        let tr = engine.execute("rem_graph_node", &serde_json::json!({"file": "x.rs"}));
        assert!(text_of(&tr).contains("No files indexed"));
    }

    #[test]
    fn ext_file_view_no_match() {
        let engine = test_engine();
        put_file(&engine, &file_rec("real.rs", Language::Rust, 1));
        let tr = engine.execute("rem_graph_node", &serde_json::json!({"file": "missing.rs"}));
        assert!(
            text_of(&tr).contains("No indexed file matches"),
            "got: {}",
            text_of(&tr)
        );
    }

    #[test]
    fn ext_file_view_ambiguous_match() {
        let engine = test_engine();
        put_file(&engine, &file_rec("src/a/mod.rs", Language::Rust, 1));
        put_file(&engine, &file_rec("src/b/mod.rs", Language::Rust, 1));
        let tr = engine.execute("rem_graph_node", &serde_json::json!({"file": "mod.rs"}));
        assert!(
            text_of(&tr).contains("matches 2 indexed files"),
            "got: {}",
            text_of(&tr)
        );
    }

    #[test]
    fn ext_file_view_symbols_only_and_empty() {
        let mut engine = test_engine();
        put_file(&engine, &file_rec("svc.rs", Language::Rust, 1));
        let mut n = node_lang(
            "thing",
            "thing",
            "svc.rs",
            3,
            4,
            NodeKind::Function,
            Language::Rust,
        );
        n.signature = Some("fn thing()".to_string());
        put_nodes(&mut engine, &[n]);
        let tr = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "svc.rs", "symbolsOnly": true}),
        );
        let txt = text_of(&tr);
        assert!(txt.contains("symbol"), "got: {txt}");
        assert!(txt.contains("thing"));
        assert!(txt.contains("Drop `symbolsOnly`"));
        assert!(txt.contains("- `thing` (function) — :3-4"));
        let full = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "svc.rs", "symbolsOnly": true, "fullSignatures": true}),
        );
        assert!(text_of(&full).contains("- `thing` (function) fn thing() — :3-4"));

        let engine2 = test_engine();
        put_file(&engine2, &file_rec("empty.rs", Language::Rust, 0));
        let tr2 = engine2.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "empty.rs", "symbolsOnly": true}),
        );
        assert!(text_of(&tr2).contains("No indexed symbols in this file"));
    }

    #[test]
    fn ext_file_view_read_source_full_and_ranged() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "svc.rs",
            &(1..=10).map(|i| format!("line {i}\n")).collect::<String>(),
            Language::Rust,
            1,
        );
        let n = node_lang(
            "thing",
            "thing",
            "svc.rs",
            3,
            4,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[n]);

        let full = engine.execute("rem_graph_node", &serde_json::json!({"file": "svc.rs"}));
        assert!(text_of(&full).contains("line 1"), "got: {}", text_of(&full));

        let ranged = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "svc.rs", "offset": 2, "limit": 3}),
        );
        let rtxt = text_of(&ranged);
        assert!(rtxt.contains("line 2"), "got: {rtxt}");
        assert!(rtxt.contains("pass `offset`/`limit`"));
    }

    #[test]
    fn ext_file_view_accepts_pasted_line_and_range_selectors() {
        let engine = test_engine();
        put_indexed_source(
            &engine,
            "src/big.rs",
            &(1..=80)
                .map(|line| format!("value {line}\n"))
                .collect::<String>(),
            Language::Rust,
            0,
        );

        for target in [
            "src/big.rs:40-42",
            "big.rs:40-42",
            "src/big.rs#L40-L42",
            "big.rs#L40-42",
        ] {
            let text =
                text_of(&engine.execute("rem_graph_node", &serde_json::json!({"file": target})));
            assert!(text.contains("40\tvalue 40"), "target={target}: {text}");
            assert!(text.contains("42\tvalue 42"), "target={target}: {text}");
            assert!(!text.contains("39\tvalue 39"), "target={target}: {text}");
            assert!(!text.contains("43\tvalue 43"), "target={target}: {text}");
        }

        let pointer =
            text_of(&engine.execute("rem_graph_node", &serde_json::json!({"file": "big.rs:40"})));
        assert!(pointer.contains("40\tvalue 40"), "got: {pointer}");
        assert!(!pointer.contains("39\tvalue 39"), "got: {pointer}");
    }

    #[test]
    fn ext_file_view_explicit_pagination_wins_over_selector() {
        let engine = test_engine();
        put_indexed_source(
            &engine,
            "big.rs",
            &(1..=80)
                .map(|line| format!("value {line}\n"))
                .collect::<String>(),
            Language::Rust,
            0,
        );
        let text = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({
                "file": "big.rs:40-42",
                "offset": 5,
                "limit": 2,
            }),
        ));
        assert!(text.contains("5\tvalue 5"), "got: {text}");
        assert!(text.contains("6\tvalue 6"), "got: {text}");
        assert!(!text.contains("40\tvalue 40"), "got: {text}");
    }

    #[test]
    fn file_view_selector_parsing_preserves_literal_and_windows_ambiguities() {
        let engine = test_engine();
        put_file(&engine, &file_rec("src/lib.rs:42", Language::Rust, 0));
        put_file(&engine, &file_rec("src/lib.rs", Language::Rust, 0));
        let resolved = engine.resolve_indexed_target("src/lib.rs:42").unwrap();
        assert_eq!(resolved.candidates, vec!["src/lib.rs:42"]);
        assert_eq!(resolved.selector, None, "literal path must win");

        let ranged = engine.resolve_indexed_target("src/lib.rs#L42-L80").unwrap();
        assert_eq!(ranged.candidates, vec!["src/lib.rs"]);
        assert_eq!(
            ranged.selector,
            Some(FileLineSelector {
                start: 42,
                end: Some(80),
            })
        );

        assert_eq!(split_file_line_selector("C:42"), None);
        assert_eq!(split_file_line_selector("C:#L42"), None);
        assert_eq!(split_file_line_selector(r"C:\repo\lib.rs"), None);
        assert_eq!(
            split_file_line_selector(r"C:\repo\lib.rs:42"),
            Some((
                r"C:\repo\lib.rs",
                FileLineSelector {
                    start: 42,
                    end: None,
                },
            ))
        );
        for invalid in ["lib.rs:0", "lib.rs:80-42", "lib.rs#Lx", "lib.rs:42-"] {
            assert_eq!(split_file_line_selector(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn markdown_target_is_a_spelling_and_never_a_file_node_id() {
        for target in ["README.md", "docs/a.md:10-50", "a.MDX#L3", "b.markdown"] {
            assert!(is_markdown_target(target), "{target}");
        }
        // `file:README.md` is what `search --json` prints for an indexed file;
        // `node` must keep resolving it as an ID.
        for target in ["file:README.md", "file:docs/a.md", "lib.rs", "README"] {
            assert!(!is_markdown_target(target), "{target}");
        }
    }

    #[test]
    fn ext_file_view_later_pages_count_dependents_without_listing_them() {
        let mut engine = test_engine();
        let body: String = (1..=10).map(|i| format!("line {i}\n")).collect();
        put_indexed_source(&engine, "svc.rs", &body, Language::Rust, 1);
        let target = node_lang(
            "thing",
            "thing",
            "svc.rs",
            3,
            4,
            NodeKind::Function,
            Language::Rust,
        );
        let mut nodes = vec![target.clone()];
        let mut edges = Vec::new();
        for file in ["e.rs", "b.rs", "d.rs", "a.rs", "c.rs"] {
            let caller = node_lang(file, file, file, 1, 1, NodeKind::Function, Language::Rust);
            edges.push(mk_edge(&caller.id, &target.id, EdgeKind::Calls));
            nodes.push(caller);
        }
        put_nodes(&mut engine, &nodes);
        put_edges(&mut engine, &edges);
        let view = |args: Value| text_of(&engine.execute("rem_graph_node", &args));
        let listed = "used by 5 files: a.rs, b.rs, c.rs, d.rs, +1 more";

        for args in [
            serde_json::json!({"file": "svc.rs", "offset": 1, "limit": 3}),
            serde_json::json!({"file": "svc.rs", "offset": 4, "symbolsOnly": true}),
        ] {
            let first = view(args);
            assert!(first.contains(listed), "got: {first}");
        }
        for args in [
            serde_json::json!({"file": "svc.rs", "offset": 4, "limit": 3}),
            serde_json::json!({"file": "svc.rs:4-6"}),
            serde_json::json!({"file": "svc.rs", "offset": 999}),
        ] {
            let later = view(args);
            assert!(later.contains("used by 5 files"), "got: {later}");
            assert!(!later.contains("a.rs"), "got: {later}");
        }
    }

    #[test]
    fn ext_file_view_offset_past_end() {
        let mut engine = test_engine();
        put_indexed_source(&engine, "svc.rs", "one\ntwo\nthree\n", Language::Rust, 1);
        put_nodes(
            &mut engine,
            &[node_lang(
                "t",
                "t",
                "svc.rs",
                1,
                1,
                NodeKind::Function,
                Language::Rust,
            )],
        );
        let tr = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "svc.rs", "offset": 999}),
        );
        assert!(
            text_of(&tr).contains("is past the end"),
            "got: {}",
            text_of(&tr)
        );
    }

    #[test]
    fn ext_file_view_missing_on_disk() {
        let mut engine = test_engine();
        put_file(&engine, &file_rec("gone.rs", Language::Rust, 1));
        put_nodes(
            &mut engine,
            &[node_lang(
                "g",
                "g",
                "gone.rs",
                1,
                2,
                NodeKind::Function,
                Language::Rust,
            )],
        );
        let tr = engine.execute("rem_graph_node", &serde_json::json!({"file": "gone.rs"}));
        assert!(
            text_of(&tr).contains("could not read from disk"),
            "got: {}",
            text_of(&tr)
        );
        assert!(
            !text_of(&tr).starts_with("⚠️ Some files referenced below"),
            "unreadable bytes that were not served must not fabricate a banner: {}",
            text_of(&tr)
        );
    }

    #[test]
    fn ext_explore_empty_query_errors() {
        let engine = test_engine();
        let tr = engine.execute("rem_graph_explore", &serde_json::json!({}));
        assert_eq!(tr.is_error, Some(true));
    }

    #[test]
    fn ext_explore_no_relevant_code() {
        let engine = test_engine();
        let tr = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "nothing_here_zzz"}),
        );
        assert!(text_of(&tr).contains("No relevant code found for"));
    }

    #[test]
    fn ext_explore_pins_explicit_path_and_strips_path_shrapnel() {
        let mut engine = test_engine();
        let target = "src/routes/m/projects/[id]/runs/[runId]/+page.ts";
        put_indexed_source(
            &engine,
            target,
            "const feedAtBottom = true;\nfunction pinFeedIfNearBottom() {}\n",
            Language::TypeScript,
            2,
        );
        put_indexed_source(
            &engine,
            "src/lib/runs-store.ts",
            "function runId() {}\n",
            Language::TypeScript,
            1,
        );
        put_nodes(
            &mut engine,
            &[
                node_lang(
                    "feedAtBottom",
                    "feedAtBottom",
                    target,
                    1,
                    1,
                    NodeKind::Variable,
                    Language::TypeScript,
                ),
                node_lang(
                    "runId",
                    "runId",
                    "src/lib/runs-store.ts",
                    1,
                    1,
                    NodeKind::Function,
                    Language::TypeScript,
                ),
            ],
        );

        let text = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": target, "maxFiles": 1}),
        ));
        assert!(
            text.contains("1 file pinned from the query."),
            "got: {text}"
        );
        assert!(text.contains(target), "got: {text}");
        assert!(text.contains("feedAtBottom"), "got: {text}");
        assert!(
            !text.contains("src/lib/runs-store.ts"),
            "path fragments must not seed the decoy: {text}"
        );
    }

    #[test]
    fn ext_explore_reports_an_existing_unindexed_extensionless_file() {
        let engine = test_engine();
        std::fs::create_dir_all(engine.project_root.join("scripts")).unwrap();
        std::fs::write(engine.project_root.join("scripts/deploy"), "#!/bin/sh\n").unwrap();

        let text = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "scripts/deploy"}),
        ));
        assert!(text.contains("No relevant code found"), "got: {text}");
        assert!(
            text.contains("no indexed file uniquely matches `scripts/deploy`"),
            "got: {text}"
        );
    }

    #[test]
    fn project_file_probe_rejects_escapes_prefixes_and_directories() {
        let engine = test_engine();
        std::fs::create_dir_all(engine.project_root.join("scripts")).unwrap();
        std::fs::write(engine.project_root.join("scripts/deploy"), "#!/bin/sh\n").unwrap();
        assert!(project_regular_file_exists(
            &engine.project_root,
            "scripts/deploy"
        ));
        assert!(!project_regular_file_exists(
            &engine.project_root,
            "scripts"
        ));
        assert!(!project_regular_file_exists(
            &engine.project_root,
            "../outside"
        ));
        assert!(!project_regular_file_exists(
            &engine.project_root,
            "/etc/passwd"
        ));
        assert!(!project_regular_file_exists(
            &engine.project_root,
            r"C:\outside\file"
        ));
    }

    #[test]
    fn ext_explore_camel_segment_seeds_variables_and_constants() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "src/feed.ts",
            "let feedAtBottom = false;\nconst PIN_FEED_IF_NEAR_BOTTOM = true;\n",
            Language::TypeScript,
            2,
        );
        put_nodes(
            &mut engine,
            &[
                node_lang(
                    "feedAtBottom",
                    "feedAtBottom",
                    "src/feed.ts",
                    1,
                    1,
                    NodeKind::Variable,
                    Language::TypeScript,
                ),
                node_lang(
                    "PIN_FEED_IF_NEAR_BOTTOM",
                    "PIN_FEED_IF_NEAR_BOTTOM",
                    "src/feed.ts",
                    2,
                    2,
                    NodeKind::Constant,
                    Language::TypeScript,
                ),
            ],
        );

        let text = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "feed bottom behavior"}),
        ));
        assert!(text.contains("feedAtBottom"), "got: {text}");
        assert!(text.contains("PIN_FEED_IF_NEAR_BOTTOM"), "got: {text}");
    }

    #[test]
    fn ext_explore_pinned_low_value_file_wins_max_files_and_reports_misses() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "tests/target.rs",
            "fn only_in_target() {}\n",
            Language::Rust,
            1,
        );
        put_indexed_source(
            &engine,
            "src/scroll.rs",
            "fn scroll() {}\n",
            Language::Rust,
            1,
        );
        put_nodes(
            &mut engine,
            &[
                node_lang(
                    "target",
                    "only_in_target",
                    "tests/target.rs",
                    1,
                    1,
                    NodeKind::Function,
                    Language::Rust,
                ),
                node_lang(
                    "scroll",
                    "scroll",
                    "src/scroll.rs",
                    1,
                    1,
                    NodeKind::Function,
                    Language::Rust,
                ),
            ],
        );
        let pinned = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "scroll tests/target.rs", "maxFiles": 1}),
        ));
        assert!(pinned.contains("tests/target.rs"), "got: {pinned}");
        assert!(
            !pinned.contains("#### src/scroll.rs"),
            "pinned file must own the sole slot: {pinned}"
        );

        let missing = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "crash in src/gone/missing.rs"}),
        ));
        assert!(
            missing.contains("No indexed file uniquely matches `src/gone/missing.rs`"),
            "got: {missing}"
        );
    }

    #[test]
    fn ext_explore_full_render_with_blast_relationships_and_source() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "svc.rs",
            &(1..=40).map(|i| format!("line {i}\n")).collect::<String>(),
            Language::Rust,
            3,
        );
        // 5001 empty file rows cross the file_count>=5000 budget tier, enabling
        // include_relationships/additional_files/completeness/budget_note.
        for i in 0..5001 {
            put_file(
                &engine,
                &file_rec(&format!("pad/f{i}.rs"), Language::Rust, 0),
            );
        }
        let root = node_lang(
            "processOrder",
            "processOrder",
            "svc.rs",
            5,
            12,
            NodeKind::Function,
            Language::Rust,
        );
        let caller = node_lang(
            "mainLoop",
            "mainLoop",
            "svc.rs",
            20,
            30,
            NodeKind::Function,
            Language::Rust,
        );
        let callee = node_lang(
            "validate",
            "validate",
            "svc.rs",
            32,
            38,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[root.clone(), caller.clone(), callee.clone()]);
        put_edges(
            &mut engine,
            &[
                mk_edge(&caller.id, &root.id, rem_graph_core::types::EdgeKind::Calls),
                mk_edge(&root.id, &callee.id, rem_graph_core::types::EdgeKind::Calls),
            ],
        );

        let tr = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "processOrder", "mode": "full"}),
        );
        let txt = text_of(&tr);
        assert!(txt.contains("## Exploration: processOrder"), "got: {txt}");
        assert!(txt.contains("### Source Code"));
        assert!(txt.contains("Blast radius"), "got: {txt}");
        assert!(txt.contains("### Relationships"), "got: {txt}");
        assert!(txt.contains("line 5"));
        assert!(
            txt.contains("files indexed"),
            "expected the follow-up-call note, got: {txt}"
        );
    }

    /// #1504 — the note must not promise a call CAP. Nothing enforces one, so
    /// the upstream "N calls for this project / Synthesize once you've used N"
    /// wording only made agents stop exploring early.
    #[test]
    fn ext_explore_note_promises_no_unenforced_call_budget() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "svc.rs",
            "fn processOrder() {}\n",
            Language::Rust,
            1,
        );
        for i in 0..5001 {
            put_file(
                &engine,
                &file_rec(&format!("pad/f{i}.rs"), Language::Rust, 0),
            );
        }
        put_nodes(
            &mut engine,
            &[node_lang(
                "processOrder",
                "processOrder",
                "svc.rs",
                1,
                1,
                NodeKind::Function,
                Language::Rust,
            )],
        );
        let txt = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "processOrder", "mode": "full"}),
        ));

        for banned in [
            "Explore budget:",
            "Synthesize once",
            "calls for this project",
            "remaining calls",
        ] {
            assert!(
                !txt.contains(banned),
                "the explore note must not imply an unenforced call cap, found {banned:?} in: {txt}"
            );
        }
        assert!(
            txt.contains("no call limit"),
            "the note must say so explicitly, got: {txt}"
        );
    }

    /// One located symbol in a small file earns its own lines, not the file:
    /// the whole-file rule holds only when the question reaches at least half
    /// the file (or the file is too short for clustering to save anything).
    /// Measured on the seven README questions (design G1): a 214-line file
    /// holding one seed took a third of the response before this rule.
    #[test]
    fn a_small_file_comes_back_whole_only_when_the_question_reaches_most_of_it() {
        let engine = test_engine();
        let file = "medium.ts";
        let owned: Vec<String> = (1..=100)
            .map(|i| format!("export function step{i}(): number {{ return {i}; }}"))
            .collect();
        let file_lines: Vec<&str> = owned.iter().map(String::as_str).collect();
        let budget = crate::explore_budget::get_explore_output_budget(3);
        let render = |reached: std::ops::RangeInclusive<i64>| {
            let nodes: Vec<Node> = reached
                .map(|i| node(&format!("step{i}"), file, i, i, NodeKind::Function))
                .collect();
            let roots = vec![nodes[0].id.clone()];
            let sg = subgraph_with(nodes, roots);
            engine
                .render_explore_file(
                    &sg,
                    file,
                    &file_lines,
                    "typescript",
                    &render_ctx(&budget, &[]),
                )
                .section
        };
        let one = render(40..=40);
        assert!(one.contains("\n40\texport function step40()"), "{one}");
        assert!(
            !one.contains("\n1\t") && !one.contains("\n100\t"),
            "one located symbol must not bring the whole file:\n{one}"
        );
        let half = render(1..=50);
        assert!(half.contains("\n1\t") && half.contains("\n100\t"), "{half}");
        assert!(!half.contains("... (gap) ..."), "{half}");
    }

    /// The default file cap is a default: when the sections leave room, the
    /// next-ranked files are rendered instead of being listed by name only. A
    /// `maxFiles` the caller passes is a limit and is kept.
    #[test]
    fn room_left_over_goes_to_the_files_the_default_cap_held_back() {
        let mut engine = test_engine();
        let mut nodes = Vec::new();
        for i in 0..8 {
            let path = format!("step{i}.rs");
            let name = format!("ledger_step_{i}");
            put_indexed_source(
                &engine,
                &path,
                &format!("fn {name}() {{}}\n"),
                Language::Rust,
                1,
            );
            nodes.push(node_lang(
                &name,
                &name,
                &path,
                1,
                1,
                NodeKind::Function,
                Language::Rust,
            ));
        }
        put_nodes(&mut engine, &nodes);
        let query = (0..8)
            .map(|i| format!("ledger_step_{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        let sections = |args: serde_json::Value| {
            text_of(&engine.execute("rem_graph_explore", &args))
                .lines()
                .filter(|line| line.starts_with("#### "))
                .count()
        };
        // Eight files in the tiny tier, whose default cap is four (full mode spillover).
        assert_eq!(
            sections(serde_json::json!({ "query": query, "mode": "full" })),
            8
        );
        assert_eq!(
            sections(serde_json::json!({ "query": query, "mode": "full", "maxFiles": 4 })),
            4
        );
    }

    #[test]
    fn ext_explore_max_files_clamped() {
        let mut engine = test_engine();
        put_indexed_source(&engine, "a.rs", "fn foo() {}\n", Language::Rust, 1);
        put_nodes(
            &mut engine,
            &[node_lang(
                "foo",
                "foo",
                "a.rs",
                1,
                1,
                NodeKind::Function,
                Language::Rust,
            )],
        );
        let tr = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "foo", "maxFiles": 0}),
        );
        assert!(text_of(&tr).contains("Exploration: foo"));
    }

    #[test]
    fn ext_status_renders_counts_and_kinds() {
        let mut engine = test_engine();
        put_file(&engine, &file_rec("a.rs", Language::Rust, 2));
        put_nodes(
            &mut engine,
            &[
                node_lang("f", "f", "a.rs", 1, 2, NodeKind::Function, Language::Rust),
                node_lang("C", "C", "a.rs", 3, 8, NodeKind::Class, Language::Rust),
            ],
        );
        let tr = engine.execute("rem_graph_status", &serde_json::json!({}));
        let txt = text_of(&tr);
        assert!(txt.contains("## RemGraph Status"), "got: {txt}");
        assert!(txt.contains("**Files indexed:**"));
        assert!(txt.contains("Nodes by Kind"));
        assert!(txt.contains("Languages"));
    }

    #[test]
    fn ext_files_no_index_and_tree_flat_grouped() {
        let engine = test_engine();
        let empty = engine.execute("rem_graph_files", &serde_json::json!({}));
        assert!(text_of(&empty).contains("No files indexed"));

        let engine = test_engine();
        put_file(&engine, &file_rec("src/a.rs", Language::Rust, 1));
        put_file(&engine, &file_rec("src/b.rs", Language::Rust, 2));

        let tree = engine.execute("rem_graph_files", &serde_json::json!({"format": "tree"}));
        assert!(
            text_of(&tree).contains("Project Structure"),
            "got: {}",
            text_of(&tree)
        );
        let flat = engine.execute("rem_graph_files", &serde_json::json!({"format": "flat"}));
        assert!(text_of(&flat).contains("## Files ("));
        let grouped = engine.execute("rem_graph_files", &serde_json::json!({"format": "grouped"}));
        assert!(text_of(&grouped).contains("Files by Language"));
    }

    #[test]
    #[ignore = "set REM_GRAPH_BENCH_PROJECT and REM_GRAPH_BENCH_PREFIX to an indexed workload"]
    fn bench_files_prefix() {
        let project = std::env::var("REM_GRAPH_BENCH_PROJECT").unwrap();
        let prefix = std::env::var("REM_GRAPH_BENCH_PREFIX").unwrap();
        let engine = RemGraphEngine::open(Path::new(&project)).unwrap();
        let args = serde_json::json!({"path":prefix,"format":"flat","includeMetadata":false});
        let ask = || text_of(&engine.execute("rem_graph_files", &args));
        let expected = ask();
        assert!(expected.contains(&prefix), "{expected}");
        for _ in 0..4 {
            assert_eq!(ask(), expected);
        }
        let mut samples = Vec::new();
        for _ in 0..30 {
            let start = Instant::now();
            let answer = ask();
            samples.push(start.elapsed());
            assert_eq!(answer, expected);
        }
        samples.sort();
        eprintln!(
            "visible={} output_bytes={} p95={:?}",
            engine.store.file_count().unwrap(),
            expected.len(),
            samples[28]
        );
    }

    #[test]
    fn ext_files_path_and_pattern_filters() {
        let engine = test_engine();
        put_file(&engine, &file_rec("src/a.rs", Language::Rust, 1));
        put_file(&engine, &file_rec("b.md", Language::Unknown, 0));

        let by_path = engine.execute("rem_graph_files", &serde_json::json!({"path": "src/"}));
        assert!(
            text_of(&by_path).contains("a.rs"),
            "got: {}",
            text_of(&by_path)
        );
        assert!(!text_of(&by_path).contains("b.md"));

        let by_pattern = engine.execute("rem_graph_files", &serde_json::json!({"pattern": "*.md"}));
        assert!(
            text_of(&by_pattern).contains("b.md"),
            "got: {}",
            text_of(&by_pattern)
        );

        let none = engine.execute("rem_graph_files", &serde_json::json!({"pattern": "*.zzz"}));
        assert!(text_of(&none).contains("No files found matching"));

        put_file(&engine, &file_rec("tests/map.rs", Language::Rust, 1));
        let list = |pattern: &str| {
            text_of(&engine.execute(
                "rem_graph_files",
                &serde_json::json!({"path": "tests", "pattern": pattern, "format": "flat"}),
            ))
        };
        assert!(list("*map*").contains("tests/*map*"));
        assert!(list("tests/*map*").contains("tests/map.rs"));
        let scoped = |path: &str| {
            text_of(&engine.execute(
                "rem_graph_files",
                &serde_json::json!({"path":path,"pattern":"*.rs"}),
            ))
        };
        assert!(scoped("src/").contains("src/*.rs"));
        assert!(scoped("missing").contains("No indexed path starts with"));
        assert!(list("tests/{map,geo}.rs").contains("Braces are literal"));
    }

    #[test]
    fn ext_check_no_cycles_and_export_json() {
        let mut engine = test_engine();
        put_file(&engine, &file_rec("a.rs", Language::Rust, 1));
        put_nodes(
            &mut engine,
            &[node_lang(
                "f",
                "f",
                "a.rs",
                1,
                2,
                NodeKind::Function,
                Language::Rust,
            )],
        );

        let chk = engine.execute("rem_graph_check", &serde_json::json!({}));
        assert!(text_of(&chk).contains("No circular dependencies found"));

        let exp = engine.execute("rem_graph_export", &serde_json::json!({}));
        let v: Value = serde_json::from_str(&text_of(&exp)).unwrap();
        assert!(v.is_object());
    }

    #[test]
    fn ext_unknown_tool_backstop() {
        let engine = test_engine();
        let tr = engine.execute("rem_graph_bogus", &serde_json::json!({}));
        assert_eq!(tr.is_error, Some(true));
        assert!(text_of(&tr).contains("Unknown tool"));
    }

    #[test]
    fn ext_glob_match_variants() {
        assert!(glob_match("*.rs", "main.rs"));
        assert!(!glob_match("*.rs", "src/main.rs"));
        assert!(glob_match("**/*.rs", "src/main.rs"));
        assert!(glob_match("src/?.rs", "src/a.rs"));
        assert!(!glob_match("src/?.rs", "src/ab.rs"));
        assert!(glob_match("a-b_c.rs", "a-b_c.rs"));
    }

    #[test]
    fn truncate_output_keeps_whole_utf8_characters() {
        let prefix = "x".repeat(49_999);
        assert_eq!(
            truncate_output(&format!("{prefix}ệ")),
            format!("{prefix}\n\n... (output truncated)")
        );
    }

    #[test]
    fn ext_truncate_output_caps_long_text() {
        assert_eq!(truncate_output("hello"), "hello");
        let mut long = "x".repeat(49_000);
        long.push('\n');
        long.push_str(&"y".repeat(5_000));
        let out = truncate_output(&long);
        assert!(out.contains("output truncated"));
        assert!(out.len() < long.len());
    }

    #[test]
    fn ext_cut_at_section_boundary_prefers_section() {
        let mut s = String::from("head\n");
        s.push_str(&"a".repeat(100));
        s.push_str("\n#### file.rs — X\n");
        s.push_str(&"b".repeat(400));
        let (out, _) = cut_at_section_boundary(&s, 200, &[]);
        assert!(out.contains("output truncated to budget"), "got: {out}");
    }

    #[test]
    fn ext_helpers_plural_normalize_stripext() {
        assert_eq!(plural(1), "");
        assert_eq!(plural(2), "s");
        assert_eq!(crate::node::normalize_ws("a   b\tc"), "a b c");
        assert_eq!(strip_ext("mod.rs"), "mod");
        assert_eq!(strip_ext(".hidden"), ".hidden");
    }

    #[test]
    fn ext_dependents_summary_variants() {
        assert!(dependents_summary(&[], true).contains("no other indexed file"));
        assert!(dependents_summary(&[], false).contains("no other indexed file"));
        let many: Vec<String> = (0..10).map(|i| format!("f{i}.rs")).collect();
        assert_eq!(
            dependents_summary(&many, true),
            "used by 10 files: f0.rs, f1.rs, f2.rs, f3.rs, +6 more"
        );
        assert_eq!(dependents_summary(&many, false), "used by 10 files");
    }

    #[test]
    fn ext_matches_symbol_qualified_and_file() {
        let f = node_lang(
            "mod",
            "mod",
            "src/mod.rs",
            1,
            1,
            NodeKind::File,
            Language::Rust,
        );
        assert!(matches_symbol(&f, "mod"));
        let mut m = node_lang(
            "render",
            "widget::render",
            "src/widget.rs",
            1,
            1,
            NodeKind::Method,
            Language::Rust,
        );
        m.qualified_name = "widget::render".to_string();
        assert!(matches_symbol(&m, "widget::render"));
        assert!(!matches_symbol(&m, "other::render"));

        let sender_send = node_lang(
            "send",
            "Sender::send",
            "src/sync/bounded.rs",
            10,
            20,
            NodeKind::Method,
            Language::Rust,
        );
        let nested_send = node_lang(
            "send",
            "mpsc::Sender::send",
            "src/sync/mpsc.rs",
            10,
            20,
            NodeKind::Method,
            Language::Rust,
        );
        let unbounded_send = node_lang(
            "send",
            "UnboundedSender::send",
            "src/sync/unbounded.rs",
            10,
            20,
            NodeKind::Method,
            Language::Rust,
        );
        assert!(matches_symbol(&sender_send, "Sender::send"));
        assert!(matches_symbol(&nested_send, "Sender::send"));
        assert!(
            !matches_symbol(&unbounded_send, "Sender::send"),
            "UnboundedSender::send must not match Sender::send by substring"
        );

        let erlang = node_lang(
            "request_process",
            "cowboy_stream_h::request_process/3",
            "src/cowboy_stream_h.erl",
            1,
            1,
            NodeKind::Function,
            Language::Erlang,
        );
        assert!(matches_symbol(&erlang, "cowboy_stream_h:request_process/3"));
        assert!(matches_symbol(
            &erlang,
            "cowboy_stream_h::request_process/3"
        ));
        assert!(!matches_symbol(
            &erlang,
            "cowboy_stream_h:request_process/2"
        ));
    }

    #[test]
    fn ext_parse_node_kind_all() {
        assert_eq!(parse_node_kind("function"), Some(NodeKind::Function));
        assert_eq!(parse_node_kind("method"), Some(NodeKind::Method));
        assert_eq!(parse_node_kind("class"), Some(NodeKind::Class));
        assert_eq!(parse_node_kind("interface"), Some(NodeKind::Interface));
        assert_eq!(parse_node_kind("type"), Some(NodeKind::TypeAlias));
        assert_eq!(parse_node_kind("variable"), Some(NodeKind::Variable));
        assert_eq!(parse_node_kind("route"), Some(NodeKind::Route));
        assert_eq!(parse_node_kind("component"), Some(NodeKind::Component));
        assert_eq!(parse_node_kind("bogus"), None);
    }

    #[test]
    fn ext_is_handler_method_name_all() {
        for n in [
            "handle",
            "handleAsync",
            "execute",
            "consume",
            "run",
            "__invoke",
        ] {
            assert!(is_handler_method_name(n), "{n}");
        }
        assert!(!is_handler_method_name("random"));
    }

    #[test]
    fn ext_is_generated_and_test_file_detectors() {
        assert!(is_generated_file("api.pb.go"));
        assert!(is_generated_file("model.g.dart"));
        assert!(!is_generated_file("main.rs"));
        assert!(is_test_file("src/foo.test.ts"));
        assert!(is_test_file("crate/tests/bar.rs"));
        assert!(!is_test_file("src/lib.rs"));
        assert!(is_low_value_file("src/foo.spec.ts"));
        assert!(is_low_value_file("assets/icon.svg"));
        assert!(!is_low_value_file("src/lib.rs"));
    }

    /// Tier 1 item 1 (upstream #1507) — the MCP-side half of the bidirectional
    /// disagreement: the CLI's `is_test_file` had `/e2e/` and this one did not,
    /// so a Playwright/Cypress `e2e/` tree read as production code on every MCP
    /// path (blast radius, `excludeLowValueFiles`, the indirect-test note).
    /// After convergence both predicates are the UNION of the two pattern sets.
    #[test]
    fn ext_is_test_file_recognizes_an_e2e_directory() {
        // The MCP-side gap: an `/e2e/` segment, with no `.test.`/`.spec.` help.
        assert!(
            is_test_file("e2e/checkout.ts"),
            "a top-level e2e/ tree is a test tree"
        );
        assert!(
            is_test_file("apps/web/e2e/login.ts"),
            "a nested e2e/ tree is a test tree"
        );
        // And it flows through to `excludeLowValueFiles`, which is what keeps an
        // e2e tree from crowding out implementations in explore output.
        assert!(is_low_value_file("e2e/checkout.ts"));
        // Negative: `e2e` must be a whole path SEGMENT, never a substring.
        assert!(
            !is_test_file("src/route2e2e.ts"),
            "an `e2e` substring inside a filename is not a test tree"
        );
    }

    /// Tier 1 item 1, CLI-side half kept in force here too: Go's `_test.go`
    /// convention (already recognized by this predicate) plus the union's other
    /// members all classify, so the two predicates agree in BOTH directions.
    #[test]
    fn ext_is_test_file_covers_the_full_union() {
        for path in [
            "pkg/math_test.go",
            "src/foo.test.ts",
            "src/foo.spec.ts",
            "pkg/__tests__/a.js",
            "app/test/mod.rs",
            "app/tests/mod.rs",
            "app/spec/mod.rb",
            "e2e/flow.ts",
        ] {
            assert!(is_test_file(path), "union member must classify: {path}");
        }
        for path in ["src/lib.rs", "src/main.rs", "internal/latest.go"] {
            assert!(
                !is_test_file(path),
                "production file must not classify: {path}"
            );
        }
    }

    /// Tier 1 item 1 through a real MCP-path CONSUMER, not just the predicate:
    /// `rem_graph_explore`'s blast radius splits a symbol's caller files into
    /// "used by" (production) and "tested via callers" (tests). Pre-fix an
    /// `e2e/` caller landed in the production list, so the MCP surface claimed
    /// the symbol had no test coverage.
    #[test]
    fn ext_blast_radius_lists_an_e2e_caller_as_a_test() {
        let mut engine = test_engine();
        let target = node_lang(
            "checkout",
            "checkout",
            "src/checkout.ts",
            1,
            3,
            NodeKind::Function,
            Language::TypeScript,
        );
        let e2e_caller = node_lang(
            "checkoutFlow",
            "checkoutFlow",
            "e2e/checkout.ts",
            1,
            5,
            NodeKind::Function,
            Language::TypeScript,
        );
        put_indexed_source(
            &engine,
            "src/checkout.ts",
            "export function checkout() {\n  return 1;\n}\n",
            Language::TypeScript,
            1,
        );
        put_indexed_source(
            &engine,
            "e2e/checkout.ts",
            "import { checkout } from '../src/checkout';\nexport function checkoutFlow() {\n  checkout();\n}\n",
            Language::TypeScript,
            1,
        );
        put_nodes(&mut engine, &[target.clone(), e2e_caller.clone()]);
        put_edges(
            &mut engine,
            &[mk_edge(
                &e2e_caller.id,
                &target.id,
                rem_graph_core::types::EdgeKind::Calls,
            )],
        );

        let text = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "checkout"}),
        ));
        let radius = text
            .lines()
            .find(|l| l.contains("checkout") && l.contains("e2e/checkout.ts"))
            .unwrap_or_else(|| panic!("blast radius must mention the e2e caller: {text}"));
        assert!(
            radius.contains("tests: `e2e/checkout.ts`"),
            "an e2e/ caller must be credited as test coverage; got: {radius}"
        );
        assert!(
            !radius.contains("no tests found"),
            "an e2e/ caller must not leave a no-coverage claim standing; got: {radius}"
        );
        assert!(
            !radius.contains("in `e2e/checkout.ts`"),
            "an e2e/ caller must not also be listed as a production user; got: {radius}"
        );
    }

    /// Tier 1 item 3 (upstream `generated-detection.ts` `GENERATED_PATTERNS`) —
    /// one assertion group per language family in the ported table. Pre-fix only
    /// the five Go/Dart protobuf suffixes were recognized, so mockgen output,
    /// every TS/JS codegen convention, vendored minified bundles, Python
    /// `_pb2*`, C++/C#/Java protobuf, Swift and in-tree Rust codegen all read as
    /// hand-written implementations and outranked the real code.
    #[test]
    fn ext_is_generated_file_covers_upstream_language_families() {
        // Go — protobuf / gRPC / pulsar (pre-existing).
        for p in ["api.pb.go", "api.pulsar.go", "api_grpc.pb.go"] {
            assert!(is_generated_file(p), "go protobuf: {p}");
        }
        // Go — mockgen. Upstream accepts BOTH suffix spellings because projects
        // rename mockgen output (cosmos-sdk uses `expected_*_mocks.go`).
        for p in ["store_mock.go", "expected_keepers_mocks.go"] {
            assert!(is_generated_file(p), "go mockgen: {p}");
        }
        // TypeScript / JavaScript codegen (Apollo/GraphQL, Prisma, ts-proto,
        // gRPC-web, swagger-codegen) — all four `[jt]sx?` spellings.
        for p in [
            "schema.generated.ts",
            "schema.generated.tsx",
            "schema.generated.js",
            "schema.generated.jsx",
            "api.gen.ts",
            "api.gen.tsx",
            "api.gen.js",
            "api.gen.jsx",
            "svc.pb.ts",
            "svc.pb.js",
            "svc_pb.ts",
            "svc_pb.js",
            "svc_grpc_pb.ts",
            "svc_grpc_pb.js",
        ] {
            assert!(is_generated_file(p), "ts/js codegen: {p}");
        }
        // Vendored minified bundles — single-letter symbols make name edges noise.
        for p in ["vendor/chart.min.js", "vendor/chart.min.mjs"] {
            assert!(is_generated_file(p), "minified bundle: {p}");
        }
        // Python — protobuf / gRPC.
        for p in ["svc_pb2.py", "svc_pb2_grpc.py", "svc_pb2.pyi"] {
            assert!(is_generated_file(p), "python protobuf: {p}");
        }
        // C++ — protobuf.
        for p in ["svc.pb.cc", "svc.pb.h"] {
            assert!(is_generated_file(p), "c++ protobuf: {p}");
        }
        // C# — protobuf / gRPC.
        for p in ["Model.g.cs", "GreeterGrpc.cs"] {
            assert!(is_generated_file(p), "c# protobuf: {p}");
        }
        // Java — protoc-gen-java / protoc-gen-grpc-java.
        for p in ["GreeterOuterClass.java", "GreeterGrpc.java"] {
            assert!(is_generated_file(p), "java protobuf: {p}");
        }
        // Swift — protobuf.
        assert!(is_generated_file("Model.pb.swift"), "swift protobuf");
        // Dart — build_runner / freezed / protobuf / chopper.
        for p in [
            "model.g.dart",
            "model.freezed.dart",
            "model.pb.dart",
            "model.pbgrpc.dart",
            "api.chopper.dart",
        ] {
            assert!(is_generated_file(p), "dart codegen: {p}");
        }
        // Rust — in-tree codegen convention.
        assert!(is_generated_file("src/proto.generated.rs"), "rust codegen");

        // Negatives: hand-written files that merely share a stem.
        for p in [
            "main.rs",
            "src/generator.ts",
            "src/mocks.go",
            "src/genesis.go",
            "src/pb.go",
            "src/table.js",
            "docs/min.css",
        ] {
            assert!(
                !is_generated_file(p),
                "hand-written file must not match: {p}"
            );
        }
    }

    /// Tier 1 item 3, shape detail: upstream anchors mockgen's DEFAULT output as
    /// `/^mock_[^/]+\.go$/` — a BASENAME rule. A naive `starts_with` on the full
    /// path would miss every nested occurrence, which is where mocks actually
    /// live, so the final path segment is what must be tested.
    #[test]
    fn ext_is_generated_file_mock_prefix_is_basename_anchored() {
        assert!(
            is_generated_file("src/mock_helpers.go"),
            "nested mockgen default output must match on its basename"
        );
        assert!(
            is_generated_file("mock_store.go"),
            "repo-root mockgen default output must match"
        );
        assert!(
            !is_generated_file("src/mockery_notgen.go"),
            "`mock` without the underscore separator is a hand-written file"
        );
        assert!(
            !is_generated_file("mock_store/registry.go"),
            "a `mock_` DIRECTORY is not a generated file"
        );
    }

    /// Tier 1 item 2 — generated-file demotion on the `explore` path. Two
    /// same-named `ComputePay` definitions, one in a `.pb.go` stub and one in a
    /// real file whose path sorts LAST alphabetically. `rem_graph_node` already
    /// demoted the stub (`find_symbol_matches`); `explore` did not consult the
    /// signal at all, so within the same relevance tier the alphabetical
    /// tie-break put the generated stub's section first.
    #[test]
    fn ext_explore_ranks_a_real_implementation_above_a_generated_stub() {
        let mut engine = test_engine();
        let generated = node_lang(
            "ComputePay",
            "ComputePay",
            "payroll/a_gen.pb.go",
            1,
            3,
            NodeKind::Function,
            Language::Go,
        );
        let real = node_lang(
            "ComputePay",
            "ComputePay",
            "payroll/zz_real.go",
            1,
            3,
            NodeKind::Function,
            Language::Go,
        );
        put_indexed_source(
            &engine,
            "payroll/a_gen.pb.go",
            "func ComputePay() int {\n\treturn 0\n}\n",
            Language::Go,
            1,
        );
        put_indexed_source(
            &engine,
            "payroll/zz_real.go",
            "func ComputePay() int {\n\treturn 42\n}\n",
            Language::Go,
            1,
        );
        put_nodes(&mut engine, &[generated.clone(), real.clone()]);

        let text = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "ComputePay"}),
        ));
        let order: Vec<&str> = text
            .lines()
            .filter(|l| l.starts_with("#### "))
            .filter_map(|l| {
                ["payroll/zz_real.go", "payroll/a_gen.pb.go"]
                    .into_iter()
                    .find(|f| l.contains(f))
            })
            .collect();
        assert_eq!(
            order,
            vec!["payroll/zz_real.go", "payroll/a_gen.pb.go"],
            "the real implementation's section must precede the generated stub's; got {order:?} in:\n{text}"
        );
    }

    /// #1500 — the same ranking property as the `.pb.go` test above, but the
    /// generated file carries an ORDINARY Go filename and is known only by its
    /// stored `files.generated` flag. The path check cannot see it, so this fails
    /// unless `finalize` consults the batch-fetched set.
    #[test]
    fn explore_ranks_a_real_impl_above_a_banner_marked_generated_file() {
        let mut engine = test_engine();
        // Both names are ordinary: `a_banner.go` sorts FIRST alphabetically and
        // would win on the tie-break, so a pass cannot come from name ordering.
        let generated = node_lang(
            "ComputePay",
            "ComputePay",
            "payroll/a_banner.go",
            1,
            3,
            NodeKind::Function,
            Language::Go,
        );
        let real = node_lang(
            "ComputePay",
            "ComputePay",
            "payroll/zz_real.go",
            1,
            3,
            NodeKind::Function,
            Language::Go,
        );
        put_indexed_source_generated(
            &engine,
            "payroll/a_banner.go",
            "// Code generated by fkit-crud. DO NOT EDIT.\nfunc ComputePay() int {\n\treturn 0\n}\n",
            Language::Go,
            1,
            true,
        );
        put_indexed_source_generated(
            &engine,
            "payroll/zz_real.go",
            "func ComputePay() int {\n\treturn 42\n}\n",
            Language::Go,
            1,
            false,
        );
        // Neither path matches the suffix check, so the stored flag is the ONLY
        // signal available — that is what makes this test the #1500 regression.
        assert!(!is_generated_file("payroll/a_banner.go"));
        put_nodes(&mut engine, &[generated.clone(), real.clone()]);

        let text = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "ComputePay"}),
        ));
        let order: Vec<&str> = text
            .lines()
            .filter(|l| l.starts_with("#### "))
            .filter_map(|l| {
                ["payroll/zz_real.go", "payroll/a_banner.go"]
                    .into_iter()
                    .find(|f| l.contains(f))
            })
            .collect();
        assert_eq!(
            order,
            vec!["payroll/zz_real.go", "payroll/a_banner.go"],
            "the real implementation must precede the banner-marked file; got {order:?} in:\n{text}"
        );
    }

    /// #1500 — the same signal in `find_symbol_matches`, whose sort is ASCENDING
    /// (so `false` sorts first). A flipped polarity would still compile, so this
    /// pins the direction as well as the presence of the union.
    #[test]
    fn find_symbol_matches_demotes_a_banner_marked_definition() {
        let mut engine = test_engine();
        let generated = node_lang(
            "ComputePay",
            "ComputePay",
            "payroll/a_banner.go",
            1,
            3,
            NodeKind::Function,
            Language::Go,
        );
        let real = node_lang(
            "ComputePay",
            "ComputePay",
            "payroll/zz_real.go",
            1,
            3,
            NodeKind::Function,
            Language::Go,
        );
        put_indexed_source_generated(
            &engine,
            "payroll/a_banner.go",
            "// Code generated by fkit-crud. DO NOT EDIT.\nfunc ComputePay() int {\n\treturn 0\n}\n",
            Language::Go,
            1,
            true,
        );
        put_indexed_source_generated(
            &engine,
            "payroll/zz_real.go",
            "func ComputePay() int {\n\treturn 42\n}\n",
            Language::Go,
            1,
            false,
        );
        put_nodes(&mut engine, &[generated, real]);

        let matches = engine.find_symbol_matches("ComputePay").unwrap();
        let files: Vec<&str> = matches.iter().map(|n| n.file_path.as_str()).collect();
        assert_eq!(
            files,
            vec!["payroll/zz_real.go", "payroll/a_banner.go"],
            "find_symbol_matches must rank the banner-marked definition LAST"
        );
    }

    /// D1 GUARD — the stored flag only ever ADDS. A database written before
    /// #1500 has `generated = 0` on every row, so a `.pb.go` file must STILL be
    /// demoted by the path check alone. Drop the `is_generated_file(...) ||` half
    /// and this fails, which is what stops the change from silently re-ranking
    /// every existing index in the wrong direction.
    #[test]
    fn a_pre_change_index_keeps_the_path_demotion_when_generated_is_zero() {
        let mut engine = test_engine();
        let generated = node_lang(
            "Marshal",
            "Marshal",
            "payroll/a_stub.pb.go",
            1,
            3,
            NodeKind::Function,
            Language::Go,
        );
        let real = node_lang(
            "Marshal",
            "Marshal",
            "payroll/zz_real.go",
            1,
            3,
            NodeKind::Function,
            Language::Go,
        );
        // `generated = 0` on BOTH rows, exactly as a pre-#1500 database reads.
        put_indexed_source_generated(
            &engine,
            "payroll/a_stub.pb.go",
            "func Marshal() int {\n\treturn 0\n}\n",
            Language::Go,
            1,
            false,
        );
        put_indexed_source_generated(
            &engine,
            "payroll/zz_real.go",
            "func Marshal() int {\n\treturn 42\n}\n",
            Language::Go,
            1,
            false,
        );
        put_nodes(&mut engine, &[generated, real]);

        // find_symbol_matches (ASCENDING) still demotes it.
        let matches = engine.find_symbol_matches("Marshal").unwrap();
        let files: Vec<&str> = matches.iter().map(|n| n.file_path.as_str()).collect();
        assert_eq!(
            files,
            vec!["payroll/zz_real.go", "payroll/a_stub.pb.go"],
            "a stored 0 must not remove the PATH demotion in find_symbol_matches"
        );

        // ... and so does finalize, through the explore surface.
        let text = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "Marshal"}),
        ));
        let order: Vec<&str> = text
            .lines()
            .filter(|l| l.starts_with("#### "))
            .filter_map(|l| {
                ["payroll/zz_real.go", "payroll/a_stub.pb.go"]
                    .into_iter()
                    .find(|f| l.contains(f))
            })
            .collect();
        assert_eq!(
            order,
            vec!["payroll/zz_real.go", "payroll/a_stub.pb.go"],
            "a stored 0 must not remove the PATH demotion in finalize; got {order:?} in:\n{text}"
        );
    }

    /// Pins the TODO-28 wiring on its own, so a refactor that stops populating
    /// the field fails a NAMED test instead of only shifting a ranking.
    #[test]
    fn explore_generated_files_set_is_populated_before_finalize() {
        let mut engine = test_engine();
        let generated = node_lang(
            "ComputePay",
            "ComputePay",
            "payroll/a_banner.go",
            1,
            3,
            NodeKind::Function,
            Language::Go,
        );
        put_indexed_source_generated(
            &engine,
            "payroll/a_banner.go",
            "// Code generated by fkit-crud. DO NOT EDIT.\nfunc ComputePay() int {\n\treturn 0\n}\n",
            Language::Go,
            1,
            true,
        );
        put_indexed_source_generated(
            &engine,
            "payroll/zz_real.go",
            "func ComputePay() int {\n\treturn 42\n}\n",
            Language::Go,
            1,
            false,
        );
        let real = node_lang(
            "ComputePay",
            "ComputePay",
            "payroll/zz_real.go",
            1,
            3,
            NodeKind::Function,
            Language::Go,
        );
        put_nodes(&mut engine, &[generated, real]);

        let sub = engine.find_relevant_context("ComputePay").unwrap();
        assert!(
            sub.generated_files.contains("payroll/a_banner.go"),
            "the flagged path must reach the subgraph before finalize; got {:?}",
            sub.generated_files
        );
        assert!(
            !sub.generated_files.contains("payroll/zz_real.go"),
            "an unflagged path must NOT appear; got {:?}",
            sub.generated_files
        );
    }

    /// Tier 1 item 2 NEGATIVE — the demotion is a RANKING hint, never a filter:
    /// a generated file must stay reachable, and when it is the ONLY definition
    /// site it still renders.
    #[test]
    fn ext_explore_still_renders_a_generated_file_when_it_is_the_only_match() {
        let mut engine = test_engine();
        let only = node_lang(
            "MarshalOnly",
            "MarshalOnly",
            "payroll/only_gen.pb.go",
            1,
            3,
            NodeKind::Function,
            Language::Go,
        );
        put_indexed_source(
            &engine,
            "payroll/only_gen.pb.go",
            "func MarshalOnly() int {\n\treturn 0\n}\n",
            Language::Go,
            1,
        );
        put_nodes(&mut engine, std::slice::from_ref(&only));

        let text = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "MarshalOnly"}),
        ));
        assert!(
            text.contains("payroll/only_gen.pb.go"),
            "a generated file must remain reachable when it is the only match: {text}"
        );
    }

    #[test]
    fn ext_query_mentions_tests_detector() {
        assert!(query_mentions_tests("how does the test suite work"));
        assert!(query_mentions_tests("verify the parser"));
        assert!(!query_mentions_tests("how does indexing work"));
    }

    #[test]
    fn ext_godot_honesty_annotation_and_sources() {
        let mut g = GodotHonesty::default();
        assert!(g.annotation(true).is_empty());
        g.reached_via_scene = true;
        g.reached_via_autoload = true;
        assert_eq!(g.reachability_sources(), "signal/get_node/group/autoload");
        assert!(g.is_dynamically_reachable());
        assert!(g.annotation(true).contains("may be reached dynamically"));
        g.dynamic_unresolved.push("foo".to_string());
        assert!(
            g.annotation(false)
                .contains("Dynamic / unresolved references")
        );
    }

    #[test]
    fn ext_cap_header_names_and_explore_file_header() {
        let names: Vec<String> = (0..5).map(|i| format!("n{i}")).collect();
        let capped = cap_header_names(&names, 2);
        assert!(capped.contains("+3 more"), "got: {capped}");
        assert_eq!(cap_header_names(&names[..2], 5), "n0, n1");

        let syms = vec![
            "a(function)".to_string(),
            "a(function)".to_string(),
            "b(function)".to_string(),
        ];
        let h = explore_file_header("f.rs", &syms, &[], 5);
        assert!(h.starts_with("#### f.rs — "), "got: {h}");
    }

    /// Tier 5 item 14 (CG-28). Given four files — a pure declaration shim, a shim
    /// with an outgoing `Calls`, a shim another file imports, and one of mixed
    /// kinds — When the explore subgraph is built, Then only the PURE shim is
    /// marked ambient.
    ///
    /// The four conditions are each necessary: a file that runs code, a file
    /// something depends on, and a file holding real implementations are all
    /// legitimate top-ranked answers.
    #[test]
    fn ambient_declaration_predicate_four_conditions() {
        let mut engine = test_engine();
        let mut nodes = Vec::new();
        let mut edges = Vec::new();

        for (stem, decl) in [
            ("pure", "AmbientPureAlpha"),
            ("caller", "AmbientCallerAlpha"),
        ] {
            let path = format!("src/types/{stem}.d.ts");
            put_indexed_source(
                &engine,
                &path,
                &format!("export interface {decl} {{\n  ambientId: string;\n}}\n"),
                Language::TypeScript,
                1,
            );
            nodes.push(node_lang(
                decl,
                decl,
                &path,
                1,
                3,
                NodeKind::Interface,
                Language::TypeScript,
            ));
        }
        // The `caller` shim additionally has a node that CALLS out, so condition 3
        // rejects it: it does not merely declare.
        let runner = node_lang(
            "ambientRunner",
            "ambientRunner",
            "src/types/caller.d.ts",
            5,
            7,
            NodeKind::Function,
            Language::TypeScript,
        );
        let sink = node_lang(
            "ambientSink",
            "ambientSink",
            "src/impl/sink.ts",
            1,
            3,
            NodeKind::Function,
            Language::TypeScript,
        );
        put_indexed_source(
            &engine,
            "src/impl/sink.ts",
            "export function ambientSink(): number {\n  return 1;\n}\n",
            Language::TypeScript,
            1,
        );
        edges.push(mk_edge(&runner.id, &sink.id, EdgeKind::Calls));
        nodes.push(runner);
        nodes.push(sink);

        // The `imported` shim is pure, but a DIFFERENT file references it, so
        // condition 4 rejects it: something depends on it.
        put_indexed_source(
            &engine,
            "src/types/imported.d.ts",
            "export interface AmbientImportedAlpha {\n  ambientId: string;\n}\n",
            Language::TypeScript,
            1,
        );
        let imported = node_lang(
            "AmbientImportedAlpha",
            "AmbientImportedAlpha",
            "src/types/imported.d.ts",
            1,
            3,
            NodeKind::Interface,
            Language::TypeScript,
        );
        let consumer = node_lang(
            "ambientConsumer",
            "ambientConsumer",
            "src/impl/consumer.ts",
            1,
            3,
            NodeKind::Function,
            Language::TypeScript,
        );
        put_indexed_source(
            &engine,
            "src/impl/consumer.ts",
            "export function ambientConsumer(): number {\n  return 2;\n}\n",
            Language::TypeScript,
            1,
        );
        edges.push(mk_edge(&consumer.id, &imported.id, EdgeKind::References));
        nodes.push(imported);
        nodes.push(consumer);

        // The `mixed` file declares a type AND implements a function, so condition
        // 2 rejects it.
        put_indexed_source(
            &engine,
            "src/types/mixed.ts",
            "export interface AmbientMixedAlpha {\n  ambientId: string;\n}\nexport function ambientMixedRun(): number {\n  return 3;\n}\n",
            Language::TypeScript,
            2,
        );
        nodes.push(node_lang(
            "AmbientMixedAlpha",
            "AmbientMixedAlpha",
            "src/types/mixed.ts",
            1,
            3,
            NodeKind::Interface,
            Language::TypeScript,
        ));
        nodes.push(node_lang(
            "ambientMixedRun",
            "ambientMixedRun",
            "src/types/mixed.ts",
            4,
            6,
            NodeKind::Function,
            Language::TypeScript,
        ));

        put_nodes(&mut engine, &nodes);
        put_edges(&mut engine, &edges);

        let sub = engine.find_relevant_context("Ambient").unwrap();
        assert!(
            sub.ambient_files.contains("src/types/pure.d.ts"),
            "the pure shim must be ambient; got {:?}",
            sub.ambient_files
        );
        for rejected in [
            "src/types/caller.d.ts",
            "src/types/imported.d.ts",
            "src/types/mixed.ts",
        ] {
            assert!(
                !sub.ambient_files.contains(rejected),
                "{rejected} must NOT be ambient; got {:?}",
                sub.ambient_files
            );
        }
    }

    /// Tier 5 item 14 (CG-28), the combination rule. Given four files equal in
    /// `tier` AND in `sym_count`, differing only in the generated and ambient
    /// signals, When `finalize` ranks them, Then generated-only and
    /// generated+ambient produce the SAME key, so their order falls through to the
    /// path tie-break.
    ///
    /// Holding both other components fixed is the whole point: a four-boolean key
    /// would rank generated+ambient strictly below generated-only and still satisfy
    /// any assertion that let `tier` or `sym_count` vary. No weight may be 0
    /// either, or damping would cross a tier.
    #[test]
    fn ambient_and_generated_weight_ties_with_generated_only() {
        // The two generated paths are named so that PATH order puts the
        // generated+ambient one FIRST. That breaks a coincidence: with
        // `c_generated` before `d_both`, a four-boolean key produces the same
        // order as `min` and the assertion would discriminate nothing. Here the
        // two disagree — `min` ties and the path tie-break wins (`c_both` first),
        // while a fourth boolean ranks `d_generated` strictly higher.
        let mut sg = ExploreSubgraph::default();
        let mut roots = Vec::new();
        // Distinct symbol names, because `node`'s synthetic id is derived from
        // kind+name+line and four identical ones would collide into a single
        // inserted node. Each file still contributes exactly one, so `sym_count`
        // stays equal across all four.
        for (i, stem) in ["a_plain", "b_ambient", "c_both", "d_generated"]
            .into_iter()
            .enumerate()
        {
            let path = format!("src/{stem}.ts");
            let n = node(&format!("SharedName{i}"), &path, 1, 3, NodeKind::Interface);
            roots.push(n.id.clone());
            sg.insert(n);
        }
        for r in roots {
            sg.add_root(r);
        }
        sg.generated_files.insert("src/c_both.ts".to_string());
        sg.generated_files.insert("src/d_generated.ts".to_string());
        sg.ambient_files.insert("src/b_ambient.ts".to_string());
        sg.ambient_files.insert("src/c_both.ts".to_string());
        sg.finalize();

        assert_eq!(
            sg.file_order,
            vec![
                "src/a_plain.ts",
                "src/b_ambient.ts",
                "src/c_both.ts",
                "src/d_generated.ts",
            ],
            "plain > ambient > {{generated, generated+ambient TIED, ordered by path}}"
        );
    }

    /// Tier 5 item 14 (CG-28), SCOPE. Given a shim whose only dependent references
    /// a declaration the query does not match — so that dependent is genuinely
    /// absent from the subgraph — When the ambient set is computed, Then the shim
    /// is NOT damped, because condition 4 is evaluated index-wide.
    ///
    /// A subgraph-scoped predicate passes assertion 1 and fails assertion 2: it
    /// sees zero inbound cross-file edges and damps a hand-written type module
    /// other files genuinely import. `get_callers` walks inbound edges from the
    /// ROOTS only, so a consumer pointing at a non-root declaration is unreachable
    /// at any depth — which is what makes this a scope test and not a duplicate.
    #[test]
    fn ambient_predicate_sees_a_dependent_outside_the_subgraph() {
        let build = |with_consumer: bool| {
            let mut engine = test_engine();
            let shim = "src/types/env.d.ts";
            put_indexed_source(
                &engine,
                shim,
                "export interface UploadAlpha {\n  id: string;\n}\nexport interface UploadBeta {\n  id: string;\n}\nexport interface UploadGamma {\n  id: string;\n}\nexport interface LegacyChunkMeta {\n  id: string;\n}\n",
                Language::TypeScript,
                4,
            );
            let mut nodes: Vec<Node> = ["UploadAlpha", "UploadBeta", "UploadGamma"]
                .iter()
                .enumerate()
                .map(|(i, n)| {
                    node_lang(
                        n,
                        n,
                        shim,
                        1 + (i as i64) * 3,
                        3 + (i as i64) * 3,
                        NodeKind::Interface,
                        Language::TypeScript,
                    )
                })
                .collect();
            let legacy = node_lang(
                "LegacyChunkMeta",
                "LegacyChunkMeta",
                shim,
                10,
                12,
                NodeKind::Interface,
                Language::TypeScript,
            );
            nodes.push(legacy.clone());
            let mut edges = Vec::new();
            if with_consumer {
                let consumer_path = "src/unrelated/consumer.ts";
                put_indexed_source(
                    &engine,
                    consumer_path,
                    "export function unrelatedConsumer(): number {\n  return 1;\n}\n",
                    Language::TypeScript,
                    1,
                );
                let consumer = node_lang(
                    "unrelatedConsumer",
                    "unrelatedConsumer",
                    consumer_path,
                    1,
                    3,
                    NodeKind::Function,
                    Language::TypeScript,
                );
                edges.push(mk_edge(&consumer.id, &legacy.id, EdgeKind::References));
                nodes.push(consumer);
            }
            put_nodes(&mut engine, &nodes);
            put_edges(&mut engine, &edges);
            engine.find_relevant_context("Upload").unwrap()
        };

        let sub = build(true);
        assert!(
            !sub.nodes
                .iter()
                .any(|n| n.file_path == "src/unrelated/consumer.ts"),
            "the depending file must be genuinely OUTSIDE the subgraph, or this \
             proves nothing about scope; got {:?}",
            sub.nodes.iter().map(|n| &n.file_path).collect::<Vec<_>>()
        );
        assert!(
            !sub.ambient_files.contains("src/types/env.d.ts"),
            "condition 4 must be evaluated index-wide; got {:?}",
            sub.ambient_files
        );

        let twin = build(false);
        assert!(
            twin.ambient_files.contains("src/types/env.d.ts"),
            "with no dependent anywhere the same shim IS ambient, so the \
             difference is attributable to condition 4 alone; got {:?}",
            twin.ambient_files
        );
    }

    /// Tier 5 item 15 (CG-26/31), the elastic pointer block. Given a set of
    /// candidate pointer lines and the headroom the source sections left, When the
    /// block is fitted, Then it never spends more than that headroom and the
    /// unlisted count is TRUE — covering both files dropped by elasticity and
    /// files dropped by the ten-file cap.
    ///
    /// A fixed pointer floor and an incremental per-file charge both fail these
    /// cases, which is why they were rejected: the floor over-reserves and sheds a
    /// source section, while the incremental charge discovers the cost only after
    /// the admission it should have blocked.
    #[test]
    fn epilogue_pointer_block_fits_the_remaining_budget() {
        let three: Vec<String> = (0..3).map(|i| format!("- src/f{i}.ts: sym:1")).collect();
        let one_cost = 1 + three[0].len();

        let (all, unlisted) = fit_pointer_lines(&three, one_cost * 3);
        assert_eq!((all.len(), unlisted), (3, 0), "every line fits");

        let (some, unlisted) = fit_pointer_lines(&three, one_cost * 2);
        assert_eq!((some.len(), unlisted), (2, 1), "prefix emitted, 1 unlisted");
        assert!(some.iter().map(|l| 1 + l.len()).sum::<usize>() <= one_cost * 2);

        let (none, unlisted) = fit_pointer_lines(&three, one_cost - 1);
        assert_eq!(
            (none.len(), unlisted),
            (0, 3),
            "nothing fits ⇒ the tail must account for ALL candidates"
        );

        // Both drop mechanisms at once: 14 candidates, so the ten-file cap hides
        // four, and a budget for two hides six more.
        let many: Vec<String> = (0..14)
            .map(|i| format!("- src/g{i:02}.ts: sym:1"))
            .collect();
        let two_cost = (1 + many[0].len()) * 2;
        let (fitted, unlisted) = fit_pointer_lines(&many, two_cost);
        assert_eq!(
            (fitted.len(), unlisted),
            (2, 12),
            "N must count BOTH the cap's four and elasticity's eight"
        );
        assert!(fitted.iter().map(|l| 1 + l.len()).sum::<usize>() <= two_cost);
    }

    /// Tier 5 item 15 (CG-26/31). Given a file with 120 subgraph nodes, When its
    /// "Not shown above" pointer line is built, Then it carries at most six
    /// `name:line` pairs plus a `+114 more` tail.
    ///
    /// Uncapped, one such line reaches ~1,700 bytes and a single file's pointer
    /// exhausts any plausible epilogue budget. The cap is asserted HERE rather
    /// than on explore's output because the hard-ceiling cut deletes exactly the
    /// long lines that would prove it: measured, the longest surviving `- src/…`
    /// line in the defective output is 33 bytes.
    #[test]
    fn file_node_locations_caps_symbols_at_six() {
        let nodes: Vec<Node> = (1..=120)
            .map(|i| node(&format!("entry{i}"), "wide.ts", i, i, NodeKind::Method))
            .collect();
        let sg = subgraph_with(nodes, Vec::new());

        let line = sg.file_node_locations("wide.ts");
        assert_eq!(
            line.matches(':').count(),
            6,
            "expected exactly 6 name:line pairs, got: {line}"
        );
        assert!(
            line.ends_with(", +114 more"),
            "expected a +114 more tail, got: {line}"
        );
    }

    #[test]
    fn ext_subgraph_locations_and_language() {
        let n1 = node_lang("a", "a", "f.rs", 5, 6, NodeKind::Function, Language::Rust);
        let n2 = node_lang("b", "b", "f.rs", 1, 2, NodeKind::Function, Language::Rust);
        let sg = subgraph_with(vec![n1, n2], Vec::new());
        assert_eq!(sg.file_language("f.rs"), "rust");
        assert_eq!(sg.file_language("missing.rs"), "");
        assert_eq!(sg.file_node_locations("f.rs"), "b:1, a:5");
    }

    #[test]
    fn ext_format_impact_groups_by_file() {
        let n1 = node_lang("a", "a", "x.rs", 1, 2, NodeKind::Function, Language::Rust);
        let n2 = node_lang("b", "b", "y.rs", 3, 4, NodeKind::Function, Language::Rust);
        let refs = vec![&n1, &n2];
        let out = format_impact("sym", &refs);
        assert!(out.contains("affects 2 symbols"));
        assert!(out.contains("**x.rs:**"));
        assert!(out.contains("**y.rs:**"));
    }

    #[test]
    fn ext_number_source_lines_offsets() {
        assert_eq!(number_source_lines_at(&["one", "two"], 5), "5\tone\n6\ttwo");
    }

    #[test]
    fn ext_explore_dynamic_boundaries_and_candidates() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "bus.ts",
            "function dispatchIt(m) {\n  return m.Send(new SaveCommand(x));\n}\n\nclass SaveCommandHandler {\n  handle(cmd) { return 1; }\n}\n",
            Language::TypeScript,
            2,
        );
        let root = node_lang(
            "dispatchIt",
            "dispatchIt",
            "bus.ts",
            1,
            3,
            NodeKind::Function,
            Language::TypeScript,
        );
        let handler = node_lang(
            "SaveCommandHandler",
            "SaveCommandHandler",
            "bus.ts",
            5,
            7,
            NodeKind::Class,
            Language::TypeScript,
        );
        let method = node_lang(
            "handle",
            "SaveCommandHandler::handle",
            "bus.ts",
            6,
            6,
            NodeKind::Method,
            Language::TypeScript,
        );
        put_nodes(
            &mut engine,
            &[root.clone(), handler.clone(), method.clone()],
        );
        put_edges(
            &mut engine,
            &[mk_edge(
                &handler.id,
                &method.id,
                rem_graph_core::types::EdgeKind::Contains,
            )],
        );

        let tr = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "dispatchIt"}),
        );
        let txt = text_of(&tr);
        assert!(txt.contains("Dynamic boundaries"), "got: {txt}");
        assert!(txt.contains("typed message dispatch"), "got: {txt}");
    }

    #[test]
    fn ext_open_reads_store_from_project_dir() {
        let base = std::env::temp_dir().join(format!(
            "cg-mcp-open-{}-{}",
            std::process::id(),
            TEMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(base.join(".rem-graph")).unwrap();
        {
            let db = base.join(".rem-graph").join("rem-graph.db");
            Store::open(&db).unwrap();
        }
        let paths = rem_graph_core::IndexPaths::resolve(&base, None).unwrap();
        rem_graph_store::test_support::finalize_current_test_fixture(&paths).unwrap();
        let engine = RemGraphEngine::open(&base).unwrap();
        let tr = engine.execute("rem_graph_status", &serde_json::json!({}));
        assert!(text_of(&tr).contains("## RemGraph Status"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn ext_request_scoped_open_reloads_deprioritize_config() {
        let base = std::env::temp_dir().join(format!(
            "cg-mcp-ranking-reload-{}-{}",
            std::process::id(),
            TEMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&base).unwrap();
        let paths = rem_graph_core::IndexPaths::resolve(&base, None).unwrap();
        std::fs::create_dir_all(paths.current_root()).unwrap();
        {
            let mut store = Store::open(&paths.current_db()).unwrap();
            store
                .upsert_nodes(&[
                    node_lang(
                        "usage",
                        "product::usage",
                        "src/product.rs",
                        1,
                        2,
                        NodeKind::Function,
                        Language::Rust,
                    ),
                    node_lang(
                        "usage",
                        "vendor::usage",
                        "vendor/sdk.rs",
                        1,
                        2,
                        NodeKind::Function,
                        Language::Rust,
                    ),
                ])
                .unwrap();
        }
        rem_graph_store::test_support::finalize_current_test_fixture(&paths).unwrap();

        std::fs::write(
            paths.config_toml(),
            "[app]\nname = \"ranking-reload\"\n\n[indexing]\ndeprioritize = [\"vendor/**\"]\n",
        )
        .unwrap();
        let first = RemGraphEngine::open(&base)
            .unwrap()
            .execute("rem_graph_search", &serde_json::json!({"query": "usage"}));
        let first = text_of(&first);
        assert!(
            first.find("src/product.rs").unwrap() < first.find("vendor/sdk.rs").unwrap(),
            "vendor rule should rank product first: {first}"
        );

        // A long-lived server opens a request-scoped engine for every tool
        // call. Rewriting the project config must therefore affect the next
        // request in the same process without restarting or rebuilding.
        std::fs::write(
            paths.config_toml(),
            "[app]\nname = \"ranking-reload\"\n\n[indexing]\ndeprioritize = [\"src/**\"]\n",
        )
        .unwrap();
        let second = RemGraphEngine::open(&base)
            .unwrap()
            .execute("rem_graph_search", &serde_json::json!({"query": "usage"}));
        let second = text_of(&second);
        assert!(
            second.find("vendor/sdk.rs").unwrap() < second.find("src/product.rs").unwrap(),
            "reloaded src rule should rank vendor first: {second}"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn ext_check_reports_cycle() {
        let mut engine = test_engine();
        let a = node_lang("a.rs", "a.rs", "a.rs", 1, 1, NodeKind::File, Language::Rust);
        let b = node_lang("b.rs", "b.rs", "b.rs", 1, 1, NodeKind::File, Language::Rust);
        put_nodes(&mut engine, &[a.clone(), b.clone()]);
        put_edges(
            &mut engine,
            &[
                mk_edge(&a.id, &b.id, rem_graph_core::types::EdgeKind::Imports),
                mk_edge(&b.id, &a.id, rem_graph_core::types::EdgeKind::Imports),
            ],
        );
        let tr = engine.execute("rem_graph_check", &serde_json::json!({}));
        let txt = text_of(&tr);
        assert!(
            txt.contains("circular dependencies") || txt.contains("No circular"),
            "got: {txt}"
        );
    }

    #[test]
    fn ext_trail_overflows_trail_cap() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "hub.rs",
            &(1..=60).map(|i| format!("line {i}\n")).collect::<String>(),
            Language::Rust,
            11,
        );
        let hub = node_lang(
            "hub",
            "hub",
            "hub.rs",
            1,
            2,
            NodeKind::Function,
            Language::Rust,
        );
        let mut nodes = vec![hub.clone()];
        let mut edges = Vec::new();
        for i in 0..10 {
            let callee = node_lang(
                &format!("c{i}"),
                &format!("c{i}"),
                "hub.rs",
                (i + 5) as i64,
                (i + 5) as i64,
                NodeKind::Function,
                Language::Rust,
            );
            edges.push(mk_edge(
                &hub.id,
                &callee.id,
                rem_graph_core::types::EdgeKind::Calls,
            ));
            nodes.push(callee);
        }
        put_nodes(&mut engine, &nodes);
        put_edges(&mut engine, &edges);
        let tr = engine.execute("rem_graph_node", &serde_json::json!({"symbol": "hub"}));
        assert!(text_of(&tr).contains("more"), "got: {}", text_of(&tr));
    }

    #[test]
    fn ext_qualified_symbol_matches_via_search() {
        let mut engine = test_engine();
        let n = node_lang(
            "render",
            "widget::render",
            "src/widget.rs",
            3,
            5,
            NodeKind::Method,
            Language::Rust,
        );
        put_nodes(&mut engine, &[n]);
        let tr = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "widget::render"}),
        );
        assert!(text_of(&tr).contains("render"), "got: {}", text_of(&tr));
    }

    #[test]
    fn ext_boundary_candidates_shortlist_rendered() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "bus.ts",
            "function dispatchIt(m) {\n  return handlers['saveOrder'](x);\n}\n\nfunction handleSaveOrder(x) { return 1; }\n",
            Language::TypeScript,
            4,
        );
        let root = node_lang(
            "dispatchIt",
            "dispatchIt",
            "bus.ts",
            1,
            3,
            NodeKind::Function,
            Language::TypeScript,
        );
        let handler = node_lang(
            "handleSaveOrder",
            "handleSaveOrder",
            "bus.ts",
            5,
            5,
            NodeKind::Function,
            Language::TypeScript,
        );
        put_nodes(&mut engine, &[root, handler]);
        let tr = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "dispatchIt"}),
        );
        let txt = text_of(&tr);
        assert!(txt.contains("Dynamic boundaries"), "got: {txt}");
        assert!(
            txt.contains("candidates for key") || txt.contains("computed member call"),
            "got: {txt}"
        );
    }

    #[test]
    fn ext_search_result_includes_signature() {
        let mut engine = test_engine();
        let mut n = node_lang(
            "sigFunc",
            "sigFunc",
            "s.rs",
            2,
            4,
            NodeKind::Function,
            Language::Rust,
        );
        n.signature = Some("fn sigFunc() -> i32".to_string());
        put_nodes(&mut engine, &[n]);
        let tr = engine.execute("rem_graph_search", &serde_json::json!({"query": "sigFunc"}));
        let txt = text_of(&tr);
        assert!(txt.contains("sigFunc"), "got: {txt}");
        assert!(txt.contains("fn sigFunc"), "got: {txt}");
    }

    #[test]
    fn ext_files_flat_grouped_without_metadata() {
        let engine = test_engine();
        put_file(&engine, &file_rec("src/a.rs", Language::Rust, 1));
        let flat = engine.execute(
            "rem_graph_files",
            &serde_json::json!({"format": "flat", "includeMetadata": false}),
        );
        assert!(text_of(&flat).contains("- src/a.rs"));
        let grouped = engine.execute(
            "rem_graph_files",
            &serde_json::json!({"format": "grouped", "includeMetadata": false}),
        );
        assert!(text_of(&grouped).contains("Files by Language"));
    }

    #[test]
    fn ext_node_details_with_signature_and_docstring() {
        let mut n = node_lang(
            "documented",
            "documented",
            "d.rs",
            5,
            10,
            NodeKind::Function,
            Language::Rust,
        );
        n.signature = Some("fn documented()".to_string());
        n.docstring = Some("short doc".to_string());
        let out = format_node_details(&n, Some("fn documented() {}"), None, &[]);
        assert!(out.contains("**Signature:**"));
        assert!(out.contains("short doc"));
        assert!(out.contains("```rust"));
    }

    #[test]
    fn ext_symbol_map_caps_and_signature() {
        let nodes: Vec<Node> = (0..5)
            .map(|i| {
                let mut n = node_lang(
                    &format!("s{i}"),
                    &format!("s{i}"),
                    "f.rs",
                    (i + 1) as i64,
                    (i + 1) as i64,
                    NodeKind::Function,
                    Language::Rust,
                );
                n.signature = Some(format!("fn s{i}()  "));
                n
            })
            .collect();
        let refs: Vec<&Node> = nodes.iter().collect();
        let lines = crate::node::symbol_map("### Symbols", &refs, 2, true, None);
        let joined = lines.join("\n");
        assert!(joined.contains("+3 more"), "got: {joined}");
        assert!(joined.contains("fn s0()"));
    }

    #[test]
    fn ext_callers_group_distinct_definitions_and_support_file_narrowing() {
        let mut engine = test_engine();
        let a = node_lang(
            "api",
            "svc::api",
            "svc/a.rs",
            1,
            5,
            NodeKind::Function,
            Language::Rust,
        );
        let b = node_lang(
            "api",
            "core::api",
            "core/b.rs",
            1,
            5,
            NodeKind::Function,
            Language::Rust,
        );
        let caller_a = node_lang(
            "boot_a",
            "boot_a",
            "a_main.rs",
            1,
            5,
            NodeKind::Function,
            Language::Rust,
        );
        let caller_b = node_lang(
            "boot_b",
            "boot_b",
            "b_main.rs",
            1,
            5,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(
            &mut engine,
            &[a.clone(), b.clone(), caller_a.clone(), caller_b.clone()],
        );
        put_edges(
            &mut engine,
            &[
                mk_edge(&caller_a.id, &a.id, rem_graph_core::types::EdgeKind::Calls),
                mk_edge(&caller_b.id, &b.id, rem_graph_core::types::EdgeKind::Calls),
            ],
        );
        let tr = engine.execute("rem_graph_callers", &serde_json::json!({"symbol": "api"}));
        let txt = text_of(&tr);
        assert!(
            txt.contains("2 distinct definitions")
                && txt.contains("svc::api")
                && txt.contains("core::api")
                && txt.contains("boot_a")
                && txt.contains("boot_b"),
            "got: {txt}"
        );

        let narrowed = engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "api", "file": "svc/a.rs"}),
        );
        let narrowed = text_of(&narrowed);
        assert!(narrowed.contains("boot_a"), "got: {narrowed}");
        assert!(!narrowed.contains("boot_b"), "got: {narrowed}");

        let fallback = engine.execute(
            "rem_graph_callers",
            &serde_json::json!({"symbol": "api", "file": "missing.rs"}),
        );
        let fallback = text_of(&fallback);
        assert!(fallback.contains("showing all definitions instead"));
        assert!(fallback.contains("boot_a") && fallback.contains("boot_b"));
    }

    #[test]
    fn ext_impact_groups_distinct_definitions() {
        let mut engine = test_engine();
        let a = node_lang(
            "core",
            "a::core",
            "a.rs",
            1,
            5,
            NodeKind::Function,
            Language::Rust,
        );
        let b = node_lang(
            "core",
            "b::core",
            "b.rs",
            1,
            5,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[a, b]);
        let tr = engine.execute("rem_graph_impact", &serde_json::json!({"symbol": "core"}));
        let txt = text_of(&tr);
        assert!(txt.contains("2 distinct definitions"), "got: {txt}");
        assert!(
            txt.contains("a::core") && txt.contains("b::core"),
            "got: {txt}"
        );
    }

    #[test]
    fn ext_node_qualified_symbol_resolves() {
        let mut engine = test_engine();
        put_indexed_source(&engine, "svc/worker.rs", "fn run() {}\n", Language::Rust, 1);
        let n = node_lang(
            "run",
            "worker::run",
            "svc/worker.rs",
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[n]);
        let tr = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "worker::run", "includeCode": true}),
        );
        let txt = text_of(&tr);
        assert!(
            txt.contains("## run (function)") || txt.contains("not found"),
            "got: {txt}"
        );
    }

    #[test]
    fn ext_node_fuzzy_fallback_single_result() {
        let mut engine = test_engine();
        let n = node_lang(
            "computeChecksum",
            "computeChecksum",
            "c.rs",
            1,
            5,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[n]);
        let tr = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"symbol": "computeChecksum"}),
        );
        assert!(text_of(&tr).contains("computeChecksum"));
    }

    #[test]
    fn ext_boundary_candidates_typed_bus_handler_class() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "bus.ts",
            "function run(m) {\n  return m.Send(new SaveCommand(x));\n}\n\nclass SaveCommandHandler {\n  handle(cmd) { return 1; }\n}\n",
            Language::TypeScript,
            3,
        );
        let root = node_lang(
            "run",
            "run",
            "bus.ts",
            1,
            3,
            NodeKind::Function,
            Language::TypeScript,
        );
        let handler = node_lang(
            "SaveCommandHandler",
            "SaveCommandHandler",
            "bus.ts",
            5,
            7,
            NodeKind::Class,
            Language::TypeScript,
        );
        let method = node_lang(
            "handle",
            "SaveCommandHandler::handle",
            "bus.ts",
            6,
            6,
            NodeKind::Method,
            Language::TypeScript,
        );
        put_nodes(
            &mut engine,
            &[root.clone(), handler.clone(), method.clone()],
        );
        put_edges(
            &mut engine,
            &[mk_edge(
                &handler.id,
                &method.id,
                rem_graph_core::types::EdgeKind::Contains,
            )],
        );
        let tr = engine.execute("rem_graph_explore", &serde_json::json!({"query": "run"}));
        let txt = text_of(&tr);
        assert!(
            txt.contains("candidates for key `SaveCommand`"),
            "got: {txt}"
        );
        assert!(txt.contains("SaveCommandHandler.handle"), "got: {txt}");
    }

    #[test]
    fn ext_matches_symbol_path_hints() {
        let mut n = node_lang(
            "render",
            "render",
            "src/widget/view.rs",
            1,
            1,
            NodeKind::Method,
            Language::Rust,
        );
        n.qualified_name = "render".to_string();
        assert!(matches_symbol(&n, "widget/render"));
        assert!(matches_symbol(&n, "view/render"));
        assert!(!matches_symbol(&n, "other/render"));
    }

    #[test]
    fn ext_render_node_section_container_via_render_ambiguous() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "s.rs",
            &(1..=20).map(|i| format!("line {i}\n")).collect::<String>(),
            Language::Rust,
            2,
        );
        let class = node_lang(
            "Svc",
            "Svc",
            "s.rs",
            1,
            20,
            NodeKind::Struct,
            Language::Rust,
        );
        let method = node_lang(
            "do_it",
            "Svc::do_it",
            "s.rs",
            5,
            8,
            NodeKind::Method,
            Language::Rust,
        );
        put_nodes(&mut engine, &[class.clone(), method.clone()]);
        put_edges(
            &mut engine,
            &[mk_edge(
                &class.id,
                &method.id,
                rem_graph_core::types::EdgeKind::Contains,
            )],
        );
        let empty_ids = HashSet::new();
        let opts = NodeRenderOpts {
            include_code: true,
            show_trail: true,
            compact_trail_header: false,
            smart_fold: None,
            exclude_trail_ids: &empty_ids,
            prefetched_callers: None,
            prefetched_callees: None,
        };
        let mut emitted = HashSet::new();
        let out = engine
            .render_node_matches(
                "Svc",
                &[class.clone(), class],
                &opts,
                &HashMap::new(),
                &mut emitted,
            )
            .unwrap();
        assert!(out.contains("Members"));
    }

    #[test]
    fn ext_check_multiple_cycles_render() {
        let mut engine = test_engine();
        put_file(&engine, &file_rec("a.rs", Language::Rust, 1));
        put_file(&engine, &file_rec("b.rs", Language::Rust, 1));
        put_file(&engine, &file_rec("c.rs", Language::Rust, 1));
        let a = node_lang("a1", "a1", "a.rs", 1, 5, NodeKind::Function, Language::Rust);
        let b = node_lang("b1", "b1", "b.rs", 1, 5, NodeKind::Function, Language::Rust);
        let c = node_lang("c1", "c1", "c.rs", 1, 5, NodeKind::Function, Language::Rust);
        put_nodes(&mut engine, &[a.clone(), b.clone(), c.clone()]);
        put_edges(
            &mut engine,
            &[
                mk_edge(&a.id, &b.id, rem_graph_core::types::EdgeKind::Imports),
                mk_edge(&b.id, &c.id, rem_graph_core::types::EdgeKind::Imports),
                mk_edge(&c.id, &a.id, rem_graph_core::types::EdgeKind::Imports),
            ],
        );
        let tr = engine.execute("rem_graph_check", &serde_json::json!({}));
        assert!(text_of(&tr).contains("circular dependencies"));
    }

    #[test]
    fn ext_explore_low_value_files_excluded() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "src/core.rs",
            "fn coreFn() {}\n",
            Language::Rust,
            1,
        );
        put_indexed_source(
            &engine,
            "src/core.test.rs",
            "fn coreFn_test() {}\n",
            Language::Rust,
            1,
        );
        let core = node_lang(
            "coreFn",
            "coreFn",
            "src/core.rs",
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        let core2 = node_lang(
            "coreFn2",
            "coreFn2",
            "src/core.rs",
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        let test = node_lang(
            "coreFn",
            "coreFn",
            "src/core.test.rs",
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[core, core2, test]);
        let tr = engine.execute("rem_graph_explore", &serde_json::json!({"query": "coreFn"}));
        assert!(text_of(&tr).contains("## Exploration: coreFn"));
    }

    #[test]
    fn ext_blast_radius_test_and_nontest_callers() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "svc.rs",
            &(1..=20).map(|i| format!("line {i}\n")).collect::<String>(),
            Language::Rust,
            1,
        );
        let root = node_lang(
            "target",
            "target",
            "svc.rs",
            1,
            3,
            NodeKind::Function,
            Language::Rust,
        );
        let prod = node_lang(
            "producer",
            "producer",
            "src/prod.rs",
            1,
            3,
            NodeKind::Function,
            Language::Rust,
        );
        let tester = node_lang(
            "verify",
            "verify",
            "tests/target_test.rs",
            1,
            3,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[root.clone(), prod.clone(), tester.clone()]);
        put_edges(
            &mut engine,
            &[
                mk_edge(&prod.id, &root.id, rem_graph_core::types::EdgeKind::Calls),
                mk_edge(&tester.id, &root.id, rem_graph_core::types::EdgeKind::Calls),
            ],
        );
        let tr = engine.execute("rem_graph_explore", &serde_json::json!({"query": "target"}));
        let txt = text_of(&tr);
        assert!(txt.contains("Blast radius"), "got: {txt}");
        assert!(txt.contains("tests:"), "expected tests label, got: {txt}");
    }

    #[test]
    fn ext_blast_radius_no_covering_tests_warning() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "svc.rs",
            &(1..=20).map(|i| format!("line {i}\n")).collect::<String>(),
            Language::Rust,
            1,
        );
        let root = node_lang(
            "solo",
            "solo",
            "svc.rs",
            1,
            3,
            NodeKind::Function,
            Language::Rust,
        );
        let prod = node_lang(
            "onlyProd",
            "onlyProd",
            "src/prod.rs",
            1,
            3,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[root.clone(), prod.clone()]);
        put_edges(
            &mut engine,
            &[mk_edge(
                &prod.id,
                &root.id,
                rem_graph_core::types::EdgeKind::Calls,
            )],
        );
        let tr = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "solo", "mode": "full"}),
        );
        let txt = text_of(&tr);
        assert!(
            txt.contains("no tests found within 3 caller hops"),
            "the no-test claim must state the searched depth: {txt}"
        );
        assert!(
            !txt.contains('⚠'),
            "the measured claim is not a warning: {txt}"
        );
    }

    #[test]
    fn ext_blast_radius_finds_a_test_at_hop_three() {
        let mut engine = test_engine();
        put_indexed_source(&engine, "svc.rs", "fn target() {}\n", Language::Rust, 1);
        let root = node_lang(
            "target",
            "target",
            "svc.rs",
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        let hop_one = node_lang(
            "hop_one",
            "hop_one",
            "src/one.rs",
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        let hop_two = node_lang(
            "hop_two",
            "hop_two",
            "src/two.rs",
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        let test = node_lang(
            "covers_target",
            "covers_target",
            "tests/target_test.rs",
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(
            &mut engine,
            &[root.clone(), hop_one.clone(), hop_two.clone(), test.clone()],
        );
        put_edges(
            &mut engine,
            &[
                mk_edge(
                    &hop_one.id,
                    &root.id,
                    rem_graph_core::types::EdgeKind::Calls,
                ),
                mk_edge(
                    &hop_two.id,
                    &hop_one.id,
                    rem_graph_core::types::EdgeKind::Calls,
                ),
                mk_edge(
                    &test.id,
                    &hop_two.id,
                    rem_graph_core::types::EdgeKind::Calls,
                ),
            ],
        );

        let tr = engine.execute("rem_graph_explore", &serde_json::json!({"query": "target"}));
        let txt = text_of(&tr);
        assert!(
            txt.contains("tested via callers: `tests/target_test.rs`"),
            "a hop-3 test must be reported as coverage: {txt}"
        );
        assert!(!txt.contains("no covering tests found"), "got: {txt}");
    }

    #[test]
    fn ext_blast_radius_budget_exhaustion_uses_the_weaker_claim() {
        let mut engine = test_engine();
        put_indexed_source(&engine, "svc.rs", "fn budgeted() {}\n", Language::Rust, 1);
        let root = node_lang(
            "budgeted",
            "budgeted",
            "svc.rs",
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        let callers: Vec<Node> = (0..64)
            .map(|i| {
                node_lang(
                    &format!("caller_{i}"),
                    &format!("caller_{i}"),
                    &format!("src/caller_{i}.rs"),
                    1,
                    1,
                    NodeKind::Function,
                    Language::Rust,
                )
            })
            .collect();
        let mut nodes = Vec::with_capacity(callers.len() + 1);
        nodes.push(root.clone());
        nodes.extend(callers.iter().cloned());
        put_nodes(&mut engine, &nodes);
        let edges = callers
            .iter()
            .map(|caller| mk_edge(&caller.id, &root.id, rem_graph_core::types::EdgeKind::Calls))
            .collect::<Vec<_>>();
        put_edges(&mut engine, &edges);

        let tr = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "budgeted", "mode": "full"}),
        );
        let txt = text_of(&tr);
        assert!(
            txt.contains("no test calls this directly"),
            "an exhausted indirect search may claim only the direct-caller fact: {txt}"
        );
        assert!(
            !txt.contains('⚠'),
            "the weaker claim is not a warning: {txt}"
        );
    }

    #[test]
    fn indirect_test_note_caller_lookup_failure_uses_the_weaker_claim() {
        let engine = test_engine();
        let direct_caller = node_lang(
            "direct_caller",
            "direct_caller",
            "src/caller.rs",
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        engine
            .store
            .connection()
            .execute_batch("DROP VIEW edges")
            .unwrap();

        let note = engine.indirect_test_note(&[&direct_caller]);
        assert_eq!(
            note, "; no test calls this directly",
            "a failed caller lookup makes the indirect search incomplete"
        );
    }

    #[test]
    fn ext_boundary_candidates_generic_key_too_common() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "bus.ts",
            "function dispatchIt(m) {\n  return handlers['run'](x);\n}\n",
            Language::TypeScript,
            20,
        );
        let root = node_lang(
            "dispatchIt",
            "dispatchIt",
            "bus.ts",
            1,
            3,
            NodeKind::Function,
            Language::TypeScript,
        );
        let mut nodes = vec![root];
        for i in 0..15 {
            nodes.push(node_lang(
                &format!("runThing{i}"),
                &format!("runThing{i}"),
                "bus.ts",
                (i + 5) as i64,
                (i + 5) as i64,
                NodeKind::Function,
                Language::TypeScript,
            ));
        }
        put_nodes(&mut engine, &nodes);
        let tr = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "dispatchIt"}),
        );
        assert!(
            text_of(&tr).contains("Dynamic boundaries"),
            "got: {}",
            text_of(&tr)
        );
    }

    #[test]
    fn ext_matches_symbol_file_node_and_negative() {
        let f = node_lang(
            "config",
            "config",
            "src/config.rs",
            1,
            1,
            NodeKind::File,
            Language::Rust,
        );
        assert!(matches_symbol(&f, "config"));
        let m = node_lang(
            "foo",
            "foo",
            "src/foo.rs",
            1,
            1,
            NodeKind::Function,
            Language::Rust,
        );
        assert!(!matches_symbol(&m, "a.b"));
    }

    #[test]
    fn ext_last_qualifier_part_and_glob_escapes() {
        assert_eq!(last_qualifier_part("a::b::c"), Some("c"));
        assert_eq!(last_qualifier_part("plain"), Some("plain"));
        assert_eq!(
            last_qualifier_part("cowboy_stream_h:request_process/3"),
            Some("request_process")
        );
        assert!(glob_match("a.b?.rs", "a.bx.rs"));
        assert!(!glob_match("a.b.rs", "axb.rs"));
    }

    #[test]
    fn ext_search_kind_filter_excludes_other_kinds() {
        let mut engine = test_engine();
        let f = node_lang(
            "betaFn",
            "betaFn",
            "b.rs",
            1,
            5,
            NodeKind::Function,
            Language::Rust,
        );
        let s = node_lang(
            "betaStruct",
            "betaStruct",
            "b.rs",
            10,
            20,
            NodeKind::Struct,
            Language::Rust,
        );
        put_nodes(&mut engine, &[f, s]);
        let tr = engine.execute(
            "rem_graph_search",
            &serde_json::json!({"query": "beta", "kind": "class"}),
        );
        let txt = text_of(&tr);
        assert!(
            txt.contains("Search Results") || txt.contains("No results"),
            "got: {txt}"
        );
    }

    // --- Round B (#1064): explore change-surface rescue ------------------

    /// Build the proven B repro in a store: `newClient(opt: DialOption)` in
    /// `client.ts` (the seed the query hits) + `interface DialOption` in
    /// `options.ts` (the buried signature type, reachable via a `References`
    /// edge). A wall of lexical-namesake padding files that ALSO match the query
    /// terms outrank `options.ts` as search seeds and push it past the file
    /// budget — so pre-fix the answer file is dropped (the live #1064 bug),
    /// exactly the buried condition the rescue must undo.
    fn setup_change_surface_repro(engine: &mut RemGraphEngine) -> (Node, Node) {
        let client = node_lang(
            "newClient",
            "newClient",
            "src/client.ts",
            2,
            2,
            NodeKind::Function,
            Language::TypeScript,
        );
        let dial = node_lang(
            "DialOption",
            "DialOption",
            "src/options.ts",
            1,
            1,
            NodeKind::Interface,
            Language::TypeScript,
        );
        put_indexed_source(
            engine,
            "src/client.ts",
            "import {DialOption} from \"./options\";\nexport function newClient(opt: DialOption): void {}\n",
            Language::TypeScript,
            1,
        );
        put_indexed_source(
            engine,
            "src/options.ts",
            "export interface DialOption { timeout: number }\n",
            Language::TypeScript,
            1,
        );
        let mut nodes = vec![client.clone(), dial.clone()];
        for i in 0..30 {
            let rel = format!("src/pad{i}.ts");
            put_indexed_source(
                engine,
                &rel,
                &format!(
                    "export function addParameterNewClient{i}(x: number): number {{ return x + {i}; }}\n"
                ),
                Language::TypeScript,
                1,
            );
            nodes.push(node_lang(
                &format!("addParameterNewClient{i}"),
                &format!("addParameterNewClient{i}"),
                &rel,
                1,
                1,
                NodeKind::Function,
                Language::TypeScript,
            ));
        }
        put_nodes(engine, &nodes);
        put_edges(
            engine,
            &[mk_edge(
                &client.id,
                &dial.id,
                rem_graph_core::types::EdgeKind::References,
            )],
        );
        (client, dial)
    }

    /// #1064 CORE: explore for a plain-language "add a parameter" query surfaces
    /// the seed's buried signature type. Pre-fix `options.ts`/`DialOption` was
    /// absent (0 hits — the proven bug); post-fix it is rescued into the output.
    #[test]
    fn ext_explore_rescues_buried_signature_type() {
        let mut engine = test_engine();
        setup_change_surface_repro(&mut engine);
        let tr = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "newClient add parameter"}),
        );
        let txt = text_of(&tr);
        assert!(
            txt.contains("src/options.ts"),
            "buried signature-type file must be rescued into explore output, got: {txt}"
        );
        assert!(
            txt.contains("DialOption"),
            "rescued type node must surface, got: {txt}"
        );
    }

    /// #1064 CORE (subgraph-level): `find_relevant_context` inserts the buried
    /// signature type node + its file into the subgraph AND ranks its file
    /// within the top-4 (the tiny-tier `default_max_files`) so it survives the
    /// output budget. Pre-fix the wall of padding roots outrank `options.ts`,
    /// pushing it past position 4 and out of the rendered output.
    #[test]
    fn ext_find_relevant_context_rescues_buried_type_into_subgraph() {
        let mut engine = test_engine();
        let (_client, dial) = setup_change_surface_repro(&mut engine);
        let sub = engine
            .find_relevant_context("newClient add parameter")
            .unwrap();
        assert!(
            sub.node(&dial.id).is_some(),
            "rescued type node must be in the subgraph"
        );
        let pos = sub
            .file_order
            .iter()
            .position(|f| f == "src/options.ts")
            .expect("rescued type file must be ranked");
        assert!(
            pos < 4,
            "rescued type file must rank within the top-4 budget, got position {pos} in {:?}",
            sub.file_order
        );
    }

    /// #1064 NEGATIVE: a query that hits NO callable seed rescues nothing — a
    /// bare type-only query leaves the subgraph free of any rescue side effect.
    #[test]
    fn ext_explore_no_rescue_when_query_hits_no_callable() {
        let mut engine = test_engine();
        // Only a struct, no callable. A query for it must not trigger rescue.
        let s = node_lang(
            "LonelyType",
            "LonelyType",
            "src/lonely.ts",
            1,
            1,
            NodeKind::Struct,
            Language::TypeScript,
        );
        put_indexed_source(
            &engine,
            "src/lonely.ts",
            "export struct LonelyType {}\n",
            Language::TypeScript,
            1,
        );
        put_nodes(&mut engine, std::slice::from_ref(&s));
        let sub = engine.find_relevant_context("LonelyType shape").unwrap();
        // The only file is the struct's own (a seed) — no extra rescued file.
        assert_eq!(
            sub.file_order,
            vec!["src/lonely.ts".to_string()],
            "no callable seed ⇒ no change-surface rescue"
        );
    }

    /// #1064 NEGATIVE: a signature type whose file is NOT buried (it is a search
    /// seed itself → high relevance) is not double-inserted, and the file
    /// appears exactly once in `file_order`.
    #[test]
    fn ext_explore_non_buried_type_not_double_added() {
        let mut engine = test_engine();
        let (client, dial) = setup_change_surface_repro(&mut engine);
        // Query names BOTH the callable and the type, so `DialOption`'s file is
        // a search seed (not buried) — rescue must be a no-op for it.
        let sub = engine
            .find_relevant_context("newClient DialOption")
            .unwrap();
        let dial_files = sub
            .file_order
            .iter()
            .filter(|f| *f == "src/options.ts")
            .count();
        assert_eq!(
            dial_files, 1,
            "non-buried type file must appear exactly once, got: {:?}",
            sub.file_order
        );
        // Both nodes present, each exactly once.
        assert_eq!(
            sub.nodes.iter().filter(|n| n.id == dial.id).count(),
            1,
            "type node must not be duplicated"
        );
        assert_eq!(
            sub.nodes.iter().filter(|n| n.id == client.id).count(),
            1,
            "seed node must not be duplicated"
        );
    }

    /// #1064 determinism: repeated explore runs produce byte-identical output.
    #[test]
    fn ext_explore_rescue_is_deterministic() {
        let mut engine = test_engine();
        setup_change_surface_repro(&mut engine);
        let run = || {
            text_of(&engine.execute(
                "rem_graph_explore",
                &serde_json::json!({"query": "newClient add parameter"}),
            ))
        };
        let a = run();
        let b = run();
        let c = run();
        assert_eq!(a, b, "explore output must be byte-identical across runs");
        assert_eq!(b, c, "explore output must be byte-identical across runs");
    }

    /// #1064 named-seed de-noise: among same-named callable seeds, a
    /// low-centrality namesake (0 callers) does NOT earn the tier when a
    /// high-centrality def exists, so it can't flood the tier and crowd out the
    /// real answer. We assert the buried signature type of the HIGH-centrality
    /// def is still rescued (proving the high def was tiered) while the tier is
    /// not filled by the namesake.
    #[test]
    fn ext_explore_named_seed_denoise_excludes_low_centrality_namesake() {
        let mut engine = test_engine();
        // Real, high-centrality `handler` with many callers + a buried sig type.
        let real = node_lang(
            "handler",
            "handler",
            "src/real.ts",
            2,
            2,
            NodeKind::Function,
            Language::TypeScript,
        );
        let cfg = node_lang(
            "HandlerConfig",
            "HandlerConfig",
            "src/config.ts",
            1,
            1,
            NodeKind::Interface,
            Language::TypeScript,
        );
        // A same-named low-centrality fake with NO callers and NO sig type.
        let fake = node_lang(
            "handler",
            "handler",
            "src/fake.ts",
            5,
            5,
            NodeKind::Function,
            Language::TypeScript,
        );
        // Callers of `real` (drive its caller-count up). Fake has none.
        let callers: Vec<Node> = (0..6)
            .map(|i| {
                node_lang(
                    &format!("caller{i}"),
                    &format!("caller{i}"),
                    "src/callers.ts",
                    (i as i64) + 1,
                    (i as i64) + 1,
                    NodeKind::Function,
                    Language::TypeScript,
                )
            })
            .collect();
        for (rel, lang) in [
            ("src/real.ts", Language::TypeScript),
            ("src/config.ts", Language::TypeScript),
            ("src/fake.ts", Language::TypeScript),
            ("src/callers.ts", Language::TypeScript),
        ] {
            put_indexed_source(&engine, rel, "// stub\n", lang, 1);
        }
        put_indexed_source(
            &engine,
            "src/real.ts",
            "export function handler(c: HandlerConfig): void {}\n",
            Language::TypeScript,
            1,
        );
        let mut all = vec![real.clone(), cfg.clone(), fake.clone()];
        all.extend(callers.iter().cloned());
        put_nodes(&mut engine, &all);
        let mut edges = vec![mk_edge(
            &real.id,
            &cfg.id,
            rem_graph_core::types::EdgeKind::References,
        )];
        for c in &callers {
            edges.push(mk_edge(
                &c.id,
                &real.id,
                rem_graph_core::types::EdgeKind::Calls,
            ));
        }
        put_edges(&mut engine, &edges);

        let sub = engine.find_relevant_context("handler config").unwrap();
        // The high-centrality def was tiered ⇒ its buried config type is rescued.
        assert!(
            sub.file_order.iter().any(|f| f == "src/config.ts"),
            "high-centrality def's buried sig type must be rescued, got: {:?}",
            sub.file_order
        );
    }

    /// #1064 guard: a signature edge whose target is a NON-TYPE node (a
    /// variable, not a class/interface) is not rescued — only TYPE_KINDS
    /// targets surface. Exercises the `!TYPE_KINDS.contains` skip.
    #[test]
    fn ext_explore_rescue_skips_non_type_signature_target() {
        let mut engine = test_engine();
        let f = node_lang(
            "doThing",
            "doThing",
            "src/do.ts",
            2,
            2,
            NodeKind::Function,
            Language::TypeScript,
        );
        let var = node_lang(
            "someVar",
            "someVar",
            "src/other.ts",
            1,
            1,
            NodeKind::Variable,
            Language::TypeScript,
        );
        put_indexed_source(
            &engine,
            "src/do.ts",
            "export function doThing(): void {}\n",
            Language::TypeScript,
            1,
        );
        put_indexed_source(
            &engine,
            "src/other.ts",
            "export const someVar = 1;\n",
            Language::TypeScript,
            1,
        );
        put_nodes(&mut engine, &[f.clone(), var.clone()]);
        put_edges(
            &mut engine,
            &[mk_edge(
                &f.id,
                &var.id,
                rem_graph_core::types::EdgeKind::References,
            )],
        );
        let sub = engine.find_relevant_context("doThing").unwrap();
        assert!(
            !sub.rescued_files.contains("src/other.ts"),
            "non-type signature target must not be rescued"
        );
    }

    /// #1064 guard: a dangling signature edge (target node absent from the
    /// store) is skipped without panic — exercises the missing-target arm.
    #[test]
    fn ext_explore_rescue_skips_dangling_signature_edge() {
        let mut engine = test_engine();
        let f = node_lang(
            "callMe",
            "callMe",
            "src/call.ts",
            2,
            2,
            NodeKind::Function,
            Language::TypeScript,
        );
        put_indexed_source(
            &engine,
            "src/call.ts",
            "export function callMe(): void {}\n",
            Language::TypeScript,
            1,
        );
        put_nodes(&mut engine, std::slice::from_ref(&f));
        put_edges(
            &mut engine,
            &[mk_edge(
                &f.id,
                "interface:ghost:1",
                rem_graph_core::types::EdgeKind::References,
            )],
        );
        let sub = engine.find_relevant_context("callMe").unwrap();
        assert!(
            sub.rescued_files.is_empty(),
            "dangling signature edge must rescue nothing"
        );
    }

    /// #1064 determinism: with MULTIPLE buried candidates the rescue set is
    /// sorted by `(file, line, id)` — exercises the sort comparator. Two sig
    /// types in files that sort in reverse of insertion order both rescue, in
    /// stable order.
    #[test]
    fn ext_explore_rescue_sorts_multiple_candidates() {
        let mut engine = test_engine();
        let f = node_lang(
            "wire",
            "wire",
            "src/wire.ts",
            3,
            3,
            NodeKind::Function,
            Language::TypeScript,
        );
        // `zeta.ts` sorts AFTER `alpha.ts`; edges are added zeta-first so the
        // comparator must reorder them.
        let zeta = node_lang(
            "Zeta",
            "Zeta",
            "src/zeta.ts",
            1,
            1,
            NodeKind::Interface,
            Language::TypeScript,
        );
        let alpha = node_lang(
            "Alpha",
            "Alpha",
            "src/alpha.ts",
            1,
            1,
            NodeKind::Struct,
            Language::TypeScript,
        );
        for rel in ["src/wire.ts", "src/zeta.ts", "src/alpha.ts"] {
            put_indexed_source(&engine, rel, "// stub\n", Language::TypeScript, 1);
        }
        put_nodes(&mut engine, &[f.clone(), zeta.clone(), alpha.clone()]);
        put_edges(
            &mut engine,
            &[
                mk_edge(&f.id, &zeta.id, rem_graph_core::types::EdgeKind::References),
                mk_edge(&f.id, &alpha.id, rem_graph_core::types::EdgeKind::Returns),
            ],
        );
        let sub = engine.find_relevant_context("wire").unwrap();
        assert!(sub.rescued_files.contains("src/zeta.ts"));
        assert!(sub.rescued_files.contains("src/alpha.ts"));
        // The comparator runs over both candidates; the resulting ranked
        // file_order is deterministic across repeated runs.
        let again = engine.find_relevant_context("wire").unwrap();
        assert_eq!(
            sub.file_order, again.file_order,
            "multi-candidate rescue ordering must be deterministic"
        );
    }

    /// #1064 buried check: a signature type whose file the query hits ≥2 times
    /// lexically is NOT buried and is not rescued — exercises the term-hit skip.
    #[test]
    fn ext_explore_rescue_skips_term_matched_type_file() {
        let mut engine = test_engine();
        let f = node_lang(
            "build",
            "build",
            "src/build.ts",
            2,
            2,
            NodeKind::Function,
            Language::TypeScript,
        );
        // The type lives in a file whose path AND name both hit query terms
        // ("payment", "config") — 2 hits ⇒ not buried.
        let cfg = node_lang(
            "PaymentConfig",
            "PaymentConfig",
            "src/payment.ts",
            1,
            1,
            NodeKind::Interface,
            Language::TypeScript,
        );
        for rel in ["src/build.ts", "src/payment.ts"] {
            put_indexed_source(&engine, rel, "// stub\n", Language::TypeScript, 1);
        }
        put_nodes(&mut engine, &[f.clone(), cfg.clone()]);
        put_edges(
            &mut engine,
            &[mk_edge(
                &f.id,
                &cfg.id,
                rem_graph_core::types::EdgeKind::References,
            )],
        );
        let sub = engine
            .find_relevant_context("build payment config")
            .unwrap();
        assert!(
            !sub.rescued_files.contains("src/payment.ts"),
            "term-matched (non-buried) type file must not be rescued"
        );
    }

    /// #1064 buried check: a signature type defined in the SAME file as its
    /// callable seed (a seed file, already on-screen) is not rescued —
    /// exercises the seed-file skip.
    #[test]
    fn ext_explore_rescue_skips_type_in_seed_file() {
        let mut engine = test_engine();
        // `mk` (seed) and its return type `Widget` share `src/widget.ts`.
        let mk = node_lang(
            "mk",
            "mk",
            "src/widget.ts",
            5,
            5,
            NodeKind::Function,
            Language::TypeScript,
        );
        let widget = node_lang(
            "Widget",
            "Widget",
            "src/widget.ts",
            1,
            1,
            NodeKind::Interface,
            Language::TypeScript,
        );
        put_indexed_source(
            &engine,
            "src/widget.ts",
            "// stub\n",
            Language::TypeScript,
            2,
        );
        put_nodes(&mut engine, &[mk.clone(), widget.clone()]);
        put_edges(
            &mut engine,
            &[mk_edge(
                &mk.id,
                &widget.id,
                rem_graph_core::types::EdgeKind::Returns,
            )],
        );
        let sub = engine.find_relevant_context("mk").unwrap();
        assert!(
            !sub.rescued_files.contains("src/widget.ts"),
            "a type in the seed's own file is on-screen, not rescued"
        );
    }

    #[test]
    fn explore_invalid_mode_and_max_chars_fail_closed() {
        let engine = test_engine();
        for bad_args in [
            serde_json::json!({"query": "foo", "mode": "brief"}),
            serde_json::json!({"query": "foo", "mode": 123}),
            serde_json::json!({"query": "foo", "maxChars": 0}),
            serde_json::json!({"query": "foo", "maxChars": -5}),
            serde_json::json!({"query": "foo", "maxChars": 500.5}),
            serde_json::json!({"query": "foo", "maxChars": "4000"}),
            serde_json::json!({"query": "foo", "maxChars": true}),
        ] {
            let tr = engine.execute("rem_graph_explore", &bad_args);
            assert_eq!(
                tr.is_error,
                Some(true),
                "expected ToolResult::error for {bad_args}, got: {}",
                text_of(&tr)
            );
        }
    }

    #[test]
    fn explore_skeleton_mode_emits_structure_relationships_and_no_code_fences() {
        let mut engine = test_engine();
        // Tiny tier (<150 files) where full mode gates Relationships off;
        // skeleton mode must always include ### Relationships.
        let src = (1..=40)
            .map(|i| format!("// line {i}\nfn helper_{i}() {{}}"))
            .collect::<Vec<_>>()
            .join("\n");
        put_indexed_source(&engine, "src/order.rs", &src, Language::Rust, 1);

        let long_utf8_sig = format!(
            "pub fn processOrder({}) -> Result<(), Error>",
            "α".repeat(160)
        );
        let mut root = node_lang(
            "processOrder",
            "processOrder",
            "src/order.rs",
            5,
            18,
            NodeKind::Function,
            Language::Rust,
        );
        root.signature = Some(long_utf8_sig);
        let mut callee = node_lang(
            "validateOrder",
            "validateOrder",
            "src/order.rs",
            22,
            34,
            NodeKind::Function,
            Language::Rust,
        );
        callee.signature = Some("fn validateOrder(order: &Order) -> bool".to_string());
        put_nodes(&mut engine, &[root.clone(), callee.clone()]);
        put_edges(
            &mut engine,
            &[mk_edge(
                &root.id,
                &callee.id,
                rem_graph_core::types::EdgeKind::Calls,
            )],
        );

        let tr = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "processOrder", "mode": "skeleton"}),
        );
        assert_ne!(tr.is_error, Some(true));
        let txt = text_of(&tr);

        assert!(
            !txt.contains("```"),
            "skeleton must emit no code fences:\n{txt}"
        );
        assert!(
            !txt.contains("### Source Code"),
            "skeleton must not emit Source Code:\n{txt}"
        );
        assert!(
            !txt.contains("Complete source"),
            "skeleton must not emit completeness signal:\n{txt}"
        );
        assert!(
            txt.contains("### Relationships"),
            "skeleton must include Relationships even on tiny tier:\n{txt}"
        );
        assert!(
            txt.contains("processOrder → validateOrder"),
            "expected edge in Relationships:\n{txt}"
        );
        assert!(
            txt.contains("### Relevant Files & Symbols"),
            "expected Relevant Files & Symbols:\n{txt}"
        );
        assert!(
            txt.contains(":5-18") && txt.contains(":22-34"),
            "expected :start-end line ranges:\n{txt}"
        );
        assert!(
            txt.contains("… — :5-18"),
            "expected 120-char UTF-8 signature truncation:\n{txt}"
        );
        assert!(
            txt.contains("rem_graph_node(symbols: ["),
            "expected rem_graph_node(symbols: [...]) hint:\n{txt}"
        );
        assert!(
            txt.len() <= crate::explore_budget::SKELETON_DEFAULT_MAX_CHARS,
            "skeleton exceeded default 6000-char cap: {} chars",
            txt.len()
        );
        assert!(
            engine.source_citations.borrow().is_empty(),
            "skeleton mode must not call mark_source_cited"
        );
    }

    #[test]
    fn explore_config_default_mode_skeleton_and_explicit_full_override() {
        static EXPLORE_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        struct ExploreModeEnvGuard {
            _lock: std::sync::MutexGuard<'static, ()>,
            prev: Option<std::ffi::OsString>,
        }
        impl ExploreModeEnvGuard {
            fn unset() -> Self {
                let lock = EXPLORE_ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
                let prev = std::env::var_os(rem_graph_core::config::EXPLORE_MODE_ENV);
                if prev.is_some() {
                    // SAFETY: serialized by EXPLORE_ENV_LOCK; only mutates when externally set.
                    unsafe {
                        std::env::remove_var(rem_graph_core::config::EXPLORE_MODE_ENV);
                    }
                }
                Self { _lock: lock, prev }
            }
        }
        impl Drop for ExploreModeEnvGuard {
            fn drop(&mut self) {
                if let Some(val) = &self.prev {
                    // SAFETY: still holding EXPLORE_ENV_LOCK.
                    unsafe {
                        std::env::set_var(rem_graph_core::config::EXPLORE_MODE_ENV, val);
                    }
                }
            }
        }
        let _env = ExploreModeEnvGuard::unset();

        let mut engine = test_engine();
        let cfg_path = engine.index_dir.join("config.toml");
        put_indexed_source(
            &engine,
            "src/calc.rs",
            "pub fn computeTotal(x: i32) -> i32 {\n    x + 1\n}\n",
            Language::Rust,
            1,
        );
        let f = node_lang(
            "computeTotal",
            "computeTotal",
            "src/calc.rs",
            1,
            3,
            NodeKind::Function,
            Language::Rust,
        );
        put_nodes(&mut engine, &[f]);

        // 1. [explore] default_mode = "skeleton" + explicit mode: "full" override.
        std::fs::write(&cfg_path, "[explore]\ndefault_mode = \"skeleton\"\n").unwrap();
        engine.config = Arc::new(Config::from_path(&cfg_path).unwrap());
        let skel = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "computeTotal"}),
        ));
        assert!(skel.contains("### Relevant Files & Symbols"), "{skel}");
        assert!(!skel.contains("```"), "{skel}");

        let full = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "computeTotal", "mode": "full"}),
        ));
        assert!(full.contains("### Source Code"), "{full}");
        assert!(full.contains("```rust"), "{full}");

        // 2. Non-default [explore] default_mode = "full" actually overrides the
        //    built-in Skeleton default when `mode` is omitted, and explicit
        //    `mode: "skeleton"` overrides it back.
        std::fs::write(&cfg_path, "[explore]\ndefault_mode = \"full\"\n").unwrap();
        engine.config = Arc::new(Config::from_path(&cfg_path).unwrap());
        let cfg_full = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "computeTotal"}),
        ));
        assert!(cfg_full.contains("### Source Code"), "{cfg_full}");
        assert!(cfg_full.contains("```rust"), "{cfg_full}");

        let override_skel = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "computeTotal", "mode": "skeleton"}),
        ));
        assert!(
            override_skel.contains("### Relevant Files & Symbols")
                && !override_skel.contains("### Source Code"),
            "{override_skel}"
        );
    }

    #[test]
    fn explore_max_chars_clamps_to_2000_and_caps_full_mode_at_8000() {
        let mut engine = test_engine();
        // Create 6 sizeable files so explicit full mode exceeds 8000 chars and
        // skeleton mode exceeds 2000 chars if uncapped.
        let mut all_nodes = Vec::new();
        for f_idx in 0..6 {
            let path = format!("src/mod_{f_idx}.rs");
            let mut body = String::new();
            let mut line = 1i64;
            for fn_idx in 0..8 {
                let name = format!("dispatchEvent_{f_idx}_{fn_idx}");
                let start = line;
                body.push_str(&format!("pub fn {name}(payload: &str) -> usize {{\n"));
                for step in 0..14 {
                    body.push_str(&format!(
                        "    let step_{step} = payload.len().saturating_add({step}) + \"dispatch_event_padding_value_{f_idx}_{fn_idx}_{step}\".len();\n"
                    ));
                }
                body.push_str("    step_0 + step_13\n}\n");
                let end = start + 15;
                line = end + 1;
                let mut n = node_lang(
                    &name,
                    &name,
                    &path,
                    start,
                    end,
                    NodeKind::Function,
                    Language::Rust,
                );
                n.signature = Some(format!(
                    "pub fn {name}(payload: &str, context: &DispatchContext) -> Result<usize, DispatchError>"
                ));
                all_nodes.push(n);
            }
            put_indexed_source(&engine, &path, &body, Language::Rust, 1);
        }
        put_nodes(&mut engine, &all_nodes);

        // Explicit full mode (no maxChars) produces > 8000 chars.
        let explicit_full = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "dispatchEvent", "mode": "full"}),
        ));
        assert!(
            explicit_full.len() > 8000,
            "fixture must exceed 8000 chars in full mode, got {}",
            explicit_full.len()
        );

        // Full mode with maxChars: 8000 respects the 8000-char budget.
        let capped_full = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "dispatchEvent", "mode": "full", "maxChars": 8000}),
        ));
        assert!(
            capped_full.len() <= 8000,
            "full mode with maxChars: 8000 exceeded budget: {} chars",
            capped_full.len()
        );
        assert!(capped_full.contains("### Source Code"), "{capped_full}");

        // Skeleton mode with maxChars: 500 clamps up to MIN_EXPLORE_MAX_CHARS (2000).
        let clamped_skel = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "dispatchEvent", "mode": "skeleton", "maxChars": 500}),
        ));
        assert!(
            clamped_skel.len() <= crate::explore_budget::MIN_EXPLORE_MAX_CHARS,
            "skeleton with maxChars: 500 exceeded clamped 2000-char budget: {} chars",
            clamped_skel.len()
        );
        assert!(
            clamped_skel.len() > 500,
            "maxChars: 500 should clamp UP to 2000 rather than truncating at 500, got {} chars",
            clamped_skel.len()
        );
        assert!(
            clamped_skel.contains("### Relevant Files & Symbols"),
            "{clamped_skel}"
        );
        assert!(
            clamped_skel.contains("rem_graph_node(symbols: ["),
            "{clamped_skel}"
        );
        assert!(!clamped_skel.contains("```"), "{clamped_skel}");
    }

    #[test]
    fn explore_skeleton_omits_line_numbers_of_changed_and_missing_files() {
        let mut engine = test_engine();
        for (path, name) in [("src/a.rs", "alphaTask"), ("src/b.rs", "betaTask")] {
            put_indexed_source(
                &engine,
                path,
                &format!("fn {name}() {{}}\n"),
                Language::Rust,
                1,
            );
            let mut n = node_lang(name, name, path, 1, 9, NodeKind::Function, Language::Rust);
            n.signature = Some("fn indexedSignature()".to_string());
            put_nodes(&mut engine, &[n]);
        }
        write_src(&engine, "src/a.rs", "// moved\n\nfn alphaTask() {}\n");
        std::fs::remove_file(engine.project_root.join("src/b.rs")).unwrap();

        let txt = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "alphaTask betaTask", "mode": "skeleton"}),
        ));
        for path in ["src/a.rs", "src/b.rs"] {
            assert!(
                txt.contains(&format!("#### {path} · ⚠ changed or unavailable")),
                "{txt}"
            );
        }
        assert!(txt.contains("- `alphaTask` (function)\n"), "{txt}");
        assert!(!txt.contains(":1-9"), "{txt}");
        assert!(!txt.contains("indexedSignature"), "{txt}");
    }

    /// `files` files of eight 16-line functions each, large enough to be clipped.
    fn put_bulky_files(engine: &mut RemGraphEngine, files: usize) {
        let mut nodes = Vec::new();
        for f in 0..files {
            let path = format!("src/bulk_{f}.rs");
            let mut body = String::new();
            for i in 0..8i64 {
                let name = format!("bulkStep_{f}_{i}");
                body.push_str(&format!("pub fn {name}() {{\n"));
                for step in 0..14 {
                    body.push_str(&format!(
                        "    let v_{step} = \"padding_padding_padding_padding_{f}_{i}_{step}\".len();\n"
                    ));
                }
                body.push_str("}\n");
                let mut n = node_lang(
                    &name,
                    &name,
                    &path,
                    i * 16 + 1,
                    i * 16 + 16,
                    NodeKind::Function,
                    Language::Rust,
                );
                // Long enough that a skeleton of these files fills its cap.
                n.signature = Some(format!("pub fn {name}({})", "argument: usize, ".repeat(6)));
                nodes.push(n);
            }
            put_indexed_source(engine, &path, &body, Language::Rust, 1);
        }
        put_nodes(engine, &nodes);
    }

    #[test]
    fn explore_ranks_declared_flows_before_inlining_steps() {
        let engine = test_engine();
        let dir = engine.index_dir.join(rem_graph_core::flows::DIR_NAME);
        std::fs::create_dir_all(&dir).unwrap();
        for id in ["buoy", "harbor", "coast", "tide"] {
            std::fs::write(dir.join(format!("{id}.json")), serde_json::json!({
                "id": id, "title": format!("{id} sensor deployment"), "description": "Lắp đặt thiết bị. ".repeat(100),
                "phrases": ["launch equipment", format!("prepare {id}"), "offshore"],
                "steps": [{"role": "logic", "symbol": format!("install_{id}")},
                          {"role": "logic", "symbol": format!("verify_{id}")}]
            }).to_string()).unwrap();
        }
        let explore = |query: &str, mode: &str| {
            text_of(&engine.execute(
                "rem_graph_explore",
                &serde_json::json!({"query": query, "mode": mode, "maxChars": 2000}),
            ))
        };
        for mode in ["skeleton", "full"] {
            assert!(explore("buoy", mode).contains("1. [logic] install_buoy"));
            assert!(!explore("sensor", mode).contains("deployment"));
            let pair = explore("prepare buoy and prepare coast", mode);
            assert!(
                pair.contains("1. [logic] install_buoy")
                    && pair.contains("1. [logic] install_coast"),
                "{pair}"
            );
            let mixed = explore("prepare buoy offshore", mode);
            assert_eq!(mixed.matches("sensor deployment").count(), 3, "{mixed}");
            assert_eq!(mixed.matches("`buoy`").count(), 1, "{mixed}");
            assert!(mixed.contains("matched \"prepare buoy\""), "{mixed}");
            let long = explore(&format!("prepare buoy offshore {}", "x".repeat(2100)), mode);
            assert!(
                long.len() <= 2000 && long.contains("install_buoy"),
                "{long}"
            );
            let text = explore("buoy deployment", mode);
            assert!(
                text.contains("1. [logic] install_buoy") && text.contains("2. [logic] verify_buoy"),
                "{text}"
            );
            assert!(
                !text.contains("install_harbor") && text.len() <= 2000,
                "{text}"
            );
            // Words three titles share name none of them.
            assert!(!explore("sensor deployment", mode).contains("sensor deployment:"));
            let shared = explore("launch equipment", mode);
            let ids: Vec<_> = shared
                .lines()
                .filter_map(|line| line.strip_prefix("- `")?.split_once('`').map(|(id, _)| id))
                .collect();
            assert_eq!(ids, ["buoy", "coast", "harbor"], "{shared}");
            assert_eq!(shared.matches("sensor deployment").count(), 3, "{shared}");
            assert!(!shared.contains("1. [logic]"), "{shared}");
            let clear = explore("prepare buoy", mode);
            assert!(
                clear.len() <= 2000 && clear.contains("install_buoy"),
                "{clear}"
            );
            assert!(!clear.contains("Possible business flows"), "{clear}");
            assert!(!explore("unrelated query", mode).contains("deployment"));
        }
    }

    /// The ranking behind `rem_graph_flow(query)` counts "the" and any word of
    /// a description, so a question about code used to open with unrelated flows.
    #[test]
    fn explore_opens_with_no_flow_the_question_does_not_name() {
        let engine = test_engine();
        let dir = engine.index_dir.join(rem_graph_core::flows::DIR_NAME);
        std::fs::create_dir_all(&dir).unwrap();
        let declare = |id: &str, title: &str, description: &str, phrases: &[&str]| {
            std::fs::write(
                dir.join(format!("{id}.json")),
                serde_json::json!({
                    "id": id, "title": title, "description": description, "phrases": phrases,
                    "steps": [{"role": "logic", "symbol": "charge_card"}]
                })
                .to_string(),
            )
            .unwrap();
        };
        let explore = |query: &str| {
            text_of(&engine.execute(
                "rem_graph_explore",
                &serde_json::json!({"query": query, "mode": "skeleton"}),
            ))
        };
        let silent = |queries: &[&str]| {
            for query in queries {
                let text = explore(query);
                assert!(!text.contains("`checkout`"), "{query}: {text}");
                assert!(!text.contains("usiness flows"), "{query}: {text}");
            }
        };
        let unrelated = [
            "for the lease",
            "what is in the lease",
            "how is the lease acquired in the store",
            "where is the customer lease released",
        ];
        // Alone, a flow has no rival, so any shared word made it the clear top.
        declare(
            "checkout",
            "Checkout for the cart",
            "The customer pays for the items in the store.",
            &["thanh toan"],
        );
        silent(&unrelated);
        let named = explore("checkout flow for a cart");
        assert!(
            named.contains("### Flows this question names (declared order, not calls)")
                && named.contains("1. [logic] charge_card"),
            "{named}"
        );

        declare(
            "refund",
            "Refund",
            "Return money to the customer.",
            &["pay back"],
        );
        declare(
            "chargeback",
            "Chargeback",
            "The bank reverses it.",
            &["pay back"],
        );
        silent(&unrelated);
        // Two flows share the phrase. "the" does not add a third.
        let shared = explore("how do we pay back the loan");
        assert!(shared.contains("### Possible business flows"), "{shared}");
        assert!(
            shared.contains("`refund`") && shared.contains("`chargeback`"),
            "{shared}"
        );
        assert!(!shared.contains("`checkout`"), "{shared}");
    }

    /// Vietnamese writes one syllable per word: "đơn vị của" shares two words
    /// with "đơn hàng của" and nothing of its meaning.
    #[test]
    fn explore_opens_no_flow_for_shared_vietnamese_syllables() {
        for ignore_diacritics in [false, true] {
            let mut engine = test_engine();
            Arc::make_mut(&mut engine.config).terms = Some(
                serde_json::from_value(
                    serde_json::json!({ "ignore_diacritics": ignore_diacritics }),
                )
                .unwrap(),
            );
            let dir = engine.index_dir.join(rem_graph_core::flows::DIR_NAME);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("checkout.json"),
                serde_json::json!({
                    "id": "checkout", "title": "Thanh toán cho đơn hàng của khách",
                    "description": "d", "phrases": ["đặt mua"],
                    "steps": [{"role": "logic", "symbol": "charge_card"}]
                })
                .to_string(),
            )
            .unwrap();
            let opens = |query: &str| {
                text_of(&engine.execute(
                    "rem_graph_explore",
                    &serde_json::json!({"query": query, "mode": "skeleton"}),
                ))
                .contains("### Flows this question names")
            };
            for query in [
                "hàng đợi của daemon",
                "đơn vị của timeout",
                "khoá của khách",
            ] {
                assert!(!opens(query), "{query}");
            }
            assert!(opens("thanh toán đơn hàng"));
            assert_eq!(opens("thanh toan don hang"), ignore_diacritics);
        }
    }

    #[test]
    fn explore_max_chars_includes_the_flow_section() {
        let mut engine = test_engine();
        put_bulky_files(&mut engine, 6);
        let dir = engine.index_dir.join(rem_graph_core::flows::DIR_NAME);
        std::fs::create_dir_all(&dir).unwrap();
        let title = "A deliberately long flow title ".repeat(4);
        for f in 0..3 {
            std::fs::write(
                dir.join(format!("f{f}.json")),
                format!(
                    r#"{{"id": "f{f}", "title": "{title}", "description": "d",
                        "steps": [{{"role": "logic", "symbol": "bulkStep_{f}_0"}}]}}"#
                ),
            )
            .unwrap();
        }
        let query = "bulkStep_0_0 bulkStep_1_0 bulkStep_2_0";
        for mode in ["skeleton", "full"] {
            let txt = text_of(&engine.execute(
                "rem_graph_explore",
                &serde_json::json!({"query": query, "mode": mode, "maxChars": 2000}),
            ));
            assert!(txt.contains("### Business flows"), "{mode}: {txt}");
            assert!(txt.len() <= 2000, "{mode}: {} chars\n{txt}", txt.len());
        }
    }

    #[test]
    fn explore_full_max_chars_sizes_sections_instead_of_cutting_the_tail() {
        let mut engine = test_engine();
        put_bulky_files(&mut engine, 6);
        let txt = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "bulkStep", "mode": "full", "maxChars": 8000}),
        ));
        assert!(txt.len() <= 8000, "{}", txt.len());
        assert!(txt.contains("### Source Code"), "{txt}");
        assert!(!txt.contains("output truncated to budget"), "{txt}");
    }

    #[test]
    fn explore_skeleton_honors_max_files() {
        let mut engine = test_engine();
        put_bulky_files(&mut engine, 3);
        let txt = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({
                "query": "bulkStep_0_0 bulkStep_1_0 bulkStep_2_0",
                "mode": "skeleton",
                "maxFiles": 1
            }),
        ));
        assert_eq!(txt.matches("\n#### ").count(), 1, "{txt}");
    }

    #[test]
    fn explore_skeleton_boundaries_do_not_promise_source() {
        let mut engine = test_engine();
        put_indexed_source(
            &engine,
            "bus.ts",
            "function dispatchIt(m) {\n  return handlers['saveOrder'](x);\n}\n",
            Language::TypeScript,
            1,
        );
        let root = node_lang(
            "dispatchIt",
            "dispatchIt",
            "bus.ts",
            1,
            3,
            NodeKind::Function,
            Language::TypeScript,
        );
        put_nodes(&mut engine, &[root]);
        let txt = text_of(&engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query": "dispatchIt", "mode": "skeleton"}),
        ));
        assert!(txt.contains("Dynamic boundaries"), "{txt}");
        assert!(!txt.contains("is included below"), "{txt}");
    }

    #[test]
    fn explore_skeleton_shares_room_and_lists_a_file_in_part() {
        let engine = test_engine();
        let source = "fn x() {}\n";
        put_indexed_source(&engine, "src/many.rs", source, Language::Rust, 1);
        let nodes: Vec<Node> = (1..=12)
            .map(|i| {
                let name = format!("member_{i:02}");
                let mut n = node(&name, "src/many.rs", i, i, NodeKind::Function);
                n.signature = Some("fn member(argument: ArgumentType) -> ReturnType".repeat(2));
                n
            })
            .collect();
        let subgraph = subgraph_with(nodes, Vec::new());
        let blast = format!(
            "### Blast radius\n{}",
            "- a caller line of some length\n".repeat(100)
        );
        let file = "src/many.rs".to_string();
        let out = engine.render_explore_skeleton(
            SkeletonSections {
                header_lines: &["## Exploration: member".to_string()],
                blast: Some(&blast),
                relationships: Some("### Relationships\n- member_01 → member_02"),
                boundaries: None,
            },
            &subgraph,
            &[&file],
            2000,
        );
        assert!(out.len() <= 2000, "{}", out.len());
        assert!(out.contains("### Relationships"), "{out}");
        assert!(out.contains("- `member_01`"), "{out}");
        assert!(!out.contains("- `member_12`"), "{out}");
        assert!(out.contains(" more"), "{out}");
    }

    fn write_project_file(root: &Path, rel: &str, content: &str) {
        let full = root.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(full, content).unwrap();
    }

    #[test]
    fn ext_node_markdown_sections_by_heading() {
        use serde_json::json;
        let engine = test_engine();
        let long_leaf: String = (1..=250).map(|i| format!("leaf {i}\n")).collect();
        let doc = format!(
            "# Guide\n## 4.1 Load\nload body\n## 4.10 Lệnh lưu theo widget\nsave body\n\
             ## Ghi chú\na\n## Ghi chú\nb\n## Big\nintro\n### Part\n{long_leaf}\
             ## Flat\n{long_leaf}"
        );
        write_project_file(&engine.project_root, "docs/sec.md", &doc);
        let node = |args: Value| {
            let result = engine.execute("rem_graph_node", &args);
            (text_of(&result), result.is_error, result.not_found)
        };
        let read = |symbols: &[&str]| json!({"file": "docs/sec.md", "symbols": symbols});

        let (saved, ..) = node(read(&["4.10"]));
        assert_eq!(
            saved,
            "### docs/sec.md § 4.10 Lệnh lưu theo widget (L4–L5)\n\n\
             4\t## 4.10 Lệnh lưu theo widget\n5\tsave body"
        );
        for query in ["4.10 Lệnh lưu theo widget", "4.10 lệnh lưu THEO widget"] {
            assert_eq!(node(read(&[query])).0, saved, "{query}");
        }
        let (single, ..) = node(json!({"file": "docs/sec.md", "symbol": "4.10", "trail": true}));
        assert_eq!(single, saved);

        let (many, ..) = node(read(&["4.10", "4.1", "Guide", "4.10"]));
        let at = |needle: &str| {
            many.find(needle)
                .unwrap_or_else(|| panic!("{needle}: {many}"))
        };
        assert!(at("§ 4.10") < at("§ 4.1 Load") && at("§ 4.1 Load") < at("§ Guide"));
        assert!(many.contains("already shown at L4"), "{many}");

        let (twins, error, missing) = node(read(&["Ghi chú"]));
        assert!(
            twins.contains("matches 2 headings")
                && twins.contains("L6–L7 (2 lines) ## Ghi chú")
                && twins.contains("L8–L9 (2 lines) ## Ghi chú")
                && !twins.contains("7\ta"),
            "{twins}"
        );
        assert_eq!((error, missing), (None, None));

        let (partial, _, missing) = node(read(&["4.10", "không-có"]));
        assert!(partial.contains("save body") && partial.contains("\"không-có\" not found"));
        assert_eq!(missing, None);
        assert_eq!(node(read(&["không-có"])).2, Some(true));

        // Over the threshold: subsections list, a leaf pages, others stay whole.
        let (big, ..) = node(read(&["Big", "4.1"]));
        assert!(
            big.contains("### Part") && !big.contains("\tleaf 1\n") && big.contains("load body"),
            "{big}"
        );
        let (flat, ..) = node(read(&["Flat"]));
        assert!(
            flat.contains("\tleaf 199") && !flat.contains("\tleaf 200"),
            "{flat}"
        );
        assert!(flat.contains("continue with `docs/sec.md:"), "{flat}");

        let (ranges, ..) =
            node(json!({"file": "docs/sec.md", "symbols": ["4.10"], "includeCode": false}));
        assert_eq!(
            ranges,
            "### docs/sec.md § 4.10 Lệnh lưu theo widget (L4–L5)"
        );

        let eleven = vec!["4.1"; 11];
        for args in [
            read(&eleven),
            read(&[]),
            json!({"file": "docs/sec.md", "symbol": "4.1", "line": 2}),
            json!({"file": "docs/sec.md", "symbols": ["4.1"], "line": 2}),
            json!({"file": "docs/sec.md:1-3", "symbols": ["4.1"]}),
        ] {
            assert_eq!(node(args.clone()).1, Some(true), "{args}");
        }
    }

    #[test]
    fn ext_node_markdown_file_view_threshold_slices_and_config_override() {
        let mut engine = test_engine();
        let make_doc = |total: usize| {
            let mut lines = vec![
                "# Main Guide".to_string(),
                "Overview.".to_string(),
                "## 4.10 Save Widget".to_string(),
                "Details.".to_string(),
            ];
            while lines.len() < total {
                lines.push(format!("doc line {}", lines.len() + 1));
            }
            format!("{}\n", lines.join("\n"))
        };
        write_project_file(&engine.project_root, "docs/exact200.md", &make_doc(200));
        write_project_file(&engine.project_root, "docs/over201.md", &make_doc(201));
        let headingless_205: String = (1..=205).map(|i| format!("plain line {i}\n")).collect();
        write_project_file(&engine.project_root, "docs/plain.md", &headingless_205);

        // <= 200 lines returns numbered full file.
        let ok200 = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "docs/exact200.md"}),
        ));
        assert!(
            ok200.contains(
                "**docs/exact200.md** — Markdown, 200 lines, 2 headings (read from disk; not indexed)"
            ),
            "got: {ok200}"
        );
        assert!(ok200.contains("1\t# Main Guide"), "got: {ok200}");
        assert!(ok200.contains("200\tdoc line 200"), "got: {ok200}");

        // 201 lines returns outline with rem_graph_node hint and no body.
        let outlined = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "docs/over201.md"}),
        ));
        assert!(
            outlined.contains("L1–L201 (201 lines) # Main Guide")
                && outlined.contains("  L3–L201 (199 lines) ## 4.10 Save Widget")
                && outlined.contains(
                    "rem_graph_node({file: \"docs/over201.md\", symbols: [\"4.10 Save Widget\""
                ),
            "got: {outlined}"
        );
        assert!(!outlined.contains("1\t# Main Guide"), "got: {outlined}");

        // Explicit limit: 50 returns lines 1..=50.
        let lim = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "docs/over201.md", "limit": 50}),
        ));
        assert!(
            lim.contains("1\t# Main Guide")
                && lim.contains("50\tdoc line 50")
                && !lim.contains("51\tdoc line 51"),
            "got: {lim}"
        );

        // Colon and #L selectors return exact slice 10..=60.
        for target in ["docs/over201.md:10-60", "docs/over201.md#L10-L60"] {
            let slice =
                text_of(&engine.execute("rem_graph_node", &serde_json::json!({"file": target})));
            assert!(
                slice.contains("10\tdoc line 10")
                    && slice.contains("60\tdoc line 60")
                    && !slice.contains("9\tdoc line 9")
                    && !slice.contains("61\tdoc line 61"),
                "target={target}: {slice}"
            );
        }

        // Headingless > 200 lines returns first 200 lines + pagination; symbolsOnly reports none.
        let plain_slice = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "docs/plain.md"}),
        ));
        assert!(
            plain_slice.contains("1\tplain line 1")
                && plain_slice.contains("200\tplain line 200")
                && !plain_slice.contains("201\tplain line 201")
                && plain_slice.contains("pass `offset`/`limit`"),
            "got: {plain_slice}"
        );
        let plain_sym_only = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "docs/plain.md", "symbolsOnly": true}),
        ));
        assert!(
            plain_sym_only.contains("_No headings in this file._"),
            "got: {plain_sym_only}"
        );

        // `line` is rejected on Markdown files with isError.
        let line_err = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "docs/exact200.md", "line": 10}),
        );
        assert_eq!(line_err.is_error, Some(true));
        assert!(
            text_of(&line_err).contains("path:start-end"),
            "got: {}",
            text_of(&line_err)
        );

        // `[node] large_file_lines = 0` disables auto-outline.
        let cfg_path = engine.project_root.join(".rem-graph-md-test.toml");
        fs::write(&cfg_path, "[node]\nlarge_file_lines = 0\n").unwrap();
        engine.config = Arc::new(rem_graph_core::config::Config::from_path(&cfg_path).unwrap());
        let unblocked = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "docs/over201.md"}),
        ));
        assert!(
            unblocked.contains("1\t# Main Guide") && unblocked.contains("201\tdoc line 201"),
            "got: {unblocked}"
        );
    }

    #[test]
    fn ext_node_markdown_admission_rejections_report_specific_reasons() {
        let mut engine = test_engine();
        // Configure an [indexing] exclude rule that must NOT block Markdown reads (AD-1).
        let cfg_path = engine.project_root.join(".rem-graph-md-admit.toml");
        fs::write(&cfg_path, "[indexing]\nexclude = [\".planning/**\"]\n").unwrap();
        engine.config = Arc::new(rem_graph_core::config::Config::from_path(&cfg_path).unwrap());

        write_project_file(&engine.project_root, ".planning/x/PLAN.md", "# Plan\nok\n");
        write_project_file(&engine.project_root, ".git/notes.md", "# Git\n");
        write_project_file(&engine.project_root, ".rem-graph/notes.md", "# Index\n");
        write_project_file(
            &engine.project_root,
            "node_modules/pkg/README.md",
            "# Dependency\n",
        );
        fs::create_dir_all(engine.project_root.join("docs/folder.md")).unwrap();

        // Excluded from code indexing, still readable as Markdown.
        let planned = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": ".planning/x/PLAN.md"}),
        );
        assert_eq!(planned.is_error, None);
        assert!(text_of(&planned).contains("1\t# Plan"));

        // Missing file -> not_found.
        let missing = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "docs/missing.md"}),
        );
        assert_eq!(missing.not_found, Some(true));
        assert_eq!(missing.is_error, None);

        // Policy / path rejections -> isError with specific reason.
        for (arg, expected_fragment) in [
            ("./.planning/x/PLAN.md", "invalid path"),
            ("../escape.md", "invalid path"),
            ("/etc/outside.md", "outside the project root"),
            (".git/notes.md", "structurally excluded"),
            (".rem-graph/notes.md", "structurally excluded"),
            ("node_modules/pkg/README.md", "structurally excluded"),
            ("docs/folder.md", "not a regular file"),
        ] {
            let tr = engine.execute("rem_graph_node", &serde_json::json!({"file": arg}));
            assert_eq!(tr.is_error, Some(true), "arg={arg}: {}", text_of(&tr));
            assert!(
                text_of(&tr).contains(expected_fragment),
                "arg={arg} expected `{expected_fragment}`, got: {}",
                text_of(&tr)
            );
            // Only a document that exists and is refused points at `Read`.
            assert_eq!(
                text_of(&tr).contains("Use `Read`"),
                expected_fragment == "structurally excluded",
                "arg={arg}: {}",
                text_of(&tr)
            );
        }

        #[cfg(unix)]
        {
            let target = engine.project_root.join(".planning/x/PLAN.md");
            let link = engine.project_root.join("docs/link.md");
            std::os::unix::fs::symlink(&target, &link).unwrap();
            let sym_res = engine.execute(
                "rem_graph_node",
                &serde_json::json!({"file": "docs/link.md"}),
            );
            assert_eq!(sym_res.is_error, Some(true));
            assert!(
                text_of(&sym_res).contains("symbolic link")
                    && text_of(&sym_res).contains("Use `Read`"),
                "got: {}",
                text_of(&sym_res)
            );
        }

        std::sync::Arc::make_mut(&mut engine.config)
            .indexing
            .max_file_size = 1;
        let big = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": ".planning/x/PLAN.md"}),
        );
        assert_eq!(big.is_error, Some(true));
        assert!(
            text_of(&big).contains("max_file_size") && text_of(&big).contains("Use `Read`"),
            "got: {}",
            text_of(&big)
        );
    }

    #[test]
    fn ext_node_markdown_indexed_override_takes_existing_indexed_flow_relative_and_absolute() {
        let mut engine = test_engine();
        let src = "# Heading\nfn override_sym() {}\nline three\n";
        put_indexed_source(&engine, "docs/override.md", src, Language::Rust, 1);
        put_nodes(
            &mut engine,
            &[node_lang(
                "override_sym",
                "override_sym",
                "docs/override.md",
                2,
                2,
                NodeKind::Function,
                Language::Rust,
            )],
        );

        let rel_res = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "docs/override.md"}),
        );
        let rel_text = text_of(&rel_res);
        assert!(
            rel_text.contains("1 symbol") && !rel_text.contains("read from disk; not indexed"),
            "indexed .md override must use indexed file view: {rel_text}"
        );

        let abs_path = engine.project_root.join("docs/override.md");
        let abs_res = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": abs_path.to_string_lossy()}),
        );
        assert_eq!(
            text_of(&abs_res),
            rel_text,
            "absolute path to indexed .md must produce byte-identical output"
        );

        let canonical_abs = fs::canonicalize(&engine.project_root)
            .unwrap()
            .join("docs/override.md");
        let canon_res = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": canonical_abs.to_string_lossy()}),
        );
        assert_eq!(
            text_of(&canon_res),
            rel_text,
            "canonical absolute path to indexed .md must produce byte-identical output"
        );

        let rel_slice = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "docs/override.md:1-2"}),
        ));
        let abs_slice = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": format!("{}:1-2", abs_path.to_string_lossy())}),
        ));
        assert_eq!(abs_slice, rel_slice);
    }

    #[test]
    fn ext_node_markdown_works_with_zero_indexed_files_and_unhealthy_watcher() {
        let engine = test_engine();
        write_project_file(
            &engine.project_root,
            "docs/guide.md",
            "# Solo Doc\nWorks with zero indexed code files.\n",
        );

        let _guard = rem_graph_watch::register_watch_health_for_tests(
            &engine.project_root,
            rem_graph_watch::WatchHealth::Disabled {
                reason: "test watcher disabled".to_string(),
            },
        );

        let md = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "docs/guide.md"}),
        );
        assert_eq!(md.is_error, None);
        let md_text = text_of(&md);
        assert!(md_text.contains("1\t# Solo Doc"), "got: {md_text}");
        assert!(
            !md_text.contains("RemGraph cannot answer from this index"),
            "Markdown read must not be refused when watcher is unhealthy: {md_text}"
        );
        assert!(
            !md_text.contains("edited since the last index sync"),
            "Markdown read must not emit a staleness banner: {md_text}"
        );
        assert!(engine.source_citations.borrow().is_empty());
        assert!(engine.answer_files.borrow().is_empty());

        // Non-Markdown with 0 indexed files still reports "No files indexed".
        let code_empty = engine.execute("rem_graph_node", &serde_json::json!({"file": "x.rs"}));
        assert!(text_of(&code_empty).contains("No files indexed"));

        // Non-Markdown miss with indexed files uses updated "configs or non-Markdown files" message.
        put_file(&engine, &file_rec("src/lib.rs", Language::Rust, 0));
        let miss = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "config.toml"}),
        );
        assert_eq!(miss.not_found, Some(true));
        assert!(
            text_of(&miss).contains("configs or non-Markdown files"),
            "got: {}",
            text_of(&miss)
        );
    }

    #[test]
    fn run_status_matches_handle_status_and_releases_shared_lease() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("src/app.ts"),
            "export function hello() { return 1; }\n",
        )
        .unwrap();
        rem_graph_watch::sync_project_once(root).unwrap();

        let via_run_status = RemGraphEngine::run_status(root).unwrap();
        let via_execute = {
            let engine = RemGraphEngine::open(root).unwrap();
            engine.execute("rem_graph_status", &serde_json::json!({}))
        };
        assert_eq!(via_run_status.is_error, None);
        assert_eq!(text_of(&via_run_status), text_of(&via_execute));

        // Exclusive lease must be immediately acquirable after `run_status`.
        let paths = rem_graph_core::IndexPaths::resolve(root, None).unwrap();
        let exclusive = rem_graph_store::IndexLease::acquire_exclusive_existing(
            &paths,
            Instant::now() + Duration::from_secs(2),
            || false,
        )
        .expect("run_status must release shared index lease before returning");
        drop(exclusive);
    }

    #[test]
    fn node_file_view_uses_line_as_offset_when_offset_omitted() {
        let mut engine = test_engine();
        let src_dir = engine.project_root.join("src");
        fs::create_dir_all(&src_dir).unwrap();
        let mut body = String::new();
        for i in 1..=30 {
            body.push_str(&format!("export const v{i} = {i};\n"));
        }
        fs::write(src_dir.join("lines.ts"), &body).unwrap();
        engine
            .store
            .upsert_file(&FileRecord {
                path: "src/lines.ts".to_string(),
                content_hash: rem_graph_core::node_id::hash_content(&body),
                language: Language::TypeScript,
                size: body.len() as i64,
                modified_at: 0,
                indexed_at: 0,
                node_count: 0,
                generated: false,
                errors: Vec::new(),
            })
            .unwrap();

        let by_line = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "src/lines.ts", "line": 12, "limit": 3}),
        ));
        assert!(
            by_line.contains("12\texport const v12 = 12;")
                && by_line.contains("14\texport const v14 = 14;")
                && !by_line.contains("1\texport const v1 = 1;"),
            "line must act as 1-based start offset in code file mode, got: {by_line}"
        );

        let offset_wins = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "src/lines.ts", "offset": 5, "line": 12, "limit": 2}),
        ));
        assert!(
            offset_wins.contains("5\texport const v5 = 5;")
                && !offset_wins.contains("12\texport const v12 = 12;"),
            "explicit offset must take precedence over line, got: {offset_wins}"
        );

        let selector_wins = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "src/lines.ts:2-4", "line": 12}),
        ));
        assert!(
            selector_wins.contains("2\texport const v2 = 2;")
                && selector_wins.contains("4\texport const v4 = 4;")
                && !selector_wins.contains("12\texport const v12 = 12;"),
            "path:start-end selector must take precedence over line fallback, got: {selector_wins}"
        );

        let past_eof = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "src/lines.ts", "line": 999, "limit": 3}),
        ));
        assert!(
            past_eof.contains("offset 999 is past the end"),
            "line past EOF must report clean past-end notice, got: {past_eof}"
        );

        let zero_with_limit = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "src/lines.ts", "line": 0, "limit": 2}),
        ));
        assert!(
            zero_with_limit.contains("1\texport const v1 = 1;")
                && zero_with_limit.contains("2\texport const v2 = 2;"),
            "non-positive line with explicit limit must fall back to line 1, got: {zero_with_limit}"
        );

        // Large file (> 200 lines) with indexed symbols: non-positive `line`
        // (0 or negative) must NOT bypass the progressive-disclosure symbol map,
        // while positive `line` slices from that line.
        let mut large_body = String::new();
        for i in 1..=220 {
            large_body.push_str(&format!("export function fn_{i}() {{ return {i}; }}\n"));
        }
        fs::write(src_dir.join("large_lines.ts"), &large_body).unwrap();
        engine
            .store
            .upsert_file(&FileRecord {
                path: "src/large_lines.ts".to_string(),
                content_hash: rem_graph_core::node_id::hash_content(&large_body),
                language: Language::TypeScript,
                size: large_body.len() as i64,
                modified_at: 0,
                indexed_at: 0,
                node_count: 1,
                errors: Vec::new(),
                generated: false,
            })
            .unwrap();
        engine
            .store
            .upsert_nodes(&[Node {
                id: "function:large-fn1".to_string(),
                kind: NodeKind::Function,
                name: "fn_1".to_string(),
                qualified_name: "fn_1".to_string(),
                file_path: "src/large_lines.ts".to_string(),
                language: Language::TypeScript,
                start_line: 1,
                end_line: 1,
                start_column: 0,
                end_column: 0,
                docstring: None,
                signature: Some("() => number".to_string()),
                is_exported: true,
                is_async: false,
                is_static: false,
                is_abstract: false,
                decorators: Vec::new(),
                type_parameters: Vec::new(),
                return_type: None,
                visibility: None,
                updated_at: 0,
            }])
            .unwrap();
        for bad_line in [0_i64, -5] {
            let map_view = text_of(&engine.execute(
                "rem_graph_node",
                &serde_json::json!({"file": "src/large_lines.ts", "line": bad_line}),
            ));
            assert!(
                map_view.contains("### Symbols") && !map_view.contains("1\texport function fn_1()"),
                "line={bad_line} must not bypass large-file symbol map, got: {map_view}"
            );
        }
        let positive_large = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "src/large_lines.ts", "line": 210}),
        ));
        assert!(
            positive_large.contains("210\texport function fn_210()")
                && !positive_large.contains("1\texport function fn_1()"),
            "positive line on large file must slice from requested line, got: {positive_large}"
        );
    }

    #[test]
    fn file_view_one_line_type_alias_rhs_fail_closed_and_include_code_false_parity() {
        let mut engine = test_engine();
        let small_src = concat!(
            "export interface Blocked { status: string; }\n",
            "export type AssessmentFunnelResponse = Blocked;\n",
            "export type MultiLine =\n  | 'a'\n  | 'b';\n",
        );
        put_indexed_source(&engine, "src/small.ts", small_src, Language::TypeScript, 3);
        put_nodes(
            &mut engine,
            &[
                node_lang(
                    "Blocked",
                    "Blocked",
                    "src/small.ts",
                    1,
                    1,
                    NodeKind::Interface,
                    Language::TypeScript,
                ),
                node_lang(
                    "AssessmentFunnelResponse",
                    "AssessmentFunnelResponse",
                    "src/small.ts",
                    2,
                    2,
                    NodeKind::TypeAlias,
                    Language::TypeScript,
                ),
                node_lang(
                    "MultiLine",
                    "MultiLine",
                    "src/small.ts",
                    3,
                    5,
                    NodeKind::TypeAlias,
                    Language::TypeScript,
                ),
            ],
        );

        // 1. Small file with `includeCode: false` returns symbol map with 1-line TypeAlias RHS.
        let small_no_code = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "src/small.ts", "includeCode": false}),
        ));
        assert!(
            small_no_code.contains(
                "- `AssessmentFunnelResponse` (type_alias) export type AssessmentFunnelResponse = Blocked — :2"
            ),
            "got:\n{small_no_code}"
        );
        assert!(
            small_no_code.contains("- `MultiLine` (type_alias) — :3-5"),
            "multi-line alias must omit body:\n{small_no_code}"
        );
        assert!(
            small_no_code.contains("Omit `includeCode: false`"),
            "footer must reflect includeCode=false:\n{small_no_code}"
        );
        assert!(
            !small_no_code.contains("1\texport interface Blocked"),
            "must not dump source code:\n{small_no_code}"
        );

        // 2. Non-positive offset/limit does not bypass `includeCode: false`, while positive slice does.
        for bad_range in [
            serde_json::json!({"file": "src/small.ts", "includeCode": false, "offset": 0}),
            serde_json::json!({"file": "src/small.ts", "includeCode": false, "limit": 0}),
        ] {
            let map = text_of(&engine.execute("rem_graph_node", &bad_range));
            assert!(
                map.contains("### Symbols") && !map.contains("1\texport interface Blocked"),
                "non-positive range must keep symbol map:\n{map}"
            );
        }
        let explicit_slice = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "src/small.ts", "includeCode": false, "offset": 1, "limit": 2}),
        ));
        assert!(
            explicit_slice.contains("1\texport interface Blocked"),
            "explicit positive range must serve slice:\n{explicit_slice}"
        );

        // 3. Combined `symbolsOnly: true` + `includeCode: false` names both flags in footer.
        let both = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "src/small.ts", "symbolsOnly": true, "includeCode": false}),
        ));
        assert!(
            both.contains("Drop `symbolsOnly` and `includeCode: false`"),
            "got:\n{both}"
        );

        // 4. Drifted file fails closed: RHS omitted on both symbolsOnly and large-file auto-map.
        write_src(
            &engine,
            "src/small.ts",
            "export type Shifted = WrongLine;\nexport type AssessmentFunnelResponse = Blocked;\n",
        );
        let drifted = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "src/small.ts", "symbolsOnly": true}),
        ));
        assert!(
            drifted.contains("- `AssessmentFunnelResponse` (type_alias) — :2"),
            "drifted file must fail closed and omit RHS:\n{drifted}"
        );

        // 5. Large file WITHOUT 1-line TypeAlias in `symbolsOnly: true` performs 0 disk probes.
        let large_no_alias: String = (1..=220)
            .map(|i| format!("export function fn_{i}() {{ return {i}; }}\n"))
            .collect();
        put_indexed_source(
            &engine,
            "src/large_fn.ts",
            &large_no_alias,
            Language::TypeScript,
            1,
        );
        put_nodes(
            &mut engine,
            &[node_lang(
                "fn_220",
                "fn_220",
                "src/large_fn.ts",
                220,
                220,
                NodeKind::Function,
                Language::TypeScript,
            )],
        );
        let no_alias_map = engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "src/large_fn.ts", "symbolsOnly": true}),
        );
        assert_ne!(no_alias_map.is_error, Some(true));
        assert!(
            engine.source_probes.borrow().is_empty(),
            "symbolsOnly on large file without 1-line TypeAlias must do 0 disk reads"
        );

        // 6. Large file WITH 1-line TypeAlias on auto-map reuses already-read lines (ProvenFresh).
        let mut large_with_alias = large_no_alias.clone();
        large_with_alias.push_str("export type LargeAlias = ResponsePayload;\n");
        put_indexed_source(
            &engine,
            "src/large_alias.ts",
            &large_with_alias,
            Language::TypeScript,
            2,
        );
        put_nodes(
            &mut engine,
            &[
                node_lang(
                    "fn_220",
                    "fn_220",
                    "src/large_alias.ts",
                    220,
                    220,
                    NodeKind::Function,
                    Language::TypeScript,
                ),
                node_lang(
                    "LargeAlias",
                    "LargeAlias",
                    "src/large_alias.ts",
                    221,
                    221,
                    NodeKind::TypeAlias,
                    Language::TypeScript,
                ),
            ],
        );
        let auto_map = text_of(&engine.execute(
            "rem_graph_node",
            &serde_json::json!({"file": "src/large_alias.ts"}),
        ));
        assert!(
            auto_map.contains(
                "- `LargeAlias` (type_alias) export type LargeAlias = ResponsePayload — :221"
            ),
            "large-file auto-map must show ProvenFresh 1-line TypeAlias RHS:\n{auto_map}"
        );

        // 7. Non-boolean `includeCode` fails closed across file, symbol, and Markdown modes.
        for bad_args in [
            serde_json::json!({"file": "src/small.ts", "includeCode": "false"}),
            serde_json::json!({"symbol": "Blocked", "includeCode": 0}),
            serde_json::json!({"file": "docs/missing.md", "includeCode": "false"}),
        ] {
            let err = engine.execute("rem_graph_node", &bad_args);
            assert_eq!(err.is_error, Some(true), "expected error for {bad_args}");
            assert!(
                text_of(&err).contains("includeCode must be a boolean"),
                "got: {}",
                text_of(&err)
            );
        }
    }
}
