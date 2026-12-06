---
name: rem-graph
description: >
  Use RemGraph for ALL codebase navigation and code research on any indexed
  project. Reach for it even when the user doesn't say "rem-graph" — for
  "how does X work", "who calls X", "what breaks if I change X", "where is X
  defined", tracing a call flow, onboarding/surveying an area, or
  whole-project analysis: "analyze the project", "explain the architecture",
  "what does this project do". Also trigger when asked to index/initialize a
  codebase, or when .rem-graph/ is present. Prefer rem_graph_* tools over
  grep, find, or Read on source files — one call returns verbatim source plus
  the structural graph, replacing dozens of grep+read round-trips. Chinese
  triggers: "分析项目代码", "分析这个仓库", "代码分析", "这个项目是做什么的".
---

# RemGraph — Agent Skill

RemGraph is a code knowledge graph built on tree-sitter and SQLite/FTS5. It
parses a codebase, extracts symbols and their relationships, and persists
everything to a per-project `.rem-graph/` database. No LLM runs inside it and the
graph queries are deterministic. Locating code by meaning is a separate tool,
`rem_graph_semantic` (hybrid BM25 ranking, plus static embeddings when the
optional model is installed).

---

## Index health

Do not infer readiness from the presence of `.rem-graph/` alone. Check first:

```bash
rem-graph status /path/to/project --json   # MCP: rem_graph_status
```

Follow the recovery command `status` (or a failed command) prints, exactly:
`rem-graph init` when no usable index exists, `rem-graph sync` for ordinary
changes, `rem-graph index` only for an intentional full rebuild. Do not
initialize or rebuild an index unless the user asks or `status` requires it.
The MCP server (`rem-graph serve --mcp`) watches the project and syncs edits
after a debounce, so do not run a manual sync after every edit. Setup,
configuration and agent registration are in `rem-graph --help` and the project's
`docs/cli.md`.

---

## Code research

### Pick the entry point by what you already know

| Situation                              | First call                                         | Then                                   |
| -------------------------------------- | -------------------------------------------------- | -------------------------------------- |
| Exact symbol name known                | `rem_graph_node`, `callers`, `callees` or `impact` | nothing to locate                      |
| Behavior known, names unknown          | `rem_graph_semantic` with `maxSnippetLines: 0`     | pass the returned symbols to the graph |
| "How does X work", a flow across files | `rem_graph_explore`                                | follow up only on what it did not show |
| "What takes part in business flow X?"  | `rem_graph_flow`                                   | `rem_graph_node` on a step             |
| "What files are under path P?"         | `rem_graph_files`                                  |                                        |
| "Is the index up to date?"             | `rem_graph_status`                                 |                                        |

These are MCP tool names. A server lists `explore`, `node`, `search`, `callers`,
`semantic` and `flow` by default; the others stay callable, and
`REM_GRAPH_MCP_TOOLS` lists more. Shell project-path syntax is split:

- Lifecycle commands accept an optional positional path: `rem-graph status .`,
  `rem-graph init .`, `rem-graph sync .`, and `rem-graph index .`.
- Research commands take exactly one positional query/target and select the
  project with `-p/--path`: `rem-graph explore "<question>" -p .`,
  `rem-graph search "<symbol>" -p .`, and
  `rem-graph node "<symbol-name-or-id>" -p .`.

Do not append the project as a second positional argument to a research command.
If the shell rejects an argument, run `rem-graph <command> --help` and correct
the syntax: a failed call is not a lookup and supports no claim that something
is absent.

### `rem_graph_explore` — source and relationships for an area

One call returns the symbols most relevant to the query, their verbatim source
grouped by file, and the calls connecting them. Use it for a flow or an area,
and for a whole-project overview instead of reading files one by one.

Write the query one of two ways, and do not mix them:

- **The call path between known symbols:** only identifiers, 2-4 related names.
- **A how-does-it-work question:** one plain sentence.

Descriptive words mixed into a list of names switch the query to seeding by
meaning, and unrelated files then take part of the output. A long bag of
keywords is neither form.

When the question names a source path, include that path: matching files are
pinned ahead of fuzzy results, and an unresolved path is reported.

An answer that opens with `Flows this question names` is telling you the project
already declares that behavior. Read what those steps do before writing code,
and extend them rather than adding a parallel implementation. If the question is
about something else, ignore the block.

Output is capped (about 24k characters on a large project), so a large file is
never shown whole and narrowing the query does not change that. Read a large
file with `rem_graph_node` (`file` + `offset`/`limit`) and a few functions with
`rem_graph_node` (`symbol` + `includeCode`). When the answer depends on something
listed under "Not shown above", call again with those names before concluding.

