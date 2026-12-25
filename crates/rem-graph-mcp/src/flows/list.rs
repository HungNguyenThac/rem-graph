//! Bounded single-line truncation and MCP rendering for `rem_graph_flow`
//! list, query, not-found, and problem-warning views.

use rem_graph_core::flows::{FLOW_QUERY_MAX_BYTES, Flow, Flows};
use rem_graph_core::terms::is_combining_mark;

use super::{Status, summary_statuses};
use crate::node::{MAX_OUTPUT_LENGTH, cut_to_byte_budget, truncate_output};
use crate::schemas::ToolHints;

/// Max sibling matching flows listed beneath an auto-inlined top-1 flow.
pub(crate) const FLOW_INLINE_OTHER_CAP: usize = 5;

const FLOW_QUERY_DESC_MAX_HITS: usize = 10;
const FLOW_QUERY_DESC_MAX_CHARS: usize = 120;
const FLOW_QUERY_DISPLAY_MAX_CHARS: usize = 80;
const FLOW_QUERY_DISPLAY_MAX_BYTES: usize = 256;
const FLOW_TITLE_MAX_CHARS: usize = 200;
const FLOW_MAX_PROBLEM_LINES: usize = 20;
const FLOW_PROBLEM_LINE_MAX_CHARS: usize = 240;
const FLOW_PROBLEM_LINE_MAX_BYTES: usize = 256;

/// Collapse runs of whitespace to single ASCII spaces, trim ends, and truncate
/// to at most `max_chars` base characters AND `max_bytes` UTF-8 bytes (keeping
/// NFD combining marks intact with their base character), appending `…` when
/// cut.
///
/// Runs in strictly bounded `O(max_chars)` time and `O(max_bytes)` memory even
/// on multi-megabyte whitespace or combining-mark runs.
pub fn normalize_ws_truncated_bounded(text: &str, max_chars: usize, max_bytes: usize) -> String {
    const ELLIPSIS_BYTES: usize = '…'.len_utf8();
    if max_chars == 0 || max_bytes < ELLIPSIS_BYTES {
        return String::new();
    }
    const MAX_WS_SCAN: usize = FLOW_QUERY_MAX_BYTES;
    const MAX_COMBINING_PER_BASE: usize = 8;

    let mut out = String::with_capacity(text.len().min(max_bytes).min(max_chars.saturating_mul(2)));
    let mut base_count = 0usize;
    let mut last_base_byte = 0usize;
    let mut combining_on_current = 0usize;
    let mut pending_space = false;
    let mut truncated = false;
    let mut ws_scanned = 0usize;

    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_whitespace() {
            if base_count > 0 {
                pending_space = true;
            }
            ws_scanned += 1;
            if ws_scanned > MAX_WS_SCAN {
                truncated =
                    base_count > 0 || chars.peek().is_some_and(|next| !next.is_whitespace());
                break;
            }
            continue;
        }

        if is_combining_mark(c) && base_count > 0 && !pending_space {
            combining_on_current += 1;
            if combining_on_current > MAX_COMBINING_PER_BASE || out.len() + c.len_utf8() > max_bytes
            {
                truncated = true;
                break;
            }
            out.push(c);
            continue;
        }

        if pending_space {
            if base_count >= max_chars || out.len() + 1 > max_bytes {
                truncated = true;
                break;
            }
            last_base_byte = out.len();
            out.push(' ');
            base_count += 1;
            pending_space = false;
        }

        if base_count >= max_chars || out.len() + c.len_utf8() > max_bytes {
            truncated = true;
            break;
        }
        last_base_byte = out.len();
        out.push(c);
        base_count += 1;
        combining_on_current = 0;
    }

    if truncated {
        if base_count >= max_chars || out.len() + ELLIPSIS_BYTES > max_bytes {
            out.truncate(last_base_byte);
        }
        // Roll back whole base+combining clusters until `…` fits within `max_bytes`.
        while out.len() + ELLIPSIS_BYTES > max_bytes && !out.is_empty() {
            let mut prev = out.floor_char_boundary(out.len() - 1);
            while prev > 0 && out[prev..].chars().next().is_some_and(is_combining_mark) {
                prev = out.floor_char_boundary(prev - 1);
            }
            out.truncate(prev);
        }
        out.push('…');
    }
    out
}

/// Convenience wrapper over [`normalize_ws_truncated_bounded`] capping output at
/// `max_chars` base characters and `max_chars.saturating_mul(4).max(3)` UTF-8 bytes.
pub fn normalize_ws_truncated(text: &str, max_chars: usize) -> String {
    normalize_ws_truncated_bounded(text, max_chars, max_chars.saturating_mul(4).max(3))
}

