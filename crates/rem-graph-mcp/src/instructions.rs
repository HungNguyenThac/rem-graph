//! Server-level instructions emitted in the MCP `initialize` response.
//!
//! Ported from the upstream `SERVER_INSTRUCTIONS`
//! (`upstream mcp/server-instructions.ts:18-78`), captured from the
//! LIVE built server (`upstream bin/rem-graph.js serve --mcp`) so
//! the byte content matches what `initialize` returned. The MCP client surfaces
//! this in the agent's system prompt (see that file's doc comment).
//!
//! The body diverges from upstream in four ways: it follows the tools the session
//! lists ([`render_server_instructions`]), the `rem_graph_explore` text holds in
//! both its `full` and `skeleton` modes, it routes to the narrowest tool first,
//! as `skills/rem-graph/SKILL.md` does, where upstream says to call `explore`
//! first, and it sends Markdown reads to `rem_graph_node`.
//!
//! One section is NOT upstream text: "Supported languages" (#671) is GENERATED
//! from this build's own [`Language`] registry, so it
//! can never drift from what the binary actually parses. Upstream hardcodes a
//! "30+" prose count; a copied number would silently go stale the next time a
//! grammar lands.

use rem_graph_core::types::Language;
use std::collections::HashSet;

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
    let mut out = String::new();
    if !CORE_TOOLS.iter().all(|tool| visible.contains(*tool)) {
        out.push_str(&render_restricted_notice(visible));
    }
    for line in SERVER_INSTRUCTIONS_BODY.split_inclusive('\n') {
        let tag = line
            .strip_prefix(['?', '!'])
            .and_then(|rest| rest.split_once(' '));
        match tag {
            Some((tool, text)) => {
                if visible.contains(tool) == line.starts_with('?') {
                    out.push_str(text);
                }
            }
            None => out.push_str(line),
        }
    }
    let status = if visible.contains("status") {
        "rem_graph_status"
    } else {
        "rem-graph status ."
    };
    out = out.replace("{status}", status);
    out.push_str(&render_supported_languages());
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

fn render_supported_languages() -> String {
    let names = supported_language_names();
    format!(
        "\n## Supported languages\n\n\
         RemGraph extracts these {} languages ({}). A file outside this set is \
         not indexed, so no rem-graph tool can see it — reach for Read there. \
         Markdown is the exception: `rem_graph_node` reads it from disk.\n",
        names.len(),
        names.join(", ")
    )
}

/// The upstream-derived body of the instructions, before tool filtering.
const SERVER_INSTRUCTIONS_BODY: &str = r#"# RemGraph — code intelligence over an indexed knowledge graph

