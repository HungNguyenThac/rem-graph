# CLI Subcommand Reference

`rem-graph --help` is the authoritative command inventory. Every command accepts `--help` for usage details; the table below documents the current public surface without maintaining a separate unchecked count.

## Path Convention

- **Positional `[PATH]` only:** `init`, `uninit`, `index`, `sync`, `status`,
  `unlock`, `layers` (list), `ui`.
- **`-p`/`--path` only:** `search`, `files`, `callers`, `callees`, `impact`,
  `affected`, `check`, `audit`, `export`, `explore`, `semantic`, `node`,
  `flows` (`list`/`show`/`touched`/`check`/`draft`/`import`), `terms` (`check`),
  `layers` (`rm`/`prune`), `serve`.
- **No project path:** `install`, `uninstall`, `skill`, `flows guide`,
  `terms guide`, `version`, `completions`, `http`, `mcp`.

---

## Full Subcommand Table

| Subcommand        | Purpose                                                                                                                                                                                                    | Key flags                                                                                                                                                                                        |
| ----------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `install`         | Write project-local rem-graph MCP config, hooks, and compact root instructions (`--with-skill` opt-in for authoring SKILL.md; `--global` rejected)                                                         | `-t/--target`, `-l/--location`, `--local`, `-y/--yes`, `-i/--init`, `--no-hooks`, `--with-skill`, `--no-permissions`, `--print-config <id>`, `--prompt-hook`                                     |
| `uninstall`       | Remove project-local rem-graph MCP config, hooks, skill, and root blocks (inverse of `install`)                                                                                                            | `-t/--target`, `-l/--location`, `--local`, `-y/--yes`, `--no-hooks`                                                                                                                              |
| `skill`           | Install / update / uninstall / check the embedded agent skill (project-local only; `--global` rejected)                                                                                                    | `<action>` (install, update, uninstall, status)                                                                                                                                                  |
| `skill install`   | Write the embedded SKILL.md into each project-local agent skill directory                                                                                                                                  | `-t/--target`, `-l/--location`, `--local`, `-y/--yes` (`--global` rejected)                                                                                                                      |
| `skill update`    | Refresh the installed skill and marker-managed agent instructions                                                                                                                                          | `-t/--target`, `-l/--location`, `--local`, `--force`, `--diff`, `--dry-run` (`--global` rejected)                                                                                                |
| `skill uninstall` | Remove the skill from project-local agent skill directories                                                                                                                                                | `-t/--target`, `-l/--location`, `--local`, `-y/--yes` (`--global` rejected)                                                                                                                      |
| `skill status`    | Report install state per agent (up to date / locally modified / outdated / not installed)                                                                                                                  | `-t/--target`, `-l/--location`, `--local` (`--global` rejected)                                                                                                                                  |
| `init`            | Initialize `.rem-graph/` and run the first full index                                                                                                                                                      | `[path]`, `-t/--target` (also write project-level MCP config; default `none`), `-y/--yes`, `--parent [<PARENT>]` (optional branch or worktree), `--drop-layers`, `--debug`, `--debug-log <FILE>` |
| `uninit`          | Delete the project's `.rem-graph/` index; in a child layer's worktree, remove only its layer                                                                                                               | `[path]`, `-f/--force`                                                                                                                                                                           |
| `layers`          | List the layers of the repository's shared index; `rm` removes one, `prune` removes what no branch needs                                                                                                   | `[path]`, `-j/--json`; `rm <branch>`, `prune` (`--merged`, `--dry-run`), `-p/--path`                                                                                                             |
| `index`           | (Re-)index in full                                                                                                                                                                                         | `[path]`, `-f/--force`, `-q/--quiet`, `-v/--verbose`, `--debug`, `--debug-log <FILE>`                                                                                                            |
| `sync`            | Incremental sync: re-index only changed files, drop deleted ones, re-resolve                                                                                                                               | `[path]`, `-q/--quiet`, `--reanchor`, `--wait-timeout <SECS>`, `--debug`, `--debug-log <FILE>`                                                                                                   |
| `status`          | Compact index health and pending summary (`-v`/`--json` for full stats)                                                                                                                                    | `[path]`, `-v/--verbose`, `-j/--json`                                                                                                                                                            |
| `search`          | Qualified `Type::method`, `terms.json`, and FTS5 + multi-signal scored symbol search                                                                                                                       | `<search>`, `-p`, `-l/--limit`, `-k/--kind`, `-j/--json`, `--strict`                                                                                                                             |
| `files`           | List indexed files (tree/flat/grouped)                                                                                                                                                                     | `-p`, `--filter <DIR>`, `--language <LANG>`, `--pattern`, `--format`, `--max-depth`, `-j`                                                                                                        |
| `serve`           | Start the server; `--mcp` enters MCP stdio mode, `--http` serves streamable-HTTP MCP                                                                                                                       | `-p`, `--mcp`, `--no-watch`, `--http`, `--http-addr <HTTP_ADDR>` (default `127.0.0.1:8111`), `--detach`                                                                                          |
| `unlock`          | Clear a stale daemon lock (keeps live pids)                                                                                                                                                                | `[path]`                                                                                                                                                                                         |
| `callers`         | Who calls a symbol (actual calls/references/instantiations; `--include-imports` for import-only files)                                                                                                     | `<symbol>`, `-p`, `-l`, `-j`, `--strict`, `--file <FILE>`, `--include-imports`                                                                                                                   |
| `callees`         | What a symbol calls                                                                                                                                                                                        | `<symbol>`, `-p`, `-l`, `-j`, `--strict`, `--file <FILE>`                                                                                                                                        |
| `impact`          | Blast radius of changing a symbol (incoming deps, transitive)                                                                                                                                              | `<symbol>`, `-p`, `-d/--depth`, `-j`, `--strict`, `--file <FILE>`                                                                                                                                |
| `affected`        | Given changed files, the affected symbol set                                                                                                                                                               | `[files...]`, `-p`, `-d/--depth`, `-f/--filter`                                                                                                                                                  |
| `check`           | Detect circular dependencies (each cycle as `a.ts -> b.ts -> a.ts`)                                                                                                                                        | `-p/--path`, `-j/--json`                                                                                                                                                                         |
| `audit`           | Read-only Godot resource audit: orphan resources, dangling references, impact                                                                                                                              | `-p`, `--orphans`, `--dangling`, `--impact <path>` (≥1 required), `--verify-plan`, `--include <PREFIX>`, `--exclude <PREFIX>`, `-j/--json`                                                       |
| `flows`           | Declared business flows: list (with optional `-q/--query`), show, check, draft, import                                                                                                                     | `<action>` (`list`, `show`, `check`, `touched`, `draft`, `import`, `guide`), `-p`, `--dir`, `-q/--query` (`list`)                                                                                |
| `terms`           | Query terms: when and how to add one, and whether every name still exists                                                                                                                                  | `<action>` (`guide`, `check`), `check` takes `-p`                                                                                                                                                |
| `export`          | Export the whole code graph as NetworkX node-link JSON                                                                                                                                                     | `-p/--path`, `-o/--out <file>`, `--no-centrality`                                                                                                                                                |
| `explore`         | Explore a directory path (covering-index fast-path) or area with the `rem_graph_explore` engine (`skeleton` default; `--full` for source)                                                                  | `<query>`, `-p`, `--max-files <1..20>`, `--skeleton`, `--full`, `--max-chars <N>`, `-j/--json`                                                                                                   |
| `semantic`        | Locate code by meaning with the `rem_graph_semantic` engine (Semble's hybrid search; JSON locations, symbol names and `batchRead` hints)                                                                   | `<query>`, `-p`, `--top-k` (default 5), `--max-snippet-lines` (default `0` = locations only, `N` = snippet lines)                                                                                |
| `node`            | Read one or more symbols (up to 10; supports `file#Symbol` pins, overload cap, 9,600-char inline-safe cap (24,000 for a batch), 3+ batch smart-folding when bodies do not all fit), node ID, or file slice | `<targets...>`, `-p`, `-f/--file`, `--symbols-only`, `--full-signatures`, `--offset`, `--limit`, `--no-trail`, `--max-chars`, `-j/--json`, `--strict`                                            |
| `http`            | Inspect or stop detached HTTP MCP servers                                                                                                                                                                  | `<action>` (`list`, `status`, `stop`)                                                                                                                                                            |
| `mcp`             | Inspect foreground stdio MCP processes                                                                                                                                                                     | `list`, optional `--json`                                                                                                                                                                        |
| `ui`              | Open the browser viewer over the existing index (preview: refused unless `REM_GRAPH_UI=1`; see [the viewer reference](ui.md))                                                                              | `[path]`, `--port <N>`, `--no-open`, `--read-only`; alias `web`                                                                                                                                  |
| `version`         | Print the rem-graph version (same as `--version`)                                                                                                                                                          | —                                                                                                                                                                                                |
| `completions`     | Print or install shell completions                                                                                                                                                                         | `<shell>` (bash, zsh, fish, powershell, elvish), `--install`                                                                                                                                     |

`query` remains a visible backward-compatible alias for `search`; new scripts,
documentation, and diagnostics should use `search`.

`status` performs a read-only, scope-aware source inventory against the current
index. It reports pending added, modified, and removed paths even after those
changes were committed (a clean `git status` is not treated as an up-to-date
RemGraph index), after history rewrites, and in non-Git projects. The detector
reuses full-sync include/exclude/custom-extension rules and the same
`(size,mtime) → sha256` decision. JSON always includes counts plus
`addedPaths`/`modifiedPaths`/`removedPaths`; text lists the same paths only when
non-empty. Running status acquires only the normal read lease and does not mutate
the database.

In a git work tree, a full `index` or `sync` also records the commit it started at.
It records every path that may differ from that commit as well: paths git reported
dirty during the build, files whose size or mtime moved while it ran, and paths a
fresh scan and the database disagree on. Incremental syncs add the paths they
handle. `status` then classifies only git's candidates and those recorded paths,
by the same rules: what changed between the recorded commit and `HEAD`, plus what
`git status` reports now. The answer is the same as the full inventory's. The full
inventory still answers whenever git might not see a change:

- there is no record, the commit no longer exists, or the repository has no commit;
- the scope changed: config, root `.gitignore`, `.git/info/exclude`, extension
  overrides, index root, or binary version;
- the index was built through symlinks, or the repository has submodules;
- an untracked nested repository or an `assume-unchanged` or `skip-worktree` entry
  is present;
- git ignores a path the scan keeps, such as one an `include` override forces
  or one only the user-wide `core.excludesFile` ignores;
- a `.gitignore` below the root is among the candidates, or git itself ignores
  one in a directory the scan walks: its rules may have moved the scope of
  files git reports nothing about;
- git might call changed bytes or names clean: `core.autocrlf`, any gitattributes
  source (`.gitattributes`, `info/attributes`, and the global and system attributes
  files git resolves, including `core.attributesFile`), or a
  case-insensitive or Unicode-precomposing name match (`core.ignorecase`, the
  macOS and Windows default; `core.precomposeunicode`). On those systems the full
  inventory answers;
- a Shopify theme marker (`layout/theme.liquid`, `config/settings_schema.json`)
  is among the candidates, git may hide one (it ignores a marker, or a
  `config/` or `layout/` directory beside a `templates/` or `sections/` folder),
  or a theme the index records has lost every marker: a marker's coming or
  going makes the theme's unchanged JSON templates source or not;
- git is missing or does not answer within 10 seconds.

Git runs without optional locks, so `status` never rewrites `.git/index`.

### Project-path argument contract

Lifecycle commands (`init`, `uninit`, `index`, `sync`, `status`, `unlock`)
accept the project as an optional positional `[path]`. Query and analysis
commands accept their query/target as the positional argument and require
`-p/--path` for the project:

```bash
rem-graph status .
rem-graph sync .

rem-graph search "handle_node" -p . --json
rem-graph explore "node lookup flow" -p .
rem-graph node "handle_node" -p .
```

Do not append `.` as a positional argument to `search`, `explore`, or `node`
(`node` accepts 1–10 symbol targets, e.g. `rem-graph node a b -f x.ts -p .`,
and fails closed if a positional target looks like a project directory such as
`.`). On an argument error, use `rem-graph <command> --help`; a CLI-shape
mismatch is not a reason to abandon the index for grep.

`rem-graph sync` routes through the project's already-running shared daemon when
one is live (and neither `REM_GRAPH_NO_DAEMON=1` nor `--debug`/`--debug-log` is
set). The daemon queues worktree syncs on its FIFO turn order with 2-slot
freshness-preserving coalescing: callers arriving while a sync is already
scanning coalesce into one next pending pass (up to 64 live waiters) so every
caller observes edits present before its request without contending on a 30 s
`sync.lock` timeout or running duplicate passes. While queued or running, the
daemon streams queue/progress updates and 1 s heartbeats to the CLI spinner;
silence past 15 s (or the 30-minute hard wall cap) fails closed. An older
release daemon is drained and replaced once; a foreign daemon, `EPERM` sandbox
socket refusal, or unsupported build fails fast with zero retries and falls back
to a direct local sync. Direct `rem-graph sync` (no live daemon,
`REM_GRAPH_NO_DAEMON=1`, `--debug`/`--debug-log`, or fallback) waits on
`sync.lock` up to `--wait-timeout <SECS>` (default `300`, range `1..=3600`),
shows a waiting spinner when contended, reports `sync.lock` contention
separately from `index.lock`, and cancels immediately on Ctrl-C.

`explore` and `semantic` (and the prompt hook) ask the project's shared daemon when one is
running, so the semantic model it keeps loaded is not loaded again by every
call; the answer is the same text an in-process call prints. When no daemon
runs, the call answers in-process and starts one, best effort, for the next
call. A daemon loads the model in the background right after its startup
catch-up sync, so even its first natural-language query does not wait for it;
a daemon whose own environment has `REM_GRAPH_SEMANTIC=0` or no model skips
this. Loading the model opens no project and takes no lease. The daemon also
keeps the project's embeddings in memory between queries, one copy for every
session and call it answers, read on its first semantic query and brought up to
date, from the chunks written since, when the stored chunks change (in an
index with child layers it maps the root's chunks from one segment every
daemon shares instead); a call that
answers in-process reads them from the index each time and holds nothing (see [`mcp.md`](mcp.md#semantic-seeds)). It always answers in-process with `REM_GRAPH_NO_DAEMON=1`,
with `REM_GRAPH_SEMANTIC=0` or no installed model (the daemon reads its own
environment, and there is nothing to keep loaded), for a root too broad for a
daemon, or when the daemon is another build or does not answer within 30
seconds (4 seconds for the prompt hook, which must stay cheap).
An MCP session of a shared daemon keeps its own `REM_GRAPH_SEMANTIC=0`: it sends
it with each tool call it hands to the daemon.

`search` resolves qualified names (`Type::method`, `Class.method`) via index seek
and expands matching `.rem-graph/terms.json` phrases directly (`> Terms applied:`
in text mode; `--json` keeps stdout as a pure JSON array and writes stale-term
warnings to `stderr`). `search --json` includes each result's stable internal
`node.id`, which can be passed directly to `node`, avoiding name ambiguity:

```bash
rem-graph node "function:b8b1c4a981a1841066418516bc8ebf86" -p .
rem-graph node "src/a.rs#Foo" "src/b.rs#Bar" -p .     # inline file#Symbol pins
```

Inline `file#Symbol` pins and Ruby/JSDoc `Class#method` / `Class##priv`
spellings work for both single and batch `node` targets (and `callers`,
`callees`, and `impact` accept `Class#method` / `Class##priv` as well). Pinned
`node` lookups resolve the pinned file(s) first (up to 4 matching files before
falling back to B-Tree name lookup). Overloaded lookups (>10 definitions for a
single symbol, >3 per item in a batch) return a compact location list instead of
dumping files, and output obeys a 9,600-character inline-safe cap, or 24,000 for a
batch of 2+ symbols (3+ symbol batches fold >120-line fresh bodies into head +
tail when they do not all fit, and oversized single symbols close their code fence with an exact
`file`/`offset`/`limit` continuation; set `REM_GRAPH_NODE_MAX_CHARS=0` or
`[node] max_output_chars = 0` to restore the legacy 50,000-byte ceiling).

File mode accepts `--offset`/`--limit` as well as editor-style line selectors
for an inclusive read window (files longer than `[node] large_file_lines`,
default 200, without `--limit` return a symbol map with line ranges first; a
`--limit` or range is clamped to `[node] max_slice_lines`, default 200):

```bash
rem-graph node "src/main.rs:42" -p .                  # start at line 42
rem-graph node "src/main.rs:42-80" -p .               # lines 42 through 80
rem-graph node "src/main.rs#L42-L80" -p .             # GitHub/editor spelling
rem-graph node "src/main.rs" --offset 10 --limit 25 -p .
rem-graph node alpha beta -f src/svc.ts --no-trail -p .
```

The literal indexed path is resolved first, so a real filename ending in `:42`
is never reinterpreted. Only after a literal miss does `node` strip `:<line>`,
`:<start>-<end>`, `#L<line>`, or `#L<start>-L<end>`. Invalid, zero, reversed, and
overflowing selectors remain literal. Windows drive-relative `C:42` and `C:#L42`
also remain literal, while `C:\repo\src\main.rs:42` is unambiguous. CLI file mode
uses the selector directly; MCP callers can override its offset and limit as
described in [`mcp.md`](mcp.md).

A Markdown file (`.md`, `.mdx`, `.markdown`) that is not indexed is read from
disk and returns a heading outline where a code file returns a symbol map. With
`-f <doc.md>` the targets are headings or section numbers. Which paths are read
and how a heading is matched are defined in
[`mcp.md`](mcp.md#markdown-documents).

```bash
rem-graph node README.md -p .
rem-graph node docs/guide.md:10-50 -p .
rem-graph node docs/guide.md --symbols-only -p .
rem-graph node src/main.rs --symbols-only --full-signatures -p .
rem-graph node "4.10" "API / Auth" -f docs/guide.md -p .
```

With both `-p` and `-f <doc.md>`, a heading may contain `/` or share a directory's
name; only `.` and `..` are still refused as project directories. Without `-f`,
a target ending in a Markdown extension is read as a file, so write a symbol
named `md` with `::` (`Renderer::md`, not `Renderer.md`). Add `--strict` when a
script must tell a missing document from an answer: without it a miss exits `0`.

Case-insensitive exact-name search probes seek through `idx_nodes_lower_name`
rather than scanning `nodes`. Explore separately supplements its context seeds
with camelCase/snake-case segments, including Variable and Constant definitions.
These are query-time changes only; they do not change the stored graph.

Explore treats a slashed, extensionless path that exists as a regular file
inside the project (for example `scripts/deploy`) as an explicit but unindexed
path. It removes the path fragments from FTS and reports the path caveat instead
of returning unrelated matches. Slashed prose such as `input/output` stays in
the query, and absolute, `..`, or symlink-escaping paths are never followed.

> **Note:** `serve --no-watch` and `REM_GRAPH_NO_WATCH=1` are fully equivalent —
> both disable the live file watcher. See
> [Daemon, watch & environment variables](#daemon-watch--environment-variables)
> for the full env-var reference.

> **`init` / `index` refuse a too-broad root.** Running `rem-graph init` or
> `rem-graph index` against exactly `$HOME` or the filesystem root (`/`) is
> rejected with an error instead of building a home-wide index — that index
> would be enormous and would make a home-launched `serve --mcp` peg a CPU. Run
> these commands inside a specific project directory.

> **Unsupported-only projects are explicit.** If discovery sees files but none
> use a language RemGraph indexes, `init`/`index` prints the total and the five
> most common extensions, then states that RemGraph is inactive for the
> workspace. Empty projects keep the ordinary `No files found to index` output.

> **`affected` output fields.** `rem-graph affected` always emits JSON on stdout
> (there is no `--json` flag). Its keys are `changedFiles` (the input files),
> `affectedTests` (only the traversed dependents that look like test files, per
> `--filter` or the default test-path heuristics), `affectedFiles` (the
> sorted+deduped union of ALL traversed dependents plus the test set, so
> `affectedFiles ⊇ affectedTests`), and `totalDependentsTraversed` (the traversal
> count). `affectedFiles` LISTS the complete affected set — agreeing with
> `impact` / `audit --impact` — where previously only the count was surfaced.

---

## `rem-graph install` / `uninstall` — wire up AI agents

`install` writes the rem-graph MCP server entry into each supported agent's
config file; `uninstall` reverses it. No hand-editing of JSON/TOML required.

Supported agents (`ALL_TARGETS` order): **Claude Code, Cursor / Grok Build
(`cursor`, aliases `grok-build` / `grokbuild` / `grok`), Codex CLI, opencode,
Hermes Agent, Gemini CLI, Antigravity IDE, Kiro, Trae, Qoder, Zed, Zuno, VS Code
(`vscode`), GitHub Copilot CLI (`copilot-cli`), JetBrains (`jetbrains`).**
The written MCP command launches the Rust binary: `command: "rem-graph"`, `args: ["serve",
"--mcp"]` (Cursor / Grok Build and Kiro inject `--path <project>` on project-local
installs). `install` and `uninstall` are **project-local only** (`--global` is
rejected so user-wide configs are never modified).

**Default project-local hooks, compact root instructions & opt-in skill.** `rem-graph install`
always creates/updates the compact marker-fenced RemGraph block in both `<project>/AGENTS.md`
and `<project>/CLAUDE.md`, and installs three project-local hooks by default (pass `--no-hooks`
to skip). The embedded authoring/recovery `SKILL.md` is **opt-in** (pass `--with-skill`, or run
`rem-graph skill install`) so everyday MCP sessions rely directly on the server's
`initialize` instructions without extra skill-loading overhead:

1. `search-method-guard` — applies the strategy of the MCP `initialize` instructions: a
   structural `rg`/`grep`/`find`/`ls`, a source dump, or a noisy
   `rem_graph_explore`/`rem_graph_semantic` call on indexed code gets the one
   RemGraph call to make next time. On Claude Code and Codex the call still runs (a whole-file
   `cat` of a large indexed file runs as `rem-graph node --symbols-only`); on Cursor and
   Antigravity it is denied. On Claude Code an unquoted glob that zsh would reject
   (`--include=*.ts`) is quoted, under the usual permission check. Literal text (`rg -F`), located files, unindexed files,
   directories without source, and lookups after an edit of indexed source stay in shell; repo-wide `git diff` is bounded.
2. `large-read-guard` — flags direct unbounded reads on in-repo Markdown files
   (`.md`/`.mdx`/`.markdown`, except `AGENTS.md`/`CLAUDE.md`/`GEMINI.md`) and
   exploratory head probes (`offset: 1, limit >= 80` on Markdown > 250 lines),
   redirecting to `rem_graph_node` (sections, or the outline; bounded slices `< 80`
   lines at line 1 or mid-file slices stay allowed right before edits, as do
   `.prisma`/`.sql`),
   bounds oversized code reads (>250/200 lines or >25,000 chars), and attaches
   markdown outlines. On Claude Code and Codex an oversized read runs cut to a bounded slice with
   that note; on Cursor and Antigravity it is denied. During `rem-graph install`, the installer also warns
   (without mutating user entries) if legacy parallel `large-read-guard` or
   `search-method-guard` hooks exist outside RemGraph's hook namespace.
3. `ponytail` — self-contained lazy-senior-dev discipline hook (`lite`/`full`/`ultra`/`off`),
   with automatic global-install deduplication so it never double-injects.

Hook config targets:

| Client              | Hook scripts               | Hook config file        | Activation note                                                                                      |
| ------------------- | -------------------------- | ----------------------- | ---------------------------------------------------------------------------------------------------- |
| Claude Code         | `.claude/hooks/rem-graph/` | `.claude/settings.json` | Active after restart                                                                                 |
| Antigravity         | `.agents/hooks/rem-graph/` | `.agents/hooks.json`    | Local hooks installed (`--with-skill` for SKILL.md); MCP stays in `~/.gemini/config/mcp_config.json` |
| Codex CLI           | `.codex/hooks/rem-graph/`  | `.codex/hooks.json`     | Trust project and approve hooks via `/hooks`                                                         |
| Cursor / Grok Build | `.cursor/hooks/rem-graph/` | `.cursor/hooks.json`    | Active after restart (`--target=cursor` or `--target=grok-build`)                                    |

> **Kiro.** `rem-graph install` is project-local only (`--global` / `--location global`
> is rejected). Running `rem-graph install --target=kiro` or
> `rem-graph init --target=kiro <project>` writes a project-level
> `.kiro/settings/mcp.json` entry with an absolute `--path` to enable live
> catch-up and watching. Kiro does not expand `${workspaceFolder}` in a manually
> configured global `mcp.json`, so manual global setups cannot pin a per-project
> path.

> **Claude tool loading.** Claude entries carry `"alwaysLoad": true`, and the
> Explore tool also advertises `_meta["anthropic/alwaysLoad"] = true`. Together
> they keep the primary exploration tool available from the first prompt rather
> than hiding it behind tool search.

> **OpenCode 2.** The installer writes the native
> `mcp.servers.rem-graph` entry with `disabled: false` and `codemode: false`.
> Reinstall migrates the older `mcp.rem-graph` + `enabled` shape, and uninstall
> removes either shape while preserving JSONC comments and sibling servers.
>
> **The three GitHub Copilot targets.** They share the Copilot MCP surface but
> disagree on both the wrapper key and local-install support:
>
> | target        | file                                         | wrapper      | local install support          |
> | ------------- | -------------------------------------------- | ------------ | ------------------------------ |
> | `vscode`      | `.vscode/mcp.json`                           | `servers`    | supported (project-local)      |
> | `copilot-cli` | `~/.copilot/mcp-config.json`                 | `mcpServers` | global-only — skipped (manual) |
> | `jetbrains`   | `~/.config/github-copilot/intellij/mcp.json` | `servers`    | global-only — skipped (manual) |
>
> Under local-only install, `vscode` writes `.vscode/mcp.json` (run
> `rem-graph install --target=vscode` or `rem-graph init --target=vscode` per
> project for live watch). Because `copilot-cli` and `jetbrains` only read
> user-wide files, `rem-graph install` skips them — configure those files
> manually (use `rem-graph install --print-config copilot-cli` or `jetbrains`
> for the snippet). A manual Copilot CLI entry requires `"tools": ["*"]`, without
> which the CLI registers the server but exposes none of its tools, plus
> `"deferTools": "never"` so Explore is not hidden behind tool search. If you
> configure VS Code manually at user scope, use a bare `serve --mcp` without
> `${workspaceFolder}`, since VS Code expands that variable only in workspace
> `mcp.json`.

```bash
rem-graph install --yes                                              # auto-detect project agents (local only)
rem-graph install --yes --init                                       # install MCP + hooks + compact root docs, then init index
rem-graph install --target=claude,antigravity,codex,grok-build --yes # explicit list
rem-graph install --target=auto --no-hooks --yes                     # skip installing project-local hooks
rem-graph install --target=auto --with-skill --yes                   # also install the authoring/recovery SKILL.md (opt-in)
rem-graph install --print-config cursor                              # print the snippet only, no write
rem-graph install --prompt-hook                                      # also add the Claude UserPromptSubmit front-load hook (opt-in)
rem-graph uninstall --target=auto --yes                              # remove project MCP, hooks, skill, and root blocks
rem-graph uninstall --target=claude --no-hooks --yes                 # remove MCP/skill but keep project hooks
```

Behavior is idempotent (upsert by the `rem-graph` key). `uninstall` removes only
rem-graph's own MCP entry, hooks, skill, and `<!-- REM_GRAPH_START -->`/`<!-- REM_GRAPH_END -->`
instruction blocks, leaving sibling MCP servers and user-authored hooks intact.

**One-shot bootstrap.** `install -i/--init` runs the normal `init` flow in the
current directory only after the installer succeeds. It still runs when no
target is selected (`--target=none`), but never runs for `--print-config`.
Without `--init`, install never creates or changes an index. `init -y/--yes` is
the non-interactive compatibility flag; the Rust init flow currently has no
confirmation prompt, so it is behavior-neutral. Therefore
`rem-graph install --yes --init` is safe for unattended setup while retaining
all ordinary broad-root and existing-index guards.

**Project-local scope (`install`, `uninstall`, `skill`).** All three commands
default to project-local (`Location::Local`) and unconditionally reject
`--global` / `--location global` so user-wide configs are never modified.
Global-only targets (`hermes`, `copilot-cli`, `jetbrains`) are skipped under
local-only install and require manual configuration. User-profile environment
overrides (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`) are ignored by local installs.

**Codex CLI.** `rem-graph install --target=codex` writes
`<project>/.codex/config.toml`, project-local hooks (`.codex/hooks.json`), and
the project-root `<project>/AGENTS.md` (pass `--with-skill` to also write
`<project>/.agents/skills/rem-graph`). Detection, `--print-config`, install, and
uninstall all operate on the project-local files and never edit user-wide
configs. Codex loads the project layer only after that repository is marked
trusted; the installer prints this requirement instead of silently claiming the
local entry is active.

**Zuno.** `rem-graph install --target=zuno` writes `.zuno/zuno.json[c]` and the
project-root `AGENTS.md` (pass `--with-skill` to also write
`.agents/skills/rem-graph`; `--global` is rejected). The MCP entry uses Zuno's `mcp.<name>` wrapper with
`"command": ["rem-graph", "serve", "--mcp"]`. Install migrates the older
`mcp.rem-graph-mcp-server` key to `mcp.rem-graph` while preserving JSONC
comments and sibling entries.

**`--prompt-hook` (opt-in, Claude Code only).** Passing `--prompt-hook` writes an
additional `UserPromptSubmit` hook into Claude Code's config. Before each prompt
the hook calls `rem-graph prompt-hook`, which runs `rem_graph_explore` against the
nearest index and prepends relevant structural context to the prompt. This flag is
**off by default** and is never implied by `--yes` — you must pass it explicitly.
No other agent configs are affected.

### Editor adaptation: agents that need a project `--path`

Some editors launch the MCP subprocess from a non-project working directory and
do not advertise the project root in the MCP `initialize` handshake. For those, a
bare `serve --mcp` cannot find the project and degrades to home safe mode, so the
project-local installer pins an explicit `--path`:

- **Cursor** — `install` injects `--path <project>` automatically into the
  project-local MCP config.
- **Kiro** — `install --target=kiro` and `init --target=kiro` pin the concrete
  project path in `.kiro/settings/mcp.json` for live watch. Kiro does not expand
  `${workspaceFolder}` in a manually configured global `mcp.json`.
- **Zed** — `install --target=zed` and `init --target=zed` write
  `.zed/settings.json` with an absolute `--path`, which is required for live
  per-project indexing in Zed (a manually configured global `context_servers`
  entry has no `${workspaceFolder}` expansion).

### `rem-graph init --target` — index and wire an editor in one step

`init` accepts `-t/--target` to also write **project-level** MCP config right after
indexing — the project-scoped analog of `install --target=… --local`. It accepts
the same target values as `install` (csv ids such as `kiro,cursor`, plus `auto`,
`all`, `none`) and **defaults to `none`** (index only, no config written). The
config and its `--path` are written under the project being initialized, even when
the `[path]` argument differs from the current directory. It is idempotent.

When RemGraph creates a previously absent index root, it also creates a nested `.gitignore` containing only `*` (`<project>/.rem-graph/.gitignore` by default, or under the `REM_GRAPH_DIR` override). The file is created relative to a no-follow directory capability, without following or replacing an existing entry, and only after the new root's exclusive lease is held. An index root that already existed is never backfilled or modified, so unrelated files in a pre-existing custom root do not become hidden. The project's own root `.gitignore` is never created or changed. Failure to create this convenience file logs a warning but does not abort indexing.

```bash
rem-graph init                       # index only — no MCP config written (default none)
rem-graph init --yes                 # same init flow, explicit non-interactive entry point
rem-graph init --target=kiro         # index, then write this project's .kiro/settings/mcp.json with --path
rem-graph init . --target=kiro,cursor  # index + wire both editors project-level
rem-graph init /path/to/proj -t auto  # index that project + wire detected editors there
```

### `rem-graph init --parent` — child layers of one index

`init [path] --parent [<parent>]` makes the branch the git worktree `[path]`
has checked out a child layer of another layer of its repository's index,
instead of giving it an index of its own. A layer is a branch: the worktree
only checks it out. The index lives in the worktree that has the main branch
(`main`, or else `master`) checked out, and that branch is the root layer.
`<parent>` is a worktree (the layer of the branch it has checked out) or a
branch name. Left out, a branch named `ticket/<feature>/<id>` stands on
`buffer/<feature>`, which must already be a layer and must be in the ticket's
history, and any other branch stands on the main branch; so a chain such as
main, buffer, ticket works. The new layer starts with everything its parent
sees and stores only what its own tree changes; its first sync runs right
away. `rem-graph sync`, the daemon and every read command in `[path]` then work
on the layer of the branch it has checked out
([data model](data-model.md#layered-storage)).

It refuses, changing nothing, when `[path]` is not on a branch (a detached
HEAD; create one with `git switch -c <branch>`), already has its own index
(run `rem-graph uninit --force` there first) or already is a layer, when the
root worktree has uncommitted changes (the root layer holds only what the main
branch has committed), when the parent has no layer or the index is not
current, and when a layer of the parent's chain has an unfinished sync.
Running it again gives the branch its layer back: in a worktree whose link the
index no longer accepts, or in a worktree made again on the branch.

`git switch` in a child worktree switches the layer it reads; a branch without
a layer stops with a pointer to `init --parent`. While git is in the middle of
a merge or a rebase in a child worktree, every sync of its layer stops without
writing: `rem-graph sync` reports it, and a running watcher keeps the changes
and retries a full reconcile every 30 seconds until git finishes.

A parent syncs while it has child layers: each child keeps reading the
parent as it was when the child was made, until the child is made again. The
root of an index with child layers holds only what the main branch has
committed, so its sync, by `rem-graph sync` or the watcher, runs only when the
root worktree is on the main branch and `git status` reports nothing,
untracked files included: otherwise `rem-graph sync` exits non-zero naming up
to ten uncommitted paths, nothing is written, and a running watcher keeps the
changes and retries a full reconcile every 30 seconds until the worktree is
clean (a daemon whose startup catch-up finds it dirty hands its watcher the
same retry). Reads are not blocked: queries of the root, MCP calls with a
`projectPath` included, answer from the last clean sync, while the watcher
reports the sync as recovering. Without child layers the root syncs dirty or clean, as any index. A
sync that fails changes nothing, and its children are unaffected. In the root worktree, `index`, a rebuilding `init`,
and `uninit` refuse while child layers exist, naming each child's branch and
worktree; `init --drop-layers` rebuilds anyway, and each child then runs
`init --parent` again. In a child worktree, `index` is refused, `uninit`
removes only that layer ([below](#removing-layers)), and `init` without
`--parent` points at `sync`.

```bash
rem-graph init ~/src/app                                  # the index, in the worktree on main
rem-graph init ~/src/app-ticket-1 --parent ~/src/app      # the ticket's branch, a layer of main
rem-graph init ~/src/app-t2 --parent                      # ticket/<f>/<id> on buffer/<f>, else on main
rem-graph init --drop-layers ~/src/app                    # rebuild the root, dropping its layers
```

#### Re-anchoring a layer

A child reads its parent as the parent was when the child was made. After its
branch is rebased onto, or merges, the parent as it now is, the files the
parent changed since then show up as the child's own changes: a plain sync
keeps the child correct, but the child holds a copy of them.
`rem-graph sync --reanchor [path]`, in the child's worktree, pins the child on
its parent's current state and syncs the whole tree once, so the layer holds
only what its branch changes against that parent; the rows of the parent that
no layer sees any more are dropped. It is one sync: a reader sees the layer
before or after it, never in between. A layer others build on keeps exactly
what its children see. It is refused, changing nothing, in the root
worktree. A re-anchoring sync that fails changes nothing either: the layer
stays on its old anchor until a later sync re-anchors it.

Re-anchoring is due when the parent has synced past the child's pin and the
child's branch already holds the commit the parent last indexed from a clean
worktree (recorded for every layer another layer builds on). `status`
reports it (`reanchorDue`), as does `rem-graph layers`, and a tool answer
from that worktree ends with a line saying so until the layer is re-anchored,
from any process. It is not due while the parent, or a layer the parent reads,
has an unfinished sync. With

```toml
[layers]
reanchor = "auto"   # default "manual"
```

in the shared index's `config.toml`, a child's sync, a watcher's included,
re-anchors whenever it is due, and syncs as usual otherwise; a commit in the
child alone never makes it due. A `[layers]` value that cannot be read leaves `manual` in force, with a
warning.

#### Removing layers

`rem-graph uninit --force` in a child worktree stops its region's daemon,
removes its layer from the shared index and removes its `layer.json`; every
other layer keeps what it sees. Moving a layer onto another parent is
`uninit --force` and `init --parent <new parent>`.
`rem-graph layers rm <branch> [-p <worktree>]` removes a layer from any worktree of the
repository, for a branch whose worktree is gone. Both refuse a layer other
layers build on, naming them. `layers rm` also refuses a layer whose worktree
a session is using at one of the store's region daemons, and `layers prune`
keeps such a layer with a line naming it. Each daemon is asked while the
command holds the index exclusively, so a session that starts later finds the
layer gone and is refused. A layer counts as used both for the branch its
worktree is on and for the one its daemon still serves until it notices a
`git switch`. A daemon that runs but does not answer, or answers without
the branches of its sessions, fails the command and nothing is removed:
what it serves is unknown. A removal that stops part way leaves the layer
`removing`: every command in its worktree is refused until `rem-graph layers
prune` (or the same removal again) finishes it.

The layer of a deleted branch that no layer builds on is removed when the
root syncs and when `init --parent` runs, each with a log line naming the
branch; a renamed branch is a deleted one, and its worktree runs `init
--parent` again. If git cannot list the branches, or lists no main branch,
nothing is removed. `rem-graph layers prune [--merged] [--dry-run] [-p <worktree>]`
does the same on request, finishes stopped removals, with
`--merged` also removes the leaf layers whose branch is contained in its
parent's (merged, or without commits of its own: git cannot tell the two
apart) and checked out in no worktree, and drops every dead row no layer
sees; `--dry-run` prints what it would remove.

`rem-graph layers [path] [--json]` lists every layer of the shared index:
branch, parent, worktree (and whether it still exists), whether the branch is
present, contained in its parent's (merged, or without commits of its own), or
deleted, epoch, unfinished sync or
`removing`, how many files the layer holds itself, its pin on each ancestor
with how many of the ancestor's dead rows that pin keeps, and whether
re-anchoring is due. It reads under a shared lease.

```bash
rem-graph sync --reanchor ~/src/app-ticket-1     # after rebasing the ticket onto main
rem-graph layers ~/src/app                        # what each layer holds and keeps
rem-graph uninit --force ~/src/app-ticket-1       # remove one layer
rem-graph layers prune --merged -p ~/src/app      # remove contained and deleted branches' layers
```

---

## `rem-graph skill` — install the agent skill into your agents

`rem-graph skill` installs the optional bundled `SKILL.md` authoring and
recovery playbook into each supported agent's project-local skill directory
(also available via `rem-graph install --with-skill`). Everyday code lookup,
symbol reading, and caller tracing are already covered by the MCP server's
`initialize` instructions; load the skill when authoring or validating
`.rem-graph/terms.json` and `.rem-graph/flows/*.json`, diagnosing worktree
layers, or recovering a stale/broken index.

Four actions:

```bash
rem-graph skill install   --yes                         # install into all detected agents (project-local)
rem-graph skill install   --target=claude,cursor --yes  # explicit target list
rem-graph skill install   --target=auto --local         # explicit --local (same as default)
rem-graph skill update                                  # version/+/- summary, then refresh
rem-graph skill update    --diff                        # also show unified content diff
rem-graph skill update    --dry-run --diff              # preview without writing files
rem-graph skill update    --force                       # overwrite even locally-modified files
rem-graph skill uninstall --target=claude --yes         # remove from one agent
rem-graph skill status                                  # report state for all detected agents
rem-graph skill status    --target=all                  # report state for every agent
```

Eleven of the fifteen install targets have a skill directory. `--target`
accepts those eleven agent ids (`claude`, `cursor`, `codex`, `opencode`,
`hermes`, `gemini`, `antigravity`, `kiro`, `trae`, `qoder`, `zuno`) plus
`auto`, `all`, and `none`. Zed and the three GitHub Copilot targets are valid
install targets but have **no skill directory** (MCP config only), so passing
them to `rem-graph skill` is a no-op.
Default location is project-local (`Location::Local`); `--global` and
`--location global` are unconditionally rejected across `install`, `uninstall`,
and `skill`. Hermes is global-only and is therefore skipped under local-only
install (manual configuration required).

### Per-agent skill paths

| Agent       | Local skill dir                        |
| ----------- | -------------------------------------- |
| claude      | `.claude/skills/rem-graph/`            |
| cursor      | `.cursor/skills/rem-graph/`            |
| codex       | `.agents/skills/rem-graph/`            |
| opencode    | `.opencode/skill/rem-graph/`           |
| hermes      | (global-only — skipped; manual config) |
| gemini      | `.gemini/skills/rem-graph/`            |
| antigravity | `.agents/skills/rem-graph/`            |
| kiro        | `.kiro/skills/rem-graph/`              |
| trae        | `.trae/skills/rem-graph/`              |
| qoder       | `.qoder/skills/rem-graph/`             |
| zuno        | `.agents/skills/rem-graph/`            |

Note: opencode uses the singular `skill/` directory name (not `skills/`).
Codex, Antigravity, and Zuno may share `.agents/skills/` — writing more than one
of those targets to the same scope is idempotent (same content and hash). Zuno
uses the standard path intentionally because it already discovers that path;
installing a second copy under `zuno/skills` would make same-name lookup
ambiguous.

### Update semantics

The installed skill includes `SKILL.md` and the guides it links under
`references/`. `skill update` compares each managed file against its embedded
version using a git blob SHA-1. A missing reference is restored on update;
a locally edited reference protects the bundle from an unforced update.

- **Unchanged** — installed file matches the embedded version; nothing to do.
- **Update** — installed file was written by rem-graph and is now outdated; the
  file is refreshed automatically.
- **Locally modified** — the file has been edited by hand (hash drifted from the
  recorded install hash); the file is **skipped** with a "locally modified — use
  `--force` to overwrite" note. Pass `--force` to overwrite anyway.

A small sidecar file (`.rem-graph-skill.json`) next to `SKILL.md` records the
installed hashes, version, and timestamp. Deleting the sidecar causes the update
check to treat the file as locally modified (conservative).

Before any write, `skill update` prints the installed-to-embedded version
transition and deterministic added/removed line counts. Add `--diff` for a
three-context unified diff. Add `--dry-run` to print the identical preview while
leaving both `SKILL.md` and its sidecar untouched. `skill status` includes the
same provenance, for example:

```text
Codex CLI: outdated (0.40.1 -> 0.47.0)
opencode: locally modified (base 0.40.1; embedded 0.47.0)
```

The same `skill update` command also refreshes RemGraph's marker-fenced
instructions for targets that install them: Claude Code, Codex CLI, opencode,
Gemini CLI, and Zuno. Only the bytes between `<!-- REM_GRAPH_START -->` and
`<!-- REM_GRAPH_END -->` are replaced; surrounding user instructions are
preserved. For example:

```bash
rem-graph skill update --target=zuno
# refreshes project-root AGENTS.md and .agents/skills/rem-graph/SKILL.md
```

`--dry-run` previews this instructions action as well as the Skill change and
writes neither file. `--force` applies only to locally modified `SKILL.md`
content; the instructions block is already explicitly installer-managed by its
markers.

---

## `rem-graph explore` — skeleton and output cap

```bash
rem-graph explore "node lookup flow" -p . --max-chars 4000
rem-graph explore "node lookup flow" -p . --full
```

`--skeleton`, `--full`, and `--max-chars` are the `mode` and `maxChars` inputs
of `rem_graph_explore`; [the MCP reference](mcp.md#tool-usage-notes) defines
what a skeleton holds and how the cap is clamped. `--max-chars 0` is an error,
and `--full` does not combine with `--skeleton`.

When neither `--skeleton` nor `--full` is passed, `REM_GRAPH_EXPLORE_MODE`
(`skeleton` or `full`, forwarded per call so shared daemons stay isolated)
overrides the project's `[explore]` config, which itself defaults to
`"skeleton"`:

```toml
[explore]
default_mode = "skeleton"  # default when absent or unreadable; set "full" for verbatim source
max_chars = 6000           # optional default cap for skeleton mode only (never shrinks --full)
```

---

## `rem-graph files` — list indexed files

Lists the files in the index (tree/flat/grouped). Two independent filters:

```bash
rem-graph files -p .                            # all indexed files (tree)
rem-graph files -p . --filter src/components     # only files UNDER this directory
rem-graph files -p . --language gdscript         # only files of this language
rem-graph files -p . --filter src --language go  # combine: Go files under src/
```

- **`--filter <DIR>`** — a **path-prefix** filter: keeps only files whose
  repo-relative path starts with `<DIR>` (a leading `./` is also matched). This
  is a directory filter, not a language filter (it is a faithful port of the
  upstream `--filter <dir>` flag and keeps that meaning).
- **`--language <LANG>`** — keeps only files whose language equals `<LANG>`,
  matching the exact names `status` prints (e.g. `gdscript`, `godot_scene`,
  `godot_resource`, `godot_project`, `python`, `rust`). The match is an exact,
  case-sensitive comparison; a `<LANG>` no file uses yields an empty result with
  no error and no hint.

**Symbol count semantics.** The per-file "symbols" count shown by `files` is the
**live count of graph nodes for that file** (`COUNT(*)` over the `nodes` table),
so it stays consistent with what `search`/`callers`/`callees` see. This matters
for Godot `.tscn`/`.tres` files: their scene/resource marker nodes are added by
the framework resolver after the initial extractor, so the stored
`files.node_count` column (which records only the initial extractor's count) can
read `0` while the graph actually holds those nodes. `files` recomputes the
displayed count from the `nodes` table for display only — it never rewrites the
stored `files.node_count` column, so the golden output is unaffected.

`files --json` lists each file's `path`, `language`, `nodeCount`, `size` and
`errors`: the errors extraction recorded for it, such as a parse that produced no
symbols or a file over `max_file_size` (an empty array when it parsed cleanly).

---

## `rem-graph audit` — read-only Godot resource audit

`audit` is a separate, **read-only** analysis surface for Godot projects. It is
computed entirely from the existing graph plus on-disk existence checks — it adds
no extraction and writes no nodes/edges, so it is golden-neutral and never
perturbs `check` or any other output. It is its own subcommand (not a flag on
`check`), so `check`'s parser, `--help`, and output stay unchanged.

At least one mode flag is required:

```bash
rem-graph audit --orphans -p .                 # .tres/.tscn resources nothing references
rem-graph audit --dangling -p .                # path references whose target is missing on disk
rem-graph audit --impact res://buff.tres -p .  # what references a given changed path
rem-graph audit --orphans --dangling --json -p .   # combine modes; structured JSON output
rem-graph audit --orphans --exclude addons/ -p .   # denoise: drop addons/ results
rem-graph audit --dangling --include Data/ -p .    # narrow: keep only Data/ results
rem-graph audit --impact res://player.gd --verify-plan --json -p .  # derived load/open plan
```

**`-p` is the project root, not a result filter.** `-p/--path` selects which
project to audit (consistent with every other subcommand). To narrow the
**results**, use the CLI-layer prefix filters:

- **`--include <PREFIX>`** — keep only results whose path is under `<PREFIX>`.
- **`--exclude <PREFIX>`** — drop results whose path is under `<PREFIX>`, e.g.
  `--exclude addons/` to denoise a Godot project's vendored plugin tree.

Both are repeatable and `/`-normalized; `--include` keeps a result if it matches
any include prefix, then `--exclude` drops any that match an exclude prefix. The
filters are applied in the CLI layer over the orphan / dangling / impact lists
(matching `filePath` for orphans, `fromFile` for dangling and impact rows); the
underlying graph functions stay pure, so the report is deterministic.

**How references resolve (why this is path-based).** Godot `.tres`/`.tscn`/
`project.godot` files have no tree-sitter grammar, so they get no `file:` graph
node, and their `ExtResource(...)` references stay in the `unresolved_refs` table
(they never become golden-compared `edges`). The audit therefore keys on the
resource's repo-relative **path** — the `files` row plus the path-shaped
`reference_name`s — not on incoming graph edges.

- **`--orphans`** — a `.tres`/`.tscn` whose path no reference names. Sorted by
  path. In `--json`, each orphan carries `reason` (`no_path_reference`),
  `confidence`, and an optional `note`. `confidence` is a **static** signal:
  `"low"` for Godot resource/scene files (whose inbound references can be
  data-driven numeric ids / DSL paths that static analysis does not follow, so
  "orphan" is not proof of zero use), `"high"` otherwise. It is a structural
  caveat, not a runtime guarantee.
- **`--dangling`** — a path-shaped reference (`reference_name` contains `/` and
  ends in `.tres`/`.tscn`/`.gd`/`.res`, or whose language is a Godot non-script
  language) whose target does not exist on disk under the project root.
  **Exclusion precedence:** (1) a normalized target under `.godot/` or `addons/`
  is excluded first (never dangling, regardless of disk state); (2) then a
  `godot:dynamic:` reference is excluded; (3) only the survivors get the
  disk-exists check. `--dangling` reports missing resource/script **paths**
  only — a reference must look like a path (contain `/`, or carry a resource
  extension) to be a candidate. A bare `[connection] method="_on_X"` signal
  handler name is not a path and is never reported, whether or not the handler
  method exists; signal-method resolution is out of scope.
- **`--impact <path>`** — the reverse-dependency list for a changed path: every
  reference whose normalized target equals it, plus any resolved incoming edges
  on that path's `file:` node (present for `.gd` / grammar-backed files). In
  `--json`, each affected site carries `fromFile`, `line`, `edgeKind`, `target`
  (the changed path, echoed onto every row), and an optional `edgeSubkind`.
  `edgeKind` surfaces the graph EDGE kind that links the site (`references` /
  `instantiates` for resolved edges; the reference's kind for unresolved refs) —
  it is the structural relation, not a domain-semantic label. `edgeSubkind` is a
  finer **structural** extraction label, present for Godot refs only:
  `script_attach`, `scene_instance`, `ext_resource`, `group_member`,
  `signal_method` (and the reserved `gdscript_load_path`). It records _how_ the
  reference was extracted, NOT a domain/business meaning. When `--impact`
  produces no affected sites for a Godot resource/script path, a `note` field
  (text and JSON) flags that data-driven numeric-id / DSL references are not
  included by default — so "nothing references X" is not proof of zero use.
- **`--verify-plan`** (used with `--impact`) — emits a derived
  `verifyPlan` view reshaping the impact result into a load/open plan:
  `{ changed, loadScripts: [res:// .gd], loadResources: [res:// .tres/.res], openScenes: [res:// .tscn], reasons: [{file, line, edgeKind, edgeSubkind?}] }`.
  Pure CLI reshape of the impact data (no new graph queries); `reasons` carry
  `edgeSubkind` when present.

This is a static structural report. Runtime `ResourceLoader` load-verification
is out of scope (that is Godot MCP Pro's job).

---

## Symbol lookup failures and `--strict`

`callers`, `callees`, and `impact` require an exact symbol match. If the name
does not exist, they exit non-zero and suggest `rem-graph search <name>` for
fuzzy search instead of silently substituting the highest-ranked result.
`--strict` retains its separate contract: after an exact match, an empty result
also exits non-zero.

| Case                           | Default                              | `--strict` |
| ------------------------------ | ------------------------------------ | ---------- |
| No exact match (symbol absent) | Fails                                | Fails      |
| Exact match with results       | Succeeds                             | Succeeds   |
| Exact match with zero results  | Succeeds and prints the empty result | Fails      |

### Ancestor-index retargeting on mutating commands

`index`, `sync`, `uninit`, and `unlock` walk UP from the given path to find an
index, so running one inside an unindexed subdirectory operates on the nearest
indexed ANCESTOR. That is intentional — one index serves a whole tree — but it is
now announced on **stderr** instead of happening silently:

```
Warning: /repo/child has no RemGraph index, so this command resolved to an
         ancestor index at /repo and will operate on THAT project, not on /repo/child.
         Run `rem-graph init /repo/child` first if you meant to give it its own index.
```

It matters most for `uninit --force`, which would otherwise delete an index the
user never named. Stdout stays machine-readable and unchanged.

---

### `--file` — disambiguating same-named definitions

When two files define the same symbol, `callers` / `callees` / `impact` render
one section or blast radius per distinct `(filePath, qualifiedName)` definition;
same-definition overloads stay together. The backward-compatible top-level JSON
arrays remain an explicitly labelled union. `--file <FILE>` keeps only the
definition declared in that file:

```bash
rem-graph callers target --file src/alpha.ts      # only alpha.ts's callers
rem-graph callees target --file alpha.ts          # a trailing path suffix works
rem-graph impact  target --file src/alpha.ts --json
```

The filter matches the whole project-relative path or any **segment-aligned**
trailing suffix, so `other.ts` never selects `my_other.ts`. Windows separators
and a leading `./` are normalized.

A filter that matches no definition does not fabricate an empty answer. It
falls back to all definitions and sets `filteredOut: true` plus a human-readable
`note`. JSON also exposes `targets`, `ambiguous`, `aggregation`, and
`definitions[]`; caller/callee definitions carry their own `total`, `limit`,
`truncated`, relation list, and contributing edges. The legacy top-level union
has the same three truncation fields. Human output says `Showing N of M` whenever
`--limit` hides rows.

---

## `rem-graph impact` — edge counts in `--json`

`impact --json` emits `symbol`, `depth`, `targets`, `ambiguous`, `aggregation`,
`file`, `filteredOut`, `note`, `definitions`, `nodeCount`, `edgeCount`,
`resourceEdgeCount`, `affected`, and `godotDynamic`. Each definition contains
its own roots, affected set, edges, and counts; the top-level values remain their
deduplicated union. The two edge counts split like this:

- **`edgeCount`** — **all** impact edges: the graph-traversal edges reached from
  the matched symbols, **plus** the Godot static resource edges (a `.tscn` /
  `.tres` / `project.godot` referrer of the target file). It is the total, not
  the code-only figure.
- **`resourceEdgeCount`** — just the resource share of that total. Code edges are
  therefore `edgeCount - resourceEdgeCount`; no third field is needed.

The resource count comes from the same referrer set that gets appended to
`affected` — sorted, deduped, and restricted to files the graph traversal did not
already reach — so the count and the list can never contradict each other, and a
referrer that also has a real graph edge (a GDScript `preload`, say) is counted
once rather than twice. A pure-code target reports `resourceEdgeCount: 0` and an
`edgeCount` identical to what earlier versions produced.

This matters for Godot projects, where the referrers of a `.gd` script live in
resource files that have no tree-sitter grammar and so no graph edges of their
own. Such a target used to report `nodeCount: 13, edgeCount: 0` while listing 12
referrers under `affected`; it now reports `edgeCount: 12` with
`resourceEdgeCount: 12`. See [`godot.md`](godot.md#resource-audit-rem-graph-audit).

---

## `rem-graph terms` — query terms

`terms guide` prints when to add a [query term](mcp.md#query-terms), what a term
is worth, its format, how to choose phrases and names, and how to check the result. An agent reads it
before editing the table.

`terms check` looks every name of every phrase up in the current index and
prints one line each:

- `ok`: one definition;
- `ambiguous`: several definitions fit. Their indexed `file:line` locations
  follow; ambiguity alone does not fail the check;
- `missing`: none does.

In symbol mode, `node` shows a declared term on a definition only when one of
the phrase's names resolves to that definition without ambiguity. A different
ambiguous name in the same phrase neither adds nor suppresses labels. Search
expansion is unchanged.

An `ambiguous` name still works in `search` and `explore`, but
[`semantic`](mcp.md#query-terms) shows a definition only for a name that is `ok`:
write `Class.method` rather than `method`.

A name carries no file or kind, and is looked up as a flow step's `symbol` is
(below), except that a test's definition counts only when there is no other. It
exits non-zero on a `missing` name, on a table that cannot be read, on two
phrases that read the same (neither applies), and when no phrase is declared at
all. An unknown key in `[terms]` is warned about and does not change the exit
code. It reads the index as it is, so run `rem-graph sync` first:

```bash
rem-graph sync . && rem-graph terms check -p .
```

---

## `rem-graph flows` — declared business flows

A flow names, once, what takes part in a piece of business behavior, including
what the graph cannot connect. Each flow is one JSON file, `<id>.json`:

```json
{
  "id": "student-enrollment",
  "title": "Student enrollment",
  "description": "A student picks a course; the seat is checked, saved, announced.",
  "phrases": ["enroll a student", "sign up"],
  "related": ["group-enrollment"],
  "steps": [
    { "role": "entry", "symbol": "EnrollmentController.create" },
    { "role": "logic", "symbol": "EnrollmentService.enroll", "note": "Extend here." },
    {
      "role": "event",
      "symbol": "EnrollmentCreatedHandler.handle",
      "via": "event enrollment.created"
    },
    { "role": "test", "file": "test/enrollment.e2e-spec.ts" }
  ]
}
```

`id`, `title`, `description` and `steps` are required; `id` equals the file
name and holds only letters, digits, `-`, `_` and `.`. A step has a `role` and a `symbol`, a `file`, or both; `kind` (`method`,
`class`, `component`...), `via` and `note` are optional. Unknown keys are
refused. The shared roles are `entry`, `guard`, `logic`, `storage`, `event`,
`job`, `ui`, `config` and `test`; another role is accepted with a warning.

The files are read from `flows/` in the index directory. `[flows] dir` in the
index directory's `config.toml` names a directory of the project instead (for
example `docs/flows`, to review and version them); `--dir` overrides both, for a
machine with no local config such as CI. Absolute paths, `..` and symlinks are
refused. Nothing is written to the index, so an edit needs no `sync`.

Each step is looked up in the current index when it is read. A symbol is
matched by exact name; a qualified one (`A.b`, `A::b`) by whole segments, so
`EnrollmentService.enroll` does not match `GroupEnrollmentService.enroll`.
Definitions in test files count only when there is no other, except for a step
whose role is `test`. A step is:

- `ok`: one definition (overloads in one file count once), or, for a step that
  is only a file, the file exists;
- `moved`: no longer in its declared `file`, and defined in exactly one other
  place;
- `ambiguous`: more than one definition fits;
- `missing`: none does.

`flows list` prints each flow with the state of its steps (accepts `-q/--query <text>`
to filter by `id`, `title`, `phrases`, and `description`, honoring `[terms] ignore_diacritics`,
and distinguishes zero declared flows from zero query matches), `flows show <id>`
the skeleton (role, place, signature, `via`, `note`). `flows show <id> --outline`
prints the flow's shape without notes, signatures or declared-source lines (it
keeps `via` and the observed calls) and does not combine with `--json`.
`flows check` exits
non-zero on a `missing` or `ambiguous` step, on a declaration it cannot read,
and when there is no flow at all; `moved` is only reported. It reads the index
as it is, so run `rem-graph sync` first, for instance in CI:

```bash
rem-graph sync . && rem-graph flows check -p . --dir docs/flows
```

In `flows show --json`, `declaredFields` identifies author input. Symbol
locations and signatures come from the index; each step's `statusSource`
distinguishes a symbol lookup from a filesystem check for a file-only step.
`observedCalls` lists direct indexed calls from a resolved step to the next
resolved step **only when adjacent in the declaration** (1-based step numbers).
An absent edge is not a failed step. Neither the order nor `via` creates an edge.

`flows touched` lists the flows and steps whose file changed: the file a step
declares or the one its symbol is in. Without `--base` the changes are those
against `HEAD`; with `--base <ref>`, those since the ref's merge base with
`HEAD`. Uncommitted and untracked files count in both. It needs a git work tree,
only reports (exit 0), and like `check` reads the index as it is.

With a nonempty diff, a missing symbol with no declared file has unknown
impact. `flows touched` lists it separately (`unresolvedSteps` in JSON), not
as a hit in `flows`: the symbol may already have been missing before the diff.
A declared path can still be compared even if its file no longer exists.
When no step has unknown impact, the JSON field is absent.
Changed candidate files of an ambiguous symbol are only possible matches
(`possibleSteps[].candidateFiles`). A changed declared path still counts in
`flows[].steps[].files`, independently of those candidates.

```bash
rem-graph sync . && rem-graph flows touched -p . --base origin/main
```

Declaring them:

- `flows draft <symbol>` prints a declaration built from what the entry point
  calls (`--depth`, default 3; `--file` tells apart same names): steps in call
  order, roles guessed from paths and names, and the test files that call it.
  It saves nothing. Review it: events, jobs and UI the call graph cannot see are
  not in it.
- `flows import <file>` (`-` for stdin) checks a declaration and saves it as
  `<id>.json` in the flows directory, creating it; an existing flow needs
  `--force`. Steps that do not resolve are warned about and saved all the same.
- `flows guide` prints the purpose, the format, how to choose steps and phrases,
  how to check a flow and when to update one. An agent reads it before declaring one.

Once flows are declared, query answers name them on their own; see
[Business flows in answers](mcp.md#business-flows-in-answers). `impact --json`
carries them in an added `flows` field. Without flows, answers are unchanged.

---

## `rem-graph export` — whole-graph export + centrality

Exports the entire code graph as **NetworkX node-link JSON**
(`{directed, multigraph, graph, nodes, links, edges}`).

```bash
rem-graph export --path . --out graph.json   # with deterministic centrality (default)
rem-graph export --path .                    # print to stdout
rem-graph export --path . --no-centrality    # skip the PageRank pass (faster on huge graphs)
```

**Node fields:** `id`, `label` (=name), `kind`, `file_type` (`File` -> `"file"`,
other symbols -> `"code"`), `source_file` (=file_path), `qualified_name`,
`language`, `start_line`, `end_line`, `signature`; with centrality, also
`pagerank`, `god_score` (=pagerank), `in_degree`, `out_degree`.

**Edge fields** (under both `links` and `edges`): `source`, `target`,
`relation` (=kind), `kind`, `line`, `metadata`.

Centrality is a deterministic pure-Rust PageRank (damping 0.85, 30 iterations,
id-sorted order — byte-reproducible), computed over dependency edges only
(excluding structural `contains` edges). Higher `god_score` = more central
("god node"), i.e. higher change-risk and read priority.

---

## `rem-graph completions` — shell completions

Generates shell completion scripts. Without `--install`, the script prints to
stdout so you can pipe or redirect it wherever you want. With `--install`, the
command writes the script to the standard per-shell location and tells you where.

```bash
rem-graph completions bash        # print to stdout
rem-graph completions zsh
rem-graph completions fish
rem-graph completions powershell
rem-graph completions elvish

rem-graph completions bash --install        # write to the standard location + report path
rem-graph completions zsh --install
rem-graph completions fish --install
rem-graph completions powershell --install
rem-graph completions elvish --install
```

`--install` is **idempotent** — re-running it overwrites the completion file in
place and never adds duplicate lines to any rc or profile file. Safe to run again
after a rem-graph upgrade.

The design writes a **completion file** and, where needed, a single
**source/dot-source reference** in the shell rc — it does not paste the full
completion script inline into rc files. This keeps rc files small, makes upgrades
a simple file-overwrite, and avoids the PowerShell `UsingMustBeAtStartOfScript`
error that fires when `using namespace` lines land in the middle of a non-empty
`$PROFILE` (see the PowerShell section below).

### Bash

**One command:**

```bash
rem-graph completions bash --install
```

Writes to `${XDG_DATA_HOME:-~/.local/share}/bash-completion/completions/rem-graph`.
The bash-completion package auto-loads every file in that directory — no `.bashrc`
edit required. Open a new shell and Tab completion works.

**Manual fallback:**

```bash
rem-graph completions bash > ~/.local/share/bash-completion/completions/rem-graph
```

Or, for the current session only (not persisted across reboots):

```bash
source <(rem-graph completions bash)
```

### Zsh

**One command:**

```bash
rem-graph completions zsh --install
```

Writes to `~/.zfunc/_rem-graph`. If `~/.zfunc` is not yet on your `$fpath`, add
this line to `~/.zshrc` **before** the `compinit` call (the command reminds you
if it detects it's missing):

```zsh
fpath+=~/.zfunc
```

Then open a new shell or run `exec zsh`.

**Manual fallback:**

```bash
rem-graph completions zsh > ~/.zfunc/_rem-graph
# then ensure fpath+=~/.zfunc is in ~/.zshrc before compinit
```

### Fish

**One command:**

```bash
rem-graph completions fish --install
```

Writes to `~/.config/fish/completions/rem-graph.fish`. Fish auto-loads every
file in that directory — no `config.fish` edit needed. Open a new shell and Tab
completion works immediately.

**Manual fallback:**

```bash
rem-graph completions fish > ~/.config/fish/completions/rem-graph.fish
```

### PowerShell

**One command:**

```powershell
rem-graph completions powershell --install
```

This does two things:

1. Writes the completion script to a **separate file**:
   `%LOCALAPPDATA%\rem-graph\completion.ps1`
2. Appends a single idempotent dot-source line to `$PROFILE`:
   `. "<absolute-path-to-completion.ps1>"`

Re-running keeps exactly one dot-source line in `$PROFILE`.

**Why a separate file, not inline?** The script generated by clap_complete begins
with `using namespace System.Management.Automation`. PowerShell requires `using`
statements at the very start of a script; appending them to a non-empty `$PROFILE`
raises `UsingMustBeAtStartOfScript`. Writing to a separate `.ps1` file (where
`using` is legal at the file's start) and dot-sourcing it sidesteps this entirely.

**Manual fallback:**

```powershell
# 1. Write the script to its own file
rem-graph completions powershell > "$env:LOCALAPPDATA\rem-graph\completion.ps1"

# 2. Add a dot-source line to $PROFILE (run once)
Add-Content $PROFILE "`n. `"$env:LOCALAPPDATA\rem-graph\completion.ps1`""
```

**Tab-completion tip:** PowerShell's default Tab key cycles through candidates one
at a time. To get a menu listing all options at once, press `Ctrl+Space`, or add
this to `$PROFILE`:

```powershell
Set-PSReadLineKeyHandler -Key Tab -Function MenuComplete
```

### Elvish

**One command:**

```bash
rem-graph completions elvish --install
```

Writes to `~/.config/rem-graph/completion.elv`. Elvish does not have an
auto-load directory for completions, so you need to source the file manually.
Add this line to `~/.config/elvish/rc.elv`:

```elvish
eval (slurp < ~/.config/rem-graph/completion.elv)
```

**Manual fallback:**

```bash
rem-graph completions elvish > ~/.config/rem-graph/completion.elv
# then add: eval (slurp < ~/.config/rem-graph/completion.elv) to ~/.config/elvish/rc.elv
```

---

## `rem-graph mcp list` — see the running stdio MCP servers

`serve --mcp` runs in the foreground, so several stdio MCP processes can be alive
at once — one per client window — with nothing tying them to a project directory.
Each foreground `serve --mcp` registers itself in a global, PID-keyed registry, and
`mcp list` reads it back:

```bash
rem-graph mcp list          # table
rem-graph mcp list --json   # machine-readable
```

The table columns are `PID`, `STARTED`, `VERSION`, `LAUNCH PROJECT`.
`LAUNCH PROJECT` is last and never truncated — it is the field a human reads to
recognize a stale row. A server launched without `--path` (the Kiro / Qoder shape)
shows `<none>`.

`LAUNCH PROJECT` is the `--path` the server started with, i.e. its **default** —
not a limit on what it can open. A client that passes an absolute `projectPath`
reaches any indexed project, so every live server is a potential holder of any
index. Nothing in the CLI filters on this field; it is there to tell rows apart.

Two other renderings:

- Nothing registered: `No stdio MCP servers registered.` plus a note that older
  rem-graph versions do not register at all, so they never appear here — find
  those with your OS process tools.
- Registry unreadable: `registry unavailable at <path>: <error>` plus the same
  process-tool fallback. A missing directory is **not** an outage; it is the
  normal state before the first `serve --mcp` ever runs, and renders as the empty
  case above.

**Every branch exits 0**, the outage included. This is a diagnostic command, and
failing it while someone is debugging would only get in the way.

`--json` output always carries `servers` as an array, so a consumer never has to
branch on shape:

```jsonc
{
  "servers": [
    {
      "pid": 41287,
      "project": "/w/proj",
      "startedAt": 1753900000000,
      "transport": "stdio",
      "version": "0.41.0",
    },
  ],
}
```

`project` is the launch `--path` and is omitted entirely when the server was
started without one. On an outage the array is empty and an extra
`registryUnavailable` key appears:

```jsonc
{ "servers": [], "registryUnavailable": { "path": "…/rem-graph/mcp", "error": "…" } }
```

**Why there is no `rem-graph mcp stop`.** The HTTP registry is keyed by bind
address and does offer `http stop`; this one is keyed by PID, and that difference
is the whole reason. An entry that outlived a crash names a PID the OS may since
have handed to an unrelated process, and rem-graph has no portable way to prove
process instance identity — the daemon lock is an atomic-create placeholder plus a
recorded PID, not an OS advisory lock. Terminating by registered PID could kill an
innocent process, so `list` leaves the decision to a human: it asks you to confirm
the PID really is rem-graph (`ps -p <pid> -o command=` on unix,
`tasklist /FI "PID eq <pid>"` on Windows) and only then offers the stop command
(`kill <pid>` on unix, `taskkill /PID <pid> /F` on Windows). A listed row means
"registered, and that PID is alive" — never "that PID is proven to be rem-graph".
A `stop` subcommand is gated on landing instance-identity verification first, not
on anything else. Closing the client that launched the server is cleaner than
either way.

**`index` pre-warning.** Before rebuilding an index — a destructive step that
deletes `rem-graph.db`, `-wal`, and `-shm` — `rem-graph index` checks the same
registry and warns when **any** stdio server is registered, naming each PID, its
launch project, and the stop command. A process still holding those files makes
the delete fail; that is the Windows-only failure mode, since unix can unlink an
open file. The warning goes to stderr, respects `-q/--quiet`, never changes the
exit code, and is silent when the registry holds nothing. The same guidance is
appended when the delete does fail.

The warning deliberately does **not** narrow to servers whose launch project
contains the one being rebuilt. Since any server can be asked to open any indexed
project, narrowing would hide the holder in exactly the case the check exists for —
a server launched elsewhere that a client has since pointed at this project. It is
observability, not a fix: registries only see servers that register, so an absent
holder is still not proof there is none.

## `rem-graph ui` — browser viewer (preview)

`REM_GRAPH_UI=1 rem-graph ui [path]` serves a local reader of the
project's existing index on `127.0.0.1` and opens it in the browser. It never
indexes or syncs; what it writes is a trail a reader saves, under the index
root's `ui/trails/`, and the flows and terms files a reader edits (`--read-only`
refuses all of it). Without `--port` it
takes 4747 or the next free of the 20 ports after it; an explicit `--port` never
moves. `REM_GRAPH_BROWSER` picks the browser, `--no-open` prints the URL only.

Until the viewer leaves preview, `ui` and its alias `web` — also as `help ui` or
`ui --help` — exit 1 unless `REM_GRAPH_UI=1` is set, and the command is hidden
from `--help`. The boundary, the live channel, the API and the differences from
upstream are documented in [the viewer reference](ui.md).

## `rem-graph status` — files missing their symbols

A content-hash comparison calls a file up to date even when its stored row holds
none of its symbols, so `status` also reads the stored rows (upstream #2336).
`status --json` reports two counts under `index`:

- `filesNeedingReindex`: files stored with no nodes and no recorded reason.
  Every parse stores at least the file node, so such a row was wiped; a
  hash-based `sync` does not revisit it, and `rem-graph index` rebuilds it.
- `filesWithParseErrors`: files whose recorded parse failure left them without
  symbols. They stay that way until the file or the parser changes;
  `rem-graph files --json` shows the errors.

A file over `max_file_size` and a file-level-only language (YAML, Twig,
properties, Godot scenes, resources and project files) are empty on purpose and
are counted in neither. Human output names up to three files of each group in a
warning, and says the index is up to date only when both groups are empty and no
change is pending.

## Embedding models

The install scripts fetch `potion-code-16M-v2` (32 MB), the default. With
`REM_GRAPH_BLINK=1` they also fetch the optional add-on `blink-code-16M`
(64 MB); rem-graph uses it whenever its directory
(`…/rem-graph/models/blink-code-16M`) holds it, and potion again once that
directory is deleted. `REM_GRAPH_MODEL_PATH` overrides both.

Both models are 256 wide and their vectors are not comparable, so an index
records which one embedded it (an index recording none was embedded by potion).
With another model installed, search runs on BM25, `sync` cuts changed files'
chunks without embeddings, and `status` says to run `rem-graph index`, which
rebuilds with the installed model. A release before this add-on does not read
the record: after using Blink, run `rem-graph index` when going back to one.

## `rem-graph status` — semantic coverage

`init`, `index` and `sync` end with a semantic chunk pass unless
`REM_GRAPH_SEMANTIC=0`: chunks and their BM25 terms always, an embedding per
chunk when a model is installed (see `REM_GRAPH_MODEL_PATH`). The first pass
with a model embeds the chunks cut without one. An index holds one model's
embeddings (see [Embedding models](#embedding-models)). `status --json` reports
it under `index.semantic`:

- `enabled`: whether `REM_GRAPH_SEMANTIC` is not `0`.
- `reason`: `disabled by REM_GRAPH_SEMANTIC=0` when it is off; when the
  installed model did not make the index's embeddings, a sentence naming both
  and `rem-graph index`; `null` otherwise.
- `model`: whether a model that can search this index is installed. `status`
  loads it only when the index holds embeddings, to compare the two; without a
  usable one, search runs on BM25 and Semble's ranking alone.
- `chunkedFiles` and `files`: files whose stored chunks match their current
  content, out of all indexed files. A file that failed the pass, or changed
  since, is retried by the next `sync`. A daemon keeps a loaded model for its
  lifetime and looks for a missing or broken one again on each sync.

Human output prints `OK (details: status -v | commands: --help)` when the index is
initialized and up to date (minimizing token usage for coding agents), or only
actionable warnings/pending counts when attention is needed. Compact `status`
takes a lightweight fast path under its shared index lease — skipping full
`nodes`/`edges`/`chunks` table scans, vector segment inspection, and daemon
probes — so prefer `rem-graph status .` for routine health checks. Pass
`-v`/`--verbose` or `--json` for full `Index Statistics`, `Nodes by Kind`,
`Files by Language`, vector/daemon details, and pending file lists (including
the `Semantic:` line after `DB Size`).

## `rem-graph status` — terms and flows

In a project that declares [query terms](mcp.md#query-terms) or
[flows](#rem-graph-flows--declared-business-flows), `status` looks their names up
and adds one line each, for example `Terms:     82 phrases, 2 names missing` and
`Flows:     55, 1 step missing`. `status --json` adds the fields, each only when
the project declares it:

- `terms`: `phrases` counts applied phrases and `missing` counts distinct missing
  names. When phrase keys conflict after normalization, `clashing_phrases` counts the
  conflicting groups; none of their phrases apply. `terms check` fails, while
  `sync` warns and succeeds. An unreadable table adds `"unreadable": true`.
- `flows`: `{"count", "broken_steps", "unreadable"}`, `broken_steps` counting
  `missing` and `ambiguous` steps and `unreadable` the declarations that could
  not be read.

An index that is busy or cannot be opened has neither. `rem_graph_status` gives
the same two lines. `sync` prints them after its summary only when something
is wrong with a declaration, including conflicting terms or an ambiguous step;
the daemon's syncs print nothing.

## `rem-graph status` — WAL diagnostics

`status` reports the SQLite write-ahead log only when a non-empty `-wal` sidecar
exists. Human output adds `WAL Size` immediately after `DB Size`; JSON adds the
top-level integer `walSizeBytes` in raw bytes. An index whose log is empty or
absent omits `walSizeBytes`, preserving the existing JSON key set.

## `rem-graph status` — layers

For an index with child layers, or a child layer, `status --json` adds
`layerEpoch` (the layer's epoch), for a child `pins` (one
`{branch, pin, epoch}` per ancestor, nearest first, `branch` `null` for the
root; `epoch - pin` is how far the ancestor moved since), and for a root with
child layers whose worktree is not clean `rootNotClean` (why, with the
uncommitted paths), and for a child `reanchorDue` (whether
[re-anchoring](#re-anchoring-a-layer) is due). A single-layer index omits them all. Human output prints
one line for each that is not the normal state.

Every initialized index also reports how a daemon or read-only CLI reads the
chunk vectors ([MCP](mcp.md#semantic-seeds)): `vectorSource` is `segment` (the
shared base segment of the root's chunks, with any bounded root delta layered
on top), `heap` (held in the daemon) or `none` (semantic search is off);
`vectorFallbackReason` says why it is `heap`: `no-build-stamp`, `not-built` (no
daemon has built a segment yet), `build-failed` (`vectors/` cannot be written)
or `invalid:<check>`; and `vectorSegment` is `{file, epoch, bytes}` of the base
segment in use, else `null`. `status` reads them from the index and the
segment's header, not from a daemon: a build that failed for another reason, or
waited too long for another process's, shows as `not-built` and is in the
daemon's log.

Every index adds the [region daemon](#region-daemons) of the worktree:
`daemonRegion` is `root` or the buffer branch heading its region
(`buffer/<f>`); while that daemon runs, `daemonLayers` is `{worktrees,
sessions, watchers, clientBranches}` (the worktrees it keeps live, its open
sessions, its watchers, the branches of the worktrees a session uses now, and the branch each one
is still served on) and `syncQueue` is `{waiting, oldestMs}` (the syncs waiting for
their turn and the age of the oldest), both asked of the daemon itself; `null`
when none runs or it does not answer.

The WAL never blocks reads. While an incremental sync runs, its writes are in
the WAL and the index stays `current` and readable. A WAL a killed process left
behind is read through as well, its committed rows included: `status` reports
the index as usual, with the WAL size above, and never checkpoints, deletes, or
otherwise changes the sidecar.

A `Current` index beside the uninit tombstone, which an `init` that published
`Current` but could not remove the tombstone leaves, is reported as a read-only
degraded diagnostic: `initialized: false`, `extractionStatus: "current"`, the
typed refusal in `extractionStatusDetail`, and the path and DB/WAL size fields,
without file/node/edge counts or `journalMode`; `recoveryCommand` is set to
`rem-graph init <project>`, and human output shows
`current (blocked by the uninit tombstone)` and that recovery. Reads refuse such
an index until `init` rebuilds it.

When the WAL is larger than both the database and the configured WAL limit,
`status` warns that live RemGraph processes must be stopped before running:

```bash
rem-graph sync /path/to/project
```

`sync` and `index` attempt the recovery synchronously before their ordinary writer
acquisition, but only after the previous daemon owner is proven dead and a bounded
exclusive lease succeeds. A live or contended owner is never folded underneath.

---

## Daemon, watch & environment variables

### How stdio chooses the default project

Before choosing Direct/daemon mode, `serve --mcp` resolves one default root:

1. walk upward from `--path` (or cwd) to the nearest usable index;
2. when that misses, scan downward only if the launch directory contains a
   workspace manifest or `.git`;
3. adopt the child only when exactly one indexed project is found.

The downward scan is deterministic and bounded: depth 4, at most 64 candidates
and 10,000 directory entries (plus a 500 ms backstop for slow filesystems),
sorted directory traversal, no descent below an indexed child, and no
`node_modules`, VCS metadata, build output, vendor, virtualenv, cache, or temp
directories. It never runs from `$HOME` or a filesystem root. A scan that stops
at its entry budget or backstop adopts nothing and says so, because it cannot
know the child it found is the only one. An adopted child
enters the ordinary daemon/watcher/catch-up path, so the daemon socket and watch
scope are keyed to the child rather than the unindexed workspace container.

Zero or multiple candidates remain unresolved. stderr reports the no-default
state and lists sorted candidates when present; tool calls without
`projectPath` return success-shaped guidance rather than guessing. An explicit
`projectPath` always bypasses the ambiguity. While no default exists, the
upward probe runs on each relevant request and the bounded child scan runs at
most once every five seconds, allowing an index created after startup to be
adopted.

The first call for an explicit path to an **existing** index lazily starts or
attaches that project's shared daemon, retains one connection for the MCP
session, and waits for catch-up before returning the tool result. Subsequent
edits use the daemon's watcher. Multiple MCP sessions share the same per-project
daemon, and one session closing does not stop synchronization retained by
another. The session cap is 32 explicit projects; no index is created and no
candidate becomes an implicit default. `REM_GRAPH_NO_DAEMON=1` opts out of this
lazy lifecycle, while `--no-watch` keeps first-access catch-up but disables later
watch events.

### How `serve --mcp` chooses a run mode

The launcher selects a mode in this exact order:

1. `REM_GRAPH_NO_DAEMON=1` is set → **Direct** (foreground, no daemon ever spawned)
2. No `.rem-graph/` directory in the project → **Direct read-only/no-services**
   for that launch root (an explicit `--path` pins queries but never creates
   index state; a later per-call path to a different existing index may still
   acquire its own lazy shared-daemon services)
3. Otherwise → **SpawnOrProxy**: spawn a new shared detached daemon, or use the one already running

> `REM_GRAPH_DAEMON_INTERNAL=1` is **internal-only** — it is set automatically on
> the daemon child process by the spawner. Do not set it yourself.

### Detached daemon lifecycle

When the daemon starts, it detaches into a new session (Unix:
`setsid()`; Windows: `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP`).
Its stdout and stderr are appended to `.rem-graph/daemons/root.log`. The Unix
socket is at `.rem-graph/daemons/root.sock`; the pid/lock file lives alongside
it. (A [buffer region's](#region-daemons) daemon uses `<k>.*` in the same
directory.)

The daemon also takes an OS kernel exclusive lock on `.rem-graph/writer.pid`
of each worktree it syncs, once that slot is free; starting the daemon never
waits for it, since the daemon is its region's, not that worktree's. That
stable file is never unlink/recreated as
part of ordinary ownership: the lock follows the open handle and is released by
the OS on exit; the JSON payload is only diagnostic. The permanent `index.lock`
still guards each individual read/write operation. Keeping these capabilities
separate means many client sessions can share one watcher while two long-lived
direct writers cannot alternate syncs.

Every foreground stdio session of a project with a daemon, the one that spawns
it and every later one, answers MCP directly and starts no watcher/catch-up of
its own. Its handshake never waits for a starting daemon; while the daemon
answers, the session sends each tool call to the daemon of the project it
addresses, and it answers by itself whenever that daemon cannot (see
[`mcp.md`](mcp.md)). No request is lost when the daemon dies. The session exits
once the process that started it does (Unix). If the daemon cannot be spawned,
the foreground process falls back to direct writer mode and takes `writer.pid` itself.

Such a session still depends on the daemon for live sync, so once the
daemon's socket is up it retains a passive client connection to it for as long
as the session runs. The daemon therefore never idle-exits under an open
session. If the connection stops being live — the daemon crashed, was replaced,
or the index was removed or re-created — the session waits
`REM_GRAPH_DAEMON_RETRY_MS`, starts a daemon if none owns the project, and
attaches again, doubling the wait after each miss up to
`REM_GRAPH_DAEMON_RETRY_MAX_MS`. It never starts a daemon for a project whose
index is gone, and `REM_GRAPH_DAEMON_RETRY_MS=0` turns the retries off.

A daemon serves only a current index. Before it publishes its socket it upgrades
a complete index an older extraction version built, as
[Extraction-version upgrades](#extraction-version-upgrades) describes. It
refuses to start when that upgrade fails or the index is otherwise not current,
logging the reason to `.rem-graph/daemons/root.log`.

A daemon keeps running the code it started with, so after an upgrade the
project's daemon can be an older build than the session that finds it. A
session that meets a daemon of another version reads the version from the
daemon's hello and replaces it only when it is an older plain `X.Y.Z` release:
it asks the daemon to drain over its control channel, which is bound to this
project's identity, so no process is ever signalled by pid, then starts a daemon
from its own install and attaches to it. Sessions of the old daemon stay open
and answer their calls in process until they are restarted. A daemon of a newer release, a
prerelease or an unknown version is never stopped, so two installs cannot take
turns replacing each other's daemon. Neither is one that does not answer the
drain request. In those cases the session serves reads without auto-sync and
says so on stderr (`Serving reads in-process without auto-sync: …`); the daemon
keeps the writer slot. Independently, every daemon checks its own executable
every `REM_GRAPH_DAEMON_INSTALL_CHECK_MS` and drains and exits once the file is
replaced or removed, so the next session starts one from the current install.
A session whose own install changed stops starting daemons, keeps
serving reads, and asks on stderr to be restarted.

On filesystems that reject binding an `AF_UNIX` socket inside the project
directory (ExFAT/FAT, some network mounts, WSL DrvFs), the daemon falls back
through a deterministic candidate chain — first the project-dir
`.rem-graph/daemons/root.sock`, then a hashed socket under the system temp dir — and
records the socket it actually bound in the lock file. The pid/lock file always
stays at `.rem-graph/daemons/root.pid`, and clients read the recorded socket from the
lock, so they attach to whichever candidate the daemon chose.

#### Region daemons

An index with child layers runs one daemon per region, not per worktree: the
root region is the main branch and every layer under no `buffer/<f>` branch
(a hotfix branched from the main branch is in it), and each `buffer/<f>` is
the head of a region holding the buffer and the layers under it
(`ticket/<f>/*`). Every daemon lives in the store's `daemons/`
([data model](data-model.md#layered-storage)): `root.{pid,sock,log}` for the
root region, `<k>.*` for a buffer region, so it keeps running when the
buffer's worktree is removed. A worktree's session reaches its region's
daemon; after `git switch` to a branch of another region its next call is
refused with `wrongRegion` and asked again of the right daemon, and within a
second the daemon it left gives up the worktree's `writer.pid` and watcher, so
the new region's daemon syncs it. The daemon watches the worktrees that have a
session and gives each one up after the idle timeout without one. A daemon
session opens with a client hello naming its worktree; one that names none is
refused (`notServed`). A daemon of another region whose branch shares the
16-character key refuses to start, naming both branches. A session in any
worktree replaces its region's daemon of an older release the same way.

`rem-graph uninit` in a child worktree stops its region's daemon (the next
call of any of the region's worktrees starts it again), and `uninit` of the
root stops every region's. A release before region daemons kept its daemon
elsewhere and is not upgraded in place: uninstall it, then install and
`rem-graph init` again. Going back to such a release is the same in reverse:
remove every child layer (`rem-graph layers rm`), then `rem-graph uninit
--force` of the root, which stops every region's daemon and removes the
shared index, before installing it; then `rem-graph init` again.

#### Daemon settings (`[daemon]`)

One daemon serves each index (each region of a layered one): its pid record
refuses a second, and the kernel lock on `writer.pid` lets only one process
sync a worktree.
The project's `config.toml` (in its index directory) sets how it behaves. The
values shown are the defaults:

```toml
[daemon]
# Sessions send each tool call to the daemon of the project it addresses.
# false: every session reads the index itself.
share_queries = true
# The daemon exits to release memory once its footprint is over this, in MiB.
# 0 never.
memory_limit_mb = 1536
# Entries of .rem-graph/daemons/root.log (<k>.log for buffer regions) older than this many days are removed. 0 keeps all.
log_retention_days = 7
```

The daemon checks its footprint every `REM_GRAPH_DAEMON_MEMORY_CHECK_MS`
(physical footprint on macOS, anonymous resident memory on Linux; not checked on
other platforms). Memory a large sync used stays with the process after it, so
the daemon releases it by exiting: attached sessions answer their calls
themselves until they have started the next daemon (`REM_GRAPH_DAEMON_RETRY_MS`),
which builds up its caches again from the index. Startup catch-up and a running
sync are not counted, and a daemon runs at least
`REM_GRAPH_DAEMON_MEMORY_MIN_UPTIME_MS` first, so a limit below what the project
needs restarts it at most that often. `rem-graph init` and `rem-graph index` are
separate processes and are not limited. Each restart is logged with the
footprint and the limit.

`.rem-graph/daemons/root.log` (`<k>.log` for a buffer region) is pruned when the
daemon starts and once a day. The settings are read each time they are used, so
an edit needs no restart. A `[daemon]` value of the wrong type leaves the
defaults in force and is reported in `.rem-graph/daemons/root.log` (`<k>.log`);
an unknown key is ignored with a warning.

If the daemon crashes and leaves a stale lock:

```bash
rem-graph unlock [path]   # removes the stale lock file; live daemon pids are left intact
```

To suppress the daemon entirely in CI or scripted contexts:

```bash
REM_GRAPH_NO_DAEMON=1 rem-graph serve --mcp --path /path/to/project
```

Only one such direct process may run background services for the same indexed
project. A second exits immediately and names the current holder. Prefer default
daemon mode when several agents or editor windows need the same live index.

### Live file watch

The daemon watches the project for file changes and re-indexes automatically.
Changes are debounced before the re-index triggers. On WSL2, watching files under
`/mnt/` is automatically disabled because recursive `fs.watch` is too slow on
those paths; the reason is surfaced in the log. On such a Windows drive WSL also
keeps its own index: SQLite's locking does not hold across the Windows/WSL
bridge, so with `REM_GRAPH_DIR` unset an existing `.rem-graph-wsl/` is used, then
an existing `.rem-graph/rem-graph.db` is kept, and otherwise a fresh index goes
in `.rem-graph-wsl/` (`init` says so). A disk I/O error on a shared
`.rem-graph/` index explains how to give WSL its own.

The watcher registers per-directory watches only on non-ignored directories,
pruning `node_modules`, `.venv`, `__pycache__`, `target`, `dist`, `.godot`,
`.cache`, `.git`, `.rem-graph`, and everything else in the default ignore set at
any nesting depth, so a `node_modules` buried several levels deep is never walked.
A `build` directory that is a Java, Kotlin or Scala package under a source root
(`src/<sourceSet>/{java,kotlin,scala}/…/build`) is source rather than build
output, so it stays indexed and watched. Every `.gitignore`, the root's and each
directory's own, prunes the index and the watcher alike, with git's own rules: a
slash-less rule applies at any depth below its file's directory, a leading or
inner `/` anchors it to that directory, `*` and `**` glob, and `!` re-includes a
path unless a directory above it is ignored. The file nearest a path with a rule
for it decides, so a directory's own `.gitignore` overrides one above it. A
`.gitignore` below an ignored directory is not read, as git reads none there. A
rule hides a matching file whether or not git tracks it. The
repository's own `.git/info/exclude` prunes them the same way. git ranks a
`.gitignore` above it, so a `.gitignore` rule wins a conflict with an exclude
rule. It is read only from a real `.git` directory at the project root, never
through a link: a linked worktree or submodule, whose `.git` is a file naming a
git directory elsewhere, and a project below its repository's root read no
exclude file, and the user-wide `core.excludesFile` is never read.

Indexing follows symlinked files and directories, including targets outside
the project, and indexes their files under the link's own path. A directory is
indexed once, under the path that reaches it through the fewest symlinks; a tie
goes to the alphabetically first path. So a real directory always wins over a
link to it, and of two links to one target the first path wins. A link is not
followed to the project root or a directory above it, into the project's `.git`
or index root, or to a target that is missing or unreadable. Ignore rules judge
a link at its own path, so a link named `node_modules` is skipped like the
directory. Each full index records the links it followed. A later `sync` re-reads
every file behind a link that is new or now points elsewhere, even when the size
and modification time look unchanged. An index built before that record
existed is re-read once below every link. The watcher watches the directories
indexing reached through a link. Creating, removing or retargeting a link
schedules one full reconcile. An edit to a file that a file symlink points at
also re-indexes the symlink. One exception is not watched: a file symlink whose
target lies outside every indexed directory. Edits to that target are picked
up by the next full `sync`.

This keeps the total watch count well inside the OS inotify limit on large trees
and makes daemon startup fast. A newly-created non-ignored directory is picked up
automatically on its create event — no restart required. One kind of ignored
directory is still watched, itself and not below it: a `config/` or `layout/`
directory, which may hold a Shopify theme marker (`config/settings_schema.json`,
`layout/theme.liquid`). A marker counts though ignored, since it only tells a
theme's JSON templates apart, and the watcher hands its events to the sync; a
marker folder removed or moved away takes its marker with it.

A settled burst normally syncs exactly the paths its events named. Three cases
make it run one full project reconcile instead, the same pass `rem-graph sync`
runs:

- the burst named more than 500 paths, as a branch switch or a mass rename does;
- the backend said events may have been dropped: inotify's queue overflowed,
  FSEvents asked for a rescan, or an event arrived without naming any path;
- on Windows, whose backend can lose events without saying so, an idle watcher
  compares the index with the disk every `REM_GRAPH_WATCH_SENTINEL_MS` (60 s by
  default; `0` turns this off) and found changes no event reported. It also
  registers its root watch again.

In each case the watcher reports RECOVERING, naming the cause, until that full
reconcile commits; a reconcile that fails is retried like any other failed sync.

These project-control files are recognized before ordinary include/exclude
filtering: the selected index root's `config.toml` and `rem-graph.json`, the
project-root `.gitignore`, the `.gitignore` of any watched directory, and
`.git/info/exclude`. Editing one reloads the
effective Config, extension overrides, and watch policy, atomically replaces the
live scope, reconciles per-directory OS watches, and schedules one full project
reconcile. Per-directory backends watch `.git/info` for its exclude file when
that directory exists as the watcher starts. That full
reconcile dominates queued path events, while every later incremental sync
re-checks the current scope, so an old event cannot re-add a newly excluded
file. Invalid TOML keeps the last valid runtime scope and reports the error;
malformed JSON retains the existing tolerant empty-override behavior.

The watcher is also auto-disabled when the resolved project root is the
filesystem root (`/`) or the current user's home directory (`$HOME`). This
commonly happens when an IDE or agent (e.g. Kiro) launches `rem-graph serve
--mcp` with no `--path` and its working directory resolves to `$HOME`. In that
case the watcher is disabled and the reason is logged. Clients that advertise
MCP roots support are asked for `roots/list`; once the server adopts their first
indexed workspace root, it starts or attaches to that root's shared daemon and
serves the current stdio session as a session of that project. The remedy for clients that do not
support roots: open a specific project folder, let the client send its workspace
root via the MCP `initialize` handshake, or pass `--path <project>` explicitly.
`REM_GRAPH_FORCE_WATCH=1` does **not** override this guard (it only overrides the
WSL2 `/mnt/` disable).

Three escape hatches:

- `REM_GRAPH_FORCE_WATCH=1` — override the WSL2 `/mnt/` auto-disable only. Does
  **not** override the home/root guard or an explicit `REM_GRAPH_NO_WATCH=1`.
- `REM_GRAPH_NO_WATCH=1` (or `serve --no-watch`) — disable watching entirely.
  `--no-watch` and `REM_GRAPH_NO_WATCH=1` are fully equivalent.
- `--path <project>` — pin to a specific project root, avoiding the home/root
  guard entirely.

### Environment variable reference

| Variable                                | Default                                                                | Clamp range                   | Meaning                                                                                                                                                                                                                                                                                                                                                   |
| --------------------------------------- | ---------------------------------------------------------------------- | ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `REM_GRAPH_NO_DAEMON`                   | —                                                                      | —                             | Force foreground Direct mode; one indexed-project writer only, enforced by `writer.pid`                                                                                                                                                                                                                                                                   |
| `REM_GRAPH_DAEMON_IDLE_TIMEOUT_MS`      | `300000`                                                               | 1000–3600000                  | Exit after this long with no connected clients                                                                                                                                                                                                                                                                                                            |
| `REM_GRAPH_DAEMON_MAX_IDLE_MS`          | `1800000`                                                              | 1000–3600000                  | Hard cap on total daemon lifetime when idle                                                                                                                                                                                                                                                                                                               |
| `REM_GRAPH_DAEMON_CLIENT_SWEEP_MS`      | `30000`                                                                | 50–600000                     | How often the daemon sweeps for dead clients                                                                                                                                                                                                                                                                                                              |
| `REM_GRAPH_DAEMON_RETRY_MS`             | `5000`                                                                 | ≥0; `0` disables              | How long a daemon-backed stdio session waits before starting or re-attaching the shared daemon after its connection was lost; doubles after each miss. Empty, malformed, or negative values use the default                                                                                                                                               |
| `REM_GRAPH_DAEMON_RETRY_MAX_MS`         | `300000`                                                               | ≥ `REM_GRAPH_DAEMON_RETRY_MS` | Cap for that doubling wait                                                                                                                                                                                                                                                                                                                                |
| `REM_GRAPH_DAEMON_MEMORY_CHECK_MS`      | `10000`                                                                | ≥0                            | How often the daemon compares its footprint with `[daemon] memory_limit_mb`                                                                                                                                                                                                                                                                               |
| `REM_GRAPH_DAEMON_MEMORY_MIN_UPTIME_MS` | `600000`                                                               | ≥0                            | How long a daemon runs before it may exit to release memory                                                                                                                                                                                                                                                                                               |
| `REM_GRAPH_DAEMON_INSTALL_CHECK_MS`     | `30000`                                                                | ≥0; `0` disables              | How often a daemon checks whether its own executable was replaced or removed, and then drains and exits. Empty or malformed values use the default                                                                                                                                                                                                        |
| `REM_GRAPH_WATCH_DEBOUNCE_MS`           | `2000`                                                                 | 100–60000                     | File-change debounce window before a re-index triggers                                                                                                                                                                                                                                                                                                    |
| `REM_GRAPH_WATCH_SENTINEL_MS`           | `60000`                                                                | 0 or 1000–3600000             | Windows only: how often an idle watcher checks the index for changes no event reported; `0` disables. Empty or malformed values use the default                                                                                                                                                                                                           |
| `REM_GRAPH_NO_WATCH`                    | —                                                                      | —                             | Disable the live file watcher (equivalent to `serve --no-watch`)                                                                                                                                                                                                                                                                                          |
| `REM_GRAPH_FORCE_WATCH`                 | —                                                                      | —                             | Override WSL2 `/mnt/` auto-disable; does not override `NO_WATCH`                                                                                                                                                                                                                                                                                          |
| `REM_GRAPH_NO_WAL_DEFER`                | —                                                                      | `1` enables opt-out           | Keep SQLite's default WAL autocheckpoint interval during bulk indexing                                                                                                                                                                                                                                                                                    |
| `REM_GRAPH_WAL_VALVE_MB`                | `256`                                                                  | >0; invalid→default           | Shared MB threshold for the active WAL valve, resetting `journal_size_limit`, and `status` WAL warning                                                                                                                                                                                                                                                    |
| `REM_GRAPH_MCP_TOOLS`                   | `explore,node,search,callers,semantic` (+ `flow` when declared)        | —                             | Comma-separated allowlist of MCP tool names (short or `rem_graph_*`) surfaced by `tools/list` (overrides conditional `flow` visibility); all 12 tools remain callable via `tools/call`                                                                                                                                                                    |
| `REM_GRAPH_EXPLORE_MODE`                | `skeleton` (via `[explore] default_mode`)                              | `skeleton` / `full`           | Override `[explore] default_mode` when a caller omits `mode`/`--skeleton`/`--full`; resolved client-side before sending to a shared daemon so sibling sessions stay isolated                                                                                                                                                                              |
| `REM_GRAPH_NODE_MAX_CHARS`              | `9600` (via `[node] max_output_chars`)                                 | `0` or `2000`–`50000`         | Override the `rem_graph_node` inline output ceiling (UTF-8 bytes; `0` disables the inline cap and restores `50000` bytes without smart-folding); propagated per call as `maxChars` to shared daemons so sibling MCP clients stay isolated                                                                                                                 |
| `REM_GRAPH_MCP_TOOL_TIMEOUT_SECS`       | `60`                                                                   | ≥0; `0` disables              | How long an MCP client waits for one tool call, in seconds; past it the call returns an `isError` result while its work finishes in the background. Empty or malformed values use the default                                                                                                                                                             |
| `REM_GRAPH_MCP_REGISTRY_DIR`            | —                                                                      | —                             | Override the stdio MCP registry directory read by `mcp list`                                                                                                                                                                                                                                                                                              |
| `REM_GRAPH_HTTP_ALLOWED_HOSTS`          | — (open / allow all)                                                   | —                             | Comma-separated `Host` allowlist for `serve --http` DNS-rebinding protection (always includes loopback defaults and the bind authority); unset, blank, or `*` allows all hosts                                                                                                                                                                            |
| `REM_GRAPH_HTTP_ALLOW_ANY_HOST`         | —                                                                      | legacy                        | Legacy lower-precedence host-guard flag for `serve --http` (`REM_GRAPH_HTTP_ALLOWED_HOSTS` takes precedence; unset keeps the guard open)                                                                                                                                                                                                                  |
| `REM_GRAPH_HTTP_REGISTRY_DIR`           | —                                                                      | —                             | Override the detached HTTP MCP server registry directory read by `http list`/`status`/`stop`                                                                                                                                                                                                                                                              |
| `REM_GRAPH_DEBUG`                       | —                                                                      | `1` / `true` enables          | Legacy tracing verbosity knob: when `RUST_LOG` is unset, bumps the base log level to `debug`                                                                                                                                                                                                                                                              |
| `REM_GRAPH_NO_PROMPT_HOOK`              | —                                                                      | `1` disables                  | Disable `rem-graph prompt-hook` without editing Claude Code's settings (exits 0 with no output)                                                                                                                                                                                                                                                           |
| `REM_GRAPH_PROMPT_HOOK`                 | —                                                                      | `0` disables                  | Alternative kill-switch for `rem-graph prompt-hook` (`0` disables it cleanly)                                                                                                                                                                                                                                                                             |
| `REM_GRAPH_UI`                          | —                                                                      | `1` enables                   | Enable the browser viewer commands `ui` / `web` (preview); otherwise they are refused and hidden from `--help`                                                                                                                                                                                                                                            |
| `REM_GRAPH_BROWSER`                     | —                                                                      | —                             | The program `rem-graph ui` opens its URL with; `none`, `0`, `false`, `off` or empty open nothing                                                                                                                                                                                                                                                          |
| `REM_GRAPH_SEMANTIC`                    | —                                                                      | `0` disables                  | `0` turns semantic search off: `init`, `index` and `sync` skip the chunk pass, `explore` keeps the graph-only path, and nothing loads the model                                                                                                                                                                                                           |
| `REM_GRAPH_MODEL_PATH`                  | `${XDG_DATA_HOME:-~/.local/share}/rem-graph/models/potion-code-16M-v2` | —                             | Where the semantic model is read from (the install scripts put it there; on Windows the default is `%LOCALAPPDATA%\rem-graph\models\potion-code-16M-v2`). Unset, an installed [Blink add-on](#embedding-models) comes first; if neither directory holds a model, the Hugging Face cache copy of potion's pinned revision is used. Without one, BM25 alone |
| `REM_GRAPH_DIR`                         | `.rem-graph`                                                           | —                             | Select one non-empty project-local directory name; absolute paths, separators, `.`, `..`, and aliases are rejected. Unset on a WSL Windows drive (`/mnt/<drive>/`), the default is `.rem-graph-wsl` unless `.rem-graph/rem-graph.db` already exists, so WSL never shares Windows RemGraph's index                                                         |

Timeout/debounce values outside their clamp range are silently clamped to the
nearest bound. `REM_GRAPH_WAL_VALVE_MB` instead falls back to `256` when it is
empty, non-numeric, zero, or too large to convert safely to bytes.

### Color and progress output

rem-graph's own output has no color: every command prints plain text whether
stdout is a terminal or a pipe, so `NO_COLOR`, `FORCE_COLOR` and `CI` change
nothing in it. `init`, `index` and `sync` draw a progress bar only on a terminal
stderr; piped, they print plain lines (`Scanning files…` on stderr, the summary
on stdout) with no carriage-return rewrites. The help and error text clap prints
is colored on a color terminal (not `TERM=dumb`) or under `CLICOLOR_FORCE`, and
`NO_COLOR` turns that off too. Upstream's `--color` and `--no-color` are not
flags here: passing either is an argument error.

### Custom extension mapping (`.rem-graph/rem-graph.json`)

Place a `rem-graph.json` inside the `.rem-graph/` directory of any project to
teach RemGraph how to treat files with non-standard extensions:

```jsonc
{
  "extensions": {
    ".x": "lua",
    ".blade": "php",
  },
}
```

Rules:

- Keys are normalized before matching: the leading `.` is stripped and the result
  is lowercased (so `.X` and `.x` are the same key).
- Language names must match the internal `Language` enum (serde names). Unknown
  language names are **silently skipped**.
- Exactly one file is read: the resolved project's own `rem-graph.json` under
  the selected index root. There is no directory-tree walk and no cross-project
  inheritance, so one project can never adopt another's overrides.
- A malformed JSON file is ignored and the error is logged; it does not abort
  indexing.
- A running watcher reloads this file on change and performs one full reconcile,
  so adding or removing an extension override takes effect without restarting
  the MCP server.

### Ranking-only path de-prioritization

Keep peripheral source indexed and directly retrievable while ranking it below
first-party code:

```toml
[app]
name = "my-project"

[indexing]
deprioritize = ["vendor/**", "generated/**"]
```

The compatibility JSON form shares `.rem-graph/rem-graph.json` with extension
overrides:

```jsonc
{
  "extensions": {
    ".x": "lua",
  },
  "deprioritize": ["vendor/**"],
}
```

Rules are project-root-relative, evaluated in order, and use last-match-wins;
prefix a rule with `!` to clear an earlier match. JSON rules are evaluated
first, then TOML rules, so TOML has final authority. Blank, invalid, or
non-string JSON rules are ignored.

This policy affects only `search`/`explore` ranking: path relevance loses 15
points and the exact-name bonus is multiplied by `0.75`. A file that is both
test-like and explicitly de-prioritized is docked once; a test-oriented query
may waive only the inferred test penalty, never an explicit rule. Files, nodes,
edges, exact path pins, and direct node/file reads are unchanged. MCP engines
reload the addressed project's config for every request, so a long-running
server observes edits on the next search/explore call.

### Extraction-version upgrades

After upgrading the binary, let diagnostics choose the least destructive path:

```bash
rem-graph status /path/to/project
rem-graph init /path/to/project          # no usable index
rem-graph sync /path/to/project          # ordinary changes or a supported upgrade
rem-graph index --force /path/to/project # only when the CLI explicitly requires recovery
```

An index built by an older extraction version is a supported `sync` upgrade:
`status` reports it as outdated, and `sync` rebuilds it from source into the
current namespace, applying any pending schema migration on the way. The result
equals a fresh `init`. What an older version's `uninit --force` left is not an
index to upgrade: `status` reports it as uninitialized, as it does after this
version's own `uninit --force`, and `sync`, `index --force` and the daemon leave
it alone. Only `rem-graph init` brings the index back, and `uninit --force` can
finish one that was interrupted. An MCP session upgrades a complete older index
as well:
in the default daemon mode the project's daemon rebuilds it the same way before it
starts serving, and with `REM_GRAPH_NO_DAEMON=1` the session's own catch-up does.
Until the rebuild finishes, a tool call may wait for it, up to 30 seconds, or
fail; a later call succeeds once it is done. If the rebuild fails, the daemon
does not start. A failure before the rebuild begins replacing the index leaves
the older index as it was; a later one can leave it `building`, as an
interrupted `sync` does. The daemon also refuses to start on an older index that
is not complete (an interrupted build or a missing database), and leaves it
alone. Either way, run `rem-graph status` for the state
the index is in and the recovery it needs. Do not run `index --force` solely because the extraction version
changed. `uninit --force` removes an older index as it is, without upgrading it
first. An older binary refuses an index a newer extraction version wrote and
leaves it untouched.

If a supported grammar reports tree errors and extraction collapses to only the
synthetic file node, `init`/`index`/`sync` still succeed but print and persist
`parse produced no symbols (tree has errors)`. Files with useful surviving
symbols stay quiet even when the grammar tree contains recoverable error nodes.

A file over `indexing.max_file_size` (1 MiB by default) is recorded without
being read: no symbols, a `File exceeds max size` error, and a size stamp in
place of its content hash, so a same-size rewrite is not a change while crossing
the limit in either direction is. A `.ts` file whose head is an MPEG transport
stream is video rather than TypeScript: it is neither indexed nor counted, and a
tracked file that turns into one leaves the index. Bytes that are not valid
UTF-8 are decoded with U+FFFD replacements, so a Latin-1 or binary source file
is indexed like any other instead of failing the run.

### After `uninit --force`

`uninit --force` deletes the database and leaves `.rem-graph/` holding its
state slots, its lock and an `uninitialized` tombstone, so nothing rebuilds the
index on its own: `status` reports `uninitialized`, and `sync`, `index --force`,
an MCP session and the daemon refuse it. `rem-graph init` rebuilds it and then
removes the tombstone. Until that `init` finishes, every other rebuild refuses
the index, even one an interrupted `init` left `building`, because only `init`
removes the tombstone; `status` and the read errors name `rem-graph init` as the
recovery then.

### Index diagnostics

`init`, `index`, and `sync` share `--debug` and `--debug-log <FILE>`.
`--debug-log` implies `--debug`; otherwise the log is written under
`.rem-graph/diagnostics/`. These JSONL diagnostics are opt-in and do not change
parse, resolution, or persistence decisions. See
[`troubleshooting.md`](troubleshooting.md) for the event schema, privacy
boundary, slow-file watchdog behavior, and the files to attach to a report.

### `--prompt-hook` detail

`rem-graph prompt-hook` is a hidden subcommand (not shown in `--help`). It accepts
a query as an argument or reads one from stdin, runs `rem_graph_explore` against
the nearest index (through the shared daemon, as `rem-graph explore` does), and
prints structured context using `REM_GRAPH_EXPLORE_MODE` → `[explore] default_mode` → `skeleton`. HIGH-tier
Explore text is
capped at 9,000 UTF-8 bytes so the complete wrapper stays below Claude Code's
10,000-byte inline hook-output limit; truncation never splits a multi-byte
character. A prompt that is entirely a host envelope, past leading and trailing
whitespace, is skipped before index work: a `<task-notification>` task completion
or an `<agent-message …>` subagent hand-back. A real prompt that mentions either
tag, or adds a question after the envelope, is not suppressed. If no query is
provided, the hook exits cleanly and silently. If the prompt names code (a
code-shaped token such as `loadUser()`) but the project has no index, the hook
prints a short context block telling the agent to suggest
`rem-graph init <project>` to the user, never to run it without their consent. A
generic question with only a structural keyword ("how does this work") stays
silent, as do a home directory and a filesystem root, and the hook never creates
an index itself.

`rem-graph install --prompt-hook` writes a JSON hook entry under
`hooks.UserPromptSubmit` in `.claude/settings.json` that calls
`rem-graph prompt-hook` before each prompt (the MCP server itself is written
under `mcpServers.rem-graph`). This is **off by default** — `--yes` never
implies it; you must pass `--prompt-hook` explicitly. HTML comment markers
(`<!-- REM_GRAPH_START -->`/`<!-- REM_GRAPH_END -->`) are used only for the
Markdown instruction blocks in `CLAUDE.md` and `AGENTS.md`. No other agent
configs are touched.

---

## Supported languages

The complete source-derived taxonomy, extension map, extraction tiers, and
static-analysis boundaries are maintained in [`languages.md`](languages.md).
Grammar/custom ownership and ABI smoke coverage are in
[`grammar-manifest.md`](grammar-manifest.md). Do not duplicate that inventory in
the CLI reference: `Language::ALL`, `spec_for_language`, embedded detection, and
`builtin_language_for_ext` are the runtime authorities.

## Scope and non-goals

**Does:** deterministic code-structure extraction, cross-file resolution, graph
traversal, FTS5 search, optional local offline embeddings (`potion-code-16M-v2`
via `rem-graph-embed`) with BM25+hybrid semantic search (`rem-graph semantic`,
`rem-graph explore`), whole-graph export / centrality, MCP/CLI surfaces, and
golden byte-stable output.

**Does not:**

- No external LLM, cloud AI service, or remote API calls inside the binary:
  optional local offline embeddings (`potion-code-16M-v2` via `rem-graph-embed`)
  and BM25+hybrid semantic search (`rem-graph semantic`, `rem-graph explore`)
  run strictly locally in-process (guardrail-enforced; LLM reasoning stays in
  the calling agent/orchestration layer).
- Concrete `FrameworkResolver`s exist for NestJS, React, Vue, Godot, and Tauri;
  other framework resolution remains explicitly deferred.
- No languages beyond the fixed `LANGUAGES` set.
