//! Query-time graph-derived segment matching for explore retrieval and the
//! prompt-hook MEDIUM tier.
//!
//! Rust port of upstream `CodeGraph.getSegmentMatches` (`src/index.ts:908-1030`,
//! #1136 `e699ee9` + #1144/#1145/#1146 hardening from `35611b9`). Instead of
//! reading an index-time `name_segment_vocab` table (which would break this
//! project's golden `.schema` parity), the segment / co-occurrence / rarity map
//! is derived on demand from the already-indexed node names. Only the names
//! that can hold one of the prompt's words as a segment are read
//! ([`Store::distinct_non_file_node_names_containing`]): the answer depends on
//! no other name, and on a large index reading and splitting every name cost
//! seconds per query. The tier is a pure function of the
//! prompt prose words + the current node-name set, and its output is
//! deterministically ordered (matching this project's determinism invariant).

use std::collections::BTreeMap;

use rem_graph_core::types::NodeKind;
use rem_graph_store::Store;

use crate::segments::{segment_lookup_variants, split_identifier_segments};

/// A single word matching hundreds of names in a big repo is noise, not signal:
/// the single-word (Tier B) rarity ceiling. Co-occurrence (Tier A) is exempt —
/// two words on one name is already discriminative. Mirrors upstream
/// `SEGMENT_RARITY_CEILING = 25`.
const SEGMENT_RARITY_CEILING: usize = 25;

/// A symbol whose name-segments match prose words from a prompt — the
/// graph-derived signal behind the front-load hook's MEDIUM tier. Always
/// verified to exist in `nodes` at the time it is returned. Mirrors upstream
/// `SegmentMatch` (`types.ts`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentMatch {
    pub name: String,
    pub kind: NodeKind,
    pub file_path: String,
    pub start_line: i64,
    pub matched_words: Vec<String>,
}

/// Which indexed symbols do these prose `words` name? "state machine des
/// commandes" → `OrderStateMachine`, in any human language whose technical
/// nouns are Latin script — no keyword list involved.
///
/// Precision comes from the repo's own naming statistics, not a vocabulary:
/// - CO-OCCURRENCE (Tier A): ≥2 DISTINCT prompt words that are segments of the
///   SAME name is strong evidence and always qualifies. Variants of one word
///   are folded back to that word (#1146), so a plural pair can't tie a genuine
///   two-word match.
/// - RARITY (Tier B, only if Tier A empty): a single matched word qualifies
///   only when it is ≥5 chars, its segment clusters across ≥2 and
///   ≤[`SEGMENT_RARITY_CEILING`] distinct names, and the candidate name has ≥2
///   segments.
///
/// Every candidate is re-verified against `nodes` (via [`Store::nodes_by_name`])
/// and a non-file/non-import representative is picked (#1144), so a returned
/// symbol is guaranteed to exist right now. The result is sorted by coverage
/// (desc) then name length (asc) then name (asc) for determinism.
pub fn get_segment_matches(store: &Store, words: &[String], limit: usize) -> Vec<SegmentMatch> {
    if words.is_empty() {
        return Vec::new();
    }

    // variant → original word (plural folding), for coverage accounting. First
    // writer wins so a variant maps to a single stable original word.
    let mut variant_to_word: BTreeMap<String, String> = BTreeMap::new();
    for word in words {
        for variant in segment_lookup_variants(word) {
            variant_to_word
                .entry(variant)
                .or_insert_with(|| word.clone());
        }
    }

    // Every name a variant can be a segment of; no other name can become a
    // candidate, in either tier.
    let variants: Vec<String> = variant_to_word.keys().cloned().collect();
    let names = match store.distinct_non_file_node_names_containing(&variants) {
        Ok(names) => names,
        Err(_) => return Vec::new(),
    };
    segment_matches_among(store, &variant_to_word, &names, limit)
}

