# Agent guard hooks

Keep coding agents on the deterministic code graph—steering noisy structural `grep`/`rg` scans to the graph, capping oversized file reads with automatic Markdown outlines, and enforcing minimal-diff engineering discipline across every session.

<FlowDiagram kind="agent-hooks" locale="en" aria-label="How RemGraph project-local guard hooks intercept tool calls and sessions across Claude Code, Codex, Cursor, and Antigravity." caption="Project-local search-method-guard, large-read-guard, and ponytail steer agent tool calls onto RemGraph MCP, bounded reads, and minimal diffs." />

## Why RemGraph installs project-local hooks

Even with an MCP server connected, long agent sessions drift back to running `rg` across `src/` or reading 1,500-line files in full. RemGraph's hooks enforce graph-first habits right at `PreToolUse` and session boundaries—strictly **project-local**, with zero global config edits and zero external npm dependencies.

All three hooks are installed automatically by `rem-graph install --yes --init` (skip with `--no-hooks`, remove cleanly with `rem-graph uninstall --target=auto --yes`).

## Prerequisites

- **Indexed project**: `search-method-guard` and `large-read-guard` only enforce when `.rem-graph/rem-graph.db` or `.rem-graph/layer.json` exists in the repository root. Outside initialized projects, every tool call is allowed immediately.
- **Node.js on `PATH`**: Confirm `node --version` succeeds. The hook scripts are self-contained `.mjs` files using Node.js built-ins only.

## The three installed hooks

### 1. `search-method-guard`

Runs on `PreToolUse` for shell commands (`Bash` / `run_command` / `Shell`), `Grep` (`grep_search`), `rem_graph_explore`, and `rem_graph_semantic`:

The guard applies the strategy of the MCP server's `initialize` instructions: find and trace indexed code with RemGraph before shell. Its note names the **one** call to make, filled in from the command:

| The command was looking for                   | Suggested call                                                                                                            |
| --------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| Several plain words (a process or a behavior) | `rem_graph_flow` (`detail: "outline"`) when the project declares flows; no clear match, or no flows: `rem_graph_semantic` |
| One symbol, with or without words around it   | `rem_graph_callers`, or `rem_graph_search` for its location                                                               |
| A declaration, a word, or a file name         | `rem_graph_search`                                                                                                        |
| 2–4 names or alternatives, or a directory     | `rem_graph_explore`                                                                                                       |
| A source file or a line range                 | `rem_graph_node` with the same file and lines, or one `symbols` batch for several files                                   |

- **Flagged on indexed code**: `rg`, recursive `grep`, `git grep`, and the `Grep` tool on a directory or glob; `find`, `rg --files`, `git ls-files`, and `ls` on a directory; `cat`, `head`, `tail`, `less`, `more`, `nl`, `bat`, `sed`, and `awk` printing a source file, or a glob of them, of **any size**. A repo-wide `git diff` and `git diff -U` above 5 are flagged too.
- **Left to shell**: literal text (`rg -F` with a phrase or an upper-case code, or any `rg -F` that prints only file names or counts, or is piped to `head`/`tail` with at most 80 lines), which is also the fallback when RemGraph misses; searches in files already located; extensions RemGraph does not index, directories that hold no source, and `find` for a dotfile or a name spelled in full without an extension (`Makefile`); `ls` of named files, `ls -d`, and the project's top level; source filtered through `rg`/`grep`/`wc`; and lookups that follow an edit of indexed source in the same command, because the index is stale by then. The check for source in a directory reads at most 2,000 entries; a larger tree counts as source.
- **Bundled commands**: on a client that denies, when one lookup in a longer command is flagged, the message says that nothing ran, so the rest can be resent.
- **`rem_graph_explore`**: a single name goes to `rem_graph_node` or `rem_graph_callers`, and more than four names go to one `rem_graph_node` batch. Questions in any language pass.
- **`rem_graph_semantic`**: returns locations only, so a non-zero `maxSnippetLines` (CLI: `--max-snippet-lines`) is flagged; read the names it returns with one `rem_graph_node` batch.
- **Markdown** printed through shell follows `large-read-guard`.

#### What happens to a flagged call

- **Claude Code and Codex**: nothing is denied. The call runs and the note arrives beside its result. Two inputs are rewritten: a `cat`, `less`, `more`, `nl` or `bat` that is the whole command and prints one indexed file over 250 lines runs as `rem-graph node <file> --symbols-only` (only when `rem-graph` is on `PATH`), and a `rem_graph_semantic` call loses its `maxSnippetLines`. The hook does not bound the output of a search.
- **Unquoted globs (Claude Code only)**: zsh aborts a command when a glob matches no file, as in `grep --include=*.ts`. The hook quotes the glob of a `--flag=glob` word and of the pattern after `find -name`, `rg -g` or `grep --include`, then lets the command run. It adds no permission decision, so the repaired command is checked like any other.
- **Cursor / Grok Build and Antigravity**: the call is denied with the same note, because their hook protocols document no way to attach a note to a call that runs.

### 2. `large-read-guard`

Runs on `PreToolUse` for `Read` (`read_file` / `view_file` in Antigravity) on in-repo code and Markdown files:

