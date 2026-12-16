//! Weighted multi-field flow filtering with diacritic folding and bounded
//! query scanning.

use std::collections::HashSet;

use crate::terms::{fold_text, is_combining_mark, words_capped};

use super::{Flow, Flows};

/// Minimum word count for a whole-phrase match to qualify as a strong
/// multi-word signal (Tier-1 boost in [`Flows::filter`] and opening head
/// blocks), preventing a single-word phrase from hijacking multi-word queries.
pub const MULTI_WORD_PHRASE_MIN_WORDS: usize = 2;

/// Maximum UTF-8 bytes scanned for leading whitespace and query prefixes in
/// flow filtering. Shared by [`Flows::filter`], MCP, and CLI via
/// [`active_filter_query`] so blank-query detection never diverges across
/// callers.
pub const FLOW_QUERY_MAX_BYTES: usize = 2_048;

/// Minimum character count of a query token to allow prefix matching in
/// [`Flows::filter`], avoiding noisy 1–2 char prefix hits.
const FILTER_PREFIX_MIN_CHARS: usize = 3;

/// Maximum words / deduplicated sub-tokens evaluated in [`Flows::filter`],
/// synchronized so Tier-1 phrase scanning and token scoring always cover the
/// exact same query prefix in bounded linear time.
const FILTER_MAX_QUERY_TOKENS: usize = 64;

const MATCH_NONE: u8 = 0;
const MATCH_PREFIX: u8 = 1;
const MATCH_EXACT: u8 = 2;

const WEIGHT_ID: (u32, u32) = (8, 4);
const WEIGHT_TITLE: (u32, u32) = (6, 3);
const WEIGHT_PHRASES: (u32, u32) = (4, 2);
const WEIGHT_DESCRIPTION: (u32, u32) = (2, 1);

/// Return `query` trimmed of leading whitespace while scanning at most
/// [`FLOW_QUERY_MAX_BYTES`] UTF-8 bytes, or `None` when empty / whitespace-only
/// within that bound. Single source of truth shared by [`Flows::filter`], MCP,
/// and CLI.
pub fn active_filter_query(query: &str) -> Option<&str> {
    trim_start_bounded(query, FLOW_QUERY_MAX_BYTES)
}

/// Skip leading whitespace in `text` while scanning at most `max_bytes` UTF-8
/// bytes. Returns `None` if empty or no non-whitespace scalar appears within
/// `max_bytes`. Runs in `O(max_bytes)`.
fn trim_start_bounded(text: &str, max_bytes: usize) -> Option<&str> {
    for (idx, c) in text.char_indices() {
        if !c.is_whitespace() {
            return Some(&text[idx..]);
        }
        if idx + c.len_utf8() >= max_bytes {
            return None;
        }
    }
    None
}

/// Whether `c` belongs to an atomic query token (alphanumeric or combining mark
/// attached to a base letter). Excludes `_`, `.`, `:` so identifier connectors
/// also serve as safe rollback boundaries.
fn is_query_token_char(c: char) -> bool {
    c.is_alphanumeric() || is_combining_mark(c)
}

/// Return a UTF-8 prefix of `text` of at most `max_bytes` bytes without cutting
/// inside a token or separating an NFD combining mark from its base character.
/// If a single unbroken token spans past `max_bytes` with no preceding
/// delimiter, returns `""` so callers never fabricate a bogus prefix token.
/// Runs in `O(max_bytes)` time even when `text` is megabytes long.
fn bound_query_prefix(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }
    let end = text.floor_char_boundary(max_bytes);
    // If the next scalar is not a token character, the token ending at `end` is intact.
    if text[end..]
        .chars()
        .next()
        .is_none_or(|c| !is_query_token_char(c))
    {
        return &text[..end];
    }
    // Otherwise `end` splits a token or combining sequence: roll back to the
    // nearest non-token delimiter in `text[..end]`, or `""` if none exists.
    match text[..end].rfind(|c: char| !is_query_token_char(c)) {
        Some(delim) => &text[..delim],
        None => "",
    }
}

