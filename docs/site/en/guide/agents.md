# Connect a coding agent

This page shows how to give a coding agent or an editor access to RemGraph's index over MCP, and what the agent can
then ask.

<FlowDiagram kind="agentic-mcp-worktrees" locale="en" aria-label="How multiple coding agents connect to RemGraph over local MCP stdio or HTTP across shared indexes and isolated worktrees." caption="Coding agents query RemGraph deterministically over local MCP (stdio or loopback HTTP) with zero cloud upload." />

RemGraph runs as an MCP server. An agent that has it configured asks structural questions with tool calls instead of
searching and reading files one by one, and gets back the relevant source together with the calls between it.

## Write the configuration for you

```sh
rem-graph install --yes --init
```

`install` is **project-local only** (it never touches user-wide configs such as `~/.claude.json` or
`~/.gemini/config/mcp_config.json`; `--global` is rejected). In one step it detects installed agents
and writes:

1. **MCP configuration** (`rem-graph serve --mcp`) for each target that supports project-local MCP.
2. **Project-local hooks** (on by default; pass `--no-hooks` to skip): `search-method-guard`,
   `large-read-guard`, and `ponytail` (self-contained, auto-dedupes if Ponytail is already installed
   globally) for **Claude Code** (`.claude/`), **Antigravity** (`.agents/`), **Codex** (`.codex/`),
   and **Cursor / Grok Build** (`.cursor/`, `--target=cursor` or `--target=grok-build`).
3. **Optional authoring/recovery skill** (`--with-skill`, off by default): writes `SKILL.md`, `references/{layers,queries,vocabulary}.md`, and `.rem-graph-skill.json` into each target's project
   skill directory (everyday lookup is already covered by MCP `initialize` instructions).
4. **Root project instructions**: creates or updates the marker-fenced RemGraph block in both
   `<project>/AGENTS.md` and `<project>/CLAUDE.md` while preserving all existing user text.
5. **Project index** (when `--init` is passed): builds `.rem-graph/` so queries and hooks activate
   immediately.

Supported agents and editors: Claude Code, Cursor / Grok Build (`cursor`, `grok-build`, `grokbuild`,
`grok`), Codex CLI, opencode, Hermes Agent, Gemini CLI, Antigravity IDE, Kiro, Trae, Qoder, Zed,
Zuno, VS Code (GitHub Copilot), GitHub Copilot CLI and JetBrains IDEs (GitHub Copilot). Because
`rem-graph install` is strictly project-local (`--global` is rejected), global-only targets
(**Hermes Agent**, **GitHub Copilot CLI**, and **JetBrains IDEs**) are skipped by `rem-graph install`
and require manual MCP registration in their user-level config.

| You want to                                               | Run                                                                           |
| --------------------------------------------------------- | ----------------------------------------------------------------------------- |
| install MCP, hooks, compact root docs and index in 1 step | `rem-graph install --target=auto --yes --init`                                |
| choose specific agents                                    | `rem-graph install --target=claude,antigravity,codex,grok-build --yes --init` |
| also install the opt-in authoring/recovery SKILL.md       | `rem-graph install --target=auto --with-skill --yes`                          |
| skip hook installation                                    | `rem-graph install --target=auto --no-hooks --yes`                            |
| see the MCP snippet without writing anything              | `rem-graph install --print-config cursor`                                     |
| remove the project setup (MCP, hooks, skill, root blocks) | `rem-graph uninstall --target=auto --yes`                                     |