| Constant               | Default  | Purpose                                                            |
| ---------------------- | -------- | ------------------------------------------------------------------ |
| `LARGE_READ_LINES`     | `250`    | Files above 250 lines require bounded slices.                      |
| `MAX_READ_SLICE_LINES` | `200`    | Maximum lines per read slice on large files.                       |
| `MAX_READ_CHARS`       | `25_000` | Character cap protecting against wide tables and minified bundles. |

On Claude Code and Codex a flagged `Read` runs, cut to a slice within both caps (its `offset` kept), with the note beside it; a request already within them runs unchanged. On Cursor and Antigravity it is denied. For code the note points to one `rem_graph_node` batch for known symbols, to the file's symbol map (`symbolsOnly: true`) otherwise, and gives the bounded `Read` to use before an `Edit`.

`AGENTS.md`, `CLAUDE.md`, and `GEMINI.md` are required pre-reads: they are read whole, up to `MAX_READ_CHARS`.

For **any other** non-empty `.md`/`.mdx`/`.markdown` file with at least one heading, an unbounded `Read` is flagged with the Markdown outline regardless of line count: `read.mjs` runs

```bash
rem-graph node <relPath> --symbols-only --strict -p <root>
```

within a 1.5-second deadline and embeds the heading outline, the `rem_graph_node` call that reads sections, and the next fitting line range in the note, so the agent can go straight to the right section. Headingless Markdown files pass unflagged only when within budget (`<= 250` lines and `<= 25,000` chars) and still require bounded slices when oversized.

### 3. `ponytail`

A self-contained coding-discipline hook (adapted from `DietrichGebert/ponytail`, MIT) that runs on `SessionStart`, `UserPromptSubmit` (`PreInvocation` in Antigravity, `beforeSubmitPrompt` in Cursor), and `SubagentStart` (Claude Code):

- Enforces a reuse-first ladder (YAGNI → existing repo helper → stdlib → native platform feature → minimal working diff).
- **Auto-dedupes** if Ponytail is already installed globally so instructions are never injected twice.
- **Runtime controls**: default mode is `full`; switch anytime with `/ponytail lite`, `/ponytail full`, `/ponytail ultra`, or turn off for the session with `stop ponytail` / `normal mode`.

## Installed files by client

`rem-graph install` installs hooks natively for four ecosystems, preserving all sibling user hooks and MCP servers:

| Client                  | Hook config file        | Scripts directory          | Adapter / events                                                           |
| ----------------------- | ----------------------- | -------------------------- | -------------------------------------------------------------------------- |
| **Claude Code**         | `.claude/settings.json` | `.claude/hooks/rem-graph/` | Native (`PreToolUse`, `SessionStart`, `UserPromptSubmit`, `SubagentStart`) |
| **Codex CLI**           | `.codex/hooks.json`     | `.codex/hooks/rem-graph/`  | Native (`PreToolUse`, `SessionStart`, `UserPromptSubmit`)                  |
| **Antigravity**         | `.agents/hooks.json`    | `.agents/hooks/rem-graph/` | `antigravity-adapter.mjs` (`PreToolUse`, `SessionStart`, `PreInvocation`)  |
| **Cursor / Grok Build** | `.cursor/hooks.json`    | `.cursor/hooks/rem-graph/` | `cursor-adapter.mjs` (`sessionStart`, `beforeSubmitPrompt`, `preToolUse`)  |

> **Codex CLI one-time step:** Trust the repository and run `/hooks` inside Codex to approve the script hashes in `.codex/hooks.json`.

## Core commands

```bash
# Install MCP, hooks, compact root instructions, and index in one step
rem-graph install --target=auto --yes --init

# Install for specific clients explicitly
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init

# Install MCP + compact root instructions without hooks
rem-graph install --target=auto --no-hooks --yes

# Remove all RemGraph-managed MCP entries, hooks, and skills cleanly
rem-graph uninstall --target=auto --yes
```

## Troubleshooting

| Symptom                                        | Cause                                                                             | Fix                                                                                                                                                                                                   |
| ---------------------------------------------- | --------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Hooks do not trigger after `rem-graph install` | The project has not been indexed yet, or the IDE/agent session was not restarted. | Run `rem-graph init .` (verify `.rem-graph/rem-graph.db` or `.rem-graph/layer.json` exists) and restart the agent session.                                                                            |
| Hook fails with `node: command not found`      | Node.js is not available on the agent's `PATH`.                                   | Install Node.js (v18+) and ensure `node --version` works in the shell that launches your editor/CLI.                                                                                                  |
| Codex CLI ignores `.codex/hooks.json`          | Hook hashes have not been approved in Codex yet.                                  | Trust the project and run `/hooks` inside Codex CLI to approve `.codex/hooks.json`.                                                                                                                   |
| Markdown read guard does not show an outline   | `rem-graph` binary is not on `PATH`, or the file has no headings.                 | Verify `rem-graph --version` on `PATH`; headingless Markdown files pass without an outline when within budget (`<= 250` lines and `<= 25,000` chars) and still require bounded slices when oversized. |

## Further reading

- [Connect a coding agent](agents.md)
- [CLI reference: `rem-graph install` / `uninstall`](../../../cli.md#rem-graph-install--uninstall--wire-up-ai-agents)
- [MCP reference](../../../mcp.md)
