//! Bounded pin-first file-scoped symbol lookup (`PIN_FIRST_FILE_CAP = 4`)
//! and scoped fuzzy fallback shared by single and batched `rem_graph_node`.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use rem_graph_core::file_class::is_generated_file;
use rem_graph_core::types::{Node, NodeKind};
use rem_graph_graph::query::parser::{
    bounded_edit_distance_ascii_ignore_case, bounded_edit_distance_with_buf,
};
use rem_graph_graph::query::{SearchOptions, search_nodes};
use rem_graph_graph::symbol_lookup::normalize_member_hash_syntax;
use rem_graph_store::{FilePinMatches, FuzzyNodeCandidate};

use super::{
    RemGraphEngine, file_path_matches_hint, matches_symbol, split_erlang_arity,
    strip_project_root_prefix,
};
use crate::node::PIN_FIRST_FILE_CAP;

/// Per-file lightweight candidate cap for pin-first scoped fuzzy fallback
/// (at most `4 * 1_250 = 5_000` lightweight projections across `PIN_FIRST_FILE_CAP`
/// files, ensuring no single large/generated file can starve its siblings).
const PIN_FUZZY_PER_FILE_CAP: usize = 1_250;

/// Bounded search limit when a bare symbol misses exact lookup on a broad pin
/// (`> PIN_FIRST_FILE_CAP` files, e.g. `index.ts`).
// ponytail: bounded at 50 global hits so broad-pin fuzzy misses stay fast;
// callers wanting an unambiguous file can pass a longer path suffix.
const PIN_OVERFLOW_FUZZY_LIMIT: i64 = 50;

#[derive(Debug)]
pub(super) enum PinPlan {
    Unpinned,
    PinEmpty,
    PinResolved(Vec<String>),
    PinOverflow,
}

pub(super) enum SingleResolveOutcome {
    Found(Vec<Node>),
    NotFound(String),
}

/// Borrowed descriptor for a single symbol lookup target (shared by single and
/// batched `rem_graph_node` resolution paths).
pub(super) struct PinTarget<'a> {
    pub(super) raw: &'a str,
    pub(super) sym: &'a str,
    pub(super) normalized: &'a str,
    pub(super) inline_file: Option<&'a str>,
    pub(super) inline_norm: Option<&'a str>,
    pub(super) file_hint: Option<&'a str>,
    pub(super) top_norm: Option<&'a str>,
    pub(super) line_hint: Option<i64>,
}

/// Normalize a `file` pin or inline `file#Symbol` path hint: trim whitespace,
/// strip `project_root` if the hint is an absolute path inside the project,
/// convert `\` to `/`, and strip leading `./` (including repeated slashes right
/// after `./`, e.g. `.//src/a.ts` → `src/a.ts`) while leaving out-of-root
/// absolute paths and `../` traversal untouched so they fail closed.
pub(super) fn normalize_file_hint(project_root: &Path, hint: &str) -> String {
    let trimmed = hint.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let stripped = strip_project_root_prefix(project_root, trimmed);
    let raw = stripped.as_deref().unwrap_or(trimmed);
    let mut normalized = raw.replace('\\', "/");
    while let Some(rest) = normalized.strip_prefix("./") {
        normalized = rest.trim_start_matches('/').to_string();
    }
    normalized
}

pub(super) fn format_pin_not_found(
    sym: &str,
    inline_file: Option<&str>,
    file_hint: Option<&str>,
    line_hint: Option<i64>,
) -> String {
    let file_scope = match (inline_file, file_hint) {
        (Some(inline), Some(top)) if inline != top => Some(format!("\"{inline}\" (and \"{top}\")")),
        (Some(file), _) | (None, Some(file)) => Some(format!("\"{file}\"")),
        (None, None) => None,
    };
    let scope = match (file_scope, line_hint) {
        (Some(file), Some(line)) => format!(" in {file} at line {line}"),
        (Some(file), None) => format!(" in {file}"),
        (None, Some(line)) => format!(" at line {line}"),
        (None, None) => String::new(),
    };
    format!("Symbol \"{sym}\" not found{scope}")
}

fn matches_line_hint(node: &Node, line: i64) -> bool {
    node.start_line <= line && line <= node.end_line.max(node.start_line)
}

fn matches_normalized_file_pins(
    file_path: &str,
    inline_norm: Option<&str>,
    top_norm: Option<&str>,
) -> bool {
    let ok_inline = inline_norm.is_none_or(|f| file_path_matches_hint(file_path, f));
    let ok_top = top_norm.is_none_or(|f| file_path_matches_hint(file_path, f));
    ok_inline && ok_top
}