Running `install` again updates entries in place and leaves sibling MCP servers and user-authored
hooks intact. For editors that start the MCP server outside the project (Kiro, Zed, VS Code,
Cursor / Grok Build, Trae, Qoder), local installs pin `--path <project>` automatically. See the
[CLI reference](../../../cli.md#rem-graph-install--uninstall--wire-up-ai-agents) for per-agent file
paths.

## Step-by-step install runbook for AI agents

Follow this exact sequence when asked to install and configure RemGraph in a repository:

### Step 1 — Verify or install the `rem-graph` binary

```sh
rem-graph --version
```

If `rem-graph` is not on `PATH`, install it first (see [Install](install.md)):

- **macOS / Linux:** `curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh`
- **Windows (PowerShell):** `irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex`

Confirm `rem-graph --version` prints a semver version and `node --version` succeeds (Node.js is
required for the project-local hooks).

### Step 2 — Run the one-shot project setup from the repository root

```sh
rem-graph install --target=auto --yes --init
```

To target specific clients explicitly (for example when setting up a team repo before every agent
has been opened locally):

```sh
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init
```

### Step 3 — Verify index, hooks, skill, and root instructions

1. **Index health:**
   ```sh
   rem-graph status .
   ```
   Confirm `OK (details: status -v | commands: --help)` (pass `-v` or `--json` when you need full
   file/node/edge counts or structured fields; the read and search guard hooks only enforce once
   `.rem-graph/rem-graph.db` or `.rem-graph/layer.json` exists).
2. **Skill status (if you passed `--with-skill`):**
   ```sh
   rem-graph skill status
   ```
   Confirm the installed skill is `up to date` for each target.
3. **Hooks on disk:**
   - **Claude Code:** `.claude/settings.json` has `PreToolUse`, `SessionStart`, `UserPromptSubmit`,
     `SubagentStart` entries pointing to `.claude/hooks/rem-graph/`.
   - **Antigravity:** `.agents/hooks.json` has `rem-graph-search-guard`, `rem-graph-read-guard`,
     `rem-graph-ponytail` pointing to `./hooks/rem-graph/`.
   - **Codex:** `.codex/hooks.json` has `PreToolUse`, `SessionStart`, `UserPromptSubmit` pointing
     to `.codex/hooks/rem-graph/`.
   - **Cursor / Grok Build:** `.cursor/hooks.json` (`version: 1`) has `sessionStart`,
     `beforeSubmitPrompt`, `preToolUse` pointing to `.cursor/hooks/rem-graph/`.
4. **Root instructions:** Confirm both `<project>/AGENTS.md` and `<project>/CLAUDE.md` contain the
   `<!-- REM_GRAPH_START -->` … `<!-- REM_GRAPH_END -->` block.

### Step 4 — Complete client-specific one-time activation

- **Codex CLI:** Trust the project and run `/hooks` inside Codex to approve the hashes in
  `.codex/hooks.json`.
- **Antigravity IDE / CLI:** Antigravity reads MCP servers from the machine-local config only
  (`~/.gemini/config/mcp_config.json`, or legacy `~/.gemini/antigravity/mcp_config.json`), so
  `rem-graph install` intentionally leaves that file untouched and installs only project-local
  `.agents/hooks.json` (add `--with-skill` if you also want `.agents/skills/rem-graph/SKILL.md`). If `rem-graph` is not yet registered globally for
  Antigravity, add this once under `mcpServers` in `~/.gemini/config/mcp_config.json` (omit `type`):
  ```json
  {
    "mcpServers": {
      "rem-graph": {
        "command": "rem-graph",
        "args": ["serve", "--mcp"]
      }
    }
  }
  ```
- **All clients:** Restart the agent/IDE session so the new MCP server and hooks are loaded.

## Manage the agent skill separately

The authoring/recovery `SKILL.md` is opt-in (pass `--with-skill` to `rem-graph install`, or run
`rem-graph skill install`). Use the standalone `skill` subcommands to install, inspect, or refresh
it after upgrading `rem-graph`:

```sh
rem-graph skill install --yes
rem-graph skill status
rem-graph skill update --dry-run --diff
rem-graph skill update
```

## Configure it by hand

Any MCP client can start the server itself:

```json
{
  "mcpServers": {
    "rem-graph": {
      "command": "rem-graph",
      "args": ["serve", "--mcp"]
    }
  }
}
```

The server talks MCP over standard input and output. To pin it to one project regardless of where the client starts
it, add `"-p", "/path/to/project"` to `args`.

## Which project the server answers for

Started without `-p`, the server looks for a project in this order:

1. the nearest directory with an index at or above its working directory;
2. if there is none and the working directory is a repository or workspace root, the one indexed project below it, as
   long as there is exactly one;
3. the workspace the client announces when it connects, if that workspace is indexed.

If none of these gives a project, every tool still works, but each call must name the project with `projectPath`. The
server never guesses between several indexed projects. [MCP reference](../../../mcp.md#project-resolution)

## What the agent can ask

| Question                     | MCP tool             | Same thing on the command line        |
| ---------------------------- | -------------------- | ------------------------------------- |
| How does this area work?     | `rem_graph_explore`  | `rem-graph explore "<question>"`      |
| Show me this symbol or file  | `rem_graph_node`     | `rem-graph node <name>`               |
| Where is it defined?         | `rem_graph_search`   | `rem-graph search <name>`             |
| Who calls it?                | `rem_graph_callers`  | `rem-graph callers <name>`            |
| What does it call?           | `rem_graph_callees`  | `rem-graph callees <name>`            |
| What does changing it reach? | `rem_graph_impact`   | `rem-graph impact <name>`             |
| Which code does this?        | `rem_graph_semantic` | `rem-graph semantic "<question>"`     |
| What makes up this behavior? | `rem_graph_flow`     | `rem-graph flows show <id>`           |
| Is the index current?        | `rem_graph_status`   | `rem-graph status` (`-v` for details) |
| Which files are indexed?     | `rem_graph_files`    | `rem-graph files`                     |
| Are there import cycles?     | `rem_graph_check`    | `rem-graph check`                     |
| Give me the whole graph      | `rem_graph_export`   | `rem-graph export`                    |

An agent sees five core tools in its tool list by default (`explore`, `node`, `search`, `callers`, and `semantic`),
plus `flow` automatically when the default project declares at least one flow; the others can still be called. Set
`REM_GRAPH_MCP_TOOLS` to choose the list yourself, for example
`REM_GRAPH_MCP_TOOLS=explore,node,search,callers,semantic,flow,impact`. Every tool is read-only and marked as
such, so agents that honour MCP's hints do not ask for confirmation.

## Over HTTP

Editors that prefer HTTP, and remote development over SSH, can use the streamable-HTTP transport:

```sh
rem-graph serve --http            # listens on 127.0.0.1:8111
rem-graph serve --http --detach   # the same, in the background
rem-graph http list               # running HTTP servers
rem-graph http stop 127.0.0.1:8111
```

The HTTP server has no authentication. It listens on the local machine unless you pass another address with
`--http-addr`; keep it there, or put your own access control in front of it.
[MCP reference](../../../mcp.md)

## Keeping answers current

For each indexed project it serves, the server starts or joins one background process that watches the files and
updates the index. Every agent and editor on that project shares it. [Keeping the index current](keeping-current.md)
