//! Disk-backed Markdown file view and heading outline rendering for `rem_graph_node`.
//!
//! Markdown files are validated through [`rem_graph_extract::document_admission`],
//! read via [`rem_graph_core::source_file::read_source_file`] under the project's
//! `[indexing] max_file_size` bound, and parsed on demand with
//! [`rem_graph_extract::markdown::outline`] without modifying the SQLite index
//! or graph freshness citations.

use std::path::Path;

use rem_graph_core::config::{Config, NodeConfig, NodeOutputBudget};
use rem_graph_core::source_file::{SourceText, read_source_file};
use rem_graph_extract::markdown::{HeadingIndex, MdSection, outline};
use rem_graph_extract::{AdmissionError, ExtensionOverrides, ExtractOptions, document_admission};
use serde_json::Value;

use crate::engine::{FILE_MODE_MAX_LINES, FileLineSelector};
use crate::node::{
    HINT_SYMBOL_CAP, MAX_OUTPUT_LENGTH, OutlineTrigger, cut_fenced_with_suffix, cut_to_byte_budget,
    format_clamped_slice_note, logical_line_count, number_source_lines_at, parse_optional_bool,
    plural, serve_slice_bounded, truncate_batch_output_bounded, truncate_chars_ellipsis,
};
use crate::protocol::ToolResult;

/// Maximum characters rendered per heading title in an outline (AD-7).
pub(crate) const MAX_HEADING_TEXT_CHARS: usize = 120;

/// Maximum characters kept in a hint heading example before trimming to a clean prefix.
const HINT_HEADING_MAX_CHARS: usize = 60;

/// Next step for a document that exists but is refused here: the instructions
/// send Markdown to this tool, so a refusal has to say where else to go.
const READ_FALLBACK: &str = "Use `Read` for this file.";

/// Most candidates listed for one ambiguous heading query.
const MAX_HEADING_CANDIDATES: usize = 20;

/// Render file-view mode (`rem_graph_node` with `file` and no `symbol`/`symbols`)
/// for an unindexed Markdown document.
pub(crate) fn handle_markdown_file_view(
    project_root: &Path,
    config: &Config,
    settings: &NodeConfig,
    budget: NodeOutputBudget,
    raw_path: &str,
    selector: Option<FileLineSelector>,
    args: &Value,
) -> ToolResult {
    if let Err(msg) = parse_optional_bool(args, "includeCode") {
        return ToolResult::error(msg);
    }
    match load_markdown(project_root, config, raw_path) {
        Ok((rel_path, content)) => render_markdown_file_view_with_budget(
            &rel_path, &content, settings, budget, selector, args,
        ),
        Err(refused) => refused,
    }
}

/// Section mode (`rem_graph_node` with `file` plus `symbol`/`symbols`): each
/// query names a heading, answered in request order.
pub(crate) fn handle_markdown_sections(
    project_root: &Path,
    config: &Config,
    large_file_limit: usize,
    budget: NodeOutputBudget,
    raw_path: &str,
    queries: &[&str],
    include_code: bool,
) -> ToolResult {
    match load_markdown(project_root, config, raw_path) {
        Ok((rel_path, content)) => render_markdown_sections_with_budget(
            &rel_path,
            &content,
            large_file_limit,
            budget,
            queries,
            include_code,
        ),
        Err(refused) => refused,
    }
}

/// Admit and read one Markdown document, returning its project-relative path.
fn load_markdown(
    project_root: &Path,
    config: &Config,
    raw_path: &str,
) -> Result<(String, String), ToolResult> {
    let options = ExtractOptions::for_project(config, ExtensionOverrides::empty());
    let rel_path = document_admission(project_root, &options, raw_path)
        .map_err(|err| admission_error_result(raw_path, err))?;

    let abs = project_root.join(&rel_path);
    match read_source_file(&abs, &rel_path, config.indexing.max_file_size) {
        Ok((_, SourceText::Text(text))) => Ok((rel_path, text)),
        Ok((_, SourceText::Oversize(size))) => Err(ToolResult::error(format!(
            "Markdown file \"{rel_path}\" is {size} bytes, exceeding [indexing] max_file_size ({} bytes). {READ_FALLBACK}",
            config.indexing.max_file_size
        ))),
        Ok((_, SourceText::MpegTransportStream)) => Err(ToolResult::error(format!(
            "Cannot read Markdown file \"{rel_path}\": file is not readable text"
        ))),
        Err(err) => Err(ToolResult::error(format!(
            "Cannot read Markdown file \"{rel_path}\": {err}"
        ))),
    }
}

