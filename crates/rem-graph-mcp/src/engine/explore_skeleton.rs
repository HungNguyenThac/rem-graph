//! `rem_graph_explore` in `"skeleton"` mode: structure without source.

use super::*;

const STALE_FILE_MARK: &str =
    " · ⚠ changed or unavailable since last index sync; line numbers omitted";

pub(super) struct SkeletonSections<'a> {
    pub(super) header_lines: &'a [String],
    pub(super) blast: Option<&'a str>,
    pub(super) relationships: Option<&'a str>,
    pub(super) boundaries: Option<&'a str>,
}

impl RemGraphEngine {
    /// Render `rem_graph_explore` in `"skeleton"` mode: header, optional flow
    /// block, blast radius, relationships (always on), dynamic boundaries, and
    /// `### Relevant Files & Symbols` with 120-char signatures and `:start-end`
    /// line ranges — capped at `max_chars`, without code fences or source
    /// citations, ending with a `rem_graph_node(symbols: [...])` follow-up hint.
    pub(super) fn render_explore_skeleton(
        &self,
        sections: SkeletonSections<'_>,
        subgraph: &ExploreSubgraph,
        file_order: &[&String],
        max_chars: usize,
    ) -> String {
        const SKELETON_SIG_MAX_CHARS: usize = 120;
        const SKELETON_SYMBOLS_PER_FILE: usize = 12;

        let hint_symbols = skeleton_hint_symbols(subgraph, file_order, 4);
        let hint_list = if hint_symbols.is_empty() {
            "...".to_string()
        } else {
            hint_symbols
                .iter()
                .map(|s| format!("\"{s}\""))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let hint = format!(
            "> Skeleton view (source omitted). Call `rem_graph_node(symbols: [{hint_list}])` for symbol bodies, or `rem_graph_explore(..., mode: \"full\")` (CLI `--full`) for full source."
        );
        let hint_reserve = hint.len() + 2; // "\n\n" + hint
        let body_ceiling = max_chars.saturating_sub(hint_reserve);
        let min_symbols_room = (max_chars / 3).max(600).min(body_ceiling);
        let preamble_ceiling = body_ceiling.saturating_sub(min_symbols_room);

        let mut out = sections.header_lines.join("\n");
        while out.ends_with('\n') {
            out.pop();
        }
        if out.len() > preamble_ceiling {
            out = trim_to_line_or_char_boundary(&out, preamble_ceiling);
        }

        // Preserve full-mode section order (blast radius -> relationships ->
        // dynamic boundaries) while ensuring blast radius never starves
        // Relationships when tight.
        if let Some(blast_text) = sections.blast {
            let blast_ceiling = if sections.relationships.is_some() {
                let remaining = preamble_ceiling.saturating_sub(out.len());
                out.len() + remaining / 2
            } else {
                preamble_ceiling
            };
            append_trimmed_skeleton_section(&mut out, blast_text, blast_ceiling);
        }
        if let Some(rel_text) = sections.relationships {
            append_trimmed_skeleton_section(&mut out, rel_text, preamble_ceiling);
        }
        if let Some(bound_text) = sections.boundaries {
            append_trimmed_skeleton_section(&mut out, bound_text, preamble_ceiling);
        }

        let heading = "\n\n### Relevant Files & Symbols";
        if out.len() + heading.len() <= body_ceiling {
            out.push_str(heading);
            let mut files_omitted = 0usize;
            for (idx, file_path) in file_order.iter().enumerate() {
                let remaining_after = file_order.len().saturating_sub(idx + 1);
                let tail_reserve = if remaining_after > 0 {
                    omitted_files_note(remaining_after).len() + 2
                } else {
                    0
                };
                let avail_end = body_ceiling.saturating_sub(tail_reserve);

                // Indexed line numbers and signatures of a file that moved on
                // would send the caller to the wrong lines: names only then.
                let source = self.project_source(file_path);
                let stale = source.content.is_none() || source.is_possibly_drifted();
                let (symbol_lines, extra_syms) = format_skeleton_file_symbols(
                    subgraph,
                    file_path,
                    SKELETON_SYMBOLS_PER_FILE,
                    SKELETON_SIG_MAX_CHARS,
                    stale,
                );
                let mark = if stale { STALE_FILE_MARK } else { "" };
                let file_header = format!("\n\n#### {file_path}{mark}");
                let mut full_block = file_header.clone();
                for line in &symbol_lines {
                    full_block.push('\n');
                    full_block.push_str(line);
                }
                if extra_syms > 0 {
                    full_block.push_str(&format!("\n- … +{extra_syms} more"));
                }

                if out.len() + full_block.len() <= avail_end {
                    out.push_str(&full_block);
                    self.answer_files.borrow_mut().insert((*file_path).clone());
                    continue;
                }

                // Partial file fit: include heading + leading symbol lines if
                // at least one symbol line (or heading alone when empty) fits.
                if out.len() + file_header.len() <= avail_end {
                    if symbol_lines.is_empty() {
                        out.push_str(&file_header);
                        self.answer_files.borrow_mut().insert((*file_path).clone());
                        continue;
                    }
                    let mut partial = file_header;
                    let mut included_syms = 0usize;
                    let total_syms = symbol_lines.len() + extra_syms;
                    for line in &symbol_lines {
                        let remaining_syms = total_syms.saturating_sub(included_syms + 1);
                        let more_len = if remaining_syms > 0 {
                            format!("\n- … +{remaining_syms} more").len()
                        } else {
                            0
                        };
                        if out.len() + partial.len() + 1 + line.len() + more_len <= avail_end {
                            partial.push('\n');
                            partial.push_str(line);
                            included_syms += 1;
                        } else {
                            break;
                        }
                    }
                    if included_syms > 0 {
                        let omitted_syms = total_syms.saturating_sub(included_syms);
                        if omitted_syms > 0 {
                            partial.push_str(&format!("\n- … +{omitted_syms} more"));
                        }
                        out.push_str(&partial);
                        self.answer_files.borrow_mut().insert((*file_path).clone());
                        files_omitted = remaining_after;
                        break;
                    }
                }

                files_omitted = file_order.len() - idx;
                break;
            }
            if files_omitted > 0 {
                let note = format!("\n\n{}", omitted_files_note(files_omitted));
                if out.len() + note.len() <= body_ceiling {
                    out.push_str(&note);
                }
            }
        }

        while out.ends_with('\n') {
            out.pop();
        }
        if out.len() + 2 + hint.len() <= max_chars {
            out.push_str("\n\n");
            out.push_str(&hint);
        } else if hint.len() <= max_chars {
            let prefix_limit = max_chars.saturating_sub(hint.len() + 2);
            out = trim_to_line_or_char_boundary(&out, prefix_limit);
            out.push_str("\n\n");
            out.push_str(&hint);
        }
        if out.len() > max_chars {
            out.truncate(out.floor_char_boundary(max_chars));
        }
        out
    }
}

fn trim_to_line_or_char_boundary(text: &str, limit: usize) -> String {
    if text.len() <= limit {
        return text.to_string();
    }
    let prefix = &text[..text.floor_char_boundary(limit)];
    if let Some(nl) = prefix.rfind('\n')
        && nl > 0
    {
        return prefix[..nl].trim_end().to_string();
    }
    prefix.trim_end().to_string()
}

fn append_trimmed_skeleton_section(out: &mut String, section: &str, ceiling: usize) {
    let trimmed = section.trim();
    if trimmed.is_empty() {
        return;
    }
    let sep = if out.is_empty() { "" } else { "\n\n" };
    if out.len() + sep.len() + trimmed.len() <= ceiling {
        out.push_str(sep);
        out.push_str(trimmed);
        return;
    }
    let avail = ceiling.saturating_sub(out.len() + sep.len());
    const TRIM_TAIL: &str = "\n- … (trimmed)";
    if avail <= TRIM_TAIL.len() + 32 {
        return;
    }
    let budget = avail - TRIM_TAIL.len();
    let mut kept = String::new();
    let mut kept_lines = 0usize;
    for line in trimmed.lines() {
        let extra = if kept.is_empty() { 0 } else { 1 } + line.len();
        if kept.len() + extra > budget {
            break;
        }
        if !kept.is_empty() {
            kept.push('\n');
        }
        kept.push_str(line);
        kept_lines += 1;
    }
    if kept_lines >= 2 {
        out.push_str(sep);
        out.push_str(kept.trim_end());
        out.push_str(TRIM_TAIL);
    }
}

fn omitted_files_note(count: usize) -> String {
    format!(
        "_… and {count} more relevant file{} omitted_",
        plural(count)
    )
}

fn format_skeleton_file_symbols(
    subgraph: &ExploreSubgraph,
    file_path: &str,
    per_file_cap: usize,
    sig_max_chars: usize,
    stale: bool,
) -> (Vec<String>, usize) {
    let mut nodes: Vec<&Node> = subgraph
        .nodes
        .iter()
        .filter(|n| {
            n.file_path == file_path
                && !matches!(n.kind, NodeKind::File | NodeKind::Import | NodeKind::Export)
        })
        .collect();
    if nodes.is_empty() {
        return (Vec::new(), 0);
    }
    let total = nodes.len();
    if total > per_file_cap {
        nodes.sort_by(|a, b| {
            let rank = |n: &Node| -> u8 {
                if subgraph.is_exact(&n.id) {
                    0
                } else if subgraph.roots.iter().any(|r| r == &n.id) {
                    1
                } else {
                    2
                }
            };
            rank(a)
                .cmp(&rank(b))
                .then_with(|| a.start_line.cmp(&b.start_line))
                .then_with(|| a.name.cmp(&b.name))
        });
        nodes.truncate(per_file_cap);
    }
    nodes.sort_by(|a, b| {
        a.start_line
            .cmp(&b.start_line)
            .then_with(|| a.name.cmp(&b.name))
    });
    let lines = nodes
        .into_iter()
        .map(|n| {
            if stale {
                return format!("- `{}` ({})", n.name, n.kind.as_str());
            }
            let sig = n
                .signature
                .as_deref()
                .map(crate::node::normalize_ws)
                .filter(|s| !s.is_empty())
                .map(|s| {
                    let safe = s.replace("```", "` ` `");
                    format!(
                        " {}",
                        crate::node::truncate_chars_ellipsis(&safe, sig_max_chars)
                    )
                })
                .unwrap_or_default();
            let loc = if n.end_line > n.start_line {
                format!(":{}-{}", n.start_line, n.end_line)
            } else {
                format!(":{}", n.start_line)
            };
            format!("- `{}` ({}){} — {}", n.name, n.kind.as_str(), sig, loc)
        })
        .collect();
    let omitted = total.saturating_sub(per_file_cap);
    (lines, omitted)
}

fn skeleton_hint_symbols(
    subgraph: &ExploreSubgraph,
    file_order: &[&String],
    cap: usize,
) -> Vec<String> {
    fn push_node(names: &mut Vec<String>, cap: usize, n: &Node) {
        if names.len() >= cap
            || matches!(n.kind, NodeKind::File | NodeKind::Import | NodeKind::Export)
            || n.name == "constructor"
        {
            return;
        }
        if !names.iter().any(|existing| existing == &n.name) {
            names.push(n.name.clone());
        }
    }

    let mut names = Vec::new();
    for id in subgraph.exact_ids.iter().chain(&subgraph.roots) {
        if let Some(n) = subgraph.node(id) {
            push_node(&mut names, cap, n);
        }
    }
    if names.len() < cap {
        for file_path in file_order {
            let mut in_file: Vec<&Node> = subgraph
                .nodes
                .iter()
                .filter(|n| n.file_path == **file_path)
                .collect();
            in_file.sort_by_key(|n| n.start_line);
            for n in in_file {
                push_node(&mut names, cap, n);
            }
        }
    }
    names
}