impl Flows {
    /// Filter flows by weighted multi-field match across `id`, `title`,
    /// pre-tokenized `phrases`, and `description`, with optional diacritic
    /// folding and deterministic ranking:
    ///
    /// - Empty / whitespace-only `query` returns all flows sorted by `id`.
    /// - Non-empty `query` with no alphanumeric tokens (e.g. `"???"`) returns empty.
    /// - Multi-word exact phrase matches (`>= 2` words) earn Tier-1 boost, then
    ///   higher query-token coverage, then higher weighted exact/prefix score
    ///   (`id` 8/4, `title` 6/3, `phrases` 4/2, `description` 2/1; at most once
    ///   per `(flow, query_token, field)`), then `flow.id` ascending.
    /// - Bounded in time and memory ([`FLOW_QUERY_MAX_BYTES`],
    ///   `FILTER_MAX_QUERY_TOKENS`).
    pub fn filter(&self, query: &str, ignore_diacritics: bool) -> Vec<&Flow> {
        if self.flows.is_empty() {
            return Vec::new();
        }
        // Check blankness BEFORE word-boundary rollback so an oversized
        // non-empty query (e.g. `" " + "x".repeat(2048)`) that rolls back to
        // empty never falls through to returning all declared flows.
        let Some(after_ws) = active_filter_query(query) else {
            let mut all: Vec<&Flow> = self.flows.iter().collect();
            all.sort_by(|a, b| a.id.cmp(&b.id));
            return all;
        };
        let bounded = bound_query_prefix(after_ws, FLOW_QUERY_MAX_BYTES);
        let asked_all = words_capped(bounded, ignore_diacritics, FILTER_MAX_QUERY_TOKENS);
        if asked_all.is_empty() {
            return Vec::new();
        }
        let mut seen = HashSet::with_capacity(asked_all.len());
        let mut query_tokens: Vec<FilterQueryToken<'_>> = Vec::with_capacity(asked_all.len());
        let mut kept_words = 0usize;
        for (wi, word) in asked_all.iter().enumerate() {
            // Keep Tier-1 `asked` synchronized with `query_tokens`: only accept
            // a word if all its new sub-tokens fit within `FILTER_MAX_QUERY_TOKENS`
            // (always admitting the first word up to the cap).
            let new_subs = word
                .split(['_', '.', ':'])
                .filter(|s| !s.is_empty() && !seen.contains(s))
                .count();
            if wi > 0 && query_tokens.len() + new_subs > FILTER_MAX_QUERY_TOKENS {
                break;
            }
            for sub in word.split(['_', '.', ':']).filter(|s| !s.is_empty()) {
                if seen.insert(sub) {
                    let first_ascii = sub.is_ascii().then(|| sub.as_bytes()[0]);
                    query_tokens.push(FilterQueryToken {
                        text: sub,
                        allow_prefix: sub.chars().take(FILTER_PREFIX_MIN_CHARS).count()
                            == FILTER_PREFIX_MIN_CHARS,
                        first_ascii,
                    });
                    if query_tokens.len() >= FILTER_MAX_QUERY_TOKENS {
                        break;
                    }
                }
            }
            kept_words = wi + 1;
            if query_tokens.len() >= FILTER_MAX_QUERY_TOKENS {
                break;
            }
        }
        let asked = &asked_all[..kept_words];
        debug_assert!(!query_tokens.is_empty());
        let any_ascii_query = query_tokens.iter().any(|q| q.first_ascii.is_some());

        let mut scored: Vec<(usize, usize, u32, &Flow)> = Vec::new();
        let mut field_best = vec![MATCH_NONE; query_tokens.len()];
        let mut flow_matched = vec![false; query_tokens.len()];

        for flow in &self.flows {
            let pre = flow.pretokenized(ignore_diacritics);
            let mut exact_phrase_tier = 0usize;
            if asked.len() >= MULTI_WORD_PHRASE_MIN_WORDS {
                for wanted in pre {
                    let wlen = wanted.len();
                    if wlen >= MULTI_WORD_PHRASE_MIN_WORDS
                        && wlen <= asked.len()
                        && wlen > exact_phrase_tier
                        && asked.windows(wlen).any(|window| window == wanted)
                    {
                        exact_phrase_tier = wlen;
                    }
                }
            }

            flow_matched.fill(false);
            let mut score = 0u32;
            score = score.saturating_add(score_text_field(
                &flow.id,
                ignore_diacritics,
                any_ascii_query,
                &query_tokens,
                WEIGHT_ID,
                &mut field_best,
                &mut flow_matched,
            ));
            score = score.saturating_add(score_text_field(
                &flow.title,
                ignore_diacritics,
                any_ascii_query,
                &query_tokens,
                WEIGHT_TITLE,
                &mut field_best,
                &mut flow_matched,
            ));
            score = score.saturating_add(score_tokens(
                pre.iter()
                    .flat_map(|w| w.iter())
                    .flat_map(|tok| tok.split(['_', '.', ':']).filter(|s| !s.is_empty())),
                &query_tokens,
                match_folded_token,
                WEIGHT_PHRASES,
                &mut field_best,
                &mut flow_matched,
            ));
            score = score.saturating_add(score_text_field(
                &flow.description,
                ignore_diacritics,
                any_ascii_query,
                &query_tokens,
                WEIGHT_DESCRIPTION,
                &mut field_best,
                &mut flow_matched,
            ));

            // Every Tier-1 multi-word phrase match (`exact_phrase_tier >= 2`)
            // guarantees all of its sub-tokens are in `query_tokens` and score
            // under `WEIGHT_PHRASES`, so `score > 0` holds whenever Tier-1 fires.
            debug_assert!(score > 0 || exact_phrase_tier == 0);
            if score > 0 {
                let matched_tokens = flow_matched.iter().filter(|&&m| m).count();
                scored.push((exact_phrase_tier, matched_tokens, score, flow));
            }
        }

        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| b.2.cmp(&a.2))
                .then_with(|| a.3.id.cmp(&b.3.id))
        });
        scored.into_iter().map(|(_, _, _, flow)| flow).collect()
    }
}