fn render_markdown_sections_with_budget(
    rel_path: &str,
    content: &str,
    large_file_limit: usize,
    budget: NodeOutputBudget,
    queries: &[&str],
    include_code: bool,
) -> ToolResult {
    let body = content.strip_prefix('\u{FEFF}').unwrap_or(content);
    let sections = outline(body);
    let index = HeadingIndex::new(&sections);
    let lines: Vec<&str> = body.lines().collect();

    // Echoed instead of the raw query, so no message grows with its length.
    let labels: Vec<String> = queries
        .iter()
        .map(|query| truncate_chars_ellipsis(query, MAX_HEADING_TEXT_CHARS))
        .collect();
    // Sections already answered, each with whether its whole body was printed.
    let mut emitted: Vec<(usize, bool)> = Vec::with_capacity(queries.len());
    let mut missed = 0;
    let mut parts: Vec<(&str, String)> = Vec::with_capacity(queries.len());
    for (&query, shown) in queries.iter().zip(&labels) {
        let text = match index.find(query)[..] {
            [] => {
                missed += 1;
                format!("> Heading \"{shown}\" not found in \"{rel_path}\"")
            }
            [hit] => {
                // Two spellings of one section, or a subsection of one already
                // printed whole: do not pay for those lines twice.
                let wanted = &sections[hit];
                let covering = emitted.iter().find(|&&(earlier, whole)| {
                    let outer = &sections[earlier];
                    earlier == hit
                        || (whole
                            && outer.heading_line <= wanted.heading_line
                            && wanted.end_line <= outer.end_line)
                });
                match covering {
                    Some(&(earlier, _)) if earlier == hit => format!(
                        "> \"{shown}\" names the section already shown at L{}",
                        wanted.heading_line
                    ),
                    Some(&(earlier, _)) => format!(
                        "> \"{shown}\" (L{}–L{}) is part of the section already shown at L{}",
                        wanted.heading_line, wanted.end_line, sections[earlier].heading_line
                    ),
                    None => {
                        let (text, whole) = render_section(
                            rel_path,
                            &sections,
                            hit,
                            &lines,
                            large_file_limit,
                            include_code,
                        );
                        emitted.push((hit, whole));
                        text
                    }
                }
            }
            ref hits => render_candidates(rel_path, shown, &sections, hits),
        };
        parts.push((shown, text));
    }

    if missed == queries.len() {
        let mut out: Vec<String> = parts.into_iter().map(|(_, text)| text).collect();
        out.push("> Pass only `file` with `symbolsOnly: true` to list the headings.".to_string());
        return ToolResult::not_found_text(cut_to_byte_budget(
            &out.join("\n"),
            budget.max_bytes,
            "\n\n... (output truncated)",
        ));
    }
    ToolResult::text(truncate_batch_output_bounded(&parts, budget.max_bytes))
}

/// One section: its numbered lines, or, past `large_file_limit` (`0` disables),
/// the outline of its subsections or its first lines. The flag says whether the
/// whole body was printed.
fn render_section(
    rel_path: &str,
    sections: &[MdSection],
    hit: usize,
    lines: &[&str],
    large_file_limit: usize,
    include_code: bool,
) -> (String, bool) {
    let MdSection {
        ref text,
        heading_line: start,
        end_line: end,
        ..
    } = sections[hit];
    let title = truncate_chars_ellipsis(text, MAX_HEADING_TEXT_CHARS);
    let header = format!("### {rel_path} § {title} (L{start}–L{end})");
    if !include_code {
        return (header, false);
    }

    let span = end - start + 1;
    let collapses = large_file_limit > 0 && span > large_file_limit;
    if collapses {
        // Headings are in line order, so the subsections are one contiguous run.
        let rest = &sections[hit + 1..];
        let children = &rest[..rest.partition_point(|s| s.heading_line <= end)];
        if !children.is_empty() {
            let outline = render_outline_lines(children, FILE_MODE_MAX_LINES).join("\n");
            return (
                format!(
                    "{header}\n\n{outline}\n\n> Section is {span} lines. Pass a subheading in `symbols`, or `{rel_path}:start-end` for a line range."
                ),
                false,
            );
        }
    }

    let cap = if collapses {
        large_file_limit.min(FILE_MODE_MAX_LINES)
    } else {
        FILE_MODE_MAX_LINES
    };
    let shown_end = end.min(start - 1 + cap);
    let numbered = number_source_lines_at(&lines[start - 1..shown_end], start);
    if shown_end == end {
        return (format!("{header}\n\n{numbered}"), true);
    }
    let next = shown_end + 1;
    (
        format!(
            "{header}\n\n{numbered}\n\n(lines {start}–{shown_end} of the section — continue with `{rel_path}:{next}-{end}`, or pass `file` without `symbols` and `offset: {next}`)"
        ),
        false,
    )
}

fn render_candidates(
    rel_path: &str,
    shown: &str,
    sections: &[MdSection],
    hits: &[usize],
) -> String {
    let mut out = vec![format!(
        "> \"{shown}\" matches {} headings in \"{rel_path}\":",
        hits.len()
    )];
    out.extend(hits.iter().take(MAX_HEADING_CANDIDATES).map(|&hit| {
        format_outline_entry(&sections[hit])
            .trim_start()
            .to_string()
    }));
    let omitted = hits.len().saturating_sub(MAX_HEADING_CANDIDATES);
    if omitted > 0 {
        out.push(format!("+{omitted} more"));
    }
    out.push(format!("> Read one with `{rel_path}:start-end`."));
    out.join("\n")
}

fn admission_error_result(raw_path: &str, err: AdmissionError) -> ToolResult {
    match err {
        AdmissionError::NotFound => ToolResult::not_found_text(format!(
            "Markdown file \"{raw_path}\" not found. Pass a project-relative path (basename lookup is not used for Markdown files)."
        )),
        err @ (AdmissionError::Symlink { .. } | AdmissionError::Pruned { .. }) => {
            ToolResult::error(format!(
                "Cannot read Markdown file \"{raw_path}\": {err}. {READ_FALLBACK}"
            ))
        }
        other => ToolResult::error(format!("Cannot read Markdown file \"{raw_path}\": {other}")),
    }
}

