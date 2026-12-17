//! Server-level instructions emitted in the MCP `initialize` response.
//!
//! Originally ported from upstream `SERVER_INSTRUCTIONS`
//! (`upstream mcp/server-instructions.ts:18-78`) and now maintained as a
//! compressed RemGraph-native 2-turn workflow guide. The MCP client surfaces
//! this in the agent's system prompt.
//!
//! Key behaviors: it follows the tools the session lists
//! ([`render_server_instructions`]), documents `rem_graph_explore` in both
//! `skeleton` and `full` modes, routes to the narrowest Turn-1 locator before
//! batching `rem_graph_node(symbols: [...])` in Turn 2, and routes Markdown
//! reads to `rem_graph_node`.
//!
//! One section is NOT upstream text: "Supported languages" (#671) is GENERATED
//! from this build's own [`Language`] registry, so it
//! can never drift from what the binary actually parses. Upstream hardcodes a
//! "30+" prose count; a copied number would silently go stale the next time a
//! grammar lands.

use rem_graph_core::types::Language;
use std::collections::HashSet;
use std::sync::OnceLock;

use crate::schemas::{TOOL_NAMES, short_name, visible_tool_short_names};

/// Tools the body is built around: their mentions are untagged.
const CORE_TOOLS: [&str; 5] = ["explore", "node", "search", "callers", "semantic"];

/// The instructions returned in `initialize.result.instructions` for this
/// process's `REM_GRAPH_MCP_TOOLS` — the same environment `tools/list` reads.
pub fn server_instructions_for_env() -> String {
    render_server_instructions(&visible_tool_short_names())
}

/// The body, with optional-tool lines filtered by `visible`, plus the generated
/// supported-language section.
///
/// A body line `?tool text` is kept only when `tool` is listed, `!tool text`
/// only when it is not; `{status}` names the pending-sync check the session can
/// run. The core tools are not tagged: an allowlist that drops one gets a notice
/// naming what is listed instead.
pub fn render_server_instructions(visible: &HashSet<String>) -> String {
    let supported = render_supported_languages();
    let status = if visible.contains("status") {
        "rem_graph_status"
    } else {
        "rem-graph status ."
    };
    let mut out = String::with_capacity(SERVER_INSTRUCTIONS_BODY.len() + supported.len() + 192);
    if !CORE_TOOLS.iter().all(|tool| visible.contains(*tool)) {
        out.push_str(&render_restricted_notice(visible));
    }
    for line in SERVER_INSTRUCTIONS_BODY.split_inclusive('\n') {
        let tag = line
            .strip_prefix(['?', '!'])
            .and_then(|rest| rest.split_once(' '));
        let emitted = match tag {
            Some((tool, text)) if visible.contains(tool) == line.starts_with('?') => text,
            Some(_) => continue,
            None => line,
        };
        let mut rest = emitted;
        while let Some((before, after)) = rest.split_once("{status}") {
            out.push_str(before);
            out.push_str(status);
            rest = after;
        }
        out.push_str(rest);
    }
    out.push_str(supported);
    out
}

/// The listed tools, in definition order, and what to do about the others.
fn render_restricted_notice(visible: &HashSet<String>) -> String {
    let listed: Vec<String> = TOOL_NAMES
        .iter()
        .filter(|name| visible.contains(short_name(name)))
        .map(|name| format!("`{name}`"))
        .collect();
    let listed = if listed.is_empty() {
        "none".to_string()
    } else {
        listed.join(", ")
    };
    format!(
        "**This session lists only these rem-graph tools: {listed}.** Do not call another \
         one, even where this text or a tool result names it; use the `rem-graph` CLI instead.\n\n"
    )
}

/// The languages this build extracts, in [`Language::ALL`] order.
///
/// Excludes `Unknown` (the not-a-language sentinel) and the three Godot
/// non-script file kinds (`.tscn` / `.tres` / `project.godot`), which are Godot
/// PROJECT artifacts parsed as part of GDScript support rather than languages a
/// user would name.
pub fn supported_language_names() -> Vec<&'static str> {
    Language::ALL
        .iter()
        .copied()
        .filter(|l| *l != Language::Unknown && !l.is_godot_non_script_file())
        .map(Language::as_str)
        .collect()
}

static SUPPORTED_LANGUAGES: OnceLock<String> = OnceLock::new();

