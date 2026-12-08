# Choose evidence for the question

Lifecycle commands take a positional project path (`rem-graph sync .`). Research
commands use `-p`: `rem-graph search EnrollmentService -p .`. Do not append
the worktree as a second target. A syntax or routing error is not a miss.

- **Definition:** `rem_graph_node` is symbol-first: pass `symbol` or
  `symbols: [...]` (up to 10 in one call; CLI: `rem-graph node a b -f x.ts -p .`)
  for verbatim bodies (`includeCode` defaults to `true`) plus a compact
  file-grouped caller/callee trail (`trail: false` / `--no-trail` omits it;
  internal edges between batch symbols are dropped). Use `rem_graph_search` when
  you only know a partial name, and `rg -F` when a name misses. Disambiguate by
  qualified name, `file`, or `node.id` before following edges. In file mode,
  files longer than `[node] large_file_lines` (default 200) without `limit`
  return a symbol map with line ranges first; pass `symbols` or `offset`/`limit`
  (CLI: `--offset`/`--limit`, or pasted `path:start-end`) for targeted source.
- **Path or overview:** give `rem_graph_explore` a plain question, or just the
  related identifiers for a path between known symbols. Include an explicit
  source path when available. Follow up on relevant `Not shown above` entries;
  a capped answer is not an exhaustive call graph. An answer is several
  thousand tokens: ask once per area and read it, not once per keyword.
  Do not append an identifier to a plain question. In the comparison run that
  found a few more names but lost most of the files; ask the question and the
  name as two calls.
- **Size of an `explore` answer:** `mode: "skeleton"` lists files, symbols,
  signatures, line ranges and relationships with no source (6000 characters unless
  `maxChars` says otherwise). Follow it with `rem_graph_node(symbols: [...])`; a
  skeleton is not source you have read. `maxChars`, at least 2000, caps either
  mode (CLI: `--skeleton`, `--max-chars N`). A project can make the skeleton its
  default (`[explore] default_mode = "skeleton"` in `.rem-graph/config.toml`):
  when an answer says `Skeleton view` and you need the source, call `node`, or
  repeat over MCP with `mode: "full"` (the CLI has no flag for it).
- **Meaning:** use `rem_graph_semantic` with `maxSnippetLines: 0` for locations,
  then inspect a symbol with `node`. Read all five results: rank 1 is often
  wrong and the right range is often missing from the top five, so when none
  fits run `explore` on the same question. It needs the model and an English question
  (`rem-graph status --json`: `index.semantic.model`); without the model, plain
  questions locate almost nothing, so search by name or declared term instead.
  `score` is relative rank, not confidence;
  `matched` lists query terms in the text or path. For `MAP-REG-01`, query the
  code alone and look for `map-reg-01`, not just `reg`. Use `rg -F` on source
  to verify a case-sensitive literal or find all occurrences.
- **Dependencies:** use `rem_graph_callers` or `rem_graph_callees` for direct
  edges and `rem_graph_impact` for transitive dependents. Calls do not list
  everything a change touches: specs, exports, config and event handlers are
  often not callers. Check the declared flow (`rem_graph_flow`) and `rg` for them. Neither a semantic
  hit nor a declared flow step proves a call. Use `rem_graph_files` to list
  indexed paths, not to establish that no other file exists on disk.

If the stale banner names files, read those files in the selected worktree.
For files you edited, `rem-graph sync .` takes seconds and makes the graph
current, so sync rather than read around the gap.
A stale semantic hit can omit `matched` and content; omission is different
from no matched terms. A `RECOVERING` banner without paths qualifies the whole
answer: wait for catch-up or verify the source on which the answer depends.