RemGraph is a SQLite knowledge graph of every symbol, edge, and file in
the workspace — pre-computed structure you would otherwise re-derive by
reading files (cached intelligence: thousands of parse/trace decisions you
don't pay to re-reason each run). Reads are sub-millisecond; the index lags
writes by ~1s through the file watcher. Reach for it BEFORE *and* while
writing or editing code — not just for questions: one call returns the
relevant symbols PLUS who calls them and what they affect, so you edit with
the blast radius in view. More accurate context, in far fewer tokens and
round-trips than reading files yourself.

## Use rem-graph instead of reading files — for questions AND edits

Whether you're answering "how does X work" or implementing a change (fixing
a bug, adding a feature), reach for rem-graph before you Read. Start with the
narrowest tool that answers: `rem_graph_node` for names you know,
`rem_graph_semantic` to find names you do not, and `rem_graph_explore` for how
symbols connect. `rem_graph_explore` takes either a natural-language question or
a bag of symbol/file names and returns the relevant symbols grouped by file. In
`skeleton` mode (the `mode` argument, or the project's `[explore] default_mode`)
it lists them without source: use it to locate, then fetch the bodies you need
with one `rem_graph_node` `symbols: [...]` call. In `full` mode it includes
their verbatim source, so it is Read-equivalent: ask for that when you need many
bodies along one path. RemGraph IS the pre-built search index — so
delegating the lookup to a separate file-reading sub-task/agent, or
running your own grep + read loop, repeats work rem-graph already did and
costs more for the same answer. Reach for raw Read/Grep only to confirm a
specific detail rem-graph didn't cover. A direct rem-graph answer is
typically one to a few calls; a grep/read exploration is dozens.

## Tool selection by intent

- **About to read or edit known symbol(s) (by name or exact node ID)** → `rem_graph_node` with `symbol` or `symbols: [...]` (up to 10 in one call; `includeCode` defaults to `true`, pass `trail: false` to omit trails, pass `file` to pin overloaded names): returns verbatim source PLUS a compact caller/callee trail grouped by file, so you inspect only the symbols you need instead of whole files. For a container (class/interface), it returns a member outline ready for a `symbols` follow-up
- **Reading a specific source FILE slice (or small file)** → `rem_graph_node` with `file` alone (path, basename, or `path:start-end`). Files up to `[node] large_file_lines` (default 200) or calls with an explicit `limit` return `<n>\t<line>` source plus dependents; larger files without `limit` return a symbol map with line ranges so you can fetch specific symbols via `symbols: [...]` or slice with `offset`/`limit`. Pass `symbolsOnly: true` for just the symbol map. Fall back to `Read` for unindexed non-Markdown files (configs) or when you must inspect an edited file before editing
- **Reading Markdown docs** (`.md`, `.mdx`, `.markdown`) → `rem_graph_node` with `file` (path from the project root). Past `[node] large_file_lines` it returns a heading outline with line ranges: then pass `symbols: ["<heading or section number>"]` for just those sections. To find a literal string in docs, use `rg`
- **"What calls this?"** → `rem_graph_callers`
?callees - **"What does this call?"** → `rem_graph_callees`
?impact - **"What would changing this break?"** → `rem_graph_impact`
- **"What is the symbol named X?" (just its location)** → `rem_graph_search`
- **Locating code by MEANING when you do not know its names** (the words differ from the identifiers) → `rem_graph_semantic` with `maxSnippetLines: 0`: file paths, line ranges and symbol names, no graph. Read all five results, then drill down with `rem_graph_node`. When semantic search is off, search candidate names with `rem_graph_search` or ask `rem_graph_explore` one plain sentence
- **"How does X reach/become Y? / the flow / the path from X to Y"** → `rem_graph_explore`, naming the symbols that span the flow (e.g. `mutateElement renderScene`) — it surfaces the call path among them, including dynamic-dispatch hops (callbacks, React re-render, JSX children) grep can't follow
- **"How does this area work?" / architecture / surveying an area** → `rem_graph_explore` with one plain sentence, `mode: "skeleton"` first, then `rem_graph_node` for the bodies that matter
?flow - **"What takes part in business behavior X?" / about to extend one** → `rem_graph_flow`: the project's declared flows, or with an `id` one flow's steps in run order. Answers from the other tools already name the flow a shown symbol belongs to
?files - **"What's in directory X?"** → `rem_graph_files`
?status - **"Is the index ready / what's its size?"** → `rem_graph_status`

## Common chains

- **Flow / "how does X reach Y"**: ONE `rem_graph_explore` with the symbol names spanning the flow — it surfaces the call path among them (riding dynamic-dispatch hops) AND shows those symbols. No need to reconstruct the path with `rem_graph_search` + `rem_graph_callers`.
- **A bug or change where you know no names**: `rem_graph_semantic` → `rem_graph_node` on what it finds → `rem_graph_callers`.
?impact - **Refactor planning**: `rem_graph_search` → `rem_graph_callers` → `rem_graph_impact`. The blast-radius answer comes from impact, not from walking callers manually.
?impact - **Debugging a regression**: `rem_graph_callers` of the suspected symbol; widen with `rem_graph_impact` if an unexpected call appears.
!impact - **Refactor planning / debugging a regression**: `rem_graph_search` → `rem_graph_callers` of the symbol in question.

## Anti-patterns

- **Trust rem-graph's results — don't re-verify them with grep.** They come from a full AST parse; re-checking with grep is slower, less accurate, and wastes context.
- **Don't grep first** when looking up a symbol by name — `rem_graph_search` is faster and returns kind + location + signature.
- **Don't chain `rem_graph_search` + `rem_graph_node`** to understand an area — ONE `rem_graph_explore` returns the relevant symbols together in a single round-trip.
- **Reading several known symbols? Batch them in one `rem_graph_node` call** — pass `symbols: ["a", "b", "c"]` (with `file` if they live in one file) instead of looping single calls or reading whole files. Use `rem_graph_explore` when you need the call path across multiple files.
- **Don't dump whole large source files for lookup** — call `rem_graph_node` with `symbol`/`symbols` for the definitions you need, or pass `file` with `offset`/`limit` (or `symbolsOnly: true`). Reach for raw `Read` for unindexed non-Markdown files (configs) or when the staleness banner flags a file as pending re-index.
- **After editing, check the staleness banner.** When a tool response starts with "⚠️ Some files referenced below were edited since the last index sync…", the listed files are pending re-index — Read those specific files for accurate content. Every file NOT in that banner is fresh, so still trust rem-graph. `{status}` also lists pending files under "Pending sync".

## Limitations

- If a tool reports the project isn't initialized, `.rem-graph/` doesn't exist yet — offer to run `rem-graph init .` to build the index.
- Index lags file writes by ~1 second. A burst of many changes (a branch switch, a mass rename) or a sign that the OS dropped file events makes the watcher re-scan the whole project on its own, and responses can start with "⚠️ RemGraph auto-sync is RECOVERING" until that catch-up commits. Renames never need a rebuild: `rem-graph sync` reconciles the whole project when no watcher is running.
- Cross-file resolution is best-effort name matching; ambiguous calls may return multiple candidates.
- A natural-language `rem_graph_explore` query is seeded by `rem_graph_semantic`'s hybrid search when semantic search is on, and matched on names and indexed code words otherwise. Give it either 2-4 symbol names or one plain sentence: a long bag of names mixed with descriptive words is seeded by meaning and returns unrelated files. A miss proves nothing — rephrase, or name the symbols; an empty result reports word matches and may suggest indexed candidate names to retry with.
- No live correctness validation — that's still the TypeScript compiler / test suite / linter's job. RemGraph supplements those with structural context they don't have.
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
    fn instructions_keep_the_upstream_body_and_end_with_one_newline() {
        let text = render_server_instructions(&all_tools());
        assert!(
            text.starts_with("# RemGraph — code intelligence over an indexed knowledge graph"),
            "the upstream body must still lead"
        );
        assert!(
            text.contains("## Tool selection by intent"),
            "the upstream body must be preserved in full"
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
        let bytes = render_server_instructions(&all_tools()).len();
        assert!(bytes <= 10_000, "instructions grew to {bytes} bytes");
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
