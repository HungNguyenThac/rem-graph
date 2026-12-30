---
name: rem-graph
description: >
  Authoring and recovery playbook for RemGraph metadata and index operations.
  Load ONLY when creating, editing, or validating `.rem-graph/terms.json` or
  `.rem-graph/flows/*.json`, diagnosing worktree layers/parent pins/drift, or
  recovering a stale/broken index. Do NOT load for code search, symbol reading,
  caller/impact lookup, reading or tracing existing flows or domain terms, or
  code edits when RemGraph MCP tools are connected (MCP initialize instructions
  already cover daily usage).
---

# RemGraph — Authoring, Maintenance & Recovery

> **Scope:** Everyday code navigation, symbol reading, caller lookup, and
> refactoring are covered by the MCP server's `initialize` instructions. Use
> this skill only for authoring/maintaining `.rem-graph/terms.json` and
> `.rem-graph/flows/*.json`, diagnosing worktree layers, recovering an index,
> or running CLI fallbacks when MCP is unavailable.

## 1. Authoring & maintaining `terms.json`

Use domain terms when users refer to code with domain slang or non-English
vocabulary absent from identifiers (flow phrases do not expand search):

- Watch `rem_graph_semantic`'s `terms[].missing` list and `rem_graph_explore`'s
  `Term "<phrase>" names <name>, which the index does not define.` warning.
- Confirm the real target identifier with `rem_graph_search` before adding or
  updating an entry (in read-only tasks, propose the change rather than writing).
- Keep a phrase to two or three words people really say, and add no word only to
  tell modules apart: one phrase may name entry points in several modules.
- Write `Class.method`, not `method`, and the main name first: `semantic` gives
  its last result to the first name defined in exactly one place.
- Read the schema and conventions with `rem-graph terms guide`, edit
  `.rem-graph/terms.json` (or `[terms] file` in `.rem-graph/config.toml`), and
  validate with:

```bash
rem-graph terms check -p .
```

Edits to `terms.json` take effect on the next query with no `sync`.

## 2. Authoring & maintaining `flows/*.json`

Declared flows document ordered business steps across call and non-call
handoffs (events, queues, jobs, config, tests):

- Read `rem-graph flows guide` before authoring new declarations in
  `.rem-graph/flows/` (or `[flows] dir` in `config.toml`).
- Seed a starting skeleton from resolved call edges with
  `rem-graph flows draft <entry-symbol> -p .`, verify step order, add real
  non-call handoffs (`via`, events, queues, jobs, tests), and import with
  `rem-graph flows import`.
- Add a term for a flow phrase only when the code does not use its words, and
  point it to the flow's entry symbol so `search`, `semantic`, and `explore`
  also locate it.
- Validate after edits that move, rename, or restructure flow steps (body-only
  edits rarely require flow updates):

```bash
rem-graph flows touched -p .
rem-graph flows check -p .
```

## 3. Index health, recovery & worktree layers

Do not run `status` as Turn 1 when MCP is healthy and ready. Run diagnostics
only on errors, unexpected misses, stale/`RECOVERING` banners, or multi-worktree
setup:

- Check health and pending files with `rem-graph status .` (add `-v` or
  `--json` only when full stats or `index.semantic.model` are needed; MCP:
  `rem_graph_status` if listed).
- A `.rem-graph/` directory alone does not prove readiness; follow reported
  recovery steps and never initialize, rebuild, or drop an index unless the
  user asks or `status` explicitly requires it.
- Let an active watcher catch up (~1s) after edits; otherwise run
  `rem-graph sync .` on the intended worktree when allowed. If blocked (for
  example, a dirty root with child layers), inspect changed files directly on
  disk.

## 4. CLI fallback syntax (when MCP is absent or unlisted)

Lifecycle commands take a positional path (`rem-graph status .`,
`rem-graph sync .`, `rem-graph layers .`). Research commands take `-p`:
`rem-graph search "<sym>" -p .`, `rem-graph callers "<sym>" -p .`
(`--include-imports` for import-only files), `rem-graph impact "<sym>" -p .`,
`rem-graph node "fileA#SymA" "fileB#SymB" -p .`, `rem-graph flows list --query
"<topic>" -p .`, `rem-graph flows show <id> -p .`. Use `rg -F -- 'OldName'` for
exact literal text, strings, comments, or unindexed files.

## Read more when

- **Vocabulary misses, stale terms, adding/updating flows:** [terms and flows](references/vocabulary.md).
- **Branches, worktrees, parent pins, root/child drift:** [layers and lenses](references/layers.md).
- **Flags, token caps, disambiguation, stale banners:** [query evidence](references/queries.md).
