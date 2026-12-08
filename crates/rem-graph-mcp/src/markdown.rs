//! Disk-backed Markdown file view and heading outline rendering for `rem_graph_node`.
//!
//! Markdown files are validated through [`rem_graph_extract::document_admission`],
//! read via [`rem_graph_core::source_file::read_source_file`] under the project's
//! `[indexing] max_file_size` bound, and parsed on demand with
//! [`rem_graph_extract::markdown::outline`] without modifying the SQLite index
//! or graph freshness citations.

use std::path::Path;

use rem_graph_core::config::{Config, NodeConfig};
use rem_graph_core::source_file::{SourceText, read_source_file};
use rem_graph_extract::markdown::{MdSection, outline};
use rem_graph_extract::{AdmissionError, ExtensionOverrides, ExtractOptions, document_admission};
use serde_json::Value;

use crate::engine::{FILE_MODE_MAX_LINES, FileLineSelector};
use crate::node::{
    HINT_SYMBOL_CAP, format_clamped_slice_note, logical_line_count, number_source_lines_at, plural,
    slice_window, truncate_chars_ellipsis, truncate_output,
};
use crate::protocol::ToolResult;

/// Maximum characters rendered per heading title in an outline (AD-7).
pub(crate) const MAX_HEADING_TEXT_CHARS: usize = 120;

/// Maximum characters kept in a hint heading example before trimming to a clean prefix.
const HINT_HEADING_MAX_CHARS: usize = 60;

/// Render file-view mode (`rem_graph_node` with `file` and no `symbol`/`symbols`)
/// for an unindexed Markdown document.
pub(crate) fn handle_markdown_file_view(
    project_root: &Path,
    config: &Config,
    settings: &NodeConfig,
    raw_path: &str,
    selector: Option<FileLineSelector>,
    args: &Value,
) -> ToolResult {
    let options = ExtractOptions::for_project(config, ExtensionOverrides::empty());
    let rel_path = match document_admission(project_root, &options, raw_path) {
        Ok(rel) => rel,
        Err(err) => return admission_error_result(raw_path, err),
    };

    let abs = project_root.join(&rel_path);
    let content = match read_source_file(&abs, &rel_path, config.indexing.max_file_size) {
        Ok((_, SourceText::Text(text))) => text,
        Ok((_, SourceText::Oversize(size))) => {
            return ToolResult::error(format!(
                "Markdown file \"{rel_path}\" is {size} bytes, exceeding [indexing] max_file_size ({} bytes)",
                config.indexing.max_file_size
            ));
        }
        Ok((_, SourceText::MpegTransportStream)) => {
            return ToolResult::error(format!(
                "Cannot read Markdown file \"{rel_path}\": file is not readable text"
            ));
        }
        Err(err) => {
            return ToolResult::error(format!("Cannot read Markdown file \"{rel_path}\": {err}"));
        }
    };

    render_markdown_file_view(&rel_path, &content, settings, selector, args)
}

fn admission_error_result(raw_path: &str, err: AdmissionError) -> ToolResult {
    match err {
        AdmissionError::NotFound => ToolResult::not_found_text(format!(
            "Markdown file \"{raw_path}\" not found. Pass a project-relative path (basename lookup is not used for Markdown files)."
        )),
        other => ToolResult::error(format!("Cannot read Markdown file \"{raw_path}\": {other}")),
    }
}