pub(super) fn collect_pin_lookup_names<'a>(
    raw_sym: &'a str,
    normalized: &'a str,
    out: &mut Vec<&'a str>,
) {
    out.push(raw_sym);
    if normalized != raw_sym {
        out.push(normalized);
    }
    let base = split_erlang_arity(normalized).map_or(normalized, |(b, _)| b);
    if base != normalized && base != raw_sym {
        out.push(base);
    }
    if base.contains(['.', '/', ':'])
        && let Some(last_seg) = base.rsplit(['.', '/', ':']).find(|p| !p.is_empty())
        && last_seg != base
        && last_seg != normalized
        && last_seg != raw_sym
    {
        out.push(last_seg);
    }
}

fn last_qualified_segment(normalized: &str) -> Option<&str> {
    let base = split_erlang_arity(normalized).map_or(normalized, |(b, _)| b);
    base.rsplit(['.', '/', ':']).find(|p| !p.is_empty())
}

fn is_primary_definition_kind(kind: NodeKind) -> bool {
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
            | NodeKind::TypeAlias
            | NodeKind::Component
            | NodeKind::Route
    )
}

/// Rank lightweight in-file candidates deterministically for bare-name fuzzy
/// fallback: `(tier, is_generated, dist, kind_rank, len_diff, file_path, start_line, id)`.
///
/// - Tier 0: case-insensitive exact match (any non-empty length, e.g. `id` → `ID`)
/// - Tier 1 (`q_len >= 2`): case-insensitive prefix match
/// - Tier 2 (`q_len >= 3`): case-insensitive substring match
/// - Tier 3 (`q_len >= 3`): bounded Levenshtein edit distance `<= 1` (`<= 4` chars)
///   or `<= 2` (`>= 5` chars)
fn pick_best_fuzzy_candidate<'a>(
    query: &str,
    candidates: &'a [FuzzyNodeCandidate],
    generated_files: &HashSet<String>,
) -> Option<&'a FuzzyNodeCandidate> {
    let q_lower = query.to_lowercase();
    let q_len = q_lower.chars().count();
    if q_len == 0 || candidates.is_empty() {
        return None;
    }
    let is_ascii_query = query.is_ascii();
    let max_dist = if q_len <= 4 { 1 } else { 2 };
    let q_chars: Option<Vec<char>> = if is_ascii_query {
        None
    } else {
        Some(q_lower.chars().collect())
    };
    let mut prev: Vec<usize> = Vec::with_capacity(q_len + 1);
    let mut cur: Vec<usize> = Vec::with_capacity(q_len + 1);
    let mut cand_chars: Vec<char> = Vec::new();

    type RankKey<'b> = (u8, bool, usize, u8, usize, &'b str, i64, &'b str);
    let mut best: Option<(RankKey<'a>, &'a FuzzyNodeCandidate)> = None;

    for cand in candidates {
        let name_lower = cand.name.to_lowercase();
        let name_len = name_lower.chars().count();
        let (tier, dist) = if name_lower == q_lower {
            (0u8, 0usize)
        } else if q_len >= 2 && name_lower.starts_with(&q_lower) {
            (1u8, 0usize)
        } else if q_len >= 3 && name_lower.contains(&q_lower) {
            (2u8, 0usize)
        } else if q_len >= 3 {
            let d = if is_ascii_query && cand.name.is_ascii() {
                bounded_edit_distance_ascii_ignore_case(
                    cand.name.as_bytes(),
                    q_lower.as_bytes(),
                    max_dist,
                    &mut prev,
                    &mut cur,
                )
            } else {
                cand_chars.clear();
                cand_chars.extend(name_lower.chars());
                let qc = q_chars.as_deref().unwrap_or(&[]);
                bounded_edit_distance_with_buf(&cand_chars, qc, max_dist, &mut prev, &mut cur)
            };
            if d <= max_dist {
                (3u8, d)
            } else {
                continue;
            }
        } else {
            continue;
        };

        let is_gen =
            generated_files.contains(&cand.file_path) || is_generated_file(&cand.file_path);
        let kind_rank = u8::from(!is_primary_definition_kind(cand.kind));
        let len_diff = name_len.abs_diff(q_len);
        let key: RankKey<'a> = (
            tier,
            is_gen,
            dist,
            kind_rank,
            len_diff,
            cand.file_path.as_str(),
            cand.start_line,
            cand.id.as_str(),
        );
        if best.as_ref().is_none_or(|(best_key, _)| key < *best_key) {
            best = Some((key, cand));
        }
    }

    best.map(|(_, cand)| cand)
}

impl RemGraphEngine {
    fn lookup_pin_matches(
        &self,
        norm_hint: &str,
        cache: &mut HashMap<String, FilePinMatches>,
    ) -> anyhow::Result<FilePinMatches> {
        if norm_hint.is_empty() {
            return Ok(FilePinMatches::Bounded(Vec::new()));
        }
        if let Some(cached) = cache.get(norm_hint) {
            return Ok(cached.clone());
        }
        let matches = self
            .store
            .file_paths_matching_hint_bounded(norm_hint, PIN_FIRST_FILE_CAP)?;
        cache.insert(norm_hint.to_string(), matches.clone());
        Ok(matches)
    }

