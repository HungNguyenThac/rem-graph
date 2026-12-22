//! Choose the Explore opening before resolving any steps.

use rem_graph_core::flows::{
    Asked, Flow, Flows, MULTI_WORD_PHRASE_MIN_WORDS, ScoredFlow, active_filter_query,
    is_clear_top_flow,
};
use rem_graph_graph::query::scoring::STOP_WORDS;

pub(crate) enum Opening<'a> {
    Named {
        hits: Vec<Asked<'a>>,
        complete: bool,
    },
    Outline(&'a Flow),
    Candidates(Vec<ScoredFlow<'a>>),
}

pub(crate) fn explore_opening<'a>(
    flows: &'a Flows,
    question: &str,
    bare: bool,
) -> Option<Opening<'a>> {
    let query = active_filter_query(question)?;
    let mut scored = flows.filter_scored(query, bare);
    let top = *scored.first()?;
    let clear = is_clear_top_flow(&scored);
    if top.exact_id_match {
        if clear {
            return Some(Opening::Outline(top.flow));
        }
        scored.retain(|hit| hit.exact_id_match);
        return Some(Opening::Candidates(scored));
    }
    if top.exact_phrase_tier == 0 {
        // The ranking serves flow queries: it counts "the" and words of the
        // description, which any question about code shares with some flow.
        let named = top
            .flow
            .naming_words(query, bare, |word| STOP_WORDS.contains(&word));
        return (clear && named >= MULTI_WORD_PHRASE_MIN_WORDS)
            .then_some(Opening::Outline(top.flow));
    }
    let mut hits = flows.asked_about(query, bare);
    let total = hits.len();
    // A shared phrase is not a request for two flows. Check both openers
    // against all matches before discarding any shorter aliases.
    if distinct_pair(&hits, top.flow, bare) {
        hits.truncate(2);
    } else if clear {
        hits.retain(|hit| hit.flow.id == top.flow.id);
    } else {
        scored.retain(|hit| hit.exact_phrase_tier > 0);
        return Some(Opening::Candidates(scored));
    }
    (!hits.is_empty()).then_some(Opening::Named {
        complete: hits.len() == total,
        hits,
    })
}

fn distinct_pair(hits: &[Asked<'_>], top: &Flow, bare: bool) -> bool {
    let mut pair = super::headed(hits);
    let (Some(a), Some(b)) = (pair.next(), pair.next()) else {
        return false;
    };
    a.phrase != b.phrase
        && (a.flow.id == top.id || b.flow.id == top.id)
        && a.uniquely_names_flow(hits, bare)
        && b.uniquely_names_flow(hits, bare)
}
