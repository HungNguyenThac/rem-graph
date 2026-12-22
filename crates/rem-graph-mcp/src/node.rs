//! Pure rendering, truncation, and formatting helpers for `rem_graph_node`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

#[cfg(test)]
use rem_graph_core::config::{DEFAULT_NODE_INLINE_MAX_CHARS, LEGACY_NODE_SLICE_MAX_BYTES};
use rem_graph_core::config::{MAX_NODE_MAX_OUTPUT_CHARS, NodeConfig};
use rem_graph_core::types::{Language, Node, NodeKind};
use rem_graph_graph::graph::NodeEdge;

use crate::engine::FILE_MODE_MAX_LINES;

/// `TRAIL_CAP` from `tools.ts` — max callees/callers shown in a node trail.
const TRAIL_CAP: usize = 8;

/// Longest signature a symbol-map row shows, in characters.
const MAP_SIGNATURE_MAX_CHARS: usize = 120;

/// Above this many symbols besides imports, a file map folds members into their
/// type.
const MAP_MEMBER_FOLD_ABOVE: usize = 20;

/// Bytes of rows a symbol map prints by default in legacy/unbounded mode.
#[cfg(test)]
const MAP_ROWS_MAX_BYTES: usize = LEGACY_NODE_SLICE_MAX_BYTES;

/// Maximum symbols accepted in one `rem_graph_node` `symbols: [...]` batch.
pub(crate) const MAX_NODE_SYMBOLS: usize = 10;

/// Maximum files resolved by a `file` pin before `rem_graph_node` bypasses
/// pin-first file loading and falls back to B-Tree name lookup + retain
/// (prevents common basenames like `index.ts` from hydrating hundreds of files).
pub(crate) const PIN_FIRST_FILE_CAP: usize = 4;

/// Maximum definitions per target before a batch `rem_graph_node` entry
/// downgrades to a compact locator list without disk reads or trail queries.
pub(crate) const BATCH_OVERLOAD_CAP: usize = 3;

/// Maximum definitions for a single-symbol `rem_graph_node` call before
/// downgrading to a compact locator list (blocks DoS on hot names like `new`).
pub(crate) const SINGLE_OVERLOAD_CAP: usize = 10;

/// Maximum locator entries printed when a symbol exceeds an overload cap.
pub(crate) const OVERLOAD_LIST_CAP: usize = 12;

/// Default inline-safe byte ceiling for `rem_graph_node` responses, kept
/// strictly under typical ~10 KB agent-harness inline truncation ceilings
/// (including any appended `### Business flows` section).
#[cfg(test)]
pub(crate) const BATCH_MAX_CHARS: usize = DEFAULT_NODE_INLINE_MAX_CHARS;

/// Minimum distinct active targets in a `rem_graph_node(symbols: [...])` batch
/// before large fresh callable bodies auto-fold into signature + head + tail.
pub(crate) const BATCH_SMART_FOLD_MIN_TARGETS: usize = 3;

/// Line threshold above which a fresh symbol body auto-folds in a 3+ batch.
pub(crate) const BATCH_SMART_FOLD_MAX_LINES: usize = 120;

/// Byte threshold above which a wide/minified fresh symbol body auto-folds in
/// a 3+ batch even when its line count is <= [`BATCH_SMART_FOLD_MAX_LINES`].
pub(crate) const BATCH_SMART_FOLD_MAX_BYTES: usize = 4_800;

/// Leading lines preserved when smart-folding a large symbol body.
pub(crate) const BATCH_SMART_FOLD_HEAD_LINES: usize = 45;

/// Trailing lines preserved when smart-folding a large symbol body.
pub(crate) const BATCH_SMART_FOLD_TAIL_LINES: usize = 20;

/// Maximum member names suggested in a container outline or large-file hint.
pub(crate) const HINT_SYMBOL_CAP: usize = 3;

/// `MAX_OUTPUT_LENGTH` (`tools.ts` constant) shared by unbounded and legacy truncation.
pub(crate) const MAX_OUTPUT_LENGTH: usize = MAX_NODE_MAX_OUTPUT_CHARS;

/// Parameters for smart-folding large fresh symbol bodies in 3+ symbol batches,
/// scaled proportionally to the active batch byte budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SmartFoldSpec {
    pub(crate) batch_max_bytes: usize,
    pub(crate) trigger_lines: usize,
    pub(crate) trigger_bytes: usize,
    pub(crate) head_lines: usize,
    pub(crate) tail_lines: usize,
    pub(crate) head_max_bytes: usize,
    pub(crate) tail_max_bytes: usize,
}

impl SmartFoldSpec {
    /// Scale smart-fold line and byte ceilings proportionally to
    /// `batch_max_bytes` so 3–4 folded large functions fit cleanly within one
    /// inline batch response even under tight caps (`maxChars: 2000`).
    pub(crate) const fn for_batch_budget(batch_max_bytes: usize) -> Self {
        let head_max_bytes = {
            let scaled = batch_max_bytes / 5;
            if scaled > 1_800 {
                1_800
            } else if scaled < 360 {
                360
            } else {
                scaled
            }
        };
        let tail_max_bytes = {
            let scaled = batch_max_bytes / 12;
            if scaled > 800 {
                800
            } else if scaled < 160 {
                160
            } else {
                scaled
            }
        };
        let trigger_bytes = {
            let half = batch_max_bytes / 2;
            if half > BATCH_SMART_FOLD_MAX_BYTES {
                BATCH_SMART_FOLD_MAX_BYTES
            } else if half < 1_000 {
                1_000
            } else {
                half
            }
        };
        let head_lines = {
            let scaled = batch_max_bytes / 210;
            if scaled > BATCH_SMART_FOLD_HEAD_LINES {
                BATCH_SMART_FOLD_HEAD_LINES
            } else if scaled < 10 {
                10
            } else {
                scaled
            }
        };
        let tail_lines = {
            let scaled = batch_max_bytes / 480;
            if scaled > BATCH_SMART_FOLD_TAIL_LINES {
                BATCH_SMART_FOLD_TAIL_LINES
            } else if scaled < 5 {
                5
            } else {
                scaled
            }
        };
        Self {
            batch_max_bytes,
            trigger_lines: BATCH_SMART_FOLD_MAX_LINES,
            trigger_bytes,
            head_lines,
            tail_lines,
            head_max_bytes,
            tail_max_bytes,
        }
    }
}

/// Why a file-mode view rendered a structural outline instead of source lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OutlineTrigger {
    LargeFileAuto,
    SymbolsOnly,
    IncludeCodeFalse,
    SymbolsOnlyAndIncludeCodeFalse,
}

/// Strictly parse an optional boolean MCP argument (`null` or omitted → `None`,
/// boolean → `Some(v)`, any other JSON type → fail-closed error).
pub(crate) fn parse_optional_bool(
    args: &serde_json::Value,
    key: &str,
) -> Result<Option<bool>, String> {
    match args.get(key) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Bool(v)) => Ok(Some(*v)),
        Some(_) => Err(format!("{key} must be a boolean")),
    }
}

/// Whether `node` is a single-line `TypeAlias` without a stored DB signature,
/// eligible for render-time 1-line RHS extraction from a `ProvenFresh` source.
pub(crate) fn is_one_line_type_alias_without_sig(node: &Node) -> bool {
    node.kind == NodeKind::TypeAlias
        && node.signature.is_none()
        && node.start_line >= 1
        && node.start_line == node.end_line
}

pub(crate) struct NodeRenderOpts<'a> {
    pub(crate) include_code: bool,
    pub(crate) show_trail: bool,
    pub(crate) compact_trail_header: bool,
    pub(crate) smart_fold: Option<SmartFoldSpec>,
    pub(crate) exclude_trail_ids: &'a HashSet<String>,
    pub(crate) prefetched_callers: Option<&'a HashMap<String, Vec<NodeEdge>>>,
    pub(crate) prefetched_callees: Option<&'a HashMap<String, Vec<NodeEdge>>>,
}

pub(crate) fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

pub(crate) fn normalize_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Split `s` into `(kept_prefix, needs_ellipsis)` for a `max_chars` character
/// cap in a single UTF-8 pass with zero allocation.
#[inline]
fn truncated_chars_ellipsis_prefix(s: &str, max_chars: usize) -> (&str, bool) {
    if max_chars == 0 {
        return ("", false);
    }
    let mut chars = s.char_indices();
    let Some((cut_byte, _)) = chars.nth(max_chars - 1) else {
        return (s, false);
    };
    if chars.next().is_none() {
        (s, false)
    } else {
        (&s[..cut_byte], true)
    }
}

/// At most `max_chars` characters of `s`, the last one `…` when it was cut.
pub(crate) fn truncate_chars_ellipsis(s: &str, max_chars: usize) -> String {
    let (prefix, ellipsis) = truncated_chars_ellipsis_prefix(s, max_chars);
    if !ellipsis {
        return prefix.to_string();
    }
    let mut out = String::with_capacity(prefix.len() + '…'.len_utf8());
    out.push_str(prefix);
    out.push('…');
    out
}

/// `numberSourceLines` (`tools.ts:279-286`): `<n>\t<line>` per line, written
/// into a single pre-sized buffer without intermediate per-line `String` allocs.
pub(crate) fn number_source_lines_at(slice: &[&str], first_line_number: usize) -> String {
    if slice.is_empty() {
        return String::new();
    }
    let est_bytes: usize = slice.iter().map(|l| l.len() + 8).sum();
    let mut out = String::with_capacity(est_bytes);
    for (i, line) in slice.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let _ = write!(out, "{}\t{line}", first_line_number + i);
    }
    out
}

