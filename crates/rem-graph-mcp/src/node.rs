//! Pure rendering, truncation, and formatting helpers for `rem_graph_node`.

use std::collections::{BTreeSet, HashMap, HashSet};

use rem_graph_core::config::NodeConfig;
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

/// Bytes of rows a symbol map prints. The rest of [`MAX_OUTPUT_LENGTH`] is left
/// for the header, notes and guidance around them.
const MAP_ROWS_MAX_BYTES: usize = MAX_OUTPUT_LENGTH - 5_000;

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

/// Streaming byte budget for batched `rem_graph_node(symbols: [...])` output,
/// matching `explore_budget.rs`'s large-repo ceiling while cutting target-cleanly.
pub(crate) const BATCH_MAX_CHARS: usize = 24_000;

/// Maximum member names suggested in a container outline or large-file hint.
pub(crate) const HINT_SYMBOL_CAP: usize = 3;

/// `MAX_OUTPUT_LENGTH` (`tools.ts` constant) shared by single and batch truncation.
pub(crate) const MAX_OUTPUT_LENGTH: usize = 50_000;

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

/// Bytes of numbered lines one file view prints. The rest of
/// [`MAX_OUTPUT_LENGTH`] is left for the header and footer.
const SLICE_MAX_BYTES: usize = MAX_OUTPUT_LENGTH - 5_000;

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
/// count and, when `byte_bounded`, at most [`SLICE_MAX_BYTES`]. A first line
/// that alone exceeds the bytes is cut, so paging always advances.
pub(crate) fn serve_slice(
    file_lines: &[&str],
    offset: usize,
    limit: Option<i64>,
    logical_lines: usize,
    settings: &NodeConfig,
    byte_bounded: bool,
) -> Slice {
    let window = slice_window(offset, limit, logical_lines, settings);
    let start = offset - 1;
    let lines = &file_lines[start..(start + window.cap).min(file_lines.len())];
    let fit = if byte_bounded {
        lines_within(lines, offset, SLICE_MAX_BYTES)
    } else {
        lines.len()
    };
    let mut numbered = number_source_lines_at(&lines[..fit], offset);
    if byte_bounded && numbered.len() > SLICE_MAX_BYTES {
        let kept = numbered.floor_char_boundary(SLICE_MAX_BYTES);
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
            reason: format!("stopped at the {SLICE_MAX_BYTES}-byte output limit"),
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

/// Compact locator list emitted when a symbol exceeds [`BATCH_OVERLOAD_CAP`] or
/// [`SINGLE_OVERLOAD_CAP`], avoiding unbounded disk reads and trail queries.
pub(crate) fn format_overload_locator(symbol: &str, matches: &[Node], cap: usize) -> String {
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
        out.push(format!(
            "- … +{} more; pin with `file#Symbol` or narrow with `rem_graph_search`",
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

pub(crate) fn file_symbol_map_section(
    nodes: &[Node],
    limit: usize,
    full_signatures: bool,
    fresh_lines: Option<&[&str]>,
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
    )
}

fn symbol_map_with_crowded(
    heading: &str,
    nodes: &[&Node],
    limit: usize,
    full_signatures: bool,
    fresh_lines: Option<&[&str]>,
    crowded_lines: &HashSet<i64>,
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
        if bytes > MAP_ROWS_MAX_BYTES {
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
}