fn render_markdown_file_view_with_budget(
    rel_path: &str,
    content: &str,
    settings: &NodeConfig,
    budget: NodeOutputBudget,
    selector: Option<FileLineSelector>,
    args: &Value,
) -> ToolResult {
    let include_code = match parse_optional_bool(args, "includeCode") {
        Ok(value) => value,
        Err(msg) => return ToolResult::error(msg),
    };
    let large_file_limit = settings.large_file_lines;
    let explicit_offset = args.get("offset").and_then(Value::as_i64);
    let explicit_limit = args.get("limit").and_then(Value::as_i64);
    let explicit_symbols_only = args
        .get("symbolsOnly")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let has_positive_offset = explicit_offset.is_some_and(|value| value >= 1) || selector.is_some();
    let offset = explicit_offset
        .map(|value| value.max(1) as usize)
        .or_else(|| selector.map(|s| s.start))
        .unwrap_or(1);
    let limit = explicit_limit.or_else(|| {
        selector.and_then(|s| {
            s.end
                .and_then(|end| i64::try_from(end.saturating_sub(s.start).saturating_add(1)).ok())
        })
    });
    let has_positive_limit = limit.is_some_and(|value| value >= 1);
    let include_code_outline =
        include_code == Some(false) && !has_positive_offset && !has_positive_limit;
    let symbols_only = explicit_symbols_only || include_code_outline;
    let outline_trigger = match (explicit_symbols_only, include_code == Some(false)) {
        (true, true) => OutlineTrigger::SymbolsOnlyAndIncludeCodeFalse,
        (true, false) => OutlineTrigger::SymbolsOnly,
        (false, true) if include_code_outline => OutlineTrigger::IncludeCodeFalse,
        _ => OutlineTrigger::LargeFileAuto,
    };

    let body = content.strip_prefix('\u{FEFF}').unwrap_or(content);
    let logical_lines = logical_line_count(body);
    let sections = outline(body);
    let header = format_markdown_header(rel_path, logical_lines, sections.len());
    let exceeds_large = large_file_limit > 0 && logical_lines > large_file_limit;

    if symbols_only {
        let rendered = render_outline_response(
            &header,
            rel_path,
            &sections,
            exceeds_large,
            settings.bounded_slice(large_file_limit),
            outline_trigger,
            FILE_MODE_MAX_LINES,
        );
        let text = if rendered.len() > budget.max_bytes {
            cut_fenced_with_suffix(&rendered, budget.max_bytes, "\n\n... (output truncated)")
        } else {
            rendered
        };
        return ToolResult::text(text);
    }

    if !has_positive_offset && !has_positive_limit && exceeds_large && !sections.is_empty() {
        let rendered = render_outline_response(
            &header,
            rel_path,
            &sections,
            true,
            settings.bounded_slice(large_file_limit),
            OutlineTrigger::LargeFileAuto,
            FILE_MODE_MAX_LINES,
        );
        let text = if rendered.len() > budget.max_bytes {
            cut_fenced_with_suffix(&rendered, budget.max_bytes, "\n\n... (output truncated)")
        } else {
            rendered
        };
        return ToolResult::text(text);
    }

    let file_lines: Vec<&str> = body.lines().collect();
    let total = file_lines.len();
    if total == 0 {
        if offset > 1 {
            return ToolResult::text(format!(
                "**{rel_path}** has 0 lines — offset {offset} is past the end."
            ));
        }
        return ToolResult::text(header);
    }

    if offset > total {
        return ToolResult::text(format!(
            "**{rel_path}** has {total} line{} — offset {offset} is past the end.",
            plural(total)
        ));
    }

    let file_view_cap = budget.max_bytes;
    let raw_slice_limit = budget.slice_max_bytes;
    let slice_limit = if file_view_cap < MAX_OUTPUT_LENGTH {
        // Reserve header + clamped-slice note (with up to 3 quoted headings) so
        // `serve_slice_bounded` keeps its `offset` pagination footer intact.
        let overhead = header.len() + 2 + 380;
        raw_slice_limit.min(file_view_cap.saturating_sub(overhead).max(400))
    } else {
        raw_slice_limit
    };
    let slice = serve_slice_bounded(
        &file_lines,
        offset,
        limit,
        logical_lines,
        settings,
        true,
        slice_limit,
    );
    let end_idx = slice.end;
    let complete = offset == 1 && end_idx == total;

    let mut out = vec![header, String::new(), slice.numbered];
    if let Some(withheld) = &slice.withheld {
        // Sections are in line order: hint the one cut in two and those that
        // begin in the withheld part, if reading one stays within the ceiling.
        let from = sections.partition_point(|s| s.heading_line <= end_idx);
        let to = sections.partition_point(|s| s.heading_line <= withheld.asked_end);
        let cut = usize::from(from > 0 && sections[from - 1].end_line > end_idx);
        let readable = sections[from - cut..to].iter().filter(|s| {
            let span = s.end_line.saturating_sub(s.heading_line) + 1;
            settings.bounded_slice(span) == span
        });
        out.push(String::new());
        out.push(format_clamped_slice_note(
            rel_path,
            offset,
            end_idx,
            total,
            withheld,
            &pick_hint_headings(readable, HINT_SYMBOL_CAP),
        ));
    } else if !complete {
        out.push(String::new());
        if sections.is_empty() {
            out.push(format!(
                "(lines {offset}–{end_idx} of {total} — pass `offset`/`limit` or `{rel_path}:start-end` for another range)"
            ));
        } else {
            out.push(format!(
                "(lines {offset}–{end_idx} of {total} — pass `offset`/`limit` or `{rel_path}:start-end` for another range, or `rem_graph_node` with `symbols` for specific sections)"
            ));
        }
    }
    let joined = out.join("\n");
    let final_text = if joined.len() > file_view_cap {
        cut_fenced_with_suffix(&joined, file_view_cap, "\n\n... (output truncated)")
    } else {
        joined
    };
    ToolResult::text(final_text)
}