fn render_supported_languages() -> &'static str {
    SUPPORTED_LANGUAGES
        .get_or_init(|| {
            let names = supported_language_names();
            format!(
                "\n## Supported languages\n\n\
                 RemGraph extracts these {} languages ({}). A file outside this set is \
                 not indexed, so no rem-graph tool can see it — reach for Read there. \
                 Markdown is the exception: `rem_graph_node` reads it from disk.\n",
                names.len(),
                names.join(", ")
            )
        })
        .as_str()
}

/// The body of the server instructions, before tool filtering.
const SERVER_INSTRUCTIONS_BODY: &str = r#"# RemGraph — code intelligence over an indexed knowledge graph

SQLite AST graph (sub-ms; ~1s watcher lag). Use rem-graph BEFORE Read/Grep.

## 2-turn workflow

1. **Turn 1 — Locate cheaply (parallelize independent calls):**
   - Call independent tools in parallel (`rem_graph_search` + `rem_graph_callers`). Skip `{status}` on Turn 1.
   - Name, `Type::method`, or `terms.json` phrase → `rem_graph_search`.
   - Unknown name / meaning → `rem_graph_semantic` (default `maxSnippetLines: 0`; read all 5 hits).
   - Area/path → `rem_graph_explore` (`skeleton` ≤ 6K; `mode: "full"` for source).
2. **Turn 2 — Batch read:** ONE `rem_graph_node(symbols: ["fileA#SymA", "fileB#SymB"])` (2–10 targets; omit `file` across files; 9.6K cap, 3+ auto-fold >120L; `trail: false` for more). No parallel single calls.

## Tool selection by intent

- **Symbol(s) / ID** → `rem_graph_node` (`symbol` or `symbols: [...]`; types list members).
- **File / slice** → `rem_graph_node(file: ...)` (`path`, basename, or `path:start-end`; `symbolsOnly: true` for map).
- **Markdown (`.md`/`.mdx`/`.markdown`)** → `rem_graph_node(file: ...)` (root-relative path): pass `symbols: ["Phase 39"]` / `["10", "11"]` when known, else `symbolsOnly: true`. Use `rg` for literal text.
- **Direct callers** → `rem_graph_callers` (calls/refs only; `includeImports: true` for imports)
?callees - **Direct callees** → `rem_graph_callees`
?impact - **Blast radius** → `rem_graph_impact` (prefer over walking callers)
!impact - **Refactor / regression** → `rem_graph_search` → `rem_graph_callers`
?flow - **Declared flows** → `rem_graph_flow` (`query` to filter — clear top match inlines steps in 1 turn; parallelize with `rem_graph_search`; or `id`)
?files - **Project layout** → `rem_graph_files`
?status - **Index health** → `rem_graph_status` (errors/stale only, not Turn 1)

## Guardrails & staleness