fn build_problem_lines(flows: &Flows) -> Vec<String> {
    let mut out: Vec<String> = flows
        .problems
        .iter()
        .take(FLOW_MAX_PROBLEM_LINES)
        .map(|p| {
            let prefix = format!("⚠ {}: ", normalize_ws_truncated_bounded(&p.file, 80, 96));
            let msg_chars = FLOW_PROBLEM_LINE_MAX_CHARS
                .saturating_sub(prefix.chars().count())
                .max(1);
            let msg_bytes = FLOW_PROBLEM_LINE_MAX_BYTES
                .saturating_sub(prefix.len())
                .max('…'.len_utf8());
            format!(
                "{prefix}{}",
                normalize_ws_truncated_bounded(&p.message, msg_chars, msg_bytes)
            )
        })
        .collect();
    if flows.problems.len() > FLOW_MAX_PROBLEM_LINES {
        out.push(format!(
            "⚠ (+{} more unreadable declarations)",
            flows.problems.len() - FLOW_MAX_PROBLEM_LINES
        ));
    }
    out
}

fn display_query_or_id(raw: &str) -> String {
    normalize_ws_truncated_bounded(
        raw,
        FLOW_QUERY_DISPLAY_MAX_CHARS,
        FLOW_QUERY_DISPLAY_MAX_BYTES,
    )
}

/// Render the not-found message for an unknown `rem_graph_flow(id: ...)`,
/// preserving bounded `⚠` problem lines inside [`MAX_OUTPUT_LENGTH`].
pub(crate) fn render_unknown_flow(id: &str, flows: &Flows) -> String {
    let problem_lines = build_problem_lines(flows);
    let display_id = display_query_or_id(id);
    let tail_bytes: usize = problem_lines.iter().map(|line| 1 + line.len()).sum();
    let mut line = format!("No flow \"{display_id}\". Declared: ");
    if flows.flows.is_empty() {
        line.push_str("none.");
    } else {
        let max_line_bytes = MAX_OUTPUT_LENGTH.saturating_sub(tail_bytes);
        let mut shown = 0usize;
        for (idx, f) in flows.flows.iter().enumerate() {
            let remaining_after = flows.flows.len() - idx - 1;
            let sep = if idx == 0 { "" } else { ", " };
            let suffix_reserve = if remaining_after > 0 {
                let digits = remaining_after.ilog10() as usize + 1;
                ", … (+ more).".len() + digits
            } else {
                ".".len()
            };
            if line.len() + sep.len() + f.id.len() + suffix_reserve > max_line_bytes {
                break;
            }
            line.push_str(sep);
            line.push_str(&f.id);
            shown += 1;
        }
        let hidden = flows.flows.len() - shown;
        if hidden > 0 {
            if shown > 0 {
                line.push_str(", ");
            }
            line.push_str(&format!("… (+{hidden} more)."));
        } else {
            line.push('.');
        }
    }
    let mut lines = Vec::with_capacity(1 + problem_lines.len());
    lines.push(line);
    lines.extend(problem_lines);
    truncate_output(&lines.join("\n"))
}

/// The one lookup to make when no flow answers. A flow query is a short business phrase, which
/// `explore` answers worse than a question that names code, so the call is described, not run.
fn next_lookup(hints: ToolHints) -> &'static str {
    if hints.explore {
        "Call `rem_graph_explore` once with one question naming the controller, service or step you expect."
    } else if hints.search {
        "Call `rem_graph_search` with the controller, service or step name you expect."
    } else {
        "Search source with `rg`."
    }
}

/// No declaration exists. A configured directory that is missing, or a
/// misspelled `[flows]` key, is said: both look like a project without flows.
pub(crate) fn render_no_flows(flows: &Flows, hints: ToolHints) -> String {
    let next = next_lookup(hints);
    let mut text = format!("No business flows are declared. {next}");
    for warning in flows.warnings.iter().take(FLOW_MAX_PROBLEM_LINES) {
        text.push_str("\n⚠ ");
        text.push_str(&normalize_ws_truncated_bounded(
            warning,
            FLOW_PROBLEM_LINE_MAX_CHARS,
            FLOW_PROBLEM_LINE_MAX_BYTES,
        ));
    }
    text
}

/// No declaration loaded successfully. Keep the bounded diagnostics.
pub(crate) fn render_unreadable_flows(flows: &Flows) -> String {
    let problem_lines = build_problem_lines(flows);
    let mut lines = Vec::with_capacity(1 + problem_lines.len());
    lines.push("No business flow declarations could be loaded.".to_string());
    lines.extend(problem_lines);
    truncate_output(&lines.join("\n"))
}