#[derive(Clone, Copy)]
struct FilterQueryToken<'a> {
    text: &'a str,
    allow_prefix: bool,
    /// Leading lowercase ASCII byte when `text` is pure ASCII; `None` when
    /// `text` contains non-ASCII bytes so ASCII field tokens reject in O(1).
    first_ascii: Option<u8>,
}

fn match_folded_token(field_tok: &str, q: &FilterQueryToken<'_>) -> u8 {
    if field_tok == q.text {
        MATCH_EXACT
    } else if q.allow_prefix && field_tok.starts_with(q.text) {
        MATCH_PREFIX
    } else {
        MATCH_NONE
    }
}

fn match_ascii_token(raw_ascii_field_tok: &str, q: &FilterQueryToken<'_>) -> u8 {
    let Some(q_first) = q.first_ascii else {
        return MATCH_NONE;
    };
    let f = raw_ascii_field_tok.as_bytes();
    let Some(&f0) = f.first() else {
        return MATCH_NONE;
    };
    let qb = q.text.as_bytes();
    if f0.to_ascii_lowercase() != q_first {
        return MATCH_NONE;
    }
    if f.len() == qb.len() {
        if f.eq_ignore_ascii_case(qb) {
            return MATCH_EXACT;
        }
    } else if q.allow_prefix && f.len() > qb.len() && f[..qb.len()].eq_ignore_ascii_case(qb) {
        return MATCH_PREFIX;
    }
    MATCH_NONE
}

