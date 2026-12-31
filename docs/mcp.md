# MCP Server Reference

`rem-graph serve --mcp` runs a newline-delimited JSON-RPC MCP server over
stdin/stdout. It does **not** use LSP `Content-Length` framing.

Protocol handshake: `initialize` returns `serverInfo.name: "rem-graph"`.
`serverInfo.version` reports the running binary's crate version (from
`CARGO_PKG_VERSION`), so it tracks releases automatically rather than being
hardcoded.

`protocolVersion` is negotiated, not fixed. The server is built on `rmcp` 3.12.

- **`initialize`.** It echoes back the revision the client asks for, as long as it
  is one it knows that has an `initialize` handshake: **2024-11-05**,
  **2025-03-26**, **2025-06-18** or **2025-11-25**.
- **2026-07-28.** This revision has no `initialize`. A 2026-07-28 client sends
  every request statelessly: the protocol version and client capabilities go in
  the request's `_meta` (`io.modelcontextprotocol/protocolVersion`,
  `io.modelcontextprotocol/clientCapabilities`), alongside the SEP-2243 headers.
- **Fallback.** An `initialize` that asks for 2026-07-28 falls back to
  `2024-11-05`, like any unrecognized request.

What the revision changes:

| client sends                   | served at  | `resultType` in results | streamable-HTTP session          |
| ------------------------------ | ---------- | ----------------------- | -------------------------------- |
| `initialize` for 2024-11-05    | 2024-11-05 | absent                  | no `Mcp-Session-Id` (our config) |
| `initialize` for 2025-03-26    | 2025-03-26 | absent                  | no `Mcp-Session-Id` (our config) |
| `initialize` for 2025-06-18    | 2025-06-18 | absent                  | no `Mcp-Session-Id` (our config) |
| `initialize` for 2025-11-25    | 2025-11-25 | absent                  | no `Mcp-Session-Id` (our config) |
| `initialize` for 2026-07-28    | 2024-11-05 | absent                  | no `Mcp-Session-Id` (our config) |
| a stateless 2026-07-28 request | 2026-07-28 | `"complete"`            | no `Mcp-Session-Id` (per spec)   |

Results carry the SEP-2322 discriminator `resultType: "complete"` only for a
2026-07-28 peer; older peers get the key stripped, and per spec a missing
`resultType` means `"complete"`. At 2026-07-28 the streamable-HTTP transport is
stateless (SEP-2567): no `Mcp-Session-Id`, no standalone GET/DELETE stream, no
`Last-Event-ID` resumption. At the four pre-2026 revisions the spec would allow a
session id, but this server is configured with legacy session mode off, so it
sends none there either: don't write session-resumption handling against it. Only
the cause differs — legacy statelessness is our configuration and could be
reversed, while 2026-07-28 statelessness is mandated and cannot. That transport also
validates the SEP-2243 standard headers — a request whose `MCP-Protocol-Version`
is missing, or whose `Mcp-Method`
or `Mcp-Name` disagrees with the body, is rejected with HTTP 400 and JSON-RPC
error code `-32020`.

The server advertises only the **tools** capability, and every tool call returns
a complete result; it never constructs the task or input-required response forms,
so Tasks (SEP-2663) and MRTR / elicitation-in-tool are not implemented.
Subscriptions are also unimplemented: the handler accepts no subscription filter,
and the legacy subscribe methods return method-not-found. Beyond the mandatory
`initialize` handshake — itself an inherited default, which is why version
negotiation happens automatically on top of our `get_info()` and why the
`2024-11-05` there is only a fallback — these inherited defaults also answer
successfully despite that narrow capability advertisement: discovery returns rmcp's known protocol versions plus this server's `get_info()`;
completion returns an empty default result; `prompts/list`, `resources/list`, and
`resources/templates/list` each return an empty list rather than an error, so
probing for prompts or resources gets a successful response with nothing in it;
and `ping` succeeds on the legacy revisions (it is method-not-found at
2026-07-28). None of these are our implementations — they are inherited SDK
defaults we do not override, and they add no advertised capability. Logging
`setLevel`, `prompts/get`, and `resources/read` return method-not-found.

---

## Quick-Register

Add to your agent's MCP config file, or run `rem-graph install --yes` to write
it automatically:

```jsonc
{
  "mcpServers": {
    "rem-graph": {
      "command": "rem-graph",
      "args": ["serve", "--mcp"],
    },
  },
}
```