fn render_markdown_file_view(
    rel_path: &str,
    content: &str,
    settings: &NodeConfig,
    selector: Option<FileLineSelector>,
    args: &Value,
) -> ToolResult {
    let large_file_limit = settings.large_file_lines;
    let explicit_offset = args.get("offset").and_then(Value::as_i64);
    let explicit_limit = args.get("limit").and_then(Value::as_i64);
    let symbols_only = args
        .get("symbolsOnly")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let has_explicit_offset = explicit_offset.is_some() || selector.is_some();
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
            true,
            FILE_MODE_MAX_LINES,
        );
        return ToolResult::text(truncate_output(&rendered));
    }

    if !has_explicit_offset && limit.is_none() && exceeds_large && !sections.is_empty() {
        let rendered = render_outline_response(
            &header,
            rel_path,
            &sections,
            true,
            settings.bounded_slice(large_file_limit),
            false,
            FILE_MODE_MAX_LINES,
        );
        return ToolResult::text(truncate_output(&rendered));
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

    let window = slice_window(offset, limit, logical_lines, settings);
    let start_idx = offset - 1;
    let end_idx = (start_idx + window.cap).min(total);
    let slice = &file_lines[start_idx..end_idx];
    let numbered = number_source_lines_at(slice, offset);
    let complete = start_idx == 0 && end_idx == total;

    let mut out = vec![header, String::new(), numbered];
    if let Some(requested) = window.clamped_from {
        // Sections are in line order: hint the one cut in two and those that
        // begin in the withheld part.
        let asked_end = start_idx.saturating_add(requested);
        let from = sections.partition_point(|s| s.heading_line <= end_idx);
        let to = sections.partition_point(|s| s.heading_line <= asked_end);
        let cut = usize::from(from > 0 && sections[from - 1].end_line > end_idx);
        let withheld = if from - cut < to {
            &sections[from - cut..to]
        } else {
            &sections[..]
        };
        out.push(String::new());
        out.push(format_clamped_slice_note(
            rel_path,
            offset,
            end_idx,
            total,
            requested,
            &pick_hint_headings(withheld, HINT_SYMBOL_CAP),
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
    ToolResult::text(truncate_output(&out.join("\n")))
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
    symbols_only: bool,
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
        symbols_only,
    ));
    out.join("\n")
}

/// Format heading outline lines, collapsing to levels 1–2 when `sections.len()`
/// exceeds `max_lines` (AD-7).
pub(crate) fn render_outline_lines(sections: &[MdSection], max_lines: usize) -> Vec<String> {
    if sections.len() <= max_lines {
        return sections.iter().map(format_outline_entry).collect();
    }

    let top_level: Vec<&MdSection> = sections.iter().filter(|s| s.level <= 2).collect();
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

fn pick_hint_headings(sections: &[MdSection], cap: usize) -> Vec<String> {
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
    for section in sections.iter().filter(|s| s.level >= 2) {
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
    symbols_only: bool,
) -> String {
    let file_json = serde_json::to_string(rel_path).unwrap_or_else(|_| format!("\"{rel_path}\""));
    let hints = pick_hint_headings(sections, HINT_SYMBOL_CAP);
    if sections.is_empty() {
        return if exceeds_large {
            format!(
                "> Pass `offset`/`limit` (e.g. `offset: 1, limit: {large_file_limit}`) or `{rel_path}:start-end` to read a line slice."
            )
        } else {
            "> Drop `symbolsOnly` (or pass `offset`/`limit`) to read this file.".to_string()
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

    if exceeds_large || !symbols_only {
        format!(
            "> Call `rem_graph_node({{file: {file_json}, symbols: [{example}]}})` to read specific sections, or pass `offset`/`limit` (e.g. `offset: 1, limit: {large_file_limit}`) or `{rel_path}:start-end` for a line slice."
        )
    } else {
        format!(
            "> Call `rem_graph_node({{file: {file_json}, symbols: [{example}]}})` to read specific sections, or drop `symbolsOnly` to read the full file."
        )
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
        let mut lines = vec!["body".to_string(); 600];
        lines[0] = "# Title".to_string();
        lines[49] = "## Early".to_string();
        lines[299] = "## Late".to_string();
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
            text.ends_with("(lines 1–200 of 600 — 500 requested, clamped to 200 lines by [node] max_slice_lines; continue with `offset: 201`, or read by name with `symbols: [\"Early\", \"Late\"]` and `file: \"docs/guide.md\"`)"),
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

        let oversize = handle_markdown_file_view(
            &root,
            &cfg,
            &node_cfg(200),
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
            &node_cfg(200),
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
            &node_cfg(200),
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
}