/// Render the zero-match message for `rem_graph_flow(query: ...)`, preserving
/// bounded `⚠` problem lines.
pub(crate) fn render_no_flow_matches(query: &str, flows: &Flows, hints: ToolHints) -> String {
    let problem_lines = build_problem_lines(flows);
    let q = display_query_or_id(query);
    let mut lines = Vec::with_capacity(1 + problem_lines.len());
    lines.push(format!(
        "No business flows match \"{q}\" ({} declared). Do not list flows. {}",
        flows.flows.len(),
        next_lookup(hints)
    ));
    lines.extend(problem_lines);
    truncate_output(&lines.join("\n"))
}

/// Render the compact list or `query`-filtered list for `rem_graph_flow`,
/// eliding middle bullets when needed so footer and `⚠` problem warnings stay
/// within [`MAX_OUTPUT_LENGTH`].
pub(crate) fn render_flow_list(
    flows: &Flows,
    selected: &[&Flow],
    all_statuses: &[Vec<Status>],
    active_query: Option<(&str, usize)>,
) -> String {
    let problem_lines = build_problem_lines(flows);
    let hits = active_query.map_or(selected.len(), |(_, count)| count);
    let show_desc = active_query.is_some() && hits <= FLOW_QUERY_DESC_MAX_HITS;
    let header = match active_query {
        Some((query, _)) => format!(
            "## Business flows matching \"{}\" ({hits}/{})",
            display_query_or_id(query),
            flows.flows.len()
        ),
        None => "## Business flows".to_string(),
    };
    let footer = if active_query.is_some() {
        "Pass `id` for steps."
    } else {
        "Pass `id` for steps or `query` to filter."
    };
    let elision_prefix = "… (+";
    let elision_suffix = |hidden| match active_query {
        Some(_) if hidden == 1 => " more; narrow `query`)",
        Some(_) => " more matching flows; narrow `query`)",
        None => " more flows; pass `query` to filter)",
    };
    // Reserve exact bytes for header, footer, and bounded `⚠` problem lines
    // so oversized flow lists elide middle bullets instead of dropping warnings.
    let tail_bytes: usize = 1
        + footer.len()
        + problem_lines
            .iter()
            .map(|line| 1 + line.len())
            .sum::<usize>();
    let max_body_bytes = MAX_OUTPUT_LENGTH.saturating_sub(header.len() + tail_bytes);
    let mut lines = Vec::with_capacity(
        selected.len() + 2 + usize::from(hits > selected.len()) + problem_lines.len(),
    );
    lines.push(header);
    let mut used_body_bytes = 0usize;
    let mut shown = 0usize;
    for (idx, (flow, statuses)) in selected.iter().zip(all_statuses).enumerate() {
        let title = normalize_ws_truncated(&flow.title, FLOW_TITLE_MAX_CHARS);
        let state = summary_statuses(statuses);
        let bullet = if show_desc {
            let desc = normalize_ws_truncated(&flow.description, FLOW_QUERY_DESC_MAX_CHARS);
            if desc.is_empty() {
                format!("- `{}` {title} ({state})", flow.id)
            } else {
                format!("- `{}` {title} ({state}): {desc}", flow.id)
            }
        } else {
            format!("- `{}` {title} ({state})", flow.id)
        };
        let remaining_after = hits - idx - 1;
        let elision_reserve = if remaining_after > 0 {
            let digits = remaining_after.ilog10() as usize + 1;
            1 + elision_prefix.len() + digits + elision_suffix(remaining_after).len()
        } else {
            0
        };
        let line_cost = 1 + bullet.len();
        if used_body_bytes + line_cost + elision_reserve > max_body_bytes {
            break;
        }
        used_body_bytes += line_cost;
        lines.push(bullet);
        shown += 1;
    }
    if shown < hits {
        let hidden = hits - shown;
        lines.push(format!(
            "{elision_prefix}{hidden}{}",
            elision_suffix(hidden)
        ));
    }
    lines.push(footer.to_string());
    lines.extend(problem_lines);
    truncate_output(&lines.join("\n"))
}

/// Build the trailing sections (`Other matching flows` + bounded `⚠` problem
/// warnings) appended beneath an auto-inlined top-1 flow.
pub(crate) fn render_flow_inline_tail(
    flows: &Flows,
    others: &[&Flow],
    other_statuses: &[Vec<Status>],
    total_other_matches: usize,
) -> String {
    let mut tail_lines: Vec<String> = Vec::new();
    if !others.is_empty() {
        tail_lines.push(String::new());
        tail_lines.push("### Other matching flows".to_string());
        for (flow, statuses) in others.iter().zip(other_statuses) {
            let title = normalize_ws_truncated(&flow.title, FLOW_TITLE_MAX_CHARS);
            let state = summary_statuses(statuses);
            tail_lines.push(format!("- `{}` {title} ({state})", flow.id));
        }
        let hidden = total_other_matches.saturating_sub(others.len());
        if hidden > 0 {
            tail_lines.push(format!(
                "… (+{hidden} more matching flows; pass `id` or narrow `query`)"
            ));
        }
        tail_lines.push("Pass `id` for another flow's steps.".to_string());
    }
    let problem_lines = build_problem_lines(flows);
    if !problem_lines.is_empty() {
        tail_lines.push(String::new());
        tail_lines.extend(problem_lines);
    }
    tail_lines.join("\n")
}

