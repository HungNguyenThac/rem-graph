//! Shared `rem_graph_search` + `terms.json` bridge and Turn-2 batch hint
//! disambiguation (`disambiguate_batch_hints`) used across `search`,
//! `explore_skeleton`, and `semantic`.

use std::collections::HashSet;

use rem_graph_core::file_class::{is_generated_file, is_test_file};
use rem_graph_core::terms::{Match, Terms};
use rem_graph_core::types::{Language, Node, NodeKind};
use rem_graph_graph::query::{SearchOptions, parse_query, search_nodes};
use rem_graph_store::Store;
use rem_graph_store::queries::SearchResult;

use crate::flows::Names;
use crate::node::{BATCH_OVERLOAD_CAP, is_container};

/// Pure-data outcome of [`search_with_terms`], shared between MCP
/// `handle_search` and CLI `cmd_search`.
#[derive(Debug)]
pub struct SearchWithTermsResult {
    pub results: Vec<SearchResult>,
    pub matched_terms: Vec<Match>,
    pub stale_terms: Vec<(String, String)>,
}

fn merge_unique<T: Clone + PartialEq>(base: &[T], extra: &[T]) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    for item in base.iter().chain(extra.iter()) {
        if !out.contains(item) {
            out.push(item.clone());
        }
    }
    out
}