#[cfg(test)]
fn render_markdown_sections(
    rel_path: &str,
    content: &str,
    large_file_limit: usize,
    queries: &[&str],
    include_code: bool,
) -> ToolResult {
    render_markdown_sections_with_budget(
        rel_path,
        content,
        large_file_limit,
        NodeConfig::default().resolve_output_budget(None),
        queries,
        include_code,
    )
}

#[cfg(test)]
fn render_markdown_file_view(
    rel_path: &str,
    content: &str,
    settings: &NodeConfig,
    selector: Option<FileLineSelector>,
    args: &Value,
) -> ToolResult {
    render_markdown_file_view_with_budget(
        rel_path,
        content,
        settings,
        settings.resolve_output_budget(None),
        selector,
        args,
    )
}

fn format_markdown_header(rel_path: &str, logical_lines: usize, heading_count: usize) -> String {
    format!(
        "**{rel_path}** — Markdown, {logical_lines} line{}, {heading_count} heading{} (read from disk; not indexed)",
        plural(logical_lines),
        plural(heading_count)
    )
}

fn render_outline_response(
    header: &str,
    rel_path: &str,
    sections: &[MdSection],
    exceeds_large: bool,
    large_file_limit: usize,
    trigger: OutlineTrigger,
    max_outline_lines: usize,
) -> String {
    let mut out = vec![header.to_string(), String::new()];
    if sections.is_empty() {
        out.push("_No headings in this file._".to_string());
    } else {
        out.extend(render_outline_lines(sections, max_outline_lines));
    }
    out.push(String::new());
    out.push(format_markdown_outline_guidance(
        rel_path,
        sections,
        exceeds_large,
        large_file_limit,
        trigger,
    ));
    out.join("\n")
}

/// Format heading outline lines. When `sections.len()` exceeds `max_lines`,
/// keep only the two highest levels present (AD-7): 1–2 for a whole file, deeper
/// ones for the subsections of one section.
pub(crate) fn render_outline_lines(sections: &[MdSection], max_lines: usize) -> Vec<String> {
    if sections.len() <= max_lines {
        return sections.iter().map(format_outline_entry).collect();
    }

    let deepest_kept = sections.iter().map(|s| s.level).min().unwrap_or(1) + 1;
    let top_level: Vec<&MdSection> = sections
        .iter()
        .filter(|s| s.level <= deepest_kept)
        .collect();
    let deeper_count = sections.len() - top_level.len();
    let omitted_top = top_level.len().saturating_sub(max_lines);

    let mut lines: Vec<String> = top_level
        .iter()
        .take(max_lines)
        .map(|section| format_outline_entry(section))
        .collect();
    if deeper_count > 0 {
        lines.push(format!(
            "+{deeper_count} deeper heading{} — read a section to expand",
            plural(deeper_count)
        ));
    }
    if omitted_top > 0 {
        lines.push(format!(
            "+{omitted_top} more top-level heading{} omitted",
            plural(omitted_top)
        ));
    }
    lines
}

fn format_outline_entry(section: &MdSection) -> String {
    let level = usize::from(section.level.clamp(1, 6));
    let indent = "  ".repeat(level - 1);
    let hashes = "#".repeat(level);
    let span = section
        .end_line
        .saturating_sub(section.heading_line)
        .saturating_add(1);
    let text = truncate_chars_ellipsis(&section.text, MAX_HEADING_TEXT_CHARS);
    if text.is_empty() {
        format!(
            "{indent}L{}–L{} ({span} line{}) {hashes}",
            section.heading_line,
            section.end_line,
            plural(span)
        )
    } else {
        format!(
            "{indent}L{}–L{} ({span} line{}) {hashes} {text}",
            section.heading_line,
            section.end_line,
            plural(span)
        )
    }
}

fn pick_hint_headings<'a>(
    sections: impl IntoIterator<Item = &'a MdSection> + Clone,
    cap: usize,
) -> Vec<String> {
    fn push_unique(out: &mut Vec<String>, cap: usize, raw: &str) {
        let trimmed = raw.trim();
        if trimmed.is_empty() || out.len() >= cap {
            return;
        }
        let candidate: String = if trimmed.chars().count() <= HINT_HEADING_MAX_CHARS {
            trimmed.to_string()
        } else {
            trimmed
                .chars()
                .take(HINT_HEADING_MAX_CHARS)
                .collect::<String>()
                .trim_end()
                .to_string()
        };
        if !candidate.is_empty() && !out.iter().any(|existing| existing == &candidate) {
            out.push(candidate);
        }
    }

    let mut out = Vec::new();
    for section in sections.clone().into_iter().filter(|s| s.level >= 2) {
        push_unique(&mut out, cap, &section.text);
    }
    if out.len() < cap {
        for section in sections {
            push_unique(&mut out, cap, &section.text);
        }
    }
    out
}

