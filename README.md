<div align="center">

<img src="docs/site/public/rem-graph-logo.svg" width="52" height="52" alt="RemGraph" />

# RemGraph

**Deterministic codebase intelligence in milliseconds — across every branch, in your team's own words.**

[![CI](https://github.com/HungNguyenThac/rem-graph/actions/workflows/ci.yml/badge.svg)](https://github.com/HungNguyenThac/rem-graph/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/HungNguyenThac/rem-graph)](https://github.com/HungNguyenThac/rem-graph/releases)
[![Codecov](https://codecov.io/gh/HungNguyenThac/rem-graph/branch/main/graph/badge.svg)](https://codecov.io/gh/HungNguyenThac/rem-graph)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE-MIT)

[English](README.md) · [简体中文](docs/readme/README.zh-CN.md) · [Tiếng Việt](docs/readme/README.vi.md)

[Why RemGraph](#why-remgraph) · [Layer-Lens](#layer-lens-one-shared-index-for-every-branch-and-agent) · [Benchmarks](#benchmarks) · [Install](#install) · [Quickstart](#quickstart) · [MCP](#mcp) · [Docs](#documentation)

</div>

RemGraph compiles Tree-sitter AST extraction, SQLite/FTS5 search, deterministic graph traversal, a
32 MB offline static embedding model, CLI, and MCP server into a single native Rust binary. Zero
LLM calls, zero API keys, and nothing leaves your machine.

| **9 ms** p50                                   | **8.1 s · 3.0 MiB**                              | **17% → 96%**                                | **70–525 MiB**                                  |
| :--------------------------------------------- | :----------------------------------------------- | :------------------------------------------- | :---------------------------------------------- |
| `callers` & `impact` latency (**245×** faster) | Isolated `git worktree` layer (**980×** smaller) | `explore` hit rate on team phrases (`terms`) | Incremental `sync` peak RAM (**10×–80×** lower) |

> [!TIP]
> **Turn `main` into a live intelligence hub for every agent on your team.**
> With [**Layer-Lens**](#layer-lens-one-shared-index-for-every-branch-and-agent) and the shared
> daemon on `main`, review, planning, and documentation agents query a clean codebase graph in
> **9 ms**, while parallel coding agents spin up isolated worktree layers in **8.1 s / 3.0 MiB**
> without duplicating gigabytes or disturbing `main`.

---

## Why RemGraph

Coding agents burn context windows grepping large repositories, miss product vocabulary, lose track
of async boundaries, and stall laptops when parallel `git worktree` sessions duplicate heavy
indexes. RemGraph turns your source tree into one persistent local knowledge graph — symbols as
nodes, calls/imports/inheritance/types as edges — and layers four practical systems on top:

| Pillar                                                                    | What it unlocks                                                                                                                                                        |
| :------------------------------------------------------------------------ | :--------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [**Layer-Lens**](#layer-lens-one-shared-index-for-every-branch-and-agent) | One shared SQLite index + mmap vector segment on `main`, powering system agents and **8.1 s / 3.0 MiB** isolated child layers per git worktree.                        |
| [**Terms**](#terms-bridge-your-teams-words-to-code-names)                 | One-line domain vocabulary mapping (multilingual, diacritic-tolerant) that lifts `explore` hit rate from **17% → 96%** on declared team phrases.                       |
| [**Flows**](#flows-keep-every-change-inside-the-real-business-pipeline)   | Declared end-to-end business behaviors with anti-duplication `note` guardrails, diff-aware `flows touched`, and CI validation (**55 / 55** production flows resolved). |
| [**Shared daemon**](#shared-daemon-tuned-for-multi-agent-laptops)         | One warm local process with hot-reloaded `share_queries`, `memory_limit_mb`, and `log_retention_days`, syncing in **70–525 MiB** RAM with safe in-process fallback.    |
| **Hybrid Graph + 32 MB Static Embeddings**                                | Deterministic **8–9 ms** callers/impact traversal paired with CPU-only `potion-code-16M-v2` semantic search (**58%** name / **63%** file plain-English recall).        |

Everything ships in one native Rust binary with bundled SQLite, **38** language/template IDs, and
native stdio/HTTP MCP for **15+** coding agents.

---

## Layer-Lens: one shared index for every branch and agent

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/site/public/rem-graph-layer-lens-dark.webp" />
  <img src="docs/site/public/rem-graph-layer-lens-light.webp" width="940" alt="Layer-Lens architecture: the main daemon serves a clean snapshot while worktrees use isolated layers of one shared index." />
</picture>
</div>

Parallel development with `git worktree` breaks per-folder code indexes. **Layer-Lens** solves this
at the storage layer: one physical SQLite store and one memory-mapped vector segment live under
`main`, while each worktree opens a lightweight, branch-isolated **lens** onto that shared index.

```text
main                   ── root layer: clean snapshot served by the main daemon
 └─ buffer/<feature>   ── shared feature layer, pinned to main's epoch
     └─ ticket/<f>/1   ── delta layer: stores only rows this branch changes (+3.0 MiB)
```

### How it works

1. **Single physical MVCC store:** Versioned base tables (`l_nodes`, `l_edges`, `l_files`,
   `l_chunks`, …) carry `rid`, `layer`, `born`, and `died` columns paired with `hidden` tombstones
   and `layer_lens` ancestor pins. Child layers persist _only_ their branch deltas.
2. **Per-connection SQLite lens, zero query rewrite:** Opening any worktree materializes temporary
   exclusion tables, plain-named views (`nodes`, `edges`, `files`, `chunks`), and `INSTEAD OF`
   triggers. Every CLI command, MCP tool, and graph query runs unchanged at **10 ms** p50.
3. **Shared memory-mapped vector segment:** One 64-byte-aligned file
   (`vectors/root-<epoch>-<rev>.seg`) is shared across `main` and every pinned child via epoch
   masking — embeddings are never duplicated per worktree.
4. **Clean-root protection & safe pinning:** While child layers exist, the root syncs only from a
   clean `main` worktree so uncommitted edits never leak downward, while read queries keep serving
   uninterrupted. After rebasing, run `rem-graph sync --reanchor` or set
   `[layers] reanchor = "auto"`.

### Agent workflows

- **Risk & impact verification on `main`:** Review agents run `callers`, `impact`, and `flows`
  against the clean `main` daemon in **9 ms** to audit blast radius and flag breaking changes before
  a PR opens.
- **Grounded ticket & spec authoring on `main`:** Planning agents combine `explore`, `terms`, and
  `flows` to attach exact files, symbols to extend, impacted flows, and `note` constraints from day
  one.
- **Living architecture docs on `main`:** Documentation agents continuously refresh module maps and
  onboarding guides directly from the deterministic graph instead of letting wikis rot.
- **Concurrent multi-agent ticket delivery:** Spin up 5–10 isolated `ticket/<feature>/<id>` layers
  in **8.1 s / 3.0 MiB** each — full `main` visibility plus branch edits, strictly isolated from
  siblings and `main`.

### Separate full index vs. Layer-Lens (20-file ticket on a 39,451-file monorepo)

| Metric                                | Separate full index | Layer of the shared index | Advantage                         |
| :------------------------------------ | ------------------: | ------------------------: | :-------------------------------- |
| Time to create                        |               261 s |                 **8.1 s** | **32× faster**                    |
| Extra disk space                      |           2,949 MiB |               **3.0 MiB** | **980× smaller**                  |
| Peak memory to create                 |             1.4 GiB |               **391 MiB** | **3.6× lower RAM**                |
| `callers` query latency (p50)         |               10 ms |                 **10 ms** | Zero view overhead                |
| Branch isolation & parent inheritance |                   – |                   **Yes** | Full fidelity, hidden from `main` |

```bash
rem-graph init ~/src/app                                  # root index & main daemon on main
git -C ~/src/app worktree add ../app-t1 -b ticket/f/1
rem-graph init ~/src/app-t1 --parent ~/src/app            # attach child layer in ~8 s / 3 MiB
rem-graph layers ~/src/app                                # inspect branches, parents, pins & state
rem-graph sync --reanchor ~/src/app-t1                    # move the pin forward after a rebase
```

Schema contracts: [`docs/data-model.md`](docs/data-model.md#layered-storage) · Command flags:
[`docs/cli.md`](docs/cli.md#rem-graph-init---parent--child-layers-of-one-index).

---

## Terms: bridge your team's words to code names

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/site/public/rem-graph-terms-dark.webp" />
  <img src="docs/site/public/rem-graph-terms-light.webp" width="940" alt="Terms maps team vocabulary to code identifiers for explore and semantic queries." />
</picture>
</div>

Specs, Slack threads, and tickets say `"sign up"`, `"payment slip"`, or `"enroll a student"`, while
code says `EnrollmentService.enroll` and `ReceiptService`. A **term** maps your team's vocabulary
to real symbols in one JSON entry so `explore` and `semantic` land on the right code immediately:

`.rem-graph/terms.json`

```json
{
  "terms": {
    "sign up": ["EnrollmentController.create"],
    "enroll a student": ["EnrollmentController.create"],
    "pupil": ["StudentService", "enrollStudent"],
    "payment slip": "ReceiptService"
  }
}
```

| Real-project query set (84 terms, 328 queries)   | RemGraph (no terms) | RemGraph (with terms) | sunerpy |
| :----------------------------------------------- | ------------------: | --------------------: | ------: |
| Declared team phrases (`explore`)                |                 17% |               **96%** |     10% |
| Declared team phrases (`semantic` top 5)         |                  4% |               **71%** |       – |
| Held-out flow phrases without a term (`explore`) |             **24%** |               **24%** |      7% |

- **Reading the benchmark:** The 17% → 96% lift was measured on phrases mapped by the benchmark
  author, illustrating the mechanism rather than arbitrary unmapped queries. Terms expand search
  queries with code names; a flow's `phrases` control flow display rather than search recall.
- **Multilingual & diacritic-tolerant:** With `[terms] ignore_diacritics = true`, `cafe` matches
  `café`. Matching operates on whole words (it does not segment unspaced Chinese or Japanese text).
- **Self-compounding with CI protection:** The embedded [agent skill](skills/rem-graph/SKILL.md)
  guides agents to record newly discovered pairs, while `rem-graph terms check -p .` fails CI if a
  mapped symbol is renamed or deleted (`rem-graph terms guide` for conventions).

---

## Flows: keep every change inside the real business pipeline

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/site/public/rem-graph-flows-dark.webp" />
  <img src="docs/site/public/rem-graph-flows-light.webp" width="940" alt="Student enrollment flow from the controller through service logic and an event handler to the UI and end-to-end test." />
</picture>
</div>

Static call graphs stop at runtime boundaries — event buses, queues, DI interfaces, UI screens, and
e2e tests. A **flow** declares those connected landmarks once with explicit `note` guardrails right
where contributors or coding agents might otherwise build a parallel path:

`.rem-graph/flows/student-enrollment.json`

```json
{
  "id": "student-enrollment",
  "title": "Student enrollment",
  "description": "A student picks a course; the seat is checked, saved, announced.",
  "phrases": ["enroll a student", "sign up"],
  "steps": [
    { "role": "entry", "symbol": "EnrollmentController.create" },
    {
      "role": "logic",
      "symbol": "EnrollmentService.enroll",
      "note": "New enrollment kinds go here, not in a new service."
    },
    {
      "role": "event",
      "symbol": "EnrollmentCreatedHandler.handle",
      "via": "event enrollment.created"
    },
    { "role": "test", "file": "test/enrollment.e2e-spec.ts" }
  ]
}
```

- **Guardrails surfaced at query time:** Matching a multi-word phrase puts flow steps, `note`, and
  `via` at the top of `explore` (single-word matches name the flow at the end); `node` and `impact`
  display step badges, and `flows show <id>` / `rem_graph_flow` inspect the full declaration.
- **Diff-aware change review:** `rem-graph flows touched -p .` flags declared flows affected by
  changed files; pair with `impact` to catch indirect graph dependents before choosing tests.
- **CI-verified living specs:** Scaffold flows from any entry symbol with `rem-graph flows draft`,
  review conventions with `rem-graph flows guide`, and enforce zero drift in CI with
  `rem-graph flows check -p .` (**55 / 55** production flows resolved cleanly on the reference
  monorepo).

---

## Shared daemon: tuned for multi-agent laptops

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/site/public/rem-graph-daemon-dark.webp" />
  <img src="docs/site/public/rem-graph-daemon-light.webp" width="940" alt="RemGraph Shared Daemon architecture: multiple MCP clients, IDEs, and CLI sessions sharing one warm local daemon configured via hot-reloaded share_queries, memory_limit_mb, and log_retention_days with zero-downtime in-process fallback." />
</picture>
</div>

Instead of locking an embedded database to a single client, RemGraph runs **one shared local
daemon** per index (or per region in a layered store), coordinating live file watching, incremental
sync (**0.65 s** no-op, **1.9 s** single-file edit, **70–525 MiB** peak RAM), warm query caches,
and the 32 MB embedding table under one OS-locked writer.

Three hot-reloaded settings in `config.toml` apply immediately without restarting:

```toml
[daemon]
share_queries = true      # route all MCP sessions to one warm daemon; false: each session reads directly
memory_limit_mb = 1536    # exit cleanly to return RAM once footprint exceeds this limit; 0 disables
log_retention_days = 7    # prune daemon.log entries older than N days automatically; 0 keeps all
```

- **Multi-IDE & multi-agent concurrency (`share_queries`):** Keep Claude Code, Cursor, Zed, Codex,
  and terminal CLI connected simultaneously while loading caches and embeddings only once in RAM.
- **All-day laptop stability (`memory_limit_mb`):** Heavy pulls or rebases never pin gigabytes
  indefinitely — when footprint crosses the threshold, the daemon exits cleanly to release RAM
  while active MCP sessions answer reads in-process with **zero dropped tool calls**.
- **Unattended `main` hubs (`log_retention_days`):** Run your `main` daemon for weeks while
  `daemon.log` prunes itself at startup and every 24 hours.

For stateless CI jobs, set `REM_GRAPH_NO_DAEMON=1`. Clear a stale lock after an abrupt crash safely
with `rem-graph unlock .`.

---

## Benchmarks

Evaluated on the same **39,451-file** production monorepo (**20,039** indexed source files, **362K**
nodes, **1.08M** edges) against two open-source Rust code-graph tools:

| Capability                                | **RemGraph**                                                       | **[sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust)** | **[Jakedismo/codegraph-rust](https://github.com/Jakedismo/codegraph-rust)** |
| :---------------------------------------- | :----------------------------------------------------------------- | :---------------------------------------------------------------------- | :-------------------------------------------------------------------------- |
| Architecture                              | Deterministic graph + 32 MB static embeddings + layered storage    | Deterministic graph, no semantic model                                  | SurrealDB graph + embeddings + LLM agents                                   |
| External LLM / API required               | **No** (100% local, CPU-only)                                      | No                                                                      | Yes (Ollama, OpenAI, Anthropic, …)                                          |
| Concurrent multi-agent access             | **Yes** (shared warm daemon + WAL + fallback)                      | Single-process CLI / separate readers                                   | Single-client embedded lock                                                 |
| Multi-worktree index (`layer-lens`)       | **Yes** (**8.1 s · 3.0 MiB** per ticket; clean `main` hub)         | No (full copy per worktree)                                             | No                                                                          |
| `callers` / `impact` latency (p50 / p95)  | **9 ms / 23–26 ms** (**245× faster**)                              | 2.2 s / 25.6 s                                                          | Non-deterministic (LLM-bound)                                               |
| `search` / `node` / `callees` (p50)       | **8–9 ms** (**25× faster**)                                        | 215 ms                                                                  | –                                                                           |
| `explore` latency (p50)                   | **239 ms** (`72 ms` locate)                                        | 1.8 s                                                                   | –                                                                           |
| Plain-English locate (name / file recall) | **58% / 63%** (**82%** hits ≥1 target file)                        | 7% / 4% (5% hit)                                                        | Requires LLM provider                                                       |
| Project vocabulary (`terms`)              | **Yes** (**17% → 96%** on declared phrases)                        | No (10%)                                                                | No                                                                          |
| Business flows (`flows`)                  | **Yes** (`touched`, `check`, `draft`; 55/55 verified)              | No                                                                      | No                                                                          |
| Incremental `sync` (no-op / 1 / 50 files) | **0.65 s / 1.9 s / 12.9 s**                                        | 3.3 s / 7.7 s / 28.7 s                                                  | –                                                                           |
| Peak RAM while syncing                    | **70–525 MiB** (**10×–80× lower**)                                 | 5.5–5.7 GiB                                                             | –                                                                           |
| Cold full index (20,039 files)            | **223 s** wall / **477 s** CPU (**1.5 GiB** RSS)                   | 231 s wall / 924 s CPU (1.9 GiB RSS)                                    | Did not finish in 70 min                                                    |
| Laptop daemon controls (`config.toml`)    | **Yes** (`share_queries`, `memory_limit_mb`, `log_retention_days`) | No                                                                      | No                                                                          |

On deterministic caller graphs, RemGraph matches `sunerpy/codegraph-rust` symbol for symbol
(Jaccard **1.000** across all 57 compared caller sets and identical exact-name hit@1 **0.88**)
while answering up to **245× faster**, nearly halving cold-index CPU, and using **10×–80× less
RAM** during sync. Full methodology and data:
[`docs/benchmark-comparison.md`](docs/benchmark-comparison.md).

---

## Supported languages

RemGraph parses **38 code and template language IDs** (29 Tier-1 full AST/call-graph languages,
embedded templates, and framework edges for Godot, Tauri, and JS/TS/Python ecosystems) into one
unified schema:

TypeScript · TSX · JavaScript · JSX · Rust · Python · Go · Java · C++ · C · C# · Swift · Kotlin ·
Scala · Dart · Ruby · PHP · Lua · Zig · Elixir · OCaml · Haskell · Bash · Vue · Svelte · Astro ·
HTML/Embedded Templates · Godot (`GDScript`, `.tscn`, `.tres`, `project.godot`) · Tauri IPC ·
ArkTS · Pascal · CFML

Tier boundaries and resolution rules: [`docs/languages.md`](docs/languages.md).

---

## Install

### Verified release installer

Selects your platform archive, verifies its SHA-256 checksum against `SHA256SUMS`, and installs the
native `rem-graph` binary:

```sh
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

```powershell
# Windows PowerShell 5.1+
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

The installer also fetches the **32 MB** `potion-code-16M-v2` static embedding table (pinned by
revision and SHA-256) for offline CPU semantic search. Set `REM_GRAPH_NO_MODEL=1` to skip or
`REM_GRAPH_MODEL_PATH` for a custom location
([details](docs/site/en/guide/install.md#the-semantic-search-model)).

### Build from Git

SQLite is bundled:

```bash
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
# or from a local checkout:
cargo install --locked --path crates/rem-graph-cli
```

<details>
<summary>Pinned releases, prebuilt archives &amp; provenance verification</summary>

Pin an exact release tag:

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.sh \
  | REM_GRAPH_VERSION=vX.Y.Z sh
```

```powershell
$env:REM_GRAPH_VERSION = "vX.Y.Z"
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.ps1 | iex
```

Prebuilt native archives published on GitHub Releases (Linux static musl linked with `mimalloc`;
macOS and Windows native builds):

| Platform            | Target                       | Archive   |
| :------------------ | :--------------------------- | :-------- |
| Linux x86_64        | `x86_64-unknown-linux-musl`  | `.tar.gz` |
| Linux ARM64         | `aarch64-unknown-linux-musl` | `.tar.gz` |
| macOS Intel         | `x86_64-apple-darwin`        | `.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin`       | `.tar.gz` |
| Windows x86_64      | `x86_64-pc-windows-msvc`     | `.zip`    |
| Windows ARM64       | `aarch64-pc-windows-msvc`    | `.zip`    |

Verify build provenance with GitHub CLI:

```bash
gh attestation verify rem-graph-X.Y.Z-x86_64-unknown-linux-musl.tar.gz \
  --repo HungNguyenThac/rem-graph \
  --signer-workflow HungNguyenThac/rem-graph/.github/workflows/release.yml \
  --deny-self-hosted-runners
```

</details>

---

## Quickstart

```bash
cd /path/to/project
rem-graph init .                                        # build index (files, nodes, edges)
rem-graph status .                                      # compact health check (OK, or -v / --json for details)
rem-graph search "main" -p .                            # exact symbol matches with file & line
rem-graph explore "startup and configuration flow" -p . # verbatim source + call trails + flows
```

Choose the right query for what you already know:

| What you know                     | Command                                                    |
| :-------------------------------- | :--------------------------------------------------------- |
| An exact symbol name              | `search`, `node`, `callers`, `callees`, `impact`           |
| The behavior, not the symbol name | `semantic`, then feed returned symbols into graph commands |
| "How does X work" across files    | `explore` with one plain sentence or 2–4 identifiers       |
| The business workflow             | `flows list` · `flows show <id>` · `flows touched`         |

---

## CLI

Lifecycle commands (`init`, `sync`, `index`, `status`, `layers`) take a positional path; research
commands take a query or symbol plus `-p/--path`:

```bash
# Lifecycle
rem-graph status .                 # compact health & pending check (-v / --json for full stats)
rem-graph sync .
rem-graph index .                  # clean full rebuild
rem-graph unlock .                 # clear a stale lock after an abrupt crash

# Discovery & symbol inspection
rem-graph search "symbol" -p .     # alias: query
rem-graph explore "area or flow" -p .
rem-graph semantic "what the code does" -p .
rem-graph node "symbol-or-id" -p .
rem-graph files -p . --format tree

# Relationships & blast radius
rem-graph callers "symbol" -p .
rem-graph callees "symbol" -p .
rem-graph impact "symbol" -p .

# Vocabulary, business flows & layer-lens
rem-graph terms check -p .
rem-graph flows touched -p .
rem-graph layers .

# Servers
rem-graph serve --mcp --path .
rem-graph serve --http --path .
rem-graph mcp list
rem-graph http list
```

Complete reference: [`docs/cli.md`](docs/cli.md).

---

## MCP

Auto-configure supported coding agents in one command:

```bash
rem-graph install --yes
rem-graph install --yes --init
rem-graph install --target=codex,claude,kiro --yes
```

Or register the stdio server manually in any MCP client:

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

- **15+ supported clients:** Claude Code, Cursor, Codex CLI, OpenCode, Gemini CLI, Antigravity IDE,
  Kiro, Zed, VS Code (GitHub Copilot), GitHub Copilot CLI, JetBrains IDEs, Trae, Qoder, Hermes
  Agent, and Zuno.
- **Ready from prompt one:** Respects `CLAUDE_CONFIG_DIR` and `CODEX_HOME`, sets `alwaysLoad: true`
  for Claude Code and `deferTools: "never"` for Copilot CLI.
- **Multi-project & modern MCP:** Resolves projects via `projectPath`, client roots, or workspace
  adoption over one shared daemon per project; negotiates protocol versions `2024-11-05` through
  stateless `2026-07-28`. Customize tools via `REM_GRAPH_MCP_TOOLS` ([`docs/mcp.md`](docs/mcp.md)).

---

## Agents and IDEs

Install the project-local MCP configuration, embedded skill, root instructions (`AGENTS.md` and
`CLAUDE.md`), and default hooks (`search-method-guard`, `large-read-guard`, and self-contained
`ponytail` with global-install deduplication) for detected agents (**Claude Code**, **Antigravity**,
**Codex**, **Cursor / Grok Build**) and initialize the index in one step. Pass `--no-hooks` to skip
hook installation (`rem-graph install` is project-local only and never touches user-wide configs):

```bash
rem-graph install --target=auto --yes --init
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init
rem-graph init --target=kiro .
rem-graph init --target=zed .
```

Remove the same project setup with `rem-graph uninstall --target=auto --yes`.

<details>
<summary>Step-by-step install runbook for AI agents</summary>

1. **Check or install the binary:** run `rem-graph --version` (and `node --version` for hooks). If
   `rem-graph` is missing, install it with
   `curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh`
   (macOS/Linux) or
   `irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex`
   (Windows).
2. **Run one-shot project setup from the repo root:**
   `rem-graph install --target=auto --yes --init` (or explicit
   `--target=claude,antigravity,codex,grok-build`).
3. **Verify everything is in place:**
   - Index: `rem-graph status .` prints `OK (...)` (pass `-v` or `--json` for full stats;
     read/search guards activate once `.rem-graph/rem-graph.db` or `.rem-graph/layer.json` exists).
   - Skill: `rem-graph skill status` shows `current`.
   - Hooks: check `.claude/settings.json` (Claude Code), `.agents/hooks.json` (Antigravity),
     `.codex/hooks.json` (Codex), or `.cursor/hooks.json` (Cursor / Grok Build).
   - Root docs: confirm `<project>/AGENTS.md` and `<project>/CLAUDE.md` contain the
     `<!-- REM_GRAPH_START -->` … `<!-- REM_GRAPH_END -->` block.
4. **Client-specific activation:**
   - **Codex:** trust the project and run `/hooks` inside Codex to approve `.codex/hooks.json`.
   - **Antigravity:** ensure `rem-graph` (`command: "rem-graph"`, `args: ["serve", "--mcp"]`, no
     `type` field) is registered once in `~/.gemini/config/mcp_config.json` (Antigravity MCP is
     global-only; local `.agents/skills/` and `.agents/hooks.json` are already installed).
   - **All clients:** restart the agent/IDE to load the new MCP server and hooks.

</details>

**Optional Claude Code plugin distribution.** If you prefer managing the Claude Code hooks as a
plugin instead of project-local files:

```text
/plugin marketplace add HungNguyenThac/rem-graph
/plugin install large-read-guard@rem-graph-tools
/reload-plugins
```

Manage the embedded agent skill separately after upgrades:

```bash
rem-graph skill install --yes
rem-graph skill status
rem-graph skill update --dry-run --diff
```

<details>
<summary>Compact playbook for coding agents</summary>

1. Run `rem-graph status <project>` before research (add `-v` or `--json` only when full stats or
   machine-readable fields are needed).
2. Start narrow: `rem_graph_node` reads a known name with its trails; `rem_graph_search` finds a
   partial name and `rem_graph_semantic` an unknown one.
3. Use `rem_graph_explore` for call paths, architecture questions, or multi-file flows
   (`mode: "skeleton"` to locate).
4. Run `rem_graph_impact` before editing any shared symbol.
5. When an answer opens with `Flows this question names`, extend those steps instead of writing a
   parallel implementation.
6. When a domain phrase missed and the real symbol was found, record the pair in
   `.rem-graph/terms.json`.
7. Trust the structural index; re-read only files explicitly reported stale.
8. Use `rem-graph sync <project>` for ordinary catch-up; rebuild with `index` only when required.

</details>

Integration matrices: [`docs/cli.md`](docs/cli.md), [`docs/mcp.md`](docs/mcp.md), and
[`editors/zed/README.md`](editors/zed/README.md).

---

## Determinism & safety

RemGraph enforces byte-stable node IDs, canonical golden fixtures, SQLite schema parity,
deterministic ordering, project-contained filesystem access, and fail-closed ambiguity handling,
with incremental `sync` continuously verified against clean full rebuilds. Static graphs cannot
observe reflection, dynamic dispatch, or event buses on their own — use
[flows](#flows-keep-every-change-inside-the-real-business-pipeline) to document those boundaries.
See [`docs/data-model.md`](docs/data-model.md), [`docs/equivalence.md`](docs/equivalence.md), and
[`SECURITY.md`](SECURITY.md).

<details>
<summary>Troubleshooting quick reference</summary>

| Symptom                                              | Likely cause                                                 | Fix                                                                                                                          |
| :--------------------------------------------------- | :----------------------------------------------------------- | :--------------------------------------------------------------------------------------------------------------------------- |
| `explore` misses a team phrase                       | Phrase not declared, invalid `terms.json`, or model missing  | Add a [term](#terms-bridge-your-teams-words-to-code-names); run `rem-graph terms check -p .` and `rem-graph status . --json` |
| Flow step is `missing`, `ambiguous`, or `moved`      | Symbol renamed or shared across files                        | Run `rem-graph flows check -p .`, then update `symbol` or set `file`                                                         |
| Answer opens with "edited since the last index sync" | Files modified after last sync                               | Read the listed files; run `rem-graph sync .` if no watcher is active                                                        |
| Root `sync` refuses and lists modified paths         | Active child layers exist while `main` worktree is dirty     | Commit or stash on `main`; reads continue answering from the last clean sync                                                 |
| Worktree asks for `init --parent`                    | Branch has no registered layer yet                           | Run `rem-graph init <worktree> --parent <parent>`                                                                            |
| Daemon restarts after a heavy sync                   | Footprint crossed `memory_limit_mb` and recycled RAM cleanly | Raise `memory_limit_mb` (or `0` to disable); inspect `daemon.log`                                                            |
| Stale lock after an abrupt crash                     | Previous daemon exited while holding the lock                | Run `rem-graph unlock .`                                                                                                     |

More diagnostics: [`docs/troubleshooting.md`](docs/troubleshooting.md).

</details>

---

## Development

```bash
git clone https://github.com/HungNguyenThac/rem-graph.git
cd rem-graph
make hooks
make check
```

`make check` (`make ci`) runs the full local verification pipeline; `make pre-ci` adds release
packaging and smoke tests. Read [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`AGENTS.md`](AGENTS.md)
before opening a pull request.

## Documentation

- [`docs/README.md`](docs/README.md) — complete documentation map
- [`docs/architecture.md`](docs/architecture.md) — workspace and runtime architecture
- [`docs/cli.md`](docs/cli.md) — complete CLI reference
- [`docs/mcp.md`](docs/mcp.md) — MCP transports, tools, and client setup
- [`docs/data-model.md`](docs/data-model.md) — SQLite schema and layered storage
- [`docs/languages.md`](docs/languages.md) — language coverage and boundaries
- [`docs/equivalence.md`](docs/equivalence.md) — deterministic golden contract
- [`docs/benchmark-comparison.md`](docs/benchmark-comparison.md) — three-way benchmark method and data
- [`docs/upstream-sync/UPSTREAM.md`](docs/upstream-sync/UPSTREAM.md) — upstream ledger
- [`docs/troubleshooting.md`](docs/troubleshooting.md) — diagnostic workflow

## Acknowledgments

RemGraph is derived from [sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust)
(see [`NOTICE`](NOTICE)). Many thanks to [sunerpy](https://github.com/sunerpy) for creating and
maintaining the original Rust implementation that laid the foundation for this project.

## License

MIT — see [`LICENSE-MIT`](LICENSE-MIT).