    pub(super) fn resolve_pin_plan(
        &self,
        has_files: bool,
        inline_norm: Option<&str>,
        top_norm: Option<&str>,
        cache: &mut HashMap<String, FilePinMatches>,
    ) -> anyhow::Result<PinPlan> {
        let (Some(a), Some(b)) = (inline_norm, top_norm) else {
            let Some(only) = inline_norm.or(top_norm) else {
                return Ok(PinPlan::Unpinned);
            };
            if !has_files {
                return Ok(PinPlan::PinOverflow);
            }
            return Ok(match self.lookup_pin_matches(only, cache)? {
                FilePinMatches::Bounded(v) if v.is_empty() => PinPlan::PinEmpty,
                FilePinMatches::Bounded(v) => PinPlan::PinResolved(v),
                FilePinMatches::Overflow => PinPlan::PinOverflow,
            });
        };
        if !has_files {
            return Ok(PinPlan::PinOverflow);
        }
        if a == b {
            return Ok(match self.lookup_pin_matches(a, cache)? {
                FilePinMatches::Bounded(v) if v.is_empty() => PinPlan::PinEmpty,
                FilePinMatches::Bounded(v) => PinPlan::PinResolved(v),
                FilePinMatches::Overflow => PinPlan::PinOverflow,
            });
        }
        let specificity = |s: &str| (s.bytes().filter(|&ch| ch == b'/').count(), s.len());
        let (primary, secondary) = if specificity(a) >= specificity(b) {
            (a, b)
        } else {
            (b, a)
        };
        match self.lookup_pin_matches(primary, cache)? {
            FilePinMatches::Bounded(mut paths) => {
                paths.retain(|p| file_path_matches_hint(p, secondary));
                if paths.is_empty() {
                    Ok(PinPlan::PinEmpty)
                } else {
                    Ok(PinPlan::PinResolved(paths))
                }
            }
            FilePinMatches::Overflow => match self.lookup_pin_matches(secondary, cache)? {
                FilePinMatches::Bounded(mut paths) => {
                    paths.retain(|p| file_path_matches_hint(p, primary));
                    if paths.is_empty() {
                        Ok(PinPlan::PinEmpty)
                    } else {
                        Ok(PinPlan::PinResolved(paths))
                    }
                }
                FilePinMatches::Overflow => Ok(PinPlan::PinOverflow),
            },
        }
    }