fn format_markdown_outline_guidance(
    rel_path: &str,
    sections: &[MdSection],
    exceeds_large: bool,
    large_file_limit: usize,
    trigger: OutlineTrigger,
) -> String {
    let file_json = serde_json::to_string(rel_path).unwrap_or_else(|_| format!("\"{rel_path}\""));
    let hints = pick_hint_headings(sections, HINT_SYMBOL_CAP);
    if sections.is_empty() {
        return if exceeds_large {
            match trigger {
                OutlineTrigger::SymbolsOnly | OutlineTrigger::SymbolsOnlyAndIncludeCodeFalse => {
                    format!(
                        "> Pass `offset`/`limit` (e.g. `offset: 1, limit: {large_file_limit}`) or `{rel_path}:start-end` without `symbolsOnly` to read a line slice."
                    )
                }
                OutlineTrigger::LargeFileAuto | OutlineTrigger::IncludeCodeFalse => format!(
                    "> Pass `offset`/`limit` (e.g. `offset: 1, limit: {large_file_limit}`) or `{rel_path}:start-end` to read a line slice."
                ),
            }
        } else {
            match trigger {
                OutlineTrigger::SymbolsOnly | OutlineTrigger::LargeFileAuto => {
                    "> Drop `symbolsOnly` to read this file.".to_string()
                }
                OutlineTrigger::IncludeCodeFalse => {
                    "> Omit `includeCode: false` (or pass `offset`/`limit`) to read this file."
                        .to_string()
                }
                OutlineTrigger::SymbolsOnlyAndIncludeCodeFalse => {
                    "> Drop `symbolsOnly` and `includeCode: false` to read this file.".to_string()
                }
            }
        };
    }

    let example = if hints.is_empty() {
        "\"...\"".to_string()
    } else {
        hints
            .iter()
            .map(|h| serde_json::to_string(h).unwrap_or_else(|_| format!("\"{h}\"")))
            .collect::<Vec<_>>()
            .join(", ")
    };

    if exceeds_large || trigger == OutlineTrigger::LargeFileAuto {
        format!(
            "> Call `rem_graph_node({{file: {file_json}, symbols: [{example}]}})` to read specific sections, or pass `offset`/`limit` (e.g. `offset: 1, limit: {large_file_limit}`) or `{rel_path}:start-end` for a line slice."
        )
    } else {
        match trigger {
            OutlineTrigger::SymbolsOnly | OutlineTrigger::LargeFileAuto => format!(
                "> Call `rem_graph_node({{file: {file_json}, symbols: [{example}]}})` to read specific sections, or drop `symbolsOnly` to read the full file."
            ),
            OutlineTrigger::IncludeCodeFalse => format!(
                "> Call `rem_graph_node({{file: {file_json}, symbols: [{example}]}})` to read specific sections, or omit `includeCode: false` (or pass `offset`/`limit`) to read the full file."
            ),
            OutlineTrigger::SymbolsOnlyAndIncludeCodeFalse => format!(
                "> Call `rem_graph_node({{file: {file_json}, symbols: [{example}]}})` to read specific sections, or drop `symbolsOnly` and `includeCode: false` to read the full file."
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::SystemTime;

    fn node_cfg(large_file_lines: usize) -> NodeConfig {
        NodeConfig {
            large_file_lines,
            ..NodeConfig::default()
        }
    }

    #[test]
    fn markdown_slice_clamp_names_the_withheld_sections() {
        // `Early`, cut in two, is 250 lines: reading it would pass the ceiling.
        let mut lines = vec!["body".to_string(); 600];
        lines[0] = "# Title".to_string();
        lines[49] = "## Early".to_string();
        lines[299] = "## Late".to_string();
        lines[449] = "## Tail".to_string();
        lines[549] = "## Past The Request".to_string();
        let doc = format!("{}\n", lines.join("\n"));

        let clamped = render_markdown_file_view(
            "docs/guide.md",
            &doc,
            &node_cfg(200),
            None,
            &serde_json::json!({"limit": 500}),
        );
        let text = text_of(&clamped);
        assert!(
            text.contains("200\tbody") && !text.contains("201\tbody"),
            "{text}"
        );
        assert!(
            text.ends_with("(lines 1–200 of 600 — 500 requested, clamped to 200 lines by [node] max_slice_lines; continue with `offset: 201`, or read by name with `symbols: [\"Late\", \"Tail\"]` and `file: \"docs/guide.md\"`)"),
            "{text}"
        );
    }

    fn temp_project(tag: &str) -> std::path::PathBuf {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "rem_graph_mcp_md_{tag}_{}_{nanos}_{n}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp project");
        dir
    }

    fn text_of(tr: &ToolResult) -> String {
        tr.content
            .first()
            .map(|c| c.text.clone())
            .unwrap_or_default()
    }

    fn make_headed_doc(total_lines: usize) -> String {
        assert!(total_lines >= 6);
        let mut lines = vec![
            "# Document Title".to_string(),
            "Intro line.".to_string(),
            "## Section One".to_string(),
            "Section one body.".to_string(),
            "### Detail A".to_string(),
        ];
        while lines.len() < total_lines {
            lines.push(format!("body line {}", lines.len() + 1));
        }
        format!("{}\n", lines.join("\n"))
    }

    #[test]
    fn markdown_file_view_threshold_whole_outline_and_slices() {
        let doc_200 = make_headed_doc(200);
        let doc_201 = make_headed_doc(201);

        // 200 lines (<= 200): returns numbered full file, not outline-only.
        let full = render_markdown_file_view(
            "docs/guide.md",
            &doc_200,
            &node_cfg(200),
            None,
            &serde_json::json!({}),
        );
        assert_eq!(full.is_error, None);
        let full_text = text_of(&full);
        assert!(
            full_text.starts_with(
                "**docs/guide.md** — Markdown, 200 lines, 3 headings (read from disk; not indexed)"
            ),
            "got: {full_text}"
        );
        assert!(
            full_text.contains("1\t# Document Title"),
            "got: {full_text}"
        );
        assert!(full_text.contains("200\tbody line 200"), "got: {full_text}");
        assert!(
            !full_text.contains("pass `offset`/`limit`"),
            "complete file must not show pagination footer: {full_text}"
        );

        // 201 lines (> 200) without limit: returns heading outline with rem_graph_node hint, no body.
        let outlined = render_markdown_file_view(
            "docs/guide.md",
            &doc_201,
            &node_cfg(200),
            None,
            &serde_json::json!({}),
        );
        assert_eq!(outlined.is_error, None);
        let out_text = text_of(&outlined);
        assert!(
            out_text.starts_with(
                "**docs/guide.md** — Markdown, 201 lines, 3 headings (read from disk; not indexed)"
            ),
            "got: {out_text}"
        );
        assert!(
            out_text.contains("L1–L201 (201 lines) # Document Title"),
            "got: {out_text}"
        );
        assert!(
            out_text.contains("  L3–L201 (199 lines) ## Section One"),
            "got: {out_text}"
        );
        assert!(
            out_text.contains("    L5–L201 (197 lines) ### Detail A"),
            "got: {out_text}"
        );
        assert!(
            out_text.contains("rem_graph_node({file: \"docs/guide.md\", symbols: [\"Section One\""),
            "expected rem_graph_node hint: {out_text}"
        );
        assert!(
            !out_text.contains("1\t# Document Title"),
            "auto-outline must not dump file content: {out_text}"
        );

        // Explicit limit: 50 returns lines 1..=50.
        let limited = render_markdown_file_view(
            "docs/guide.md",
            &doc_201,
            &node_cfg(200),
            None,
            &serde_json::json!({"limit": 50}),
        );
        let lim_text = text_of(&limited);
        assert!(
            lim_text.contains("1\t# Document Title")
                && lim_text.contains("50\tbody line 50")
                && !lim_text.contains("51\tbody line 51")
                && lim_text.contains("(lines 1–50 of 201"),
            "got: {lim_text}"
        );

        // Closed selector 10..=60 returns exact slice.
        let selector = FileLineSelector {
            start: 10,
            end: Some(60),
        };
        let sliced = render_markdown_file_view(
            "docs/guide.md",
            &doc_201,
            &node_cfg(200),
            Some(selector),
            &serde_json::json!({}),
        );
        let slice_text = text_of(&sliced);
        assert!(
            slice_text.contains("10\tbody line 10")
                && slice_text.contains("60\tbody line 60")
                && !slice_text.contains("9\tbody line 9")
                && !slice_text.contains("61\tbody line 61")
                && slice_text.contains("(lines 10–60 of 201"),
            "got: {slice_text}"
        );

        // large_file_lines = 0 disables auto-outline.
        let disabled = render_markdown_file_view(
            "docs/guide.md",
            &doc_201,
            &node_cfg(0),
            None,
            &serde_json::json!({}),
        );
        let disabled_text = text_of(&disabled);
        assert!(
            disabled_text.contains("1\t# Document Title")
                && disabled_text.contains("201\tbody line 201"),
            "large_file_lines = 0 must return full file: {disabled_text}"
        );
    }

    #[test]
    fn markdown_outline_collapses_deep_headings_past_file_mode_max_lines() {
        let mut sections = Vec::with_capacity(FILE_MODE_MAX_LINES + 5);
        sections.push(MdSection {
            level: 1,
            text: "Root".to_string(),
            heading_line: 1,
            end_line: 5000,
        });
        sections.push(MdSection {
            level: 2,
            text: "Chapter 1".to_string(),
            heading_line: 2,
            end_line: 2500,
        });
        for i in 0..(FILE_MODE_MAX_LINES + 3) {
            let line = 3 + i;
            sections.push(MdSection {
                level: 3,
                text: format!("Deep {i}"),
                heading_line: line,
                end_line: line,
            });
        }

        let lines = render_outline_lines(&sections, FILE_MODE_MAX_LINES);
        assert_eq!(lines.len(), 3, "got: {lines:?}");
        assert!(lines[0].contains("# Root"), "got: {}", lines[0]);
        assert!(lines[1].contains("## Chapter 1"), "got: {}", lines[1]);
        assert_eq!(
            lines[2],
            format!(
                "+{} deeper headings — read a section to expand",
                FILE_MODE_MAX_LINES + 3
            )
        );
    }

    #[test]
    fn markdown_outline_truncates_400_char_vietnamese_heading_without_panic() {
        let unit = "Tài liệu kiến trúc hệ thống quản trị nội dung — ";
        let long_heading: String = std::iter::repeat_n(unit, 10).collect();
        assert!(long_heading.chars().count() >= 400);

        let doc = format!("# {long_heading}\nbody\n");
        let res = render_markdown_file_view(
            "docs/vn.md",
            &doc,
            &node_cfg(200),
            None,
            &serde_json::json!({"symbolsOnly": true}),
        );
        let txt = text_of(&res);
        let heading_line = txt
            .lines()
            .find(|line| line.starts_with("L1–L2 (2 lines) # "))
            .expect("expected formatted heading line");
        let rendered_title = heading_line
            .strip_prefix("L1–L2 (2 lines) # ")
            .expect("prefix");
        assert_eq!(rendered_title.chars().count(), MAX_HEADING_TEXT_CHARS);
        assert!(rendered_title.ends_with('…'), "got: {rendered_title}");
    }

    #[test]
    fn markdown_file_view_include_code_false_parity_and_validation() {
        let doc = "# Intro\nalpha\n## Details\nbeta\n";
        // Small Markdown file with `includeCode: false` returns outline + accurate guidance.
        let outline_res = render_markdown_file_view(
            "docs/small.md",
            doc,
            &node_cfg(200),
            None,
            &serde_json::json!({"includeCode": false}),
        );
        let txt = text_of(&outline_res);
        assert!(txt.contains("L1–L4 (4 lines) # Intro"), "{txt}");
        assert!(!txt.contains("2\talpha"), "must not dump body:\n{txt}");
        assert!(txt.contains("omit `includeCode: false`"), "{txt}");

        // Non-positive offset/limit does not bypass `includeCode: false`.
        for bad_range in [
            serde_json::json!({"includeCode": false, "offset": 0}),
            serde_json::json!({"includeCode": false, "limit": 0}),
        ] {
            let res =
                render_markdown_file_view("docs/small.md", doc, &node_cfg(200), None, &bad_range);
            let txt = text_of(&res);
            assert!(
                txt.contains("L1–L4 (4 lines) # Intro") && !txt.contains("2\talpha"),
                "non-positive range must not bypass includeCode=false: {txt}"
            );
        }

        // Combined `symbolsOnly: true` + `includeCode: false` names both flags.
        let both = render_markdown_file_view(
            "docs/small.md",
            doc,
            &node_cfg(200),
            None,
            &serde_json::json!({"symbolsOnly": true, "includeCode": false}),
        );
        assert!(
            text_of(&both).contains("drop `symbolsOnly` and `includeCode: false`"),
            "{}",
            text_of(&both)
        );

        // Headingless small Markdown with `includeCode: false` omits body and uses right guidance.
        let plain = render_markdown_file_view(
            "docs/plain.md",
            "just text\nline 2\n",
            &node_cfg(200),
            None,
            &serde_json::json!({"includeCode": false}),
        );
        let plain_txt = text_of(&plain);
        assert!(
            plain_txt.contains("_No headings in this file._"),
            "{plain_txt}"
        );
        assert!(
            plain_txt.contains("Omit `includeCode: false`"),
            "{plain_txt}"
        );

        // Explicit positive `offset`/`limit` with `includeCode: false` serves the requested slice.
        let slice = render_markdown_file_view(
            "docs/small.md",
            doc,
            &node_cfg(200),
            None,
            &serde_json::json!({"includeCode": false, "offset": 2, "limit": 2}),
        );
        let slice_txt = text_of(&slice);
        assert!(
            slice_txt.contains("2\talpha") && slice_txt.contains("3\t## Details"),
            "{slice_txt}"
        );

        // Non-boolean `includeCode` fails closed before disk I/O.
        let cfg = node_cfg(200);
        let bad_type = handle_markdown_file_view(
            Path::new("/nonexistent-project-root"),
            &Config::default(),
            &cfg,
            cfg.resolve_output_budget(None),
            "docs/missing.md",
            None,
            &serde_json::json!({"includeCode": "false"}),
        );
        assert_eq!(bad_type.is_error, Some(true));
        assert!(text_of(&bad_type).contains("includeCode must be a boolean"));
    }

    #[test]
    fn markdown_sections_bound_outlines_candidates_labels_and_repeats() {
        let read = |doc: &str, limit: usize, queries: &[&str]| {
            text_of(&render_markdown_sections("d.md", doc, limit, queries, true))
        };
        let body: String = (1..=5).map(|i| format!("line {i}\n")).collect();
        let doc = format!("# Top\n## Big\n### Part\n{body}## Flat\nflat body\n");

        // A collapsed section lists its own subsections only.
        let big = read(&doc, 3, &["Big"]);
        assert!(big.contains("### Part") && !big.contains("Flat"), "{big}");
        // `0` disables collapsing.
        let whole = read(&doc, 0, &["Big"]);
        assert!(whole.contains("\tline 5"), "{whole}");

        // A subsection of a section printed whole is not printed again...
        let nested = read(&doc, 0, &["Big", "Part"]);
        assert_eq!(nested.matches("\tline 5").count(), 1, "{nested}");
        assert!(nested.contains("is part of the section already shown at L2"));
        // ...but one under a collapsed parent still is.
        let under_collapsed = read(&doc, 6, &["Big", "Part"]);
        assert!(under_collapsed.contains("\tline 5"), "{under_collapsed}");

        // Candidates are capped and say how many were left out.
        let twins = "## Same\n".repeat(MAX_HEADING_CANDIDATES + 3);
        let many = read(&twins, 200, &["Same"]);
        assert!(many.contains("+3 more"), "{many}");
        assert_eq!(
            many.matches("(1 line) ## Same").count(),
            MAX_HEADING_CANDIDATES
        );

        // Subsections past the outline cap are still named.
        let subs: String = (0..=FILE_MODE_MAX_LINES)
            .map(|i| format!("### s{i}\n"))
            .collect();
        let capped = read(&format!("## Many\n{subs}"), 200, &["Many"]);
        assert!(capped.contains("### s0\n"), "{capped}");
        // The byte cap cuts this long list before its own footer, and says so.
        assert!(capped.contains("(output truncated)"));

        // The truncation footer echoes the bounded label, not the raw query.
        let long = "q".repeat(10_000);
        let wide = format!("## Wide\n{}\n", "x".repeat(60_000));
        let cut = read(&wide, 0, &["Wide", &long]);
        assert!(cut.contains("remaining symbols not shown in full"));
        assert!(!cut.contains(&"q".repeat(MAX_HEADING_TEXT_CHARS)));
    }

    #[test]
    fn markdown_zero_heading_large_file_slices_and_symbols_only_reports_none() {
        let plain_205: String = (1..=205)
            .map(|i| format!("plain paragraph line {i}\n"))
            .collect();

        // Default call on >200-line headingless file returns first 200 lines + pagination note.
        let slice = render_markdown_file_view(
            "notes.md",
            &plain_205,
            &node_cfg(200),
            None,
            &serde_json::json!({}),
        );
        let slice_text = text_of(&slice);
        assert!(
            slice_text.contains("1\tplain paragraph line 1")
                && slice_text.contains("200\tplain paragraph line 200")
                && !slice_text.contains("201\tplain paragraph line 201")
                && slice_text.contains("(lines 1–200 of 205 — pass `offset`/`limit`"),
            "got: {slice_text}"
        );

        // symbolsOnly: true on headingless file reports `_No headings in this file._`.
        let sym_only = render_markdown_file_view(
            "notes.md",
            &plain_205,
            &node_cfg(200),
            None,
            &serde_json::json!({"symbolsOnly": true}),
        );
        let sym_text = text_of(&sym_only);
        assert!(
            sym_text.contains("0 headings (read from disk; not indexed)")
                && sym_text.contains("_No headings in this file._"),
            "got: {sym_text}"
        );
    }

    #[test]
    fn markdown_file_view_enforces_max_file_size_and_admission_errors() {
        let root = temp_project("limits");
        let md = root.join("docs/big.md");
        fs::create_dir_all(md.parent().unwrap()).unwrap();
        fs::write(&md, "# Title\n".repeat(20)).unwrap();

        let mut cfg = Config::default();
        cfg.indexing.max_file_size = 32;

        let ncfg = node_cfg(200);
        let budget = ncfg.resolve_output_budget(None);
        let oversize = handle_markdown_file_view(
            &root,
            &cfg,
            &ncfg,
            budget,
            "docs/big.md",
            None,
            &serde_json::json!({}),
        );
        assert_eq!(oversize.is_error, Some(true));
        assert!(
            text_of(&oversize).contains("max_file_size"),
            "got: {}",
            text_of(&oversize)
        );

        let missing = handle_markdown_file_view(
            &root,
            &Config::default(),
            &ncfg,
            budget,
            "docs/missing.md",
            None,
            &serde_json::json!({}),
        );
        assert_eq!(missing.not_found, Some(true));
        assert_eq!(missing.is_error, None);
        assert!(
            text_of(&missing).contains("not found"),
            "got: {}",
            text_of(&missing)
        );

        let escaped = handle_markdown_file_view(
            &root,
            &Config::default(),
            &ncfg,
            budget,
            "../outside.md",
            None,
            &serde_json::json!({}),
        );
        assert_eq!(escaped.is_error, Some(true));
        assert!(
            text_of(&escaped).contains("invalid path"),
            "got: {}",
            text_of(&escaped)
        );

        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn markdown_node_output_budget_preserves_pagination_footer_and_caps_all_missed() {
        use rem_graph_core::config::NodeMaxCharsOverride;

        let mut cfg = node_cfg(200);
        cfg.max_output_chars = Some(2_000);
        let tight = cfg.resolve_output_budget(None);
        let long_doc = format!(
            "# Guide\n{}\n## Section Alpha\n{}\n## Section Beta\n{}\n",
            "intro paragraph text padding here\n".repeat(40),
            "alpha details line\n".repeat(40),
            "beta details line\n".repeat(40),
        );
        let sliced = render_markdown_file_view_with_budget(
            "docs/very/nested/architecture/overview-guide.md",
            &long_doc,
            &cfg,
            tight,
            None,
            &serde_json::json!({ "offset": 1, "limit": 120 }),
        );
        let txt = text_of(&sliced);
        assert!(
            txt.len() <= 2_000 && txt.contains("continue with `offset:"),
            "tight markdown budget must stay <= 2,000 B while keeping pagination footer:\n{txt}"
        );

        // All-missed heading queries stay strictly within `budget.single_max_bytes`.
        let huge_q = "é".repeat(120);
        let qs: Vec<&str> = vec![huge_q.as_str(); 10];
        let missed = render_markdown_sections_with_budget(
            "docs/a.md",
            "# Only\nbody\n",
            200,
            tight,
            &qs,
            true,
        );
        assert_eq!(missed.not_found, Some(true));
        assert!(
            text_of(&missed).len() <= 2_000,
            "all-missed headings must stay <= 2,000 B: len={}",
            text_of(&missed).len()
        );

        // Explicit `Unlimited` (`0`) restores 50 KB cap.
        let unlim = cfg.resolve_output_budget(Some(NodeMaxCharsOverride::Unlimited));
        let big_sec = format!("## Big\n{}\n", "line padding 1234567890\n".repeat(500));
        let full =
            render_markdown_sections_with_budget("docs/b.md", &big_sec, 0, unlim, &["Big"], true);
        assert!(
            text_of(&full).len() > 10_000 && !text_of(&full).contains("output truncated"),
            "maxChars: 0 must restore 50 KB single-section markdown"
        );
    }
}