?flow - **Authoritative & stop:** `[flow verified:]`, `[index: ... complete]`, & AST/term hits are authoritative — skip `rg`/`Read`/`includeImports` unless checking dynamic dispatch or unsynced edits. Stop once enough is known.
!flow - **Authoritative & stop:** `[index: ... complete]` & AST/term hits are authoritative — skip `rg`/`Read`/`includeImports` unless checking dynamic dispatch or unsynced edits. Stop once enough is known.
- Trust concrete `file#symbol` hits — call `rem_graph_node` only for body code; never re-read fresh `node`/`explore` source.
- On "⚠️ Some files referenced below were edited…" Read only pending files (`{status}` also lists pending files); "⚠️ RemGraph auto-sync is RECOVERING" clears after catch-up. Uninitialized → offer `rem-graph init .`.
- `rem_graph_explore`: pass a dir path, 2–4 names, OR one plain sentence (no mixed prose). Miss ≠ absence.
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn all_tools() -> HashSet<String> {
        crate::schemas::TOOL_NAMES
            .iter()
            .map(|name| crate::schemas::short_name(name).to_string())
            .collect()
    }

    #[test]
    fn supported_languages_excludes_unknown_and_godot_artifacts() {
        let names = supported_language_names();
        assert!(
            !names.contains(&"unknown"),
            "the sentinel is not a language"
        );
        for artifact in ["godot_scene", "godot_resource", "godot_project"] {
            assert!(
                !names.contains(&artifact),
                "{artifact} is a Godot project artifact, not a language"
            );
        }
        assert!(names.contains(&"gdscript"), "GDScript itself IS a language");
        assert_eq!(
            names.len(),
            Language::ALL.len() - 4,
            "exactly `unknown` + the three Godot artifact kinds are excluded"
        );
    }

    #[test]
    fn supported_language_names_are_unique_and_ordered_like_the_registry() {
        let names = supported_language_names();
        let mut deduped = names.clone();
        deduped.dedup();
        assert_eq!(names, deduped, "no duplicates");
        let from_registry: Vec<&str> = Language::ALL
            .iter()
            .copied()
            .filter(|l| *l != Language::Unknown && !l.is_godot_non_script_file())
            .map(Language::as_str)
            .collect();
        assert_eq!(
            names, from_registry,
            "the list must be derived from the registry, not a hand-kept copy"
        );
    }

    /// #671 — the instructions must NAME the supported languages, and the count
    /// must come from this build's registry rather than upstream's "30+" prose.
    #[test]
    fn instructions_list_the_supported_languages_from_the_registry() {
        let text = render_server_instructions(&all_tools());
        assert!(
            text.contains("## Supported languages"),
            "instructions must carry a supported-language section"
        );
        let names = supported_language_names();
        assert!(
            text.contains(&format!("these {} languages", names.len())),
            "the count must be the registry's, got: {text}"
        );
        for name in names {
            assert!(text.contains(name), "language {name} must be named");
        }
        assert!(
            !text.contains("30+"),
            "upstream's hardcoded count must not be copied"
        );
    }

    #[test]
    fn instructions_keep_the_header_sections_and_end_with_one_newline() {
        let text = render_server_instructions(&all_tools());
        assert!(
            text.starts_with("# RemGraph — code intelligence over an indexed knowledge graph"),
            "the RemGraph header must lead"
        );
        assert!(
            text.contains("## Tool selection by intent"),
            "the tool-selection section must be present"
        );
        assert!(
            text.ends_with('\n') && !text.ends_with("\n\n"),
            "single trailing newline"
        );
    }

    #[test]
    fn instructions_announce_a_surface_without_a_core_tool() {
        let notice = "**This session lists only these rem-graph tools: ";
        assert!(!render_server_instructions(&all_tools()).contains(notice));
        for core in CORE_TOOLS {
            let mut visible = all_tools();
            visible.remove(core);
            assert!(
                render_server_instructions(&visible).starts_with(notice),
                "{core}"
            );
        }
        let two = ["files", "impact"].map(String::from).into();
        assert!(
            render_server_instructions(&two)
                .starts_with(&format!("{notice}`rem_graph_impact`, `rem_graph_files`.**"))
        );
        assert!(
            render_server_instructions(&HashSet::new()).starts_with(&format!("{notice}none.**"))
        );
    }

    /// The instructions are loaded into every session's context, like the tool
    /// definitions: raise this only for a new tool or language.
    #[test]
    fn instructions_stay_within_their_size_budget() {
        let text = render_server_instructions(&all_tools());
        let bytes = text.len();
        assert!(bytes <= 3_000, "instructions grew to {bytes} bytes");
        assert!(
            text.contains("(root-relative path)"),
            "Markdown instructions must retain root-relative path warning"
        );
        assert!(
            text.contains("Use `rg` for literal text."),
            "Markdown instructions must retain rg guidance for literal body text"
        );
        assert!(
            text.contains("`query` to filter"),
            "flow instructions must advertise query filter"
        );
    }

    #[test]
    fn instructions_name_only_listed_optional_tools() {
        let visible: HashSet<String> = [
            "explore", "node", "search", "callers", "impact", "semantic", "files",
        ]
        .map(String::from)
        .into();
        let text = render_server_instructions(&visible);
        for hidden in ["rem_graph_status", "rem_graph_flow", "rem_graph_callees"] {
            assert!(!text.contains(hidden), "{hidden} is not listed");
        }
        assert!(text.contains("`rem-graph status .` also lists pending files"));
        assert!(text.contains("rem_graph_impact") && text.contains("rem_graph_files"));

        let all = render_server_instructions(&all_tools());
        for name in ["status", "flow", "callees", "impact", "files"] {
            assert!(all.contains(&format!("`rem_graph_{name}`")), "{name}");
        }
        assert!(!all.contains("`rem-graph status .`"));
        assert!(!text.contains("{status}") && !all.contains("{status}"));
        for rendered in [&text, &all] {
            assert!(
                !rendered.lines().any(|line| line.starts_with(['?', '!'])),
                "a tag leaked into the output"
            );
        }
    }
}
