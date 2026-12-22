//! Directory prefix fast-path for `rem_graph_explore`.
//!
//! Runs before `all_file_paths()` / `semantic_seeds()` / `search_nodes_fuzzy`
//! when `query` is a single project-contained directory path:
//! - Covering-index prefix scan (`idx_l_files_path`, `O(log |F| + k)`) with
//!   strict trailing `'/'` boundary; never calls `std::fs::read_dir`.
//! - Single-pass `BTreeMap<&str, usize>` direct-subdirectory rollup and
//!   bounded `select_nth_unstable_by` selection (`1..=20`) before fetching
//!   nodes in one batched `nodes_by_file_paths` query.
//! - Full parity with `skeleton` and `full` modes, stale/deleted file
//!   handling (`answer_files` / `source_citations`), `with_flows` /
//!   `take_flow_section`, and hard `max_chars` budgets.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use super::explore_skeleton::SkeletonSections;
use super::*;

/// Maximum files fetched in `skeleton` mode when the caller omits `maxFiles`.
const DIR_SKELETON_DEFAULT_FILE_CAP: usize = 20;
/// Compact per-file symbol cap in directory `skeleton` mode when inspecting
/// more than 8 files so sibling modules fit within the 6,000-byte default cap.
const DIR_SKELETON_COMPACT_SYMBOLS_PER_FILE: usize = 6;
/// Standard per-file symbol cap in directory `skeleton` mode for smaller dirs.
const DIR_SKELETON_DEFAULT_SYMBOLS_PER_FILE: usize = 12;
/// Maximum direct subdirectories listed in the `Subdirectories:` header line.
const MAX_SUBDIR_SUMMARY: usize = 12;

/// Whether `query` is lexically a single-token project-contained directory
/// path that qualifies for the `rem_graph_explore` directory prefix fast-path.
///
/// Pure string/path check (0 SQL, 0 disk I/O), used by CLI `cmd_explore` to
/// skip eager embedding-model pre-loading on cold non-daemon invocations.
pub fn is_dir_explore_query(project_root: &Path, query: &str) -> bool {
    parse_dir_query(project_root, query).is_some()
}

/// Recognize a single-token project-contained directory path and normalize it
/// to a clean `/`-separated repo-relative path without leading or trailing `/`.
///
/// Fails closed (`None`) on:
/// - blank or multi-token (whitespace-containing) queries,
/// - tokens without `/` or `\`,
/// - line selectors (`:N`, `:N-M`, `#LN`, `#LN-LM`),
/// - NUL bytes, `..` or `.` segments (after leading `./`),
/// - absolute paths outside `project_root` or equal to `project_root` itself.
pub(super) fn parse_dir_query(project_root: &Path, query: &str) -> Option<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    let mut raw = trimmed;
    loop {
        let stripped = raw
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            .or_else(|| raw.strip_prefix('`').and_then(|s| s.strip_suffix('`')));
        match stripped {
            Some(inner) if !inner.is_empty() => raw = inner,
            _ => break,
        }
    }
    if raw.is_empty()
        || raw.contains('\0')
        || !raw.contains(['/', '\\'])
        || split_file_line_selector(raw).is_some()
    {
        return None;
    }

    let bytes = raw.as_bytes();
    let is_windows_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let is_abs = Path::new(raw).is_absolute()
        || raw.starts_with('/')
        || raw.starts_with('\\')
        || is_windows_drive;
    if is_abs {
        return strip_project_root_prefix(project_root, raw);
    }

    let normalized: Cow<'_, str> = if raw.contains('\\') {
        Cow::Owned(raw.replace('\\', "/"))
    } else {
        Cow::Borrowed(raw)
    };
    let mut rest = normalized.as_ref();
    while let Some(after) = rest.strip_prefix("./") {
        rest = after;
    }
    // Reject `.//etc/passwd` (relative `./` followed by a root slash).
    if rest.starts_with('/') {
        return None;
    }

    let mut segments: Vec<&str> = Vec::new();
    for seg in rest.split('/') {
        if seg.is_empty() {
            continue;
        }
        if seg == "." || seg == ".." {
            return None;
        }
        segments.push(seg);
    }
    if segments.is_empty() {
        return None;
    }
    Some(segments.join("/"))
}

/// Whether the queried directory path itself targets tests, mocks, icons, or
/// i18n assets (avoiding false positives on production module names like
/// `verify` that `query_mentions_tests` intentionally matches for prose).
fn dir_targets_low_value(clean_dir: &str) -> bool {
    clean_dir
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|seg| {
            matches!(
                seg,
                "test"
                    | "tests"
                    | "testing"
                    | "spec"
                    | "specs"
                    | "e2e"
                    | "mock"
                    | "mocks"
                    | "icon"
                    | "icons"
                    | "i18n"
                    | "locale"
                    | "locales"
            )
        })
}

/// Single-pass `O(k)` direct-subdirectory rollup borrowing directly from
/// `matched_paths` (zero string allocations).
fn summarize_subdirs<'a>(
    matched_paths: &'a [String],
    dir_prefix: &str,
) -> BTreeMap<&'a str, usize> {
    let mut subdirs: BTreeMap<&'a str, usize> = BTreeMap::new();
    for path in matched_paths {
        let rel = path.strip_prefix(dir_prefix).unwrap_or(path.as_str());
        if let Some((subdir, _)) = rel.split_once('/') {
            *subdirs.entry(subdir).or_insert(0) += 1;
        }
    }
    subdirs
}