/// Number `\n`-delimited lines from `text` directly into a single pre-sized
/// `String` without allocating an intermediate `Vec<&str>` or `Vec<String>`.
pub(crate) fn number_source_str_at(text: &str, first_line_number: usize) -> String {
    let line_count = text.bytes().filter(|&b| b == b'\n').count() + 1;
    let mut out = String::with_capacity(text.len() + line_count * 7);
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let _ = write!(out, "{}\t{line}", first_line_number + i);
    }
    out
}

/// Smart-fold a large fresh symbol body (`> spec.trigger_lines` or
/// `> spec.trigger_bytes`) into numbered leading lines, an exact omission
/// marker, and numbered trailing lines, scanning head and tail in
/// zero-allocation passes and writing into a single pre-sized `String`.
///
/// Returns `None` when the body stays within thresholds or nothing would be
/// omitted (caller renders verbatim).
pub(crate) fn format_smart_folded_code(
    node: &Node,
    code: &str,
    spec: SmartFoldSpec,
) -> Option<String> {
    if node.start_line < 1 {
        return None;
    }
    let total_lines = code.bytes().filter(|&b| b == b'\n').count() + 1;
    if total_lines <= spec.trigger_lines && code.len() <= spec.trigger_bytes {
        return None;
    }
    let start_line = node.start_line as usize;

    // 1. Forward zero-alloc pass: choose head lines within `head_lines` and
    //    `head_max_bytes` (accounting for `<line_no>\t` prefix widths).
    let line_prefix_len = |line_no: usize| line_no.max(1).ilog10() as usize + 2;
    let mut head_count = 0usize;
    let mut head_bytes = 0usize;
    let mut head_next_byte = code.len();
    let mut line1_clipped: Option<usize> = None;
    let mut cursor = 0usize;
    for line in code.split('\n') {
        let line_len = line.len();
        let next_pos = (cursor + line_len + 1).min(code.len());
        let pfx = line_prefix_len(start_line + head_count);
        if head_count == 0 {
            let max_line1 = spec.head_max_bytes.saturating_sub(pfx).max(16);
            if line_len > max_line1 {
                line1_clipped = Some(line.floor_char_boundary(max_line1));
                head_count = 1;
                head_bytes = pfx + max_line1;
                head_next_byte = next_pos;
                break;
            }
            head_count = 1;
            head_bytes = pfx + line_len;
            head_next_byte = next_pos;
            cursor = next_pos;
            if spec.head_lines <= 1 {
                break;
            }
            continue;
        }
        let cost = 1 + pfx + line_len;
        if head_count >= spec.head_lines || head_bytes + cost > spec.head_max_bytes {
            break;
        }
        head_count += 1;
        head_bytes += cost;
        head_next_byte = next_pos;
        cursor = next_pos;
    }

    // 2. Reverse zero-alloc pass over remaining suffix strictly after head.
    let mut tail_rev: [&str; BATCH_SMART_FOLD_TAIL_LINES] = [""; BATCH_SMART_FOLD_TAIL_LINES];
    let mut tail_count = 0usize;
    let mut tail_bytes = 0usize;
    let remaining_lines = total_lines.saturating_sub(head_count);
    let max_tail = if line1_clipped.is_some() {
        spec.tail_lines
            .min(remaining_lines)
            .min(BATCH_SMART_FOLD_TAIL_LINES)
    } else {
        // Reserve at least 1 genuinely omitted line between head and tail.
        spec.tail_lines
            .min(remaining_lines.saturating_sub(1))
            .min(BATCH_SMART_FOLD_TAIL_LINES)
    };
    let end_line_no = start_line.saturating_add(total_lines.saturating_sub(1));
    if max_tail > 0 && head_next_byte < code.len() {
        for line in code[head_next_byte..].rsplit('\n') {
            let pfx = line_prefix_len(end_line_no.saturating_sub(tail_count));
            let cost = if tail_count == 0 {
                pfx + line.len()
            } else {
                1 + pfx + line.len()
            };
            if tail_bytes + cost > spec.tail_max_bytes {
                break;
            }
            tail_rev[tail_count] = line;
            tail_count += 1;
            tail_bytes += cost;
            if tail_count >= max_tail {
                break;
            }
        }
    }

    let omitted_lines = total_lines.saturating_sub(head_count + tail_count);
    if omitted_lines == 0 && line1_clipped.is_none() {
        return None;
    }

    // 3. Single pre-sized output assembly.
    let mut out = String::with_capacity(head_bytes + tail_bytes + 256);
    for (idx, line) in code.split('\n').take(head_count).enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        if idx == 0
            && let Some(cut) = line1_clipped
        {
            let dropped = line.len() - cut;
            let _ = write!(out, "{}\t{}… (+{dropped} bytes)", start_line, &line[..cut]);
        } else {
            let _ = write!(out, "{}\t{line}", start_line + idx);
        }
    }

    let shown_file = truncate_chars_ellipsis(&node.file_path, 100);
    let shown_name = truncate_chars_ellipsis(&node.name, 80);
    let doc_overhead = node
        .docstring
        .as_deref()
        .filter(|d| d.len() < 200)
        .map_or(0, |d| d.len() + 2);
    let sig_overhead = node.signature.as_deref().map_or(0, |s| s.len() + 20);
    let needs_unlimited_single = code
        .len()
        .saturating_add(total_lines * 7 + doc_overhead + sig_overhead + 800)
        > spec.batch_max_bytes;
    let single_call = if needs_unlimited_single {
        format!("rem_graph_node(symbol: \"{shown_file}#{shown_name}\", maxChars: 0)")
    } else {
        format!("rem_graph_node(symbol: \"{shown_file}#{shown_name}\")")
    };
    if omitted_lines > 0 {
        let omitted_start = start_line + head_count;
        let omitted_end = omitted_start + omitted_lines - 1;
        let _ = write!(
            out,
            "\n... ({omitted_lines} line{} omitted: L{omitted_start}–L{omitted_end}; call {single_call} or file: \"{shown_file}\", offset: {omitted_start}, limit: {omitted_lines} for full body)",
            plural(omitted_lines)
        );
    } else {
        let _ = write!(
            out,
            "\n... (body truncated at inline batch cap; call rem_graph_node(symbol: \"{shown_file}#{shown_name}\", maxChars: 0) for full body)"
        );
    }

    let tail_start_line = start_line + head_count + omitted_lines;
    for offset in 0..tail_count {
        let line = tail_rev[tail_count - 1 - offset];
        let _ = write!(out, "\n{}\t{line}", tail_start_line + offset);
    }
    Some(out)
}

/// The body of a file view, and what was held back from it.
pub(crate) struct Slice {
    pub(crate) numbered: String,
    /// 1-based last line printed.
    pub(crate) end: usize,
    pub(crate) withheld: Option<Withheld>,
}

/// Lines a call asked for and did not get.
pub(crate) struct Withheld {
    /// 1-based last line the call would otherwise have reached.
    pub(crate) asked_end: usize,
    reason: String,
}

/// Number the lines a file view serves from `offset`: at most [`slice_window`]'s
/// count and, when `byte_bounded`, at most `slice_max_bytes`. A first line
/// that alone exceeds the bytes is cut, so paging always advances.
pub(crate) fn serve_slice_bounded(
    file_lines: &[&str],
    offset: usize,
    limit: Option<i64>,
    logical_lines: usize,
    settings: &NodeConfig,
    byte_bounded: bool,
    slice_max_bytes: usize,
) -> Slice {
    let window = slice_window(offset, limit, logical_lines, settings);
    let start = offset - 1;
    let lines = &file_lines[start..(start + window.cap).min(file_lines.len())];
    let fit = if byte_bounded {
        lines_within(lines, offset, slice_max_bytes)
    } else {
        lines.len()
    };
    let mut numbered = number_source_lines_at(&lines[..fit], offset);
    if byte_bounded && numbered.len() > slice_max_bytes {
        let kept = numbered.floor_char_boundary(slice_max_bytes);
        let dropped = numbered.len() - kept;
        numbered.truncate(kept);
        numbered.push_str(&format!("… ({dropped} more bytes of line {offset})"));
    }
    let end = start + fit;
    let withheld = if fit < lines.len() {
        Some(Withheld {
            asked_end: window
                .clamped_from
                .map_or(start + lines.len(), |asked| start.saturating_add(asked)),
            reason: format!("stopped at the {slice_max_bytes}-byte output limit"),
        })
    } else {
        window.clamped_from.map(|requested| Withheld {
            asked_end: start.saturating_add(requested),
            reason: format!(
                "{requested} requested, clamped to {fit} lines by [node] max_slice_lines"
            ),
        })
    };
    Slice {
        numbered,
        end,
        withheld,
    }
}

/// How many leading `lines` print within `budget` bytes once numbered; at least
/// one when there is any.
fn lines_within(lines: &[&str], first_line_number: usize, budget: usize) -> usize {
    let mut used = 0;
    let fit = lines
        .iter()
        .enumerate()
        .take_while(|(i, line)| {
            let digits = (first_line_number + i).ilog10() as usize + 1;
            // number, tab, text, and the newline between rows
            used += digits + line.len() + 2;
            used <= budget + 1
        })
        .count();
    fit.max(lines.len().min(1))
}

