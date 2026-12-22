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

/// Returns true when `slice` starts with a Rust `#[cfg(...)]` attribute that
/// gates test-only code (`#[cfg(test)]`, `#[cfg(all(..., test, ...))]`, or
/// `#[cfg(any(..., test, ...))]`), while rejecting `#[cfg(not(test))]` and
/// `#[cfg(all(..., not(test)))]`.
fn is_cfg_test_attr(slice: &str) -> bool {
    let Some(after_hash) = slice.strip_prefix("#[") else {
        return false;
    };
    let Some(after_cfg) = after_hash.trim_start().strip_prefix("cfg(") else {
        return false;
    };
    let bytes = after_cfg.as_bytes();
    let mut depth = 1usize;
    let mut in_str = false;
    let mut i = 0usize;
    let mut close_pos = None;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if b == b'\\' {
                i = (i + 2).min(bytes.len());
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    close_pos = Some(i);
                    break;
                }
            }
            _ => {}
        }
        i += 1;
    }
    let Some(end) = close_pos else {
        return false;
    };
    let inner = after_cfg[..end].trim();
    if inner == "test" {
        return true;
    }
    let list_body = inner
        .strip_prefix("all(")
        .or_else(|| inner.strip_prefix("any("))
        .and_then(|s| s.strip_suffix(')'));
    let Some(body) = list_body else {
        return false;
    };
    let mut arg_start = 0usize;
    let mut pdepth = 0usize;
    let mut instr = false;
    let bbytes = body.as_bytes();
    let mut k = 0usize;
    while k < bbytes.len() {
        let b = bbytes[k];
        if instr {
            if b == b'\\' {
                k = (k + 2).min(bbytes.len());
                continue;
            }
            if b == b'"' {
                instr = false;
            }
            k += 1;
            continue;
        }
        match b {
            b'"' => instr = true,
            b'(' => pdepth += 1,
            b')' => pdepth = pdepth.saturating_sub(1),
            b',' if pdepth == 0 => {
                if body[arg_start..k].trim() == "test" {
                    return true;
                }
                arg_start = k + 1;
            }
            _ => {}
        }
        k += 1;
    }
    body[arg_start..].trim() == "test"
}

