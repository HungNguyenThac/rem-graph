//! Unified `file#Symbol` inline pin parser and overload-safe, deduplicated,
//! streaming-budget batched `rem_graph_node(symbols: [...])` execution.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet};

use rem_graph_core::types::Node;
use rem_graph_graph::graph::{DIRECT_CALLER_KINDS_NO_IMPORTS, GraphTraverser};
pub(crate) use rem_graph_graph::symbol_lookup::normalize_member_hash_syntax;
use rem_graph_store::FilePinMatches;

use super::RemGraphEngine;
use super::node_pin::{
    PinPlan, PinTarget, SingleResolveOutcome, collect_pin_lookup_names, format_pin_not_found,
    normalize_file_hint,
};
use crate::node::{
    BATCH_OVERLOAD_CAP, BATCH_SMART_FOLD_MIN_TARGETS, NodeRenderOpts, OVERLOAD_LIST_CAP,
    SmartFoldSpec, cut_fenced_with_suffix, fit_flow_section, format_omitted_suffix,
    format_overload_locator, omitted_suffix_len, truncate_chars_ellipsis,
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

/// Maximum bytes reserved for the omitted-symbols footer so pathological
/// target strings can never push a batch past the active inline cap.
const BATCH_FOOTER_MAX_BYTES: usize = 360;

/// Headroom reserved inside the inline cap when the project declares flows,
/// so the closing `### Business flows` section fits without overflowing the
/// inline harness ceiling.
pub(super) const BATCH_FLOW_SECTION_RESERVE: usize = 550;

const BATCH_FOOTER_PREFIX: &str = "\n\n... (output truncated — remaining symbols not shown: ";

fn format_batch_footer(omitted: &[&str]) -> String {
    format_omitted_suffix(BATCH_FOOTER_PREFIX, omitted, BATCH_FOOTER_MAX_BYTES - 1) + ")"
}

fn batch_footer_len(omitted: &[&str]) -> usize {
    omitted_suffix_len(BATCH_FOOTER_PREFIX, omitted, BATCH_FOOTER_MAX_BYTES - 1) + 1
}

fn format_first_truncated_footer(first_raw: &str, omitted: &[&str]) -> String {
    let shown_first = truncate_chars_ellipsis(first_raw, 80);
    if omitted.is_empty() {
        format!(
            "\n\n... (output truncated — call rem_graph_node with `symbol: \"{shown_first}\", maxChars: 0` for the full body)"
        )
    } else {
        let prefix = format!(
            "\n\n... (output truncated — call `symbol: \"{shown_first}\", maxChars: 0` for full body; remaining symbols not shown: "
        );
        format_omitted_suffix(&prefix, omitted, BATCH_FOOTER_MAX_BYTES + 120 - 1) + ")"
    }
}

impl RemGraphEngine {
    /// Batched `rem_graph_node(symbols: [...])` implementation:
    /// 1. Classifies every target BEFORE querying `nodes`:
    ///    - Pin-first targets (`1..=PIN_FIRST_FILE_CAP` files) resolve via ONE
    ///      batched `nodes_by_file_paths_and_keys` (`idx_nodes_file_line`),
    ///      bypassing global `nodes_by_ids`/`nodes_by_names`/`search_nodes_fuzzy`.
    ///    - Missing file pins (`0` files) fail immediately with 0 `nodes` SQL.
    ///    - Unpinned and broad-pin (`> PIN_FIRST_FILE_CAP`, e.g. `index.ts`)
    ///      targets share ONE batched `nodes_by_ids` + `nodes_by_names` round
    ///      with scoped fuzzy fallback.
    /// 2. Enforces [`BATCH_OVERLOAD_CAP`] (3) BEFORE any disk read, trail SQL,
    ///    or flow/staleness bookkeeping — overloaded names downgrade to a compact
    ///    locator list (<= 12 lines) and deduplicate by resolved `node.id` list.
    /// 3. Deduplicates nodes across the batch by `node.id` in `O(1)`.
    /// 4. Fetches direct callers & callees in 1 batched `GraphTraverser` round
    ///    for only the surviving non-overloaded nodes (<= 30 nodes).
    /// 5. Streams rendered sections within `budget.batch_max_bytes` on
    ///    target boundaries, stopping before reading disk for subsequent
    ///    budget-omitted targets, and recording `note_symbols` /
    ///    `load_node_term_labels` ONLY for emitted non-overloaded nodes.
    pub(super) fn handle_node_symbols_batched(
        &self,
        names: &[&str],
        file_hint: Option<&str>,
        include_code: bool,
        show_trail: bool,
        budget: rem_graph_core::config::NodeOutputBudget,
    ) -> anyhow::Result<ToolResult> {
        struct ParsedTarget<'a> {
            raw: &'a str,
            inline_file: Option<&'a str>,
            inline_norm: Option<String>,
            sym: &'a str,
            normalized: Cow<'a, str>,
            plan: PinPlan,
        }

        let top_norm = file_hint.map(|f| normalize_file_hint(&self.project_root, f));
        let split_entries: Vec<(&str, Option<&str>, &str)> = names
            .iter()
            .map(|&raw| match parse_inline_file_pin(raw) {
                Some((f, s)) => (raw, Some(f), s),
                None => (raw, None, raw),
            })
            .collect();
        let any_pinned =
            top_norm.is_some() || split_entries.iter().any(|(_, inline, _)| inline.is_some());
        let has_files = if any_pinned {
            self.store.has_files()?
        } else {
            false
        };
        let mut pin_cache: HashMap<String, FilePinMatches> = HashMap::new();

        let mut parsed_targets: Vec<ParsedTarget<'_>> = Vec::with_capacity(names.len());
        let mut pinned_files_batch: Vec<String> = Vec::new();
        let mut pinned_ids_batch: Vec<&str> = Vec::new();
        let mut pinned_names_batch: Vec<String> = Vec::new();
        let mut global_id_candidates: Vec<String> = Vec::new();

        for (raw, inline_file, sym) in split_entries {
            let inline_norm = inline_file.map(|f| normalize_file_hint(&self.project_root, f));
            let normalized = normalize_member_hash_syntax(sym);
            let plan = self.resolve_pin_plan(
                has_files,
                inline_norm.as_deref(),
                top_norm.as_deref(),
                &mut pin_cache,
            )?;
            match &plan {
                PinPlan::PinResolved(paths) => {
                    pinned_files_batch.extend(paths.iter().cloned());
                    pinned_ids_batch.push(sym);
                    let mut keys: Vec<&str> = Vec::with_capacity(4);
                    collect_pin_lookup_names(sym, normalized.as_ref(), &mut keys);
                    pinned_names_batch.extend(keys.into_iter().map(str::to_string));
                }
                PinPlan::Unpinned | PinPlan::PinOverflow => {
                    global_id_candidates.push(sym.to_string());
                }
                PinPlan::PinEmpty => {}
            }
            parsed_targets.push(ParsedTarget {
                raw,
                inline_file,
                inline_norm,
                sym,
                normalized,
                plan,
            });
        }

        // 1a. ONE batched pin-first fetch for all `PinResolved` targets (`idx_nodes_file_line`).
        let prefetched_pinned: HashMap<String, Vec<Node>> = if pinned_files_batch.is_empty() {
            HashMap::new()
        } else {
            let file_refs: Vec<&str> = pinned_files_batch.iter().map(String::as_str).collect();
            let name_refs: Vec<&str> = pinned_names_batch.iter().map(String::as_str).collect();
            self.store
                .nodes_by_file_paths_and_keys(&file_refs, &pinned_ids_batch, &name_refs)?
        };

        // 1b. ONE batched global exact-ID + exact-name round for `Unpinned` + `PinOverflow`.
        let by_id = if global_id_candidates.is_empty() {
            HashMap::new()
        } else {
            self.store.nodes_by_ids(&global_id_candidates)?
        };

        let mut bare_lookup_names: Vec<&str> = Vec::new();
        for target in &parsed_targets {
            if !matches!(target.plan, PinPlan::Unpinned | PinPlan::PinOverflow) {
                continue;
            }
            if by_id.contains_key(target.sym) || target.normalized.contains(['.', '/', ':']) {
                continue;
            }
            bare_lookup_names.push(target.normalized.as_ref());
        }
        let by_name = if bare_lookup_names.is_empty() {
            HashMap::new()
        } else {
            self.store.nodes_by_names(bare_lookup_names)?
        };

        // 2. Resolve each target, enforce overload cap, and deduplicate.
        let mut items: Vec<(&str, TargetResolution)> = Vec::with_capacity(parsed_targets.len());
        let mut any_resolved = false;
        let mut claimed_ids: HashSet<String> = HashSet::new();
        let mut seen_overloaded: HashSet<Vec<String>> = HashSet::new();
        let mut render_nodes: Vec<Node> = Vec::new();
        let mut batch_ids: HashSet<String> = HashSet::new();
        let mut fuzzy_cache = HashMap::new();

        for target in &parsed_targets {
            let pin_target = PinTarget {
                raw: target.raw,
                sym: target.sym,
                normalized: target.normalized.as_ref(),
                inline_file: target.inline_file,
                inline_norm: target.inline_norm.as_deref(),
                file_hint,
                top_norm: top_norm.as_deref(),
                line_hint: None,
            };
            let matches: Vec<Node> = match &target.plan {
                PinPlan::PinEmpty => {
                    items.push((
                        target.raw,
                        TargetResolution::Missing(format_pin_not_found(
                            target.sym,
                            target.inline_file,
                            file_hint,
                            None,
                        )),
                    ));
                    continue;
                }
                PinPlan::PinResolved(paths) => match self.resolve_pinned_target_in_memory(
                    &pin_target,
                    paths,
                    &prefetched_pinned,
                    &mut fuzzy_cache,
                )? {
                    SingleResolveOutcome::Found(nodes) => nodes,
                    SingleResolveOutcome::NotFound(msg) => {
                        items.push((target.raw, TargetResolution::Missing(msg)));
                        continue;
                    }
                },
                PinPlan::Unpinned | PinPlan::PinOverflow => {
                    let prefetched_exact = by_name
                        .get(target.normalized.as_ref())
                        .map_or(&[][..], Vec::as_slice);
                    match self.resolve_global_target(
                        &pin_target,
                        Some(by_id.get(target.sym)),
                        Some(prefetched_exact),
                    )? {
                        SingleResolveOutcome::Found(nodes) => nodes,
                        SingleResolveOutcome::NotFound(msg) => {
                            items.push((target.raw, TargetResolution::Missing(msg)));
                            continue;
                        }
                    }
                }
            };

            any_resolved = true;

            // Overload guard BEFORE any disk read, trail SQL, or flow/staleness tracking.
            // Deduplicate by the deterministically sorted list of resolved node IDs so
            // equivalent pin/syntax spellings (`Class#m` vs `Class::m`, `src/a.ts#m` vs `a.ts#m`)
            // never emit duplicate locator sections.
            if matches.len() > BATCH_OVERLOAD_CAP {
                let overload_key: Vec<String> = matches.iter().map(|n| n.id.clone()).collect();
                if seen_overloaded.insert(overload_key) {
                    items.push((target.raw, TargetResolution::Overloaded(matches)));
                } else {
                    items.push((target.raw, TargetResolution::Duplicate));
                }
                continue;
            }

            // Cross-batch deduplication by `node.id`.
            let unique_nodes: Vec<Node> = matches
                .into_iter()
                .filter(|n| claimed_ids.insert(n.id.clone()))
                .collect();
            if unique_nodes.is_empty() {
                items.push((target.raw, TargetResolution::Duplicate));
                continue;
            }
            for node in &unique_nodes {
                batch_ids.insert(node.id.clone());
            }
            render_nodes.extend(unique_nodes.iter().cloned());
            items.push((target.raw, TargetResolution::Nodes(unique_nodes)));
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
        let (prefetched_callers, prefetched_callees) =
            if show_trail && !render_nodes.is_empty() {
                let traverser = GraphTraverser::new(&self.store);
                let id_refs: Vec<&str> = render_nodes.iter().map(|n| n.id.as_str()).collect();
                (
                    Some(traverser.get_direct_callers_batch_kinds(
                        &id_refs,
                        &DIRECT_CALLER_KINDS_NO_IMPORTS,
                    )?),
                    Some(traverser.get_direct_callees_batch(&id_refs)?),
                )
            } else {
                (None, None)
            };

        // 3b. Resolve term labels ONCE across surviving non-overloaded nodes (<= 30)
        // instead of repeating `Names::read` inside the per-target streaming loop.
        let batch_labels: HashMap<String, BTreeSet<String>> = if render_nodes.is_empty() {
            HashMap::new()
        } else {
            self.load_node_term_labels(&render_nodes)
        };

        // 4. Filter out Duplicate items so remaining-target lists, smart-fold
        // threshold checks, and separators reflect distinct active targets.
        let active_items: Vec<(&str, TargetResolution)> = items
            .into_iter()
            .filter(|(_, res)| !matches!(res, TargetResolution::Duplicate))
            .collect();
        let active_names: Vec<&str> = active_items.iter().map(|(raw, _)| *raw).collect();

        // 5. Stream sections within `budget.max_bytes` (default 24,000 B for 2+ symbols,
        // configurable via `maxChars` / `REM_GRAPH_NODE_MAX_CHARS` / `[node] max_output_chars`).
        // Only count genuinely resolved `Nodes` targets toward the 3-target
        // smart-fold threshold so `["long_fn", "typo1", "typo2"]` never folds
        // the sole real symbol.
        let resolved_node_targets = active_items
            .iter()
            .filter(|(_, res)| matches!(res, TargetResolution::Nodes(_)))
            .count();
        let batch_cap = if resolved_node_targets >= 2 {
            budget.batch_max_bytes
        } else {
            budget.max_bytes
        };
        let smart_fold = (include_code
            && budget.smart_fold_enabled
            && resolved_node_targets >= BATCH_SMART_FOLD_MIN_TARGETS)
            .then(|| SmartFoldSpec::for_batch_budget(batch_cap));
        let mut opts = NodeRenderOpts {
            include_code,
            show_trail,
            compact_trail_header: true,
            smart_fold: None,
            exclude_trail_ids: &batch_ids,
            prefetched_callers: prefetched_callers.as_ref(),
            prefetched_callees: prefetched_callees.as_ref(),
        };

        // Pre-probe declared flows ONCE (reused by `take_flow_section()` below with zero
        // extra disk reads) and only reserve flow headroom when at least one
        // rendered node passes the zero-SQL `any_step_may_match` check.
        let loaded_flows = self.load_flows();
        let flow_reserve = if loaded_flows
            .as_ref()
            .is_some_and(|flows| crate::flows::any_step_may_match(flows, &render_nodes))
        {
            BATCH_FLOW_SECTION_RESERVE.min(batch_cap / 5)
        } else {
            0
        };
        self.answer_flows.replace(Some(loaded_flows));
        let stream_budget = batch_cap.saturating_sub(flow_reserve);

        const SEP: &str = "\n\n---\n\n";
        let citations_before = self.source_citations.borrow().clone();
        // Whole bodies first; fold only when they do not all fit.
        let (mut acc, emitted_nodes, omitted, first_was_truncated) = loop {
            let mut acc = String::new();
            let mut emitted_nodes: Vec<Node> = Vec::new();
            let mut emitted_drifted: HashSet<String> = HashSet::new();
            let mut omitted: &[&str] = &[];
            let mut first_was_truncated = false;

            for (idx, (raw, res)) in active_items.iter().enumerate() {
                let remaining_after = &active_names[idx + 1..];
                let next_footer_len = if remaining_after.is_empty() {
                    0
                } else {
                    batch_footer_len(remaining_after)
                };

                // Swap `source_citations` out in O(1) so rejecting an overflowing
                // target restores the prior set without cloning the whole HashSet
                // on every iteration.
                let mut saved_citations = std::mem::take(&mut *self.source_citations.borrow_mut());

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
                        format_overload_locator(raw, matches, OVERLOAD_LIST_CAP, self.hints.search),
                        None,
                    ),
                    TargetResolution::Missing(miss) => (format!("> {miss}"), None),
                    TargetResolution::Duplicate => {
                        *self.source_citations.borrow_mut() = saved_citations;
                        continue;
                    }
                };

                if acc.is_empty() {
                    let first_budget = stream_budget.saturating_sub(next_footer_len);
                    if section_text.len() > first_budget {
                        // Never slice a drifted file while leaving a false "full CURRENT source
                        // (Read-parity)" header intact: detect actual drifted emission via
                        // `emitted_drifted` (guaranteed empty before target #1) rather than
                        // substring-matching source text.
                        if let Some(nodes) = target_nodes
                            && !emitted_drifted.is_empty()
                        {
                            let mut drifted_paths: Vec<String> = emitted_drifted.drain().collect();
                            drifted_paths.sort_unstable();
                            *self.source_citations.borrow_mut() = saved_citations;
                            let (combined, first_drifted) = self.render_drifted_overflow_safe(
                                raw,
                                nodes,
                                &opts,
                                &batch_labels,
                                &drifted_paths,
                                batch_cap,
                                "inline batch cap",
                            )?;
                            emitted_nodes.extend(nodes.iter().cloned());
                            if combined.len() <= first_budget {
                                // Downgraded note fits comfortably: keep streaming remaining targets.
                                acc.push_str(&combined);
                            } else {
                                let prefix = format!(
                                    "\n\n... (⚠ `{first_drifted}` changed on disk; output truncated — call `file: \"{first_drifted}\"` with `offset`/`limit`; remaining symbols not shown: "
                                );
                                let combined_footer = if remaining_after.is_empty() {
                                    format!(
                                        "\n\n... (⚠ `{first_drifted}` changed on disk; output truncated — call rem_graph_node with `file: \"{first_drifted}\"` and `offset`/`limit`, or Read it directly)"
                                    )
                                } else {
                                    format_omitted_suffix(
                                        &prefix,
                                        remaining_after,
                                        BATCH_FOOTER_MAX_BYTES + 160 - 1,
                                    ) + ")"
                                };
                                let cut = cut_fenced_with_suffix(
                                    &combined,
                                    stream_budget,
                                    &combined_footer,
                                );
                                acc.push_str(&cut);
                                first_was_truncated = true;
                                if !remaining_after.is_empty() {
                                    break;
                                }
                            }
                        } else {
                            let added = std::mem::take(&mut *self.source_citations.borrow_mut());
                            saved_citations.extend(added);
                            *self.source_citations.borrow_mut() = saved_citations;
                            // When target #1 itself fits inside `stream_budget` with room for a
                            // bounded remaining-symbols footer (only the un-squeezed `next_footer_len`
                            // overflowed), keep target #1 verbatim instead of falsely claiming it
                            // was truncated; otherwise cut with mandatory combined footer.
                            let footer_room = stream_budget.saturating_sub(section_text.len());
                            if !remaining_after.is_empty()
                                && section_text.len() <= stream_budget
                                && footer_room >= BATCH_FOOTER_PREFIX.len() + 20
                            {
                                let tight_footer = format_omitted_suffix(
                                    BATCH_FOOTER_PREFIX,
                                    remaining_after,
                                    footer_room - 1,
                                ) + ")";
                                acc.push_str(&section_text);
                                acc.push_str(&tight_footer);
                            } else {
                                let combined_footer =
                                    format_first_truncated_footer(raw, remaining_after);
                                let cut = cut_fenced_with_suffix(
                                    &section_text,
                                    stream_budget,
                                    &combined_footer,
                                );
                                acc.push_str(&cut);
                            }
                            first_was_truncated = true;
                            if let Some(nodes) = target_nodes {
                                emitted_nodes.extend(nodes.iter().cloned());
                            }
                            if !remaining_after.is_empty() {
                                break;
                            }
                        }
                    } else {
                        let added = std::mem::take(&mut *self.source_citations.borrow_mut());
                        saved_citations.extend(added);
                        *self.source_citations.borrow_mut() = saved_citations;
                        acc.push_str(&section_text);
                        if let Some(nodes) = target_nodes {
                            emitted_nodes.extend(nodes.iter().cloned());
                        }
                    }
                } else {
                    let candidate_len =
                        acc.len() + SEP.len() + section_text.len() + next_footer_len;
                    if candidate_len > stream_budget {
                        // Restore prior source citations in O(1) and stop immediately
                        // without reading disk for subsequent targets.
                        *self.source_citations.borrow_mut() = saved_citations;
                        omitted = &active_names[idx..];
                        break;
                    }
                    let added = std::mem::take(&mut *self.source_citations.borrow_mut());
                    saved_citations.extend(added);
                    *self.source_citations.borrow_mut() = saved_citations;
                    acc.push_str(SEP);
                    acc.push_str(&section_text);
                    if let Some(nodes) = target_nodes {
                        emitted_nodes.extend(nodes.iter().cloned());
                    }
                }
            }

            if (first_was_truncated || !omitted.is_empty())
                && opts.smart_fold.is_none()
                && smart_fold.is_some()
            {
                self.source_citations
                    .borrow_mut()
                    .clone_from(&citations_before);
                opts.smart_fold = smart_fold;
                continue;
            }
            break (acc, emitted_nodes, omitted, first_was_truncated);
        };

        if !omitted.is_empty() && !first_was_truncated {
            acc.push_str(&format_batch_footer(omitted));
        }

        // Only emitted, non-overloaded, non-omitted nodes contribute to flows/staleness.
        // Consume `take_flow_section()` here so `with_flows()` never pushes the batch
        // past `batch_cap`.
        if !emitted_nodes.is_empty() {
            self.note_symbols(&emitted_nodes);
            if let Some(flow_section) = self.take_flow_section() {
                let room = batch_cap.saturating_sub(acc.len() + 2);
                if let Some(fitted) = fit_flow_section(&flow_section, room) {
                    acc.push_str("\n\n");
                    acc.push_str(&fitted);
                }
            }
        }

        Ok(ToolResult::text(acc))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::BATCH_MAX_CHARS;
    use rem_graph_core::config::DEFAULT_NODE_BATCH_MAX_CHARS;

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
        // 1 definition of `default_fn`, 3 ~4 KB functions for target-boundary streaming cut,
        // and 1 oversized ~12 KB function for target-#1 fence-closed truncation + single footer.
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
            "    let _x = 1234567890_usize;\n".repeat(110)
        );
        add_fn("function:big1", "big_one", "src/big1.rs", &big_body, 112);
        let big_body2 = big_body.replace("big_one", "big_two");
        add_fn("function:big2", "big_two", "src/big2.rs", &big_body2, 112);
        let big_body3 = big_body.replace("big_one", "big_three");
        add_fn("function:big3", "big_three", "src/big3.rs", &big_body3, 112);
        let huge_body = format!(
            "pub fn huge_one() {{\n{}}}\n",
            "    let _x = 1234567890_usize;\n".repeat(360)
        );
        add_fn(
            "function:huge1",
            "huge_one",
            "src/huge1.rs",
            &huge_body,
            362,
        );
        store.upsert_nodes(&all_nodes).unwrap();

        let mut engine = RemGraphEngine {
            store,
            index_dir,
            canonical_root: base.canonicalize().unwrap_or_else(|_| base.clone()),
            request_watch_health: RefCell::new(None),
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
            hints: crate::schemas::ToolHints::from_env(),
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
        for listed in [true, false] {
            engine.hints.search = listed;
            for args in [json!({ "symbol": "new" }), json!({ "symbols": ["new"] })] {
                let result = engine.execute("rem_graph_node", &args);
                let text = &result.content[0].text;
                assert!(text.contains("pin with `file#Symbol`"), "{text}");
                assert_eq!(text.contains("rem_graph_search"), listed, "{text}");
            }
        }

        // 3. Single inline `file#Symbol` pin resolves exactly one definition.
        let pinned = engine.execute("rem_graph_node", &json!({ "symbol": "src/n_3.rs#new" }));
        let pinned_text = &pinned.content[0].text;
        assert!(pinned_text.contains("src/n_3.rs:1"));
        assert!(pinned_text.contains("{ 3 }"));

        // 4. Batch `["new", "new", "default_fn", "default_fn", "function:def"]`:
        //    `new` downgraded & deduplicated (0 disk read on n_*.rs, canonical path order),
        //    `default_fn` rendered ONCE!
        let batch = engine.execute(
            "rem_graph_node",
            &json!({ "symbols": ["new", "new", "default_fn", "default_fn", "function:def"] }),
        );
        let batch_text = &batch.content[0].text;
        assert!(batch_text.len() <= BATCH_MAX_CHARS);
        assert_eq!(
            batch_text.matches("15 definitions named \"new\"").count(),
            1
        );
        assert!(
            batch_text.contains("src/n_0.rs:1\n- `new` (function) — src/n_1.rs:1"),
            "overload locator must be deterministically sorted by file_path:\n{batch_text}"
        );
        assert_eq!(batch_text.matches("## default_fn (function)").count(), 1);
        assert!(!engine.source_probes.borrow().contains_key("src/n_0.rs"));

        // 5. Streaming cut invariant `output.len() <= BATCH_MAX_CHARS`, target 3 omitted & never read.
        let stream = engine.execute(
            "rem_graph_node",
            &json!({ "symbols": ["big_one", "big_two", "big_three"], "trail": false, "maxChars": 9600 }),
        );
        let stream_text = &stream.content[0].text;
        assert!(
            stream_text.len() <= BATCH_MAX_CHARS,
            "streamed batch len {} exceeded {}",
            stream_text.len(),
            BATCH_MAX_CHARS
        );
        assert!(stream_text.contains("big_one") && stream_text.contains("big_two"));
        assert!(stream_text.contains("remaining symbols not shown: big_three"));
        assert!(
            !engine
                .answer_symbols
                .borrow()
                .iter()
                .any(|n| n.name == "big_three"),
            "omitted target must not be recorded in answer_symbols"
        );

        // 6. Oversized target #1 closes its code fence, emits ONE combined footer (no double
        //    footer), points to single-symbol `symbol`, and stays strictly <= BATCH_MAX_CHARS.
        let huge_batch = engine.execute(
            "rem_graph_node",
            &json!({ "symbols": ["huge_one", "default_fn"], "trail": false, "maxChars": 9600 }),
        );
        let huge_text = &huge_batch.content[0].text;
        assert!(
            huge_text.len() <= BATCH_MAX_CHARS,
            "huge target #1 len {} exceeded {}",
            huge_text.len(),
            BATCH_MAX_CHARS
        );
        assert_eq!(
            huge_text
                .lines()
                .filter(|line| line.trim_start().starts_with("```"))
                .count()
                % 2,
            0,
            "truncated code block must close its fence cleanly"
        );
        assert_eq!(
            huge_text.matches("... (output truncated").count(),
            1,
            "must emit a single combined footer, not two:\n{huge_text}"
        );
        assert!(
            huge_text.contains("call `symbol: \"huge_one\", maxChars: 0` for full body")
                && huge_text.contains("remaining symbols not shown: default_fn"),
            "{huge_text}"
        );

        // 7. Declared flow section stays accounted inside `BATCH_MAX_CHARS` (never pushed past cap).
        let flows_dir = engine.index_dir.join(rem_graph_core::flows::DIR_NAME);
        std::fs::create_dir_all(&flows_dir).unwrap();
        std::fs::write(
            flows_dir.join("big-flow.json"),
            json!({
                "id": "big-flow",
                "title": "Big processing flow",
                "description": "Runs big_one and big_two.",
                "steps": [
                    { "role": "entry", "symbol": "big_one", "file": "src/big1.rs" },
                    { "role": "logic", "symbol": "big_two", "file": "src/big2.rs" }
                ]
            })
            .to_string(),
        )
        .unwrap();
        let with_flow = engine.execute(
            "rem_graph_node",
            &json!({ "symbols": ["big_one", "big_two", "big_three"], "trail": false, "maxChars": 9600 }),
        );
        let with_flow_text = &with_flow.content[0].text;
        assert!(
            with_flow_text.len() <= BATCH_MAX_CHARS,
            "batch with flow section len {} exceeded {}",
            with_flow_text.len(),
            BATCH_MAX_CHARS
        );
        assert!(
            with_flow_text.contains("### Business flows") && with_flow_text.contains("`big-flow`"),
            "flow section must be preserved inside BATCH_MAX_CHARS:\n{with_flow_text}"
        );

        // 8. Drifted oversized target #1 never claims "Showing the file's full CURRENT source"
        //    while slicing mid-file.
        std::fs::write(
            base.join("src/huge1.rs"),
            format!("{huge_body}// drifted\n"),
        )
        .unwrap();
        let drifted = engine.execute(
            "rem_graph_node",
            &json!({ "symbols": ["huge_one", "default_fn"], "trail": false, "maxChars": 9600 }),
        );
        let drifted_text = &drifted.content[0].text;
        assert!(
            !drifted_text.contains("Showing the file's full CURRENT source instead"),
            "oversized drifted file must omit body rather than claim full CURRENT source:\n{drifted_text}"
        );
        assert!(
            drifted_text.contains("exceeds the 9600-byte inline batch cap"),
            "{drifted_text}"
        );
        // Because the downgraded drifted note is small, target #2 (`default_fn`)
        // still streams cleanly in the same turn instead of being dropped!
        assert!(
            drifted_text.contains("default_fn"),
            "remaining targets should stream after compact drifted-omitted note:\n{drifted_text}"
        );

        // 9. Regression (A1 + A2): a fresh target #1 whose body falls in the
        //    `(first_budget, stream_budget]` window AND contains the literal phrase
        //    `"Showing the file's full CURRENT source instead"` must NEVER be
        //    misclassified as drifted and must NEVER silently drop target #2.
        let window_body = format!(
            "fn window_fn() {{\n    // Showing the file's full CURRENT source instead\n{}\n}}\n",
            "    let pad = 1234567890;\n".repeat(312)
        );
        let window_lines = window_body.lines().count() as i64;
        std::fs::write(base.join("src/window.rs"), &window_body).unwrap();
        engine
            .store
            .upsert_file(&FileRecord {
                path: "src/window.rs".into(),
                content_hash: hash_content(&window_body),
                language: Language::Rust,
                size: window_body.len() as i64,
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
                id: "fn:window_fn".into(),
                kind: NodeKind::Function,
                name: "window_fn".into(),
                qualified_name: "window_fn".into(),
                file_path: "src/window.rs".into(),
                language: Language::Rust,
                start_line: 1,
                end_line: window_lines,
                start_column: 0,
                end_column: 0,
                docstring: None,
                signature: Some("fn window_fn()".into()),
                visibility: Some("public".into()),
                is_exported: true,
                is_async: false,
                is_static: false,
                is_abstract: false,
                decorators: Vec::new(),
                type_parameters: Vec::new(),
                return_type: None,
                updated_at: 0,
            }])
            .unwrap();
        let win_batch = engine.execute(
            "rem_graph_node",
            &json!({ "symbols": ["window_fn", "default_fn"], "trail": false, "maxChars": 9600 }),
        );
        let win_text = &win_batch.content[0].text;
        assert!(
            win_text.len() <= BATCH_MAX_CHARS,
            "window batch len {} exceeded {}",
            win_text.len(),
            BATCH_MAX_CHARS
        );
        assert!(
            !win_text.contains("changed on disk after it was last indexed"),
            "fresh file containing drifted literal must not be flagged as drifted:\n{win_text}"
        );
        assert!(
            win_text.contains("remaining symbols not shown: default_fn")
                || win_text.contains("## default_fn"),
            "target #2 must never be silently dropped without footer:\n{win_text}"
        );

        // 10. 3+ symbol batch with >120-line functions auto-folds all 3 so ALL THREE
        //     fit in ONE turn <= BATCH_MAX_CHARS (no omission, exact head + tail line numbers),
        //     while `maxChars: 0` disables smart-folding and restores the 50 KB legacy cap.
        let make_180 = |name: &str| {
            let mut s = format!("pub fn {name}() {{\n");
            for i in 1..=178 {
                s.push_str(&format!("    let step_{i} = {i}_usize;\n"));
            }
            s.push_str("}\n");
            s
        };
        for (id, name, path) in [
            ("fn:long_a", "long_a", "src/long_a.rs"),
            ("fn:long_b", "long_b", "src/long_b.rs"),
            ("fn:long_c", "long_c", "src/long_c.rs"),
        ] {
            let src = make_180(name);
            let lines = src.lines().count() as i64;
            std::fs::write(base.join(path), &src).unwrap();
            engine
                .store
                .upsert_file(&FileRecord {
                    path: path.into(),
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
            engine
                .store
                .upsert_nodes(&[Node {
                    id: id.into(),
                    kind: NodeKind::Function,
                    name: name.into(),
                    qualified_name: name.into(),
                    file_path: path.into(),
                    language: Language::Rust,
                    start_line: 1,
                    end_line: lines,
                    start_column: 0,
                    end_column: 0,
                    docstring: None,
                    signature: Some(format!("pub fn {name}()")),
                    visibility: Some("public".into()),
                    is_exported: true,
                    is_async: false,
                    is_static: false,
                    is_abstract: false,
                    decorators: Vec::new(),
                    type_parameters: Vec::new(),
                    return_type: None,
                    updated_at: 0,
                }])
                .unwrap();
        }
        let folded_batch = engine.execute(
            "rem_graph_node",
            &json!({ "symbols": ["long_a", "long_b", "long_c"], "trail": false, "maxChars": 9600 }),
        );
        let folded_text = &folded_batch.content[0].text;
        assert!(
            folded_text.len() <= BATCH_MAX_CHARS,
            "smart-folded 3-batch len {} exceeded {}",
            folded_text.len(),
            BATCH_MAX_CHARS
        );
        assert!(
            folded_text.contains("## long_a")
                && folded_text.contains("## long_b")
                && folded_text.contains("## long_c"),
            "all 3 >120-line functions must fit in ONE smart-folded turn:\n{folded_text}"
        );
        assert_eq!(
            folded_text.matches("lines omitted: L46–L160").count(),
            3,
            "each 180-line body should omit exact middle L46–L160:\n{folded_text}"
        );
        assert!(
            !folded_text.contains("remaining symbols not shown"),
            "no target should be omitted when smart-folding fits all 3:\n{folded_text}"
        );

        // By default the same batch comes back whole, and folds only when the
        // bodies do not all fit the batch ceiling.
        let whole = engine.execute(
            "rem_graph_node",
            &json!({ "symbols": ["long_a", "long_b", "long_c"], "trail": false }),
        );
        let whole_text = &whole.content[0].text;
        assert!(whole_text.len() <= DEFAULT_NODE_BATCH_MAX_CHARS);
        assert_eq!(
            whole_text.matches("let step_100 = 100_usize;").count(),
            3,
            "every requested body must be whole:\n{whole_text}"
        );
        assert!(!whole_text.contains("omitted") && !whole_text.contains("not shown"));
        let over = engine.execute(
            "rem_graph_node",
            &json!({ "symbols": ["long_a", "long_b", "long_c", "huge_one"], "trail": false }),
        );
        let over_text = &over.content[0].text;
        assert!(over_text.len() <= DEFAULT_NODE_BATCH_MAX_CHARS);
        assert_eq!(
            over_text.matches("lines omitted: L46–L160").count(),
            3,
            "{over_text}"
        );
        assert!(!over_text.contains("not shown"), "{over_text}");

        // `maxChars: 0` opt-out restores full uncompressed bodies up to 50 KB.
        let unlimited_batch = engine.execute(
            "rem_graph_node",
            &json!({ "symbols": ["long_a", "long_b", "long_c"], "trail": false, "maxChars": 0 }),
        );
        let unlimited_text = &unlimited_batch.content[0].text;
        assert!(
            unlimited_text.len() > BATCH_MAX_CHARS
                && !unlimited_text.contains("lines omitted:")
                && unlimited_text.contains("let step_100 = 100_usize;"),
            "maxChars: 0 must disable smart-folding and return full bodies"
        );

        // 11. Single-symbol inline cap (<= 9,600 B by default, closed fence, exact continuation,
        //     `maxChars: 0` returns full body, invalid `maxChars` fails closed).
        let mega_src = format!(
            "pub fn mega_single() {{\n{}}}\n",
            "    let value_pad = 1234567890_usize;\n".repeat(360)
        );
        let mega_lines = mega_src.lines().count() as i64;
        std::fs::write(base.join("src/mega_single.rs"), &mega_src).unwrap();
        engine
            .store
            .upsert_file(&FileRecord {
                path: "src/mega_single.rs".into(),
                content_hash: hash_content(&mega_src),
                language: Language::Rust,
                size: mega_src.len() as i64,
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
                id: "fn:mega_single".into(),
                kind: NodeKind::Function,
                name: "mega_single".into(),
                qualified_name: "mega_single".into(),
                file_path: "src/mega_single.rs".into(),
                language: Language::Rust,
                start_line: 1,
                end_line: mega_lines,
                start_column: 0,
                end_column: 0,
                docstring: None,
                signature: Some("pub fn mega_single()".into()),
                visibility: Some("public".into()),
                is_exported: true,
                is_async: false,
                is_static: false,
                is_abstract: false,
                decorators: Vec::new(),
                type_parameters: Vec::new(),
                return_type: None,
                updated_at: 0,
            }])
            .unwrap();
        let single_capped = engine.execute(
            "rem_graph_node",
            &json!({ "symbol": "mega_single", "trail": false }),
        );
        let single_capped_text = &single_capped.content[0].text;
        assert!(
            single_capped_text.len() <= BATCH_MAX_CHARS,
            "single-symbol len {} exceeded {}",
            single_capped_text.len(),
            BATCH_MAX_CHARS
        );
        assert_eq!(
            single_capped_text
                .lines()
                .filter(|l| l.trim_start().starts_with("```"))
                .count()
                % 2,
            0,
            "single-symbol cut must close its fence"
        );
        assert!(
            single_capped_text
                .contains("continue with rem_graph_node(file: \"src/mega_single.rs\", offset: "),
            "single-symbol cut must emit exact paging continuation:\n{}",
            &single_capped_text[single_capped_text.len().saturating_sub(240)..]
        );
        let single_full = engine.execute(
            "rem_graph_node",
            &json!({ "symbol": "mega_single", "trail": false, "maxChars": 0 }),
        );
        assert!(
            single_full.content[0].text.len() > BATCH_MAX_CHARS
                && single_full.content[0].text.contains("362\t}"),
            "maxChars: 0 must return full single-symbol body"
        );
        let bad_cap = engine.execute(
            "rem_graph_node",
            &json!({ "symbol": "mega_single", "maxChars": -10 }),
        );
        assert_eq!(bad_cap.is_error, Some(true));

        // 12. Drifted oversized single-symbol downgrades safely without false Read-parity header.
        std::fs::write(
            base.join("src/mega_single.rs"),
            format!("{mega_src}// drifted\n"),
        )
        .unwrap();
        let drifted_single = engine.execute(
            "rem_graph_node",
            &json!({ "symbol": "mega_single", "trail": false }),
        );
        let drifted_single_text = &drifted_single.content[0].text;
        assert!(
            drifted_single_text.len() <= BATCH_MAX_CHARS
                && !drifted_single_text.contains("Showing the file's full CURRENT source instead")
                && drifted_single_text.contains("exceeds the 9600-byte inline cap"),
            "drifted oversized single symbol must downgrade safely:\n{drifted_single_text}"
        );

        // 13. Regression (M2B review):
        // (a) `["long_a", "typo_1", "typo_2"]` has only 1 resolved node target -> MUST NOT fold.
        let one_real_two_missing = engine.execute(
            "rem_graph_node",
            &json!({ "symbols": ["long_a", "typo_1", "typo_2"], "trail": false }),
        );
        let one_real_text = &one_real_two_missing.content[0].text;
        assert!(
            !one_real_text.contains("omitted: L46–L160")
                && one_real_text.contains("let step_100 = 100_usize;"),
            "1 real symbol + 2 missing must not trigger 3-target smart-fold:\n{one_real_text}"
        );

        // (b) Single-symbol unrelated declared flow (`big-flow` covers big_one/big_two only)
        //     must NOT waste 550 B reserving flow headroom for a 9,250 B symbol outside any flow.
        let near_cap_body = format!(
            "pub fn near_cap() {{\n{}}}\n",
            "    let pad_near_cap = 1234567890_usize;\n".repeat(208)
        );
        let near_lines = near_cap_body.lines().count() as i64;
        std::fs::write(base.join("src/near_cap.rs"), &near_cap_body).unwrap();
        engine
            .store
            .upsert_file(&FileRecord {
                path: "src/near_cap.rs".into(),
                content_hash: hash_content(&near_cap_body),
                language: Language::Rust,
                size: near_cap_body.len() as i64,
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
                id: "fn:near_cap".into(),
                kind: NodeKind::Function,
                name: "near_cap".into(),
                qualified_name: "near_cap".into(),
                file_path: "src/near_cap.rs".into(),
                language: Language::Rust,
                start_line: 1,
                end_line: near_lines,
                start_column: 0,
                end_column: 0,
                docstring: None,
                signature: Some("pub fn near_cap()".into()),
                visibility: Some("public".into()),
                is_exported: true,
                is_async: false,
                is_static: false,
                is_abstract: false,
                decorators: Vec::new(),
                type_parameters: Vec::new(),
                return_type: None,
                updated_at: 0,
            }])
            .unwrap();
        let near_res = engine.execute(
            "rem_graph_node",
            &json!({ "symbol": "near_cap", "trail": false }),
        );
        let near_text = &near_res.content[0].text;
        assert!(
            near_text.len() > 9_050
                && near_text.len() <= BATCH_MAX_CHARS
                && !near_text.contains("output truncated"),
            "symbol outside declared flows must use full 9,600 B budget: len={}",
            near_text.len()
        );

        // (c) Multi-definition fresh + drifted overflow omits bogus `includeCode: true` prompt
        //     and tags the drifted definition cleanly.
        let fresh_dup = format!(
            "pub fn dup_mix() {{\n{}}}\n",
            "    let fresh_pad = 1234567890_usize;\n".repeat(280)
        );
        let drift_dup = "pub fn dup_mix() { 1 }\n";
        std::fs::write(base.join("src/dup_fresh.rs"), &fresh_dup).unwrap();
        std::fs::write(base.join("src/dup_drift.rs"), drift_dup).unwrap();
        for (p, s) in [
            ("src/dup_fresh.rs", fresh_dup.as_str()),
            ("src/dup_drift.rs", drift_dup),
        ] {
            engine
                .store
                .upsert_file(&FileRecord {
                    path: p.into(),
                    content_hash: hash_content(s),
                    language: Language::Rust,
                    size: s.len() as i64,
                    modified_at: 0,
                    indexed_at: 0,
                    node_count: 1,
                    errors: Vec::new(),
                    generated: false,
                })
                .unwrap();
        }
        engine
            .store
            .upsert_nodes(&[
                Node {
                    id: "fn:dup_fresh".into(),
                    kind: NodeKind::Function,
                    name: "dup_mix".into(),
                    qualified_name: "dup_mix".into(),
                    file_path: "src/dup_fresh.rs".into(),
                    language: Language::Rust,
                    start_line: 1,
                    end_line: fresh_dup.lines().count() as i64,
                    start_column: 0,
                    end_column: 0,
                    docstring: None,
                    signature: Some("pub fn dup_mix()".into()),
                    visibility: Some("public".into()),
                    is_exported: true,
                    is_async: false,
                    is_static: false,
                    is_abstract: false,
                    decorators: Vec::new(),
                    type_parameters: Vec::new(),
                    return_type: None,
                    updated_at: 0,
                },
                Node {
                    id: "fn:dup_drift".into(),
                    kind: NodeKind::Function,
                    name: "dup_mix".into(),
                    qualified_name: "dup_mix".into(),
                    file_path: "src/dup_drift.rs".into(),
                    language: Language::Rust,
                    start_line: 1,
                    end_line: 1,
                    start_column: 0,
                    end_column: 0,
                    docstring: None,
                    signature: Some("pub fn dup_mix()".into()),
                    visibility: Some("public".into()),
                    is_exported: true,
                    is_async: false,
                    is_static: false,
                    is_abstract: false,
                    decorators: Vec::new(),
                    type_parameters: Vec::new(),
                    return_type: None,
                    updated_at: 0,
                },
            ])
            .unwrap();
        std::fs::write(base.join("src/dup_drift.rs"), "pub fn dup_mix() { 2 }\n").unwrap();
        let dup_res = engine.execute(
            "rem_graph_node",
            &json!({ "symbol": "dup_mix", "trail": false }),
        );
        let dup_text = &dup_res.content[0].text;
        assert!(
            dup_text.len() <= BATCH_MAX_CHARS
                && !dup_text.contains("Re-query with `includeCode: true`")
                && dup_text.contains("src/dup_drift.rs:1 (⚠ changed on disk)")
                && dup_text.contains("Pin a single definition with `file#Symbol`"),
            "multi-def drifted overflow must avoid contradictory includeCode prompt:\n{dup_text}"
        );

        // (d) File-mode `handle_file_view` respects `maxChars: 2000` (with declared flow + footer),
        //     and default whole-file read of a wide 160-line file stays <= 9,600 B.
        let wide_file: String = (1..=160)
            .map(|i| format!("let wide_line_{i} = \"{}\";\n", "w".repeat(65)))
            .collect();
        std::fs::write(base.join("src/wide_file.rs"), &wide_file).unwrap();
        engine
            .store
            .upsert_file(&FileRecord {
                path: "src/wide_file.rs".into(),
                content_hash: hash_content(&wide_file),
                language: Language::Rust,
                size: wide_file.len() as i64,
                modified_at: 0,
                indexed_at: 0,
                node_count: 0,
                errors: Vec::new(),
                generated: false,
            })
            .unwrap();
        let file_default = engine.execute("rem_graph_node", &json!({ "file": "src/wide_file.rs" }));
        let file_default_text = &file_default.content[0].text;
        assert!(
            file_default_text.len() <= BATCH_MAX_CHARS
                && file_default_text.contains("continue with `offset:"),
            "default wide file view must stay <= 9,600 B with pagination note: len={}",
            file_default_text.len()
        );
        let file_2k = engine.execute(
            "rem_graph_node",
            &json!({ "file": "src/big1.rs", "maxChars": 2000 }),
        );
        let file_2k_text = &file_2k.content[0].text;
        assert!(
            file_2k_text.len() <= 2_000
                && file_2k_text.contains("continue with `offset:")
                && file_2k_text.contains("### Business flows"),
            "file view with maxChars: 2000 + flow must stay <= 2,000 B with footer:\n{file_2k_text}"
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
