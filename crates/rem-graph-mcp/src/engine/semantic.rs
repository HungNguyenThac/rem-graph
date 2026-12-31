//! `rem_graph_semantic` handler and chunk-retrieval helpers on [`RemGraphEngine`].

use std::collections::{HashMap, HashSet};

use rem_graph_core::flows::Flows;
use rem_graph_core::terms::Expansion;
use rem_graph_core::types::Node;
use serde_json::Value;

use crate::declarations::resolve_terms;
use crate::engine::{RemGraphEngine, query_embedding, require_string, search};
use crate::protocol::ToolResult;

/// `rem_graph_semantic` results by default (Semble's `search` `top_k`).
const SEMANTIC_DEFAULT_TOP_K: usize = 5;
/// The most results one `rem_graph_semantic` call returns.
const SEMANTIC_MAX_TOP_K: u64 = 100;
/// Default lines per `rem_graph_semantic` result (`0` = locations + symbols +
/// matched terms only; callers may pass `maxSnippetLines: N` or `null`).
const SEMANTIC_SNIPPET_LINES: usize = 0;

impl RemGraphEngine {
    /// Each distinct name of the applied phrases, in order, with what it stands
    /// for in the index and the underlying batched [`crate::flows::Names`]
    /// lookup. `None` when no phrase matched or when the index cannot be asked.
    fn applied_terms<'t>(
        &self,
        terms: &'t Expansion,
    ) -> Option<(
        crate::flows::Names,
        Vec<(&'t str, crate::flows::Resolution)>,
    )> {
        if terms.matched.is_empty() {
            return None;
        }
        let names = terms.matched.iter().flat_map(|m| &m.names);
        match resolve_terms(&self.store, names.map(String::as_str)) {
            Ok(resolved) => Some(resolved),
            Err(error) => {
                tracing::warn!("terms not checked: {error:#}");
                None
            }
        }
    }

    /// The stored chunks to search. `None` when semantic search is off or the
    /// index has no chunks.
    pub(super) fn searchable_chunks(&self) -> Option<crate::semantic::StoreSource<'_>> {
        if !rem_graph_watch::chunks::semantic_enabled() {
            return None;
        }
        crate::semantic::chunk_source(&self.store)
    }

    /// The hybrid search's best chunks for `query` with their scores, as
    /// `explore` ranks them before mapping chunks to symbols.
    pub(super) fn top_chunks(
        &self,
        source: &crate::semantic::StoreSource<'_>,
        query: &str,
        top_k: usize,
    ) -> Vec<(rem_graph_embed::search::ChunkMeta, f64)> {
        let query_vec = query_embedding(&self.store, query);
        rem_graph_embed::search::search_source(source, query, &query_vec, top_k, &|c| {
            self.project_source(&c.meta.file_path)
                .verified_span(c.meta.start_line, c.meta.end_line)
        })
        .into_iter()
        .map(|(c, score)| (c.meta, score))
        .collect()
    }

    /// `rem_graph_semantic`: Semble's `search` over the stored chunks, the
    /// locating half of explore with no graph. The text is Semble's MCP JSON
    /// (`format_results`): `{query, results: [{file_path, start_line,
    /// end_line, score, symbols, content?}]}`, or `{"error": "No results
    /// found."}`. `symbols` (additive) names the graph symbols the chunk maps
    /// to, as explore seeds them, so the caller can pass them on. `related`
    /// (additive, only for a query that spells a defined name) lists that
    /// name's graph neighbors the chunks do not hold.
    ///
    /// The question is searched as asked. The terms table adds no word to it:
    /// the last result, with score 0, is the definition of a name it gives
    /// (see [`crate::semantic::term_definitions`]), so a wrong entry costs that
    /// one result.
    ///
    /// `maxSnippetLines` defaults to `0` (locations only); pass a positive
    /// integer for `N` lines or `null` for the whole chunk. A file that may have
    /// changed since its sync keeps its location but no content: its stored
    /// lines may be stale.
    pub(super) fn handle_semantic(&self, args: &Value) -> anyhow::Result<ToolResult> {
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
        let asked = query.trim();
        let (terms, _) = self.expand_terms(asked);
        let flows = self.load_flows();
        let Some(source) = self.searchable_chunks() else {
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
                self.flow_mentions(flows, &[], Some(asked), |mentions| {
                    if let Some(section) = crate::flows::section(&mentions) {
                        message = format!("{message}\n\n{section}");
                    }
                });
            }
            return Ok(ToolResult::error(message));
        };
        let (preloaded_names, applied) = match self.applied_terms(&terms) {
            Some((names, resolved)) => (Some(names), resolved),
            None => (None, Vec::new()),
        };
        let mut ranked = self.top_chunks(&source, asked, top_k);
        let definitions = if applied.is_empty() {
            Vec::new()
        } else {
            crate::semantic::term_definitions(&source, &applied, &ranked, top_k)
        };
        // Release held `Arc<Embeddings>` / `Arc<LayerView>` before rendering,
        // `related`, and `flows` so memory-pressure eviction can reclaim them
        // sooner in long-lived daemons.
        drop(source);
        if !definitions.is_empty() {
            ranked.truncate(top_k.saturating_sub(1));
        }
        let located = ranked.len();
        ranked.extend(definitions.iter().map(|(_, chunk)| (chunk.clone(), 0.0)));
        let missing: HashSet<&str> = applied
            .iter()
            .filter(|(_, found)| found.status == crate::flows::Status::Missing)
            .map(|(name, _)| *name)
            .collect();
        let add_terms = |answer: &mut Value| {
            if terms.matched.is_empty() {
                return;
            }
            answer["terms"] = terms
                .matched
                .iter()
                .map(|m| {
                    let mut entry = serde_json::json!(m);
                    let gone: Vec<&String> = m
                        .names
                        .iter()
                        .filter(|name| missing.contains(name.as_str()))
                        .collect();
                    if !gone.is_empty() {
                        entry["missing"] = serde_json::json!(gone);
                    }
                    entry
                })
                .collect();
        };
        if ranked.is_empty() {
            let mut answer = serde_json::json!({ "error": "No results found." });
            add_terms(&mut answer);
            if let Some(flows) = &flows {
                self.add_flows(&mut answer, flows, &[], asked);
            }
            return Ok(ToolResult::text(answer.to_string()));
        }
        self.answer_files
            .borrow_mut()
            .extend(ranked.iter().map(|(c, _)| c.file_path.clone()));
        let ranked_paths: Vec<&str> = ranked.iter().map(|(c, _)| c.file_path.as_str()).collect();
        let by_file: HashMap<String, Vec<Node>> = self
            .store
            .nodes_by_file_paths(&ranked_paths)
            .unwrap_or_default();
        // The symbols of the answer, best result first.
        let mut held: Vec<Node> = Vec::new();
        // Where the first definition a term gives is in `held`.
        let mut defined_at: Option<usize> = None;
        let query_terms: Vec<String> = {
            let mut seen = HashSet::new();
            rem_graph_embed::bm25::tokenize(asked)
                .into_iter()
                .filter(|t| seen.insert(t.clone()))
                .collect()
        };
        let results: Vec<Value> = ranked
            .iter()
            .enumerate()
            .map(|(i, (c, score))| {
                let in_file = by_file.get(&c.file_path).map_or(&[][..], Vec::as_slice);
                let mut nodes = crate::semantic::chunk_nodes(c, in_file);
                // The symbols of a chunk may leave out the one it is shown for.
                if let Some((node, _)) = i.checked_sub(located).and_then(|i| definitions.get(i)) {
                    if i == located {
                        defined_at = Some(held.len());
                    }
                    nodes.retain(|n| n.id != node.id);
                    nodes.insert(0, node.clone());
                }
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
        let mut names = terms.spelled_names(&self.classify(asked).names);
        // A name only the table gives, and the index lost, would stand for
        // whatever else shares its last segment.
        names.retain(|name| !(missing.contains(name.as_str()) && terms.added.contains(name)));
        let covered: HashSet<&str> = applied.iter().map(|(name, _)| *name).collect();
        let preloaded = preloaded_names.as_ref().map(|n| (n, &covered));
        let related: Vec<Value> =
            crate::semantic::related_with_names(&self.store, &names, &shown, preloaded)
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
        add_terms(&mut answer);
        if !related.is_empty() {
            answer["related"] = Value::from(related);
        }
        let held_refs: Vec<&Node> = held.iter().collect();
        let batch_read = search::batch_hints_keeping(&self.store, &held_refs, 4, defined_at);
        if batch_read.len() >= 2 {
            answer["batchRead"] = serde_json::json!(batch_read);
        }
        if let Some(flows) = &flows {
            self.add_flows(&mut answer, flows, &held_refs, asked);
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
}
