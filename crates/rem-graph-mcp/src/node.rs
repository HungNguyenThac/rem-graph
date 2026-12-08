//! Pure rendering, truncation, and formatting helpers for `rem_graph_node`.

use std::collections::HashSet;

use rem_graph_core::types::{Node, NodeKind};
use rem_graph_graph::graph::NodeEdge;

/// `TRAIL_CAP` from `tools.ts` — max callees/callers shown in a node trail.
const TRAIL_CAP: usize = 8;

/// Maximum symbols accepted in one `rem_graph_node` `symbols: [...]` batch.
pub(crate) const MAX_NODE_SYMBOLS: usize = 10;

/// Maximum member names suggested in a container outline or large-file hint.
pub(crate) const HINT_SYMBOL_CAP: usize = 3;

/// `MAX_OUTPUT_LENGTH` (`tools.ts` constant) shared by single and batch truncation.
pub(crate) const MAX_OUTPUT_LENGTH: usize = 50_000;

pub(crate) struct NodeRenderOpts<'a> {
    pub(crate) include_code: bool,
    pub(crate) show_trail: bool,
    pub(crate) compact_trail_header: bool,
    pub(crate) exclude_trail_ids: &'a HashSet<String>,
}

pub(crate) fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

pub(crate) fn normalize_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// At most `max_chars` characters of `s`, the last one `…` when it was cut.
pub(crate) fn truncate_chars_ellipsis(s: &str, max_chars: usize) -> String {
    if s.chars().nth(max_chars).is_none() {
        return s.to_string();
    }
    if max_chars == 0 {
        return String::new();
    }
    let mut out: String = s.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

/// `numberSourceLines` (`tools.ts:279-286`): `<n>\t<line>` per line.
pub(crate) fn number_source_lines_at(slice: &[&str], first_line_number: usize) -> String {
    slice
        .iter()
        .enumerate()
        .map(|(i, l)| format!("{}\t{}", first_line_number + i, l))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Count logical lines without double-counting a trailing newline.
pub(crate) fn logical_line_count(content: &str) -> usize {
    if content.is_empty() {
        return 0;
    }
    let trimmed = content.trim_end_matches('\n');
    if trimmed.is_empty() {
        0
    } else {
        trimmed.split('\n').count()
    }
}

/// Compute the UTF-8 safe byte offset where `truncate_output` cuts `text`,
/// returning `None` when `text` fits within [`MAX_OUTPUT_LENGTH`].
pub(crate) fn truncate_cut_offset(text: &str) -> Option<usize> {
    if text.len() <= MAX_OUTPUT_LENGTH {
        return None;
    }
    let truncated = &text[..text.floor_char_boundary(MAX_OUTPUT_LENGTH)];
    let last_newline = truncated.rfind('\n').unwrap_or(0);
    let cut = if last_newline as f64 > MAX_OUTPUT_LENGTH as f64 * 0.8 {
        last_newline
    } else {
        truncated.len()
    };
    Some(cut)
}

/// `truncateOutput` (`tools.ts:3312-3318`).
pub(crate) fn truncate_output(text: &str) -> String {
    let Some(cut) = truncate_cut_offset(text) else {
        return text.to_string();
    };
    format!("{}\n\n... (output truncated)", &text[..cut])
}

/// Join multi-symbol `rem_graph_node` sections and, when truncation applies,
/// report every requested symbol whose rendered section extends past the actual
/// truncation cut offset.
pub(crate) fn truncate_batch_output(sections: &[(&str, String)]) -> String {
    const SEP: &str = "\n\n---\n\n";
    let mut joined = String::new();
    let mut ends: Vec<(&str, usize)> = Vec::with_capacity(sections.len());
    for (idx, (sym, text)) in sections.iter().enumerate() {
        if idx > 0 {
            joined.push_str(SEP);
        }
        joined.push_str(text);
        ends.push((*sym, joined.len()));
    }
    let Some(cut) = truncate_cut_offset(&joined) else {
        return joined;
    };
    let base = format!("{}\n\n... (output truncated)", &joined[..cut]);
    let mut truncated_syms: Vec<&str> = Vec::new();
    for (sym, end) in ends {
        if end > cut && !truncated_syms.contains(&sym) {
            truncated_syms.push(sym);
        }
    }
    if truncated_syms.is_empty() {
        base
    } else {
        format!(
            "{base} — remaining symbols not shown in full: {}",
            truncated_syms.join(", ")
        )
    }
}

/// Format trail entries grouped by `file_path` in deterministic first-seen order.
pub(crate) fn format_trail_entries(edges: &[NodeEdge]) -> String {
    let mut groups: Vec<(&str, Vec<String>)> = Vec::new();
    for edge in edges.iter().take(TRAIL_CAP) {
        let item = format!("{}:{}", edge.node.name, edge.node.start_line);
        if let Some((_, list)) = groups
            .iter_mut()
            .find(|(file, _)| *file == edge.node.file_path.as_str())
        {
            list.push(item);
        } else {
            groups.push((edge.node.file_path.as_str(), vec![item]));
        }
    }
    let grouped: Vec<String> = groups
        .into_iter()
        .map(|(file, items)| format!("{file}: {}", items.join(", ")))
        .collect();
    let more = if edges.len() > TRAIL_CAP {
        format!(", +{} more", edges.len() - TRAIL_CAP)
    } else {
        String::new()
    };
    format!("{}{}", grouped.join("; "), more)
}

pub(crate) fn top_symbol_names(nodes: &[Node], cap: usize) -> Vec<String> {
    fn push_unique(names: &mut Vec<String>, cap: usize, name: &str) {
        if names.len() < cap && !names.iter().any(|existing| existing == name) {
            names.push(name.to_string());
        }
    }
    let mut names = Vec::new();
    // Prefer primary callable/type definitions over imports, exports, constants,
    // and constructors so large-file hints suggest actionable symbols.
    for n in nodes {
        if matches!(
            n.kind,
            NodeKind::Class
                | NodeKind::Struct
                | NodeKind::Interface
                | NodeKind::Trait
                | NodeKind::Protocol
                | NodeKind::Enum
                | NodeKind::Function
                | NodeKind::Method
                | NodeKind::Component
                | NodeKind::Route
        ) && n.name != "constructor"
        {
            push_unique(&mut names, cap, &n.name);
        }
    }
    if names.len() < cap {
        for n in nodes {
            if !matches!(
                n.kind,
                NodeKind::Import | NodeKind::Export | NodeKind::File | NodeKind::Parameter
            ) {
                push_unique(&mut names, cap, &n.name);
            }
        }
    }
    if names.is_empty() {
        for n in nodes {
            push_unique(&mut names, cap, &n.name);
        }
    }
    names
}

pub(crate) fn file_symbol_map_section(nodes: &[Node], limit: usize) -> Vec<String> {
    let mut defs: Vec<&Node> = Vec::with_capacity(nodes.len());
    let mut imports: Vec<&Node> = Vec::new();
    for n in nodes {
        if n.kind == NodeKind::Import {
            imports.push(n);
        } else {
            defs.push(n);
        }
    }
    if defs.is_empty() || imports.is_empty() {
        let all: Vec<&Node> = nodes.iter().collect();
        return symbol_map("### Symbols", &all, limit);
    }
    let mut lines = symbol_map("### Symbols", &defs, limit);
    let min_line = imports.iter().map(|n| n.start_line).min().unwrap_or(1);
    let max_line = imports
        .iter()
        .map(|n| n.end_line.max(n.start_line))
        .max()
        .unwrap_or(min_line);
    let range_hint = if max_line > min_line {
        let span = max_line.saturating_sub(min_line).saturating_add(1);
        format!(
            "lines {min_line}–{max_line} — pass `offset: {min_line}, limit: {span}` to read them"
        )
    } else {
        format!("line {min_line} — pass `offset: {min_line}, limit: 1` to read it")
    };
    lines.push(format!(
        "_{} import{} omitted ({range_hint})_",
        imports.len(),
        plural(imports.len())
    ));
    lines
}

fn format_quoted_list(names: &[String]) -> String {
    names
        .iter()
        .map(|s| format!("\"{s}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn format_large_file_guidance(
    file_path: &str,
    hint_symbols: &[String],
    large_file_limit: usize,
) -> String {
    let example = if hint_symbols.is_empty() {
        "...".to_string()
    } else {
        format_quoted_list(hint_symbols)
    };
    format!(
        "> Pass `symbols: [{example}]` with `file: \"{file_path}\"` to read specific symbols, or pass `offset`/`limit` (e.g. `offset: 1, limit: {large_file_limit}`) for a line slice."
    )
}

/// `formatNodeDetails` (`tools.ts:3402-3430`).
pub(crate) fn format_node_details(
    node: &Node,
    code: Option<&str>,
    outline: Option<&str>,
    hint_members: &[String],
) -> String {
    let location = if node.start_line != 0 {
        format!(":{}", node.start_line)
    } else {
        String::new()
    };
    let mut lines = vec![
        format!("## {} ({})", node.name, node.kind.as_str()),
        String::new(),
        format!("**Location:** {}{}", node.file_path, location),
    ];
    if let Some(sig) = &node.signature {
        lines.push(format!("**Signature:** `{sig}`"));
    }
    if let Some(doc) = &node.docstring
        && doc.len() < 200
    {
        lines.push(String::new());
        lines.push(doc.clone());
    }
    if let Some(outline) = outline {
        lines.push(String::new());
        lines.push(outline.to_string());
        lines.push(String::new());
        let example = if hint_members.is_empty() {
            "...".to_string()
        } else {
            format_quoted_list(hint_members)
        };
        lines.push(format!(
            "> Structural outline only. Call rem_graph_node with `symbols: [{example}]` and `file: \"{}\"` for member bodies.",
            node.file_path
        ));
    } else if let Some(code) = code {
        let numbered = if node.start_line != 0 {
            number_source_lines_at(
                &code.split('\n').collect::<Vec<_>>(),
                node.start_line as usize,
            )
        } else {
            code.to_string()
        };
        lines.push(String::new());
        lines.push(format!("```{}", node.language.as_str()));
        lines.push(numbered);
        lines.push("```".to_string());
    }
    lines.join("\n")
}

/// `symbolMap` (`tools.ts:2716-2724`), carrying inclusive line ranges (`:start-end`).
pub(crate) fn symbol_map(heading: &str, nodes: &[&Node], limit: usize) -> Vec<String> {
    let mut lines = vec![heading.to_string()];
    for n in nodes.iter().take(limit) {
        let sig = n
            .signature
            .as_deref()
            .map(|s| format!(" {}", normalize_ws(s)))
            .unwrap_or_default();
        let loc = if n.end_line > n.start_line {
            format!(":{}-{}", n.start_line, n.end_line)
        } else {
            format!(":{}", n.start_line)
        };
        lines.push(format!(
            "- `{}` ({}){} — {}",
            n.name,
            n.kind.as_str(),
            sig,
            loc
        ));
    }
    if nodes.len() > limit {
        lines.push(format!("- … +{} more", nodes.len() - limit));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_batch_output_lists_every_symbol_extending_past_actual_cut() {
        // Case 1: first symbol fits completely, second and third extend past 50 KB.
        let small = "a".repeat(1_000);
        let big = "b".repeat(49_500);
        let tail = "c".repeat(500);
        let out = truncate_batch_output(&[("first", small), ("second", big), ("third", tail)]);
        assert!(
            out.contains("... (output truncated)"),
            "got tail: {}",
            &out[out.len().saturating_sub(200)..]
        );
        assert!(
            out.ends_with("— remaining symbols not shown in full: second, third"),
            "must list only symbols past cut: {}",
            &out[out.len().saturating_sub(200)..]
        );
        assert!(
            !out.contains("not shown in full: first"),
            "first symbol was intact and must not be listed"
        );

        // Case 2: boundary where section 1 ends at exactly MAX_OUTPUT_LENGTH (50_000),
        // with its last newline at 49_500, so `truncate_cut_offset` snaps back to 49_500.
        // Section 1 IS partially cut (49_500 < end == 50_000) and must be listed too.
        let mut s1 = "x".repeat(49_500);
        s1.push('\n');
        s1.push_str(&"y".repeat(MAX_OUTPUT_LENGTH - 49_501));
        assert_eq!(s1.len(), MAX_OUTPUT_LENGTH);
        let s2 = "second body".to_string();
        let boundary = truncate_batch_output(&[("edgeSym", s1), ("nextSym", s2)]);
        assert!(
            boundary.ends_with("— remaining symbols not shown in full: edgeSym, nextSym"),
            "symbol cut by newline snapback must be listed: {}",
            &boundary[boundary.len().saturating_sub(200)..]
        );
    }
}