**Default (no `-p`):** `tools/list` exposes the default **5-tool** core surface
(`explore`, `node`, `search`, `callers`, `semantic`), adding `flow` automatically
only when the resolved default project declares at least one flow (or the
`REM_GRAPH_MCP_TOOLS` allowlist, while all 12 tools remain callable via
`tools/call`), even before a project is resolved. When the server resolves a
default project — the working directory is at or inside an indexed project
(find-up), an unindexed workspace root contains exactly one indexed child, or
the client sends `rootUri`/`workspaceFolders`/`roots` — all tools work with
`projectPath` optional. When it cannot resolve one, tools are still listed but
`projectPath` is marked required in each tool's schema; the agent must then pass
it per call. Multiple indexed children are listed and never guessed. See
[Project resolution](#project-resolution) for the full three-case breakdown.
**Optional `-p <path>` / `--path <path>`:** pin the server to one fixed project
regardless of cwd (e.g.
`"args": ["serve", "--mcp", "-p", "/abs/path/to/project"]`).

Supported agents: Claude Code, Cursor, Codex CLI, opencode, Hermes Agent,
Gemini CLI, Antigravity IDE, Kiro, Trae, Qoder, Zed, Zuno, VS Code
(GitHub Copilot), GitHub Copilot CLI, JetBrains IDEs (GitHub Copilot).

---

## Codex CLI — global and project-local config

`rem-graph install` is **project-local only** (`--global` / `--location global`
is rejected so user-wide configs are never modified). Running
`rem-graph install --target=codex --yes` from the project root writes:

- `<project>/.codex/config.toml` (MCP server entry);
- `<project>/AGENTS.md` (compact managed RemGraph instructions block);
- project-local hooks (`.codex/hooks.json`, unless `--no-hooks`); pass `--with-skill` to also install `<project>/.agents/skills/rem-graph` (opt-in authoring/recovery skill).

`--print-config=codex` prints the project snippet without writing. `rem-graph
uninstall --target=codex` removes only local RemGraph markers/files and never
touches `~/.codex/config.toml` or `~/.codex/AGENTS.md` (if you want a user-wide
Codex entry, configure `~/.codex/config.toml` manually). Codex disables
project-layer configuration for untrusted repositories, so mark the project
trusted in Codex before expecting the local MCP server to appear.

---

## Zuno — `mcp` config

Zuno uses an `mcp.<name>` wrapper and a string-array command:

```jsonc
{
  "mcp": {
    "rem-graph": {
      "type": "local",
      "command": ["rem-graph", "serve", "--mcp"],
      "enabled": true,
    },
  },
}
```

Run `rem-graph install --target=zuno --yes` from the project root to write
`.zuno/zuno.json[c]` (`rem-graph install` is project-local only; `--global` is
rejected — edit `$XDG_CONFIG_HOME/zuno/zuno.json[c]` manually if you want a
user-wide entry). Existing JSONC comments and sibling MCP entries are preserved.
A pre-existing `mcp.rem-graph-mcp-server` entry is migrated to the canonical
`mcp.rem-graph` key.

The installer also manages only the fenced RemGraph block in the project-root
`AGENTS.md`. `rem-graph skill update --target=zuno` refreshes that block
together with `.agents/skills/rem-graph/SKILL.md`.

---

## Zed — `context_servers` config

Zed uses a different MCP config shape than other agents. Instead of `mcpServers`,
it uses a `context_servers` key, and the entry has **no `type` field**:

```jsonc
{
  "context_servers": {
    "rem-graph": {
      "command": "rem-graph",
      "args": ["serve", "--mcp"],
      "env": {},
    },
  },
}
```

**Global vs. project-level path constraint.** `rem-graph install` is
**project-local only** (`--global` is rejected). Zed's user-wide settings
(`~/.config/zed/settings.json` on Linux and macOS; `%APPDATA%\Zed\settings.json`
on Windows) cannot inject a per-project `--path` — there is no
`${workspaceFolder}` expansion in Zed's `context_servers` args — so a manually
configured global entry runs read-only off whatever index the working directory
resolves to.

To pin a project's server to an absolute path and get live per-project indexing,
run `rem-graph install --target=zed` or `rem-graph init --target=zed` inside the
project. Both write a **project-level** `.zed/settings.json` with the absolute
`--path` baked in:

```jsonc
{
  "context_servers": {
    "rem-graph": {
      "command": "rem-graph",
      "args": ["serve", "--mcp", "--path", "/absolute/path/to/project"],
      "env": {},
    },
  },
}
```

This is the **only** way to give Zed a per-project path. Without it the server
falls back to home safe mode if Zed's CWD cannot find an indexed project via
find-up.

### Zed over SSH (remote development)

**Symptom.** You open a remote SSH project in Zed (Zed UI on your local machine,
code and `.rem-graph/` index on a remote Linux host). All rem-graph MCP tools
return empty — "No relevant code found" — even after the index built successfully.

**Root cause.** Zed currently executes `context_servers` entries on the **local
machine**, not on the remote host. This is true even when a remote SSH project is
open: the `command: "rem-graph"` runs locally, cannot reach the remote
`.rem-graph/` index, and returns nothing. Native remote MCP execution — running
the server on the remote host — is not yet implemented in Zed (tracked in Zed's
GitHub issues; status as of mid-2026).

**Recommended fix — streamable-HTTP over a forwarded port.** Run the MCP server
on the remote host with the HTTP transport, forward its port through SSH, and give
Zed a `url` instead of a `command`. Zed then talks to a local port that SSH pipes
to the remote server, so the process reading the index runs where the index lives.

On the **remote** host:

```bash
rem-graph serve --http --detach --path /abs/path/to/project
```

`--http` binds `127.0.0.1:8111` by default (override with
`--http-addr <host>:<port>`); `--detach` runs it in the background and prints its
pid and log path. `rem-graph http list` shows running servers and
`rem-graph http stop 127.0.0.1:8111` terminates one. With `--path`, the project
must already be indexed — run `rem-graph init /abs/path/to/project` first.

Forward the port from your **local** machine:

```bash
ssh -N -L 8111:127.0.0.1:8111 <your-ssh-host-alias>
```

Then in `.zed/settings.json` on the **local** machine:

```jsonc
{
  "context_servers": {
    "rem-graph": {
      "url": "http://localhost:8111/mcp",
    },
  },
}
```

**Why forward rather than expose the port.** The default bind is loopback-only,
so nothing is reachable from the network — the SSH tunnel is what makes the remote
server visible, and it makes the endpoint genuinely _local_ from Zed's point of
view. That matters because MCP hosts commonly permit plain `http` only for
localhost and require `https` for anything remote (Kiro enforces exactly this).
Forwarding keeps you on the localhost side of that rule without terminating TLS.

**HTTP host guard & runtime timeouts.** By default `serve --http` accepts any
`Host` header (so MCP Inspector, Zed, and `curl` connect out of the box). To
enable strict DNS-rebinding protection, set `REM_GRAPH_HTTP_ALLOWED_HOSTS` to a
comma-separated list of allowed hosts (e.g. `localhost,code-server:12025`); the
loopback defaults (`localhost`, `127.0.0.1`, `::1`) plus the actual bind
authority are always allowed alongside the listed hosts, and any other `Host`
returns HTTP 403. Leaving `REM_GRAPH_HTTP_ALLOWED_HOSTS` unset, blank, or
including `*` keeps the guard open. The legacy `REM_GRAPH_HTTP_ALLOW_ANY_HOST`
flag is still honored at lower precedence for backward compatibility. For both
stdio and HTTP transports, `REM_GRAPH_MCP_TOOL_TIMEOUT_SECS` caps how long a
client waits for a single tool call (default `60` seconds; `0` disables the
timeout; past it the call returns an `isError` result while its work finishes in
the background).

`rem-graph install --target=zed` writes this HTTP entry into your `.zed/settings.json`
as a `//`-commented alternative next to the active stdio entry, marked RECOMMENDED
for remote — uncomment it rather than typing it out.

**Fallback — SSH stdio bridge.** If you cannot forward a port, make Zed's local
`command` be `ssh` into the remote host and run rem-graph there. SSH proxies
stdin/stdout transparently, so the MCP JSON-RPC stream flows through the tunnel
without any change to the rem-graph binary itself.

In your project's `.zed/settings.json` on the **local** machine:

```jsonc
{
  "context_servers": {
    "rem-graph": {
      "command": "ssh",
      "args": [
        "-T",
        "<your-ssh-host-alias>",
        "cd /abs/path/to/project && /abs/path/to/rem-graph serve --mcp --path /abs/path/to/project",
      ],
      "env": {},
    },
  },
}
```

**Why each part matters:**

- `command: "ssh"` — runs on the local machine (satisfying Zed's
  "MCP runs locally" constraint) while the actual rem-graph process runs on the
  remote host and reads the remote index.
- `-T` — disables PTY allocation. Without it, SSH allocates a pseudo-terminal
  whose control sequences corrupt the MCP JSON-RPC byte stream.
- `<your-ssh-host-alias>` — use the host alias from your local `~/.ssh/config`
  (e.g. `code-server`). An alias lets you keep key/port/ProxyJump options out of
  this config and reuse an existing entry.
- Absolute path to rem-graph — a non-login SSH shell may not source
  `~/.cargo/env`, so `~/.cargo/bin` is often absent from `PATH`. Use the full
  path to the binary (e.g. `/config/.cargo/bin/rem-graph` or wherever you
  installed it on the remote host).
- `--path /abs/path/to/project` — pins the server to the right project
  explicitly, so resolution never depends on the remote cwd or the MCP roots
  handshake over the tunnel.

**Bridge caveats.** Each Zed window opens a fresh SSH session (the shared daemon is
not reused across them), so startup is slightly slower than a local connection. The
remote rem-graph daemon does still run for the duration of that session and serves
queries normally. The HTTP transport avoids this — one detached server handles every
window — which is why it is the recommended path. Both are stopgaps until Zed ships
native remote MCP support.

---

## Default vs. Full Tool Set

`tools/list` surfaces the **5 default core tools** (`explore`, `node`, `search`,
`callers`, `semantic`), and adds **`flow`** (`rem_graph_flow`) only when the
resolved default project declares at least one valid flow file (checked via a
lightweight directory probe without opening SQLite). All 12 tools remain
callable via `tools/call`. To expose a fixed surface in `tools/list` regardless
of flows, set `REM_GRAPH_MCP_TOOLS` to a comma-separated list of short names,
e.g.:

```bash
REM_GRAPH_MCP_TOOLS=explore,node,search,callers,impact,check rem-graph serve --mcp
```

> **Multi-project / no-default server trade-off:** When no default project is
> resolved at `initialize`/`tools/list` time (`projectPath` required), or when a
> client advertises roots only after `initialize`, `rem_graph_flow` stays
> unlisted to avoid schema tax on 0-flow repositories. Direct `tools/call` for
> `rem_graph_flow`, CLI `rem-graph flows show <id>`, and explicit
> `REM_GRAPH_MCP_TOOLS` overrides all continue to work.

The `initialize` instructions follow the exact same resolved surface (on stdio,
roots sent inside `initialize.params` are adopted before rendering
`instructions`):

- `callees`, `impact`, `flow`, `files` and `status` are named only when listed.
  Without `status`, pending-sync checks point at `rem-graph status .`.
- `explore`, `node`, `search`, `callers` and `semantic` are what the text is built
  around. A list that drops one of them gets an opening notice naming the listed
  tools and sending everything else to the CLI.

The text covers strategy before routing:

- **Start:** do the project's required pre-reads, then make the one RemGraph call
  that supplies the missing fact and wait for it. Shell is for literal text,
  unsupported files, and stale or missing results.
- **Implement:** find what exists and extend it. With `flow` listed, a business
  process or multi-step feature starts at `flow(query, detail: "outline")`. Check
  `callers` before changing a signature or shared code.
- **Stop:** a location answers "where"; bodies are for behavior or edits. Fresh
  results are not rechecked in shell.

Limits and defaults (size caps, folding, `includeImports`) stay in the tool
schemas and are not repeated in the instructions.

Clients that only read `tools/list` can choose by the descriptions. Search,
semantic and explore point to batched reads of missing bodies only when `node`
is listed.
The handshake adds guidance for stale or missing results. A miss does not
establish absence, and declared flow order does not establish a call edge.

Tool results can come from a shared daemon, which does not see a session's list,
so their `rem_graph_flow` hint also names `rem-graph flows show <id>`.

---

## All 12 Tools

| Tool                 | Purpose                                                                                                                                                                                                                                                                                                                 |
| -------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `rem_graph_explore`  | How code connects: blast radius + relationship map + dynamic-dispatch boundaries + a source-free skeleton by default, or verbatim source with `mode: "full"` (output is size-adaptive to project scale).                                                                                                                |
| `rem_graph_search`   | Qualified `Type::method` / `Class.method` lookup, `terms.json` domain-phrase resolution, and FTS5 + multi-signal scored symbol search (locations only + batch-read hint).                                                                                                                                               |
| `rem_graph_node`     | Symbol-first reader (`symbol` or `symbols: [...]` with `file#Symbol` pins, overload cap, 9,600-char inline-safe cap (24,000 for a batch), >120-line bodies fold in 3+ batches only when they do not all fit, bodies by default + compact trail) or file slice (large files return a symbol map with line ranges first). |
| `rem_graph_callers`  | Direct callers of a symbol (actual calls/references/instantiations; omits import-only files by default unless `includeImports: true`).                                                                                                                                                                                  |
| `rem_graph_callees`  | Targets a symbol calls.                                                                                                                                                                                                                                                                                                 |
| `rem_graph_impact`   | Blast radius of changing a symbol (transitive incoming deps).                                                                                                                                                                                                                                                           |
| `rem_graph_status`   | Index status summary (files/nodes/edges/DB size/stale files).                                                                                                                                                                                                                                                           |
| `rem_graph_files`    | List indexed files by project-relative path prefix. The glob always matches the full path: use `{"path":"tests","pattern":"tests/*map*"}` for direct children. Omit `pattern` to inspect indexed candidates. Only `**` crosses `/`; braces are literal.                                                                 |
| `rem_graph_check`    | Circular-dependency detection. Returns each cycle as `a.ts -> b.ts -> a.ts`.                                                                                                                                                                                                                                            |
| `rem_graph_export`   | Whole-graph NetworkX node-link JSON export; always includes PageRank centrality over MCP (accepts only `projectPath`; `--no-centrality` is CLI-only).                                                                                                                                                                   |
| `rem_graph_semantic` | Semble's hybrid search over the indexed chunks: file paths, line ranges, symbol names, `matched` terms, and `batchRead` hints (default `maxSnippetLines: 0`; optional snippets); graph neighbors of a spelled name.                                                                                                     |
| `rem_graph_flow`     | The project's declared business flows: compact 1-line list, `query`-filtered lookup (returns clear top-1 flow's full steps inline in 1 turn), or one flow's skeleton via `id` (listed in `tools/list` when the default project declares flows).                                                                         |