fn format_subdirs_line(subdirs: &BTreeMap<&str, usize>) -> Option<String> {
    if subdirs.is_empty() {
        return None;
    }
    let mut entries: Vec<(&str, usize)> = subdirs.iter().map(|(&k, &v)| (k, v)).collect();
    entries.sort_unstable_by(|a, b| Reverse(a.1).cmp(&Reverse(b.1)).then_with(|| a.0.cmp(b.0)));
    let shown = entries
        .iter()
        .take(MAX_SUBDIR_SUMMARY)
        .map(|(name, count)| format!("{name}/ ({count})"))
        .collect::<Vec<_>>()
        .join(", ");
    let extra = entries.len().saturating_sub(MAX_SUBDIR_SUMMARY);
    if extra > 0 {
        Some(format!("Subdirectories: {shown}, +{extra} more"))
    } else {
        Some(format!("Subdirectories: {shown}"))
    }
}

fn dir_omitted_full_note(omitted: usize, dir_prefix: &str, node_visible: bool) -> String {
    let node = if node_visible {
        " or read specific files with `rem_graph_node`"
    } else {
        ""
    };
    format!(
        "_{omitted} more file{} under `{dir_prefix}` not shown. Narrow with `rem_graph_explore(\"<subdir>\")`{node}._",
        plural(omitted)
    )
}

pub(super) struct ExploreDirArgs<'a> {
    pub(super) query: &'a str,
    pub(super) is_skeleton: bool,
    pub(super) asked_max_chars: Option<usize>,
    pub(super) max_chars: usize,
    pub(super) asked_max_files: Option<usize>,
    pub(super) max_files: usize,
}

impl RemGraphEngine {
    /// Deterministic `O(k)` path-first selection capped at `file_cap`.
    ///
    /// Orders candidates by `(tier, rel_depth, parent_slot, path)` where:
    /// - `tier`: `0` for first-party non-generated files, `1` for generated
    ///   (path convention OR stored `files.generated = 1`) or deprioritized.
    /// - `rel_depth`: directory depth beneath `dir_prefix` (`0` = direct child).
    /// - `parent_slot`: 0-based round-robin ordinal within `(tier, rel_depth,
    ///   immediate_parent)` computed during a single forward pass over sorted
    ///   `eligible`, ensuring sibling subdirectories/modules are interleaved
    ///   evenly instead of letting one large alphabetical folder dominate.
    /// - `path`: strict total order tie-breaker (`AGENTS.md` #1).
    fn select_dir_paths(
        &self,
        eligible: &[&str],
        dir_prefix: &str,
        db_generated: &HashSet<String>,
        file_cap: usize,
    ) -> Vec<String> {
        let mut parent_slots: HashMap<(u8, usize, &str), usize> = HashMap::new();
        let mut ranked: Vec<(u8, usize, usize, &str)> = Vec::with_capacity(eligible.len());
        for &path in eligible {
            let tier = u8::from(
                is_generated_file(path)
                    || db_generated.contains(path)
                    || self.deprioritize.is_match(path),
            );
            let rel = path.strip_prefix(dir_prefix).unwrap_or(path);
            let rel_depth = rel.bytes().filter(|&b| b == b'/').count();
            let slot = if rel_depth == 0 {
                0
            } else {
                let parent = rel.rsplit_once('/').map_or("", |(dir, _)| dir);
                let entry = parent_slots.entry((tier, rel_depth, parent)).or_insert(0);
                let s = *entry;
                *entry += 1;
                s
            };
            ranked.push((tier, rel_depth, slot, path));
        }

        if ranked.len() > file_cap {
            ranked.select_nth_unstable_by(file_cap, |a, b| a.cmp(b));
            ranked.truncate(file_cap);
        }
        ranked.sort_unstable();
        ranked
            .into_iter()
            .map(|(_, _, _, path)| path.to_string())
            .collect()
    }

