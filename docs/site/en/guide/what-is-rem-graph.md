# What is RemGraph

This page explains what RemGraph answers, how it builds those answers, and where its answers stop.

<FlowDiagram kind="engine-overview" locale="en" aria-label="RemGraph Engine overview: single Rust binary parsing source with tree-sitter into local SQLite/FTS5 and serving CLI, MCP, and Viewer UI." caption="Single native Rust binary serving terminal CLI, MCP agents, and local Viewer UI from one SQLite/FTS5 store." />

RemGraph reads a repository once with tree-sitter, records every symbol and every call, import and reference
between symbols in a local SQLite index, and answers structural questions from that index:

- Where is this function defined, and what does it look like?
- Who calls it, and what does it call?
- If I change it, which symbols and files are affected, including callers of callers?
- How does one function reach another?
- Which tests reach this code?

Text search finds strings. It cannot tell a call from a comment that mentions the same name, a method from a
same-named method on another type, or a direct caller from a caller three hops away. RemGraph answers from the
parsed structure instead.

## How it works

1. **Parse.** Each file is parsed with a grammar for its language. Functions, classes, methods, imports, call sites
   and references become nodes and edges.
2. **Resolve.** References are matched to their definitions across files, through imports first and then by name.
   Every edge records how it was matched and with what confidence, and a reference that matches nothing stays
   unresolved.
3. **Store.** Nodes, edges and a full-text search index go into SQLite inside the project's `.rem-graph/` directory.
   SQLite is built into the executable.
4. **Query.** Every command and tool reads that index. Nothing re-scans the repository to answer a question.
5. **Stay current.** A background process watches the project and re-indexes the files that change.
   [Keeping the index current](keeping-current.md) covers it.

## One index, three ways in

| Way in         | For                            | Starts with                                                                |
| -------------- | ------------------------------ | -------------------------------------------------------------------------- |
| Command line   | you, scripts and CI            | `rem-graph explore`, `rem-graph search`, `rem-graph impact`                |
| MCP server     | coding agents and editors      | `rem-graph serve --mcp`, written into agent configs by `rem-graph install` |
| Browser viewer | visualizing codebase structure | `REM_GRAPH_UI=1 rem-graph ui` (preview)                                    |

The command line and the MCP tools run the same engine. `rem-graph explore` prints exactly what the
`rem_graph_explore` tool returns to an agent, so you can check what an agent was told.

## The same answer every time

RemGraph contains no language model and calls no external AI service. For plain-language discovery, `semantic` and
`explore` combine local BM25 ranking with an optional static embedding table (`potion-code-16M-v2`, ~32 MB, offline) to
locate starting symbols; the code graph itself never depends on it. Parsing and resolution are deterministic, so the
same files and configuration produce the same index, and the same structural question returns the same answer on any
machine. An incremental `rem-graph sync` converges with a full rebuild, and the project's test suite checks that byte
for byte.

On top of the base graph, RemGraph adds project-level structures you own:

- **[Project terms](terms.md) (`rem-graph terms`)** map your domain phrases deterministically to code symbols.
- **[Business flows](flows.md) (`rem-graph flows`)** record multi-step journeys anchored to real symbols and checked against edits.
- **[Layer-Lens](layer-lens.md) (`rem-graph init --parent`)** isolates feature-branch worktrees as lightweight delta layers over a shared parent index.
- **Markdown reading (`rem-graph node <doc.md>`)** returns heading outlines and targeted sections without loading whole documents into context.

## What it does not do

- **No LLM reasoning or cloud vector DB.** Local hybrid search only locates candidate symbols; RemGraph does not
  summarize code with a language model or upload embeddings anywhere.
- **No judgement.** It shows relationships and reach. Whether the code is correct is still a question for your
  compiler, linter and tests.
- **No runtime knowledge.** Reflection, callbacks registered at runtime and calls built from strings leave no static
  edge, so a path through them does not appear. A call through an interface or trait with several implementations is
  reported as such rather than tied to one of them.
- **A fixed set of languages.** A file in a language RemGraph does not parse is not in the graph. The
  [language reference](../../../languages.md) lists what each tier extracts.

## Next steps

- [Install](install.md)
- [Quick start](quick-start.md)
- [Connect a coding agent](agents.md)