Every tool is query-only, so each carries MCP tool **annotations** in
`tools/list` — `readOnlyHint: true`, `destructiveHint: false`,
`idempotentHint: true`, `openWorldHint: false`. Hosts that respect these hints
can call rem-graph tools freely without write-confirmation prompts. The hint
describes the caller's environment: a tool never writes a source file or any
path outside the project's index directory. The first call with an explicit
`projectPath` may start that project's shared daemon and bring its
**existing** derived index up to date (see the explicit-project lifecycle
below); that is cache maintenance inside `.rem-graph/`, never the creation of
an index or a change to user files, so the hint stays `true`.

---

## Tool Usage Notes

**`rem_graph_explore`** answers how code connects. By default it returns a
source-free **`skeleton`** (blast radius, relationships at every project size,
dynamic boundaries, and ranked files with their symbols, signatures up to 120
characters, and `:start-end` lines), ending with a batch
`rem_graph_node(symbols: [...])` follow-up (using `file#Symbol` for overloaded
names). Pass `mode: "full"` when you need verbatim source grouped by file in one
call. Prefer `explore` over individual `callers`/`callees` chains when surveying
an unfamiliar area; the instructions and tool descriptions send known names to
`rem_graph_node` / `rem_graph_search` and unknown names to `rem_graph_semantic`
first.

In `skeleton` mode, each file lists at most 12 symbols — prioritizing exact
targets, callables, and types ahead of constants/variables and test helpers
(including inline Rust `#[cfg(test)]` blocks) — counts what it left out, and
honors `maxFiles` when passed. A file changed or missing since its last sync
lists symbol names and kinds only, without signatures or lines; the blast-radius
`file:line` entries stay as indexed. Mode precedence is per-call `mode`, then
`REM_GRAPH_EXPLORE_MODE=skeleton|full` (propagated per call so shared daemons
stay isolated), then `[explore] default_mode` in `.rem-graph/config.toml`, then
`"skeleton"`:

```toml
[explore]
default_mode = "skeleton"  # default when absent or unreadable; set "full" for legacy verbatim source
max_chars = 6000           # optional default cap for skeleton mode only (never shrinks explicit mode: "full")
```

Fields inside `[explore]` are parsed fail-safe independently: an invalid or zero
`max_chars` warns and falls back to `6000` without discarding a valid
`default_mode`. `maxChars`, a positive integer, caps either mode including its
business-flows section; the health and stale-index notices added in front of an
answer are not counted. It is clamped to `2000`..the project size's full-mode
budget (13K–24K). Skeleton mode defaults it to `[explore] max_chars` or `6000`.
The count is UTF-8 bytes, so text outside ASCII fits fewer characters than the
number. Any other `mode`, or a `maxChars` that is not a positive integer, is an
error.

**`rem_graph_search`** resolves qualified names (`Type::method`, `Class.method`)
directly through the name/qualified-name index before FTS5/fuzzy scoring, and
applies `.rem-graph/terms.json` phrases to the query (honoring `kind:`/`lang:`/
`path:`/`name:` filters and `[indexing] deprioritize`, emitting a
`> Terms applied:` line and any stale-target warnings, and skipping slow
`LIKE`/fuzzy fallbacks when declared terms already matched). When MCP
`rem_graph_search` returns two or more non-file/non-import definitions, it
appends a `> Batch read: rem_graph_node(symbols: [...])` hint (skipping child
properties when their container is listed and using `file#Symbol` for overloaded
names).

**Directory prefix fast-path.** When `query` is a single project-contained
directory path containing `/` or `\` (without whitespace or line selectors,
escaping `..`, or external absolute paths), `rem_graph_explore` queries the
covering index `idx_l_files_path` with a strict trailing `'/'` boundary before
loading all file paths or semantic seeds. It ranks and caps files (`maxFiles`,
up to 20) in path space first, summarizes direct subdirectories
(`Subdirectories: ...`) when capped, then fetches nodes in one batched query
while preserving `skeleton` / `full` mode parity, stale-file handling,
`with_flows`, and `maxChars` bounds. Mixed queries (e.g. `"apps/api funnel"`)
and single-file paths stay on the normal `explore` path.

Explicit source paths in the query are resolved before fuzzy search and pinned
to the front of the result. Quoted/backticked paths, `./`, and Windows
separators are normalized; exact matches precede segment-aligned suffix
matches. Extensionless kebab basenames are accepted only when they resolve to at
most three indexed files, so ordinary hyphenated prose remains prose. When a
path or basename matches several files and the query also names symbols in a
code shape (camelCase, PascalCase, snake_case, `$` or qualified), only the
matches defining one of them are pinned, and the summary names the files set
aside; a basename shared by more than three files resolves the same way when
the named symbols narrow it to three or fewer. The
resolver examines at most eight path spans, drops at most eight leading
segments, pins at most eight files (also bounded by `maxFiles`), and reports at
most four unresolved explicit paths. Resolved or clearly missing explicit paths
are removed from the normal query, preventing route parameters and basenames
from becoming noisy symbol seeds. Pinned files survive low-score filtering and
receive a protected source budget.

Line references on a path that resolved to exactly one file are kept as
anchors: `compiler.py:776`, `foo.ts:12-40`, `foo.ts#L88-L120`, and prose ranges
bound to the nearest such path (`compiler.py lines 900-1003`,
`L900-L1003 in compiler.py`, `lines 900 to 1003`). A bare number counts only
after `line`/`lines` or directly after the path, and numbers above 1,000,000
are ignored. A single-line anchor selects the innermost method, function, or
component enclosing it; a range, or a line no callable encloses (with 15 lines
either side), renders as that span. Those, and a qualified name
(`SQLCompiler.as_sql`, `Engine::ServeHTTP`) with at most three non-test
definitions, are **exact targets**: they lead the blast radius, their files rank
ahead of incidental files, and their clusters render first. An exact body is
returned whole when it fits the file's budget, and otherwise from its own head
plus windows on the anchored line and on its calls into the other symbols the
query names. A named neighbour that no longer fits beside it is listed in the
file header instead.

Each file's source is held to a per-file ceiling of 1.5 × the tier's per-file
budget. A file the query names (by path, by an exact target, or by a symbol it
defines) that this ceiling clipped is rendered again into whatever budget the
rest of the response left unspent, so a question about one file can use the
whole response while every other file keeps exactly the section it was given.

A file of at most 220 lines comes back whole only when the symbols the question
reached span at least half of it, when the query names the file by path, or when
it is shorter than a quarter of the tier's per-file budget; otherwise its symbols
are clustered like a larger file's, so one located symbol does not bring a whole
file with it. The tier's default file count is a default, not a limit: room the
sections leave unspent goes to the next-ranked files in rank order (at most as
many files again), and a file rendered this way leaves the "Not shown above"
list. A `maxFiles` the caller passes is a limit and is kept.

Explore also resolves prose and camelCase query segments against indexed symbol
names, then merges the resulting callable, Variable, and Constant names as
dampened exact seeds. This recovers names such as `feedAtBottom` from "feed
bottom" while keeping ordinary `rem_graph_search` on its fast SQL/FTS path.

### `rem_graph_semantic`

