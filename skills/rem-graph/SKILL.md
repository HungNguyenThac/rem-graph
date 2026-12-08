---
name: rem-graph
description: >
  Use RemGraph before grep in an indexed repository: find where a feature or
  symbol is implemented, who calls it, what a change would break, which declared
  business flow (entry, events, jobs, tests) a task belongs to, or why a worktree
  sees different code than main. Also for index status, query terms (the team's
  words for code) and flow declarations.
---

# RemGraph

Run `rem-graph status . --json` in the requested worktree first (MCP:
`rem_graph_status` with `projectPath`). A `.rem-graph/` directory alone does not
establish readiness. Follow the reported recovery guidance; do not create,
replace or drop an index merely to answer a research question. If the CLI is
unavailable, use the configured MCP tools or state the limitation. Note
`index.semantic.model`: when it is false, plain questions locate almost nothing,
so work from names and declared terms.

A session may list only some of the MCP tools. For one it does not list, use the
CLI: `status`, `callees`, `impact`, `files`, `flows list` and `flows show <id>`.

## Workflow for a task

1. **Known name(s):** `node` directly (`symbol` or `symbols: [...]`, up to 10 in
   one call; bodies are returned by default with a compact file-grouped trail,
   pass `trail: false` to omit, `file` to pin). For partial names, run `search`
   first. In file mode, files over `[node] large_file_lines` (default 200)
   without `limit` return a symbol map with line ranges first; pass `symbols` or
   `offset`/`limit` for targeted source. When a name misses, try `rg -F` before
   concluding.
2. **Only the behavior is known:** one `explore` with a plain English question
   per area. If the answer opens with `Flows this question names`, those steps are
   the work area: extend them instead of writing beside them. Do not append an
   identifier to the question; ask for the name in a second call. To locate
   before reading, ask for a skeleton (`mode: "skeleton"`, CLI `--skeleton`):
   symbols, line ranges and relationships without source. Then `node` the symbols
   you need.
3. **Still unsure where:** `semantic` with `maxSnippetLines: 0`. Read all five
   results, not just the first. If none fits, run `explore` on the same question.
4. **Before editing:** `impact` on the symbol you change. Calls are not the whole
   change: specs, exports, config and event handlers are often not callers. Get
   them from the declared flow (`rem_graph_flow`) and from `rg`.
5. **The user's words missed but the code was found under other names:** confirm
   the name with `search`, then propose the phrase and its entry symbol as a term
   (add it only when authorised). A flow's phrases do not change what is searched.
6. **After editing code:** `rem-graph sync .` (seconds), then `flows touched`,
   `flows check` and `terms check`.

| Tool             | Good for                                        | Do not rely on it for                  |
| ---------------- | ----------------------------------------------- | -------------------------------------- |
| `search`, `node` | a known name; direct callers and callees        | meaning, or proof that code is absent  |
| `explore`        | an area from a plain question; calls from there | a question with an identifier added    |
| `semantic`       | ranked code ranges (English, model installed)   | rank 1 as the answer                   |
| `impact`         | transitive dependents                           | files that do not call (specs, config) |
| `rem_graph_flow` | the declared parts of a behavior, handoffs too  | proof that two steps call each other   |

## Read more when

- **Paths, limits, stale answers:** [query evidence](references/queries.md).
- **A branch, worktree or parent question, or root and child disagree:**
  [layers and lenses](references/layers.md).
- **A phrase misses, a flow matches, or a change renames a symbol or adds a step
  to a business process:** [terms and flows](references/vocabulary.md). Another
  language than the code's needs a term, not a rephrase.

Prefer the graph for indexed source and relationships. Use the worktree itself
for excluded files, exact text, and edits not yet indexed. A miss is not proof of
absence. Respect repository instructions and the scope of the request.
