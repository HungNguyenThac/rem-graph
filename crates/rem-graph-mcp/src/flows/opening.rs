//! Choose the Explore opening before resolving any steps.

use rem_graph_core::flows::{
    Asked, Flow, Flows, ScoredFlow, active_filter_query, is_clear_top_flow,
};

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
    let scored = flows.filter_scored(query, bare);
    let top = scored.first()?;
    // An isolated symbol is weak evidence unless it is an exact id.
    if !top.exact_id_match && top.exact_phrase_tier == 0 && top.matched_tokens < 2 {
        return None;
    }
    let clear = is_clear_top_flow(&scored);
    if top.exact_phrase_tier > 0 && !top.exact_id_match {
        let mut hits = flows.asked_about(query, bare);
        let total = hits.len();
        // A shared phrase is not a request for two flows. Check both openers
        // against all matches before discarding any shorter aliases.
        if distinct_pair(&hits, top.flow, bare) {
            hits.truncate(2);
        } else if clear {
            hits.retain(|hit| hit.flow.id == top.flow.id);
        } else {
            return Some(Opening::Candidates(scored));
        }
        if !hits.is_empty() {
            return Some(Opening::Named {
                complete: hits.len() == total,
                hits,
            });
        }
    }
    if clear {
        Some(Opening::Outline(top.flow))
    } else {
        Some(Opening::Candidates(scored))
    }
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
