# Choose evidence and control context cost

Lifecycle commands take a positional project path (`rem-graph sync .`,
`rem-graph status .`; pass `-v` or `--json` only when full stats or machine
fields are needed). Research commands take `-p`:
`rem-graph search EnrollmentService -p .`. Never append the worktree as a second
positional argument; a CLI syntax error is not a miss.

By default MCP `tools/list` shows `explore`, `node`, `search`, `callers`, and
`semantic`, adding `flow` only when the default project declares at least one
flow; `REM_GRAPH_MCP_TOOLS` replaces that set. A tool named below may not be
listed in your session: use the matching CLI command (`rem-graph <command> -p .`;
flows are `flows list` and `flows show <id>`).

## Pick the cheapest tool that answers the question

- **Known symbol or file (`node`, `search`):**
  - When you already know the exact name, call `rem_graph_node` directly instead
    of paying for `search` first. Pass `symbol`, or `symbols: [...]` for up to 10
    in one call (CLI: `rem-graph node a b -f x.ts -p .`, or inline `file#Symbol`
    pins per target such as `rem-graph node "src/a.rs#Foo" "src/b.rs#Bar" -p .`).
    For cross-file sibling batching (e.g., `PageA.tsx#PageA`, `PageB.tsx#PageB`,
    `api.ts#ContractType`), omit the top-level `file` argument (which intersects
    with every entry) and pass `trail: false` when batching 3+ large bodies so
    more targets fit within the 24,000-character batch cap. Bodies come whole
    when they all fit; otherwise, in a batch of 3+ targets, fresh bodies over
    120 lines (or 4.8 KB) fold to signature + numbered head + omission range +
    tail. A single `symbol` call stays within a 9,600-byte inline ceiling
    (closing code fences with exact `file`/`offset`/`limit` continuation; set
    `maxChars: 0`, `REM_GRAPH_NODE_MAX_CHARS=0`, or `[node] max_output_chars = 0`
    for up to 50,000 bytes). Edges between the batch symbols are left out of the
    trail, duplicate node IDs are rendered once, and batch output streams up to
    the active cap, stopping at a target boundary with a footer listing any
    omitted targets.
  - Bodies come by default (`includeCode: true`): pass `includeCode: false` when
    you only need location, signature and direct edges, and `trail: false`
    (`--no-trail`) when you only need the body.
  - Ambiguous names up to the overload cap (10 for a single `symbol`, 3 per item
    in a `symbols: [...]` batch) return matching definitions; above that cap
    `node` returns a compact location list (up to 12 entries) without dumping
    files. Pin with `file#Symbol`, `file` (and `line` with a single `symbol`),
    or a `node.id` from `rem-graph search --json`.
  - In file mode (no symbol), files over `[node] large_file_lines` (default 200)
    without `limit` return a symbol map with line ranges; `symbolsOnly: true` asks
    for it on any file. Read source with `symbols`, `offset`/`limit` (CLI
    `--offset`/`--limit`) or a pasted selector (`src/app.ts:42-80`,
    `src/app.ts#L42`). One slice returns at most `[node] max_slice_lines` lines
    (default 200): prefer the `symbols` its note names over paging.
  - Source maps omit function and method signatures by default, including React
    components indexed as functions. To compare declarations even in a small file,
    use `rem-graph node src/App.tsx --symbols-only --full-signatures -p .` or
    `rem_graph_node({file: "src/App.tsx", symbolsOnly: true, fullSignatures: true})`.
    To see arguments or JSX props at a call site, read the caller's source instead.
  - Use `rem_graph_search` (locations only) for a partial name, qualified
    `Type::method` / `Class.method` lookup, `kind` filter, or declared
    `terms.json` domain phrase (`> Terms applied:` when matched; MCP attaches a
    `> Batch read: rem_graph_node(symbols: [...])` hint when returning two or
    more definitions, using `file#Symbol` for overloaded names). When a name
    misses, verify with `rg -F` before concluding absence.

- **Markdown documents (`node` with a `.md`, `.mdx` or `.markdown` `file`):**
  - Never call unbounded `Read`/`read_file` on in-repo Markdown files for
    research. Pick the narrowest tier:
    1. **Known section(s) (1-turn):** pass heading prefixes (`>= 3` chars) or
       section numbers directly (`symbols: ["Phase 39"]` or `["10", "11"]`, CLI:
       `rem-graph node "Phase 39" "10" -f <doc.md> -p .`).
    2. **Unknown structure (2-turn):** inspect headings first with
       `rem-graph node <doc.md> --symbols-only -p .` (MCP: `symbolsOnly: true`),
       then batch only the needed sections via `symbols: [...]`.
    3. **Literal body text or headingless doc:** locate lines with `rg -n`, then
       read via `doc.md:start-end`. Use a bounded line-range `Read`/`read_file`
       only right before `Edit`/`edit_file` (or for unindexed non-Markdown files
       such as `.prisma`/`.sql`).
  - Read from disk on each call, so no sync is needed and `[indexing] exclude`
    and `.gitignore` do not apply. `symbolsOnly: true` lists headings with line
    ranges; slices work as for code.
  - `symbol`/`symbols` name headings: exact text, then ignoring case, then a
    section number (`4.1` is not `4.10`), then a prefix of three or more
    characters. A section includes its subsections.
  - Several matches list candidates: read one by `path:start-end`. When none
    match, list the headings with `symbolsOnly: true`.
  - `line`, or a line range together with headings, is an error: use one.
  - Not found: give the path from the project root (no basename lookup); `.`,
    `..` and paths outside the root are refused. A symlink, a directory the scan
    never enters (`node_modules`) or a file over `max_file_size` answers with a
    message to use `Read`.
  - CLI: `rem-graph node docs/guide.md -p .` for the file, and
    `rem-graph node "4.10" -f docs/guide.md -p .` for a section. Add `--strict`
    for a non-zero exit on a miss.