/// Collect sorted, disjoint 1-based `(start_line, end_line)` spans for inline
/// `#[cfg(test)]` / `#[cfg(all(..., test))]` / `#[cfg(any(..., test))]` block
/// items (`mod tests { ... }`, `#[cfg(test)] fn helper() { ... }`) in a Rust
/// source file.
///
/// Uses a single-pass `O(n)` lexical scan ignoring comments, strings, raw
/// strings, and char literals so that:
/// - `#[cfg(test)] use ...;` or `#[cfg(test)] mod external;` at the top of a
///   file never poisons subsequent production code (e.g. `tokio/fs/file.rs`).
/// - Interleaved `#[cfg(test)] mod locate_tests { ... }` blocks only cover
///   their own brace-balanced span (e.g. `rem-graph-embed/src/lib.rs`).
fn rust_cfg_test_spans(file_path: &str, content: Option<&str>) -> Vec<(i64, i64)> {
    if !file_path.ends_with(".rs") {
        return Vec::new();
    }
    let Some(text) = content else {
        return Vec::new();
    };
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut line: i64 = 1;
    let mut spans: Vec<(i64, i64)> = Vec::new();
    let mut pending_attr_line: Option<i64> = None;
    let mut attr_bracket_depth: usize = 0;
    let mut active_span: Option<(i64, usize)> = None;

    let is_ident_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_';

    while i < len {
        let b = bytes[i];
        if b == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        // Line comment `// ...`
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Nested block comment `/* ... */`
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let mut depth = 1usize;
            i += 2;
            while i < len && depth > 0 {
                if bytes[i] == b'\n' {
                    line += 1;
                    i += 1;
                } else if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        // Raw string literal `r#"..."#` / `br#"..."#` / `cr#"..."#`
        if b == b'r' {
            let raw_prefix_ok = i == 0
                || !is_ident_byte(bytes[i - 1])
                || (matches!(bytes[i - 1], b'b' | b'c') && (i < 2 || !is_ident_byte(bytes[i - 2])));
            if raw_prefix_ok {
                let mut j = i + 1;
                while j < len && bytes[j] == b'#' {
                    j += 1;
                }
                if j < len && bytes[j] == b'"' {
                    let hashes = j - (i + 1);
                    i = j + 1;
                    while i < len {
                        if bytes[i] == b'\n' {
                            line += 1;
                            i += 1;
                        } else if bytes[i] == b'"' {
                            let mut h = 0usize;
                            while h < hashes && i + 1 + h < len && bytes[i + 1 + h] == b'#' {
                                h += 1;
                            }
                            if h == hashes {
                                i += 1 + hashes;
                                break;
                            }
                            i += 1;
                        } else {
                            i += 1;
                        }
                    }
                    continue;
                }
            }
        }
        // Normal string literal `"..."`
        if b == b'"' {
            i += 1;
            while i < len {
                match bytes[i] {
                    b'\\' => {
                        if i + 1 < len && bytes[i + 1] == b'\n' {
                            line += 1;
                        }
                        i = (i + 2).min(len);
                    }
                    b'\n' => {
                        line += 1;
                        i += 1;
                    }
                    b'"' => {
                        i += 1;
                        break;
                    }
                    _ => i += 1,
                }
            }
            continue;
        }
        // Char literal vs lifetime (`'a` / `'static`)
        if b == b'\'' {
            if i + 1 < len && bytes[i + 1] == b'\\' {
                // Skip `'\` plus the escaped byte (e.g. `'\''`, `'\\'`) before
                // scanning for the closing `'`.
                let mut j = (i + 3).min(len);
                while j < len && bytes[j] != b'\n' {
                    if bytes[j] == b'\'' {
                        i = j + 1;
                        break;
                    }
                    j += 1;
                }
                if i < j {
                    i += 1;
                }
                continue;
            } else if i + 2 < len && bytes[i + 1] != b'\n' && bytes[i + 2] == b'\'' {
                i += 3;
                continue;
            } else if i + 1 < len
                && bytes[i + 1] >= 0x80
                && let Some(ch) = text[i + 1..].chars().next()
                && bytes.get(i + 1 + ch.len_utf8()) == Some(&b'\'')
            {
                i += 1 + ch.len_utf8() + 1;
                continue;
            }
            i += 1;
            continue;
        }

        if let Some((start_line, ref mut brace_depth)) = active_span {
            if b == b'{' {
                *brace_depth += 1;
            } else if b == b'}' {
                *brace_depth -= 1;
                if *brace_depth == 0 {
                    spans.push((start_line, line));
                    active_span = None;
                }
            }
            i += 1;
            continue;
        }

        if pending_attr_line.is_none() && b == b'#' && is_cfg_test_attr(&text[i..]) {
            pending_attr_line = Some(line);
            attr_bracket_depth = 1;
            i += 2; // consume `#[`
            continue;
        }

        if let Some(attr_line) = pending_attr_line {
            match b {
                b'[' => attr_bracket_depth += 1,
                b']' => attr_bracket_depth = attr_bracket_depth.saturating_sub(1),
                b';' if attr_bracket_depth == 0 => {
                    pending_attr_line = None;
                }
                b'{' if attr_bracket_depth == 0 => {
                    active_span = Some((attr_line, 1));
                    pending_attr_line = None;
                }
                _ => {}
            }
        }
        i += 1;
    }

    if let Some((start_line, _)) = active_span {
        spans.push((start_line, line));
    }
    spans
}

fn line_in_spans(line: i64, spans: &[(i64, i64)]) -> bool {
    let idx = spans.partition_point(|&(_, end)| end < line);
    spans
        .get(idx)
        .is_some_and(|&(start, end)| line >= start && line <= end)
}

fn is_inline_test_symbol(node: &Node, cfg_test_spans: &[(i64, i64)]) -> bool {
    is_test_file(&node.file_path)
        || line_in_spans(node.start_line, cfg_test_spans)
        || node.name.starts_with("test_")
        || node
            .decorators
            .iter()
            .any(|d| d.to_ascii_lowercase().contains("test"))
}

fn is_primary_skeleton_kind(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Function
            | NodeKind::Method
            | NodeKind::Class
            | NodeKind::Struct
            | NodeKind::Interface
            | NodeKind::Trait
            | NodeKind::Protocol
            | NodeKind::Enum
            | NodeKind::Component
            | NodeKind::Route
            | NodeKind::TypeAlias
            | NodeKind::Union
    )
}

