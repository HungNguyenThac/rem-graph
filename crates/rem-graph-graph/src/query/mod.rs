pub mod parser;
pub mod scoring;

use std::collections::HashSet;
use std::sync::Arc;

use rem_graph_core::deprioritize::DeprioritizeMatcher;
use rem_graph_core::types::{Language, Node, NodeKind};
use rem_graph_store::Store;
use rem_graph_store::queries::SearchResult;

pub use parser::{
    ParsedQuery, bounded_edit_distance, bounded_edit_distance_ascii_ignore_case,
    bounded_edit_distance_with_buf, parse_query,
};

/// #1319 infix-seeding bounds: how many callable candidates the store returns
/// per token, and how many survive the segment-boundary filter into the result
/// set. Both are hard caps so a hot substring can never flood the ranking.
const INFIX_CANDIDATE_CAP: i64 = 50;
const INFIX_SEED_CAP: usize = 3;

/// Base score for an infix-seeded definer. Deliberately small: the definer earns
/// its rank from the `kind_bonus` + `name_match_bonus` pass that follows, so it
/// can never outrank a genuine exact-name hit.
const INFIX_SEED_SCORE: f64 = 1.0;

#[derive(Debug, Clone, Default)]
pub struct SearchOptions {
    pub kinds: Vec<NodeKind>,
    pub languages: Vec<Language>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
    /// Exact names supplied by a higher-level retrieval surface, such as
    /// explore's identifier-segment vocabulary. Ordinary search leaves this
    /// empty, avoiding an all-name vocabulary scan on its hot path.
    pub seed_names: Vec<String>,
    /// Ranking-only project path matcher. `None` preserves the pre-config
    /// ordering byte-for-byte.
    pub deprioritize: Option<Arc<DeprioritizeMatcher>>,
    /// Skip full-table-scan `LIKE` and fuzzy edit-distance fallbacks when FTS5
    /// returns no rows (used when a higher-level retrieval surface such as
    /// `terms.json` already produced exact domain matches and only wants fast
    /// lexical backfill).
    pub skip_slow_fallbacks: bool,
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

pub fn search_nodes(
    store: &Store,
    query: &str,
    options: &SearchOptions,
    project_name_tokens: &HashSet<String>,
) -> rusqlite::Result<Vec<SearchResult>> {
    let limit = options.limit.unwrap_or(100);
    let offset = options.offset.unwrap_or(0);

    let parsed = parse_query(query);

    let merged_kinds = if !parsed.kinds.is_empty() {
        merge_unique(&options.kinds, &parsed.kinds)
    } else {
        options.kinds.clone()
    };
    let merged_languages = if !parsed.languages.is_empty() {
        merge_unique(&options.languages, &parsed.languages)
    } else {
        options.languages.clone()
    };
    let path_filters = parsed.path_filters.clone();
    let name_filters = parsed.name_filters.clone();
    let text = parsed.text.clone();
    let kinds = merged_kinds;
    let languages = merged_languages;

    let mut results: Vec<SearchResult> = if !text.is_empty() {
        store.search_nodes_fts_filtered(&text, &kinds, &languages, limit, offset)?
    } else {
        store.search_all_by_filters(&kinds, &languages, limit * 5)?
    };

    if !text.is_empty() {
        seed_qualified_nodes(store, &text, &kinds, &languages, &mut results)?;
    }

    if !options.skip_slow_fallbacks && results.is_empty() && text.chars().count() >= 2 {
        results = store.search_nodes_like(&text, &kinds, &languages, limit, offset)?;
    }

    if !options.skip_slow_fallbacks && results.is_empty() && text.chars().count() >= 3 {
        results = search_nodes_fuzzy(store, &text, &kinds, &languages, limit)?;
    }

    if !results.is_empty() && !query.is_empty() {
        let mut existing_ids: HashSet<String> = results.iter().map(|r| r.node.id.clone()).collect();
        let max_fts_score = results
            .iter()
            .map(|r| r.score)
            .fold(f64::NEG_INFINITY, f64::max);
        let terms: Vec<&str> = query
            .split_whitespace()
            .filter(|t| t.chars().count() >= 2)
            .collect();
        for term in terms {
            let rows = store.nodes_by_exact_name_nocase(term, &kinds, &languages)?;
            for node in rows {
                if !existing_ids.contains(&node.id) {
                    existing_ids.insert(node.id.clone());
                    results.push(SearchResult {
                        node,
                        score: max_fts_score,
                    });
                }
            }
        }
    }

    seed_named_nodes(store, &options.seed_names, &kinds, &languages, &mut results)?;
    seed_multi_segment_definers(store, query, &kinds, &mut results)?;

    if !results.is_empty() && (!text.is_empty() || !query.is_empty()) {
        let scoring_query = if !text.is_empty() { &text } else { query };
        for result in &mut results {
            let deprioritized = options
                .deprioritize
                .as_ref()
                .is_some_and(|matcher| matcher.is_match(&result.node.file_path));
            let name_bonus = scoring::name_match_bonus(&result.node.name, scoring_query);
            result.score += scoring::kind_bonus(result.node.kind)
                + scoring::score_path_relevance(
                    &result.node.file_path,
                    scoring_query,
                    project_name_tokens,
                    deprioritized,
                )
                + if deprioritized {
                    (name_bonus * 0.75).round()
                } else {
                    name_bonus
                };
        }

        sort_by_exact_name_then_score_desc(
            &mut results,
            scoring_query,
            options.deprioritize.as_deref(),
        );
        if results.len() > limit as usize {
            results.truncate(limit as usize);
        }
    }

    if !path_filters.is_empty() {
        let lowered: Vec<String> = path_filters.iter().map(|p| p.to_lowercase()).collect();
        results.retain(|r| {
            let fp = r.node.file_path.to_lowercase();
            lowered.iter().any(|p| fp.contains(p.as_str()))
        });
    }
    if !name_filters.is_empty() {
        let lowered: Vec<String> = name_filters.iter().map(|n| n.to_lowercase()).collect();
        results.retain(|r| {
            let nm = r.node.name.to_lowercase();
            lowered.iter().any(|n| nm.contains(n.as_str()))
        });
    }

    Ok(results)
}

fn sort_by_score_desc(results: &mut [SearchResult]) {
    results.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

fn sort_by_exact_name_then_score_desc(
    results: &mut [SearchResult],
    query: &str,
    deprioritize: Option<&DeprioritizeMatcher>,
) {
    // Both sorts are stable: establish score order first, then group exact whole-name
    // (or exact qualified-name) matches ahead of non-exact rows without mutating the
    // externally visible scores.
    sort_by_score_desc(results);
    results.sort_by(|a, b| {
        let a_is_exact = (scoring::is_exact_name_match(&a.node.name, query)
            || is_exact_qualified_match(&a.node, query))
            && !deprioritize.is_some_and(|matcher| matcher.is_match(&a.node.file_path));
        let b_is_exact = (scoring::is_exact_name_match(&b.node.name, query)
            || is_exact_qualified_match(&b.node, query))
            && !deprioritize.is_some_and(|matcher| matcher.is_match(&b.node.file_path));
        b_is_exact.cmp(&a_is_exact)
    });
}

fn segments_from_end(name: &str) -> impl Iterator<Item = &str> {
    name.rsplit(['.', ':']).filter(|part| !part.is_empty())
}

fn matches_qualified_suffix(symbol: &str, qualified_name: &str) -> bool {
    let mut held = segments_from_end(qualified_name);
    let mut wanted = 0usize;
    for part in segments_from_end(symbol) {
        if held.next() != Some(part) {
            return false;
        }
        wanted += 1;
    }
    wanted > 1
}

fn is_exact_qualified_match(node: &Node, query: &str) -> bool {
    let trimmed = query.trim();
    if !(trimmed.contains("::") || trimmed.contains('.')) {
        return false;
    }
    trimmed.split_whitespace().any(|tok| {
        (tok.contains("::") || tok.contains('.'))
            && segments_from_end(tok).count() >= 2
            && (node.qualified_name == tok || matches_qualified_suffix(tok, &node.qualified_name))
    })
}

/// Qualified B-Tree seeding (`Type::method` / `Class.method`): seeks
/// `idx_nodes_qualified_name` directly and falls back to `idx_nodes_name` on
/// the final segment with reverse-segment suffix matching, preventing FTS5
/// `LIMIT` truncation from hiding overloaded definitions without mutating
/// externally visible FTS scores.
fn seed_qualified_nodes(
    store: &Store,
    text: &str,
    kinds: &[NodeKind],
    languages: &[Language],
    results: &mut Vec<SearchResult>,
) -> rusqlite::Result<()> {
    let qualified_tokens: Vec<&str> = text
        .split_whitespace()
        .filter(|t| (t.contains("::") || t.contains('.')) && segments_from_end(t).count() >= 2)
        .collect();
    if qualified_tokens.is_empty() {
        return Ok(());
    }

    let seed_score = if results.is_empty() {
        INFIX_SEED_SCORE
    } else {
        results
            .iter()
            .map(|r| r.score)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let mut existing_ids: HashSet<String> = results.iter().map(|r| r.node.id.clone()).collect();

    for token in qualified_tokens {
        let mut seen_local: HashSet<String> = HashSet::new();
        let mut matched: Vec<Node> = Vec::new();
        let matches_filters = |n: &Node| {
            (kinds.is_empty() || kinds.contains(&n.kind))
                && (languages.is_empty() || languages.contains(&n.language))
        };

        // Always combine direct `idx_nodes_qualified_name` seek AND final-segment
        // `idx_nodes_name` reverse-suffix seek so a top-level `Sender::send` can
        // never mask a deeper module-qualified `mpsc::Sender::send`.
        for node in store.nodes_by_qualified_name(token)? {
            if matches_filters(&node) && seen_local.insert(node.id.clone()) {
                matched.push(node);
            }
        }
        let mut rev = segments_from_end(token);
        if let (Some(last), Some(second_last)) = (rev.next(), rev.next()) {
            for node in
                store.nodes_by_name_with_context(last, second_last, false, kinds, languages)?
            {
                if (node.qualified_name == token
                    || matches_qualified_suffix(token, &node.qualified_name))
                    && seen_local.insert(node.id.clone())
                {
                    matched.push(node);
                }
            }
        }

        matched.sort_by(|a, b| {
            (&a.file_path, a.start_line, &a.id).cmp(&(&b.file_path, b.start_line, &b.id))
        });

        for node in matched {
            if existing_ids.insert(node.id.clone()) {
                results.push(SearchResult {
                    node,
                    score: seed_score,
                });
            }
        }
    }

    Ok(())
}

fn seed_named_nodes(
    store: &Store,
    seed_names: &[String],
    kinds: &[NodeKind],
    languages: &[Language],
    results: &mut Vec<SearchResult>,
) -> rusqlite::Result<()> {
    if seed_names.is_empty() {
        return Ok(());
    }
    let mut existing = results
        .iter()
        .map(|result| result.node.id.clone())
        .collect::<HashSet<_>>();
    for name in seed_names {
        for node in store.nodes_by_exact_name_nocase(name, kinds, languages)? {
            if existing.insert(node.id.clone()) {
                results.push(SearchResult {
                    node,
                    score: INFIX_SEED_SCORE * 0.6,
                });
            }
        }
    }
    Ok(())
}

/// Multi-hump field-name seeding (upstream `1de7e8f` #1319).
///
/// A query token that names a multi-SEGMENT field (`userProfileId`,
/// `user_profile_id`, `ProfileInfo`) but matches no symbol EXACTLY is seeded
/// with the callables that DEFINE it — the ones whose own segments contain the
/// query's segment run contiguously. Scoped to multi-segment tokens so the
/// natural-language guard on bare words is untouched, and applied only when the
/// token is not already an exact symbol name so exact matches always win.
///
/// A candidate whose name merely CONTAINS the lowercase run without a segment
/// boundary (`xxprofileinfoxx`) is rejected: a silent miss beats a wrong answer.
fn seed_multi_segment_definers(
    store: &Store,
    query: &str,
    kinds: &[NodeKind],
    results: &mut Vec<SearchResult>,
) -> rusqlite::Result<()> {
    let mut existing: HashSet<String> = results.iter().map(|r| r.node.id.clone()).collect();
    for token in query.split_whitespace() {
        if !scoring::is_multi_segment_identifier(token) {
            continue;
        }
        if results.iter().any(|r| r.node.name == token) {
            continue;
        }
        if !store.nodes_by_lower_name(&token.to_lowercase())?.is_empty() {
            continue;
        }
        let needle: String = token
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_lowercase();
        if needle.is_empty() {
            continue;
        }
        let mut seeded = 0usize;
        for node in store.seedable_nodes_by_name_infix(&needle, INFIX_CANDIDATE_CAP)? {
            if seeded >= INFIX_SEED_CAP {
                break;
            }
            if !kinds.is_empty() && !kinds.contains(&node.kind) {
                continue;
            }
            if !scoring::name_segments_contain_run(&node.name, token) {
                continue;
            }
            if !existing.insert(node.id.clone()) {
                continue;
            }
            results.push(SearchResult {
                node,
                score: INFIX_SEED_SCORE,
            });
            seeded += 1;
        }
    }
    Ok(())
}

fn search_nodes_fuzzy(
    store: &Store,
    text: &str,
    kinds: &[NodeKind],
    languages: &[Language],
    limit: i64,
) -> rusqlite::Result<Vec<SearchResult>> {
    if limit <= 0 {
        return Ok(Vec::new());
    }
    let lowered = text.to_lowercase();
    let orig_char_len = text.chars().count();
    let query_char_len = lowered.chars().count();
    let max_dist = if query_char_len <= 4 { 1 } else { 2 };
    let is_ascii_query = text.is_ascii();
    // Non-ASCII queries/candidates can expand on lowercase (e.g. `İ` -> `i\u{0307}`),
    // so anchor `min_len` on the shorter of original vs lowercased length and widen by 1.
    let min_len = if is_ascii_query {
        query_char_len.saturating_sub(max_dist)
    } else {
        orig_char_len
            .min(query_char_len)
            .saturating_sub(max_dist + 1)
    };
    let max_len = query_char_len + max_dist;

    let candidate_names = store.node_names_by_len_range(min_len, max_len)?;
    // 3-bucket counting sort (`dist in 0..=2`): O(K), preserving `ORDER BY name`.
    let mut buckets: [Vec<String>; 3] = Default::default();
    let mut prev: Vec<usize> = Vec::with_capacity(query_char_len + 1);
    let mut cur: Vec<usize> = Vec::with_capacity(query_char_len + 1);
    let mut cand_chars: Vec<char> = Vec::new();
    let mut query_chars: Option<Vec<char>> = if is_ascii_query {
        None
    } else {
        Some(lowered.chars().collect())
    };

    for name in candidate_names {
        let dist = if is_ascii_query && name.is_ascii() {
            bounded_edit_distance_ascii_ignore_case(
                name.as_bytes(),
                lowered.as_bytes(),
                max_dist,
                &mut prev,
                &mut cur,
            )
        } else {
            let q_chars = query_chars.get_or_insert_with(|| lowered.chars().collect());
            cand_chars.clear();
            cand_chars.extend(name.to_lowercase().chars());
            bounded_edit_distance_with_buf(&cand_chars, q_chars, max_dist, &mut prev, &mut cur)
        };
        if dist <= max_dist {
            buckets[dist].push(name);
        }
    }

    let followup_cap = std::cmp::max(limit * 2, 50) as usize;
    let mut capped: Vec<(String, usize)> = Vec::with_capacity(followup_cap.min(64));
    'outer: for (dist, bucket) in buckets.into_iter().enumerate().take(max_dist + 1) {
        for name in bucket {
            capped.push((name, dist));
            if capped.len() >= followup_cap {
                break 'outer;
            }
        }
    }
    if capped.is_empty() {
        return Ok(Vec::new());
    }

    let mut by_name =
        store.nodes_by_names_filtered(capped.iter().map(|(n, _)| n.as_str()), kinds, languages)?;

    const PER_NAME_FUZZY_CAP: usize = 5;
    let mut results: Vec<SearchResult> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (name, dist) in capped {
        if results.len() >= limit as usize {
            break;
        }
        let Some(rows) = by_name.remove(&name) else {
            continue;
        };
        for node in rows.into_iter().take(PER_NAME_FUZZY_CAP) {
            if !seen.insert(node.id.clone()) {
                continue;
            }
            results.push(SearchResult {
                node,
                score: 1.0 / (1.0 + dist as f64),
            });
            if results.len() >= limit as usize {
                break;
            }
        }
    }
    Ok(results)
}