- **Direct edges & blast radius (`callers`, `callees`, `impact`):**
  - Use `rem_graph_callers` / `rem_graph_callees` for direct edges without
    pulling symbol bodies. `rem_graph_callers` (and `rem-graph callers`) reports
    actual call/reference/instantiation sites and omits import-only files by
    default (reporting an omitted count when non-zero; pass
    `includeImports: true` / `--include-imports` or use `impact` when import-only
    files are needed). Pass `file` to pin an overload and widen `limit` (up to 100) only when `Showing N of M` truncates needed rows.
  - Use `rem_graph_impact` (or CLI `rem-graph impact <symbol> -p .`) for
    transitive dependents before refactoring instead of chaining `callers`.
  - Calls never cover everything a change touches: specs, exports, config, and
    async/event handlers are often not callers. Pair `impact` with
    `rem_graph_flow` and `rg`. Neither a semantic hit nor a flow step proves a
    direct call edge.
  - Use `rem_graph_files` to list indexed paths (glob matches the full
    project-relative path), not to prove no other file exists on disk.

- **Unknown name (`semantic` — default `maxSnippetLines: 0`):**
  - Call `rem_graph_semantic` before reaching for `explore`. `maxSnippetLines`
    defaults to `0` (omit it unless you explicitly need `N` snippet lines or
    `null` for full chunks). Every result includes `file_path`, `start_line`,
    `end_line`, `score`, `symbols` (ready to pass to `node`, `callers`, or
    `explore`), `matched`, plus top-level `related`, `terms`, `flows`, and
    `batchRead` (suggested `file#Symbol`-disambiguated batch targets when two or
    more definitions are returned).
  - Read all five results: rank 1 is often wrong and `score` is relative rank,
    not confidence. Check `matched` (empty means embedding/boosts only, no query
    word present). A last result with `score` 0 was not ranked by text match: it
    is the definition a declared term names (its `matched` may still list query
    words the chunk happens to hold), so judge it by whether the term fits the
    question.
  - For hyphenated codes like `MAP-REG-01`, query the code alone and verify
    `map-reg-01` in `matched`, not just `reg`. Use `rg -F` for exact
    case-sensitive literals or exhaustive counts.
  - Works from an English query (or declared `terms`) and an installed model
    (`status --json`: `index.semantic.model`). Without the model it ranks by
    BM25 only; with `REM_GRAPH_SEMANTIC=0` or no chunks it is an error, so fall
    back to declared flows, `search`, or `explore`.

- **Cross-file flow or multi-file overview (`explore` — escalate last):**
  - **Skeleton (default):** `mode: "skeleton"` lists files, production symbols
    first (at most 12 per file, callables and types ahead of constants and test
    helpers), signatures, line ranges, blast radius, and relationships with no
    source, within 6,000 characters by default (or `[explore] max_chars`, unless
    `maxChars` says otherwise). It ends with the `rem_graph_node(symbols: [...])`
    call to make next (using `file#Symbol` for overloaded names). A file changed
    since its last sync lists names and kinds only.
  - **Full** (`mode: "full"`, CLI `--full`) adds verbatim source, a budget of
    13K–24K characters by repo size. Call it once per area — never once per
    keyword — and pass `maxFiles` when a tighter window suffices.
  - `maxChars` caps either mode: clamped to `2000`..the project's full-mode
    budget. `[explore] max_chars` sets only the default skeleton cap and does
    not shrink explicit `mode: "full"` calls. CLI: `--skeleton`, `--full`,
    `--max-chars N`.
  - Mode precedence is per-call `mode`/`--skeleton`/`--full`, then
    `REM_GRAPH_EXPLORE_MODE=skeleton|full`, then `[explore] default_mode` in
    `.rem-graph/config.toml`, then `skeleton`. Ask for source with
    `mode: "full"` (CLI `--full`) or follow up with batch `node`.
  - **Directory overview fast-path:** pass a single repo-relative directory path
    (e.g. `apps/api/src/modules/analytics`) to list its files, subdirectories,
    and symbol outlines via covering index in `skeleton` (or `mode: "full"`)
    without scanning the whole graph.
  - **Known endpoints (2–4 symbols from `semantic`/`search`/`flow`):** pass ONLY
    those symbol names (plus an explicit file path or `file:line` anchor if
    helpful) so `explore` takes the direct graph path, including dynamic
    dispatch (callbacks, JSX, re-renders).
  - **Unknown multi-file area:** pass one plain English question. Never append
    an identifier: six or more words mixing two or more symbol names with prose
    are seeded by meaning (`Seeded by meaning: …`), not traced between the names.
    Ask the prose question and the symbol name in separate calls.
  - Fresh verbatim source is enough for research. If the client requires `Read`
    before `Edit`, read just the target range with `offset` and `limit`.
    Follow up on relevant `Not shown above` entries with `node`; a
    capped answer is not an exhaustive call graph. A skeleton is not source you
    have read.

## Freshness and stale banners

If a stale banner names edited files, read only those listed files from the
selected worktree; unlisted files remain fresh. If your next query needs the
edited graph, let the watcher catch up or sync the intended worktree. If sync
is blocked, verify changed lines on disk. A stale semantic hit keeps its location and omits `content` and
`matched` (omission differs from an empty `matched: []`). A `RECOVERING` banner
without paths qualifies the whole answer: wait for catch-up or verify key files
directly.