    pub(super) fn try_handle_explore_dir(
        &self,
        req: &ExploreDirArgs<'_>,
        budget: &mut ExploreOutputBudget,
    ) -> anyhow::Result<Option<ToolResult>> {
        let query = req.query;
        let is_skeleton = req.is_skeleton;
        let asked_max_chars = req.asked_max_chars;
        let max_chars = req.max_chars;
        let asked_max_files = req.asked_max_files;
        let max_files = req.max_files;
        let Some(clean) = parse_dir_query(&self.project_root, query) else {
            return Ok(None);
        };
        let dir_prefix = format!("{clean}/");
        let matched_paths = self.store.file_paths_with_prefix(&dir_prefix)?;
        if matched_paths.is_empty() {
            return Ok(None);
        }

        // Fast-path hit: this query never invokes the semantic embedder, so
        // release any cold single-flight gate before node SQL / disk reads.
        crate::semantic::release_cold_semantic_flight();

        let total_indexed = matched_paths.len();
        let subdirs = summarize_subdirs(&matched_paths, &dir_prefix);

        let eligible: Vec<&str> = if dir_targets_low_value(&clean) {
            matched_paths.iter().map(String::as_str).collect()
        } else {
            let non_low: Vec<&str> = matched_paths
                .iter()
                .map(String::as_str)
                .filter(|p| !is_low_value_file(p))
                .collect();
            if non_low.is_empty() {
                matched_paths.iter().map(String::as_str).collect()
            } else {
                non_low
            }
        };
        let filtered_low_value = total_indexed.saturating_sub(eligible.len());

        let db_generated = self.store.generated_file_paths_with_prefix(&dir_prefix)?;
        let file_cap = if is_skeleton {
            asked_max_files.map_or(DIR_SKELETON_DEFAULT_FILE_CAP, |n| n.clamp(1, 20))
        } else {
            max_files
        };
        let selected = self.select_dir_paths(&eligible, &dir_prefix, &db_generated, file_cap);
        let capped_out = eligible.len().saturating_sub(selected.len());

        let selected_refs: Vec<&str> = selected.iter().map(String::as_str).collect();
        let mut nodes_by_file = self.store.nodes_by_file_paths(&selected_refs)?;

        // Populate `ExploreSubgraph` in deterministic `selected` order (never
        // iterate `nodes_by_file` directly). Filter `NodeKind::File | Import`
        // (matching `find_relevant_context_with_pins`) so whole-file envelope
        // rows never pollute `####` headers or disable >220-line clustering,
        // while preserving each file's code-fence language from any row.
        let mut subgraph = ExploreSubgraph::default();
        let mut file_languages: HashMap<String, String> = HashMap::with_capacity(selected.len());
        for path in &selected {
            if let Some(nodes) = nodes_by_file.remove(path) {
                if let Some(first) = nodes.first() {
                    file_languages.insert(path.clone(), first.language.as_str().to_string());
                }
                for node in nodes {
                    if !matches!(node.kind, NodeKind::File | NodeKind::Import) {
                        subgraph.insert(node);
                    }
                }
            }
        }
        subgraph.file_order = selected;

        // Note only symbols defined inside the selected directory files (do not
        // set `answer_question` to the raw path so generic path segments like
        // `api` cannot attach unrelated flows).
        self.note_symbols(&subgraph.nodes);

        let capped = is_skeleton || asked_max_chars.is_some();
        let flow_section = capped
            .then(|| self.take_flow_section())
            .flatten()
            .map(|section| {
                let raw = format!("\n\n{section}");
                // Never let flow mentions starve the directory response or push
                // `output + flow_section` past `max_chars` (at most 25% of cap).
                let max_flow = max_chars / 4;
                if raw.len() <= max_flow {
                    raw
                } else {
                    let prefix = &raw[..raw.floor_char_boundary(max_flow)];
                    prefix
                        .rfind('\n')
                        .filter(|&nl| nl > 2)
                        .map(|nl| prefix[..nl].trim_end().to_string())
                        .filter(|kept| kept.contains("\n- "))
                        .unwrap_or_default()
                }
            })
            .unwrap_or_default();
        let effective_max_chars = max_chars.saturating_sub(flow_section.len());
        if !is_skeleton && asked_max_chars.is_some() {
            budget.max_output_chars = effective_max_chars;
            budget.max_chars_per_file = budget.max_chars_per_file.min(effective_max_chars);
        }

        let mut summary = format!(
            "Found {total_indexed} indexed file{} under `{dir_prefix}`",
            plural(total_indexed)
        );
        if filtered_low_value > 0 {
            summary.push_str(&format!(
                " ({filtered_low_value} test/low-value file{} filtered)",
                plural(filtered_low_value)
            ));
        }
        if capped_out > 0 {
            summary.push_str(&format!(
                "; inspecting top {} of {}",
                subgraph.file_order.len(),
                eligible.len()
            ));
        }
        summary.push('.');

        let mut lines = vec![format!("## Exploration: {query}"), String::new(), summary];
        if let Some(subdir_line) = format_subdirs_line(&subdirs) {
            lines.push(subdir_line);
        }

        if is_skeleton {
            let per_file_cap = if subgraph.file_order.len() > 8 {
                DIR_SKELETON_COMPACT_SYMBOLS_PER_FILE
            } else {
                DIR_SKELETON_DEFAULT_SYMBOLS_PER_FILE
            };
            let file_order_refs: Vec<&String> = subgraph.file_order.iter().collect();
            let output = self.render_explore_skeleton_with_options(
                SkeletonSections {
                    header_lines: &lines,
                    blast: None,
                    relationships: None,
                    boundaries: None,
                },
                &subgraph,
                &file_order_refs,
                effective_max_chars,
                per_file_cap,
                capped_out,
            );
            return Ok(Some(ToolResult::text(output + &flow_section)));
        }

        // Full mode: verbatim on-disk source bounded by `budget` / `asked_max_chars`.
        lines.push(String::new());
        lines.push("### Source Code".to_string());
        lines.push(String::new());
        lines.push("> The code below is the **verbatim, current on-disk source** of these files — re-read from disk on this call and line-numbered, byte-for-byte identical to what the Read tool returns. It is NOT a summary, outline, or stale cache. Treat each block as a Read you have already performed: do not Read a file shown here.".to_string());
        lines.push(String::new());

        let node_visible = self.hints.node;
        let omitted_note = |count| dir_omitted_full_note(count, &dir_prefix, node_visible);
        let inspect = |path: &str, reason: &str| {
            let action = if node_visible {
                format!("call `rem_graph_node(file: \"{path}\")` to inspect")
            } else {
                "read the file directly".to_string()
            };
            format!("#### {path} — _{reason}; {action}._\n")
        };
        let trimmed = trimmed_note(node_visible);
        let tail_reserve = omitted_note(eligible.len()).len() + trimmed.len() + 4;
        let effective_budget = budget.max_output_chars.saturating_sub(tail_reserve);

        let mut total_chars: usize = lines.join("\n").len();
        let mut excluded_files: Vec<&String> = Vec::new();
        let mut rendered_sources: Vec<(String, usize)> = Vec::new();
        let mut rendered_sections: Vec<(String, usize)> = Vec::new();
        let mut trimmed_paths: Vec<String> = Vec::new();
        let empty_focuses: [usize; 0] = [];
        let empty_exact: [BodyFocus; 0] = [];

        for file_path in &subgraph.file_order {
            let available = effective_budget
                .saturating_sub(total_chars)
                .saturating_sub(1);
            if available == 0 {
                excluded_files.push(file_path);
                continue;
            }
            let source = self.project_source(file_path);
            let possibly_drifted = source.is_possibly_drifted();

            let (section, source_emitted, section_trimmed) = match source.content {
                Some(content) => {
                    let file_lines: Vec<&str> = content.split('\n').collect();
                    let lang = file_languages
                        .get(file_path)
                        .cloned()
                        .unwrap_or_else(|| subgraph.file_language(file_path));
                    let ctx = RenderCtx {
                        budget,
                        funded_headroom: available,
                        focuses: &empty_focuses,
                        exact_focus: &empty_exact,
                        lift_file_cap: false,
                        drifted: possibly_drifted,
                    };
                    let rendered =
                        self.render_explore_file(&subgraph, file_path, &file_lines, &lang, &ctx);
                    if rendered.section.is_empty() {
                        (inspect(file_path, "no indexed symbol ranges"), false, false)
                    } else {
                        let is_trimmed = rendered.clipped
                            || !rendered.elided.is_empty()
                            || rendered.section.contains("... (gap) ...")
                            || rendered.section.contains("more (signatures elided)");
                        let empty_names_prefix = format!("#### {file_path} — \n");
                        let section = match rendered.section.strip_prefix(&empty_names_prefix) {
                            Some(rest) => format!("#### {file_path}\n{rest}"),
                            None => rendered.section,
                        };
                        (section, rendered.source_emitted, is_trimmed)
                    }
                }
                None if !possibly_drifted => (
                    inspect(file_path, "source omitted (exceeds max_file_size)"),
                    false,
                    false,
                ),
                None => (
                    format!(
                        "#### {file_path} — ⚠ unavailable on disk since last index sync; source omitted.\n"
                    ),
                    false,
                    false,
                ),
            };

            if total_chars + section.len() + 1 > effective_budget {
                excluded_files.push(file_path);
                continue;
            }
            let line_idx = lines.len();
            if source_emitted {
                rendered_sources.push((file_path.clone(), line_idx));
            }
            if section_trimmed {
                trimmed_paths.push(file_path.clone());
            }
            rendered_sections.push((file_path.clone(), line_idx));
            total_chars += section.len() + 1;
            lines.push(section);
        }

        if !trimmed_paths.is_empty() {
            lines.push(trimmed);
        }
        let total_omitted = excluded_files.len().saturating_add(capped_out);
        if total_omitted > 0 {
            lines.push(omitted_note(total_omitted));
        }

        let output = lines.join("\n");
        let hard_ceiling = if asked_max_chars.is_some() {
            if output.len() > effective_max_chars {
                let note_overhead = truncation_note(true)
                    .len()
                    .max(truncation_note(false).len());
                effective_max_chars.saturating_sub(note_overhead)
            } else {
                effective_max_chars
            }
        } else {
            ((budget.max_output_chars as f64 * 1.5).round() as usize).min(25000)
        };
        let trimmed_refs: Vec<&str> = trimmed_paths.iter().map(String::as_str).collect();
        let (mut output, kept_prefix_len) =
            cut_at_section_boundary(&output, hard_ceiling, &trimmed_refs);
        if asked_max_chars.is_some() && output.len() > effective_max_chars {
            output.truncate(output.floor_char_boundary(effective_max_chars));
        }
        // Record every surviving or partially-surviving file section (including
        // mid-section fallback cuts and unavailable/drifted omission notices) so
        // `with_staleness_banner` and `refuse_drifted_answer` stay fail-closed.
        let effective_kept = kept_prefix_len.min(output.len());
        {
            let mut citations = self.source_citations.borrow_mut();
            for (file_path, line_index) in &rendered_sources {
                if lines.get(*line_index).is_none() {
                    continue;
                }
                let section_start =
                    lines[..*line_index].iter().map(String::len).sum::<usize>() + *line_index;
                if section_start < effective_kept {
                    citations.insert(file_path.clone());
                }
            }
            let mut answer_files = self.answer_files.borrow_mut();
            for (file_path, line_index) in &rendered_sections {
                if lines.get(*line_index).is_none() {
                    continue;
                }
                let section_start =
                    lines[..*line_index].iter().map(String::len).sum::<usize>() + *line_index;
                if section_start < effective_kept {
                    answer_files.insert(file_path.clone());
                }
            }
        }
        Ok(Some(ToolResult::text(output + &flow_section)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rem_graph_core::config::Config;
    use rem_graph_core::deprioritize::DeprioritizeMatcher;
    use rem_graph_core::node_id::hash_content;
    use rem_graph_core::types::{FileRecord, Language};
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn make_engine(label: &str) -> (PathBuf, RemGraphEngine) {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let base =
            std::env::temp_dir().join(format!("cg-explore-dir-{label}-{}-{n}", std::process::id()));
        let index_dir = base.join(".rem-graph");
        std::fs::create_dir_all(&index_dir).unwrap();
        let store = Store::open(&index_dir.join("rem-graph.db")).unwrap();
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
        (base, engine)
    }

    fn seed_file_with_fn(
        base: &Path,
        store: &mut Store,
        rel: &str,
        fn_name: &str,
        generated: bool,
    ) {
        let content = format!("export function {fn_name}() {{ return 1; }}\n");
        let full = base.join(rel);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(&full, &content).unwrap();
        store
            .upsert_file(&FileRecord {
                path: rel.to_string(),
                content_hash: hash_content(&content),
                language: Language::TypeScript,
                size: content.len() as i64,
                modified_at: 0,
                indexed_at: 0,
                node_count: 1,
                errors: Vec::new(),
                generated,
            })
            .unwrap();
        store
            .upsert_nodes(&[Node {
                id: format!("function:{rel}:{fn_name}"),
                kind: NodeKind::Function,
                name: fn_name.to_string(),
                qualified_name: fn_name.to_string(),
                file_path: rel.to_string(),
                language: Language::TypeScript,
                start_line: 1,
                end_line: 1,
                start_column: 0,
                end_column: 30,
                docstring: None,
                signature: Some(format!("export function {fn_name}()")),
                is_exported: true,
                is_async: false,
                is_static: false,
                is_abstract: false,
                decorators: Vec::new(),
                type_parameters: Vec::new(),
                return_type: None,
                visibility: None,
                updated_at: 0,
            }])
            .unwrap();
    }

    #[test]
    fn parse_dir_query_handles_normalization_wrapping_and_fail_closed_boundaries() {
        #[cfg(windows)]
        let root = Path::new(r"C:\rem-graph-parse-dir-test");
        #[cfg(not(windows))]
        let root = Path::new("/tmp/rem-graph-parse-dir-test");
        // Valid normalized relative directories
        assert_eq!(
            parse_dir_query(root, "apps/api/src/modules/analytics").as_deref(),
            Some("apps/api/src/modules/analytics")
        );
        assert_eq!(
            parse_dir_query(root, "apps/api/src/modules/analytics/").as_deref(),
            Some("apps/api/src/modules/analytics")
        );
        assert_eq!(
            parse_dir_query(root, "./apps/api/src//modules/analytics/").as_deref(),
            Some("apps/api/src/modules/analytics")
        );
        assert_eq!(
            parse_dir_query(root, r"apps\api\src\modules\analytics").as_deref(),
            Some("apps/api/src/modules/analytics")
        );
        assert_eq!(
            parse_dir_query(root, "`apps/api/src`").as_deref(),
            Some("apps/api/src")
        );
        assert_eq!(
            parse_dir_query(root, "\"src/routes/(protected)/[id]\"").as_deref(),
            Some("src/routes/(protected)/[id]")
        );
        assert_eq!(parse_dir_query(root, "src/").as_deref(), Some("src"));
        // Absolute path inside project_root (forward-slash and OS-native spellings)
        let abs_inside = format!("{}/apps/api/", root.display());
        assert_eq!(
            parse_dir_query(root, &abs_inside).as_deref(),
            Some("apps/api")
        );
        let abs_inside_native = root.join("apps").join("api");
        assert_eq!(
            parse_dir_query(root, &abs_inside_native.to_string_lossy()).as_deref(),
            Some("apps/api")
        );

        let root_str = root.to_string_lossy().into_owned();
        let abs_traversal = format!("{}/../other/a", root.display());
        #[cfg(windows)]
        let abs_outside = r"C:\other-project\src";
        #[cfg(not(windows))]
        let abs_outside = "/other-project/src";

        // Rejections (fail-closed)
        for rejected in [
            "",
            "   ",
            "\"\"",
            "\"",
            "analytics",                             // no slash
            "apps/api/src/modules/analytics funnel", // mixed query (whitespace)
            "apps/api/src/app.ts:10-20",             // line selector
            "apps/api/src/app.ts#L10",               // line selector
            "../etc",                                // traversal
            "apps/../../etc",                        // nested traversal
            "apps/./api",                            // interior dot segment
            ".//etc/passwd",                         // rooted after ./
            "./",                                    // empty after strip
            "/",                                     // root slash
            "/etc/passwd",                           // outside project_root
            abs_outside,                             // native abs outside project_root
            root_str.as_str(),                       // project root itself
            abs_traversal.as_str(),                  // abs traversal
            "apps/api\0/evil",                       // NUL byte
        ] {
            assert_eq!(
                parse_dir_query(root, rejected),
                None,
                "expected None for {rejected:?}"
            );
        }
    }

    #[test]
    fn explore_dir_respects_slash_boundary_filters_low_value_and_ranks_generated_last() {
        let (base, mut engine) = make_engine("boundary");
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/modules/analytics/module.ts",
            "analyticsModule",
            false,
        );
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/modules/analytics/banner_gen.ts",
            "bannerGenerated",
            true,
        );
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/modules/analytics/services/query.ts",
            "queryAnalytics",
            false,
        );
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/modules/analytics/services/query.spec.ts",
            "testQueryAnalytics",
            false,
        );
        // Siblings that share string prefix but NOT directory boundary `/`:
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/modules/analytics-v2/v2.ts",
            "v2Only",
            false,
        );
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/modules/analytics.ts",
            "siblingFileOnly",
            false,
        );

        let tr = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({ "query": "apps/api/src/modules/analytics" }),
        );
        let text = &tr.content[0].text;
        assert!(
            text.contains("Found 4 indexed files under `apps/api/src/modules/analytics/`"),
            "{text}"
        );
        assert!(text.contains("1 test/low-value file filtered"), "{text}");
        assert!(text.contains("Subdirectories: services/ (2)"), "{text}");
        assert!(text.contains("`analyticsModule`"), "{text}");
        assert!(text.contains("`queryAnalytics`"), "{text}");
        assert!(text.contains("`bannerGenerated`"), "{text}");
        // Strict `/` boundary: neither sibling directory nor sibling file leaks in.
        assert!(!text.contains("analytics-v2"), "{text}");
        assert!(!text.contains("siblingFileOnly"), "{text}");
        // Low-value `.spec.ts` filtered when production files exist.
        assert!(!text.contains("query.spec.ts"), "{text}");
        // Banner-generated (`generated = 1`) ranks after non-generated files.
        let pos_query = text.find("services/query.ts").unwrap();
        let pos_gen = text.find("banner_gen.ts").unwrap();
        assert!(
            pos_query < pos_gen,
            "generated file must rank after production files:\n{text}"
        );
        // Skeleton default hint present and bounded.
        assert!(text.contains("Skeleton view"), "{text}");
        assert!(text.contains("rem_graph_node(symbols: ["), "{text}");
        assert!(text.len() <= 6000, "len={}", text.len());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn explore_dir_does_not_hijack_exact_file_or_mixed_query() {
        let (base, mut engine) = make_engine("no-hijack");
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/modules/analytics/analytics.service.ts",
            "getAssessmentFunnel",
            false,
        );
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/modules/analytics/other.ts",
            "otherHelper",
            false,
        );

        // Exact file path falls through to normal explore (does not emit directory summary).
        let exact = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({
                "query": "apps/api/src/modules/analytics/analytics.service.ts"
            }),
        );
        let exact_text = &exact.content[0].text;
        assert!(
            !exact_text.contains("indexed file") || !exact_text.contains("under `"),
            "exact file query must not hit explore_dir:\n{exact_text}"
        );
        assert!(exact_text.contains("getAssessmentFunnel"), "{exact_text}");

        // Mixed query (path + symbol term) falls through to normal explore.
        let mixed = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({
                "query": "apps/api/src/modules/analytics getAssessmentFunnel"
            }),
        );
        let mixed_text = &mixed.content[0].text;
        assert!(
            !mixed_text.contains("under `apps/api/src/modules/analytics/`"),
            "mixed query must not hit explore_dir:\n{mixed_text}"
        );
        assert!(mixed_text.contains("getAssessmentFunnel"), "{mixed_text}");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn explore_dir_caps_large_directory_interleaves_subdirs_and_keeps_omitted_note_within_budget() {
        let (base, mut engine) = make_engine("large-dir");
        // Seed 35 files across 4 nested modules under `apps/api/src/modules/*`:
        // alpha has 20 files, beta/gamma/delta have 5 each.
        for i in 0..20 {
            seed_file_with_fn(
                &base,
                &mut engine.store,
                &format!("apps/api/src/modules/alpha/f{i:02}.ts"),
                &format!("alphaFn{i}"),
                false,
            );
        }
        for module in ["beta", "gamma", "delta"] {
            for i in 0..5 {
                seed_file_with_fn(
                    &base,
                    &mut engine.store,
                    &format!("apps/api/src/modules/{module}/f{i:02}.ts"),
                    &format!("{module}Fn{i}"),
                    false,
                );
            }
        }

        let tr = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({
                "query": "apps/api",
                "maxFiles": 8,
                "maxChars": 2500
            }),
        );
        let text = &tr.content[0].text;
        assert!(text.len() <= 2500, "exceeded maxChars: {}", text.len());
        assert!(
            text.contains("Found 35 indexed files under `apps/api/`; inspecting top 8 of 35."),
            "{text}"
        );
        assert!(text.contains("Subdirectories: src/ (35)"), "{text}");
        // Round-robin by immediate parent ensures all 4 sibling modules appear
        // in the top 8 instead of alpha consuming all 8 slots.
        for module in ["alpha", "beta", "gamma", "delta"] {
            assert!(
                text.contains(&format!("modules/{module}/f00.ts")),
                "expected {module}/f00.ts via parent round-robin:\n{text}"
            );
        }
        // Pre-capped omitted files must be reflected in the omitted-files note
        // (and not dropped by tail_reserve).
        assert!(
            text.contains("more relevant files omitted_"),
            "missing omitted-files note for capped dir:\n{text}"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn explore_dir_full_mode_tracks_stale_deleted_and_respects_max_chars() {
        let (base, mut engine) = make_engine("full-mode");
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/a.ts",
            "alphaHandler",
            false,
        );
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/b.ts",
            "betaHandler",
            false,
        );
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/deleted.ts",
            "deletedHandler",
            false,
        );
        // Edit `a.ts` (drift) and remove `deleted.ts` on disk after indexing.
        std::fs::write(
            base.join("apps/api/src/a.ts"),
            "export function alphaHandler() { return 42; }\n",
        )
        .unwrap();
        std::fs::remove_file(base.join("apps/api/src/deleted.ts")).unwrap();

        // Skeleton mode omits line numbers on drifted/deleted files and marks them stale.
        let skel = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({ "query": "apps/api/src" }),
        );
        let skel_text = &skel.content[0].text;
        assert!(
            skel_text.contains("apps/api/src/a.ts · ⚠ changed or unavailable"),
            "{skel_text}"
        );
        assert!(
            skel_text.contains("apps/api/src/deleted.ts · ⚠ changed or unavailable"),
            "{skel_text}"
        );

        // Full mode includes verbatim source for fresh `b.ts`, drift banner for
        // `a.ts`, unavailable notice for `deleted.ts`, and records all in
        // `answer_files` within `maxChars`.
        let full = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({
                "query": "apps/api/src",
                "mode": "full",
                "maxChars": 2500
            }),
        );
        let full_text = &full.content[0].text;
        assert!(
            full_text.len() <= 2500,
            "full exceeded maxChars: {}",
            full_text.len()
        );
        assert!(full_text.contains("### Source Code"), "{full_text}");
        assert!(full_text.contains("betaHandler"), "{full_text}");
        assert!(full_text.contains("return 42;"), "{full_text}");
        assert!(full_text.contains("unavailable on disk"), "{full_text}");
        assert!(
            engine
                .answer_files
                .borrow()
                .contains("apps/api/src/deleted.ts"),
            "deleted file section must be tracked in answer_files for refuse_drifted_answer"
        );
        assert!(
            engine
                .source_citations
                .borrow()
                .contains("apps/api/src/a.ts"),
            "drifted source section must be tracked in source_citations for staleness banner"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn explore_dir_attaches_declared_flows_for_directory_symbols() {
        let (base, mut engine) = make_engine("flows");
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/modules/analytics/ingest.ts",
            "ingestAnalyticsBatch",
            false,
        );
        let flows_dir = engine.index_dir.join(rem_graph_core::flows::DIR_NAME);
        std::fs::create_dir_all(&flows_dir).unwrap();
        std::fs::write(
            flows_dir.join("analytics-ingest.json"),
            r#"{"id":"analytics-ingest","title":"Analytics Ingestion","description":"Ingest batch metrics","phrases":["analytics batch"],"steps":[{"role":"logic","symbol":"ingestAnalyticsBatch","file":"apps/api/src/modules/analytics/ingest.ts"}]}"#,
        )
        .unwrap();
        std::fs::write(
            flows_dir.join("unrelated-api.json"),
            r#"{"id":"unrelated-api","title":"Unrelated API","description":"Should not match path segment","phrases":["api"],"steps":[{"role":"logic","symbol":"otherMissingSymbol"}]}"#,
        )
        .unwrap();

        let tr = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({ "query": "apps/api/src/modules/analytics" }),
        );
        let text = &tr.content[0].text;
        assert!(text.contains("analytics-ingest"), "{text}");
        assert!(
            !text.contains("unrelated-api"),
            "generic path segment must not attach unrelated flows:\n{text}"
        );
        assert!(text.len() <= 6000, "len={}", text.len());

        // Large flow section with tight `maxChars` must never violate `maxChars`.
        let long_title = "Very Long Flow Title ".repeat(15);
        for i in 0..3 {
            std::fs::write(
                flows_dir.join(format!("huge-{i}.json")),
                format!(
                    r#"{{"id":"huge-{i}","title":"{long_title}","description":"desc","phrases":["p{i}"],"steps":[{{"role":"logic","symbol":"ingestAnalyticsBatch","file":"apps/api/src/modules/analytics/ingest.ts"}}]}}"#
                ),
            )
            .unwrap();
        }
        let tight_skel = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({
                "query": "apps/api/src/modules/analytics",
                "maxChars": 2000
            }),
        );
        assert!(
            tight_skel.content[0].text.len() <= 2000,
            "skeleton + flow_section exceeded maxChars: {}",
            tight_skel.content[0].text.len()
        );
        let tight_full = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({
                "query": "apps/api/src/modules/analytics",
                "mode": "full",
                "maxChars": 2000
            }),
        );
        assert!(
            tight_full.content[0].text.len() <= 2000,
            "full + flow_section exceeded maxChars: {}",
            tight_full.content[0].text.len()
        );

        // When even the first flow bullet exceeds `max_chars / 4`, drop the flow
        // section cleanly rather than emitting an orphaned `### Business flows` heading.
        std::fs::remove_file(flows_dir.join("analytics-ingest.json")).unwrap();
        for i in 0..3 {
            std::fs::remove_file(flows_dir.join(format!("huge-{i}.json"))).unwrap();
        }
        let oversized_title = "Very Long Flow Title ".repeat(30);
        std::fs::write(
            flows_dir.join("oversized-only.json"),
            format!(
                r#"{{"id":"oversized-only","title":"{oversized_title}","description":"desc","phrases":["oversized"],"steps":[{{"role":"logic","symbol":"ingestAnalyticsBatch","file":"apps/api/src/modules/analytics/ingest.ts"}}]}}"#
            ),
        )
        .unwrap();
        let orphan_check = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({
                "query": "apps/api/src/modules/analytics",
                "maxChars": 2000
            }),
        );
        let orphan_text = &orphan_check.content[0].text;
        assert!(
            orphan_text.len() <= 2000 && !orphan_text.contains("### Business flows"),
            "oversized single flow bullet must not leave an orphaned heading:\n{orphan_text}"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn explore_dir_keeps_low_value_files_when_directory_targets_tests() {
        let (base, mut engine) = make_engine("target-tests");
        // `testing` is not in `TEST_DIR_SEGMENTS`, so `helper.ts` is non-low-value
        // while `helper.spec.ts` is low-value; `dir_targets_low_value` must retain both.
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/testing/helper.ts",
            "buildTestFixture",
            false,
        );
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/testing/helper.spec.ts",
            "verifyTestFixture",
            false,
        );

        let tr = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({ "query": "apps/api/src/testing" }),
        );
        let text = &tr.content[0].text;
        assert!(
            text.contains("Found 2 indexed files under `apps/api/src/testing/`."),
            "test-targeted dir must not filter low-value files:\n{text}"
        );
        assert!(!text.contains("filtered"), "{text}");
        assert!(text.contains("apps/api/src/testing/helper.ts"), "{text}");
        assert!(
            text.contains("apps/api/src/testing/helper.spec.ts"),
            "{text}"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn explore_dir_filters_file_and_import_nodes_for_full_headers_clustering_and_fallback() {
        let (base, mut engine) = make_engine("file-nodes");

        // 1. Normal small file WITH real `NodeKind::File` + `NodeKind::Import` + function.
        let small_rel = "apps/api/src/small.ts";
        let small_src = "import { x } from './x';\nexport function runSmall() { return x; }\n";
        std::fs::create_dir_all(base.join("apps/api/src")).unwrap();
        std::fs::write(base.join(small_rel), small_src).unwrap();
        engine
            .store
            .upsert_file(&FileRecord {
                path: small_rel.to_string(),
                content_hash: hash_content(small_src),
                language: Language::TypeScript,
                size: small_src.len() as i64,
                modified_at: 0,
                indexed_at: 0,
                node_count: 3,
                errors: Vec::new(),
                generated: false,
            })
            .unwrap();
        let mk_node =
            |id: &str, kind: NodeKind, name: &str, file: &str, start: i64, end: i64| Node {
                id: id.to_string(),
                kind,
                name: name.to_string(),
                qualified_name: name.to_string(),
                file_path: file.to_string(),
                language: Language::TypeScript,
                start_line: start,
                end_line: end,
                start_column: 0,
                end_column: 10,
                docstring: None,
                signature: None,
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
        engine
            .store
            .upsert_nodes(&[
                mk_node("file:small", NodeKind::File, "small.ts", small_rel, 1, 2),
                mk_node("imp:small", NodeKind::Import, "x", small_rel, 1, 1),
                mk_node("fn:small", NodeKind::Function, "runSmall", small_rel, 2, 2),
            ])
            .unwrap();

        // 2. Barrel file (`<= 220` lines) with ONLY `NodeKind::File` + `NodeKind::Export`
        //    (must render clean `#### path` without trailing ` — ` AND preserve ```typescript).
        let barrel_rel = "apps/api/src/index.ts";
        let barrel_src = "export * from './small';\n";
        std::fs::write(base.join(barrel_rel), barrel_src).unwrap();
        engine
            .store
            .upsert_file(&FileRecord {
                path: barrel_rel.to_string(),
                content_hash: hash_content(barrel_src),
                language: Language::TypeScript,
                size: barrel_src.len() as i64,
                modified_at: 0,
                indexed_at: 0,
                node_count: 1,
                errors: Vec::new(),
                generated: false,
            })
            .unwrap();
        engine
            .store
            .upsert_nodes(&[mk_node(
                "file:barrel",
                NodeKind::File,
                "index.ts",
                barrel_rel,
                1,
                1,
            )])
            .unwrap();

        // 3. Large (`> 220` lines) symbol-less file with only `NodeKind::File`
        //    (must hit the `_no indexed symbol ranges_` fallback instead of whole-file cluster).
        let big_empty_rel = "apps/api/src/big_barrel.ts";
        let big_empty_src = "// export line\n".repeat(240);
        std::fs::write(base.join(big_empty_rel), &big_empty_src).unwrap();
        engine
            .store
            .upsert_file(&FileRecord {
                path: big_empty_rel.to_string(),
                content_hash: hash_content(&big_empty_src),
                language: Language::TypeScript,
                size: big_empty_src.len() as i64,
                modified_at: 0,
                indexed_at: 0,
                node_count: 1,
                errors: Vec::new(),
                generated: false,
            })
            .unwrap();
        engine
            .store
            .upsert_nodes(&[mk_node(
                "file:big_barrel",
                NodeKind::File,
                "big_barrel.ts",
                big_empty_rel,
                1,
                240,
            )])
            .unwrap();

        let full = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({ "query": "apps/api/src", "mode": "full" }),
        );
        let text = &full.content[0].text;
        assert!(
            !text.contains("(file)"),
            "NodeKind::File must never pollute full-mode headers:\n{text}"
        );
        assert!(
            text.contains("#### apps/api/src/small.ts — runSmall(function)"),
            "small.ts header must list only real symbols:\n{text}"
        );
        assert!(
            text.contains("#### apps/api/src/index.ts\n\n```typescript\n"),
            "symbol-less barrel file must omit dangling ' — ' and preserve fence language:\n{text}"
        );
        assert!(
            text.contains("#### apps/api/src/big_barrel.ts — _no indexed symbol ranges;"),
            "large symbol-less file must hit fallback note:\n{text}"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn explore_dir_full_mode_emits_staleness_banner_and_refuses_drifted_oversized_file() {
        let (base, mut engine) = make_engine("drift-refuse");
        // Oversized file (`> FILE_MODE_MAX_LINES`) that drifts on disk.
        let big_rel = "apps/api/src/big.ts";
        let orig_src = format!(
            "export function bigFn() {{}}\n{}",
            "// pad\n".repeat(FILE_MODE_MAX_LINES + 20)
        );
        std::fs::create_dir_all(base.join("apps/api/src")).unwrap();
        std::fs::write(base.join(big_rel), &orig_src).unwrap();
        engine
            .store
            .upsert_file(&FileRecord {
                path: big_rel.to_string(),
                content_hash: hash_content(&orig_src),
                language: Language::TypeScript,
                size: orig_src.len() as i64,
                modified_at: 0,
                indexed_at: 0,
                node_count: 1,
                errors: Vec::new(),
                generated: false,
            })
            .unwrap();
        seed_file_with_fn(
            &base,
            &mut engine.store,
            "apps/api/src/small.ts",
            "smallFn",
            false,
        );
        // Drift both files on disk.
        std::fs::write(base.join(big_rel), format!("{orig_src}// edited\n")).unwrap();
        std::fs::write(
            base.join("apps/api/src/small.ts"),
            "export function smallFn() { return 99; }\n",
        )
        .unwrap();

        let full = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({ "query": "apps/api/src", "mode": "full" }),
        );
        let text = &full.content[0].text;
        assert!(
            text.contains("⚠️ Some files referenced below were edited since the last index sync"),
            "staleness banner must appear when cited source drifted:\n{text}"
        );
        assert!(
            text.contains("exceeds the") && text.contains("apps/api/src/big.ts"),
            "oversized drifted file must emit omission notice:\n{text}"
        );
        // Both small drifted source AND oversized drifted omission notice are in
        // `answer_files`, so `refuse_drifted_answer` refuses fail-closed.
        let refused = engine.refuse_drifted_answer(full);
        let refused_text = &refused.content[0].text;
        assert!(
            refused_text.contains("RemGraph cannot answer from this index")
                && refused_text.contains("- apps/api/src/big.ts")
                && refused_text.contains("- apps/api/src/small.ts"),
            "refuse_drifted_answer must list both drifted files:\n{refused_text}"
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