The two entry points split the work the same way an agent pairs Semble with a
code graph. `rem_graph_semantic` only **locates**: it runs the same Semble
hybrid search explore seeds from (below) and returns the chunks it ranks; the
graph adds only the neighbors of a name the query spells (`related`, below), and a
[query term](#query-terms) the definition it names. `rem_graph_explore`
**locates and traces**: a natural-language query
is located the same way and then traced through the graph, and a bag of names
skips the search and goes straight to the graph. So an agent that already knows
the names calls explore; one that does not can call semantic, read the file and
line ranges, and pass the names it finds to explore or `rem_graph_node`.

Arguments mirror Semble's `search`: `query`; `topK` (default 5, at most 100);
`maxSnippetLines` (default `0` for locations only; pass a positive integer `N`
for `N` lines or `null` for the whole chunk). The text is Semble's MCP JSON,
`{"query", "results": [{"file_path", "start_line", "end_line", "score", "symbols", "content"?}]}`,
or `{"error": "No results found."}`. `symbols` is rem-graph's addition: the
names of the graph symbols the chunk maps to, chosen exactly as explore picks
its seeds (the smallest definition holding the chunk, else those starting in
it, else the nearest one in the file; empty for a file with no symbols), ready
to pass to `rem_graph_explore` or `rem_graph_node`, even with
`maxSnippetLines: 0`. When two or more distinct definitions are returned across
the hits, the response also includes an additive `"batchRead": [...]` array of
up to four `file#Symbol`-disambiguated targets ready for
`rem_graph_node(symbols: [...])`. When the query spells a name the index defines (an
identifier-shaped token, as explore's classifier reads it), the answer also
carries `related`: up to five definitions one graph edge away from that name's
definitions (any edge but `contains`, either direction) that no returned chunk
already holds, as `{"file_path", "start_line", "end_line", "symbol", "of"}`
with `of` the spelled name. A qualified name (`Class.method`) stands for the
definitions its qualifier fits, or, when it fits none (a module or a variable),
for those of its last segment. They are ordered by the number of edges to the
named symbol, then its own file, then position. The chunk ranking itself is
unchanged, and a query that names nothing, itself or through a query term, has
no `related` field. Each result also carries `matched`: the query's BM25 terms (deduplicated, in query order)
that the chunk's text and path hold. `score` is a relative rank, so `matched` is
the per-result evidence: an empty list means the chunk ranked on the embedding
and the boosts alone, with no query word in it, or, with a `score` of `0.0`,
that a query term put it there. BM25 terms are Semble's
identifier tokens plus rem-graph's whole hyphenated codes (`MAP-REG-01` is also
the term `map-reg-01`), so a query that spells a test ID or error code matches
it exactly. A query made only of such codes ranks by BM25 alone, without the
embedding or the test-path penalty, since test IDs live in tests. A result whose file may have changed since
its last sync keeps its location and omits `content` and `matched`, since its
stored lines may be stale. Without a model it ranks by BM25 and Semble's ranking alone. With
semantic search off (`REM_GRAPH_SEMANTIC=0`) or no
chunks, the call is an error that points to `rem_graph_explore`. The CLI
equivalent is `rem-graph semantic "<query>" -p .`.

### Markdown documents

`rem_graph_node` also reads Markdown (`.md`, `.mdx`, `.markdown`) that the index
does not hold. The file is read from disk and parsed on each call; nothing is
stored, so there is no stale-index notice, and a project with no indexed code can
still read its documents. A Markdown file that an extension override put in the
index is answered as an indexed file instead.

**Which files are read.** `file` is a path from the project root, or an absolute
path inside it; there is no basename lookup. The file is refused if the path has
a `.` or `..` segment or leaves the root, if any component is a symbolic link, if
it lies under `.git`, a RemGraph index directory or a directory the scan never
enters by name (such as `node_modules`), or if it is not a regular file within
`[indexing] max_file_size`. `[indexing] exclude`, ignored paths and `.gitignore`
do **not** apply: they decide which code enters the graph, not which documents
may be read, and plans and skills kept out of the graph are often the documents
an agent needs. The permission covers Markdown only.

**File mode** (`file` alone) follows the [file mode](#tool-usage-notes) of code,
with a heading outline in place of the symbol map: each heading with its
inclusive line range and line count. `symbolsOnly`, `includeCode: false` (when
no positive `offset`, `limit`, or line selector is given), `offset`, `limit`,
`path:start-end`, `[node] large_file_lines` and `[node] max_slice_lines` keep
their meaning. A long document without headings returns its first lines. When an
outline would pass 2,000 headings it keeps the two highest levels and counts the
rest. Heading text is shown up to 120 characters.

Headings are the document's own ATX (`#` to `######`) and setext headings; lines
inside front matter, code blocks, HTML blocks, block quotes and lists are not
headings. A section runs to the line before the next heading of the same or a
higher level, without trailing blank lines.

**Recommended 3-tier Markdown workflow:** (1) When the heading prefix (`>= 3`
chars) or section number is known, call `rem_graph_node(file: "<root-rel.md>",
symbols: ["Phase 39"])` or `["10", "11"]` directly in 1 turn; (2) when the
structure is unknown, call `symbolsOnly: true` first, then batch needed headings
in one `symbols: [...]` call; (3) for literal body text or headingless docs,
locate lines with `rg -n` and read via `path:start-end`, reserving bounded
`Read` for right before edits.

**Section mode** (`file` plus `symbol` or `symbols`) reads sections in the order
asked. Each name is tried against these rules, and the first rule with a hit
decides:

1. the heading text, exactly (outer blanks and closing `#`s ignored);
2. the same, ignoring case (Unicode lowercase);
3. a section number: `4.1` names `4.1 Title`, not `4.10` or `4.1.1`;
4. a prefix of at least three characters, ignoring case; a trailing `…` is
   dropped, so a title cut short in an outline still resolves.

If all four miss, a leading `## ` marker is removed and they run once more. A
name that matches several headings is not guessed: up to 20 candidates are listed
with their line ranges. Names that match nothing are reported beside the sections
found; when all miss, the result is not-found. A section already printed, whole
or inside a larger one, is not printed again.

A section longer than `large_file_lines` (unless `0`) returns the outline of its
subsections, or, if it has none, its first lines and the range to continue from.
`includeCode: false` returns only the heading and line range, and `trail` is
ignored. `line` is an error on Markdown, as is a line selector combined with
names.

### Query terms

`rem-graph terms guide` says how to declare terms that work.

A project can map the words its people type to names in its code, which helps
where the two share no vocabulary (domain language, languages other than the one
the code is written in). The table is `terms.json` in the index directory:

```json
{
  "terms": {
    "pupil": ["StudentService", "enrollStudent"],
    "checkout": "PaymentService"
  }
}
```

A phrase matches when its words appear whole and in its order in the query,
ignoring case and Unicode composition. A word of one may be the English plural
of the other (`-s`; `-es` after `s`, `x`, `z`, `ch`, `sh`; `y` to `-ies`) or,
in a phrase of two or more words, its `-ing` or `-ed` form. `the`, `a`, `an`,
`is`, `are`, `was`, `were`, `be`, `been` and `being` may stand between two words
of a phrase, at most three in a row; with `ignore_diacritics`, `an` may not. Nothing else is read as the
same word: irregular forms (`built`, `indices`) and other word orders need a
phrase of their own. An identifier in the query (`load_user`,
`UserService.save`, `Store::put`) is one word, so no phrase matches a part of
it. Where matches overlap, even partly, the phrase with more words wins, then
the closer spelling (as written, then plural, then `-ing`/`-ed`), then the
earlier one, and the others are not applied there. Flow `phrases` are matched
as written only. `rem_graph_search`, `rem_graph_explore`, and
`rem_graph_semantic` (and their CLI forms) then apply the matched names:
`rem_graph_search` resolves declared targets directly to the front of its
results (`> Terms applied:`), while `explore` searches for the query with the
matched names appended and treats those names as spelled by the query. Whether
`explore` takes the graph path or semantic seeds, whether it
keeps test files, and the explanation it gives when it finds nothing, are still
decided on the query as asked.

`rem_graph_semantic` searches for the query as asked and gives its last result
to a definition the table names:

- The names are taken in order: phrases as the query reaches them, then names as
  declared. The first one the index defines in exactly one place (a test counts
  only when there is no other), in a file the results before the last do not
  show, takes the place. An ambiguous name is passed over. When the last result
  already shows that file, or no name qualifies, the results are the query's own.
- That result has a `score` of `0.0`: the table put it there, not ranked by text
  match (`matched` still lists any query words the chunk holds). It is the chunk
  the definition starts in, its symbol comes first in `symbols`, and `batchRead`
  keeps a place for it after at most three of the other results'.
- The results before it are the same, scores included, with and without a table,
  so a wrong entry costs one result. With `topK: 1` the one result is the
  query's.
- A query that finds nothing is answered with the definitions alone, one per
  file, at most `topK`.

The matched names also count as spelled for `related`, except one the index does
not define. The applied phrases are reported in an added `terms` field,
`[{"phrase", "names"}]`, also beside `No results found.`. The table is read on
every call, so an edit needs no `sync`; a project without one answers as before.

A name an applied phrase stands for that the index does not define cannot lead
anywhere, and skews what `explore` searches for, so all three tools say so:
`rem_graph_explore` with a line
`Term "<phrase>" names <name>, which the index does not define.`, whatever
`explore_note` says; `rem_graph_search` inside its `> Terms applied: ...` line
as `(missing from index: <names>)` (and CLI `search --json` writes
`warning: terms missing from index: <names>` to `stderr`); and
`rem_graph_semantic` with a `missing` list in that phrase's entry, present only
when there is one. Only the applied phrases are looked up;
[`rem-graph terms check`](cli.md#rem-graph-terms--query-terms) looks up the
whole table.

Optional settings in the index directory's `config.toml`:

```toml
[terms]
# The table, relative to the project root. Absolute paths, `..` and symlinks
# are refused. Default: terms.json in the index directory.
file = "docs/rem-graph-terms.json"
# Also match "cafe" against a term spelled "café".
ignore_diacritics = false
# Have explore print which terms it applied.
explore_note = false
```

A table or `[terms]` section that cannot be read never fails a query: the query
is searched as asked and a warning goes to stderr (`daemons/root.log`, or
`daemons/<k>.log` for a buffer region, when the daemon answers). That includes a
table that is a symlink, not a regular file or over
1 MiB. Phrases that match the same words (or one key written twice) are warned
about the same way and none of them applies; the rest of the table does. An
unknown key in `[terms]` is warned about and ignored.

### Business flows in answers

A project's [declared flows](cli.md#rem-graph-flows--declared-business-flows)
reach an agent through the tools it already calls, with no extra call:

- `rem_graph_node`, `rem_graph_impact` and `rem_graph_explore` (and their CLI
  forms) end an answer that holds a flow's step with a `### Business flows`
  section, one line per flow naming the step and its role;
- `rem_graph_explore` and `rem_graph_semantic` also name a flow whose `phrases`
  the query uses as whole, adjacent words, even when nothing else is found.
  `[terms] ignore_diacritics` applies to these phrases too;
- when such a phrase has two or more words, `rem_graph_explore` (and `explore`)
  instead **opens** with a `### Flows this question names` block, marked as
  declared order rather than calls, ahead of any source: for at most two flows
  (longest phrase first, then by id), the title, description and every step in
  run order with its role, symbol, `path:line`, `via` and `note`. It says to
  check those steps and extend them before writing something new. The block takes at most about a fifth of the answer's size
  budget, shared by the flows; a flow over its share loses `via` and `note`
  first, then its last steps, and says how many are left. A step in a file that
  changed since its sync is named without a line number. A flow shown there is
  not repeated at the end. Without such a phrase the block opens only for an
  exact flow id, or for one clearly best flow sharing at least two meaningful
  words of the question with its id, title or phrases. English and Vietnamese
  function words do not count, and in a title or phrase written with diacritics a
  word counts only next to another shared one, in the same order: one shared
  Vietnamese syllable names nothing. When several flows share
  the phrase and none is clearly best, up to three are listed by id under
  `### Possible business flows`, without steps. The search itself is unchanged;
- `rem_graph_flow` reads them directly: without `id` or `query` it prints a
  compact 1-line-per-flow list (``- `id` title (state)``) via a single batched
  4-column lookup without over-marking answer files; with `query` (mutually
  exclusive with `id`) it runs a deterministic multi-field scorer (`id`, `title`,
  `phrases`, `description`, honoring `[terms] ignore_diacritics`): when one flow
  clearly dominates (exact `id` match, a strong single match, or a strong top-1
  lead over rank 2) it returns that top-1 flow's skeleton inline in 1 turn
  (honoring `detail`, plus up to 5 compact other matching flows) instead of
  forcing a second `id` round-trip; otherwise it returns the filtered list
  (appending a one-line description ≤ 120 chars when `≤ 10` flows match) and
  returns not-found on zero matches; with `id` it prints the skeleton, as
  `rem-graph flows show` prints it. With `id` or an inline `query` match,
  `detail: "outline"` keeps the title,
  description, every step's role, name, place or state, `via` and the related
  flows, leaves out notes and signatures, and ends by saying how to read the
  whole flow. `detail` defaults to `"full"`; any value other than those two is
  an error, and the unfiltered/ambiguous list ignores it;
- `rem_graph_semantic` carries them in an added `flows` field,
  `[{"id", "title", "steps": [{"step", "of", "role", "symbol"}], "phrase"}]`,
  with `moreFlows` when some are left out.

The closing section names at most three flows: those the question names, then
those of the symbols the answer leads with. A `missing` or `ambiguous` step labels nothing. The
files are read on every call, so an edit needs no `sync`; a declaration that
cannot be read is warned about on stderr and never fails a query. A project
without flows answers exactly as before.

### Semantic seeds

When the index holds semantic chunks (see `rem-graph status`, "semantic
coverage") and `REM_GRAPH_SEMANTIC` is not `0`, explore first classifies the query after
dropping English stopwords. A token counts as a name only when it is
identifier-shaped (an uppercase letter after the first character, `_`, a
digit, `.` or `::`) and a node has exactly that name, case-sensitively; a plain
lowercase word never does. When at least half the tokens are names, the query
takes the graph path above unchanged.

Otherwise (natural language, or names mixed with prose) explore locates the
question with Semble's hybrid search over the chunks: BM25 and cosine
candidates mixed by reciprocal rank with Semble's weights, boosts and path
penalties. Without a model (or for chunks cut without one) there is no cosine
channel, and BM25 carries the whole score, as in Semble's BM25 mode. The best ten chunks are mapped to symbols of the kinds explore
reports as meaningful roots (functions, methods, types, constants, variables,
properties and fields; never a file, import, export, parameter, enum member or
one-line `package` declaration): the smallest one containing each chunk, else
the first ones starting inside it, else the nearest one in its file. A file
with no such definition falls back, by the same rule, to its scopes with a body
(modules, namespaces), so a located file stays among the roots while it has
code. At most eight of those symbols replace the
name search as the roots the graph path traces from: each chunk's first symbol
in rank order before any chunk's second. When the ten chunks name fewer than
eight symbols (chunks of docs or config files name none), the search goes four
times deeper and the next chunks fill the remaining slots the same way, leaving
the first ten's order and slots unchanged. A name the query spells exactly (at
most two roots per name, a definition outside test files before one in them)
fills only the slots the chunks leave, since the hybrid ranking already lifts
the definition of a spelled name. A file's best seed rank orders it among the other root files.
If nothing is found, the query keeps the graph path.

A seeded query of six or more tokens that spells two or more names is a bag of
names mixed with prose, which agents send expecting the call path between the
names. Its answer says so in one line under the header (`Seeded by meaning: …`,
naming up to four of them) and how to ask instead: only the names for the path,
or one plain sentence.

Seeding applies only to the project the server was started for (or the CLI's
project); a call with another `projectPath` answers from the graph path. The
chunks are read on demand, never held whole in memory: a query reads the
embeddings once (one pass, shared with the deeper search when one runs), the
BM25 postings of its own terms, and the locations of its candidates, so a
process's memory does not grow with the
project and every query sees what the last sync committed. The server that
sessions share is the exception for the embeddings alone: a project's daemon
and an HTTP server keep them in memory between queries, about 1 KB a chunk for
the project searched last. When the stored chunks change, the first query
after it drops the chunks of the files a sync cut again or removed and reads
the chunks written since; it reads all of them again only after a rebuild or
when most chunks changed.
In both single-layer and layered indexes, sharing processes (project or region
daemons and HTTP servers) do not each hold a heap copy of the root's chunks:
the first query that needs them writes the root layer's chunk rows, dead rows
still kept for a pin included, to one immutable base segment file in the index
root's `vectors/` ([data model](data-model.md#shared-vector-segment)), which
every daemon maps read-only, so the operating system keeps one copy for all of
them. Each layer holds only a bitset of the root rows it does not see plus a
bounded delta of root rows changed since the base segment's epoch and the
chunks the layers of its chain wrote; small root syncs keep reusing the base
segment without rewriting it until the changed-row count reaches the compaction
threshold (`(base_rows / 10).clamp(256, 4_096)`), at which point the next query
compacts a new segment at the current root epoch and removes the old one under
keyed single-flight coordination, and each layer's next query moves its view
onto the new segment so no daemon keeps mapping a removed segment. A layer
whose sync, or whose chain's, is under way is searched through its lens for
that query. A segment that fails a check is built again when `vectors/` is
writable; when it cannot be built (a directory that cannot be written, a full
disk, another process building for more than 30 seconds) a layer that already
has a view keeps it, and a layer without one has the daemon hold its own
chunks as above and log why; chunks held that way belong to one layer and are
never served to another. `status --json` reports which (`vectorSource`). Every
session of the project then searches the one copy. The scores and the order are
the same as a read of the index gives; postings and locations are still read
per query. A session that answers in-process (`REM_GRAPH_NO_DAEMON=1`, or a
sandboxed CLI) maps an existing valid segment read-only when its pending root
delta stays within the cap (writing no files or lockfiles and holding nothing
in static caches), otherwise streams the index directly. Chunks of a file
whose content changed since they were cut are ignored until the next pass. `REM_GRAPH_SEMANTIC=0`, a missing or broken model,
or an index without chunks gives exactly the graph-only output. A session
served by a shared daemon sends the switch with each tool call (`_meta` key
`rem-graph/semanticOff`), so the session's own environment decides, not the
daemon's.

Each classified query appends one line to `<index dir>/routing.jsonl`
(`ts`, `route`, `tokens`, `nameRatio`, `seeds`). The prompt itself is never
written to this log. The file stays local, is never sent anywhere, and rotates to
`routing.jsonl.1` past 1 MiB. Upgrading does not scrub either file: older
records may still contain up to 200 characters of a prompt. Handle existing
logs according to your retention policy.

The blast-radius block that `explore` prints reports **measured** test coverage.
When no test file calls a root directly, rem-graph walks UP the caller graph
before saying anything — up to 3 hops (direct callers are hop 1), bounded by 64
caller lookups per root. The three outcomes, verbatim:

| Outcome                                | Suffix                                  |
| -------------------------------------- | --------------------------------------- |
| A test was reached through callers     | ``; tested via callers: `f1`, `f2` +N`` |
| Nothing found, budget survived         | `; no tests found within 3 caller hops` |
| Nothing found, lookup budget exhausted | `; no test calls this directly`         |

At most two test file names are shown; the `+N` tail counts the rest. The
traversal frontier itself is uncapped, so the display cap never hides a hop.
Neither not-found form carries a warning glyph any more: the note states what was
searched instead of implying the symbol is untested, which for anything reached
through a helper it usually was not.

**`rem_graph_node`** is symbol-first. Pass `symbol` (name, qualified name
including `Class#method` / `Class##priv`, `file#Symbol`, or exact node ID from
CLI `rem-graph search --json`) or `symbols` (an array of 1–10
names/`file#Symbol`/IDs in one call; mutually exclusive with `symbol` and
`line`; for cross-file sibling batching such as `PageA.tsx#PageA`,
`PageB.tsx#PageB`, omit top-level `file` because it intersects with every entry,
and pass `trail: false` when reading 3+ large bodies within the 24,000-character
batch cap). `includeCode` defaults to `true` (must be a boolean; pass
`includeCode: false` for location, signature, and trail only in symbol mode, or
for the symbol map / heading outline in file mode when no positive `offset`,
`limit`, `line`, or line selector is given). `file` pins overloaded definitions
for every name in the call using pin-first file resolution (exact root-relative
paths containing `/` resolve directly like file mode, while bare basenames and
non-exact suffixes match up to 4 files before falling back to B-Tree name seek;
an inline `file#Symbol` pin narrows that entry individually, without conflicting
with `#private` fields or Ruby/JSDoc `Class#method` / `Class##priv`); `line` pins single `symbol`
lookups (and in code file mode below, a positive `line` acts as a fallback
starting line when `offset` and a line-range selector are both omitted).
`rem_graph_callers`, `rem_graph_callees`, and `rem_graph_impact` accept the same
`Class#method` / `Class##priv` spelling. Overloaded lookups
are capped before reading disk or querying trails: a single `symbol` with more
than 10 definitions, or a batch entry with more than 3 definitions, returns a
compact location list (at most 12 rows plus a pin hint) instead of dumping
files. Batch `symbols` calls deduplicate by `node.id`, stream within a
24,000-character budget (stopping cleanly at target boundaries with a
footer listing any omitted targets, returning whole bodies when they all fit and
otherwise folding >120-line or >4.8 KB fresh bodies into numbered head + omission
marker + tail when batching 3+ targets, and
fitting any `### Business flows` footer within the same budget so client
harnesses keep responses inline; single `symbol` calls obey a 9,600-byte
inline cap with a closed fence and `file` + `offset`/`limit` continuation;
override per call via `maxChars`, per session via `REM_GRAPH_NODE_MAX_CHARS`, or
per project via `[node] max_output_chars` — `0` restores the 50,000-byte ceiling
and disables smart-folding), and compute staleness,
flow, and term labels only for nodes actually rendered. Each symbol's caller/callee trail is grouped by
file (`path: sym:line, …`), omits edges between symbols queried in the same
batch before applying the 8-entry cap, and can be suppressed with `trail: false`.
Containers (classes, interfaces) render a member outline whose footer suggests a
`symbols` follow-up instead of `Read`. When multiple symbols in a batch live in
the same drifted file, its current source is emitted once.

When given `file` alone (no `symbol`/`symbols`), `rem_graph_node` enters file
mode. Files up to `[node] large_file_lines` (default `200`, configured in
`.rem-graph/config.toml`) or calls with an explicit `limit`, `offset`, positive
`line`, or line-range selector return line-numbered source (`<n>\t<line>`) plus
dependents. Files longer than `large_file_lines` called without any range or
starting line return a symbol map with inclusive line ranges (`:start-end`) and
guidance to fetch specific symbols via `symbols` or a slice via
`offset`/`limit` (files with zero indexed symbols return the first
`large_file_lines` lines with a pagination note; an open `offset` or positive
`line` without `limit` is bounded to `large_file_lines`). In code file mode,
when `offset` is omitted and `file` carries no line selector, a positive `line`
(`>= 1`) supplies the starting line; non-positive `line` values (`<= 0`) are
ignored so they never bypass the large-file symbol map (Markdown file mode still
rejects `line`). Set `[node] large_file_lines = 0` in `.rem-graph/config.toml`
to disable the threshold and restore the legacy 2,000-line whole-file default.

An explicit `limit`, or a closed `path:start-end` range, returns at most
`[node] max_slice_lines` lines (default `200`). When that withholds lines, the
response ends with a note naming the clamp, the `offset` to continue from, and
up to three symbols (headings, for Markdown) to read by name. A name is offered
only when it starts in the withheld part, or is the callable or section cut in
two, and reading it stays within the ceiling (a type answers with its member
list); a source file changed since its last sync gets none. A slice also obeys
the active inline output ceiling (default 9,600 bytes total / up to 8,600 bytes
of numbered lines, or 45,000 bytes when `maxChars: 0` / `[node] max_output_chars = 0` /
`REM_GRAPH_NODE_MAX_CHARS=0`), with the same continuation note; a single line
longer than the byte limit is cut. A request that only overshoots the end of the
file is not clamped. `max_slice_lines = 0` removes the 200-line ceiling (up to
the 2,000-line cap) while keeping the active byte ceiling unless `max_output_chars = 0`
or `maxChars: 0` is also set (Markdown always keeps its byte bound); a value
that is not a non-negative integer makes the whole `[node]` section fall back to
its defaults with a warning. The line ceiling does not apply to calls without
`limit`, which `large_file_lines` governs.

Source symbol maps omit function and method signatures by default. Set
`fullSignatures: true` to include them (up to 120 characters). Single-line
`type_alias` declarations without a stored signature display their one-line
right-hand side (up to 120 characters, trailing `;` stripped) directly from
verified-fresh source; drifted files, multi-line aliases, and multi-statement
lines fail closed and omit the RHS. Reading a symbol still returns its source,
including call arguments. In a file with more than 20 symbols besides imports,
the map counts instead of listing the properties, fields and enum members
declared inside a type it does list; call `rem_graph_node` with that type's name
and the file to see them. The rows stop at 2,000 or 8,600 bytes by default (or
45,000 bytes when `[node] max_output_chars = 0` / `REM_GRAPH_NODE_MAX_CHARS=0`), and the map
then says how many are left and the line they start at. The dependents note
names up to four files in path order; a view starting past line 1 (`offset`, a
`path:start-end` selector, or a code-mode `line > 1` fallback) gives only their
count unless `symbolsOnly` or unbounded `includeCode: false` is set.

> **Breaking behavior & rollback:** `includeCode` now defaults to `true` (pass
> `includeCode: false` for metadata-only responses), trails group entries per
> file, and unbounded file-mode calls above 200 lines return a symbol map first.
> To restore unbounded whole-file reads up to 2,000 lines for a repository, set
> `[node] large_file_lines = 0` in `.rem-graph/config.toml`. Explicit `limit`
> values above 200 are clamped; `[node] max_slice_lines = 0` rolls that back.

File mode also accepts pasted editor/GitHub locations: `src/app.ts:42`,
`src/app.ts:42-80`, `src/app.ts#L42`, and `src/app.ts#L42-L80` (the final `L` is
optional). Resolution tries the literal indexed filename first; only a literal
miss may strip a valid positive selector. A single line supplies the default
`offset`; a closed range supplies the default inclusive `limit`. Explicit MCP
`offset` and `limit` fields override the suffix independently, so
`{"file":"src/app.ts:42-80","offset":5,"limit":2}` reads lines 5–6; starting-line
precedence in code file mode is `offset` > `path:start-end` selector > positive
`line` (`>= 1`) > `1`, so `line` never shifts an explicit path range. Invalid,
zero, reversed, overflowing, and ambiguous Windows-drive spellings stay literal.

**`rem_graph_callers`**, **`rem_graph_callees`**, and **`rem_graph_impact`** do
not silently merge unrelated same-named definitions. Results are grouped by
`(filePath, qualifiedName)`; same-definition overloads stay together, while two
apps that each define `handle` get separate sections/blast radii. Pass `file`
with an exact project-relative path or suffix to select one definition. A
non-matching filter is disclosed and falls back to all definitions instead of
returning a misleading empty result. Caller/callee limits apply per definition;
when a cap hides rows, the response reports `Showing N of M` and tells the host
to widen `limit` (up to 100). `rem_graph_callers` returns actual call,
reference, and instantiation sites and omits import-only files by default
(reporting an omitted count when non-zero); pass `includeImports: true` to list
import-only files in a separate `Import-only` subsection (or use
`rem_graph_impact` for full transitive dependents including imports).

**`rem_graph_impact`** returns the transitive incoming dependency set — every
symbol that would break if the queried symbol changed. Use it before a refactor
to understand the blast radius instead of walking callers manually.

**`rem_graph_check`** returns cycles as ordered lists of file paths. It's
additive: most projects have zero cycles; run it after a large dependency
restructuring to confirm no new cycles were introduced.

In a project that declares terms or flows, **`rem_graph_status`** also gives one
summary line for each (see
[`status`](cli.md#rem-graph-status--terms-and-flows)).

**`rem_graph_status`** appends a `Pending sync` section when the current source
scope differs from the persisted file inventory. It sees committed-but-unindexed
work as well as working-tree and non-Git changes, applies the same project scope
and content-hash gates as whole-tree sync, and lists each added/modified/removed
path. The check is read-only and holds the engine's existing shared index lease.
In a git work tree it takes the same git fast path as `rem-graph status`, and it
falls back to the full inventory under the same conditions.

**`rem_graph_export`** dumps the complete graph as NetworkX node-link JSON.
Useful for external visualization tools, custom analysis scripts, or feeding an
LLM a high-level structural summary of the entire codebase.

---

## Error Channels

Two distinct error channels:

- **Unknown tool name** — JSON-RPC error `-32602` (invalid params).
- **Missing or invalid required argument** — tool result with
  `{content: ..., isError: true}` and `Error: <message>` body.

---

## Daemon & live watch

When the project is indexed (`.rem-graph/` exists), `serve --mcp` does not run
inline. Instead it spawns — or attaches to — a single shared detached daemon
process per project. Multiple agent clients (e.g. Claude Code + Cursor open
simultaneously) all attach to the same daemon, so the index is loaded and
maintained once.

Every such session keeps its own stdio transport and answers the protocol
itself, as a direct server does; only its `tools/call` requests are offered to
the daemon of the project each one addresses. A request therefore never depends on the
daemon staying alive: if the daemon is killed, crashes or is replaced, the
session answers the call in its own process.

The daemon runs a file watcher (`rem-graph-watch`) that live-reindexes changed
files. Events are debounced (default ~2 s; tunable via
`REM_GRAPH_WATCH_DEBOUNCE_MS`) so a burst of saves triggers one incremental
rebuild rather than many. A burst of more than 500 paths, or any sign that the
OS dropped events, runs one full project reconcile instead (see
[`cli.md`](cli.md#live-file-watch)). The watcher is auto-disabled on WSL2 `/mnt/` drives
where recursive watch is too slow; set `REM_GRAPH_FORCE_WATCH=1` to override.
The selected index root's `config.toml` and `rem-graph.json`, the project root
`.gitignore`, and `.git/info/exclude` are live control files: their events bypass ordinary
include/exclude filtering, reload the running scope, reconcile OS watch targets,
and trigger one full scan that supersedes queued path deltas. Invalid TOML keeps
the last valid scope and is reported; malformed JSON keeps the existing tolerant
empty-override semantics. Every later incremental sync re-checks the current
scope, preventing stale events from re-admitting excluded files.
Ranking-only `deprioritize` rules are loaded separately from watcher scope.
Each request-scoped engine loads the addressed project's JSON rules followed by
its authoritative TOML rules, so a long-lived stdio or HTTP process observes
edits on its next search/explore request without changing the graph.

In an index with child layers ([`cli.md`](cli.md#region-daemons)) the daemon
is the one of the worktree's region, not of the worktree: a session's call goes
to the daemon of the region its worktree's branch is in, and that daemon
answers it from the worktree's own layer. The daemon checks every call's
worktree (and `projectPath`) against its store and region and refuses one it
does not serve with JSON-RPC error `-32010`, `data.rem-graph` `wrongRegion`
(the worktree's branch is in another region; `data` names the branch and the
region) or `notServed`, so no answer comes from another layer. After `git
switch` to a branch of another region mid-session, the session's next call
is refused with `wrongRegion`, looked up again and sent to the right daemon,
up to three times before the session answers the call itself from the
worktree's layer. An answer from a child layer whose last sync found that
re-anchoring would shrink it ends with a note to run `rem-graph sync
--reanchor` in that worktree; the answer is right either way.

A tool call does not wait for an incremental sync, the watcher's or a
`rem-graph sync` beside it. It answers from the index as it was before that
sync, and from the sync's result once the sync has folded it in; a call that
arrives during that fold waits for it. Source read for an answer is checked
for [drift](#stale-index-warning) as before, so a file edited since the index a
call reads ships whole or not at all. A full rebuild or a migration still makes
calls wait, up to the read lease timeout.

Exactly one process owns background writes for each indexed project. Besides the
short-lived `index.lock` leases taken by individual mutations, the daemon holds an
OS kernel exclusive lock on `.rem-graph/writer.pid` for its whole watcher/catch-up
lifetime. The file's JSON is diagnostic; process death releases the kernel lock
without trusting PID reuse or deleting/recreating the authority path. A
foreground stdio process, whether it started the daemon or found it running,
answers the handshake directly and starts no second watcher. It retains a
passive connection to the daemon, so the daemon keeps live sync running for as long as the session is
open instead of idle-exiting under it; if that connection is lost, the session
starts or re-attaches a daemon with backoff (`REM_GRAPH_DAEMON_RETRY_MS`, see
[`cli.md`](cli.md#detached-daemon-lifecycle)). That session keeps its own stdio
transport and answers `initialize` and `tools/list` itself for its whole life,
but while a daemon answers, each `tools/call` is sent to the daemon of the project
it addresses over a session of its own, so a project's embeddings are held by one
process however many sessions ask about it. A call whose `projectPath` selects
another project goes to that project's daemon, still without semantic seeding for
`explore` (the explicit-project rules below). `[daemon] share_queries = false` in
a project's config keeps calls about it in the session
([`cli.md`](cli.md#daemon-settings-daemon)).
A call is answered in the foreground process instead, with the same result,
whenever the daemon cannot take it: it is not up yet, it does not greet within
250 ms, it is another build, or the connection breaks or returns a JSON-RPC
error mid-call. A connection kept from an earlier call that turns out to be dead
is first replaced once, so a daemon restarted since then still serves the call. After a failed attach the session answers by itself for one
second before trying the daemon again. A daemon left running by an older
release is drained and replaced by one from the session's own install; a newer or
unresponsive one is left alone, and the session then serves reads without
auto-sync and says so on stderr. A session also exits once the process that
started it does, even if its stdin is still open (Unix). When `REM_GRAPH_NO_DAEMON=1` is used, the foreground
process owns this writer lock; a second direct server for the same project exits
with actionable guidance. Read-only/no-default sessions take no writer lock.
When the resolved root is exactly `$HOME` or the filesystem root (`/`), the
server first disables the daemon, the file watcher, AND catch-up sync — not just
the watcher. This happens when an IDE or agent (e.g. Kiro) launches
`rem-graph serve --mcp` with no `--path` and its CWD is the home directory;
without the guard, the server would spawn a daemon that indexes the entire home
tree and peg a CPU at 99%. In this initial safe mode the server still answers the
handshake, but it will not start background services against `$HOME`. If the
client advertises MCP roots support, the server sends `roots/list`, adopts the
first indexed root from the client's response, starts or attaches to that root's
shared project daemon, then serves the current stdio session as a session of
that project.
That lets a single global config recover the real project even when the launch
CWD was home, without hardcoding `--path`. An `initialize` is answered with the
protocol version a direct session would negotiate. A client on MCP 2026-07-28
opens with `server/discover` instead and names its protocol version in each
request's `_meta`; such a session is answered throughout by the handler a direct
session uses, still with no background services for the broad root. That
lifecycle has no roots, so the session never adopts the client's workspace: its
tools list `projectPath` as required, and a call that passes one still gets that
project's shared daemon and watcher (see below). `REM_GRAPH_FORCE_WATCH` does **not**
override this guard (it only overrides the WSL2 `/mnt/` disable). A real project
nested under `$HOME` (e.g. `~/projects/myapp`) is unaffected and gets the full
daemon, watcher, and catch-up. To guarantee per-project services for clients that
do not support roots, pin the root via `--path <project>` in the client's MCP
config args (e.g. a workspace-level `.kiro/settings/mcp.json`), or open the
project folder as the working directory.

For a normal unindexed workspace container, stdio startup has one additional
safe path before entering no-default mode: if the launch directory has a
workspace manifest or `.git`, RemGraph scans downward to depth 4, inspects at
most 64 indexed candidates and 10,000 directory entries in all (with a 500 ms
backstop for slow filesystems), skips dot/heavy/build/vendor/venv/cache/temp
directories, and stops below an indexed child. Exactly one candidate is adopted
and gets the full daemon/watcher/catch-up lifecycle. Zero or multiple candidates
are never guessed, and a scan that stops at its entry budget or backstop adopts
nothing, because it cannot know the candidate it found is the only one. This
scan is forbidden at `$HOME` and filesystem roots. `serve --mcp` runs it once
before it chooses direct or daemon mode, and the MCP server runs its own on the
first `tools/list` or tool call rather than before answering `initialize`, so a
large launch directory delays the handshake by at most the backstop.

Multiple indexed children do not need duplicate MCP registrations. On the first
tool call that supplies an explicit `projectPath`, RemGraph starts or attaches
that **existing** project's shared daemon, retains one connection for the MCP
session, and waits for a whole-project catch-up before executing the tool. That
catch-up routes through the attached daemon's coalesced sync queue (streaming
with 1 s heartbeats / 15 s liveness timeout so concurrent `projectPath` calls
and an active watcher do not contend on a 30 s `sync.lock` timeout), falling
back to a direct sync only when an older daemon does not support streaming
control sync. Later
saves are handled by that daemon's single watcher. A second MCP session reuses
the same daemon; closing either session drops only its retained connection, so
the other keeps live sync active. Each session retains at most 32 explicit
projects. A retained service is re-checked on every call: if its daemon has
exited, or the project's index was removed or re-created since the service
attached, the stale connection is released and the next call attaches and
catches up again instead of answering without live synchronization. This never
creates an index, selects a default, or eagerly watches all discovered
children. `REM_GRAPH_NO_DAEMON=1` explicitly opts out of this lazy daemon-backed
lifecycle; `--no-watch` still permits the first catch-up but disables later
file watching. Streamable HTTP global/no-path mode does not adopt a cwd child;
because HTTP requests carry no session, one explicit-project service broker is
shared by the whole server process, so the 32-project bound and the retained
connections last until the server exits.

---

## Project resolution

`tools/list` **always** returns the default tool surface (5 core tools, plus
`flow` when the default project declares at least one flow, or the
`REM_GRAPH_MCP_TOOLS` allowlist). What changes depending on whether a default
project was resolved is which tool parameters are required:

- **`projectPath` optional** — the server resolved a default project. Tools just
  work with no per-call path argument.
- **`projectPath` required** — no default project was resolved. Tools are still
  listed, but the schema marks `projectPath` required on every tool so the
  agent knows to supply it per call. You can also pin a single project with
  `-p`/`--path` instead.

The stdio server resolves a default project from these sources:

1. **`--path` flag** — explicit pin; always wins.
2. **find-up from cwd** — ascends from the working directory to the nearest
   `.rem-graph/` index root. A cwd at or inside an indexed project resolves it
   here, and `projectPath` is optional.
3. **bounded workspace child scan** — if find-up yields nothing and the launch
   directory contains `.git` or a workspace manifest, scan at most four levels,
   64 candidates and 10,000 entries. Exactly one indexed child of a complete
   scan is adopted; multiple candidates are sorted and reported, never selected,
   and a scan cut short adopts nothing. HOME and filesystem roots are not
   scanned.
4. **MCP `initialize` handshake** — if startup resolution yields nothing, the server reads
   the `initialize` message sent by the client and adopts the workspace it
   advertises (`rootUri`, `rootPath`, or `workspaceFolders[0].uri`) — provided
   that path is already indexed. If the client does not include those fields but
   advertises `capabilities.roots`, the server sends a `roots/list` request and
   adopts the first indexed root from the response.

If all sources yield nothing, the server serves the full tool list with
`projectPath` marked required. This is the case for roots-less clients that use
a fixed launch directory not inside any project — for example, 通义灵码/Lingma
configured with a single global MCP entry whose working directory is the home
directory. In that scenario the tools are listed and the agent can still call
them by passing an explicit `projectPath`; for single-project setups, pinning
`-p /path/to/project` in the MCP config args is the simpler alternative.

With no default, a tool call that omits `projectPath` returns normal
success-shaped text explaining the remedies. If the child scan found several
indexes, that text and stderr list the sorted candidates. A caller-supplied
absolute `projectPath` is authoritative and bypasses the ambiguity; an explicit
path that does not resolve remains an `isError` tool result. The cheap upward
probe runs again on relevant requests, while the downward scan is throttled to
once per five seconds so a project initialized after server startup can be
adopted without walking the workspace on every call.

For an explicit path that **does** resolve to an existing index, the first call
is also the live-service boundary: it waits for catch-up and retains that
project's shared daemon/watcher as described above. Query routing therefore does
not imply default selection, while synchronization no longer depends on having a
default project.

> **Note:** the home-directory / filesystem-root guard (see [Daemon & live watch]
> above) also skips the normal watcher and catch-up sync **against those broad
> roots**. A real indexed project nested under `$HOME` (e.g.
> `~/projects/myapp`) is unaffected: find-up/default adoption or an explicit
> `projectPath` gives that project its own daemon and watcher.

The daemon exits automatically after all clients disconnect and an idle timeout
elapses; while a sync is running it waits for the sync, up to
`REM_GRAPH_DAEMON_MAX_IDLE_MS`. It also exits to release memory once its footprint stays over the
project's limit, and sessions start the next one. Logs are appended to
`.rem-graph/daemons/root.log` (a buffer region's daemon: `.rem-graph/daemons/<k>.log`), whose old entries are removed; both are set in
[`[daemon]`](cli.md#daemon-settings-daemon). A stale lock (e.g. after
a crash) can be cleared with `rem-graph unlock`.

On Unix, the detached daemon calls `setsid` to become a session leader, so when
the session that spawned it exits the daemon is reparented to `init`
and reaped automatically — no `<defunct>` zombie appears in the process table.
The daemon exits when its real host (the IDE or agent running `serve --mcp`)
dies, detected via `host_pid` liveness; raw parent-pid divergence is not used
for this check because a deliberately daemonized process legitimately reparents
to `init`.

To disable the daemon entirely and run the MCP server in the foreground, set
`REM_GRAPH_NO_DAEMON=1`. Run only one such writer per indexed project; additional
clients should leave daemon mode enabled and use the shared process. For the
full set of env-var knobs — timeouts, sweep intervals, watch settings — see
[`docs/cli.md`](cli.md).

---

## Claude prompt-hook (confidence-tiered gate)

`rem-graph install --prompt-hook` writes a Claude Code `UserPromptSubmit` hook
that pipes each user prompt into `rem-graph prompt-hook` on stdin. Claude sends a
JSON payload — `{prompt, cwd}` (the `"prompt"`/`"cwd"` object) — so the hook reads
`.prompt` as the query and resolves the project from `.cwd` (falling back to
`--path`, then the process cwd). A raw-string argument or raw-string stdin still
works for direct invocation (`rem-graph prompt-hook "how does X work"`).

The hook is a **three-tier confidence gate** — it decides not just _whether_ to
inject context but _how much_:

- **Structural question or named symbol → full context.** A structural /
  flow / impact / "where-how" question in any of ~29 covered languages (across
  Latin, Cyrillic, Greek, CJK, Hangul, Arabic, Hebrew, Thai, and Devanagari
  scripts), OR a code-shaped token (`getUserId`, `get_user`, `Counter()`,
  `user.login`) that is verified as a real symbol in the index, runs
  `rem_graph_explore` and injects its output (capped at 9,000 UTF-8 bytes,
  leaving wrapper headroom under Claude Code's 10,000-byte inline limit). The
  call passes no explicit `mode` unless `REM_GRAPH_EXPLORE_MODE` is set, so it
  follows `REM_GRAPH_EXPLORE_MODE` → `[explore] default_mode` → `skeleton` by
  default.
- **Plain words matching indexed symbols → short hint.** When the prompt has no
  structural keyword or verified token but its prose words match indexed
  symbol-name segments (e.g. `checkout state machine` → `CheckoutStateMachine`),
  the hook injects a short **pointer** naming the matching symbols and letting the
  agent write the explore query itself — it never runs explore, so a fuzzy match
  can't flood the prompt with the wrong feature's source.
- **Everything else → silent.** Ordinary prose (`please fix this typo`) is a
  zero-cost **silent no-op** — nothing is printed.

The gate is a pure, deterministic function of the prompt plus the current
indexed node-name set: the plain-words tier is derived at query time from the
existing symbol names (no extra table, no schema change), and there is **no
telemetry or tracking of any kind**. Set `REM_GRAPH_NO_PROMPT_HOOK=1` (or
`REM_GRAPH_PROMPT_HOOK=0`) to disable the hook without editing the config. Every
failure path — kill-switch, non-matching prompt, no index, engine error — exits 0
with no output; the hook is degradable by contract and never breaks the prompt.
Host-generated task completions and subagent hand-backs are also discarded
before classification when the whole prompt is a `<task-notification>` or an
`<agent-message …>` envelope; the same text inside a real user discussion does
not match that anchored gate.

---

## Stale Index Warning

The index typically lags file writes by ~1 second when the daemon is running. In
that window a file's stored line ranges can point at the wrong bytes, so every
tool that emits source first checks the file it is about to read.

### What counts as drift

A referenced file is compared against its stored record before its text is used.
Freshness is fail-closed: **proven fresh** is an earned state, not the default:

1. **The file record loads and size + millisecond mtime match** → proven fresh,
   no hashing. This is the same fast path `rem-graph sync` uses.
2. **Stat mismatch** → the file's sha256 content hash is computed and compared.
   A matching indexed hash also proves freshness; a hash mismatch is possibly
   drifted.

Every outcome that cannot prove either condition is **possibly drifted**: the
file record is absent or unreadable, the source read fails, or an oversized file
has a stat mismatch. Oversized files are never read or hashed, so only their
size + millisecond mtime fast path can prove freshness.

So a `touch`, or a rewrite that produces identical bytes, is not drift — the
hash check absorbs it. The probe is memoized per tool call, so one `explore` never
stats the same file twice.

### A drifted file ships whole or not at all

Stored line numbers are unsafe once the bytes moved, so rem-graph will not slice a
drifted file at them. Instead:

- **`rem_graph_node`** on a symbol in a drifted file emits the file's full
  **current** source when it fits under the 2000-line whole-file cap
  (`FILE_MODE_MAX_LINES`, the same ceiling normal file mode uses). Over the cap,
  the body is omitted with a notice; the location and signature are still shown,
  flagged as possibly shifted.
- **`rem_graph_explore`** in full mode flags a drifted file and disables adaptive,
  skeleton, and cluster slicing for it. Whole-file rendering is correct by
  construction, so a small file still comes back in full; a large one is omitted
  rather than sliced. In skeleton mode the file keeps its symbol names and kinds
  and loses its signatures and line ranges.

Byte size stays gated separately by `indexing.max_file_size` (1 MiB default) —
a file over that limit was never extracted, so its text is not served either way.

### The banner

A response is prefixed with:

```
⚠️ Some files referenced below were edited since the last index sync — their rem-graph entries may be stale:
  - path/to/file.rs
For accurate content of those specific files, Read them directly. The rest of this response is fresh.
```

only when that response actually serves or cites current bytes from a
possibly-drifted file. An unreadable or oversized file whose content is omitted
is still not treated as fresh, but it does **not** fabricate a banner entry for
bytes the response never exposed. A response with no cited possibly-drifted bytes
gets **no** banner, which is what makes "trust everything not listed" a real
guarantee rather than an assumption — the agent instructions had described this
banner before anything produced it. Run `rem-graph sync`, or wait for the watcher,
if you see it on a hot codebase; ordinary drift does not require a full rebuild.

### Auto-sync health

When the server runs the project's live watcher in-process, every answer also
reports its health, since edits the index never heard about cannot reach the
per-file banner above:

- **RECOVERING** — a full reconcile is owed and has not committed yet, and the
  banner names why. Either another process held the index past the sync's
  contention budget (a long foreground `index`), in which case the reconcile is
  retried every 30 s, or the watcher saw a sign that file events were lost (an
  overflowed or dropped event stream, an event without a path, a burst of more
  than 500 paths, or, on Windows, drift its sentinel found), in which case it
  runs right away. Watching
  continues and changes are still collected; until the reconcile commits each
  response starts with `⚠️ RemGraph auto-sync is RECOVERING …`.
- **DISABLED** — watching stopped (watch resources exhausted, or syncs failing
  persistently). Responses start with `⚠️ RemGraph auto-sync is DISABLED …` and
  the reason; run `rem-graph sync` and restart the server.

In either state `rem_graph_search`, `rem_graph_callers`, `rem_graph_callees`
and `rem_graph_impact` check every indexed file they would name against disk,
and when one changed or disappeared since its last sync they name those files
instead of answering from the frozen graph. `rem_graph_status` reports the
state as `Auto-sync:`.