impl RemGraphEngine {
    /// Lazily compute and cache inline `#[cfg(test)]` spans for a single `.rs`
    /// file so files omitted past `max_chars` or hint selection are never read
    /// from disk, SHA-256 hashed, or lexically scanned.
    fn cfg_test_spans_cached<'c>(
        &self,
        cache: &'c mut HashMap<String, Vec<(i64, i64)>>,
        file_path: &str,
    ) -> &'c [(i64, i64)] {
        if !cache.contains_key(file_path) {
            let val = if file_path.ends_with(".rs") {
                let probe = self.project_source(file_path);
                rust_cfg_test_spans(file_path, probe.content.as_deref())
            } else {
                Vec::new()
            };
            cache.insert(file_path.to_string(), val);
        }
        cache.get(file_path).map(Vec::as_slice).unwrap_or(&[])
    }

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
        const SKELETON_SYMBOLS_PER_FILE: usize = 12;
        self.render_explore_skeleton_with_options(
            sections,
            subgraph,
            file_order,
            max_chars,
            SKELETON_SYMBOLS_PER_FILE,
            0,
        )
    }

    /// Parameterized skeleton renderer shared with `explore_dir` so directory
    /// exploration can adapt the per-file symbol cap and reserve room for
    /// pre-capped `extra_omitted_files` without duplicating skeleton logic.
    pub(super) fn render_explore_skeleton_with_options(
        &self,
        sections: SkeletonSections<'_>,
        subgraph: &ExploreSubgraph,
        file_order: &[&String],
        max_chars: usize,
        per_file_cap: usize,
        extra_omitted_files: usize,
    ) -> String {
        const SKELETON_SIG_MAX_CHARS: usize = 120;
        let per_file_cap = per_file_cap.max(1);

        // O(|V|) single pass grouping symbols by file path.
        let mut by_file: HashMap<&str, Vec<&Node>> = HashMap::new();
        for n in &subgraph.nodes {
            if !matches!(n.kind, NodeKind::File | NodeKind::Import | NodeKind::Export) {
                by_file.entry(n.file_path.as_str()).or_default().push(n);
            }
        }

        // Lazy cache of inline `#[cfg(test)]` spans — populated on demand only
        // for files actually inspected for hints or rendered before `max_chars`.
        let mut cfg_test_spans: HashMap<String, Vec<(i64, i64)>> = HashMap::new();

        let batch = if self.hints.node {
            let hint_symbols =
                self.skeleton_hint_symbols(subgraph, &by_file, file_order, &mut cfg_test_spans, 4);
            let hint_list = if hint_symbols.is_empty() {
                "...".to_string()
            } else {
                hint_symbols
                    .iter()
                    .map(|s| serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\"")))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            format!("`rem_graph_node(symbols: [{hint_list}])` for symbol bodies, or ")
        } else {
            String::new()
        };
        let hint = format!(
            "> Skeleton view (source omitted). Call {batch}`rem_graph_explore(..., mode: \"full\")` (CLI `--full`) for full source."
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
            let mut files_omitted = extra_omitted_files;
            for (idx, file_path) in file_order.iter().enumerate() {
                let remaining_after = file_order
                    .len()
                    .saturating_sub(idx + 1)
                    .saturating_add(extra_omitted_files);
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
                let file_cfg_spans = self.cfg_test_spans_cached(&mut cfg_test_spans, file_path);
                let file_nodes = by_file
                    .get(file_path.as_str())
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let (symbol_lines, extra_syms) = format_skeleton_file_symbols(
                    subgraph,
                    file_nodes,
                    file_cfg_spans,
                    per_file_cap,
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

                files_omitted = (file_order.len() - idx).saturating_add(extra_omitted_files);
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
        // Guarantee the `> Skeleton view...` tail is never sliced mid-sentence
        // on UTF-8 boundaries.
        if out.len() + 2 + hint.len() <= max_chars {
            out.push_str("\n\n");
            out.push_str(&hint);
        } else if hint.len() + 2 <= max_chars {
            let prefix_limit = max_chars.saturating_sub(hint.len() + 2);
            out = trim_to_line_or_char_boundary(&out, prefix_limit);
            if out.is_empty() {
                out = hint;
            } else {
                out.push_str("\n\n");
                out.push_str(&hint);
            }
        } else if hint.len() <= max_chars {
            out = hint;
        }
        if out.len() > max_chars {
            out.truncate(out.floor_char_boundary(max_chars));
        }
        out
    }

    fn skeleton_hint_symbols<'a>(
        &self,
        subgraph: &'a ExploreSubgraph,
        by_file: &HashMap<&str, Vec<&'a Node>>,
        file_order: &[&String],
        cfg_test_spans: &mut HashMap<String, Vec<(i64, i64)>>,
        cap: usize,
    ) -> Vec<String> {
        let candidate_goal = cap.saturating_mul(2);
        let file_rank: HashMap<&str, usize> = file_order
            .iter()
            .enumerate()
            .map(|(idx, path)| (path.as_str(), idx))
            .collect();
        let rank_of = |path: &str| file_rank.get(path).copied().unwrap_or(usize::MAX);

        let is_eligible_kind = |n: &Node| {
            !matches!(
                n.kind,
                NodeKind::File | NodeKind::Import | NodeKind::Export | NodeKind::Parameter
            ) && n.name != "constructor"
        };

        // Two-pass name diversification: pass 1 admits at most one highest-ranked
        // definition per distinct symbol name so overloaded names (e.g. 6
        // `Sender::send` definitions) cannot crowd out companion symbols (e.g.
        // `reserve`) or push the #1-ranked file out of the Turn-2 batch hint.
        // Remaining overloads are queued in `overflow` and appended in rank order
        // if fewer than `candidate_goal` distinct names exist.
        let mut candidates: Vec<&'a Node> = Vec::with_capacity(candidate_goal);
        let mut overflow: Vec<&'a Node> = Vec::new();
        let mut seen_ids: HashSet<&'a str> = HashSet::new();
        let mut seen_names: HashSet<&'a str> = HashSet::new();

        let admit = |candidates: &mut Vec<&'a Node>,
                     overflow: &mut Vec<&'a Node>,
                     seen_ids: &mut HashSet<&'a str>,
                     seen_names: &mut HashSet<&'a str>,
                     cfg_test_spans: &mut HashMap<String, Vec<(i64, i64)>>,
                     n: &'a Node,
                     allow_test: bool| {
            if !is_eligible_kind(n) || !seen_ids.insert(n.id.as_str()) {
                return;
            }
            if !allow_test {
                let spans = self.cfg_test_spans_cached(cfg_test_spans, &n.file_path);
                if is_inline_test_symbol(n, spans) {
                    return;
                }
            }
            if seen_names.insert(n.name.as_str()) {
                candidates.push(n);
            } else if overflow.len() < candidate_goal {
                overflow.push(n);
            }
        };

        // 1. Exact targets ordered by `file_order` rank (stable tie-break on discovery order).
        let mut ranked_exact: Vec<(usize, usize, &'a Node)> = subgraph
            .exact_ids
            .iter()
            .enumerate()
            .filter_map(|(i, id)| subgraph.node(id).map(|n| (rank_of(&n.file_path), i, n)))
            .collect();
        ranked_exact.sort_by_key(|&(rank, idx, _)| (rank, idx));
        for (_, _, n) in ranked_exact {
            if candidates.len() >= candidate_goal {
                break;
            }
            admit(
                &mut candidates,
                &mut overflow,
                &mut seen_ids,
                &mut seen_names,
                cfg_test_spans,
                n,
                true,
            );
        }

        // 2. Production roots ordered by `file_order` rank (excluding inline `#[cfg(test)]`).
        if candidates.len() < candidate_goal {
            let mut ranked_roots: Vec<(usize, usize, &'a Node)> = subgraph
                .roots
                .iter()
                .enumerate()
                .filter_map(|(i, id)| subgraph.node(id).map(|n| (rank_of(&n.file_path), i, n)))
                .collect();
            ranked_roots.sort_by_key(|&(rank, idx, _)| (rank, idx));
            for (_, _, n) in ranked_roots {
                if candidates.len() >= candidate_goal {
                    break;
                }
                admit(
                    &mut candidates,
                    &mut overflow,
                    &mut seen_ids,
                    &mut seen_names,
                    cfg_test_spans,
                    n,
                    false,
                );
            }
        }

        // 3. Production primary symbols from top-ranked files (bounded lazy scan).
        if candidates.len() < candidate_goal {
            for file_path in file_order {
                if candidates.len() >= candidate_goal {
                    break;
                }
                let Some(nodes) = by_file.get(file_path.as_str()) else {
                    continue;
                };
                let mut sorted: Vec<&Node> = nodes
                    .iter()
                    .copied()
                    .filter(|n| is_primary_skeleton_kind(n.kind))
                    .collect();
                sorted.sort_by(|a, b| {
                    a.start_line
                        .cmp(&b.start_line)
                        .then_with(|| a.name.cmp(&b.name))
                        .then_with(|| a.id.cmp(&b.id))
                });
                for n in sorted {
                    admit(
                        &mut candidates,
                        &mut overflow,
                        &mut seen_ids,
                        &mut seen_names,
                        cfg_test_spans,
                        n,
                        false,
                    );
                    if candidates.len() >= candidate_goal {
                        break;
                    }
                }
            }
        }

        // Append rank-ordered overloads when distinct names did not fill `candidate_goal`.
        if candidates.len() < candidate_goal {
            let need = candidate_goal - candidates.len();
            candidates.extend(overflow.into_iter().take(need));
        }

        // 4. Fallback if the entire subgraph consists only of test symbols or non-primary kinds.
        if candidates.is_empty() {
            seen_ids.clear();
            seen_names.clear();
            let mut fallback_overflow: Vec<&'a Node> = Vec::new();
            for id in &subgraph.roots {
                if candidates.len() >= candidate_goal {
                    break;
                }
                if let Some(n) = subgraph.node(id) {
                    admit(
                        &mut candidates,
                        &mut fallback_overflow,
                        &mut seen_ids,
                        &mut seen_names,
                        cfg_test_spans,
                        n,
                        true,
                    );
                }
            }
            for file_path in file_order {
                if candidates.len() >= candidate_goal {
                    break;
                }
                if let Some(nodes) = by_file.get(file_path.as_str()) {
                    let mut sorted = nodes.clone();
                    sorted.sort_by(|a, b| {
                        a.start_line
                            .cmp(&b.start_line)
                            .then_with(|| a.name.cmp(&b.name))
                            .then_with(|| a.id.cmp(&b.id))
                    });
                    for n in sorted {
                        admit(
                            &mut candidates,
                            &mut fallback_overflow,
                            &mut seen_ids,
                            &mut seen_names,
                            cfg_test_spans,
                            n,
                            true,
                        );
                        if candidates.len() >= candidate_goal {
                            break;
                        }
                    }
                }
            }
            if candidates.len() < candidate_goal {
                let need = candidate_goal - candidates.len();
                candidates.extend(fallback_overflow.into_iter().take(need));
            }
        }

        super::search::disambiguate_batch_hints(&self.store, &candidates, cap)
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
    file_nodes: &[&Node],
    cfg_test_spans: &[(i64, i64)],
    per_file_cap: usize,
    sig_max_chars: usize,
    stale: bool,
) -> (Vec<String>, usize) {
    if file_nodes.is_empty() {
        return (Vec::new(), 0);
    }
    let mut nodes: Vec<&Node> = file_nodes.to_vec();
    let total = nodes.len();
    if total > per_file_cap {
        fn rank_key<'a>(
            subgraph: &ExploreSubgraph,
            cfg_test_spans: &[(i64, i64)],
            n: &'a Node,
        ) -> (u8, u8, u8, u8, i64, &'a str, &'a str) {
            // Exact targets always win (even if explicitly querying a test);
            // otherwise production symbols always outrank inline `#[cfg(test)]`
            // roots so test helpers cannot displace production callables.
            let non_exact: u8 = u8::from(!subgraph.is_exact(&n.id));
            let test_penalty: u8 = u8::from(is_inline_test_symbol(n, cfg_test_spans));
            let non_root: u8 = u8::from(!subgraph.is_root(&n.id));
            let non_primary: u8 = u8::from(!is_primary_skeleton_kind(n.kind));
            (
                non_exact,
                test_penalty,
                non_root,
                non_primary,
                n.start_line,
                n.name.as_str(),
                n.id.as_str(),
            )
        }
        // O(k) linear-time selection with strict total order ending in `.id`.
        nodes.select_nth_unstable_by(per_file_cap, |a, b| {
            rank_key(subgraph, cfg_test_spans, a).cmp(&rank_key(subgraph, cfg_test_spans, b))
        });
        nodes.truncate(per_file_cap);
    }
    nodes.sort_by(|a, b| {
        a.start_line
            .cmp(&b.start_line)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.id.cmp(&b.id))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_cfg_test_spans_handles_use_interleaved_mods_fn_and_literals() {
        let src = "\
#[cfg(test)]
use super::mocks::JoinHandle;
#[cfg(test)]
use super::mocks::{spawn_blocking, spawn_mandatory_blocking};
const A: usize = 1;
fn prod_before() {
    let _s = \"#[cfg(test)]\\nmod fake {}\\n\";
    let _r = r#\"#[cfg(test)] mod fake2 {}\"#;
    let _c = '{';
    // #[cfg(test)] mod commented {}
}
#[cfg(test)]
mod locate_tests {
    fn helper_in_locate() {}
}
fn prod_middle() {}
#[cfg(test)]
fn single_test_fn() {
    let _x = 1;
}
fn prod_after() {}
#[cfg(all(test, feature = \"foo\"))]
mod tests {
    fn render_ctx() {}
}
#[cfg(all(feature = \"full\", test))]
mod feature_tests {
    fn escaped_quotes() {
        let _arr = ['\\'','{'];
        let _b = matches!(b'x', b'\\''|b'{');
    }
}
#[cfg(not(test))]
fn prod_not_test() {}
#[cfg(any(test, feature = \"test-util\"))]
mod test_utils {
    fn util_helper() {}
}
fn prod_final() {}
";
        let spans = rust_cfg_test_spans("src/engine.rs", Some(src));
        assert!(!line_in_spans(5, &spans), "const A must be prod: {spans:?}");
        assert!(!line_in_spans(6, &spans), "prod_before must be prod");
        assert!(line_in_spans(14, &spans), "helper_in_locate must be test");
        assert!(
            !line_in_spans(16, &spans),
            "prod_middle after locate_tests must be prod: {spans:?}"
        );
        assert!(line_in_spans(18, &spans), "single_test_fn must be test");
        assert!(
            !line_in_spans(21, &spans),
            "prod_after after single_test_fn must be prod: {spans:?}"
        );
        assert!(line_in_spans(24, &spans), "render_ctx must be test");
        assert!(
            line_in_spans(28, &spans),
            "escaped_quotes in #[cfg(all(feature, test))] must be test: {spans:?}"
        );
        assert!(
            !line_in_spans(34, &spans),
            "prod_not_test after escaped quotes + #[cfg(not(test))] must stay prod: {spans:?}"
        );
        assert!(
            line_in_spans(37, &spans),
            "util_helper in #[cfg(any(test, ...))] must be test: {spans:?}"
        );
        assert!(
            !line_in_spans(39, &spans),
            "prod_final after test_utils must stay prod: {spans:?}"
        );
        assert!(rust_cfg_test_spans("src/engine.ts", Some(src)).is_empty());
    }

    #[test]
    fn skeleton_prefers_prod_callables_over_consts_and_inline_cfg_test_and_preserves_utf8_hint() {
        use rem_graph_core::config::Config;
        use rem_graph_core::deprioritize::DeprioritizeMatcher;
        use rem_graph_core::node_id::hash_content;
        use rem_graph_core::types::{FileRecord, Language};
        use std::sync::atomic::{AtomicUsize, Ordering};

        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let base =
            std::env::temp_dir().join(format!("cg-skeleton-rank-{}-{n}", std::process::id()));
        let index_dir = base.join(".rem-graph");
        std::fs::create_dir_all(base.join("src")).unwrap();
        std::fs::create_dir_all(&index_dir).unwrap();

        let mut src = String::new();
        for i in 1..=10 {
            src.push_str(&format!("const CONST_{i}: usize = {i};\n"));
        }
        src.push_str("pub fn prod_alpha() {}\n");
        src.push_str("pub fn prod_beta() {}\n");
        src.push_str("pub fn shared() {}\n");
        src.push_str("#[cfg(test)]\nmod tests {\n    fn render_ctx() {}\n}\n");
        std::fs::write(base.join("src/engine.rs"), &src).unwrap();
        std::fs::write(base.join("src/other.rs"), "pub fn shared() {}\n").unwrap();

        let mut store = Store::open(&index_dir.join("rem-graph.db")).unwrap();
        for (rel, content) in [
            ("src/engine.rs", src.as_str()),
            ("src/other.rs", "pub fn shared() {}\n"),
        ] {
            store
                .upsert_file(&FileRecord {
                    path: rel.to_string(),
                    content_hash: hash_content(content),
                    language: Language::Rust,
                    size: content.len() as i64,
                    modified_at: 0,
                    indexed_at: 0,
                    node_count: 1,
                    errors: Vec::new(),
                    generated: false,
                })
                .unwrap();
        }

        let mk = |id: &str, name: &str, file: &str, line: i64, kind: NodeKind| Node {
            id: id.to_string(),
            kind,
            name: name.to_string(),
            qualified_name: name.to_string(),
            file_path: file.to_string(),
            language: Language::Rust,
            start_line: line,
            end_line: line,
            start_column: 0,
            end_column: 0,
            docstring: None,
            signature: Some(format!("fn {name}()")),
            is_exported: true,
            is_async: false,
            is_static: false,
            is_abstract: false,
            decorators: Vec::new(),
            type_parameters: Vec::new(),
            return_type: None,
            visibility: None,
            updated_at: 0,
        };

        let mut all_nodes = Vec::new();
        for i in 1..=10 {
            all_nodes.push(mk(
                &format!("const:c{i}"),
                &format!("CONST_{i}"),
                "src/engine.rs",
                i,
                NodeKind::Constant,
            ));
        }
        let prod_a = mk(
            "fn:alpha",
            "prod_alpha",
            "src/engine.rs",
            11,
            NodeKind::Function,
        );
        let prod_b = mk(
            "fn:beta",
            "prod_beta",
            "src/engine.rs",
            12,
            NodeKind::Function,
        );
        let shared_1 = mk(
            "fn:shared1",
            "shared",
            "src/engine.rs",
            13,
            NodeKind::Function,
        );
        let render_ctx = mk(
            "fn:render_ctx",
            "render_ctx",
            "src/engine.rs",
            16,
            NodeKind::Function,
        );
        let shared_2 = mk(
            "fn:shared2",
            "shared",
            "src/other.rs",
            1,
            NodeKind::Function,
        );
        all_nodes.extend([
            prod_a.clone(),
            prod_b.clone(),
            shared_1.clone(),
            render_ctx.clone(),
            shared_2.clone(),
        ]);
        store.upsert_nodes(&all_nodes).unwrap();

        let engine = RemGraphEngine {
            store,
            index_dir,
            canonical_root: base.canonicalize().unwrap_or_else(|_| base.clone()),
            request_watch_health: RefCell::new(None),
            project_root: base.clone(),
            config: Arc::new(Config::default()),
            deprioritize: Arc::new(DeprioritizeMatcher::default()),
            source_probes: RefCell::new(HashMap::new()),
            source_citations: RefCell::new(HashSet::new()),
            answer_files: RefCell::new(BTreeSet::new()),
            answer_symbols: RefCell::new(Vec::new()),
            answer_question: RefCell::new(None),
            answer_flows: RefCell::new(None),
            terms_cache: RefCell::new(None),
            headed_flows: RefCell::new(Vec::new()),
            semantic_root: false,
            hints: crate::schemas::ToolHints::from_env(),
        };

        let mut sg = ExploreSubgraph::default();
        for n in &all_nodes {
            if n.file_path == "src/engine.rs" {
                sg.insert(n.clone());
            }
        }
        sg.add_exact(prod_a.id.clone());
        sg.add_root(render_ctx.id.clone());
        sg.add_root(shared_1.id.clone());
        sg.finalize();

        let file_refs: Vec<&String> = sg.file_order.iter().collect();
        let rendered = engine.render_explore_skeleton(
            SkeletonSections {
                header_lines: &["## Exploration: café — résumé".to_string()],
                blast: None,
                relationships: None,
                boundaries: None,
            },
            &sg,
            &file_refs,
            6000,
        );
        assert!(rendered.contains("`prod_alpha`"), "{rendered}");
        assert!(rendered.contains("`prod_beta`"), "{rendered}");
        // Hint line must NOT suggest inline #[cfg(test)] helper `render_ctx`, and MUST pin DB-overloaded `shared`!
        let hint_line = rendered.lines().last().unwrap();
        assert!(hint_line.starts_with("> Skeleton view"), "{hint_line}");
        assert!(!hint_line.contains("render_ctx"), "{hint_line}");
        assert!(hint_line.contains("src/engine.rs#shared"), "{hint_line}");

        // Tight UTF-8 budget must still keep the `> Skeleton view...` tail intact.
        let tight = engine.render_explore_skeleton(
            SkeletonSections {
                header_lines: &["## Exploration: café ".repeat(40)],
                blast: None,
                relationships: None,
                boundaries: None,
            },
            &sg,
            &file_refs,
            300,
        );
        assert!(tight.len() <= 300, "tight len {}", tight.len());
        assert!(
            tight.ends_with("(CLI `--full`) for full source."),
            "hint truncated under tight UTF-8 budget: {tight}"
        );

        // Lazy `cfg_test_spans`: a later `.rs` file omitted past `max_chars`
        // must NOT be read into `source_probes`.
        engine.source_probes.borrow_mut().clear();
        let omitted_path = "src/unreached.rs".to_string();
        std::fs::write(base.join(&omitted_path), "pub fn unreached() {}\n").unwrap();
        let file_refs_with_tail = vec![&sg.file_order[0], &omitted_path];
        let _ = engine.render_explore_skeleton(
            SkeletonSections {
                header_lines: &["## Exploration: tight".to_string()],
                blast: None,
                relationships: None,
                boundaries: None,
            },
            &sg,
            &file_refs_with_tail,
            300,
        );
        assert!(
            !engine
                .source_probes
                .borrow()
                .contains_key("src/unreached.rs"),
            "omitted file past max_chars must not be eagerly read or scanned"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn skeleton_hints_rank_by_file_order_and_diversify_overloaded_names() {
        use rem_graph_core::config::Config;
        use rem_graph_core::deprioritize::DeprioritizeMatcher;
        use rem_graph_core::node_id::hash_content;
        use rem_graph_core::types::{FileRecord, Language};
        use std::sync::atomic::{AtomicUsize, Ordering};

        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let base =
            std::env::temp_dir().join(format!("cg-skeleton-diverse-{}-{n}", std::process::id()));
        let index_dir = base.join(".rem-graph");
        std::fs::create_dir_all(base.join("src")).unwrap();
        std::fs::create_dir_all(&index_dir).unwrap();

        let mut store = Store::open(&index_dir.join("rem-graph.db")).unwrap();
        let files = [
            "src/broadcast.rs",
            "src/oneshot.rs",
            "src/watch.rs",
            "src/queue.rs",
            "src/bounded.rs",
        ];
        for rel in files {
            let content = "pub fn send() {}\npub fn reserve() {}\n";
            std::fs::write(base.join(rel), content).unwrap();
            store
                .upsert_file(&FileRecord {
                    path: rel.to_string(),
                    content_hash: hash_content(content),
                    language: Language::Rust,
                    size: content.len() as i64,
                    modified_at: 0,
                    indexed_at: 0,
                    node_count: 1,
                    errors: Vec::new(),
                    generated: false,
                })
                .unwrap();
        }
        let mk = |id: &str, name: &str, file: &str, line: i64| Node {
            id: id.to_string(),
            kind: NodeKind::Method,
            name: name.to_string(),
            qualified_name: format!("Sender::{name}"),
            file_path: file.to_string(),
            language: Language::Rust,
            start_line: line,
            end_line: line,
            start_column: 0,
            end_column: 0,
            docstring: None,
            signature: Some(format!("fn {name}()")),
            is_exported: true,
            is_async: false,
            is_static: false,
            is_abstract: false,
            decorators: Vec::new(),
            type_parameters: Vec::new(),
            return_type: None,
            visibility: None,
            updated_at: 0,
        };
        let nodes = vec![
            mk("m:bc", "send", "src/broadcast.rs", 1),
            mk("m:os", "send", "src/oneshot.rs", 1),
            mk("m:wa", "send", "src/watch.rs", 1),
            mk("m:qu", "send", "src/queue.rs", 1),
            mk("m:bd_send", "send", "src/bounded.rs", 1),
            mk("m:bd_res", "reserve", "src/bounded.rs", 2),
        ];
        store.upsert_nodes(&nodes).unwrap();

        let engine = RemGraphEngine {
            store,
            index_dir,
            canonical_root: base.canonicalize().unwrap_or_else(|_| base.clone()),
            request_watch_health: RefCell::new(None),
            project_root: base.clone(),
            config: Arc::new(Config::default()),
            deprioritize: Arc::new(DeprioritizeMatcher::default()),
            source_probes: RefCell::new(HashMap::new()),
            source_citations: RefCell::new(HashSet::new()),
            answer_files: RefCell::new(BTreeSet::new()),
            answer_symbols: RefCell::new(Vec::new()),
            answer_question: RefCell::new(None),
            answer_flows: RefCell::new(None),
            terms_cache: RefCell::new(None),
            headed_flows: RefCell::new(Vec::new()),
            semantic_root: false,
            hints: crate::schemas::ToolHints::from_env(),
        };

        let mut sg = ExploreSubgraph::default();
        for node in &nodes {
            sg.insert(node.clone());
            sg.add_root(node.id.clone());
        }
        // `src/bounded.rs` is ranked #1 in `file_order` (has both `send` and `reserve`),
        // even though 4 other `send` roots appeared earlier in `sg.roots`.
        sg.finalize();
        assert_eq!(sg.file_order[0], "src/bounded.rs");

        let file_refs: Vec<&String> = sg.file_order.iter().collect();
        let rendered = engine.render_explore_skeleton(
            SkeletonSections {
                header_lines: &["## Exploration: Sender::send reserve".to_string()],
                blast: None,
                relationships: None,
                boundaries: None,
            },
            &sg,
            &file_refs,
            6000,
        );
        let hint_line = rendered.lines().last().unwrap();
        assert!(
            hint_line.contains("\"src/bounded.rs#send\"") && hint_line.contains("\"reserve\""),
            "skeleton hint must prioritize #1 file's send AND diversify to include reserve, got: {hint_line}"
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