/// Exact byte budget remaining for the auto-inlined top-1 flow body (including
/// any optional verification footer) once `tail` is reserved within
/// [`MAX_OUTPUT_LENGTH`].
pub(crate) fn flow_inline_body_budget(tail: &str) -> usize {
    if tail.is_empty() {
        MAX_OUTPUT_LENGTH
    } else {
        MAX_OUTPUT_LENGTH.saturating_sub(1 + tail.len())
    }
}

/// Join an auto-inlined top-1 flow body with its pre-rendered `tail`, cutting
/// `top_rendered` strictly within [`flow_inline_body_budget`] so `Other
/// matching flows` and `⚠` warnings are never clipped.
pub(crate) fn render_flow_inline_with_tail(top_rendered: &str, tail: &str) -> String {
    let body_budget = flow_inline_body_budget(tail);
    let body = cut_to_byte_budget(top_rendered, body_budget, "\n\n... (output truncated)");
    if tail.is_empty() {
        body
    } else {
        truncate_output(&format!("{body}\n{tail}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flow_list_reserves_exact_bytes_for_one_hidden_match() {
        let mut flows = Flows::default();
        for id in ["a", "b", "c", "d"] {
            let json = serde_json::json!({"id":id,"title":"Desk","description":"Booking",
                "steps":[{"role":"logic","symbol":"add"}]});
            flows
                .flows
                .push(rem_graph_core::flows::parse(&json.to_string(), id).unwrap());
        }
        let render = |flows: &Flows| {
            let selected = [0, 1, 2].map(|i| &flows.flows[i]);
            render_flow_list(
                flows,
                &selected,
                &[vec![], vec![], vec![]],
                Some(("desk", 4)),
            )
        };
        // Pad the untruncated ID to exercise the exact UTF-8 output boundary.
        let padding = MAX_OUTPUT_LENGTH - render(&flows).len();
        flows.flows[2].id.push_str(&"x".repeat(padding));
        let exact = render(&flows);
        assert_eq!(exact.len(), MAX_OUTPUT_LENGTH);
        assert_eq!(exact.matches("\n- `").count(), 3);
        assert!(exact.ends_with("… (+1 more; narrow `query`)\nPass `id` for steps."));

        flows.flows[2].id.push('x');
        let over = render(&flows);
        assert_eq!(over.matches("\n- `").count(), 2);
        assert!(over.ends_with("… (+2 more matching flows; narrow `query`)\nPass `id` for steps."));
    }

    #[test]
    fn normalize_ws_truncated_keeps_combining_marks_and_bounds_adversarial_inputs() {
        assert_eq!(
            normalize_ws_truncated("  hello\n\t world  ", 80),
            "hello world"
        );
        assert_eq!(
            normalize_ws_truncated("abce\u{0302}\u{0301}xy", 5),
            "abce\u{0302}\u{0301}…"
        );
        assert_eq!(normalize_ws_truncated("abcde\u{0302}\u{0301}x", 5), "abcd…");
        assert_eq!(
            normalize_ws_truncated("abcde\u{0302}\u{0301}", 5),
            "abcde\u{0302}\u{0301}"
        );
        let zalgo = format!("a{}b", "\u{0301}".repeat(500));
        let zalgo_out = normalize_ws_truncated(&zalgo, 5);
        assert!(
            zalgo_out.ends_with('…') && zalgo_out.len() < 40,
            "{zalgo_out:?}"
        );
        let byte_capped = normalize_ws_truncated_bounded(&zalgo, 240, 16);
        assert!(byte_capped.len() <= 16 && byte_capped.ends_with('…'));

        // Pure oversized whitespace stays empty (blank descriptions omit `: `),
        // while oversized leading whitespace followed immediately by text shows `…`.
        assert_eq!(
            normalize_ws_truncated_bounded(&" ".repeat(FLOW_QUERY_MAX_BYTES + 100), 80, 256),
            ""
        );
        let ws_then_text = format!("{}missing", " ".repeat(FLOW_QUERY_MAX_BYTES + 1));
        assert_eq!(normalize_ws_truncated_bounded(&ws_then_text, 80, 256), "…");
    }
}
