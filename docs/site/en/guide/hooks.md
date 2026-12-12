# Agent guard hooks

Keep coding agents on the deterministic code graph—blocking noisy structural `grep`/`rg` scans, capping oversized file reads with automatic Markdown outlines, and enforcing minimal-diff engineering discipline across every session.

## Why RemGraph installs project-local hooks

Even with an MCP server connected, long agent sessions drift back to running `rg` across `src/` or reading 1,500-line files in full. RemGraph's hooks enforce graph-first habits right at `PreToolUse` and session boundaries—strictly **project-local**, with zero global config edits and zero external npm dependencies.

All three hooks are installed automatically by `rem-graph install --yes --init` (skip with `--no-hooks`, remove cleanly with `rem-graph uninstall --target=auto --yes`).

## Prerequisites

- **Indexed project**: `search-method-guard` and `large-read-guard` only enforce when `.rem-graph/rem-graph.db` or `.rem-graph/layer.json` exists in the repository root. Outside initialized projects, every tool call is allowed immediately.
- **Node.js on `PATH`**: Confirm `node --version` succeeds. The hook scripts are self-contained `.mjs` files using Node.js built-ins only.

## The three installed hooks

### 1. `search-method-guard`

Runs on `PreToolUse` for shell commands (`Bash` / `run_command` / `Shell`), `Grep` (`grep_search`), `rem_graph_explore`, and `rem_graph_semantic`:

- **Structural search on indexed source trees**: Intercepts `rg` / `grep` / `Grep` targeting indexed code directories and steers the agent to `rem_graph_search`, `rem_graph_node`, `rem_graph_callers`, or `rem_graph_semantic` (`maxSnippetLines: 0`). Searches on unindexed extensions (`.md`, `.json`, `.yaml`, `.yml`, `.toml`, `.txt`, `.log`, `.csv`, `.html`, `.css`, `.scss`), literal strings, or a single already-located file still pass.
- **Shell file dumps**: Applies the same size and Markdown-outline bounds as `large-read-guard` to `cat`, `head`, `tail`, `less`, `more`, `nl`, and `bat`.
- **`rem_graph_explore` guard**: Blocks single-word symbol lookups (steers to `rem_graph_node`, `rem_graph_callers`, or `rem_graph_impact`) and >4-word non-question symbol lists (steers to `rem_graph_node` with `symbols: [...]` for up to 10 symbols in one call).
- **`rem_graph_semantic` guard**: Requires `maxSnippetLines: 0` (CLI: `--max-snippet-lines 0`) so semantic search locates files first and the agent reads only the needed symbols with `rem_graph_node`.

### 2. `large-read-guard`

Runs on `PreToolUse` for `Read` (`read_file` / `view_file` in Antigravity) on in-repo code and Markdown files:

| Constant               | Default  | Purpose                                                            |
| ---------------------- | -------- | ------------------------------------------------------------------ |
| `LARGE_READ_LINES`     | `250`    | Files above 250 lines require bounded slices.                      |
| `MAX_READ_SLICE_LINES` | `200`    | Maximum lines per read slice on large files.                       |
| `MAX_READ_CHARS`       | `25_000` | Character cap protecting against wide tables and minified bundles. |

When an agent tries to read a large `.md` file over budget, `read.mjs` runs:

```bash
rem-graph node <relPath> --symbols-only --strict -p <root>
```

within a 1.5-second deadline and embeds the Markdown heading outline plus the exact next fitting line range directly in the deny reason, so the agent can jump straight to the right section.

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
# Install MCP, hooks, embedded skill, root instructions, and index in one step
rem-graph install --target=auto --yes --init

# Install for specific clients explicitly
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init

# Install MCP + skill without hooks
rem-graph install --target=auto --no-hooks --yes

# Remove all RemGraph-managed MCP entries, hooks, and skills cleanly
rem-graph uninstall --target=auto --yes
```

## Troubleshooting

| Symptom                                        | Cause                                                                             | Fix                                                                                                                        |
| ---------------------------------------------- | --------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| Hooks do not trigger after `rem-graph install` | The project has not been indexed yet, or the IDE/agent session was not restarted. | Run `rem-graph init .` (verify `.rem-graph/rem-graph.db` or `.rem-graph/layer.json` exists) and restart the agent session. |
| Hook fails with `node: command not found`      | Node.js is not available on the agent's `PATH`.                                   | Install Node.js (v18+) and ensure `node --version` works in the shell that launches your editor/CLI.                       |
| Codex CLI ignores `.codex/hooks.json`          | Hook hashes have not been approved in Codex yet.                                  | Trust the project and run `/hooks` inside Codex CLI to approve `.codex/hooks.json`.                                        |
| Markdown read guard does not show an outline   | `rem-graph` binary is not on `PATH`, or the file has no headings.                 | Verify `rem-graph --version` on `PATH`; headingless Markdown files are allowed through automatically.                      |

## Further reading

- [Connect a coding agent](agents.md)
- [CLI reference: `rem-graph install` / `uninstall`](../../../cli.md#rem-graph-install--uninstall--wire-up-ai-agents)
- [MCP reference](../../../mcp.md)