/// Run symbol search with optional `terms.json` phrase expansion.
///
/// - Parses `query` upfront so `kind:`, `lang:`, `path:`, `name:`, and
///   `deprioritize` apply uniformly to both term hits and lexical hits.
/// - Fast path (no matched terms): delegates directly to [`search_nodes`] for
///   zero behavioral or ordering diff.
/// - Matched path: resolves all declared term targets in one batched
///   [`Names::read`] SQL call, tracks stale targets without extra queries, and
///   backfills lexical hits with `skip_slow_fallbacks = true` when term hits
///   exist so `LIKE` and fuzzy scans do not fire on domain phrases.
pub fn search_with_terms(
    store: &Store,
    query: &str,
    options: &SearchOptions,
    project_name_tokens: &HashSet<String>,
    terms: Option<&Terms>,
) -> anyhow::Result<SearchWithTermsResult> {
    let parsed = parse_query(query);
    let expansion = terms.map(|t| t.expand(&parsed.text)).unwrap_or_default();

    if expansion.matched.is_empty() {
        let results = search_nodes(store, query, options, project_name_tokens)?;
        return Ok(SearchWithTermsResult {
            results,
            matched_terms: Vec::new(),
            stale_terms: Vec::new(),
        });
    }

    let limit = options.limit.unwrap_or(100).max(0) as usize;
    let offset = options.offset.unwrap_or(0).max(0) as usize;
    let target_total = offset.saturating_add(limit);
    let merged_kinds: Vec<NodeKind> = if !parsed.kinds.is_empty() {
        merge_unique(&options.kinds, &parsed.kinds)
    } else {
        options.kinds.clone()
    };
    let merged_languages: Vec<Language> = if !parsed.languages.is_empty() {
        merge_unique(&options.languages, &parsed.languages)
    } else {
        options.languages.clone()
    };
    let path_filters_lower: Vec<String> = parsed
        .path_filters
        .iter()
        .map(|p| p.to_lowercase())
        .collect();
    let name_filters_lower: Vec<String> = parsed
        .name_filters
        .iter()
        .map(|n| n.to_lowercase())
        .collect();

    let target_names: Vec<&str> = expansion
        .matched
        .iter()
        .flat_map(|m| m.names.iter().map(String::as_str))
        .collect();
    let resolved_names = Names::read(store, target_names)?;

    let mut term_hits: Vec<Node> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut stale_terms: Vec<(String, String)> = Vec::new();
    let mut seen_stale: HashSet<(&str, &str)> = HashSet::new();

    for m in &expansion.matched {
        for sym in &m.names {
            let mut defs = resolved_names.definitions(sym, None);
            if defs.is_empty() {
                if seen_stale.insert((m.phrase.as_str(), sym.as_str())) {
                    stale_terms.push((m.phrase.clone(), sym.clone()));
                }
                continue;
            }
            defs.retain(|n| {
                if !(merged_kinds.is_empty() || merged_kinds.contains(&n.kind))
                    || !(merged_languages.is_empty() || merged_languages.contains(&n.language))
                {
                    return false;
                }
                if !path_filters_lower.is_empty() {
                    let fp_lower = n.file_path.to_lowercase();
                    if !path_filters_lower
                        .iter()
                        .any(|p| fp_lower.contains(p.as_str()))
                    {
                        return false;
                    }
                }
                if !name_filters_lower.is_empty() {
                    let name_lower = n.name.to_lowercase();
                    if !name_filters_lower
                        .iter()
                        .any(|nf| name_lower.contains(nf.as_str()))
                    {
                        return false;
                    }
                }
                true
            });
            // Keep production, non-deprioritized, non-generated definitions ahead of
            // test/generated/deprioritized copies, with deterministic tie-breaking.
            defs.sort_by(|a, b| {
                let rank = |n: &Node| {
                    let deprioritized = options
                        .deprioritize
                        .as_ref()
                        .is_some_and(|matcher| matcher.is_match(&n.file_path));
                    (
                        is_generated_file(&n.file_path),
                        deprioritized,
                        is_test_file(&n.file_path),
                    )
                };
                rank(a).cmp(&rank(b)).then_with(|| {
                    (&a.file_path, a.start_line, &a.id).cmp(&(&b.file_path, b.start_line, &b.id))
                })
            });
            for node in defs {
                if seen_ids.insert(node.id.clone()) {
                    term_hits.push(node);
                }
            }
        }
    }

    let has_term_hits = !term_hits.is_empty();
    let mut combined: Vec<SearchResult> = term_hits
        .into_iter()
        .take(target_total)
        .enumerate()
        .map(|(idx, node)| SearchResult {
            node,
            score: 1000.0 / (1.0 + idx as f64 * 0.001),
        })
        .collect();

    if combined.len() < target_total {
        let mut backfill_opts = options.clone();
        backfill_opts.offset = Some(0);
        backfill_opts.limit = Some(target_total.min(i64::MAX as usize) as i64);
        backfill_opts.skip_slow_fallbacks = has_term_hits;
        let lexical = search_nodes(store, query, &backfill_opts, project_name_tokens)?;
        for r in lexical {
            if combined.len() >= target_total {
                break;
            }
            if seen_ids.insert(r.node.id.clone()) {
                combined.push(r);
            }
        }
    }

    let results: Vec<SearchResult> = combined.into_iter().skip(offset).take(limit).collect();

    Ok(SearchWithTermsResult {
        results,
        matched_terms: expansion.matched,
        stale_terms,
    })
}

