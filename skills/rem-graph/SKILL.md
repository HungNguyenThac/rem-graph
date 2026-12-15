---
name: rem-graph
description: >
  Use RemGraph for structural questions in an indexed repository: inspect
  known symbols, callers or blast radius; locate unknown behavior cheaply by
  meaning before drilling down; trace cross-file call flows; inspect declared
  business flows (entries, events, jobs, tests) and query terms; or diagnose
  worktree layers and index status.
---

# RemGraph

For “who calls this symbol?”, use `callers`. For “where does this exact text
still occur?”, use `rg -F -- 'OldName'` directly in the intended worktree,
including for strings, comments and config after a rename.

Start with the narrowest, lowest-token tool and escalate only when needed. Check
index health once per worktree/session — or on errors, unexpected misses, or a
stale/`RECOVERING` banner — via `rem-graph status .` (compact health & pending
check; pass `-v` or `--json` only when full stats or fields such as
`index.semantic.model` are needed; MCP: `rem_graph_status` if exposed). A
`.rem-graph/` directory alone does not prove readiness; follow reported recovery
steps and never create, replace or drop an index for research. If
`index.semantic.model` is `false`, semantic queries use BM25 only, so rely on
names, `terms`, and declared flows.

A session lists only some MCP tools, and which ones depends on its
configuration (`rem_graph_flow` is listed only when the default project declares
at least one flow). If a tool is deferred, load it by name with the client's
tool search (for example, `rem_graph_node`). If unavailable, use the CLI:
`status`, `callers`, `callees`, `impact`, `files`, `flows list [--query <text>]`
and `flows show <id>` (`--outline`, or `rem_graph_flow` with `detail: "outline"`,
for the shape only; read the whole flow before changing it).

## Escalation workflow

1. **Known name -> `node`, `callers`, or `impact`:**
   - **Symbols:** call `node` directly with `symbol` for a single target, or
     `symbols: [...]` for 2–10 targets in **one** call (streaming up to 24,000
     characters at target boundaries). **Never issue parallel or looped
     single-symbol `rem_graph_node` calls in the same turn** — always combine
     2–10 targets into one `symbols: [...]` call. Bodies and a compact
     caller/callee trail come by default; pass `includeCode: false` for
     signature and edges only, `trail: false` to drop the trail. Pin overloaded
     names with `file#Symbol`, `file` (`line` with one `symbol`), or a `node.id`
     — heavily overloaded names (>10 single, >3 in a batch) return a compact
     location list instead of dumping files.
   - **Sibling batching across a feature directory:** once `explore "<dir>"`
     lists sibling files/symbols, fetch them in **one** cross-file batch via
     `rem_graph_node(symbols: ["PageA.tsx#PageA", "PageB.tsx#PageB", "api.ts#ContractType"])`
     — omit top-level `file` (passing top-level `file` intersects with every
     entry). Pass `trail: false` when batching 3+ large pages near the 24,000-char
     cap so more bodies fit in one turn.
   - **Files:** pass `file` alone instead of `Read`. A call without `limit` on a
     file above `[node] large_file_lines` (default 200) returns a symbol map with
     line ranges; follow with `symbols` or `offset`/`limit`. To compare
     parameter or return types across declarations, add `fullSignatures: true`
     (CLI `--full-signatures`). If you already know the symbol, read it directly.
   - **Markdown** (`.md`, `.mdx`, `.markdown` — root-relative path): never call
     unbounded `Read`/`read_file` on in-repo Markdown for research. Pick the
     narrowest tier:
     1. **Known section(s) (1-turn):** pass heading prefixes (`>= 3` chars) or
        section numbers directly — `rem_graph_node(file: "<doc.md>", symbols: ["Phase 39"])`
        or `symbols: ["10", "11"]` (CLI: `rem-graph node "Phase 39" "10" -f <doc.md> -p .`).
     2. **Unknown structure (2-turn):** inspect headings first with
        `symbolsOnly: true` (CLI: `rem-graph node <doc.md> --symbols-only -p .`),
        then batch the needed sections in one `symbols: [...]` call.
     3. **Literal text in body or headingless doc:** locate lines with `rg -n`
        then read via `rem_graph_node(file: "<doc.md>:start-end")`. Use a
        bounded line-range `Read`/`read_file` only right before `Edit`/`edit_file`
        (or for unindexed non-Markdown files such as `.prisma`/`.sql`).
   - **Who calls it:** call `callers` (pass `file` to narrow overloads).
   - **Before editing/refactoring:** run `impact` for transitive dependents. If MCP
     does not expose `impact`, use `rem-graph impact <symbol> -p .`. Do not
     substitute `callers`: it reports direct callers only. Pair `impact` with the
     declared flow and `rg` for non-call dependents (specs, config, exports, event handlers).
   - **Partial name, `Type::method`, or domain phrase (`terms.json`):** `search`
     first (locations only; bridges `terms.json` and qualified names, and emits
     a `> Batch read: rem_graph_node(symbols: [...])` hint when returning two or
     more definitions), then batch `node` / `callers` / `impact`. Verify misses
     with `rg -F`.
