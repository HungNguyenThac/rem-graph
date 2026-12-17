# Project words (`terms`) and declared behavior (`flows`)

A **term** maps a team's phrase (domain vocabulary or a language different from
the code's) to code identifiers for `search`, `semantic`, and `explore`. A
**flow** names the ordered steps of a business behavior, including non-call
handoffs such as events, queues, jobs, config, and tests. A flow's `phrases`
surface the flow without changing what is searched.

## Use `flows` and `terms` without extra round-trips

Flows and terms ride along on the tools you already call:

- `rem_graph_search` resolves matching `terms.json` phrases directly to their
  declared definitions, printing a `> Terms applied:` line (and stale target
  warnings when a target is missing; `rem-graph search --json` keeps stdout as a
  JSON array and writes warnings to `stderr`).
- `rem_graph_semantic` (default `maxSnippetLines: 0`) includes `terms`
  (`[{"phrase", "names", "missing"?}]`) and `flows` matching either query
  phrases or located chunks.
- `rem_graph_node` and `rem_graph_impact` append a `### Business flows` section
  whenever a returned symbol belongs to a declared flow.
- `rem_graph_explore` opens with `### Flows this question names` for multi-word
  phrase matches (showing steps, roles, locations, `via`, and `note` ahead of
  source) and appends `### Business flows` for remaining matches.

For a task framed around a business process, query directly with
`rem_graph_flow(query: "<topic>")` (when one flow clearly dominates the score,
it returns that top-1 flow's full skeleton inline in 1 turn plus up to 5 other
matching flows; otherwise it returns the filtered list so you can follow up with
`rem_graph_flow(id: "...")`). Omit `id`/`query` to list all flows (CLI:
`rem-graph flows list --query <topic> -p .` and `rem-graph flows show <id> -p .`).
MCP `tools/list` exposes `rem_graph_flow` only when the default project declares
at least one flow (direct `rem_graph_flow` calls and CLI commands always work).

## Handling vocabulary misses and stale terms

Only a declared term bridges words absent from the code: the embedding model
does not reliably translate domain slang or another language, and flow phrases
do not expand queries.

- Watch `semantic`'s `terms[].missing` list and `explore`'s warning
  (`Term "<phrase>" names <name>, which the index does not define.`) — a stale
  target skews ranking immediately.
- When a user's words miss but the code is found under another name, confirm the
  symbol with `search`, then propose the phrase/name pair in read-only work.
- For an authorised edit, read `rem-graph terms guide`, update
  `.rem-graph/terms.json` (or `[terms] file` in `config.toml`), and repeat the
  original question. `terms` reports what expanded, not whether the hit is right.

## Working with declared flows

- Verify that a suggested flow actually matches the request, then **extend its
  existing steps** instead of building parallel logic beside it.
- To declare a new flow, run `rem-graph flows guide` and add a matching `term`
  pointing to the flow's entry symbol for each of its phrases (so `search`,
  `semantic`, and `explore` can locate it too).
- `rem-graph flows draft` follows resolved call edges only — verify step order
  and add real non-call handoffs (`via`, events, queues, jobs, tests) before
  importing. Declarations live in `.rem-graph/flows/` unless `[flows] dir`
  overrides it.

## Post-edit verification

Run the relevant checks when a change affects a flow or term, or when CI
requires them. If a check needs updated code, let the watcher catch up or sync
the intended worktree. If sync is blocked, verify the change on disk and note
that checks against the old index cannot confirm it.

```bash
rem-graph flows touched -p .
rem-graph flows check -p .
rem-graph terms check -p .
```

`touched` flags declarations by changed file, not transitive impact. Qualify
ambiguous steps, update moved paths, and replace missing term targets. Inspect
new guards, jobs, or tests yourself: validation cannot detect an undeclared
step. Edits to `.rem-graph/terms.json` or `.rem-graph/flows/` take effect on the
next query with no `sync`. Body-only code edits rarely require declaration
changes.