    pub(super) fn resolve_pinned_target_in_memory(
        &self,
        target: &PinTarget<'_>,
        pinned_paths: &[String],
        prefetched: &HashMap<String, Vec<Node>>,
        fuzzy_cache: &mut HashMap<Vec<String>, Vec<FuzzyNodeCandidate>>,
    ) -> anyhow::Result<SingleResolveOutcome> {
        // Pass 1: authoritative exact node ID inside the pinned file(s); short-circuits Pass 2.
        let mut by_id_hits: Vec<Node> = Vec::new();
        for path in pinned_paths {
            if let Some(file_nodes) = prefetched.get(path) {
                for node in file_nodes {
                    if node.id == target.sym {
                        by_id_hits.push(node.clone());
                    }
                }
            }
        }
        if !by_id_hits.is_empty() {
            if let Some(line) = target.line_hint {
                by_id_hits.retain(|n| matches_line_hint(n, line));
            }
            if by_id_hits.is_empty() {
                return Ok(SingleResolveOutcome::NotFound(format_pin_not_found(
                    target.sym,
                    target.inline_file,
                    target.file_hint,
                    target.line_hint,
                )));
            }
            return Ok(SingleResolveOutcome::Found(by_id_hits));
        }

        // Pass 2: exact/qualified `matches_symbol` in RAM over the bounded prefetched keys.
        let mut exact_hits: Vec<Node> = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        for path in pinned_paths {
            if let Some(file_nodes) = prefetched.get(path) {
                for node in file_nodes {
                    if matches_symbol(node, target.normalized) && seen_ids.insert(node.id.clone()) {
                        exact_hits.push(node.clone());
                    }
                }
            }
        }
        if !exact_hits.is_empty() {
            if exact_hits.len() > 1 {
                self.sort_generated_last(&mut exact_hits)?;
            }
            if let Some(line) = target.line_hint {
                exact_hits.retain(|n| matches_line_hint(n, line));
            }
            if exact_hits.is_empty() {
                return Ok(SingleResolveOutcome::NotFound(format_pin_not_found(
                    target.sym,
                    target.inline_file,
                    target.file_hint,
                    target.line_hint,
                )));
            }
            return Ok(SingleResolveOutcome::Found(exact_hits));
        }

        // Pass 3: fail-closed gate + bounded in-file fuzzy fallback for bare names only.
        let is_qualified = target.normalized.contains(['.', '/', ':']);
        if is_qualified {
            let exists_elsewhere = last_qualified_segment(target.normalized)
                .map(|seg| self.store.has_node_named(seg))
                .transpose()?
                .unwrap_or(false);
            if target.line_hint.is_none() && !exists_elsewhere {
                return Ok(SingleResolveOutcome::NotFound(format!(
                    "Symbol \"{}\" not found in the codebase",
                    target.raw
                )));
            }
            return Ok(SingleResolveOutcome::NotFound(format_pin_not_found(
                target.sym,
                target.inline_file,
                target.file_hint,
                target.line_hint,
            )));
        }

        if self.store.has_node_named(target.normalized)? {
            // Exact symbol exists elsewhere in the repo: fail closed instead of fuzzy-guessing.
            return Ok(SingleResolveOutcome::NotFound(format_pin_not_found(
                target.sym,
                target.inline_file,
                target.file_hint,
                target.line_hint,
            )));
        }

        let path_refs: Vec<&str> = pinned_paths.iter().map(String::as_str).collect();
        let candidates_owned: Vec<FuzzyNodeCandidate>;
        let candidates: &[FuzzyNodeCandidate] = if target.line_hint.is_some() {
            candidates_owned = self.store.fuzzy_candidates_in_file_paths(
                &path_refs,
                PIN_FUZZY_PER_FILE_CAP,
                target.line_hint,
            )?;
            &candidates_owned
        } else {
            let cache_key = pinned_paths.to_vec();
            if !fuzzy_cache.contains_key(&cache_key) {
                let fetched = self.store.fuzzy_candidates_in_file_paths(
                    &path_refs,
                    PIN_FUZZY_PER_FILE_CAP,
                    None,
                )?;
                fuzzy_cache.insert(cache_key.clone(), fetched);
            }
            fuzzy_cache
                .get(&cache_key)
                .map(Vec::as_slice)
                .unwrap_or(&[])
        };

        let generated_files = if pinned_paths.len() > 1 {
            self.store.generated_paths_among(pinned_paths)?
        } else {
            HashSet::new()
        };
        if let Some(best) =
            pick_best_fuzzy_candidate(target.normalized, candidates, &generated_files)
            && let Some(node) = self.store.node_by_id(&best.id)?
        {
            return Ok(SingleResolveOutcome::Found(vec![node]));
        }

        if target.line_hint.is_some() {
            Ok(SingleResolveOutcome::NotFound(format_pin_not_found(
                target.sym,
                target.inline_file,
                target.file_hint,
                target.line_hint,
            )))
        } else {
            Ok(SingleResolveOutcome::NotFound(format!(
                "Symbol \"{}\" not found in the codebase",
                target.raw
            )))
        }
    }

    /// Scoped fuzzy fallback for bare symbols when pin-first cannot load files
    /// (`> PIN_FIRST_FILE_CAP` files, e.g. `index.ts`, or synthetic `!has_files()`
    /// test stores). Filters candidates by normalized file pins and `line_hint`
    /// BEFORE taking the top match, eliminating the global `.next()` bug.
    fn bare_fuzzy_match_scoped(
        &self,
        normalized: &str,
        inline_norm: Option<&str>,
        top_norm: Option<&str>,
        line_hint: Option<i64>,
    ) -> anyhow::Result<Vec<Node>> {
        let pinned = inline_norm.is_some() || top_norm.is_some() || line_hint.is_some();
        let limit = if pinned { PIN_OVERFLOW_FUZZY_LIMIT } else { 10 };
        let fuzzy = search_nodes(
            &self.store,
            normalized,
            &SearchOptions {
                limit: Some(limit),
                ..Default::default()
            },
            &self.project_name_tokens(),
        )?;
        let picked = fuzzy.into_iter().map(|r| r.node).find(|node| {
            matches_normalized_file_pins(&node.file_path, inline_norm, top_norm)
                && line_hint.is_none_or(|line| matches_line_hint(node, line))
        });
        Ok(picked.into_iter().collect())
    }

