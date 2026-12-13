# Troubleshooting

## Slow or apparently stalled indexing

`init`, `index`, and `sync` can write an opt-in JSONL diagnostic log:

```bash
rem-graph init /path/to/project --debug
rem-graph index /path/to/project --debug
rem-graph sync /path/to/project --debug

# Choose the output path explicitly; this also enables diagnostics.
rem-graph index /path/to/project --debug-log /tmp/rem-graph-index.jsonl
```

The default path is:

```text
.rem-graph/diagnostics/<command>-<UTC timestamp>-<pid>.jsonl
```

The CLI prints the selected path once, including with `--quiet --debug`.
`init` does not create `.rem-graph` early: it starts the log in a temporary
project-root file, then moves it into `diagnostics/` after the rebuild owns a
valid index root.

The log records phase timings, ordered parse/persist progress, one-second
heartbeats, files that remain in one stage for more than five seconds, and
batched reference-resolution mode/progress. Paths are project-relative. It
does not record source text, file contents, environment-variable values, or the
absolute project path. Logs are flushed after every JSON line and are not
deleted automatically.

Tree-sitter parsing is deliberately not timed out, skipped, or cancelled by the
watchdog. A `slow_file` event identifies where work is spending time; it does
not change the index result. A successful index still fully parses every
admitted file. If the user terminates a rebuild, the existing atomic rebuild
protocol leaves it in `phase=building` rather than publishing a partial index.

`--debug` controls the structured JSONL diagnostics. Existing tracing controls
remain separate and compatible:

```bash
REM_GRAPH_DEBUG=1 rem-graph index /path/to/project
RUST_LOG=rem_graph_resolve=debug rem-graph index /path/to/project
```

When reporting an indexing problem, include both:

```bash
rem-graph --version
```

and the generated JSONL file. The most useful records are `heartbeat`,
`slow_file`, `file_complete`, `resolution_setup`, and the final `session_end`.

## `rem-graph install --global` is rejected

**Cause:** Starting in `v0.59.0`, `rem-graph install`, `rem-graph uninstall`, and `rem-graph skill` are project-local only so user-wide agent configs (`~/.claude.json`, `~/.gemini/config/mcp_config.json`) are never modified automatically.

**Solution:** Run the installer from your repository root without `--global`:

```bash
rem-graph install --target=auto --yes --init
```

If you use Antigravity IDE/CLI and have not registered the global MCP entry yet, add the `rem-graph` entry once in `~/.gemini/config/mcp_config.json` (see [Connect a coding agent](site/en/guide/agents.md#step-4--complete-client-specific-one-time-activation)).

**Verify:** Run `rem-graph status . --json` and `rem-graph skill status`.

## Project-local hooks are not running or report missing `node`

**Causes (most to least likely):**

1. **Node.js is not on `PATH`:** The default hooks (`search-method-guard`, `large-read-guard`, `ponytail`) run via `node`.
2. **No project index exists yet:** The search and read guards stay inactive until `.rem-graph/rem-graph.db` or `.rem-graph/layer.json` exists.
3. **Client activation step pending:** Codex requires trusting the project and approving `.codex/hooks.json` with `/hooks`; Claude Code, Cursor / Grok Build, and Antigravity require restarting the session.

**Solution:**

```bash
node --version          # confirm Node.js is available
rem-graph init .        # build .rem-graph/ if missing
```

If you do not want hooks installed in a repository, opt out explicitly:

```bash
rem-graph install --target=auto --no-hooks --yes
```

**Verify:** Check `.claude/settings.json`, `.agents/hooks.json`, `.codex/hooks.json`, or `.cursor/hooks.json` for `rem-graph` hook entries, then restart the client session.

## `rem-graph status` prints only `OK`, shows an oversized WAL warning, or reports a lock

**Cause:** `rem-graph status` prints a compact one-line summary by default to save tokens for coding agents. A crashed writer can leave a stale lock, and a long-running reader can hold back SQLite WAL checkpointing.

**Solution:**

```bash
rem-graph status . -v          # full statistics, node/language counts, and pending files
rem-graph sync .               # reconcile pending edits and checkpoint WAL
rem-graph unlock .             # clear a stale lock left by a crashed process (safe while live processes run)
```

**Verify:** Re-run `rem-graph status .` and confirm it prints `OK` without warnings.

## MCP client asks for `projectPath` on every tool call

**Cause:** The MCP server was started outside an indexed directory and no single indexed project could be resolved automatically.

**Solution:** Index the repository (`rem-graph init .`), launch the editor/agent inside the project, or pin the project path in the MCP entry with `"-p", "/path/to/project"` (see [MCP project resolution](mcp.md#project-resolution)).

**Verify:** Call `rem_graph_status` (or `rem-graph status .`) without passing `projectPath`.

## `rem-graph ui` is refused, or file watching is inactive on WSL `/mnt/`

- **Browser viewer gate:** `rem-graph ui` is a preview command gated behind `REM_GRAPH_UI=1`. Run `REM_GRAPH_UI=1 rem-graph ui` from an indexed project.
- **WSL on Windows drives:** Projects under `/mnt/c/...` store new indexes in `.rem-graph-wsl/` and disable live watching automatically because inotify/SQLite locks do not bridge the Windows/WSL boundary reliably. Run `rem-graph sync .` manually, or move the repository onto the native Linux filesystem (`~/...`).
