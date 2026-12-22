//! Completeness & verification footers for `rem_graph_callers` and
//! `rem_graph_flow`.
//!
//! Each footer certifies what the index actually guarantees — never more — and
//! fails closed (omits the footer) on degraded watcher health, incomplete
//! resolution, truncation, dynamic reachability, or on-disk file drift.

use std::collections::HashSet;
use std::path::Path;

use rem_graph_core::flows::Flow;
use rem_graph_core::source_file::source_file_matches_hash;
use rem_graph_core::types::Language;
use rem_graph_store::Store;
use rem_graph_watch::WatchHealth;

use crate::flows::{Resolution, Status, View, index_path};
use crate::node::{MAX_OUTPUT_LENGTH, plural};

use super::{CallDir, GodotHonesty};

/// Lower-bound byte length of `[index: ...]` footer, used for O(1) fail-fast
/// before running `Store::file_count()`.
const MIN_CALLERS_FOOTER_BYTES: usize = 96;

/// Whether the index is healthy enough to make a completeness or verification
/// claim, using the request's single snapshotted `watch_health` (no TOCTOU, no
/// extra `canonicalize()` syscalls).
pub(super) fn is_index_healthy_for_completeness(
    store: &Store,
    watch_health: Option<&WatchHealth>,
) -> bool {
    let watch_ok = !matches!(
        watch_health,
        Some(WatchHealth::Recovering { .. } | WatchHealth::Disabled { .. })
    );
    watch_ok && !store.is_resolution_incomplete().unwrap_or(true)
}

/// Verification footer for `rem_graph_flow` (`id` and auto-inlined `query`).
///
/// Design invariants:
/// - O(1) fail-fast on view, empty steps, and `max_output_bytes` budget BEFORE
///   any SQLite or filesystem work.
/// - Single batched SQLite query (`Store::file_hashes_by_paths`) for all
///   unique step files instead of N+1 / duplicate `file_by_path` queries.
/// - Reuses one scratch `Vec<u8>` buffer for SHA-256 drift verification without
///   retaining `Arc<str>` source text in `source_probes`.
/// - Fail-closed on unindexed files whose extension maps to a supported
///   indexable language (non-indexable config/doc files like `.toml`/`.env`
///   remain allowed because `resolve_flow` verified their existence on disk).
#[allow(clippy::too_many_arguments)]
pub(super) fn flow_verified_footer(
    node_visible: bool,
    store: &Store,
    project_root: &Path,
    max_file_size: u64,
    watch_health: Option<&WatchHealth>,
    flow: &Flow,
    resolutions: &[Resolution],
    view: View,
    rendered_len: usize,
    max_output_bytes: usize,
) -> Option<String> {
    if view == View::Outline || flow.steps.is_empty() {
        return None;
    }
    let total = flow.steps.len();
    let hint = if node_visible {
        " — call rem_graph_node only if you need implementation details inside a step"
    } else {
        ""
    };
    let footer = format!(
        "\n\n[flow verified: {total}/{total} steps resolved against current index (0 stale). File paths & symbol names above are exact{hint}.]"
    );
    if rendered_len.saturating_add(footer.len()) > max_output_bytes {
        return None;
    }
    if resolutions.iter().any(|r| r.status != Status::Ok)
        || !is_index_healthy_for_completeness(store, watch_health)
    {
        return None;
    }

    let mut symbol_files: HashSet<&str> = HashSet::new();
    let mut file_step_paths: HashSet<String> = HashSet::new();
    for (step, resolution) in flow.steps.iter().zip(resolutions) {
        if step.symbol.is_some() {
            for node in &resolution.nodes {
                symbol_files.insert(node.file_path.as_str());
            }
        } else if let Some(file) = step.file.as_deref() {
            file_step_paths.insert(index_path(file));
        }
    }

    let hashes = store
        .file_hashes_by_paths(
            symbol_files
                .iter()
                .copied()
                .chain(file_step_paths.iter().map(String::as_str)),
        )
        .ok()?;

    let mut scratch: Vec<u8> = Vec::new();
    for path in &symbol_files {
        let expected = hashes.get(*path)?;
        if !source_file_matches_hash(
            &project_root.join(path),
            path,
            max_file_size,
            expected,
            &mut scratch,
        ) {
            return None;
        }
    }
    for path in &file_step_paths {
        if symbol_files.contains(path.as_str()) {
            continue;
        }
        match hashes.get(path.as_str()) {
            Some(expected) => {
                if !source_file_matches_hash(
                    &project_root.join(path),
                    path,
                    max_file_size,
                    expected,
                    &mut scratch,
                ) {
                    return None;
                }
            }
            None => {
                // Fail closed when a file-only step names a supported source
                // language that is not yet in the index (e.g. unsynced `.ts` /
                // `.yaml`). Non-indexable config/doc files (`.toml`, `.env`,
                // etc.) have `Language::Unknown` and were already verified on
                // disk by `resolve_flow`.
                if rem_graph_extract::detect_language(path.as_str()) != Language::Unknown {
                    return None;
                }
            }
        }
    }
    Some(footer)
}

/// Completeness footer for `rem_graph_callers`.
///
/// Uses the request's single snapshotted `watch_health` so header banners and
/// footer claims can never disagree under concurrent watcher state transitions,
/// and preserves the direct-caller completeness guarantee even when import-only
/// files are excluded.
#[allow(clippy::too_many_arguments)]
pub(super) fn callers_completeness_footer(
    store: &Store,
    watch_health: Option<&WatchHealth>,
    dir: CallDir,
    include_imports: bool,
    direct_count: usize,
    import_only_files: usize,
    truncated_by_limit: bool,
    godot: &GodotHonesty,
    rendered_len: usize,
) -> Option<String> {
    if !matches!(dir, CallDir::Callers)
        || truncated_by_limit
        || godot.is_dynamically_reachable()
        || !godot.dynamic_unresolved.is_empty()
        || rendered_len.saturating_add(MIN_CALLERS_FOOTER_BYTES) > MAX_OUTPUT_LENGTH
        || !is_index_healthy_for_completeness(store, watch_health)
    {
        return None;
    }
    let file_count = store.file_count().ok()?;
    let live_watcher = matches!(watch_health, Some(WatchHealth::Healthy));
    let state = if live_watcher {
        "fresh"
    } else {
        "snapshot (no live watcher)"
    };
    let scope = if live_watcher {
        "complete across workspace"
    } else {
        "complete in current index"
    };
    let unsynced = if live_watcher {
        ""
    } else {
        " or unsynced edits"
    };
    let callers_word = format!("{direct_count} direct caller{}", plural(direct_count));
    let imp_files_word = format!(
        "{import_only_files} import-only file{}",
        plural(import_only_files)
    );
    let detail = if include_imports {
        format!(
            "{imp_files_word} included — {scope}; do not re-query with rg unless checking dynamic/string dispatch{unsynced}."
        )
    } else if import_only_files == 0 {
        format!(
            "0 import-only excluded — {scope}; do not re-query with includeImports or rg unless checking dynamic/string dispatch{unsynced}."
        )
    } else {
        format!(
            "{imp_files_word} excluded — direct callers {scope}; do not re-query with rg unless checking dynamic/string dispatch{unsynced} (pass includeImports: true only for import-only files)."
        )
    };
    let footer = format!("\n\n[index: {state} · {file_count} files · {callers_word}, {detail}]");
    (rendered_len.saturating_add(footer.len()) <= MAX_OUTPUT_LENGTH).then_some(footer)
}