    /// Shared `Unpinned | PinOverflow` resolution used by both single
    /// (`resolve_single_symbol_target`) and batch (`handle_node_symbols_batched`).
    /// When `prefetched_id` / `prefetched_exact` are `Some(...)`, reuses the
    /// batch's pre-queried exact-ID and exact-name maps instead of issuing per-item SQL.
    pub(super) fn resolve_global_target(
        &self,
        target: &PinTarget<'_>,
        prefetched_id: Option<Option<&Node>>,
        prefetched_exact: Option<&[Node]>,
    ) -> anyhow::Result<SingleResolveOutcome> {
        let mut matches: Vec<Node> = if let Some(node) = match prefetched_id {
            Some(hit) => hit.cloned(),
            None => self.store.node_by_id(target.sym)?,
        } {
            vec![node]
        } else if target.normalized.contains(['.', '/', ':']) {
            self.find_symbol_matches(target.normalized)?
        } else {
            let mut exact = match prefetched_exact {
                Some(nodes) => nodes.to_vec(),
                None => self.store.nodes_by_name(target.normalized)?,
            };
            if !exact.is_empty() {
                self.sort_generated_last(&mut exact)?;
                exact
            } else {
                let fuzzy = self.bare_fuzzy_match_scoped(
                    target.normalized,
                    target.inline_norm,
                    target.top_norm,
                    target.line_hint,
                )?;
                if fuzzy.is_empty() {
                    return Ok(if target.line_hint.is_some() {
                        SingleResolveOutcome::NotFound(format_pin_not_found(
                            target.sym,
                            target.inline_file,
                            target.file_hint,
                            target.line_hint,
                        ))
                    } else {
                        SingleResolveOutcome::NotFound(format!(
                            "Symbol \"{}\" not found in the codebase",
                            target.raw
                        ))
                    });
                }
                return Ok(SingleResolveOutcome::Found(fuzzy));
            }
        };

        if matches.is_empty() {
            return Ok(SingleResolveOutcome::NotFound(format!(
                "Symbol \"{}\" not found in the codebase",
                target.raw
            )));
        }
        let is_pinned = target.inline_file.is_some()
            || target.file_hint.is_some()
            || target.line_hint.is_some();
        if is_pinned {
            matches.retain(|node| {
                matches_normalized_file_pins(&node.file_path, target.inline_norm, target.top_norm)
                    && target
                        .line_hint
                        .is_none_or(|line| matches_line_hint(node, line))
            });
            if matches.is_empty() {
                return Ok(SingleResolveOutcome::NotFound(format_pin_not_found(
                    target.sym,
                    target.inline_file,
                    target.file_hint,
                    target.line_hint,
                )));
            }
        }
        Ok(SingleResolveOutcome::Found(matches))
    }