fn score_tokens<'a>(
    tokens: impl Iterator<Item = &'a str>,
    query_tokens: &[FilterQueryToken<'_>],
    matcher: fn(&str, &FilterQueryToken<'_>) -> u8,
    weights: (u32, u32),
    field_best: &mut [u8],
    flow_matched: &mut [bool],
) -> u32 {
    field_best.fill(MATCH_NONE);
    let mut exact_count = 0usize;
    let total = query_tokens.len();
    for tok in tokens {
        if exact_count == total {
            break;
        }
        for (qi, q) in query_tokens.iter().enumerate() {
            if field_best[qi] == MATCH_EXACT {
                continue;
            }
            let level = matcher(tok, q);
            if level > field_best[qi] {
                field_best[qi] = level;
                if level == MATCH_EXACT {
                    exact_count += 1;
                }
            }
        }
    }
    let mut delta = 0u32;
    for (qi, &level) in field_best.iter().enumerate() {
        match level {
            MATCH_EXACT => {
                delta = delta.saturating_add(weights.0);
                flow_matched[qi] = true;
            }
            MATCH_PREFIX => {
                delta = delta.saturating_add(weights.1);
                flow_matched[qi] = true;
            }
            _ => {}
        }
    }
    delta
}

fn score_text_field(
    text: &str,
    ignore_diacritics: bool,
    any_ascii_query: bool,
    query_tokens: &[FilterQueryToken<'_>],
    weights: (u32, u32),
    field_best: &mut [u8],
    flow_matched: &mut [bool],
) -> u32 {
    if text.is_ascii() {
        if !any_ascii_query {
            return 0;
        }
        score_tokens(
            text.split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|s| !s.is_empty()),
            query_tokens,
            match_ascii_token,
            weights,
            field_best,
            flow_matched,
        )
    } else {
        let folded = fold_text(text, ignore_diacritics);
        score_tokens(
            folded
                .split(|c: char| !c.is_alphanumeric())
                .filter(|s| !s.is_empty()),
            query_tokens,
            match_folded_token,
            weights,
            field_best,
            flow_matched,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::Step;

    fn make_flow(id: &str, title: &str, desc: &str, phrases: &[&str]) -> Flow {
        Flow::new(
            id.to_string(),
            title.to_string(),
            desc.to_string(),
            phrases.iter().map(|s| (*s).to_string()).collect(),
            Vec::new(),
            vec![Step {
                role: "entry".to_string(),
                symbol: Some("Entry.run".to_string()),
                file: None,
                kind: None,
                via: None,
                note: None,
            }],
        )
    }

    #[test]
    fn filter_scores_multi_field_diacritics_prefixes_and_deterministic_ties() {
        let flows = Flows {
            flows: vec![
                make_flow(
                    "assessment-submission",
                    "Assessment attempt submission",
                    "A learner submits an assessment attempt.",
                    &["assessment submission", "grade_assessment"],
                ),
                make_flow(
                    "clickhouse-analytics-ingestion",
                    "ClickHouse ring-buffered batch ingestion",
                    "Analytics writers buffer events in O(1) ring buffers.",
                    &["clickhouse batch", "analytics batch writer"],
                ),
                make_flow(
                    "student-enroll",
                    "Đăng ký học viên",
                    "Quy trình đăng ký và thu học phí ban đầu.",
                    &["đăng ký học", "ghi danh"],
                ),
                make_flow(
                    "generic-analytics",
                    "General metrics dashboard",
                    "analytics analytics analytics analytics analytics analytics",
                    &["analytics"],
                ),
                make_flow(
                    "tie-alpha",
                    "Billing sync",
                    "Syncs billing state.",
                    &["billing sync"],
                ),
                make_flow(
                    "tie-beta",
                    "Billing sync",
                    "Syncs billing state.",
                    &["billing sync"],
                ),
            ],
            ..Flows::default()
        };
        let ids = |q: &str, bare: bool| -> Vec<&str> {
            flows
                .filter(q, bare)
                .into_iter()
                .map(|f| f.id.as_str())
                .collect()
        };

        // Empty / whitespace returns all flows in declared order; punctuation-only returns empty.
        assert_eq!(ids("", true).len(), 6);
        assert_eq!(ids("   \t\n ", true).len(), 6);
        assert!(ids("???", true).is_empty());
        assert!(ids("---", true).is_empty());
        assert!(ids("nonexistent", true).is_empty());

        // Single-word query finds multi-word-phrase flows that `asked_about` misses.
        assert!(flows.asked_about("analytics", true).len() == 1);
        assert_eq!(
            ids("analytics", true),
            vec!["clickhouse-analytics-ingestion", "generic-analytics"],
            "description word spam must not outrank id+phrases+description; ties break by id"
        );
        assert_eq!(ids("assessment", true), vec!["assessment-submission"]);

        // Sub-token splitting on `_` lets `grade_assessment` phrase match `grade`.
        assert_eq!(ids("grade", true), vec!["assessment-submission"]);

        // Prefix >= 3 chars matches, while 1–2 chars require exact match (no noisy prefix).
        assert_eq!(
            ids("analytic", true),
            vec!["clickhouse-analytics-ingestion", "generic-analytics"]
        );
        assert!(
            ids("cl", true).is_empty(),
            "2-char token must not prefix-match 'clickhouse'"
        );
        assert_eq!(
            ids("an", true),
            vec!["assessment-submission"],
            "2-char token matches exact word 'an' only, never prefix-matching 'analytics'"
        );
        assert!(ids("ky", false).is_empty());

        // Exact match strictly beats prefix match on the same field.
        let exact_vs_prefix = Flows {
            flows: vec![
                make_flow(
                    "a-prefix",
                    "Analytics pipeline",
                    "Runs analytics.",
                    &["analytics run"],
                ),
                make_flow(
                    "z-exact",
                    "Analytic pipeline",
                    "Runs analytic.",
                    &["analytic run"],
                ),
            ],
            ..Flows::default()
        };
        assert_eq!(
            exact_vs_prefix
                .filter("analytic", true)
                .into_iter()
                .map(|f| f.id.as_str())
                .collect::<Vec<_>>(),
            vec!["z-exact", "a-prefix"]
        );

        // Multi-word exact phrase (>= 2 words) outranks higher non-phrase id+title match.
        let tier_flows = Flows {
            flows: vec![
                make_flow(
                    "alpha-order-refund",
                    "Order refund",
                    "Handles order refund.",
                    &["billing adjustment"],
                ),
                make_flow(
                    "zeta-reversal",
                    "Reversal",
                    "Reverses payment.",
                    &["order refund"],
                ),
            ],
            ..Flows::default()
        };
        assert_eq!(
            tier_flows
                .filter("order refund", true)
                .into_iter()
                .map(|f| f.id.as_str())
                .collect::<Vec<_>>(),
            vec!["zeta-reversal", "alpha-order-refund"]
        );

        // Higher query-token coverage strictly beats a higher single-token weighted score:
        // `z-covers-both` matches both "alpha" and "beta" in description (matched=2, score=4),
        // while `a-single-heavy` matches only "alpha" across id+title+phrases+desc (matched=1, score=20).
        let coverage_flows = Flows {
            flows: vec![
                make_flow("a-alpha", "Alpha pipeline", "Alpha only.", &["alpha"]),
                make_flow(
                    "z-covers-both",
                    "General flow",
                    "Handles alpha and beta.",
                    &[],
                ),
            ],
            ..Flows::default()
        };
        assert_eq!(
            coverage_flows
                .filter("alpha beta", true)
                .into_iter()
                .map(|f| f.id.as_str())
                .collect::<Vec<_>>(),
            vec!["z-covers-both", "a-alpha"],
            "covering more query tokens must outrank higher single-token weighted score"
        );

        // Multi-word `id` + `title` match must NOT be overridden by a 1-word phrase.
        assert_eq!(
            ids("clickhouse analytics ingestion", true),
            vec!["clickhouse-analytics-ingestion", "generic-analytics"]
        );

        // Multi-word exact phrase (>= 2 words) gets Tier-1 boost and breaks ties by id.
        assert_eq!(ids("billing sync", true), vec!["tie-alpha", "tie-beta"]);

        // Vietnamese exact vs diacritic-insensitive (including `đ` / `Đ`).
        assert_eq!(ids("Đăng ký", false), vec!["student-enroll"]);
        assert!(ids("dang ky", false).is_empty());
        assert_eq!(ids("dang ky", true), vec!["student-enroll"]);
        assert_eq!(ids("ĐĂNG KÝ", true), vec!["student-enroll"]);
        assert_eq!(ids("hoc phi", true), vec!["student-enroll"]);

        // ASCII flows must keep folded phrase cache as `Some(None)` (zero duplicate Vec).
        assert_eq!(
            flows.flows[1].phrase_tokens.folded.get(),
            Some(&None),
            "ASCII flow must reuse exact PreTokenizedPhrases with zero folded copy"
        );

        // 2-char UTF-8 Vietnamese word ("ký" = 3 bytes, 2 chars) must NOT prefix-match "kýa".
        let vi_flows = Flows {
            flows: vec![make_flow("vi-prefix", "Kýa test", "Kýa", &["kýa test"])],
            ..Flows::default()
        };
        assert!(
            vi_flows.filter("ký", false).is_empty(),
            "2-char non-ASCII token must not trigger 3-char prefix match"
        );
        assert!(
            vi_flows.filter("ky", true).is_empty(),
            "2-char folded token must not trigger 3-char prefix match"
        );

        // Unsorted manual `Flows` still returns deterministic `id`-sorted order on empty query.
        let unsorted = Flows {
            flows: vec![
                make_flow("zeta", "Zeta", "Desc", &[]),
                make_flow("alpha", "Alpha", "Desc", &[]),
            ],
            ..Flows::default()
        };
        assert_eq!(
            unsorted
                .filter("", true)
                .into_iter()
                .map(|f| f.id.as_str())
                .collect::<Vec<_>>(),
            vec!["alpha", "zeta"]
        );

        // Adversarial oversized query stays bounded and never panics (including multibyte UTF-8).
        let huge = format!("analytics {}", "đăng ".repeat(20_000));
        assert_eq!(
            ids(&huge, true)[0],
            "clickhouse-analytics-ingestion",
            "bounded prefix preserves leading match without quadratic blowup"
        );
        assert!(Flows::default().filter(&huge, true).is_empty());

        // `active_filter_query` leading-whitespace scan bound at exact FLOW_QUERY_MAX_BYTES:
        // 2,047 leading spaces still finds "analytics"; 2,048 leading spaces stops at bound (`None`).
        let just_under = format!("{}analytics", " ".repeat(FLOW_QUERY_MAX_BYTES - 1));
        let at_bound = format!("{}analytics", " ".repeat(FLOW_QUERY_MAX_BYTES));
        assert_eq!(active_filter_query(&just_under), Some("analytics"));
        assert_eq!(active_filter_query(&at_bound), None);
        assert_eq!(
            ids(&just_under, true),
            vec!["clickhouse-analytics-ingestion", "generic-analytics"]
        );
        assert_eq!(
            ids(&at_bound, true).len(),
            6,
            "leading whitespace reaching FLOW_QUERY_MAX_BYTES stops scanning and treats query as blank"
        );

        // `bound_query_prefix` boundary invariants:
        // 1) Preserves complete word ending immediately before a delimiter at byte 2048.
        let exact_end = format!("{} order refund tail", "a".repeat(2035));
        assert!(bound_query_prefix(&exact_end, FLOW_QUERY_MAX_BYTES).ends_with("order refund"));
        // 2) Never slices a punctuation-delimited token mid-word into a bogus prefix.
        let punct_split = format!("{},analgesic", "x".repeat(2043));
        assert!(
            ids(&punct_split, true).is_empty(),
            "truncated 'analgesic' must not become bogus 'anal' prefix"
        );
        // 3) Never strips NFD combining marks across the byte boundary.
        let nfd_split = format!("{},the\u{0302}m", "x".repeat(2044));
        assert!(!bound_query_prefix(&nfd_split, FLOW_QUERY_MAX_BYTES).ends_with("the"));
        // 4) Punctuation-delimited tail after an early space is not discarded back to byte 3.
        let mixed_delim = format!("tag {}", "foo-bar-".repeat(260));
        assert!(bound_query_prefix(&mixed_delim, FLOW_QUERY_MAX_BYTES).len() > 2_000);
        // 5) `_ . :`-joined oversized identifier never slices trailing token into a bogus prefix.
        let underscore_split = format!("{}_analgesic", "x".repeat(2043));
        assert!(
            ids(&underscore_split, true).is_empty(),
            "truncated '_analgesic' must not become bogus 'anal' prefix"
        );
        assert_eq!(bound_query_prefix("analgesic", 4), "");
        // 6) Oversized non-empty queries that roll back to empty NEVER return all flows.
        for non_matching_huge in [
            format!(" {}", "z".repeat(2048)),
            format!(" {}", "_".repeat(2048)),
            "\u{0301}".repeat(1025),
            format!("a{}", "\u{0301}".repeat(1025)),
        ] {
            assert!(
                ids(&non_matching_huge, true).is_empty(),
                "rolled-back oversized non-empty query must return empty, not all flows"
            );
        }

        // Tier-1 phrase words and scored `query_tokens` stay synchronized at the token cap:
        // words past the 64-token cap cannot earn Tier-1 boost with 0 score.
        let mut cap_query: Vec<String> = (0..64).map(|i| format!("w{i:02}")).collect();
        cap_query.push("order".to_string());
        cap_query.push("refund".to_string());
        let cap_q = cap_query.join(" ");
        let cap_flows = Flows {
            flows: vec![
                make_flow("a-weak", "Other", "w00", &["order refund"]),
                make_flow(
                    "z-order-refund",
                    "Order refund",
                    "Order refund",
                    &["order refund"],
                ),
            ],
            ..Flows::default()
        };
        assert_eq!(
            cap_flows
                .filter(&cap_q, true)
                .into_iter()
                .map(|f| f.id.as_str())
                .collect::<Vec<_>>(),
            vec!["a-weak"],
            "words past FILTER_MAX_QUERY_TOKENS must not trigger desynchronized Tier-1 boost"
        );

        // `match_ascii_token` never panics on empty token.
        let q_tok = FilterQueryToken {
            text: "abc",
            allow_prefix: true,
            first_ascii: Some(b'a'),
        };
        assert_eq!(match_ascii_token("", &q_tok), MATCH_NONE);
    }
}