/// [`get_segment_matches`] over `names`: distinct node names in name order,
/// holding at least every name one of the variants is a segment of.
fn segment_matches_among(
    store: &Store,
    variant_to_word: &BTreeMap<String, String>,
    names: &[String],
    limit: usize,
) -> Vec<SegmentMatch> {
    // 1-pass segment extraction: build `segment_to_names`, track segment count,
    // and collect Tier-A co-occurrence candidates simultaneously via O(log |V|)
    // `variant_to_word.get(seg)` lookups instead of an O(|N| * |V| * |S|) scan.
    let mut segment_to_names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut name_segment_count: BTreeMap<String, usize> = BTreeMap::new();
    let mut candidates: Vec<(String, Vec<String>)> = Vec::new();

    for name in names {
        let segs = split_identifier_segments(name);
        name_segment_count.insert(name.clone(), segs.len());
        let mut matched_words: Vec<String> = Vec::new();
        for seg in segs {
            if let Some(word) = variant_to_word.get(&seg)
                && !matched_words.contains(word)
            {
                matched_words.push(word.clone());
            }
            segment_to_names.entry(seg).or_default().push(name.clone());
        }
        if matched_words.len() >= 2 {
            candidates.push((name.clone(), matched_words));
        }
    }

    // Tier B: single rare word — only if co-occurrence found nothing.
    if candidates.is_empty() {
        let single_word_variants: Vec<&String> = variant_to_word
            .keys()
            .filter(|v| {
                variant_to_word
                    .get(*v)
                    .is_some_and(|w| w.chars().count() >= 5)
            })
            .collect();

        // (variant, distinct-name count) for the eligible variants.
        let mut rare: Vec<(String, usize)> = single_word_variants
            .iter()
            .filter_map(|v| segment_to_names.get(*v).map(|ns| ((*v).clone(), ns.len())))
            .filter(|(_, n)| *n >= 2 && *n <= SEGMENT_RARITY_CEILING)
            .collect();
        // Rarest first, then variant name for a stable tie-break; take 2.
        rare.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        rare.truncate(2);

        for (variant, _count) in rare {
            let word = variant_to_word.get(&variant).cloned().unwrap_or_default();
            if let Some(candidate_names) = segment_to_names.get(&variant) {
                // Names for a segment: shortest name first, capped at 12 (upstream).
                let mut sorted = candidate_names.clone();
                sorted.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
                for name in sorted.into_iter().take(12) {
                    if name_segment_count.get(&name).copied().unwrap_or(0) < 2 {
                        continue;
                    }
                    candidates.push((name, vec![word.clone()]));
                }
            }
        }
    }

    // Sort by coverage (desc), then name length (asc), then name (asc).
    candidates.sort_by(|a, b| {
        b.1.len()
            .cmp(&a.1.len())
            .then_with(|| a.0.len().cmp(&b.0.len()))
            .then_with(|| a.0.cmp(&b.0))
    });

    // Deduplicate candidate names in priority order before a single batched SQL
    // honesty lookup (`nodes_by_names`), replacing N+1 `nodes_by_name` queries.
    let mut deduped: Vec<(String, Vec<String>)> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for (name, matched) in candidates {
        if seen.insert(name.clone()) {
            deduped.push((name, matched));
        }
    }
    if deduped.is_empty() || limit == 0 {
        return Vec::new();
    }

    // Fetch in small priority-ordered chunks so large Tier-A candidate sets
    // stop as soon as `limit` verified representatives are collected.
    let chunk_size = limit.max(8);
    let mut out: Vec<SegmentMatch> = Vec::with_capacity(limit);
    for chunk in deduped.chunks(chunk_size) {
        if out.len() >= limit {
            break;
        }
        let by_name = match store.nodes_by_names(chunk.iter().map(|(n, _)| n.as_str())) {
            Ok(map) => map,
            Err(_) => return out,
        };
        for (name, matched) in chunk {
            if out.len() >= limit {
                break;
            }
            let Some(nodes) = by_name.get(name) else {
                continue;
            };
            let rep = nodes
                .iter()
                .find(|n| n.kind != NodeKind::File && n.kind != NodeKind::Import);
            let Some(rep) = rep else {
                continue;
            };
            let mut matched_sorted = matched.clone();
            matched_sorted.sort();
            out.push(SegmentMatch {
                name: name.clone(),
                kind: rep.kind,
                file_path: rep.file_path.clone(),
                start_line: rep.start_line,
                matched_words: matched_sorted,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use rem_graph_core::types::{Language, Node};

    use super::*;

    fn store_with(test_name: &str, names: &[&str]) -> Store {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "rem-graph-segment-match-{test_name}-{}-{:?}.db",
            std::process::id(),
            std::time::SystemTime::now()
        ));
        let mut store = Store::open(&path).expect("open store");
        let nodes: Vec<Node> = names
            .iter()
            .enumerate()
            .map(|(i, name)| Node {
                id: format!("function:n{i}"),
                kind: NodeKind::Function,
                name: name.to_string(),
                qualified_name: name.to_string(),
                file_path: "src/a.ts".into(),
                language: Language::TypeScript,
                start_line: i as i64 + 1,
                end_line: i as i64 + 1,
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
                updated_at: 1,
            })
            .collect();
        store.upsert_nodes(&nodes).expect("upsert nodes");
        store
    }

    /// The names read for a query are only those a word can be a segment of.
    /// The answer must be the one every name gives: both tiers, plural
    /// variants, acronyms, snake_case, mixed case and names SQLite cannot
    /// case-fold.
    #[test]
    fn reading_only_the_names_a_word_can_match_changes_no_answer() {
        let store = store_with(
            "prefilter",
            &[
                "OrderStateMachine",
                "order_state_reducer",
                "StateMachineFactory",
                "HTMLParser",
                "parseHtmlTree",
                "CheckoutService",
                "checkout_services_registry",
                "ÉcoleRegistry",
                "registryOfÉcoles",
                "ÉtudeÉcole",
                "PatchQueue",
                "apply_patches",
                "unrelatedThing",
                "state",
                "Machine",
            ],
        );
        let all: Vec<String> = store
            .distinct_non_file_node_names()
            .unwrap()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        let mut answered = 0;
        for words in [
            vec!["state", "machine"],
            vec!["order", "states", "machines"],
            vec!["checkout"],
            vec!["services"],
            vec!["patches"],
            vec!["parser", "html"],
            vec!["registry"],
            vec!["école"],
            vec!["écoles", "registry"],
            // Reachable only through the names SQLite cannot case-fold.
            vec!["étude", "école"],
            vec!["missing"],
        ] {
            let words: Vec<String> = words.into_iter().map(String::from).collect();
            let mut variant_to_word: BTreeMap<String, String> = BTreeMap::new();
            for word in &words {
                for variant in segment_lookup_variants(word) {
                    variant_to_word
                        .entry(variant)
                        .or_insert_with(|| word.clone());
                }
            }
            let from_every_name = segment_matches_among(&store, &variant_to_word, &all, 8);
            assert_eq!(
                get_segment_matches(&store, &words, 8),
                from_every_name,
                "{words:?}"
            );
            answered += usize::from(!from_every_name.is_empty());
        }
        assert!(answered >= 7, "the queries must exercise real matches");
    }
}