/// Format the one-line `> Terms applied: ...` header (with optional missing
/// target warning) when `terms.json` matched the search query.
pub fn format_terms_applied_note(matched: &[Match], stale: &[(String, String)]) -> Option<String> {
    if matched.is_empty() {
        return None;
    }
    let applied = matched
        .iter()
        .map(|m| format!("\"{}\" → {}", m.phrase, m.names.join(", ")))
        .collect::<Vec<_>>()
        .join("; ");
    if stale.is_empty() {
        Some(format!("> Terms applied: {applied}"))
    } else {
        let missing = stale
            .iter()
            .map(|(_, name)| name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        Some(format!(
            "> Terms applied: {applied} (missing from index: {missing})"
        ))
    }
}

/// Select up to `cap` actionable Turn-2 symbols for `rem_graph_node(symbols: [...])`:
/// 1. Excludes `file`/`import`/`export`/`parameter` noise and skips child
///    `property`/`field` symbols when a container in the same file is already
///    present in `candidates`.
/// 2. Checks DB-wide overload in a single batched `store.nodes_by_names` seek:
///    names defined in `> 1` file or with `> BATCH_OVERLOAD_CAP` definitions
///    are emitted as `"file#Symbol"` so Turn 2 stays unambiguous and overload-safe.
pub(crate) fn disambiguate_batch_hints(
    store: &Store,
    candidates: &[&Node],
    cap: usize,
) -> Vec<String> {
    batch_hints_keeping(store, candidates, cap, None)
}

/// [`disambiguate_batch_hints`] with room kept for `candidates[keep]`: those
/// before it fill all places but the last. If no eligible candidate at or after
/// `keep` takes that reserved place, the first skipped eligible candidate
/// before `keep` fills it so no slot is wasted.
pub(crate) fn batch_hints_keeping(
    store: &Store,
    candidates: &[&Node],
    cap: usize,
    keep: Option<usize>,
) -> Vec<String> {
    if cap == 0 || candidates.is_empty() {
        return Vec::new();
    }
    let container_files: HashSet<&str> = candidates
        .iter()
        .filter(|n| is_container(n.kind))
        .map(|n| n.file_path.as_str())
        .collect();

    let mut chosen: Vec<&Node> = Vec::with_capacity(cap);
    let mut seen_pair: HashSet<(&str, &str)> = HashSet::new();
    let mut deferred: Option<&Node> = None;
    for (at, &node) in candidates.iter().enumerate() {
        if matches!(
            node.kind,
            NodeKind::File | NodeKind::Import | NodeKind::Export | NodeKind::Parameter
        ) {
            continue;
        }
        if matches!(node.kind, NodeKind::Property | NodeKind::Field)
            && container_files.contains(node.file_path.as_str())
        {
            continue;
        }
        if keep.is_some_and(|k| at < k) && chosen.len() + 1 == cap {
            if deferred.is_none()
                && !seen_pair.contains(&(node.file_path.as_str(), node.name.as_str()))
            {
                deferred = Some(node);
            }
            continue;
        }
        if !seen_pair.insert((node.file_path.as_str(), node.name.as_str())) {
            continue;
        }
        chosen.push(node);
        if chosen.len() >= cap {
            break;
        }
    }
    if chosen.len() < cap
        && let Some(node) = deferred
        && seen_pair.insert((node.file_path.as_str(), node.name.as_str()))
    {
        chosen.push(node);
    }
    if chosen.is_empty() {
        return Vec::new();
    }

    let stats_by_name = store
        .name_overload_stats(chosen.iter().map(|n| n.name.as_str()))
        .unwrap_or_default();

    let mut out = Vec::with_capacity(chosen.len());
    let mut seen_hint: HashSet<String> = HashSet::new();
    for node in chosen {
        let stats = stats_by_name.get(&node.name).copied();
        let overloaded =
            stats.is_some_and(|(count, multi_file)| count > BATCH_OVERLOAD_CAP || multi_file);
        let hint = if overloaded {
            let total_count = stats.map_or(0, |(c, _)| c);
            // If total definitions exceed `BATCH_OVERLOAD_CAP`, check whether
            // `file#name` itself still exceeds `BATCH_OVERLOAD_CAP` inside this
            // single file (e.g. blanket trait impls like `io/async_write.rs#poll_write`).
            let (same_file_count, same_qname_count) = if total_count > BATCH_OVERLOAD_CAP {
                store
                    .same_file_name_overload(&node.file_path, &node.name, &node.qualified_name)
                    .unwrap_or((total_count, total_count))
            } else {
                (1, 1)
            };
            if same_file_count > BATCH_OVERLOAD_CAP {
                let q_pin = format!("{}#{}", node.file_path, node.qualified_name);
                if same_qname_count <= BATCH_OVERLOAD_CAP
                    && node.qualified_name != node.name
                    && super::node_batch::parse_inline_file_pin(&q_pin).is_some()
                {
                    q_pin
                } else {
                    node.id.clone()
                }
            } else {
                let candidate_pin = format!("{}#{}", node.file_path, node.name);
                if super::node_batch::parse_inline_file_pin(&candidate_pin).is_some() {
                    candidate_pin
                } else {
                    node.id.clone()
                }
            }
        } else {
            node.name.clone()
        };
        if seen_hint.insert(hint.clone()) {
            out.push(hint);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rem_graph_core::deprioritize::DeprioritizeMatcher;
    use rem_graph_core::types::Language;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static SEQ: AtomicUsize = AtomicUsize::new(0);

    fn temp_store(label: &str) -> (std::path::PathBuf, Store) {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "cg-search-terms-{label}-{}-{n}",
            std::process::id()
        ));
        let index_dir = dir.join(".rem-graph");
        std::fs::create_dir_all(&index_dir).unwrap();
        let store = Store::open(&index_dir.join("rem-graph.db")).unwrap();
        (dir, store)
    }

    fn mk_node(id: &str, name: &str, qname: &str, file: &str, kind: NodeKind, line: i64) -> Node {
        Node {
            id: id.to_string(),
            kind,
            name: name.to_string(),
            qualified_name: qname.to_string(),
            file_path: file.to_string(),
            language: Language::Rust,
            start_line: line,
            end_line: line + 3,
            start_column: 0,
            end_column: 0,
            docstring: None,
            signature: None,
            is_exported: true,
            is_async: false,
            is_static: false,
            is_abstract: false,
            decorators: Vec::new(),
            type_parameters: Vec::new(),
            return_type: None,
            visibility: None,
            updated_at: 0,
        }
    }

    #[test]
    fn search_with_terms_resolves_qualified_overloads_and_respects_filters_and_stale() {
        let (dir, mut store) = temp_store("qualified-filters");
        let index_dir = dir.join(".rem-graph");
        std::fs::write(
            index_dir.join("terms.json"),
            r#"{"terms": {"slow consumer": ["Receiver::recv_ref", "MissingSym"], "wheel tick": ["Wheel.poll"]}}"#,
        )
        .unwrap();

        let mut nodes = vec![
            mk_node(
                "method:prod-recv",
                "recv_ref",
                "Receiver::recv_ref",
                "src/sync/broadcast.rs",
                NodeKind::Method,
                100,
            ),
            mk_node(
                "method:test-recv",
                "recv_ref",
                "Receiver::recv_ref",
                "tests/broadcast_test.rs",
                NodeKind::Method,
                20,
            ),
            mk_node(
                "method:wheel-poll",
                "poll",
                "Wheel::poll",
                "src/time/wheel.rs",
                NodeKind::Method,
                40,
            ),
            // Fuzzy-only distractor within edit distance 2 of "slow consumer"
            // (`s`->`x`, space deleted) that does NOT match FTS5 tokens `slow*`/`consumer*`:
            // must NOT be returned when `term_hits` is non-empty (`skip_slow_fallbacks = true`).
            mk_node(
                "function:fuzzy-distractor",
                "xlowconsumer",
                "xlowconsumer",
                "src/noise.rs",
                NodeKind::Function,
                5,
            ),
        ];
        // Add 60 other `poll` definitions to prove Names::read is not truncated by LIMIT 50.
        for i in 0..60 {
            nodes.push(mk_node(
                &format!("method:other-poll-{i}"),
                "poll",
                &format!("Other{i}::poll"),
                &format!("src/other/p_{i}.rs"),
                NodeKind::Method,
                10,
            ));
        }
        store.upsert_nodes(&nodes).unwrap();

        let terms = Terms::load(None, &dir, &index_dir).unwrap();
        let opts = SearchOptions {
            limit: Some(10),
            deprioritize: Some(Arc::new(DeprioritizeMatcher::default())),
            ..Default::default()
        };

        // Term hit + stale tracking + production ahead of test + slow LIKE/fuzzy suppressed.
        let res = search_with_terms(
            &store,
            "slow consumer",
            &opts,
            &HashSet::new(),
            Some(&terms),
        )
        .unwrap();
        assert_eq!(res.matched_terms.len(), 1);
        assert_eq!(
            res.stale_terms,
            vec![("slow consumer".to_string(), "MissingSym".to_string())]
        );
        assert_eq!(res.results.len(), 2);
        assert_eq!(res.results[0].node.id, "method:prod-recv");
        assert_eq!(res.results[1].node.id, "method:test-recv");
        assert!(
            res.results
                .iter()
                .all(|r| r.node.id != "function:fuzzy-distractor"),
            "slow fuzzy/LIKE fallback must not fire when term hits exist"
        );

        // Dot-qualified term over >50 overloaded `poll` defs hits exact `Wheel::poll`.
        let wheel =
            search_with_terms(&store, "wheel tick", &opts, &HashSet::new(), Some(&terms)).unwrap();
        assert_eq!(wheel.results.len(), 1);
        assert_eq!(wheel.results[0].node.id, "method:wheel-poll");

        // Inline query filter `path:tests` applies to term hits too.
        let filtered = search_with_terms(
            &store,
            "path:tests slow consumer",
            &opts,
            &HashSet::new(),
            Some(&terms),
        )
        .unwrap();
        assert_eq!(filtered.results.len(), 1);
        assert_eq!(filtered.results[0].node.id, "method:test-recv");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn disambiguate_batch_hints_skips_container_properties_and_pins_db_overloads() {
        let (dir, mut store) = temp_store("batch-hints");
        let class = mk_node(
            "class:c",
            "Counter",
            "Counter",
            "src/math.ts",
            NodeKind::Class,
            5,
        );
        let prop = mk_node(
            "prop:v",
            "value",
            "Counter::value",
            "src/math.ts",
            NodeKind::Property,
            6,
        );
        let method = mk_node(
            "method:inc",
            "increment",
            "Counter::increment",
            "src/math.ts",
            NodeKind::Method,
            8,
        );
        let imp = mk_node(
            "import:m",
            "./math",
            "./math",
            "src/app.ts",
            NodeKind::Import,
            1,
        );
        let send_a = mk_node(
            "method:send-a",
            "send",
            "Sender::send",
            "src/a.rs",
            NodeKind::Method,
            10,
        );
        let send_b = mk_node(
            "method:send-b",
            "send",
            "Sender::send",
            "src/b.rs",
            NodeKind::Method,
            10,
        );
        store
            .upsert_nodes(&[
                class.clone(),
                prop.clone(),
                method.clone(),
                imp.clone(),
                send_a.clone(),
                send_b.clone(),
            ])
            .unwrap();

        let hints = disambiguate_batch_hints(&store, &[&class, &prop, &method, &imp], 4);
        assert_eq!(hints, vec!["Counter", "increment"]);

        // `send` exists in 2 files in DB -> pinned even if only 1 appears in `candidates`.
        let pinned = disambiguate_batch_hints(&store, &[&send_a, &method], 4);
        assert_eq!(pinned, vec!["src/a.rs#send", "increment"]);

        // Overloaded symbol in a root extensionless file (`Makefile`) cannot be parsed
        // by `parse_inline_file_pin` -> falls back cleanly to exact `node.id`.
        let make_build = mk_node(
            "function:make-build",
            "build",
            "build",
            "Makefile",
            NodeKind::Function,
            1,
        );
        let rs_build = mk_node(
            "function:rs-build",
            "build",
            "build",
            "src/build.rs",
            NodeKind::Function,
            1,
        );
        store
            .upsert_nodes(&[make_build.clone(), rs_build.clone()])
            .unwrap();
        let extless = disambiguate_batch_hints(&store, &[&make_build, &method], 4);
        assert_eq!(extless, vec!["function:make-build", "increment"]);

        // Single-file `> BATCH_OVERLOAD_CAP` (4 defs in ONE file, `multi_file == false`):
        // (a) distinct `qualified_name` -> emits `file#QualifiedName` (Turn-2 safe);
        // (b) colliding `qualified_name` (4 identical `poll_write` in one file) -> emits `node.id`.
        let same_file_distinct: Vec<Node> = (0..4)
            .map(|i| {
                mk_node(
                    &format!("method:at-{i}"),
                    "at",
                    &format!("Impl{i}::at"),
                    "src/rebuild.rs",
                    NodeKind::Method,
                    10 + i,
                )
            })
            .collect();
        let same_file_colliding: Vec<Node> = (0..4)
            .map(|i| {
                mk_node(
                    &format!("method:pw-{i}"),
                    "poll_write",
                    "AsyncWrite::poll_write",
                    "src/io/async_write.rs",
                    NodeKind::Method,
                    20 + i,
                )
            })
            .collect();
        let mut extra = same_file_distinct.clone();
        extra.extend(same_file_colliding.clone());
        store.upsert_nodes(&extra).unwrap();

        let single_file_hints = disambiguate_batch_hints(
            &store,
            &[&same_file_distinct[0], &same_file_colliding[0]],
            4,
        );
        assert_eq!(
            single_file_hints,
            vec!["src/rebuild.rs#Impl0::at", "method:pw-0"]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn batch_hints_keeping_falls_back_when_reserved_tail_is_filtered() {
        let (dir, mut store) = temp_store("batch-hints-keeping");
        let f1 = mk_node("fn:1", "alpha", "alpha", "src/a.ts", NodeKind::Function, 1);
        let f2 = mk_node("fn:2", "beta", "beta", "src/b.ts", NodeKind::Function, 1);
        let f3 = mk_node("fn:3", "gamma", "gamma", "src/c.ts", NodeKind::Function, 1);
        let f4 = mk_node("fn:4", "delta", "delta", "src/d.ts", NodeKind::Function, 1);
        let class = mk_node("cls:1", "Box", "Box", "src/box.ts", NodeKind::Class, 1);
        let prop = mk_node(
            "prop:1",
            "size",
            "Box::size",
            "src/box.ts",
            NodeKind::Property,
            2,
        );
        let term_fn = mk_node(
            "fn:term",
            "resolveTerm",
            "resolveTerm",
            "src/term.ts",
            NodeKind::Function,
            1,
        );
        store
            .upsert_nodes(&[
                f1.clone(),
                f2.clone(),
                f3.clone(),
                f4.clone(),
                class.clone(),
                prop.clone(),
                term_fn.clone(),
            ])
            .unwrap();

        // Eligible reserved node at `keep` takes the last slot (slot 4).
        let with_term = batch_hints_keeping(&store, &[&f1, &f2, &f3, &f4, &term_fn], 4, Some(4));
        assert_eq!(with_term, vec!["alpha", "beta", "gamma", "resolveTerm"]);

        // Reserved node at `keep` is filtered out (Property whose file has a
        // Class container in candidates, with no other tail candidate): slot 4
        // falls back to `f4` instead of returning only 3 hints.
        let filtered_prop =
            batch_hints_keeping(&store, &[&class, &f1, &f2, &f4, &prop], 4, Some(4));
        assert_eq!(filtered_prop, vec!["Box", "alpha", "beta", "delta"]);

        // Duplicate reserved node at `keep` also falls back to `f4`.
        let dup_tail = batch_hints_keeping(&store, &[&f1, &f2, &f3, &f4, &f1], 4, Some(4));
        assert_eq!(dup_tail, vec!["alpha", "beta", "gamma", "delta"]);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
