# Agent guard hooks

Keep coding agents on the deterministic code graph—blocking noisy structural `grep`/`rg` scans, capping oversized file reads with automatic Markdown outlines, and enforcing minimal-diff engineering discipline across every session.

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

- **Structural search & tree scans on indexed repos**: Blocks `grep` / `egrep` / `fgrep` on files or directories (only piped stdin with no file operands passes), and intercepts `rg` / `Grep` targeting indexed code trees—steering the agent to `rem_graph_search`, `rem_graph_node`, `rem_graph_callers`, or `rem_graph_semantic` (`maxSnippetLines: 0`). For `rg` and the `Grep` tool, exemptions apply to unindexed extensions (`.md`, `.mdx`, `.mdc`, `.markdown`, `.json`, `.jsonc`, `.yaml`, `.toml`), literal phrases (`-F` for `rg`), and a single already-located file. Also blocks `find`, `git grep`, repo-wide `git diff` / `git diff -U` (`> 5`), and `ls` / `git ls-files` on indexed directories.
- **Shell file dumps**: Blocks `cat`, `head`, `tail`, `less`, `more`, `nl`, `bat`, and non-in-place `sed`/`awk` on in-repo source files **regardless of file size** (steering agents to `rem_graph_node` or `Read`), while applying `large-read-guard`'s size and Markdown-outline bounds to Markdown files (including `sed -n`).
- **`rem_graph_explore` guard**: Blocks single-word symbol lookups (steers to `rem_graph_node`, `rem_graph_callers`, or `rem_graph_impact`) and >4-word non-question symbol lists (steers to `rem_graph_node` with `symbols: [...]` for up to 10 symbols in one call).
- **`rem_graph_semantic` guard**: Keeps `maxSnippetLines` at `0` (the default; omitting it or passing `0` is allowed, non-zero values are blocked; CLI: `--max-snippet-lines 0`) so semantic search locates files first and the agent reads only the needed symbols with `rem_graph_node(symbols: [...])`.

### 2. `large-read-guard`

Runs on `PreToolUse` for `Read` (`read_file` / `view_file` in Antigravity) on in-repo code and Markdown files:

| Constant               | Default  | Purpose                                                            |
| ---------------------- | -------- | ------------------------------------------------------------------ |
| `LARGE_READ_LINES`     | `250`    | Files above 250 lines require bounded slices.                      |
| `MAX_READ_SLICE_LINES` | `200`    | Maximum lines per read slice on large files.                       |
| `MAX_READ_CHARS`       | `25_000` | Character cap protecting against wide tables and minified bundles. |

For **any** non-empty `.md`/`.mdx`/`.markdown` file with at least one heading, an unbounded `Read` triggers the Markdown outline redirect regardless of line count: `read.mjs` runs

```bash
rem-graph node <relPath> --symbols-only --strict -p <root>
```

within a 1.5-second deadline and embeds the heading outline plus the exact next fitting line range directly in the deny reason, so the agent can jump straight to the right section. Headingless Markdown files pass only when within budget (`<= 250` lines and `<= 25,000` chars) and still require bounded slices when oversized.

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
