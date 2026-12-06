//! Server-level instructions emitted in the MCP `initialize` response.
//!
//! Ported from the upstream `SERVER_INSTRUCTIONS`
//! (`upstream mcp/server-instructions.ts:18-78`), captured from the
//! LIVE built server (`upstream bin/rem-graph.js serve --mcp`) so
//! the byte content matches what `initialize` returned. The MCP client surfaces
//! this in the agent's system prompt (see that file's doc comment).
//!
//! One section is NOT upstream text: "Supported languages" (#671) is GENERATED
//! from this build's own [`Language`] registry by [`server_instructions`], so it
//! can never drift from what the binary actually parses. Upstream hardcodes a
//! "30+" prose count; a copied number would silently go stale the next time a
//! grammar lands.

use rem_graph_core::types::Language;
use std::sync::OnceLock;

/// The instructions returned in `initialize.result.instructions`: the static
/// body plus the generated supported-language section.
pub fn server_instructions() -> &'static str {
    static RENDERED: OnceLock<String> = OnceLock::new();
    RENDERED
        .get_or_init(|| format!("{SERVER_INSTRUCTIONS_BODY}{}", render_supported_languages()))
        .as_str()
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
         not indexed, so no rem-graph tool can see it — reach for Read there.\n",
        names.len(),
        names.join(", ")
    )
}

/// The static, upstream-derived body of the instructions.
const SERVER_INSTRUCTIONS_BODY: &str = r#"# RemGraph — code intelligence over an indexed knowledge graph

RemGraph is a SQLite knowledge graph of every symbol, edge, and file in
the workspace — pre-computed structure you would otherwise re-derive by
reading files (cached intelligence: thousands of parse/trace decisions you
don't pay to re-reason each run). Reads are sub-millisecond; the index lags
writes by ~1s through the file watcher. Reach for it BEFORE *and* while
writing or editing code — not just for questions: one call returns the
verbatim source PLUS who calls it and what it affects, so you edit with the
blast radius in view. More accurate context, in far fewer tokens and
round-trips than reading files yourself.

## Use rem-graph instead of reading files — for questions AND edits

Whether you're answering "how does X work" or implementing a change (fixing
a bug, adding a feature), reach for rem-graph before you Read. For
understanding, answer DIRECTLY — usually with ONE `rem_graph_explore` call.
`rem_graph_explore` takes either a natural-language question or a bag of
symbol/file names and returns the verbatim source of the relevant symbols
grouped by file, so it is Read-equivalent and most often the ONLY
rem-graph call you need. RemGraph IS the pre-built search index — so
delegating the lookup to a separate file-reading sub-task/agent, or
running your own grep + read loop, repeats work rem-graph already did and
costs more for the same answer. Reach for raw Read/Grep only to confirm a
specific detail rem-graph didn't cover. A direct rem-graph answer is
typically one to a few calls; a grep/read exploration is dozens.

## Tool selection by intent

- **Almost any question — "how does X work", architecture, a bug, "what/where is X", or surveying an area** → `rem_graph_explore` (PRIMARY — call FIRST; ONE capped call returns the verbatim source of the relevant symbols grouped by file; most often the ONLY call you need)
- **"How does X reach/become Y? / the flow / the path from X to Y"** → `rem_graph_explore`, naming the symbols that span the flow (e.g. `mutateElement renderScene`) — it surfaces the call path among them, including dynamic-dispatch hops (callbacks, React re-render, JSX children) grep can't follow
- **"What is the symbol named X?" (just its location)** → `rem_graph_search`
- **Locating code by MEANING when you do not know its names** (the words differ from the identifiers) → `rem_graph_semantic`: file paths, line ranges and snippets only, no graph. Then pass the names it finds to `rem_graph_explore` to trace the flow. Already know the names? Skip it and call `rem_graph_explore` directly
- **"What calls this?" / "What does this call?" / "What would changing this break?"** → `rem_graph_callers` / `rem_graph_callees` / `rem_graph_impact`
- **Reading a source FILE (any time you'd use the `Read` tool)** → `rem_graph_node` with a `file` path and no `symbol`. It returns the file's **current source with line numbers — the same `<n>\t<line>` shape `Read` gives you, safe to `Edit` from** — narrowable with `offset`/`limit` exactly like `Read`, PLUS a one-line note of which files depend on it. Same bytes as `Read`, faster (served from the index), with the blast radius attached. Use it **instead of `Read`** for indexed source files; fall back to `Read` only for what rem-graph doesn't index (configs, docs). Pass `symbolsOnly: true` for just the file's structure.
- **About to read or edit a symbol you can name (or whose exact node ID you have)** → `rem_graph_node` with that `symbol` (SECONDARY — the after-explore depth tool): the verbatim source (`includeCode: true`) PLUS its caller/callee trail, so before changing it you see what calls it and what your edit would break. For an OVERLOADED name it returns EVERY matching definition's body in one call, so you never Read a file to find the right overload
- **"What takes part in business behavior X?" / about to extend one** → `rem_graph_flow`: the project's declared flows, or with an `id` one flow's steps in run order. Answers from the other tools already name the flow a shown symbol belongs to
- **"What's in directory X?"** → `rem_graph_files`
- **"Is the index ready / what's its size?"** → `rem_graph_status`

## Common chains

- **Flow / "how does X reach Y"**: ONE `rem_graph_explore` with the symbol names spanning the flow — it surfaces the call path among them (riding dynamic-dispatch hops) AND returns their source. No need to reconstruct the path with `rem_graph_search` + `rem_graph_callers`.
- **Onboarding / understanding any area**: ONE `rem_graph_explore` is usually the whole answer. Only follow up — `rem_graph_node` for a specific symbol — if something is still unclear.
- **Refactor planning**: `rem_graph_search` → `rem_graph_callers` → `rem_graph_impact`. The blast-radius answer comes from impact, not from walking callers manually.
- **Debugging a regression**: `rem_graph_callers` of the suspected symbol; widen with `rem_graph_impact` if an unexpected call appears.

## Anti-patterns

- **Trust rem-graph's results — don't re-verify them with grep.** They come from a full AST parse; re-checking with grep is slower, less accurate, and wastes context.
- **Don't grep first** when looking up a symbol by name — `rem_graph_search` is faster and returns kind + location + signature.
- **Don't chain `rem_graph_search` + `rem_graph_node`** to understand an area — ONE `rem_graph_explore` returns the relevant symbols' source together in a single round-trip.
- **Don't loop `rem_graph_node` over many symbols** — one `rem_graph_explore` call returns them all grouped by file, while each separate call re-reads the whole context and costs far more. Use `rem_graph_node` for a single symbol.
- **Don't reach for the `Read` tool on an indexed source file** — `rem_graph_node` with a `file` reads it for you (same `<n>\t<line>` source, `offset`/`limit` like Read, faster, with its blast radius), and with a `symbol` it returns the source plus the caller/callee trail. Reach for raw `Read` only for what rem-graph doesn't index (configs, docs) or when the staleness banner flags a file as pending re-index.
- **After editing, check the staleness banner.** When a tool response starts with "⚠️ Some files referenced below were edited since the last index sync…", the listed files are pending re-index — Read those specific files for accurate content. Every file NOT in that banner is fresh, so still trust rem-graph. `rem_graph_status` also lists pending files under "Pending sync".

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
        let text = server_instructions();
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
        let text = server_instructions();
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
}
