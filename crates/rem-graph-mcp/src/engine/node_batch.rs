//! Unified `file#Symbol` inline pin parser and overload-safe, deduplicated,
//! streaming-budget batched `rem_graph_node(symbols: [...])` execution.

use std::collections::{BTreeSet, HashMap, HashSet};

use rem_graph_core::types::Node;
use rem_graph_graph::graph::GraphTraverser;

use super::{RemGraphEngine, file_path_matches_hint, matches_symbol, split_erlang_arity};
use crate::node::{
    BATCH_MAX_CHARS, BATCH_OVERLOAD_CAP, NodeRenderOpts, OVERLOAD_LIST_CAP, cut_to_byte_budget,
    format_overload_locator,
};
use crate::protocol::ToolResult;

/// Parse an inline `file#Symbol` pin (e.g. `src/sync/bounded.rs#Sender::send`,
/// `bounded.rs#send`, or `file.ts##privateField`).
///
/// Requires both sides to be non-empty and the left side to look like a file
/// path or filename (contains `/`, `\`, or `.`, does not start with `#`, and
/// has no whitespace). Safely ignores JS private fields (`#privateField`) and
/// Ruby/JSDoc class-member syntax (`Class#method`).
pub(crate) fn parse_inline_file_pin(raw: &str) -> Option<(&str, &str)> {
    // Preserve GitHub-style file line selectors (`file.ts#L5`, `file.ts#L5-L6`,
    // `file.ts#L5-6`) for file mode.
    if super::split_file_line_selector(raw).is_some() {
        return None;
    }
    let (file, sym) = raw.split_once('#')?;
    let file = file.trim();
    let sym = sym.trim();
    if file.is_empty() || sym.is_empty() || file.starts_with('#') {
        return None;
    }
    if file.chars().any(char::is_whitespace) {
        return None;
    }
    if !(file.contains('/') || file.contains('\\') || file.contains('.')) {
        return None;
    }
    Some((file, sym))
}

enum TargetResolution {
    Nodes(Vec<Node>),
    Overloaded(Vec<Node>),
    Missing(String),
    Duplicate,
}

fn format_batch_footer(omitted: &[&str]) -> String {
    format!(
        "\n\n... (output truncated — remaining symbols not shown: {})",
        omitted.join(", ")
    )
}