    /// Unified single-symbol resolution for `handle_node`, sharing pin-first
    /// (`<= PIN_FIRST_FILE_CAP`), zero-alloc `Class#method` normalization, and
    /// scoped fuzzy fallback with [`Self::handle_node_symbols_batched`].
    pub(super) fn resolve_single_symbol_target(
        &self,
        raw: &str,
        effective_symbol: &str,
        inline_file: Option<&str>,
        file_hint: Option<&str>,
        line_hint: Option<i64>,
    ) -> anyhow::Result<SingleResolveOutcome> {
        let normalized: Cow<'_, str> = normalize_member_hash_syntax(effective_symbol);
        let inline_norm = inline_file.map(|f| normalize_file_hint(&self.project_root, f));
        let top_norm = file_hint.map(|f| normalize_file_hint(&self.project_root, f));
        let has_pin = inline_file.is_some() || file_hint.is_some();
        let has_files = if has_pin {
            self.store.has_files()?
        } else {
            false
        };
        let mut pin_cache: HashMap<String, FilePinMatches> = HashMap::new();
        let plan = self.resolve_pin_plan(
            has_files,
            inline_norm.as_deref(),
            top_norm.as_deref(),
            &mut pin_cache,
        )?;
        let pin_target = PinTarget {
            raw,
            sym: effective_symbol,
            normalized: normalized.as_ref(),
            inline_file,
            inline_norm: inline_norm.as_deref(),
            file_hint,
            top_norm: top_norm.as_deref(),
            line_hint,
        };

        match plan {
            PinPlan::PinEmpty => Ok(SingleResolveOutcome::NotFound(format_pin_not_found(
                effective_symbol,
                inline_file,
                file_hint,
                line_hint,
            ))),
            PinPlan::PinResolved(paths) => {
                let path_refs: Vec<&str> = paths.iter().map(String::as_str).collect();
                let mut lookup_names: Vec<&str> = Vec::with_capacity(4);
                collect_pin_lookup_names(effective_symbol, normalized.as_ref(), &mut lookup_names);
                let prefetched = self.store.nodes_by_file_paths_and_keys(
                    &path_refs,
                    &[effective_symbol],
                    &lookup_names,
                )?;
                let mut fuzzy_cache = HashMap::new();
                self.resolve_pinned_target_in_memory(
                    &pin_target,
                    &paths,
                    &prefetched,
                    &mut fuzzy_cache,
                )
            }
            PinPlan::Unpinned | PinPlan::PinOverflow => {
                self.resolve_global_target(&pin_target, None, None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::{BTreeSet, HashMap, HashSet};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use rem_graph_core::config::Config;
    use rem_graph_core::deprioritize::DeprioritizeMatcher;
    use rem_graph_core::node_id::hash_content;
    use rem_graph_core::types::{Edge, EdgeKind, FileRecord, Language, Node, NodeKind};
    use rem_graph_store::Store;
    use serde_json::json;

    use super::*;

    #[test]
    fn pin_first_class_hash_private_fields_overflow_and_next_fuzzy_regression() {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let base =
            std::env::temp_dir().join(format!("cg-pin-first-hash-{}-{n}", std::process::id()));
        let index_dir = base.join(".rem-graph");
        std::fs::create_dir_all(base.join("src")).unwrap();
        std::fs::create_dir_all(&index_dir).unwrap();
        let mut store = Store::open(&index_dir.join("rem-graph.db")).unwrap();

        let add_file = |store: &Store, rel: &str, src: &str, count: i64| {
            let full = base.join(rel);
            if let Some(parent) = full.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&full, src).unwrap();
            store
                .upsert_file(&FileRecord {
                    path: rel.to_string(),
                    content_hash: hash_content(src),
                    language: Language::TypeScript,
                    size: src.len() as i64,
                    modified_at: 0,
                    indexed_at: 0,
                    node_count: count,
                    errors: Vec::new(),
                    generated: false,
                })
                .unwrap();
        };
        let mk_node =
            |id: &str, kind: NodeKind, name: &str, qname: &str, rel: &str, start: i64, end: i64| {
                Node {
                    id: id.to_string(),
                    kind,
                    name: name.to_string(),
                    qualified_name: qname.to_string(),
                    file_path: rel.to_string(),
                    language: Language::TypeScript,
                    start_line: start,
                    end_line: end,
                    start_column: 0,
                    end_column: 0,
                    docstring: None,
                    signature: None,
                    visibility: None,
                    is_exported: true,
                    is_async: false,
                    is_static: false,
                    is_abstract: false,
                    decorators: Vec::new(),
                    type_parameters: Vec::new(),
                    return_type: None,
                    updated_at: 0,
                }
            };

        let svc_src = "export class AnalyticsApiService {\n  #secret = 7;\n  getAssessmentFunnel() { return 'FUNNEL_OK'; }\n}\n";
        add_file(&store, "src/analytics-api.service.ts", svc_src, 4);
        let caller_src = "export function runReport() { return svc.getAssessmentFunnel(); }\n";
        add_file(&store, "src/report.ts", caller_src, 1);

        // Two files for `.next()` fuzzy regression: `other.ts` has exact-ish rank #1 `computeMetrics`,
        // `target.ts` has lower-ranked `computeMetricRow`.
        add_file(
            &store,
            "src/other.ts",
            "export function computeMetrics() { return 'OTHER'; }\nexport function elsewhere() { return 'ELSEWHERE'; }\nexport function auth() { return 'AUTH_OTHER'; }\n",
            3,
        );
        add_file(
            &store,
            "src/target.ts",
            "export function computeMetricRow() { return 'TARGET_ROW'; }\nexport function authHelper() { return 'AUTH_HELPER'; }\n",
            2,
        );
        // File named `src/auth.ts` with a `File` node (must NOT hijack `symbol: "auth"`!).
        add_file(
            &store,
            "src/auth.ts",
            "export function unrelated() { return 'UNRELATED_FILE_DUMP'; }\n",
            2,
        );

        // 6 `index.ts` files (> PIN_FIRST_FILE_CAP = 4) to exercise PinOverflow branch.
        let mut all_nodes = vec![
            mk_node(
                "file:src/analytics-api.service.ts",
                NodeKind::File,
                "analytics-api.service.ts",
                "analytics-api.service.ts",
                "src/analytics-api.service.ts",
                1,
                4,
            ),
            mk_node(
                "field:secret",
                NodeKind::Field,
                "#secret",
                "AnalyticsApiService::#secret",
                "src/analytics-api.service.ts",
                2,
                2,
            ),
            mk_node(
                "method:funnel",
                NodeKind::Method,
                "getAssessmentFunnel",
                "AnalyticsApiService::getAssessmentFunnel",
                "src/analytics-api.service.ts",
                3,
                3,
            ),
            mk_node(
                "fn:runReport",
                NodeKind::Function,
                "runReport",
                "runReport",
                "src/report.ts",
                1,
                1,
            ),
            mk_node(
                "fn:computeMetrics",
                NodeKind::Function,
                "computeMetrics",
                "computeMetrics",
                "src/other.ts",
                1,
                1,
            ),
            mk_node(
                "fn:elsewhere",
                NodeKind::Function,
                "elsewhere",
                "elsewhere",
                "src/other.ts",
                2,
                2,
            ),
            mk_node(
                "fn:auth_other",
                NodeKind::Function,
                "auth",
                "auth",
                "src/other.ts",
                3,
                3,
            ),
            mk_node(
                "fn:computeMetricRow",
                NodeKind::Function,
                "computeMetricRow",
                "computeMetricRow",
                "src/target.ts",
                1,
                1,
            ),
            mk_node(
                "fn:authHelper",
                NodeKind::Function,
                "authHelper",
                "authHelper",
                "src/target.ts",
                2,
                2,
            ),
            mk_node(
                "file:src/auth.ts",
                NodeKind::File,
                "auth.ts",
                "auth.ts",
                "src/auth.ts",
                1,
                1,
            ),
            mk_node(
                "fn:unrelated",
                NodeKind::Function,
                "unrelated",
                "unrelated",
                "src/auth.ts",
                1,
                1,
            ),
        ];
        for i in 0..6 {
            let rel = format!("pkg{i}/index.ts");
            add_file(
                &store,
                &rel,
                &format!("export function sharedIndexFn() {{ return {i}; }}\n"),
                1,
            );
            all_nodes.push(mk_node(
                &format!("fn:idx-{i}"),
                NodeKind::Function,
                "sharedIndexFn",
                &format!("Pkg{i}::sharedIndexFn"),
                &rel,
                1,
                1,
            ));
        }
        store.upsert_nodes(&all_nodes).unwrap();
        store
            .insert_edges(&[Edge {
                id: None,
                source: "fn:runReport".to_string(),
                target: "method:funnel".to_string(),
                kind: EdgeKind::Calls,
                metadata: None,
                line: Some(1),
                col: None,
                provenance: None,
            }])
            .unwrap();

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

        // 1. Single & batch `Class#method`, `Class##priv`, `#privateField`, `file.ts##priv`, `file.ts#Class#method`.
        let single_hash = engine.execute(
            "rem_graph_node",
            &json!({
                "symbol": " AnalyticsApiService#getAssessmentFunnel ",
                "file": " .//src/analytics-api.service.ts "
            }),
        );
        assert!(
            single_hash.content[0].text.contains("FUNNEL_OK"),
            "{}",
            single_hash.content[0].text
        );

        let inline_class_hash = engine.execute(
            "rem_graph_node",
            &json!({
                "symbol": "src/analytics-api.service.ts#AnalyticsApiService#getAssessmentFunnel"
            }),
        );
        assert!(
            inline_class_hash.content[0].text.contains("FUNNEL_OK"),
            "file.ts#Class#method must resolve:\n{}",
            inline_class_hash.content[0].text
        );

        let batch_hash = engine.execute(
            "rem_graph_node",
            &json!({
                "symbols": [
                    "AnalyticsApiService#getAssessmentFunnel",
                    "AnalyticsApiService##secret",
                    "src/analytics-api.service.ts##secret",
                    "src/analytics-api.service.ts#AnalyticsApiService#getAssessmentFunnel",
                    "#secret"
                ],
                "file": "analytics-api.service.ts"
            }),
        );
        let batch_txt = &batch_hash.content[0].text;
        assert!(
            !batch_txt.contains("not found"),
            "dual-pin batch entries must all resolve cleanly:\n{batch_txt}"
        );
        assert!(batch_txt.contains("FUNNEL_OK"), "{batch_txt}");
        assert!(batch_txt.contains("#secret = 7"), "{batch_txt}");
        assert_eq!(
            batch_txt.matches("#secret = 7").count(),
            1,
            "equivalent private field spellings must dedup by node.id:\n{batch_txt}"
        );
        assert_eq!(
            batch_txt.matches("FUNNEL_OK").count(),
            1,
            "equivalent method spellings must dedup by node.id:\n{batch_txt}"
        );

        // 1b. Dual-pin intersection: compatible (`inline` narrower than `file`) succeeds,
        //     disjoint (`inline` != `file`) fails closed with PinEmpty, and overflow+narrow narrows cleanly.
        let dual_match = engine.execute(
            "rem_graph_node",
            &json!({
                "symbol": "src/analytics-api.service.ts##secret",
                "file": "analytics-api.service.ts"
            }),
        );
        assert_ne!(dual_match.not_found, Some(true));
        assert!(
            dual_match.content[0].text.contains("#secret = 7"),
            "compatible dual-pin must resolve:\n{}",
            dual_match.content[0].text
        );

        let dual_disjoint = engine.execute(
            "rem_graph_node",
            &json!({
                "symbol": "src/analytics-api.service.ts##secret",
                "file": "report.ts"
            }),
        );
        assert_eq!(
            dual_disjoint.not_found,
            Some(true),
            "disjoint dual-pin must fail closed:\n{}",
            dual_disjoint.content[0].text
        );

        let overflow_narrowed = engine.execute(
            "rem_graph_node",
            &json!({
                "symbol": "pkg2/index.ts#sharedIndexFn",
                "file": "index.ts"
            }),
        );
        assert_ne!(overflow_narrowed.not_found, Some(true));
        assert!(
            overflow_narrowed.content[0].text.contains("return 2;"),
            "narrow inline pin + overflow top pin must intersect to pkg2/index.ts:\n{}",
            overflow_narrowed.content[0].text
        );

        // 2. Missing file pin returns NotFound immediately.
        let miss_file = engine.execute(
            "rem_graph_node",
            &json!({"symbol": "getAssessmentFunnel", "file": "src/does-not-exist.ts", "line": 3}),
        );
        assert_eq!(miss_file.not_found, Some(true));
        assert!(
            miss_file.content[0]
                .text
                .contains("not found in \"src/does-not-exist.ts\" at line 3"),
            "{}",
            miss_file.content[0].text
        );

        // 3. `.next()` fuzzy bug fix: pinned to `src/target.ts`, `"computeMetri"` finds `computeMetricRow`
        //    even though `src/other.ts::computeMetrics` ranks higher globally!
        let fuzzy_pin = engine.execute(
            "rem_graph_node",
            &json!({"symbol": "computeMetri", "file": "src/target.ts"}),
        );
        assert_ne!(fuzzy_pin.not_found, Some(true));
        assert!(
            fuzzy_pin.content[0].text.contains("TARGET_ROW"),
            "pin-first scoped fuzzy must find target.ts symbol:\n{}",
            fuzzy_pin.content[0].text
        );

        // 4. Fail-closed: exact symbol `"elsewhere"` / `"auth"` exists in `other.ts`, so pinning
        //    to `target.ts` / `auth.ts` MUST return NotFound (never hijack `authHelper` or `File("auth.ts")`)!
        let fail_closed_elsewhere = engine.execute(
            "rem_graph_node",
            &json!({"symbol": "elsewhere", "file": "src/target.ts"}),
        );
        assert_eq!(fail_closed_elsewhere.not_found, Some(true));
        assert!(
            fail_closed_elsewhere.content[0]
                .text
                .contains("not found in \"src/target.ts\""),
            "{}",
            fail_closed_elsewhere.content[0].text
        );

        let fail_closed_file_node = engine.execute(
            "rem_graph_node",
            &json!({"symbol": "auth", "file": "src/auth.ts"}),
        );
        assert_eq!(fail_closed_file_node.not_found, Some(true));
        assert!(
            !fail_closed_file_node.content[0]
                .text
                .contains("UNRELATED_FILE_DUMP"),
            "File node must never hijack symbol lookup:\n{}",
            fail_closed_file_node.content[0].text
        );

        // 5. PinOverflow (> 4 `index.ts` files) safely falls back to B-Tree seek + retain & dedups overloads.
        let overflow_batch = engine.execute(
            "rem_graph_node",
            &json!({
                "symbols": ["sharedIndexFn", "index.ts#sharedIndexFn"],
                "file": "index.ts"
            }),
        );
        let ov_txt = &overflow_batch.content[0].text;
        assert_eq!(
            ov_txt.matches("6 definitions named").count(),
            1,
            "equivalent overflowed pins must dedup:\n{ov_txt}"
        );

        // 6. `rem_graph_callers` and `rem_graph_impact` resolve `Class#method` and echo raw spelling.
        let callers = engine.execute(
            "rem_graph_callers",
            &json!({"symbol": "AnalyticsApiService#getAssessmentFunnel"}),
        );
        assert_ne!(callers.is_error, Some(true));
        assert!(
            callers.content[0].text.contains("runReport"),
            "{}",
            callers.content[0].text
        );
        let impact = engine.execute(
            "rem_graph_impact",
            &json!({"symbol": "AnalyticsApiService#getAssessmentFunnel"}),
        );
        assert_ne!(impact.is_error, Some(true));
        assert!(
            impact.content[0].text.contains("runReport"),
            "{}",
            impact.content[0].text
        );

        // 7. `normalize_file_hint` containment and separator normalization.
        assert_eq!(normalize_file_hint(&base, " .//src\\a.ts "), "src/a.ts");
        assert_eq!(
            normalize_file_hint(&base, base.join("src/a.ts").to_str().unwrap()),
            "src/a.ts"
        );
        assert_eq!(normalize_file_hint(&base, "/etc/passwd"), "/etc/passwd");
        assert_eq!(normalize_file_hint(&base, "../secret.ts"), "../secret.ts");

        let _ = std::fs::remove_dir_all(&base);
    }
}