/// Names that reach what a slice withheld, lines `shown_end + 1` to
/// `asked_end`: first the callable cut in two, then what begins in that range.
/// Only a name whose answer stays within `[node] max_slice_lines` is offered (a
/// type answers with its member list). `nodes` is sorted by start line, so what
/// begins in the range is one contiguous run.
pub(crate) fn clamped_slice_names(
    nodes: &[Node],
    shown_end: usize,
    asked_end: usize,
    settings: &NodeConfig,
) -> Vec<String> {
    let line = |value: i64| usize::try_from(value).unwrap_or(0);
    let readable = |n: &Node| {
        let span = line(n.end_line).saturating_sub(line(n.start_line)) + 1;
        is_container(n.kind) || settings.bounded_slice(span) == span
    };
    let from = nodes.partition_point(|n| line(n.start_line) <= shown_end);
    let to = nodes.partition_point(|n| line(n.start_line) <= asked_end);
    let cut = nodes[..from].iter().rfind(|n| {
        line(n.end_line) > shown_end
            && matches!(
                n.kind,
                NodeKind::Function | NodeKind::Method | NodeKind::Component | NodeKind::Route
            )
            && readable(n)
    });
    let mut names: Vec<String> = cut.map(|n| n.name.clone()).into_iter().collect();
    let begins = nodes[from..to].iter().filter(|n| readable(n));
    for name in top_symbol_names(begins, HINT_SYMBOL_CAP) {
        if names.len() < HINT_SYMBOL_CAP && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// The lines a file view serves from its first line.
struct SliceWindow {
    cap: usize,
    /// The requested line count, when `[node] max_slice_lines` cut it.
    clamped_from: Option<usize>,
}

/// Size the slice of a `logical_lines` file starting at `offset` (1-based).
/// An explicit `limit` is clamped only when that withholds a real line, so a
/// request that overshoots the end of a short file is served unchanged.
fn slice_window(
    offset: usize,
    limit: Option<i64>,
    logical_lines: usize,
    settings: &NodeConfig,
) -> SliceWindow {
    let remaining = logical_lines.saturating_sub(offset - 1);
    let large = settings.large_file_lines;
    let (cap, clamped_from) = match limit {
        None if large > 0 && remaining > large => (large, None),
        None => (FILE_MODE_MAX_LINES, None),
        Some(limit) => {
            let requested = usize::try_from(limit.max(0)).unwrap_or(usize::MAX);
            let available = requested.min(FILE_MODE_MAX_LINES).min(remaining);
            let bounded = settings.bounded_slice(available);
            if bounded < available {
                (bounded, Some(requested))
            } else {
                (requested, None)
            }
        }
    };
    SliceWindow {
        cap: cap.min(FILE_MODE_MAX_LINES),
        clamped_from,
    }
}

/// Footer of a cut slice: why it was cut, where to resume, and the names that
/// reach the withheld part without paging.
pub(crate) fn format_clamped_slice_note(
    file_path: &str,
    offset: usize,
    end: usize,
    total: usize,
    withheld: &Withheld,
    names: &[String],
) -> String {
    let by_name = if names.is_empty() {
        String::new()
    } else {
        let quote = |s: &str| serde_json::Value::from(s).to_string();
        let list: Vec<String> = names.iter().map(|name| quote(name)).collect();
        format!(
            ", or read by name with `symbols: [{}]` and `file: {}`",
            list.join(", "),
            quote(file_path)
        )
    };
    format!(
        "(lines {offset}–{end} of {total} — {}; continue with `offset: {}`{by_name})",
        withheld.reason,
        end + 1
    )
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
/// truncation cut offset, staying strictly within `max_bytes`.
pub(crate) fn truncate_batch_output_bounded(
    sections: &[(&str, String)],
    max_bytes: usize,
) -> String {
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
    if joined.len() <= max_bytes {
        return joined;
    }
    // Bounded fixed-point loop so every section whose bytes extend past the
    // exact UTF-8/newline/fence-safe cut offset is named in the footer (even
    // after 0.75 newline snapback or 320-byte footer expansion).
    let mut suffix = "\n\n... (output truncated)".to_string();
    let mut prev_count = 0usize;
    let mut plan = fenced_cut_plan(&joined, max_bytes, suffix.len());
    for _ in 0..=sections.len().min(MAX_NODE_SYMBOLS) + 1 {
        let (cut, _) = plan;
        let mut truncated_syms: Vec<&str> = Vec::new();
        for &(sym, end) in &ends {
            if end > cut && !truncated_syms.contains(&sym) {
                truncated_syms.push(sym);
            }
        }
        let next_suffix = if truncated_syms.is_empty() {
            "\n\n... (output truncated)".to_string()
        } else {
            format_omitted_suffix(
                "\n\n... (output truncated) — remaining symbols not shown in full: ",
                &truncated_syms,
                320,
            )
        };
        let next_plan = fenced_cut_plan(&joined, max_bytes, next_suffix.len());
        if truncated_syms.len() == prev_count && next_plan == plan && next_suffix == suffix {
            break;
        }
        prev_count = truncated_syms.len();
        suffix = next_suffix;
        plan = next_plan;
    }
    apply_fenced_cut_plan(&joined, max_bytes, &suffix, plan)
}

/// Join multi-symbol sections within [`MAX_OUTPUT_LENGTH`].
#[cfg(test)]
pub(crate) fn truncate_batch_output(sections: &[(&str, String)]) -> String {
    truncate_batch_output_bounded(sections, MAX_OUTPUT_LENGTH)
}

/// Measure (when `out` is `None`, zero heap allocations) or write (when `out`
/// is `Some`) an omission suffix bounded strictly to `max_bytes`. Sharing one
/// loop guarantees [`omitted_suffix_len`] and [`format_omitted_suffix`] can
/// never drift out of sync.
fn write_omitted_suffix(
    prefix: &str,
    omitted: &[&str],
    max_bytes: usize,
    mut out: Option<&mut String>,
) -> usize {
    if omitted.is_empty() || max_bytes <= prefix.len() {
        let cut = prefix.floor_char_boundary(max_bytes);
        if let Some(buf) = out {
            buf.push_str(&prefix[..cut]);
        }
        return cut;
    }
    if let Some(buf) = out.as_deref_mut() {
        buf.push_str(prefix);
    }
    let mut len = prefix.len();
    let mut shown = 0usize;
    for (idx, sym) in omitted.iter().enumerate() {
        let (sym_prefix, ellipsis) = truncated_chars_ellipsis_prefix(sym, 80);
        let display_len = sym_prefix.len() + if ellipsis { '…'.len_utf8() } else { 0 };
        let sep = if idx == 0 { "" } else { ", " };
        let remaining_after = omitted.len() - idx - 1;
        let more_reserve = if remaining_after > 0 {
            let digits = remaining_after.ilog10() as usize + 1;
            ", … (+ more)".len() + digits
        } else {
            0
        };
        if len + sep.len() + display_len + more_reserve > max_bytes {
            break;
        }
        if let Some(buf) = out.as_deref_mut() {
            buf.push_str(sep);
            buf.push_str(sym_prefix);
            if ellipsis {
                buf.push('…');
            }
        }
        len += sep.len() + display_len;
        shown += 1;
    }
    let hidden = omitted.len() - shown;
    if hidden > 0 {
        let sep = if shown > 0 { ", " } else { "" };
        let digits = hidden.ilog10() as usize + 1;
        let tail_len = sep.len() + "… (+ more)".len() + digits;
        if len + tail_len <= max_bytes {
            if let Some(buf) = out {
                buf.push_str(sep);
                let _ = write!(buf, "… (+{hidden} more)");
            }
            len += tail_len;
        }
    }
    len
}

/// Exact UTF-8 byte length that [`format_omitted_suffix`] produces, computed
/// with zero heap allocation (used on every iteration of the batch stream loop).
pub(crate) fn omitted_suffix_len(prefix: &str, omitted: &[&str], max_bytes: usize) -> usize {
    write_omitted_suffix(prefix, omitted, max_bytes, None)
}

/// Format an omission suffix (`prefix` + bounded comma-separated targets) whose
/// total length stays strictly within `max_bytes` even on adversarial target
/// strings.
pub(crate) fn format_omitted_suffix(prefix: &str, omitted: &[&str], max_bytes: usize) -> String {
    let mut out = String::with_capacity(max_bytes.min(prefix.len() + omitted.len() * 32));
    write_omitted_suffix(prefix, omitted, max_bytes, Some(&mut out));
    out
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

/// Compact locator list emitted when a symbol exceeds [`BATCH_OVERLOAD_CAP`] or
/// [`SINGLE_OVERLOAD_CAP`], avoiding unbounded disk reads and trail queries.
pub(crate) fn format_overload_locator(
    symbol: &str,
    matches: &[Node],
    cap: usize,
    search_visible: bool,
) -> String {
    let shown = matches.len().min(cap);
    let mut out = vec![
        format!(
            "**{} definitions named \"{symbol}\"** (overloaded — showing first {shown}; pin with `file#Symbol`, `file`, `line`, or exact `node.id`):",
            matches.len()
        ),
        String::new(),
    ];
    for n in matches.iter().take(shown) {
        out.push(format!(
            "- `{}` ({}) — {}:{}",
            n.name,
            n.kind.as_str(),
            n.file_path,
            n.start_line
        ));
    }
    if matches.len() > shown {
        let narrow = if search_visible {
            " or narrow with `rem_graph_search`"
        } else {
            ""
        };
        out.push(format!(
            "- … +{} more; pin with `file#Symbol`{narrow}",
            matches.len() - shown
        ));
    }
    out.join("\n")
}

/// Cut `text` safely at a UTF-8 char/newline boundary so the returned string
/// (including `suffix`) fits strictly within `max_bytes`.
pub(crate) fn cut_to_byte_budget(text: &str, max_bytes: usize, suffix: &str) -> String {
    if text.len() <= max_bytes {
        return text.to_string();
    }
    if max_bytes <= suffix.len() {
        return suffix[..suffix.floor_char_boundary(max_bytes)].to_string();
    }
    let body_budget = max_bytes - suffix.len();
    let prefix = &text[..text.floor_char_boundary(body_budget)];
    let cut = match prefix.rfind('\n') {
        Some(nl) if (nl as f64) > (body_budget as f64) * 0.75 => nl,
        _ => prefix.len(),
    };
    format!("{}{suffix}", &text[..cut])
}

const CLOSE_FENCE: &str = "\n```";

/// Plan `(cut_offset, needs_close_fence)` so `&text[..cut_offset]` + optional
/// `\n``` ` + `suffix` fits strictly within `max_bytes`, scanning the prefix
/// in a single linear pass.
fn fenced_cut_plan(text: &str, max_bytes: usize, suffix_len: usize) -> (usize, bool) {
    if text.len().saturating_add(suffix_len) <= max_bytes {
        return (text.len(), false);
    }
    if max_bytes <= suffix_len {
        return (0, false);
    }
    let fence_parity = |slice: &str| {
        slice
            .lines()
            .filter(|line| line.trim_start().starts_with("```"))
            .count()
            % 2
            == 1
    };
    let initial_budget = max_bytes - suffix_len;
    let initial_prefix = &text[..text.floor_char_boundary(initial_budget)];
    let initial_cut = match initial_prefix.rfind('\n') {
        Some(nl) if (nl as f64) > (initial_budget as f64) * 0.75 => nl,
        _ => initial_prefix.len(),
    };
    if max_bytes <= suffix_len + CLOSE_FENCE.len() {
        return if !fence_parity(&text[..initial_cut]) {
            (initial_cut, false)
        } else {
            (0, false)
        };
    }
    let fenced_budget = max_bytes - suffix_len - CLOSE_FENCE.len();
    let fenced_prefix = &text[..text.floor_char_boundary(fenced_budget)];
    let fenced_cut = match fenced_prefix.rfind('\n') {
        Some(nl) if (nl as f64) > (fenced_budget as f64) * 0.75 => nl,
        _ => fenced_prefix.len(),
    };
    // Single-pass parity: scan complete lines before `fenced_cut` once, then
    // fold only the tiny trailing window `[split..fenced_cut]` / `[split..initial_cut]`.
    let split = text[..fenced_cut].rfind('\n').map_or(0, |nl| nl + 1);
    let base_open = fence_parity(&text[..split]);
    let initial_open = base_open ^ fence_parity(&text[split..initial_cut]);
    if !initial_open {
        return (initial_cut, false);
    }
    let fenced_open = base_open ^ fence_parity(&text[split..fenced_cut]);
    (fenced_cut, fenced_open)
}

fn apply_fenced_cut_plan(
    text: &str,
    max_bytes: usize,
    suffix: &str,
    (cut, close_fence): (usize, bool),
) -> String {
    if cut == 0 && max_bytes <= suffix.len() {
        return suffix[..suffix.floor_char_boundary(max_bytes)].to_string();
    }
    if close_fence {
        format!("{}{CLOSE_FENCE}{suffix}", &text[..cut])
    } else {
        format!("{}{suffix}", &text[..cut])
    }
}

/// Like [`cut_to_byte_budget`], but closes an unclosed Markdown fenced code
/// block (```` ``` ````) before appending `suffix` so truncated code sections
/// never leave a dangling code fence. Returns `text` verbatim when
/// `text.len() <= max_bytes`.
#[cfg(test)]
pub(crate) fn cut_fenced_to_byte_budget(text: &str, max_bytes: usize, suffix: &str) -> String {
    if text.len() <= max_bytes {
        return text.to_string();
    }
    cut_fenced_with_suffix(text, max_bytes, suffix)
}

/// Cut `text` (closing any open Markdown fence) and ALWAYS append `suffix`,
/// keeping the combined output strictly within `max_bytes`. Use whenever
/// `suffix` carries mandatory omission metadata that must never be discarded
/// when `max_bytes - suffix.len() < text.len() <= max_bytes`.
pub(crate) fn cut_fenced_with_suffix(text: &str, max_bytes: usize, suffix: &str) -> String {
    let plan = fenced_cut_plan(text, max_bytes, suffix.len());
    apply_fenced_cut_plan(text, max_bytes, suffix, plan)
}

/// Extract the 1-based line number of the last numbered `<digits>\t...` line
/// inside `prefix` (scanning only the tail backwards), if present.
fn last_numbered_line_in(prefix: &str) -> Option<usize> {
    for line in prefix.rsplit('\n') {
        if let Some((num, _)) = line.split_once('\t')
            && !num.is_empty()
            && num.bytes().all(|b| b.is_ascii_digit())
            && let Ok(parsed) = num.parse::<usize>()
        {
            return Some(parsed);
        }
    }
    None
}

/// Cap a single-symbol `rem_graph_node(symbol: ...)` answer strictly within
/// `body_budget`, displaying `display_cap` in the truncation notice, closing
/// any open Markdown code fence, preserving full code bodies on trail-only
/// overflow, and emitting an exact `file` + `offset`/`limit` continuation
/// pointer when a fresh symbol body is cut mid-code.
pub(crate) fn cut_single_node_to_budget(
    rendered: &str,
    single_node: Option<&Node>,
    body_budget: usize,
    display_cap: usize,
    include_code: bool,
) -> String {
    if rendered.len() <= body_budget {
        return rendered.to_string();
    }
    if !include_code {
        let meta_suffix = format!(
            "\n\n... (output truncated at {display_cap}-byte inline cap — pass `maxChars: 0` for full metadata/trail)"
        );
        return cut_fenced_with_suffix(rendered, body_budget, &meta_suffix);
    }
    if let Some(node) = single_node
        && !is_container(node.kind)
        && node.start_line >= 1
        && node.end_line >= node.start_line
    {
        let start = node.start_line as usize;
        let end = node.end_line as usize;
        let shown_file = truncate_chars_ellipsis(&node.file_path, 120);
        let trail_suffix = format!("\n\n... (trail truncated at {display_cap}-byte inline cap)");

        // Locate the rendered numbered source block (`\n```<lang>\n<start>\t ... \n``` `)
        // strictly so a fenced code snippet inside a docstring (when no source
        // code block was emitted) never triggers `"trail truncated"` or spoofs
        // continuation line numbers.
        let open_marker = format!("\n```{}\n{start}\t", node.language.as_str());
        let code_block_bounds = rendered.rfind(&open_marker).and_then(|open_pos| {
            let nl = rendered[open_pos + 1..].find('\n')?;
            let body_start = open_pos + 1 + nl + 1;
            let close_pos = rendered[body_start..]
                .find(CLOSE_FENCE)
                .map(|rel| body_start + rel)?;
            Some((body_start, close_pos))
        });

        let Some((body_start, code_close_pos)) = code_block_bounds else {
            let meta_suffix = format!(
                "\n\n... (output truncated at {display_cap}-byte inline cap — pass `maxChars: 0` for full metadata/trail)"
            );
            return cut_fenced_with_suffix(rendered, body_budget, &meta_suffix);
        };
        let code_close_end = code_close_pos + CLOSE_FENCE.len();

        // Check FIRST whether the entire code block fits intact with the short
        // `trail_suffix`: avoids forcing a paging turn on trail-only overflow.
        if code_close_end.saturating_add(trail_suffix.len()) <= body_budget {
            let tail_budget = body_budget.saturating_sub(trail_suffix.len());
            let prefix = &rendered[..rendered.floor_char_boundary(tail_budget)];
            let cut = match prefix.rfind('\n') {
                Some(nl) if nl >= code_close_end => nl,
                _ => code_close_end,
            };
            return format!("{}{trail_suffix}", &rendered[..cut]);
        }

        let max_paging_suffix = format!(
            "\n\n... (output truncated at {display_cap}-byte inline cap — lines {start}–{end} of {end}; continue with rem_graph_node(file: \"{shown_file}\", offset: {}, limit: {end}))",
            end.saturating_add(1)
        );
        let minified_suffix = format!(
            "\n\n... (output truncated at {display_cap}-byte inline cap — pass `maxChars: 0` or Read \"{shown_file}\" directly)"
        );
        let reserve = max_paging_suffix.len().max(minified_suffix.len());
        let plan = fenced_cut_plan(rendered, body_budget, reserve);
        let (cut, _) = plan;

        let body_start = body_start.min(cut);
        if let Some(last_line) = last_numbered_line_in(&rendered[body_start..cut]) {
            let clamped = last_line.clamp(start, end);
            let split_mid_line =
                rendered.as_bytes().get(cut) != Some(&b'\n') && cut < rendered.len();
            if !split_mid_line && clamped < end {
                let next = clamped + 1;
                let rem = end - clamped;
                let suffix = format!(
                    "\n\n... (output truncated at {display_cap}-byte inline cap — lines {start}–{clamped} of {end}; continue with rem_graph_node(file: \"{shown_file}\", offset: {next}, limit: {rem}))"
                );
                return apply_fenced_cut_plan(rendered, body_budget, &suffix, plan);
            }
            if split_mid_line && clamped <= end {
                let rem = end - clamped + 1;
                let suffix = format!(
                    "\n\n... (output truncated at {display_cap}-byte inline cap — lines {start}–{clamped} of {end}; continue with rem_graph_node(file: \"{shown_file}\", offset: {clamped}, limit: {rem}))"
                );
                return apply_fenced_cut_plan(rendered, body_budget, &suffix, plan);
            }
        }
        return apply_fenced_cut_plan(rendered, body_budget, &minified_suffix, plan);
    }
    let multi_suffix = format!(
        "\n\n... (output truncated at {display_cap}-byte inline cap — pin with `file#Symbol`, pass `file` + `offset`/`limit`, or pass `maxChars: 0`)"
    );
    cut_fenced_with_suffix(rendered, body_budget, &multi_suffix)
}

/// Fit a rendered `### Business flows` section into at most `room` bytes while
/// keeping its header and closing `Whole flow:` line intact (dropping tail
/// bullets if needed), writing into a single pre-sized buffer.
pub(crate) fn fit_flow_section(section: &str, room: usize) -> Option<String> {
    if section.len() <= room {
        return Some(section.to_string());
    }
    let (header, rest) = section.split_once('\n')?;
    let (middle, footer) = match rest.rsplit_once('\n') {
        Some((m, f)) => (m, f),
        None => ("", rest),
    };
    let mut used = header.len() + 1 + footer.len();
    if used > room || middle.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(room.min(section.len()));
    out.push_str(header);
    let mut kept_middle = false;
    for line in middle.split('\n') {
        if used + 1 + line.len() > room {
            break;
        }
        used += 1 + line.len();
        out.push('\n');
        out.push_str(line);
        kept_middle = true;
    }
    if !kept_middle {
        return None;
    }
    out.push('\n');
    out.push_str(footer);
    Some(out)
}

/// A type whose `rem_graph_node` answer is a member outline instead of a body.
pub(crate) fn is_container(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Class
            | NodeKind::Interface
            | NodeKind::Struct
            | NodeKind::Union
            | NodeKind::Trait
            | NodeKind::Protocol
            | NodeKind::Enum
    )
}

pub(crate) fn top_symbol_names<'a>(
    nodes: impl IntoIterator<Item = &'a Node> + Clone,
    cap: usize,
) -> Vec<String> {
    fn push_unique(names: &mut Vec<String>, cap: usize, name: &str) {
        if names.len() < cap && !names.iter().any(|existing| existing == name) {
            names.push(name.to_string());
        }
    }
    let mut names = Vec::new();
    // Prefer primary callable/type definitions over imports, exports, constants,
    // and constructors so large-file hints suggest actionable symbols.
    for n in nodes.clone() {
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
        for n in nodes.clone() {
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

/// Drop the member rows of a large file map that `rem_graph_node` on their type
/// still shows, returning how many were dropped. A member no listed type
/// encloses stays: nothing else in the answer would name it.
fn fold_members(defs: &mut Vec<&Node>) -> usize {
    let mut types: Vec<(i64, i64)> = defs
        .iter()
        // A container answers with its member outline, an alias with its body.
        .filter(|n| is_container(n.kind) || n.kind == NodeKind::TypeAlias)
        .map(|n| (n.start_line, n.end_line))
        .collect();
    types.sort_unstable();
    // A member is enclosed exactly when the furthest end among the types
    // starting at or before it reaches its end.
    let mut reach = 0;
    for (_, end) in &mut types {
        reach = reach.max(*end);
        *end = reach;
    }
    let before = defs.len();
    defs.retain(|n| {
        let member = matches!(
            n.kind,
            NodeKind::Property | NodeKind::Field | NodeKind::EnumMember
        );
        let opened = types.partition_point(|&(start, _)| start <= n.start_line);
        !(member && opened > 0 && types[opened - 1].1 >= n.end_line)
    });
    before - defs.len()
}

/// Partition `nodes` into `(defs, imports, folded_member_count)` using the exact
/// rules of [`file_symbol_map_section`] so disk-probe pre-checks never
/// over-approximate which `TypeAlias` rows will actually render.
fn prepare_symbol_map_defs(nodes: &[Node]) -> (Vec<&Node>, Vec<&Node>, usize) {
    let (mut imports, mut defs): (Vec<&Node>, Vec<&Node>) =
        nodes.iter().partition(|n| n.kind == NodeKind::Import);
    // A file of nothing but imports lists them: there is no other row to show.
    if defs.is_empty() {
        std::mem::swap(&mut imports, &mut defs);
    }
    let folded = if defs.len() > MAP_MEMBER_FOLD_ABOVE {
        fold_members(&mut defs)
    } else {
        0
    };
    (defs, imports, folded)
}

/// Highest 1-based line number among 1-line `TypeAlias` nodes without a stored
/// signature that will appear within the first `limit` rendered symbol-map rows.
/// Returns `None` when no such alias can render, allowing callers to skip disk I/O.
pub(crate) fn renderable_one_line_type_alias_max_line(
    nodes: &[Node],
    limit: usize,
) -> Option<usize> {
    let (defs, _, _) = prepare_symbol_map_defs(nodes);
    defs.iter()
        .take(limit)
        .filter(|n| is_one_line_type_alias_without_sig(n))
        .filter_map(|n| usize::try_from(n.start_line).ok())
        .max()
}

/// Lines that contain a candidate 1-line `TypeAlias` AND are overlapped by at
/// least one other indexed node in the file (including `Import`, folded members,
/// or multi-line constructs ending on that line).
fn crowded_alias_lines<'a>(all_nodes: impl IntoIterator<Item = &'a Node>) -> HashSet<i64> {
    let all: Vec<&Node> = all_nodes.into_iter().collect();
    let alias_lines: BTreeSet<i64> = all
        .iter()
        .filter(|n| is_one_line_type_alias_without_sig(n))
        .map(|n| n.start_line)
        .collect();
    if alias_lines.is_empty() {
        return HashSet::new();
    }
    let mut counts: HashMap<i64, usize> = HashMap::with_capacity(alias_lines.len());
    for n in &all {
        let start = n.start_line;
        let end = n.end_line.max(start);
        for &line in alias_lines.range(start..=end) {
            *counts.entry(line).or_insert(0) += 1;
        }
    }
    counts
        .into_iter()
        .filter_map(|(line, count)| (count > 1).then_some(line))
        .collect()
}

pub(crate) fn file_symbol_map_section_bounded(
    nodes: &[Node],
    limit: usize,
    full_signatures: bool,
    fresh_lines: Option<&[&str]>,
    max_rows_bytes: usize,
) -> Vec<String> {
    let (defs, imports, folded) = prepare_symbol_map_defs(nodes);
    let crowded = if fresh_lines.is_some() {
        crowded_alias_lines(nodes.iter())
    } else {
        HashSet::new()
    };
    let mut lines = symbol_map_with_crowded(
        "### Symbols",
        &defs,
        limit,
        full_signatures,
        fresh_lines,
        &crowded,
        max_rows_bytes,
    );
    if folded > 0 {
        // A type name alone can match many files; `file` pins this one.
        lines.push(format!(
            "_{folded} type member{} omitted — call rem_graph_node with the enclosing type's name and `file: \"{}\"`_",
            plural(folded),
            nodes[0].file_path
        ));
    }
    if imports.is_empty() {
        return lines;
    }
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

#[cfg(test)]
pub(crate) fn file_symbol_map_section(
    nodes: &[Node],
    limit: usize,
    full_signatures: bool,
    fresh_lines: Option<&[&str]>,
) -> Vec<String> {
    file_symbol_map_section_bounded(
        nodes,
        limit,
        full_signatures,
        fresh_lines,
        MAP_ROWS_MAX_BYTES,
    )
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

/// `formatNodeDetails` (`tools.ts:3402-3430`), optionally smart-folding large
/// fresh bodies when `smart_fold` is `Some(...)`.
pub(crate) fn format_node_details_with_fold(
    node: &Node,
    code: Option<&str>,
    outline: Option<&str>,
    hint_members: &[String],
    smart_fold: Option<SmartFoldSpec>,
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
        let numbered = if let Some(spec) = smart_fold
            && let Some(folded) = format_smart_folded_code(node, code, spec)
        {
            folded
        } else if node.start_line > 0 {
            number_source_str_at(code, node.start_line as usize)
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

#[cfg(test)]
pub(crate) fn format_node_details(
    node: &Node,
    code: Option<&str>,
    outline: Option<&str>,
    hint_members: &[String],
) -> String {
    format_node_details_with_fold(node, code, outline, hint_members, None)
}

fn contains_ascii_case_insensitive(haystack: &str, needle_lower: &str) -> bool {
    let n = needle_lower.as_bytes();
    if n.is_empty() || haystack.len() < n.len() {
        return false;
    }
    haystack
        .as_bytes()
        .windows(n.len())
        .any(|w| w.eq_ignore_ascii_case(n))
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// Find the first identifier-boundary-aligned occurrence of `ident` in `haystack`.
fn find_ident_occurrence(haystack: &str, ident: &str) -> Option<usize> {
    if ident.is_empty() {
        return None;
    }
    let mut offset = 0;
    while let Some(rel) = haystack[offset..].find(ident) {
        let start = offset + rel;
        let end = start + ident.len();
        let left_ok = haystack[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !is_ident_char(c));
        let right_ok = haystack[end..]
            .chars()
            .next()
            .is_none_or(|c| !is_ident_char(c));
        if left_ok && right_ok {
            return Some(start);
        }
        let step = haystack[start..].chars().next().map_or(1, char::len_utf8);
        offset = start + step;
    }
    None
}

/// Collapse whitespace in a single pass bounded to [`MAP_SIGNATURE_MAX_CHARS`]
/// characters (O(min(|raw|, 120)) time and space), stripping trailing `;` and
/// whitespace BEFORE truncating so a 120-char alias + `;` is never truncated.
fn format_map_signature(raw: &str, strip_trailing_semicolon: bool) -> Option<String> {
    let input = if strip_trailing_semicolon {
        raw.trim_end_matches(|c: char| c == ';' || c.is_whitespace())
    } else {
        raw.trim()
    };
    if input.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(input.len().min(MAP_SIGNATURE_MAX_CHARS * 2));
    let mut chars_used = 0usize;
    let mut truncated = false;
    for word in input.split_whitespace() {
        if chars_used > 0 {
            if chars_used == MAP_SIGNATURE_MAX_CHARS {
                truncated = true;
                break;
            }
            out.push(' ');
            chars_used += 1;
        }
        for ch in word.chars() {
            if chars_used == MAP_SIGNATURE_MAX_CHARS {
                truncated = true;
                break;
            }
            out.push(ch);
            chars_used += 1;
        }
        if truncated {
            break;
        }
    }
    if truncated {
        // Replace the 120th character with `…` so total length stays == MAP_SIGNATURE_MAX_CHARS.
        out.pop();
        out.push('…');
    }
    (!out.is_empty()).then_some(out)
}

fn is_rust_char_literal_start(after_quote: &str) -> bool {
    let mut chars = after_quote.chars();
    match chars.next() {
        Some('\\') => true,
        Some(_) => chars.next() == Some('\''),
        None => false,
    }
}

/// Fail-closed extraction of a single-statement 1-line `TypeAlias` declaration
/// from a `ProvenFresh` source line. Returns `None` on SFC `<script>` tags,
/// multi-statement / minified lines, unclosed quotes, or lines where `ident`
/// does not appear on an identifier boundary.
fn top_level_alias_segment<'a>(raw_line: &'a str, ident: &str, is_rust: bool) -> Option<&'a str> {
    let trimmed = raw_line.strip_prefix('\u{FEFF}').unwrap_or(raw_line).trim();
    if trimmed.is_empty() || ident.is_empty() {
        return None;
    }
    if trimmed.starts_with('<')
        || (trimmed.contains('<')
            && (contains_ascii_case_insensitive(trimmed, "<script")
                || contains_ascii_case_insensitive(trimmed, "</script")))
    {
        return None;
    }
    let name_pos = find_ident_occurrence(trimmed, ident)?;
    let mut depth: usize = 0;
    let mut quote: Option<char> = None;
    let mut escape = false;
    for (idx, ch) in trimmed.char_indices() {
        if let Some(q) = quote {
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '`' => quote = Some(ch),
            '\'' => {
                if !is_rust || is_rust_char_literal_start(&trimmed[idx + 1..]) {
                    quote = Some('\'');
                }
            }
            '/' if depth == 0 && trimmed[idx..].starts_with("//") => {
                if idx < name_pos {
                    return None;
                }
                return Some(&trimmed[..idx]);
            }
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => {
                if idx < name_pos {
                    return None;
                }
                let rest =
                    trimmed[idx + 1..].trim_start_matches(|c: char| c == ';' || c.is_whitespace());
                if rest.is_empty() || rest.starts_with("//") || rest.starts_with("/*") {
                    return Some(&trimmed[..idx]);
                }
                return None;
            }
            _ => {}
        }
    }
    if quote.is_some() {
        return None;
    }
    Some(trimmed)
}

fn one_line_type_alias_signature(
    node: &Node,
    fresh_lines: &[&str],
    crowded_lines: &HashSet<i64>,
) -> Option<String> {
    if crowded_lines.contains(&node.start_line) {
        return None;
    }
    let idx = usize::try_from(node.start_line.checked_sub(1)?).ok()?;
    let raw_line = fresh_lines.get(idx)?;
    let segment = top_level_alias_segment(raw_line, &node.name, node.language == Language::Rust)?;
    format_map_signature(segment, true)
}

/// `symbolMap` (`tools.ts:2716-2724`), carrying inclusive line ranges (`:start-end`).
/// Stops at `limit` rows or [`MAP_ROWS_MAX_BYTES`], whichever comes first, and
/// says where the unlisted rows start; `nodes` are in line order.
#[cfg(test)]
pub(crate) fn symbol_map(
    heading: &str,
    nodes: &[&Node],
    limit: usize,
    full_signatures: bool,
    fresh_lines: Option<&[&str]>,
) -> Vec<String> {
    let crowded = if fresh_lines.is_some() {
        crowded_alias_lines(nodes.iter().copied())
    } else {
        HashSet::new()
    };
    symbol_map_with_crowded(
        heading,
        nodes,
        limit,
        full_signatures,
        fresh_lines,
        &crowded,
        MAP_ROWS_MAX_BYTES,
    )
}

fn symbol_map_with_crowded(
    heading: &str,
    nodes: &[&Node],
    limit: usize,
    full_signatures: bool,
    fresh_lines: Option<&[&str]>,
    crowded_lines: &HashSet<i64>,
    max_rows_bytes: usize,
) -> Vec<String> {
    let mut lines = vec![heading.to_string()];
    let mut bytes = 0;
    for n in nodes.iter().take(limit) {
        let sig = if let Some(s) = n.signature.as_deref() {
            (full_signatures || !matches!(n.kind, NodeKind::Function | NodeKind::Method))
                .then(|| format_map_signature(s, false))
                .flatten()
        } else if is_one_line_type_alias_without_sig(n) {
            fresh_lines.and_then(|src| one_line_type_alias_signature(n, src, crowded_lines))
        } else {
            None
        }
        .map(|shown| format!(" {shown}"))
        .unwrap_or_default();
        let loc = if n.end_line > n.start_line {
            format!(":{}-{}", n.start_line, n.end_line)
        } else {
            format!(":{}", n.start_line)
        };
        let row = format!("- `{}` ({}){} — {}", n.name, n.kind.as_str(), sig, loc);
        bytes += row.len() + 1;
        if bytes > max_rows_bytes {
            break;
        }
        lines.push(row);
    }
    let shown = lines.len() - 1;
    if let Some(next) = nodes.get(shown) {
        lines.push(format!(
            "- … +{} more, from line {}",
            nodes.len() - shown,
            next.start_line
        ));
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

    fn sym(kind: NodeKind, name: &str, lines: (i64, i64), signature: Option<&str>) -> Node {
        Node {
            id: format!("{}:{name}", kind.as_str()),
            kind,
            name: name.to_string(),
            qualified_name: name.to_string(),
            file_path: "src/a.ts".to_string(),
            language: rem_graph_core::types::Language::TypeScript,
            start_line: lines.0,
            end_line: lines.1,
            start_column: 0,
            end_column: 0,
            docstring: None,
            signature: signature.map(str::to_string),
            visibility: None,
            is_exported: false,
            is_async: false,
            is_static: false,
            is_abstract: false,
            decorators: Vec::new(),
            type_parameters: Vec::new(),
            return_type: None,
            updated_at: 0,
        }
    }

    fn functions(count: i64) -> impl Iterator<Item = Node> {
        (0..count).map(|i| {
            sym(
                NodeKind::Function,
                &format!("f{i}"),
                (100 + i, 100 + i),
                None,
            )
        })
    }

    #[test]
    fn symbol_map_caps_multibyte_signatures_at_120_chars() {
        let long = "ế".repeat(400);
        let node = sym(NodeKind::Function, "f", (1, 1), Some(&long));
        let line = symbol_map("### Symbols", &[&node], 10, true, None).remove(1);
        let shown = format!(" {}… — :1", "ế".repeat(119));
        assert_eq!(line, format!("- `f` (function){shown}"));
    }

    #[test]
    fn symbol_map_renders_one_line_type_alias_rhs_fail_closed() {
        let alias = sym(
            NodeKind::TypeAlias,
            "AssessmentFunnelResponse",
            (1, 1),
            None,
        );
        let multi = sym(NodeKind::TypeAlias, "BigUnion", (2, 4), None);
        let stored = sym(
            NodeKind::TypeAlias,
            "CSig",
            (5, 5),
            Some("typedef int CSig"),
        );
        let mut go_alias = sym(NodeKind::TypeAlias, "Event", (6, 6), None);
        go_alias.language = Language::Go;
        let mut rust_alias = sym(NodeKind::TypeAlias, "Ref", (7, 7), None);
        rust_alias.language = Language::Rust;
        let inline_obj = sym(NodeKind::TypeAlias, "Pair", (8, 8), None);
        let exact_120_body = format!("export type Exact120 = {}", "A".repeat(97));
        assert_eq!(exact_120_body.chars().count(), 120);
        let exact_120_line = format!("{exact_120_body};");
        let exact_120 = sym(NodeKind::TypeAlias, "Exact120", (9, 9), None);
        let utf8_long_line = format!("export type Utf8Alias = {}", "ế".repeat(200));
        let utf8_long = sym(NodeKind::TypeAlias, "Utf8Alias", (10, 10), None);
        let sfc_open = sym(NodeKind::TypeAlias, "Props", (11, 11), None);
        let sfc_close = sym(NodeKind::TypeAlias, "Closed", (12, 12), None);
        let trailing_stmt = sym(NodeKind::TypeAlias, "Leaked", (13, 13), None);
        let preceding_stmt = sym(NodeKind::TypeAlias, "e", (14, 14), None);
        let crowded_a = sym(NodeKind::TypeAlias, "A", (15, 15), None);
        let crowded_b = sym(NodeKind::TypeAlias, "B", (15, 15), None);
        let same_line_imp = sym(NodeKind::Import, "x", (16, 16), None);
        let alias_with_imp = sym(NodeKind::TypeAlias, "WithImp", (16, 16), None);
        let multi_fn = sym(NodeKind::Function, "f", (17, 18), None);
        let alias_after_fn = sym(NodeKind::TypeAlias, "AfterFn", (18, 18), None);
        let ts_kebab_generic = sym(NodeKind::TypeAlias, "Headers", (19, 19), None);
        let ts_quoted_semi = sym(NodeKind::TypeAlias, "QuotedSemi", (20, 20), None);
        let ts_amp_leak = sym(NodeKind::TypeAlias, "BrandedLeak", (21, 21), None);
        let ts_no_semi_comment = sym(NodeKind::TypeAlias, "NoSemi", (22, 22), None);
        let mut rust_char_const = sym(NodeKind::TypeAlias, "SemiConst", (23, 23), None);
        rust_char_const.language = Language::Rust;

        let src_lines = [
            "\u{FEFF}export type AssessmentFunnelResponse = AssessmentFunnelBlockedResponse; // note",
            "export type BigUnion =",
            "  | 'a'",
            "  | 'b';",
            "typedef int CSig;",
            "type Event = mvccpb.Event",
            "pub(in crate::foo) type Ref<'a> = &'a str;",
            "export type Pair = { a: number; b: string };",
            exact_120_line.as_str(),
            utf8_long_line.as_str(),
            "<script lang=\"ts\">type Props = string;</script>",
            "export type Closed = string;</script><template></template>",
            "export type Leaked = string; export { Leaked };",
            "reset(); export type e = string;",
            "export type A = number; export type B = string;",
            "export type WithImp = string; import { x } from './x';",
            "function f() {",
            "} export type AfterFn = string;",
            "export type Headers = Record<'content-type', string>; // note",
            "export type QuotedSemi = Foo<'a;b'>;",
            "export type BrandedLeak = Base & 'v1'; export const leak = 1;",
            "export type NoSemi = Bar // don't use; legacy",
            "pub type SemiConst = Marker<';'>;",
        ];
        let all = vec![
            alias,
            multi,
            stored,
            go_alias,
            rust_alias,
            inline_obj,
            exact_120,
            utf8_long,
            sfc_open,
            sfc_close,
            trailing_stmt,
            preceding_stmt,
            crowded_a,
            crowded_b,
            same_line_imp,
            alias_with_imp,
            multi_fn,
            alias_after_fn,
            ts_kebab_generic,
            ts_quoted_semi,
            ts_amp_leak,
            ts_no_semi_comment,
            rust_char_const,
        ];
        let map = file_symbol_map_section(&all, 200, false, Some(&src_lines)).join("\n");
        assert!(
            map.contains("- `AssessmentFunnelResponse` (type_alias) export type AssessmentFunnelResponse = AssessmentFunnelBlockedResponse — :1"),
            "{map}"
        );
        assert!(map.contains("- `BigUnion` (type_alias) — :2-4"), "{map}");
        assert!(
            map.contains("- `CSig` (type_alias) typedef int CSig — :5"),
            "{map}"
        );
        assert!(
            map.contains("- `Event` (type_alias) type Event = mvccpb.Event — :6"),
            "{map}"
        );
        assert!(
            map.contains("- `Ref` (type_alias) pub(in crate::foo) type Ref<'a> = &'a str — :7"),
            "{map}"
        );
        assert!(
            map.contains("- `Pair` (type_alias) export type Pair = { a: number; b: string } — :8"),
            "{map}"
        );
        assert!(
            map.contains(&format!("- `Exact120` (type_alias) {exact_120_body} — :9")),
            "120-char alias + semicolon must not truncate:\n{map}"
        );
        assert!(
            map.contains(&format!(
                "- `Utf8Alias` (type_alias) export type Utf8Alias = {}… — :10",
                "ế".repeat(95)
            )),
            "{map}"
        );
        assert!(
            map.contains(
                "- `Headers` (type_alias) export type Headers = Record<'content-type', string> — :19"
            ),
            "TS hyphenated single-quoted generic must not misclassify as Rust lifetime:\n{map}"
        );
        assert!(
            map.contains("- `QuotedSemi` (type_alias) export type QuotedSemi = Foo<'a;b'> — :20"),
            "{map}"
        );
        assert!(
            map.contains("- `NoSemi` (type_alias) export type NoSemi = Bar — :22"),
            "semicolon-less alias with trailing // comment must strip comment:\n{map}"
        );
        assert!(
            map.contains("- `SemiConst` (type_alias) pub type SemiConst = Marker<';'> — :23"),
            "Rust char literal containing semicolon must not truncate:\n{map}"
        );
        // Fail-closed rows must omit RHS completely.
        for (name, line) in [
            ("Props", 11),
            ("Closed", 12),
            ("Leaked", 13),
            ("e", 14),
            ("A", 15),
            ("B", 15),
            ("WithImp", 16),
            ("AfterFn", 18),
            ("BrandedLeak", 21),
        ] {
            let expected = format!("- `{name}` (type_alias) — :{line}");
            assert!(
                map.contains(&expected),
                "expected fail-closed `{expected}`:\n{map}"
            );
        }

        // Drifted / None fresh_lines omits all synthesized RHS while preserving stored signatures.
        let drifted = file_symbol_map_section(&all, 200, false, None).join("\n");
        assert!(
            drifted.contains("- `AssessmentFunnelResponse` (type_alias) — :1"),
            "{drifted}"
        );
        assert!(
            drifted.contains("- `CSig` (type_alias) typedef int CSig — :5"),
            "{drifted}"
        );
    }

    #[test]
    fn large_file_map_omits_only_members_their_type_can_still_show() {
        let mut nodes = vec![
            // Listed before its container: a one-line type ties on start line.
            sym(NodeKind::Property, "oneLiner", (1, 1), None),
            sym(NodeKind::Interface, "Tiny", (1, 1), None),
            sym(NodeKind::Interface, "Props", (2, 9), None),
            sym(NodeKind::Property, "title", (3, 3), None),
            sym(NodeKind::Field, "count", (4, 4), None),
            sym(NodeKind::Enum, "Color", (10, 13), None),
            sym(NodeKind::EnumMember, "Red", (11, 11), None),
            sym(NodeKind::TypeAlias, "Shape", (14, 16), None),
            sym(NodeKind::Property, "area", (15, 15), None),
            // No listed type encloses this one: omitting it would lose it.
            sym(NodeKind::Field, "orphan", (50, 50), None),
            // Past a nested type's end but still inside the outer one.
            sym(NodeKind::Class, "Outer", (60, 80), None),
            sym(NodeKind::Enum, "Inner", (61, 63), None),
            sym(NodeKind::Field, "afterInner", (70, 70), None),
        ];
        nodes.extend(functions(11));
        let map = file_symbol_map_section(&nodes, 2000, false, None).join("\n");
        for hidden in ["oneLiner", "title", "count", "Red", "area", "afterInner"] {
            assert!(!map.contains(&format!("`{hidden}`")), "{hidden}: {map}");
        }
        for shown in [
            "Tiny", "Props", "Color", "Shape", "orphan", "Outer", "Inner", "f10",
        ] {
            assert!(map.contains(&format!("`{shown}`")), "{shown}: {map}");
        }
        assert!(
            map.contains("_6 type members omitted — call rem_graph_node with the enclosing type's name and `file: \"src/a.ts\"`_"),
            "{map}"
        );
    }

    #[test]
    fn small_and_member_only_maps_list_every_member() {
        let mut small = vec![
            sym(NodeKind::Interface, "Props", (1, 30), None),
            sym(NodeKind::Property, "title", (2, 2), None),
        ];
        small.extend(functions(18));
        assert_eq!(small.len(), 20);
        let map = file_symbol_map_section(&small, 2000, false, None).join("\n");
        assert!(map.contains("`title`") && !map.contains("omitted"), "{map}");

        let member_only: Vec<Node> = (1..=25)
            .map(|i| sym(NodeKind::Property, &format!("p{i}"), (i, i), None))
            .collect();
        let map = file_symbol_map_section(&member_only, 2000, false, None).join("\n");
        assert!(map.contains("`p25`") && !map.contains("omitted"), "{map}");
    }

    fn imports(count: i64) -> impl Iterator<Item = Node> {
        (1..=count).map(|i| sym(NodeKind::Import, &format!("i{i}"), (i, i), None))
    }

    #[test]
    fn imports_do_not_count_toward_the_fold_threshold() {
        let mut nodes: Vec<Node> = imports(25).collect();
        nodes.push(sym(NodeKind::Interface, "Props", (30, 40), None));
        nodes.push(sym(NodeKind::Property, "title", (31, 31), None));
        nodes.extend(functions(18));
        let map = file_symbol_map_section(&nodes, 2000, false, None).join("\n");
        assert!(map.contains("`title`"), "{map}");

        // One more definition crosses the threshold.
        nodes.push(sym(NodeKind::Function, "last", (200, 200), None));
        let map = file_symbol_map_section(&nodes, 2000, false, None).join("\n");
        assert!(!map.contains("`title`"), "{map}");
        assert!(map.contains("_1 type member omitted"), "{map}");
    }

    #[test]
    fn import_only_map_lists_its_imports() {
        let nodes: Vec<Node> = imports(25).collect();
        let map = file_symbol_map_section(&nodes, 2000, false, None).join("\n");
        assert!(map.contains("`i25`") && !map.contains("omitted"), "{map}");
    }

    #[test]
    fn symbol_map_stops_at_its_byte_bound_and_says_where_to_resume() {
        let long = "x".repeat(200);
        let nodes: Vec<Node> = (1..=2000)
            .map(|i| sym(NodeKind::Function, &format!("f{i}"), (i, i), Some(&long)))
            .collect();
        let refs: Vec<&Node> = nodes.iter().collect();
        let mut lines = symbol_map("### Symbols", &refs, 2000, true, None);
        let tail = lines.pop().unwrap();
        let rows = &lines[1..];
        let bytes: usize = rows.iter().map(|row| row.len() + 1).sum();
        assert!(bytes <= MAP_ROWS_MAX_BYTES, "{bytes}");
        assert!(bytes + rows[0].len() * 2 > MAP_ROWS_MAX_BYTES, "{bytes}");
        let shown = rows.len();
        assert_eq!(
            tail,
            format!("- … +{} more, from line {}", 2000 - shown, shown + 1)
        );
    }

    #[test]
    fn omitted_suffix_len_matches_format_omitted_suffix_across_utf8_and_caps() {
        let long_ascii = "a".repeat(120);
        let long_utf8 = "đ".repeat(95);
        let cases: &[(&str, &[&str], usize)] = &[
            ("\n\n... (output truncated — ", &[], 359),
            ("\n\n... (output truncated — ", &["foo", "bar"], 359),
            (
                "\n\n... (output truncated — ",
                &[long_ascii.as_str(), long_utf8.as_str(), "z"],
                180,
            ),
            ("\n\n... (output truncated — ", &["foo"], 10),
            // Tight cap where `prefix.len() < cap < prefix.len() + "… (+1 more)".len()`
            ("\n\n... (output truncated — ", &["longer_sym"], 35),
        ];
        for &(prefix, omitted, cap) in cases {
            let rendered = format_omitted_suffix(prefix, omitted, cap);
            assert_eq!(
                omitted_suffix_len(prefix, omitted, cap),
                rendered.len(),
                "cap={cap} rendered={rendered:?}"
            );
            assert!(rendered.len() <= cap, "cap={cap} len={}", rendered.len());
        }
        // Single-pass fenced cut closes open fence cleanly within byte budget.
        let fenced = format!("## f\n```rust\n{}\n```", "let x = 1;\n".repeat(40));
        let cut = cut_fenced_to_byte_budget(&fenced, 140, "\n\n... (cut)");
        assert!(cut.len() <= 140, "len={}", cut.len());
        assert_eq!(
            cut.lines()
                .filter(|l| l.trim_start().starts_with("```"))
                .count()
                % 2,
            0,
            "fences must stay balanced: {cut}"
        );
        // Fixed-point batch truncation lists sections clipped by footer/newline snapback:
        // S1 ends at 9,581 (> 9,600 - suffix) so snapback cuts at 9,100, clipping S1 and omitting S2.
        let s1 = format!("{}\n{}", "a".repeat(9_100), "b".repeat(480));
        let s2 = "c".repeat(500);
        let out = truncate_batch_output_bounded(&[("S1", s1), ("S2", s2)], 9_600);
        assert!(out.len() <= 9_600, "len={}", out.len());
        assert!(
            out.contains("remaining symbols not shown in full: S1, S2"),
            "both clipped S1 and omitted S2 must be named in footer: {}",
            &out[out.len().saturating_sub(200)..]
        );
    }

    fn make_fn_node(name: &str, file: &str, start: i64, end: i64) -> Node {
        Node {
            id: format!("fn:{file}:{name}"),
            kind: NodeKind::Function,
            name: name.to_string(),
            qualified_name: name.to_string(),
            file_path: file.to_string(),
            language: Language::TypeScript,
            start_line: start,
            end_line: end,
            start_column: 0,
            end_column: 0,
            docstring: None,
            signature: Some(format!("export function {name}()")),
            is_exported: true,
            is_async: false,
            is_static: false,
            is_abstract: false,
            decorators: Vec::new(),
            type_parameters: Vec::new(),
            return_type: None,
            visibility: None,
            updated_at: 0,
        }
    }

    #[test]
    fn smart_fold_folds_large_and_minified_bodies_and_preserves_exact_line_numbers() {
        let spec = SmartFoldSpec::for_batch_budget(BATCH_MAX_CHARS);

        // <= 120 lines and <= 4.8 KB returns None (rendered verbatim).
        let short_code: String = (1..=120)
            .map(|i| format!("  const v{i} = {i};"))
            .collect::<Vec<_>>()
            .join("\n");
        let short_node = make_fn_node("shortFn", "src/a.ts", 10, 129);
        assert!(format_smart_folded_code(&short_node, &short_code, spec).is_none());

        // 180 lines folds to numbered head + exact L-range marker + numbered tail.
        let long_code: String = (1..=180)
            .map(|i| format!("  const line{i} = {i};"))
            .collect::<Vec<_>>()
            .join("\n");
        let long_node = make_fn_node("checkoutHandler", "src/checkout.ts", 20, 199);
        let folded = format_smart_folded_code(&long_node, &long_code, spec)
            .expect("180-line body must smart-fold");
        assert!(folded.starts_with("20\t  const line1 = 1;"), "{folded}");
        assert!(folded.contains("64\t  const line45 = 45;"), "{folded}");
        assert!(
            folded.contains("115 lines omitted: L65–L179; call rem_graph_node(symbol: \"src/checkout.ts#checkoutHandler\") or file: \"src/checkout.ts\", offset: 65, limit: 115 for full body"),
            "{folded}"
        );
        assert!(folded.contains("180\t  const line161 = 161;"), "{folded}");
        assert!(folded.ends_with("199\t  const line180 = 180;"), "{folded}");
        assert!(folded.len() < 3_000, "folded len={}", folded.len());

        // Single giant UTF-8 minified line (> 4.8 KB) clips safely on UTF-8 boundary
        // and recommends `maxChars: 0` (never looping on the same 9.6K cap).
        let minified = format!("export const x = \"{}\";", "é".repeat(3_000));
        let min_node = make_fn_node("minFn", "src/min.ts", 1, 1);
        let min_folded = format_smart_folded_code(&min_node, &minified, spec)
            .expect("wide 1-line body must smart-fold");
        assert!(min_folded.contains("… (+"), "{min_folded}");
        assert!(
            min_folded.contains("maxChars: 0"),
            "minified fold must suggest maxChars: 0: {min_folded}"
        );
        assert!(min_folded.len() < 2_400, "len={}", min_folded.len());
    }

    #[test]
    fn cut_single_node_to_budget_closes_fence_and_emits_exact_line_continuation() {
        let node = make_fn_node("megaHandler", "src/mega.ts", 10, 409);
        let code: String = (1..=400)
            .map(|i| format!("  const step_{i} = computeValue({i}, \"padding_text\");"))
            .collect::<Vec<_>>()
            .join("\n");
        let rendered = format_node_details_with_fold(&node, Some(&code), None, &[], None);
        assert!(rendered.len() > 9_600);

        let cut = cut_single_node_to_budget(&rendered, Some(&node), 9_600, 9_600, true);
        assert!(cut.len() <= 9_600, "len={}", cut.len());
        assert_eq!(
            cut.lines()
                .filter(|l| l.trim_start().starts_with("```"))
                .count()
                % 2,
            0,
            "single-node cut must close its code fence"
        );
        assert!(
            cut.contains("truncated at 9600-byte inline cap — lines 10–")
                && cut.contains("continue with rem_graph_node(file: \"src/mega.ts\", offset: "),
            "must emit exact file/offset/limit continuation:\n{}",
            &cut[cut.len().saturating_sub(300)..]
        );

        // Trail-only overflow preserves the ENTIRE code block intact without forcing paging.
        let small_node = make_fn_node("trailHeavy", "src/t.ts", 1, 5);
        let body_only = format_node_details_with_fold(
            &small_node,
            Some("fn a() {\n  1\n  2\n  3\n}"),
            None,
            &[],
            None,
        );
        let with_big_trail = format!(
            "{body_only}\n\n### Trail\n**Called by ←** {}",
            "src/c.ts: f:1; ".repeat(60)
        );
        let trail_budget = body_only.len() + 80;
        let trail_cut = cut_single_node_to_budget(
            &with_big_trail,
            Some(&small_node),
            trail_budget,
            9_600,
            true,
        );
        assert!(trail_cut.len() <= trail_budget, "len={}", trail_cut.len());
        assert!(
            trail_cut.contains("5\t}")
                && trail_cut.contains("trail truncated at 9600-byte inline cap")
                && !trail_cut.contains("continue with rem_graph_node"),
            "trail-only overflow must preserve full code body:\n{trail_cut}"
        );

        // Docstring with an odd code fence and `<digits>\t` must not break mid-code continuation.
        let mut odd_doc = make_fn_node("docFn", "src/doc.ts", 10, 409);
        odd_doc.docstring = Some("```example\n999\tfake\n".to_string());
        let doc_rendered = format_node_details_with_fold(&odd_doc, Some(&code), None, &[], None);
        let doc_cut = cut_single_node_to_budget(&doc_rendered, Some(&odd_doc), 9_600, 9_600, true);
        assert!(doc_cut.len() <= 9_600);
        assert!(
            doc_cut.contains("continue with rem_graph_node(file: \"src/doc.ts\", offset: ")
                && !doc_cut.contains("offset: 999")
                && !doc_cut.contains("trail truncated"),
            "docstring fence/tab must not misclassify code truncation:\n{}",
            &doc_cut[doc_cut.len().saturating_sub(260)..]
        );

        // Split final line (`clamped == end`) still offers `offset: end, limit: 1`.
        let one_line = make_fn_node("wideLast", "src/w.ts", 42, 42);
        let wide_src = format!("const x = \"{}\";", "z".repeat(4_000));
        let wide_rendered =
            format_node_details_with_fold(&one_line, Some(&wide_src), None, &[], None);
        let wide_cut =
            cut_single_node_to_budget(&wide_rendered, Some(&one_line), 2_000, 2_000, true);
        assert!(wide_cut.len() <= 2_000);
        assert!(
            wide_cut.contains("offset: 42, limit: 1"),
            "split final line must emit offset: 42, limit: 1:\n{}",
            &wide_cut[wide_cut.len().saturating_sub(240)..]
        );

        // `includeCode: false` overflow emits clean metadata truncation notice (no `Read` fallback).
        let meta_big = format!("## m (function)\n\n### Trail\n{}", "a:1; ".repeat(600));
        let meta_cut = cut_single_node_to_budget(&meta_big, Some(&node), 2_000, 2_000, false);
        assert!(meta_cut.len() <= 2_000);
        assert!(
            meta_cut.contains("pass `maxChars: 0` for full metadata/trail"),
            "{meta_cut}"
        );

        // Docstring fenced example with NO emitted source code block (`code == None`,
        // e.g. missing file on disk) must NOT misclassify as `"trail truncated"`.
        let mut doc_only_node = make_fn_node("missingSrc", "src/gone.ts", 10, 40);
        doc_only_node.docstring = Some("```ts\nconst x = 1;\n```".to_string());
        let doc_only_rendered = format!(
            "{}\n\n### Trail\n**Called by ←** {}",
            format_node_details_with_fold(&doc_only_node, None, None, &[], None),
            "src/c.ts: caller:1; ".repeat(140)
        );
        let doc_only_cut =
            cut_single_node_to_budget(&doc_only_rendered, Some(&doc_only_node), 2_000, 2_000, true);
        assert!(doc_only_cut.len() <= 2_000, "len={}", doc_only_cut.len());
        assert!(
            doc_only_cut.contains("pass `maxChars: 0` for full metadata/trail")
                && !doc_only_cut.contains("trail truncated"),
            "docstring fence without source block must not emit trail-truncated:\n{doc_only_cut}"
        );
    }
}