impl RemGraphEngine {
    /// Batched `rem_graph_node(symbols: [...])` implementation:
    /// 1. Resolves all targets via 1 batched `nodes_by_ids` + 1 batched
    ///    `nodes_by_names` seek (`O(S log N)`), supporting unified `file#Symbol`
    ///    inline pins.
    /// 2. Enforces [`BATCH_OVERLOAD_CAP`] (3) BEFORE any disk read, trail SQL,
    ///    or flow/staleness bookkeeping — overloaded names downgrade to a compact
    ///    locator list (<= 12 lines).
    /// 3. Deduplicates nodes across the batch by `node.id` in `O(1)`.
    /// 4. Fetches direct callers & callees in 1 batched `GraphTraverser` round
    ///    for only the surviving non-overloaded nodes (<= 30 nodes).
    /// 5. Streams rendered sections within [`BATCH_MAX_CHARS`] (24,000 B) on
    ///    target boundaries, never reading disk for budget-omitted targets, and
    ///    recording `note_symbols` / `load_node_term_labels` ONLY for emitted
    ///    non-overloaded nodes.
    pub(super) fn handle_node_symbols_batched(
        &self,
        names: &[&str],
        file_hint: Option<&str>,
        include_code: bool,
        show_trail: bool,
    ) -> anyhow::Result<ToolResult> {
        let parsed_targets: Vec<(&str, Option<&str>, &str)> = names
            .iter()
            .map(|&raw| match parse_inline_file_pin(raw) {
                Some((inline_file, sym)) => (raw, Some(inline_file), sym),
                None => (raw, None, raw),
            })
            .collect();

        // 1. Batched exact-ID and exact-name seeks (2 SQL queries for the whole batch).
        let id_candidates: Vec<String> = parsed_targets
            .iter()
            .map(|(_, _, sym)| (*sym).to_string())
            .collect();
        let by_id = self.store.nodes_by_ids(&id_candidates)?;

        let mut lookup_names: Vec<&str> = Vec::with_capacity(parsed_targets.len() * 2);
        for &(_, _, sym) in &parsed_targets {
            if by_id.contains_key(sym) {
                continue;
            }
            lookup_names.push(sym);
            let base = split_erlang_arity(sym).map_or(sym, |(b, _)| b);
            if base != sym {
                lookup_names.push(base);
            }
            if let Some(last) = base.rsplit(['.', '/', ':']).find(|part| !part.is_empty())
                && last != sym
                && last != base
            {
                lookup_names.push(last);
            }
        }
        let by_name = if lookup_names.is_empty() {
            HashMap::new()
        } else {
            self.store.nodes_by_names(lookup_names)?
        };

        // 2. Resolve each target, apply file pin(s), enforce overload cap, and dedup.
        let mut items: Vec<(&str, TargetResolution)> = Vec::with_capacity(parsed_targets.len());
        let mut any_resolved = false;
        let mut claimed_ids: HashSet<String> = HashSet::new();
        let mut render_nodes: Vec<Node> = Vec::new();
        let mut batch_ids: HashSet<String> = HashSet::new();

        for &(raw, inline_file, sym) in &parsed_targets {
            let mut matches: Vec<Node> = if let Some(node) = by_id.get(sym) {
                vec![node.clone()]
            } else {
                let is_qualified = sym.contains(['.', '/', ':']);
                let mut exact = Vec::new();
                if !is_qualified {
                    if let Some(rows) = by_name.get(sym) {
                        exact.extend(rows.iter().cloned());
                    }
                } else {
                    let mut seen_local: HashSet<String> = HashSet::new();
                    let base = split_erlang_arity(sym).map_or(sym, |(b, _)| b);
                    let last = base.rsplit(['.', '/', ':']).find(|part| !part.is_empty());
                    for key in [Some(sym), Some(base), last].into_iter().flatten() {
                        if let Some(rows) = by_name.get(key) {
                            for node in rows {
                                if matches_symbol(node, sym) && seen_local.insert(node.id.clone()) {
                                    exact.push(node.clone());
                                }
                            }
                        }
                    }
                    exact.sort_by(|a, b| {
                        (&a.file_path, a.start_line, &a.id).cmp(&(
                            &b.file_path,
                            b.start_line,
                            &b.id,
                        ))
                    });
                }
                if exact.is_empty() {
                    self.find_symbol_matches(sym)?
                } else {
                    self.sort_generated_last(&mut exact)?;
                    exact
                }
            };

            if matches.is_empty() {
                items.push((
                    raw,
                    TargetResolution::Missing(format!(
                        "Symbol \"{raw}\" not found in the codebase"
                    )),
                ));
                continue;
            }

            // Apply inline file pin and/or top-level `file` hint (intersection when both given).
            if inline_file.is_some() || file_hint.is_some() {
                matches.retain(|node| {
                    let ok_inline =
                        inline_file.is_none_or(|f| file_path_matches_hint(&node.file_path, f));
                    let ok_top =
                        file_hint.is_none_or(|f| file_path_matches_hint(&node.file_path, f));
                    ok_inline && ok_top
                });
                if matches.is_empty() {
                    let scope = match (inline_file, file_hint) {
                        (Some(f), _) | (None, Some(f)) => format!(" in \"{f}\""),
                        (None, None) => String::new(),
                    };
                    items.push((
                        raw,
                        TargetResolution::Missing(format!("Symbol \"{sym}\" not found{scope}")),
                    ));
                    continue;
                }
            }

            any_resolved = true;

            // Overload guard BEFORE any disk read, trail SQL, or flow/staleness tracking.
            if matches.len() > BATCH_OVERLOAD_CAP {
                items.push((raw, TargetResolution::Overloaded(matches)));
                continue;
            }

            // Cross-batch deduplication by `node.id`.
            let unique_nodes: Vec<Node> = matches
                .into_iter()
                .filter(|n| claimed_ids.insert(n.id.clone()))
                .collect();
            if unique_nodes.is_empty() {
                items.push((raw, TargetResolution::Duplicate));
                continue;
            }
            for node in &unique_nodes {
                batch_ids.insert(node.id.clone());
            }
            render_nodes.extend(unique_nodes.iter().cloned());
            items.push((raw, TargetResolution::Nodes(unique_nodes)));
        }

        if !any_resolved {
            let msg = items
                .into_iter()
                .filter_map(|(_, res)| match res {
                    TargetResolution::Missing(m) => Some(m),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n");
            return Ok(ToolResult::not_found_text(msg));
        }

        // 3. Batched direct trail fetch ONLY for surviving non-overloaded nodes.
        let (prefetched_callers, prefetched_callees) = if show_trail && !render_nodes.is_empty() {
            let traverser = GraphTraverser::new(&self.store);
            let id_refs: Vec<&str> = render_nodes.iter().map(|n| n.id.as_str()).collect();
            (
                Some(traverser.get_direct_callers_batch(&id_refs)?),
                Some(traverser.get_direct_callees_batch(&id_refs)?),
            )
        } else {
            (None, None)
        };

        let opts = NodeRenderOpts {
            include_code,
            show_trail,
            compact_trail_header: true,
            exclude_trail_ids: &batch_ids,
            prefetched_callers: prefetched_callers.as_ref(),
            prefetched_callees: prefetched_callees.as_ref(),
        };

        // 3b. Resolve term labels ONCE across surviving non-overloaded nodes (<= 30)
        // instead of repeating `Names::read` inside the per-target streaming loop.
        let batch_labels: HashMap<String, BTreeSet<String>> = if render_nodes.is_empty() {
            HashMap::new()
        } else {
            self.load_node_term_labels(&render_nodes)
        };

        // 4. Filter out Duplicate items so remaining-target lists and separators stay clean.
        let active_items: Vec<(&str, TargetResolution)> = items
            .into_iter()
            .filter(|(_, res)| !matches!(res, TargetResolution::Duplicate))
            .collect();
        let active_names: Vec<&str> = active_items.iter().map(|(raw, _)| *raw).collect();

        // 5. Stream sections within `BATCH_MAX_CHARS` (24,000 B) on target boundaries.
        const SEP: &str = "\n\n---\n\n";
        let mut acc = String::new();
        let mut emitted_nodes: Vec<Node> = Vec::new();
        let mut emitted_drifted: HashSet<String> = HashSet::new();
        let mut omitted: &[&str] = &[];

        for (idx, (raw, res)) in active_items.iter().enumerate() {
            let remaining_after = &active_names[idx + 1..];
            let next_footer_len = if remaining_after.is_empty() {
                0
            } else {
                format_batch_footer(remaining_after).len()
            };

            let citations_before = self.source_citations.borrow().clone();

            let (section_text, target_nodes): (String, Option<&[Node]>) = match res {
                TargetResolution::Nodes(nodes) => {
                    let rendered = self.render_node_matches(
                        raw,
                        nodes,
                        &opts,
                        &batch_labels,
                        &mut emitted_drifted,
                    )?;
                    (rendered, Some(nodes.as_slice()))
                }
                TargetResolution::Overloaded(matches) => (
                    format_overload_locator(raw, matches, OVERLOAD_LIST_CAP),
                    None,
                ),
                TargetResolution::Missing(miss) => (format!("> {miss}"), None),
                TargetResolution::Duplicate => continue,
            };

            if acc.is_empty() {
                let first_budget = BATCH_MAX_CHARS.saturating_sub(next_footer_len);
                if section_text.len() > first_budget {
                    let cut = cut_to_byte_budget(
                        &section_text,
                        first_budget,
                        "\n\n... (output truncated)",
                    );
                    acc.push_str(&cut);
                    if let Some(nodes) = target_nodes {
                        emitted_nodes.extend(nodes.iter().cloned());
                    }
                    if !remaining_after.is_empty() {
                        omitted = remaining_after;
                        break;
                    }
                } else {
                    acc.push_str(&section_text);
                    if let Some(nodes) = target_nodes {
                        emitted_nodes.extend(nodes.iter().cloned());
                    }
                }
            } else {
                let candidate_len = acc.len() + SEP.len() + section_text.len() + next_footer_len;
                if candidate_len > BATCH_MAX_CHARS {
                    // Revert any source citation from this rejected target
                    // and stop immediately without reading disk for subsequent targets.
                    *self.source_citations.borrow_mut() = citations_before;
                    omitted = &active_names[idx..];
                    break;
                }
                acc.push_str(SEP);
                acc.push_str(&section_text);
                if let Some(nodes) = target_nodes {
                    emitted_nodes.extend(nodes.iter().cloned());
                }
            }
        }

        if !omitted.is_empty() {
            acc.push_str(&format_batch_footer(omitted));
        }

        // Only emitted, non-overloaded, non-omitted nodes contribute to flows/staleness.
        if !emitted_nodes.is_empty() {
            self.note_symbols(&emitted_nodes);
        }

        Ok(ToolResult::text(acc))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_inline_file_pin_handles_paths_private_fields_and_class_hash() {
        assert_eq!(
            parse_inline_file_pin("sync/mpsc/bounded.rs#Sender::send"),
            Some(("sync/mpsc/bounded.rs", "Sender::send"))
        );
        assert_eq!(
            parse_inline_file_pin("bounded.rs#send"),
            Some(("bounded.rs", "send"))
        );
        assert_eq!(
            parse_inline_file_pin("file.ts##privateField"),
            Some(("file.ts", "#privateField"))
        );
        assert_eq!(
            parse_inline_file_pin(r"src\win\mod.rs#foo"),
            Some((r"src\win\mod.rs", "foo"))
        );
        assert_eq!(parse_inline_file_pin("#privateField"), None);
        assert_eq!(parse_inline_file_pin("Class#method"), None);
        assert_eq!(parse_inline_file_pin("file.rs#"), None);
        assert_eq!(parse_inline_file_pin("bare_symbol"), None);
        assert_eq!(parse_inline_file_pin("has space.rs#sym"), None);
        assert_eq!(parse_inline_file_pin("src/math.ts#L5-L6"), None);
        assert_eq!(parse_inline_file_pin("math.ts#L5-6"), None);
        assert_eq!(parse_inline_file_pin("a.MDX#L3"), None);
    }

    #[test]
    fn batch_and_single_overload_caps_dedup_inline_pin_and_streaming_budget() {
        use rem_graph_core::config::Config;
        use rem_graph_core::deprioritize::DeprioritizeMatcher;
        use rem_graph_core::node_id::hash_content;
        use rem_graph_core::types::{FileRecord, Language, NodeKind};
        use rem_graph_store::Store;
        use serde_json::json;
        use std::cell::RefCell;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::env::temp_dir().join(format!("cg-node-batch-{}-{n}", std::process::id()));
        let index_dir = base.join(".rem-graph");
        std::fs::create_dir_all(base.join("src")).unwrap();
        std::fs::create_dir_all(&index_dir).unwrap();
        let mut store = Store::open(&index_dir.join("rem-graph.db")).unwrap();

        let mut all_nodes = Vec::new();
        // 15 definitions of `new` (triggers BOTH batch cap > 3 AND single cap > 10).
        for i in 0..15 {
            let rel = format!("src/n_{i}.rs");
            let src = format!("pub fn new() -> usize {{ {i} }}\n");
            std::fs::write(base.join(&rel), &src).unwrap();
            store
                .upsert_file(&FileRecord {
                    path: rel.clone(),
                    content_hash: hash_content(&src),
                    language: Language::Rust,
                    size: src.len() as i64,
                    modified_at: 0,
                    indexed_at: 0,
                    node_count: 1,
                    errors: Vec::new(),
                    generated: false,
                })
                .unwrap();
            all_nodes.push(Node {
                id: format!("function:new-{i}"),
                kind: NodeKind::Function,
                name: "new".to_string(),
                qualified_name: format!("Mod{i}::new"),
                file_path: rel,
                language: Language::Rust,
                start_line: 1,
                end_line: 1,
                start_column: 0,
                end_column: 0,
                docstring: None,
                signature: Some("pub fn new() -> usize".to_string()),
                is_exported: true,
                is_async: false,
                is_static: false,
                is_abstract: false,
                decorators: Vec::new(),
                type_parameters: Vec::new(),
                return_type: None,
                visibility: None,
                updated_at: 0,
            });
        }
        // 1 definition of `default_fn`, plus 3 large functions (~10 KB each) for streaming cut.
        let mut add_fn = |id: &str, name: &str, rel: &str, src: &str, lines: i64| {
            std::fs::write(base.join(rel), src).unwrap();
            store
                .upsert_file(&FileRecord {
                    path: rel.to_string(),
                    content_hash: hash_content(src),
                    language: Language::Rust,
                    size: src.len() as i64,
                    modified_at: 0,
                    indexed_at: 0,
                    node_count: 1,
                    errors: Vec::new(),
                    generated: false,
                })
                .unwrap();
            all_nodes.push(Node {
                id: id.to_string(),
                kind: NodeKind::Function,
                name: name.to_string(),
                qualified_name: name.to_string(),
                file_path: rel.to_string(),
                language: Language::Rust,
                start_line: 1,
                end_line: lines,
                start_column: 0,
                end_column: 0,
                docstring: None,
                signature: Some(format!("pub fn {name}()")),
                is_exported: true,
                is_async: false,
                is_static: false,
                is_abstract: false,
                decorators: Vec::new(),
                type_parameters: Vec::new(),
                return_type: None,
                visibility: None,
                updated_at: 0,
            });
        };
        add_fn(
            "function:def",
            "default_fn",
            "src/def.rs",
            "pub fn default_fn() -> usize { 42 }\n",
            1,
        );
        let big_body = format!(
            "pub fn big_one() {{\n{}}}\n",
            "    let _x = 1234567890_usize;\n".repeat(320)
        );
        add_fn("function:big1", "big_one", "src/big1.rs", &big_body, 322);
        let big_body2 = big_body.replace("big_one", "big_two");
        add_fn("function:big2", "big_two", "src/big2.rs", &big_body2, 322);
        let big_body3 = big_body.replace("big_one", "big_three");
        add_fn("function:big3", "big_three", "src/big3.rs", &big_body3, 322);
        store.upsert_nodes(&all_nodes).unwrap();

        let engine = RemGraphEngine {
            store,
            index_dir,
            project_root: base.clone(),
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
        };

        // 1. first_file_target ignores `file#Symbol`.
        assert_eq!(
            engine
                .first_file_target(&["src/n_3.rs#new".to_string()])
                .unwrap(),
            None
        );

        // 2. Single overload guard (> 10 defs): locator list only, 0 source probes.
        let single_over = engine.execute("rem_graph_node", &json!({ "symbol": "new" }));
        let single_text = &single_over.content[0].text;
        assert!(single_text.contains("15 definitions named \"new\""));
        assert!(single_text.contains("+3 more"));
        assert!(engine.source_probes.borrow().is_empty());

        // 3. Single inline `file#Symbol` pin resolves exactly one definition.
        let pinned = engine.execute("rem_graph_node", &json!({ "symbol": "src/n_3.rs#new" }));
        let pinned_text = &pinned.content[0].text;
        assert!(pinned_text.contains("src/n_3.rs:1"));
        assert!(pinned_text.contains("{ 3 }"));

        // 4. Batch `["new", "default_fn", "default_fn", "function:def"]`:
        //    `new` downgraded (0 disk read on n_*.rs), `default_fn` rendered ONCE!
        let batch = engine.execute(
            "rem_graph_node",
            &json!({ "symbols": ["new", "default_fn", "default_fn", "function:def"] }),
        );
        let batch_text = &batch.content[0].text;
        assert!(batch_text.len() <= BATCH_MAX_CHARS);
        assert!(batch_text.contains("15 definitions named \"new\""));
        assert_eq!(batch_text.matches("## default_fn (function)").count(), 1);
        assert!(!engine.source_probes.borrow().contains_key("src/n_0.rs"));

        // 5. Streaming cut invariant `output.len() <= BATCH_MAX_CHARS`, target 3 omitted & never read.
        let stream = engine.execute(
            "rem_graph_node",
            &json!({ "symbols": ["big_one", "big_two", "big_three"], "trail": false }),
        );
        let stream_text = &stream.content[0].text;
        assert!(
            stream_text.len() <= BATCH_MAX_CHARS,
            "streamed batch len {} exceeded {}",
            stream_text.len(),
            BATCH_MAX_CHARS
        );
        assert!(stream_text.contains("big_one"));
        assert!(stream_text.contains("remaining symbols not shown: big_three"));
        assert!(
            !engine
                .answer_symbols
                .borrow()
                .iter()
                .any(|n| n.name == "big_three"),
            "omitted target must not be recorded in answer_symbols"
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