The shown source comes from a full AST parse. Unless a stale or RECOVERING
banner says otherwise, do not re-verify it with text search.

### `rem_graph_semantic` — locate code by meaning

Use it when the words you have are not the identifiers. Set
`maxSnippetLines: 0` and pass the returned symbols to the graph tools.

- It returns locations only, so it supports no claim about callers or flow.
- It always returns `topK` results, relevant or not, and its scores are relative
  ranks, not confidence. Judge each hit by its file and symbols.
- A miss proves nothing: rephrase, or `rem_graph_search` a guessed identifier.
- The embedding model follows English best. For a question in another language,
  translate it first, or declare the phrase as a term (below).
- A literal string (an error message, a test ID) is not a meaning query. Search
  for it as text in the files you already located.

### `rem_graph_search` — locate a symbol by name

Returns kind, file path, line number and signature. Pass one name, not a
descriptive phrase: a phrase goes to `rem_graph_semantic`.

```bash
rem-graph search "<symbol>" -p /path/to/project
```

### `rem_graph_node` — read source + graph trail

Pass a symbol name, qualified name, exact node ID, or a file path. A symbol
returns its verbatim source plus direct callers and callees; a file path returns
the file's line-numbered source, with `offset` and `limit` for a large file (MCP
only; the shell command reads the whole file or `--symbols-only`). Keep the
arity for Erlang functions (`mod:fun/3`).

### `rem_graph_callers` / `rem_graph_callees` / `rem_graph_impact`

Callers and callees traverse one direction from a symbol. `rem_graph_impact`
returns the transitive set of callers and dependents: run it before a
non-trivial refactor instead of walking the call graph by hand.

---

## Stale-index handling

When a tool response begins with:

```
⚠️ Some files referenced below were edited since the last index sync — their rem-graph entries may be stale:
  - path/a.rs
  - path/b.rs
For accurate content of those specific files, Read them directly. The rest of this response is fresh.
```

Read the listed files directly; every file **not** listed is fresh. If no
watcher is running, use `rem-graph sync`, not a full `rem-graph index`.

After a burst of changes (a branch switch, a mass rename) responses can start
with `⚠️ RemGraph auto-sync is RECOVERING …` until the catch-up commits. That
banner names no files, so it covers every file you rely on from that response:
read them directly, or repeat the call once the index has caught up.

---

## Keeping terms and flows current

Two optional files help a query land where a project's words differ from its
code: **terms** (`.rem-graph/terms.json`, what people say → code names, as
`{"terms": {"học viên": ["StudentService"]}}`) and **flows** (one JSON file per
business behavior in `.rem-graph/flows/`, naming the symbols that take part).
`[terms] file` and `[flows] dir` in `.rem-graph/config.toml` may place them
elsewhere. Nothing rewrites them, and a stale entry fails quietly.

At the end of a task that changed code, in a project that has them:

```bash
rem-graph sync .
rem-graph flows touched -p .   # flows whose files this work changed
rem-graph flows check -p .     # steps that are missing, ambiguous or moved
rem-graph terms check -p .     # term names that no longer exist
```

| When                                                           | Do                                                        |
| -------------------------------------------------------------- | --------------------------------------------------------- |
| A step is `missing` or `ambiguous`                             | Fix its `symbol`, or add the class name or `file`         |
| A step is `moved`                                              | Point its `file` at the new place                         |
| You added a part to a flow (guard, handler, job, screen, test) | Add the step. No command detects this                     |
| You built a core behavior no flow covers                       | Propose a flow to the developer (`rem-graph flows guide`) |
| A term name is `missing`                                       | Point it at the name the code uses now, or drop it        |

During research, in any session: when a query in the user's words missed and
the code was then found under other names, record the pair (the phrase asked →
the names in the code). A session that may edit files adds it to the terms
table; a read-only session states the pair in its report.

An edit inside a function body needs no change: steps are looked up on every
read. Editing either file needs no `sync`.

Before declaring or changing either, read its guide: `rem-graph terms guide` and
`rem-graph flows guide` give the format, how to choose phrases, names and steps,
and how to check the result. Never invent business behavior, and tell the
developer what you changed.

---

## Outside the graph

RemGraph indexes source code in the languages it parses. Use Read or text search
for config, TOML, YAML, JSON, Markdown, lock and data files, for files flagged
by a stale banner, and for anything outside the indexed tree (build artifacts,
excluded directories): a rem-graph miss proves nothing there.

On indexed source, text search is for a literal string in a file already
located, not for finding a symbol, a field or a module. Repository rules
override this skill where they are stricter.