2. **Unknown name -> `semantic` first (default `maxSnippetLines: 0`):**
   - For a named business process, filter cheaply with `rem_graph_flow(query: "<topic>")`
     or list compactly with `rem_graph_flow()` (CLI: `rem-graph flows list --query <topic> -p .`
     when unlisted), then `rem_graph_flow(id)` for steps and non-call handoffs.
   - Otherwise run `semantic` (defaults to `maxSnippetLines: 0` — locations,
     `symbols`, `matched`, `related`, `terms`, `flows`, and `batchRead` with
     minimal tokens; omit `maxSnippetLines` unless snippets are needed). Read
     all five results, not just rank 1.
   - Drill down in one batch `node(symbols: [...])` call (or `rem_graph_flow(id)`
     if a flow matched, or `callers` / `impact` on located symbols or `file:start-end`).
   - If semantic is disabled, unmodeled, or non-English with no term, fall back
     to `rem_graph_flow`, `search` on candidate names/terms, or `rg -F`.
3. **Cross-file paths or an area overview -> only now use `explore`:**
   - **Skeleton by default:** `explore` defaults to `mode: "skeleton"` (6,000
     characters by default, or `[explore] max_chars` for skeleton) and returns
     files, symbols, line ranges, blast radius, and relationships without source,
     ending with a batch `rem_graph_node(symbols: [...])` hint. Then `node` the
     symbols that matter.
   - **Full source** (`mode: "full"`, CLI `--full`, or
     `REM_GRAPH_EXPLORE_MODE=full` / `[explore] default_mode = "full"`) costs
     several thousand tokens (a 13K–24K character budget by repo size). Ask for
     it when you need many bodies along one path, including dynamic dispatch
     (callbacks, JSX, re-renders). `maxChars` (`--max-chars`) caps either mode.
   - **Directory overview fast-path:** pass a single repo-relative directory
     path (for example, `rem_graph_explore("apps/api/src/modules/analytics")`) to
     outline files, subdirectories, and symbols directly via covering index
     without scanning the whole graph; then batch-read siblings with
     `rem_graph_node(symbols: ["fileA#SymA", "fileB#SymB"])` (no top-level `file`).
   - Have 2–4 key symbols? Pass **only those names** for the direct graph path.
     Otherwise ask **one plain English question** per area — never mix
     identifiers into prose (ask names separately). Pass `maxFiles` when scope
     is narrow.
   - If the answer opens with `Flows this question names`, extend those steps
     instead of writing beside them.
   - For research, do not re-read fresh verbatim source from `node` or
     `explore(mode: "full")`. A skeleton is not source. If the client requires
     `Read` before `Edit`, use `Read` with `offset` and `limit` for just the
     lines you will edit.
4. **Maintain `terms` and `flows`:**
   - Read the flows that `semantic`, `node`, `impact` and `explore` name, and
     the `terms` (with `missing` targets) that `search`, `semantic`, and
     `explore` report. When user words miss but code exists under another name,
     confirm with `search` and propose a term (edit only when authorised). Flow
     phrases do not change search.
   - Refresh only if the next step needs the edited graph. Let an active watcher
     catch up; otherwise sync the intended worktree if it can sync. If blocked
     (for example, a dirty root with child layers), verify the edits on disk.
     Run flow or term checks only for relevant changes or when CI requires them.

| Tool             | Best for                                                                | Watch out for                                                     |
| ---------------- | ----------------------------------------------------------------------- | ----------------------------------------------------------------- |
| `node`           | batch up to 10 symbols (`file#Symbol`, no top-level `file`), or a slice | overloaded names (`file#Symbol`); `trail: false` on large batches |
| `node` on `.md`  | 1-turn `symbols: ["Phase 39"]`/`["10"]`, else `symbolsOnly: true`       | basenames; body literal search (`rg -n` → `doc.md:start-end`)     |
| `callers`        | direct callers of a known symbol                                        | manual transitive walks (use `impact`)                            |
| `impact`         | transitive blast radius                                                 | non-call files (specs, config, event handlers)                    |
| `search`         | partial name, `Type::method`, `terms.json` phrase, or `kind`            | free-form meaning without a term; misses ≠ absent                 |
| `semantic`       | unknown name (locations-only by default, returns `batchRead`)           | rank 1 alone; empty `matched`; `model: false`                     |
| `rem_graph_flow` | compact list, `query` filter, or one `id`'s steps (when declared)       | assuming declared steps call each other                           |
| `explore`        | dir fast-path or skeleton to locate; `mode: "full"` for call paths      | single-symbol lookups; one call per keyword                       |

## Read more when

- **Flags, token caps, disambiguation, stale banners:** [query evidence](references/queries.md).
- **Branches, worktrees, parent pins, root/child drift:** [layers and lenses](references/layers.md).
- **Vocabulary misses, stale terms, adding/updating flows:** [terms and flows](references/vocabulary.md). Non-code languages need a `term`, not a rephrase.

Prefer the graph for indexed source and edges; use the worktree for excluded
code, exact literals, and unindexed edits (`node` reads Markdown even where
indexing excludes it). A miss is not proof of absence.
Respect repository instructions and request scope.
