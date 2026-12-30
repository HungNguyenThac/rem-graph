<div align="center">

<a href="#why-remgraph">
  <img src="docs/site/public/rem-graph-logo.svg" width="56" height="56" alt="RemGraph" />
</a>

# RemGraph

**The local code graph engine for AI coding agents and developers.**

_Cut API token costs by 61% and keep agent context lean. Runs 100% locally with zero data leaving your machine, powered by deterministic call graphs, team terms, and verified business flows._<br />
_One native Rust binary: millisecond queries, branch-isolated Layer-Lens worktrees, offline semantic search, Guard Hooks that keep agents on the graph, and a local Viewer UI._

<p>
  <a href="https://remgraph.xyz"><img src="https://img.shields.io/badge/website-remgraph.xyz-047857?style=flat-square" alt="Website: remgraph.xyz" /></a>
  <a href="https://github.com/HungNguyenThac/rem-graph/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/HungNguyenThac/rem-graph/ci.yml?branch=main&style=flat-square&label=CI&color=047857" alt="CI" /></a>
  <a href="https://github.com/HungNguyenThac/rem-graph/releases"><img src="https://img.shields.io/github/v/release/HungNguyenThac/rem-graph?style=flat-square&color=0f766e" alt="Release" /></a>
  <a href="https://codecov.io/gh/HungNguyenThac/rem-graph"><img src="https://img.shields.io/codecov/c/github/HungNguyenThac/rem-graph/main?style=flat-square&color=047857" alt="Codecov" /></a>
  <a href="https://remgraph.xyz/docs/reference/languages"><img src="https://img.shields.io/badge/languages-38%20IDs-0f766e?style=flat-square" alt="38 Language IDs" /></a>
  <a href="https://remgraph.xyz/docs/reference/mcp"><img src="https://img.shields.io/badge/MCP-15%2B%20agents-047857?style=flat-square" alt="15+ MCP Agents" /></a>
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT-334155?style=flat-square" alt="MIT License" /></a>
</p>

<p>
  <strong>English</strong> · <a href="docs/readme/README.zh-CN.md">简体中文</a> · <a href="docs/readme/README.vi.md">Tiếng Việt</a> · <a href="https://remgraph.xyz/docs/">remgraph.xyz/docs</a>
</p>

<p>
  <a href="#why-remgraph">Why RemGraph</a> ·
  <a href="#use-cases">Use Cases</a> ·
  <a href="#install">Install</a> ·
  <a href="#quickstart">Quickstart</a> ·
  <a href="#mcp">MCP</a> ·
  <a href="#agents-and-ides">Agents &amp; IDEs</a> ·
  <a href="#benchmarks">Benchmarks</a> ·
  <a href="#layer-lens-one-shared-index-across-git-worktrees">Layer-Lens</a> ·
  <a href="#terms-map-team-language-to-code-symbols">Terms</a> ·
  <a href="#flows-keep-changes-inside-the-real-business-pipeline">Flows</a> ·
  <a href="#agent-guard-hooks-keep-coding-agents-on-the-graph">Guard Hooks</a> ·
  <a href="#remgraph-viewer-ui-inspect-your-codebase-locally">Viewer UI</a> ·
  <a href="#documentation">Docs</a>
</p>

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/site/public/rem-graph-overview-dark.svg" />
  <img src="docs/site/public/rem-graph-overview-light.svg" width="960" alt="RemGraph architecture: source files and domain specs feed a single native Rust binary with MVCC SQLite/FTS5, Layer-Lens, offline embeddings, and a shared daemon, serving MCP, CLI, Guard Hooks, and RemGraph Viewer UI." />
</picture>

</div>

<br />

> [!TIP]
> **Index once. Isolate branches. Inspect flows.**
> Run one shared daemon on `main` and attach isolated `git worktree` layers in 8.1 s / 3.0 MiB each.
> In Harbor 0.28.0 benchmarks across 12 tasks (`sculta` 95.7K LOC Rust + `enterprise-private` 2.49M LOC
> TS), RemGraph cut agent API tokens by **52.6%** (Hydrogen High) and **61.2%** (Neon Medium) with a
> **12/12** pass rate on both models — zero LLM calls, zero API keys, and zero source code leaving your
> machine.

---

## Why RemGraph <a href="https://remgraph.xyz/engine"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/engine%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Explore Engine on remgraph.xyz" /></a>

Coding agents waste context windows running wide `rg` sweeps across large repos. They miss team
terminology, lose the trail at async events or queues, and eat gigabytes of RAM when parallel
`git worktree` sessions duplicate the same index.

RemGraph replaces ad-hoc text search with a persistent local code graph. Symbols are stored as
byte-stable nodes; calls, imports, inheritance, and types are resolved edges. Everything ships in
one native Rust binary with bundled SQLite, 38 language/template extractors, an optional 32 MB
offline embedding model, and stdio/HTTP MCP for 15+ coding agents.

| Capability                                                                  | Problem it solves                                    | Measured result                                                                                      |
| :-------------------------------------------------------------------------- | :--------------------------------------------------- | :--------------------------------------------------------------------------------------------------- |
| **Core Graph Engine**                                                       | Blind `rg` sweeps and full-file dumps                | **−61.2% / −52.6%** API tokens (12/12 pass); **1.00 / 1.00** Recall@10; **2.15 s** sync on 2.49M LOC |
| [**Layer-Lens**](#layer-lens-one-shared-index-across-git-worktrees)         | Parallel worktrees duplicate GB-scale indexes        | **8.1 s · 3.0 MiB** per child layer (**980×** smaller on a 39k-file monorepo)                        |
| [**Terms**](#terms-map-team-language-to-code-symbols)                       | Specs use product phrases, not symbol names          | **17.3% → 96.4%** `explore` hit rate on declared phrases (0% held-out drift)                         |
| [**Business Flows**](#flows-keep-changes-inside-the-real-business-pipeline) | Static call graphs stop at events, queues, UI, tests | **55 / 55** production flows resolved on the 39k-file monorepo + CI drift gate                       |
| [**Agent Guard Hooks**](#agent-guard-hooks-keep-coding-agents-on-the-graph) | Agents fall back to `grep` and 1,000-line reads      | 3 project-local hooks across 4 clients (250-line / 25K-char read cap)                                |
| [**RemGraph Viewer UI**](#remgraph-viewer-ui-inspect-your-codebase-locally) | Deep call trees are hard to read in terminal text    | Embedded 10-view browser reader on `127.0.0.1` with SVG/PNG export                                   |
| [**Shared daemon**](#shared-daemon-built-for-multi-agent-laptops)           | Multiple IDEs and agents fight over locks and RAM    | **70–525 MiB** incremental sync RAM (39k-file monorepo), zero-downtime fallback                      |

---

## Use cases <a href="https://remgraph.xyz/use-cases"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/use-cases%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Explore Use Cases on remgraph.xyz" /></a>

Because RemGraph maintains a persistent code graph alongside `terms`, `flows`, and `layer-lens`, it
fits into everyday workflows well beyond code search. Across every scenario below, agents read
verified symbols and call paths instead of guessing from noisy grep dumps: cutting token bills,
keeping context lean, staying 100% local with zero data leaks, speeding up delivery, and lowering
laptop RAM/CPU load.

| Use case                             | How RemGraph fits in                                                                                                                                                                                            | Tools & views used                                          |
| :----------------------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | :---------------------------------------------------------- |
| **Lean-context AI coding**           | Send agents compact skeletons, exact callers, and verified flows instead of 1,000-line file dumps. Cuts agent API tokens by up to 61.2% (12/12 pass on both models) and runs 100% locally with zero data leaks. | `rem_graph_explore`, `node`, `callers`, Guard Hooks         |
| **Scoped feature knowledge base**    | Detect which feature or flow a commit touched and trigger doc/wiki refreshes only for that affected scope instead of regenerating the whole repo.                                                               | `flows touched`, `impact`, `explore`                        |
| **Fast local & PR code review**      | Check blast radius, exact callers, and touched business flows locally or in CI in milliseconds. Cheaper, faster, and safer than having an LLM guess side effects from a raw diff.                               | `callers`, `impact`, `flows touched --base origin/main`     |
| **Deterministic agent memory**       | Store team vocabulary in `terms` and end-to-end pipelines in `flows` so agents recall real system behavior from prompt one, anchored to live code instead of drifting vector memories.                          | `terms`, `flows`, `flows check`, `rem_graph_explore`        |
| **Safe dead-code cleanup**           | Audit unreferenced symbols with explicit exclusions and verify callers before deleting legacy modules.                                                                                                          | RemGraph Viewer UI (`#/dead-code`), `callers`, `impact`     |
| **Language migrations & Rust ports** | Porting a JS, Python, or Electron codebase to Rust or a native app? Trace entry points, cross-module edges, and business contracts across 38 languages before writing the new version.                          | `#/architecture`, `#/flow`, `flows`, 38 language extractors |
| **Parallel multi-agent delivery**    | Run concurrent coding, review, and docs agents on isolated `git worktree` layers (`8.1 s · 3.0 MiB` each) over one shared daemon without duplicating GB-scale indexes.                                          | `init --parent`, `layers`, shared daemon                    |

> [!TIP]
> **Business Flows as reliable agent memory (and what comes next):**
> Many teams adopt external agent-memory tools and end up fighting stale, unverified notes. Because
> RemGraph `flows` live in Git and stay verified against real symbols in CI (`rem-graph flows check`),
> they give agents trustworthy operational memory out of the box.
> **On the roadmap:** extending `flows` to link directly to `plan.md` and design specs, so coding
> agents read both the live code path and the product decisions behind it.

---

## Install <a href="https://remgraph.xyz/download"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/download%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Download RemGraph on remgraph.xyz" /></a>

### Release installer (recommended)

Downloads the prebuilt archive for your platform, verifies its SHA-256 checksum against
`SHA256SUMS`, and installs the `rem-graph` binary:

```sh
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

```powershell
# Windows PowerShell 5.1+
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

The installer also fetches the optional 32 MB `potion-code-16M-v2` static embedding table (pinned
by revision and SHA-256) for offline CPU semantic search. Set `REM_GRAPH_NO_MODEL=1` to skip it or
`REM_GRAPH_MODEL_PATH` to point to a custom location
([details](https://remgraph.xyz/docs/guide/install#the-semantic-search-model)).

**Optional add-on:** re-run the installer with `REM_GRAPH_BLINK=1` to also fetch the 64 MB
`blink-code-16M` model. rem-graph then uses it instead of potion; run `rem-graph index` in projects
already indexed, and delete its model directory to go back.

### Build from source

SQLite is bundled, so no system SQLite headers are needed:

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

Prebuilt archives published on GitHub Releases (Linux static musl linked with `mimalloc`; native
macOS and Windows builds):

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

## Quickstart <a href="https://remgraph.xyz/docs/guide/quick-start"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/guide/quick-start%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Read Quick Start on remgraph.xyz" /></a>

Index a repository and run your first queries in under two minutes:

```bash
cd /path/to/project
rem-graph init .                                        # build index (files, nodes, edges)
rem-graph status .                                      # health check (-v / --json for stats)
rem-graph search "main" -p .                            # exact symbol matches with file & line
rem-graph explore "startup and configuration flow" -p . # verbatim source + call trails + flows
REM_GRAPH_UI=1 rem-graph ui                             # open RemGraph Viewer UI on 127.0.0.1:4747
```

Pick the command that matches what you already know:

| What you know                     | Command                                                    |
| :-------------------------------- | :--------------------------------------------------------- |
| An exact symbol name              | `search`, `node`, `callers`, `callees`, `impact`           |
| The behavior, not the symbol name | `semantic`, then pass returned symbols into graph commands |
| "How does X work" across files    | `explore` with one plain sentence or 2–4 identifiers       |
| A declared business pipeline      | `flows list` · `flows show <id>` · `flows touched`         |
| Visual call trails & module map   | `REM_GRAPH_UI=1 rem-graph ui`                              |

Full subcommand list: [CLI Reference](https://remgraph.xyz/docs/reference/cli).

---

## MCP <a href="https://remgraph.xyz/docs/reference/mcp"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/reference/mcp%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Read MCP Reference on remgraph.xyz" /></a>

RemGraph ships a native stdio and HTTP MCP server that works with 15+ coding agents. Register it
manually in any MCP client:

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

Or print the exact client-specific snippet without writing any files using
`rem-graph install --print-config <client>` (for example `cursor`, `copilot-cli`, or `jetbrains`).

- **Multi-project routing:** resolves workspaces via `projectPath`, client roots, or workspace
  adoption over one shared daemon per repository.
- **Protocol & tool surface:** negotiates MCP protocol versions `2024-11-05` through stateless
  `2026-07-28`. Customize exposed tools with `REM_GRAPH_MCP_TOOLS`
  ([MCP Reference](https://remgraph.xyz/docs/reference/mcp)).
- **Global-only MCP clients:** GitHub Copilot CLI, JetBrains IDEs, Hermes Agent, and Antigravity's
  MCP registry (`~/.gemini/config/mcp_config.json`) only read user-wide files, so configure them
  using the snippet above.

---

## Agents and IDEs <a href="https://remgraph.xyz/docs/guide/agents"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/guide/agents%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Read Agents Guide on remgraph.xyz" /></a>

Wire a repository for your coding agents and build the index in one command:

```bash
rem-graph install --target=auto --yes --init
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init
rem-graph init --target=kiro .
rem-graph init --target=zed .
```

`rem-graph install`, `rem-graph uninstall`, and `rem-graph skill` are **project-local only**. They
reject `--global` and ignore user-profile overrides (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`), so
user-wide configs are never touched.

- **Workspace MCP & compact root instructions:** writes project-local MCP config and compact root
  instruction blocks (`AGENTS.md` / `CLAUDE.md`) for Claude Code, Cursor / Grok Build, Codex CLI,
  OpenCode, Gemini CLI, Kiro, Zed, VS Code, Trae, Qoder, and Zuno. Claude entries set
  `"alwaysLoad": true` so tools are available on the first prompt. The authoring/recovery
  `SKILL.md` is opt-in via `--with-skill` (or `rem-graph skill install`).
- **Project-local Guard Hooks (4 clients):** installed by default for Claude Code (`.claude/`),
  Antigravity (`.agents/`), Codex (`.codex/`), and Cursor / Grok Build (`.cursor/`). Pass
  `--no-hooks` to skip hooks, or remove everything with `rem-graph uninstall --target=auto --yes`.

<details>
<summary>Step-by-step setup runbook, Claude plugin &amp; agent playbook</summary>

#### Agent setup runbook

1. Check `rem-graph --version` (and `node --version` for Guard Hooks). Install the binary if
   missing.
2. Run `rem-graph install --target=auto --yes --init` from the repository root.
3. Verify:
   - `rem-graph status .` prints `OK (...)` (read and search guards activate once
     `.rem-graph/rem-graph.db` or `.rem-graph/layer.json` exists).
   - `rem-graph skill status` prints `up to date` (if you opted in with `--with-skill`).
   - Hook files exist in `.claude/settings.json`, `.agents/hooks.json`, `.codex/hooks.json`, or
     `.cursor/hooks.json`.
   - `AGENTS.md` and `CLAUDE.md` contain the `<!-- REM_GRAPH_START -->` ... `<!-- REM_GRAPH_END -->`
     block.
4. Client-specific activation:
   - **Codex:** trust the project and run `/hooks` inside Codex to approve `.codex/hooks.json`.
   - **Antigravity:** add `rem-graph` (`command: "rem-graph"`, `args: ["serve", "--mcp"]`, no `type`
     field) once to `~/.gemini/config/mcp_config.json`. Local `.agents/hooks.json` is already
     installed (pass `--with-skill` if you also want `.agents/skills/rem-graph/SKILL.md`).
   - **All clients:** restart the IDE or agent to load the MCP server and hooks.

#### Optional Claude Code plugin distribution

```text
/plugin marketplace add HungNguyenThac/rem-graph
/plugin install large-read-guard@rem-graph-tools
/reload-plugins
```

#### Manage the embedded skill after upgrades

```bash
rem-graph skill install --yes
rem-graph skill status
rem-graph skill update --dry-run --diff
```

#### Compact playbook for coding agents

1. Run `rem-graph status <project>` before research (`-v` or `--json` only when full stats are
   needed).
2. Start narrow: `rem_graph_node` reads a known symbol with its trails, `rem_graph_search` finds
   partial names, and `rem_graph_semantic` finds unknown ones.
3. Use `rem_graph_explore` for call paths, architecture questions, or multi-file flows
   (`mode: "skeleton"` to locate first).
4. Run `rem_graph_impact` before editing any shared symbol.
5. When an answer opens with `Flows this question names`, extend those steps instead of building a
   parallel path.
6. When a team phrase misses and you find the real symbol, add it to `.rem-graph/terms.json`.
7. Trust the structural index; re-read only files reported stale.
8. Use `rem-graph sync <project>` for incremental catch-up; run full `index` only when needed.

</details>

Guides: [Agents & IDEs](https://remgraph.xyz/docs/guide/agents) ·
[MCP Reference](https://remgraph.xyz/docs/reference/mcp) ·
[`editors/zed/README.md`](editors/zed/README.md).

---

## Benchmarks <a href="https://remgraph.xyz/benchmarks"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/benchmarks%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="View Interactive Benchmarks on remgraph.xyz" /></a>

**Up to 61.2% fewer agent tokens than `no-mcp`, with a 12/12 pass rate on both models.**
Evaluated with **Harbor 0.28.0** across 12 deterministic tasks on `sculta` (95.7K LOC Rust) and
`enterprise-private` (2.49M LOC TS/NestJS/React monorepo), comparing **RemGraph** against
`no-mcp` (0% baseline), [codebase-memory-mcp 0.13.0](https://github.com/DeusData/codebase-memory-mcp) (`CBM`),
[oraios/serena 2.1.0](https://github.com/oraios/serena),
[colbymchenry/codegraph 1.6.7](https://github.com/colbymchenry/codegraph), and
[GitNexus 1.6.12](https://github.com/abhigyanpatwari/GitNexus) (`0/120` leak audit).

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/site/public/rem-graph-benchmarks-dark.svg" />
  <img src="docs/site/public/rem-graph-benchmarks-light.svg" width="960" alt="Harbor 0.28.0 Benchmarks: RemGraph cuts agent tokens by 52.6% on Gemini 4 Hydrogen High and 61.2% on Gemini 4 Neon Medium with 12/12 pass rate, 1.00/1.00 Recall@10, 0.00% drift, 2.15 s incremental sync, and 1.31 GB peak RAM on 2.49M LOC." />
</picture>
</div>

<br />

### Full 6-arm comparison matrix

> **Legend:** `✅` Best / lowest cost in row · `🔺` Highest cost / slowest / failed in row · Agent `%` shows change vs `no-mcp` (`0.0%` baseline; negative = savings).

| Metric                                                     | [![RemGraph](https://img.shields.io/badge/RemGraph-047857?style=flat-square)](https://remgraph.xyz/benchmarks) |     `no-mcp` (0% base)      |         CBM `0.13.0`          |         Serena `2.1.0`          |        CodeGraph `1.6.7`        |        GitNexus `1.6.12`         |
| :--------------------------------------------------------- | :------------------------------------------------------------------------------------------------------------: | :-------------------------: | :---------------------------: | :-----------------------------: | :-----------------------------: | :------------------------------: |
| **Hydrogen High · 12 Tasks** _(Pass · % · Tokens)_         |                                        ✅ **12/12 · −52.6%** _(4.05M)_                                         |   12/12 · 0.0% _(8.55M)_    |   12/12 · −14.9% _(7.27M)_    |     12/12 · −6.0% _(8.03M)_     |     12/12 · +7.0% _(9.15M)_     |   🔺 12/12 · +20.5% _(10.30M)_   |
| &nbsp;&nbsp;↳ `sculta` _(6 Rust tasks · Turns · Wall)_     |                                      ✅ **6/6 · −40.6%** · 9.8T · 226.8s                                       | 6/6 · 0.0% · 10.8T · 265.6s | 6/6 · +10.8% · 12.7T · 379.5s |  6/6 · +23.3% · 12.8T · 492.8s  |  6/6 · +40.6% · 13.0T · 449.1s  | 🔺 6/6 · +48.1% · 14.3T · 393.9s |
| &nbsp;&nbsp;↳ `enterprise-private` _(6 TS · Turns · Wall)_ |                                      ✅ **6/6 · −58.9%** · 11.2T · 248.1s                                      | 6/6 · 0.0% · 17.7T · 470.0s | 6/6 · −28.5% · 14.0T · 418.2s |  6/6 · −21.5% · 14.0T · 520.7s  |  6/6 · −10.8% · 13.8T · 360.9s  | 🔺 6/6 · +5.8% · 15.2T · 401.8s  |
| **Neon Medium · 12 Tasks** _(Pass · % · Tokens)_           |                                        ✅ **12/12 · −61.2%** _(0.92M)_                                         |   12/12 · 0.0% _(2.37M)_    |   12/12 · +30.9% _(3.11M)_    |   🔺 11/12 · +29.4% _(3.07M)_   |   🔺 11/12 · +13.4% _(2.69M)_   |   🔺 12/12 · +66.4% _(3.95M)_    |
| &nbsp;&nbsp;↳ `sculta` _(6 Rust tasks · Turns · Wall)_     |                                      ✅ **6/6 · −63.1%** · 6.5T · 310.0s                                       | 6/6 · 0.0% · 6.2T · 237.3s  | 6/6 · +27.8% · 9.5T · 385.9s  |  6/6 · +10.3% · 9.2T · 387.6s   |   6/6 · +0.6% · 7.8T · 318.7s   | 🔺 6/6 · +76.9% · 10.0T · 461.4s |
| &nbsp;&nbsp;↳ `enterprise-private` _(6 TS · Turns · Wall)_ |                                      ✅ **6/6 · −59.2%** · 5.7T · 237.7s                                       | 6/6 · 0.0% · 7.7T · 290.5s  | 6/6 · +34.3% · 8.2T · 341.5s  | 🔺 5/6 · +49.8% · 9.2T · 422.5s | 🔺 5/6 · +27.1% · 7.5T · 290.8s | 🔺 6/6 · +55.2% · 8.8T · 337.1s  |
| **Pillar 2 · `sculta` Edge F1** _(P / R)_                  |                                          ✅ **0.97** _(1.00 / 0.95)_                                           |              —              |    ✅ 0.97 _(1.00 / 0.95)_    |      0.92 _(0.94 / 0.89)_       |     ✅ 0.97 _(0.95 / 1.00)_     |     🔺 0.67 _(0.95 / 0.51)_      |
| **Pillar 2 · `enterprise` Edge F1** _(P / R)_              |                                          ✅ **0.89** _(0.85 / 0.94)_                                           |              —              |     0.69 _(0.74 / 0.65)_      |     🔺 0.65 _(0.81 / 0.55)_     |     ✅ 0.89 _(0.85 / 0.94)_     |       0.80 _(0.69 / 0.94)_       |
| **Pillar 2 · Retrieval Recall@10** _(sculta / ent)_        |                                    ✅ **1.00 / 1.00** _(R@5: 0.95 / 0.85)_                                     |         0.83 / 0.47         |        🔺 0.48 / 0.00         |           0.75 / 0.23           |           0.80 / 0.77           |          🔺 0.75 / 0.00          |
| **Pillar 2 · Post-Edit Drift %** _(sculta / ent)_          |                                              ✅ **0.00% / 0.00%**                                              |              —              |       ✅ 0.00% / 0.00%        |          33.3% / 0.00%          |        🔺 33.3% / 33.3%         |          33.3% / 0.00%           |
| **Pillar 1 · Cold Index Time** _(sculta / ent)_            |                                                3.88 s / 149.6 s                                                |             N/A             |    ✅ **3.59 s / 48.15 s**    |        14.58 s / 202.8 s        |        4.46 s / 115.6 s         |       🔺 253.3 s / 295.3 s       |
| **Pillar 1 · Incremental Sync** _(sculta / ent)_           |                                             ✅ **371 ms / 2.15 s**                                             |             N/A             |       3.26 s / 53.16 s        |        1.88 s / 45.65 s         |        890 ms / 28.97 s         |      🔺 53.23 s / 243.76 s       |
| **Pillar 1 · Peak RAM / RSS** _(sculta / ent)_             |                                           ✅ **301.6 MB / 1.31 GB**                                            |             N/A             |      235.1 MB / 2.81 GB       |       271.4 MB / 6.10 GB        |       807.3 MB / 5.05 GB        |       🔺 1.74 GB / 6.25 GB       |
| **Pillar 1 · MCP Schema Overhead** _(`o200k`)_             |                                          ✅ **1,556 tok** _(6 tools)_                                          |      0 tok _(no MCP)_       |    6,380 tok _(17 tools)_     |      8,007 tok _(22 LSP)_       |      2,999 tok _(8 tools)_      |    🔺 16,670 tok _(17 tools)_    |

<details>
<summary>Harbor 0.28.0 harness, corpus specs &amp; disclosed trade-offs</summary>

- **Harness & leak audit:** Executed via **Harbor 0.28.0** (`LocalMacEnvironment`, isolated `HOME` and `mcp_config.json` per trial, 144 total trials across 2 models). Automated verifier scripts check exact symbol names, caller files, and flow paths in `answer.json`. Leak audit: `0/120` competitor & `no-mcp` trials accessed `.rem-graph/` or `docs/remgraph/`.
- **Corpora:**
  - `sculta` (`wrong-nebula/sculta`): 300 files, ~95.7K LOC Rust workspace (30 terms, 8 flows; 6 deterministic tasks).
  - `enterprise-private`: 15,178 files, ~2.49M LOC private TypeScript/NestJS/React monorepo (302 terms, 83 flows; 6 deterministic tasks).
- **Disclosed trade-offs:**
  - **Cold index time:** `CBM 0.13.0` (`48.15 s`) and `CodeGraph 1.6.7` (`115.6 s`) finish cold indexing faster on `enterprise-private` because they skip offline semantic embeddings. RemGraph (`149.6 s`) builds both the full graph and CPU semantic vectors, then wins incremental sync by **13×–113×** (`2.15 s` vs `28.97 s – 243.76 s`) at **1.31 GB** peak RAM.
  - **Neon Medium `sculta` wall time:** `no-mcp` finishes `sculta` faster (`237.3 s` vs `310.0 s`) in slightly fewer turns (`6.2T` vs `6.5T`), while RemGraph cuts total tokens by **63.1%** (`452.8K` vs `1.23M`).

</details>

Interactive charts, model switcher, and 12-task breakdown:
[remgraph.xyz/benchmarks](https://remgraph.xyz/benchmarks) · Full methodology and raw runs:
[Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison).

---

## Layer-Lens: one shared index across git worktrees <a href="https://remgraph.xyz/layer-lens"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/layer-lens%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Explore Layer-Lens on remgraph.xyz" /></a>

Per-folder code indexes break down once you run parallel `git worktree` sessions. Layer-Lens puts
one physical SQLite store and one memory-mapped vector segment under `main`, while each branch
worktree opens a lightweight, branch-isolated **lens** on top of that base.

```text
main                    ── root layer: clean snapshot served by the main daemon
 └─ buffer/<feature>    ── shared feature layer, pinned to main's epoch
     └─ ticket/<f>/1    ── delta layer: stores only rows this branch changes (+3.0 MiB)
```

Child branches store only their own changed rows, share the base embeddings without copying them,
and keep every CLI command, MCP tool, and Viewer screen working unchanged. While child layers exist,
root `sync` only commits from a clean `main` worktree so scratch edits never leak downward. Child
sync pauses during `git merge` or `git rebase` (retrying every 30 s) and re-anchors with
`rem-graph sync --reanchor` or `[layers] reanchor = "auto"`.

### Measured impact (20-file ticket on a 39,451-file monorepo, 20,039 indexed source files)

| Metric                  | Separate full index |    Layer-Lens child (`init --parent`) | Advantage               |
| :---------------------- | ------------------: | ------------------------------------: | :---------------------- |
| Index creation time     |               261 s |                             **8.1 s** | **32× faster**          |
| Extra disk space        |           2,949 MiB |                           **3.0 MiB** | **980× smaller**        |
| Peak RSS during setup   |             1.4 GiB |                           **391 MiB** | **3.6× lower RAM**      |
| `callers` latency (p50) |               10 ms |                             **10 ms** | Zero view overhead      |
| Branch isolation        |       Manual copies | **Exact** (per-worktree caller graph) | Zero cross-branch bleed |

```bash
rem-graph init ~/src/app                                # 1. index main once (root + daemon)
git -C ~/src/app worktree add ../app-t1 -b ticket/f/1
rem-graph init ~/src/app-t1 --parent ~/src/app          # 2. attach child layer (~8.1 s / 3.0 MiB)
rem-graph layers ~/src/app                              # 3. inspect branches, parents, pins & state
rem-graph sync --reanchor ~/src/app-t1                  # 4. advance pin after rebase
rem-graph layers prune --merged -p ~/src/app            # 5. clean up merged branch layers
```

<details>
<summary>Storage internals &amp; multi-agent workflows</summary>

#### How Layer-Lens works under the hood

1. **Single MVCC SQLite store:** versioned base tables (`l_nodes`, `l_edges`, `l_files`,
   `l_chunks`) track `rid`, `layer`, `born`, and `died` alongside `hidden` tombstones and
   `layer_lens` ancestor pins.
2. **Zero query rewrite:** opening a worktree creates temporary exclusion tables, standard views
   (`nodes`, `edges`, `files`, `chunks`), and `INSTEAD OF` triggers so existing queries run at
   10 ms p50 unchanged.
3. **Shared mmap vectors:** one 64-byte-aligned segment (`vectors/root-<epoch>-<rev>.seg`) is mapped
   once in RAM and filtered by each child's ancestor pin.

#### Multi-agent workflows on `main` and parallel worktrees

- **Pre-PR risk audits on `main`:** review agents run `callers`, `impact`, and `flows` against the
  clean `main` daemon (9 ms p50 on the 39k-file monorepo) before a PR opens.
- **Grounded specs on `main`:** planning agents combine `explore`, `terms`, and `flows` to attach
  exact files, symbols to extend, and `note` guardrails from the start.
- **Living docs on `main`:** documentation agents refresh module maps straight from the graph.
- **Parallel ticket worktrees:** run 5–10 isolated `ticket/<feature>/<id>` worktrees at
  8.1 s / 3.0 MiB each, seeing `main` plus local edits with no cross-agent bleed.

</details>

Guide: [Layer-Lens](https://remgraph.xyz/docs/guide/layer-lens) · Schema:
[Data Model](https://remgraph.xyz/docs/dev/data-model#layered-storage) · CLI flags:
[CLI Reference](https://remgraph.xyz/docs/reference/cli#rem-graph-init---parent--child-layers-of-one-index).

---

## Terms: map team language to code symbols <a href="https://remgraph.xyz/search"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/search%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Explore Terms Gate on remgraph.xyz" /></a>

Tickets and specs say `"sign up"`, `"payment slip"`, or `"ansi escape stripping"`, while the code
says `EnrollmentController.create`, `ReceiptService`, and `strip_ansi`. A **term** maps your team's
phrase to exact symbols in one line. When a query includes a declared phrase, **Terms Gate** jumps
straight to the verified anchor on the first try with no LLM calls.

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

### Measured accuracy (39,451-file monorepo, 20,039 indexed source files)

| Query set (84 terms, 328 queries)                       | RemGraph (without terms) | RemGraph (with terms) | CodeGraph Rust |
| :------------------------------------------------------ | -----------------------: | --------------------: | -------------: |
| Declared team phrases (`explore` hit)                   |                    17.3% |             **96.4%** |            10% |
| Declared team phrases (definition in `semantic` top-5)¹ |                     1.2% |             **85.1%** |              – |
| Held-out flow phrases without a term (`explore`)        |                **23.7%** |             **23.7%** |             7% |
| 60 commit tasks (plain-English anchor recall)           |                **57.7%** |             **57.7%** |             7% |

¹ A later run on 13,528 indexed files of the same project, 168 of the queries; the other rows are the
original run. The declared names are the expected answers, so this shows the mechanism, not accuracy
on arbitrary questions ([method](docs/benchmark-comparison.md#terms)).

- **No distortion on unmapped queries:** held-out phrases stay identical at 23.7%. Terms Gate only
  triggers when a declared phrase matches, then hands off to BM25/FTS5, the optional 32 MB offline
  `minishlab/potion-code-16M-v2` model, and exact tree-sitter traversal.
- **Multilingual and diacritic-tolerant:** with `[terms] ignore_diacritics = true`, `cafe` matches
  `café` and unaccented Vietnamese matches accented phrases. Matching works on whole words (it does
  not segment unspaced Chinese or Japanese text).
- **Checked in CI:** run `rem-graph terms check -p .` in CI to catch renamed or deleted symbols
  (`rem-graph terms guide` prints authoring conventions). Disable embeddings anytime with
  `REM_GRAPH_SEMANTIC=0` or `REM_GRAPH_NO_MODEL=1`.

Guide: [Terms](https://remgraph.xyz/docs/guide/terms) · Benchmark methodology:
[Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison).

---

## Flows: keep changes inside the real business pipeline <a href="https://remgraph.xyz/docs/guide/flows"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/guide/flows%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Read Business Flows guide on remgraph.xyz" /></a>

Static call graphs stop at runtime boundaries: event buses, queues, dependency-injected interfaces,
UI screens, config files, and end-to-end tests. A **Business Flow** declares those connected
landmarks once, with explicit `note` guardrails right where a developer or coding agent might
otherwise create a duplicate code path.

> **Business Flows vs. Terms:** a **term** answers _"which symbol do these domain words mean?"_ and
> boosts search recall. A **Business Flow** answers _"what else belongs to this behavior?"_ once a
> symbol or flow phrase matches. Flow `phrases` control display only and never change search recall.
> (In RemGraph Viewer UI, **Execution Flow** `#/flow` traces static A → B call paths, while
> **Business Flows** `#/flows` renders these declared pipelines.)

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

- **Guardrails appear before code:** matching a multi-word phrase opens `explore` with
  `### Flows this question names` (steps, `path:line`, `via`, and `note`) ahead of source snippets.
  `node` and `impact` show step badges; `flows show <id>` and `rem_graph_flow` inspect the full flow
  or compact `--outline`.
- **Diff-aware review and CI checks:** scaffold from any entry symbol with
  `rem-graph flows draft <symbol> -p .`, inspect touched pipelines before merge with
  `rem-graph flows touched -p . --base origin/main`, and gate CI with `rem-graph flows check -p .`
  (55 / 55 production flows resolved cleanly on the 39k-file monorepo).
- **Git-tracked specs:** store flows in a versioned directory (such as `docs/flows`) via
  `[flows] dir = "docs/flows"` in `.rem-graph/config.toml`. Edits apply immediately without
  re-syncing.

Guide: [Business Flows](https://remgraph.xyz/docs/guide/flows).

---

## Agent Guard Hooks: keep coding agents on the graph <a href="https://remgraph.xyz/hooks"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/hooks%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Explore Agent Guard Hooks on remgraph.xyz" /></a>

Even with MCP connected, coding agents still slip back into raw `rg` loops and 1,000-line file
reads. `rem-graph install --target=auto --yes --init` installs three project-local hooks across
Claude Code (`.claude/`), Antigravity (`.agents/`), Codex (`.codex/`), and Cursor / Grok Build
(`.cursor/`), without touching global user configs:

| Hook                      | Trigger                                              | What it enforces                                                                                                                                                                                                                       |
| :------------------------ | :--------------------------------------------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **`search-method-guard`** | `PreToolUse` (`Bash`, `Grep`, `explore`, `semantic`) | Points structural `rg`/`grep` on indexed code to `rem_graph_search`/`node`/`callers`, flags single-symbol `explore` misuse and `semantic` snippets. Claude Code and Codex run the call with that note; Cursor and Antigravity deny it. |
| **`large-read-guard`**    | `PreToolUse` (`Read`, `read_file`, `view_file`)      | Caps reads over 250 lines or 25,000 chars to 200-line slices. For long Markdown files, runs `rem-graph node <path> --symbols-only --strict` and attaches the heading outline automatically.                                            |
| **`ponytail`**            | `SessionStart`, `UserPromptSubmit`, `SubagentStart`  | Prompt-discipline hook that nudges agents toward small, focused diffs instead of sweeping rewrites (`lite`, default `full`, or `ultra`; type `stop ponytail` to pause). Auto-dedupes if already installed globally.                    |

Pass `--no-hooks` to skip hooks, or remove them with `rem-graph uninstall --target=auto --yes`.
Guide: [Agent Guard Hooks](https://remgraph.xyz/docs/guide/hooks).

---

## RemGraph Viewer UI: inspect your codebase locally <a href="https://remgraph.xyz/viewer"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/viewer%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Explore RemGraph Viewer UI on remgraph.xyz" /></a>

Browse any indexed repository directly from `.rem-graph/` in your browser. The Svelte app is
embedded inside the `rem-graph` binary and binds strictly to loopback (`127.0.0.1:4747`) with
`Host` and `Origin` checks on every request.

```bash
REM_GRAPH_UI=1 rem-graph ui                # open RemGraph Viewer UI on 127.0.0.1:4747
REM_GRAPH_UI=1 rem-graph ui --no-open      # print URL without launching a browser
REM_GRAPH_UI=1 rem-graph ui --read-only    # disable all disk writes (trails, flows, terms)
```

| Order | View                        | Route                   | What you inspect                                                                                                                                |
| :---: | :-------------------------- | :---------------------- | :---------------------------------------------------------------------------------------------------------------------------------------------- |
|   1   | **Start**                   | `#/`                    | Index composition, high-fan-in symbols, entry points, language breakdown, and live summaries for Flows, Terms, Layer-Lens, and saved trails.    |
|   2   | **Symbol & Type Hierarchy** | `#/symbol`              | Three-pane reader: callers on the left, verbatim source with call-site gutter links in the center, callees and 3-hop blast radius on the right. |
|   3   | **Execution Flow**          | `#/flow`                | Static A → B call strips with confidence signals, synthesized boundary hops, and `Ctrl+K / ⌘K` path search.                                     |
|   4   | **Architecture Map**        | `#/architecture`        | Dependency-layered module map with file-level cycles, cross-module edge counts, and one-click SVG/PNG export.                                   |
|   5   | **Business Flows**          | `#/flows`               | Declared end-to-end pipelines grouped by role (`confirmed` vs `hypothetical`) with `via` and `note` guardrails.                                 |
|   6   | **Terms**                   | `#/terms`               | Interactive view of `.rem-graph/terms.json`, BM25 + semantic rerank hits, and match provenance.                                                 |
|   7   | **Layer-Lens**              | `#/layers`              | Active root and worktree child layers, parent pins, branch isolation state, and delta footprint.                                                |
|   8   | **Dead Code & File**        | `#/dead-code`, `#/file` | Unreferenced symbol audit with explicit exclusions, verbatim file reader, and saved reading trails (`.rem-graph/ui/trails/`).                   |

Guide: [RemGraph Viewer UI](https://remgraph.xyz/docs/guide/viewer) · Reference:
[Viewer UI Reference](https://remgraph.xyz/docs/reference/ui).

---

## Shared daemon: built for multi-agent laptops <a href="https://remgraph.xyz/docs/guide/keeping-current"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/guide/keeping-current%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Read Keeping Current guide on remgraph.xyz" /></a>

Instead of letting IDEs and agents fight over SQLite write locks, RemGraph runs one shared local
daemon per index (or per region in a layered store). On the 39k-file reference monorepo, that single
OS-locked writer handles file watching, incremental sync (0.65 s no-op, 1.9 s single-file edit,
70–525 MiB peak RAM; 60–68 ms single-file sync on `TypeScript` 424K LOC), warm query caches, and the
32 MB embedding table.

Three settings in `.rem-graph/config.toml` hot-reload without restarting:

```toml
[daemon]
share_queries = true      # route all MCP sessions to one warm daemon; false: read directly
memory_limit_mb = 1536    # exit cleanly to return RAM past this threshold; 0 disables
log_retention_days = 7    # prune daemon.log entries older than N days; 0 keeps all
```

- **Shared caches (`share_queries`):** Claude Code, Cursor, Zed, Codex, and CLI stay connected at
  once while loading caches and embeddings only once in RAM.
- **Bounded laptop memory (`memory_limit_mb`):** after heavy pulls or rebases, the daemon exits
  cleanly to return RAM while active MCP sessions answer reads in-process with zero dropped tool
  calls.
- **Self-pruning logs (`log_retention_days`):** `daemon.log` prunes itself at startup and every 24
  hours. For stateless CI jobs, set `REM_GRAPH_NO_DAEMON=1`; clear a stale lock with
  `rem-graph unlock .`.

Guide: [Keeping Current](https://remgraph.xyz/docs/guide/keeping-current).

---

## Supported languages <a href="https://remgraph.xyz/docs/reference/languages"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/reference/languages%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Read Supported Languages on remgraph.xyz" /></a>

RemGraph parses 38 code and template language IDs into one unified graph schema:

| Category                   | Supported languages & frameworks                                                                                          |
| :------------------------- | :------------------------------------------------------------------------------------------------------------------------ |
| **Core & Systems**         | Rust · Go · C · C++ · C# · Zig · Swift · Kotlin · Java · Scala · Dart                                                     |
| **Web & Scripting**        | TypeScript · TSX · JavaScript · JSX · Python · Ruby · PHP · Lua · Elixir · OCaml · Haskell · Bash · ArkTS · Pascal · CFML |
| **Templates & Frameworks** | Vue · Svelte · Astro · HTML / Embedded Templates · Godot (`GDScript`, `.tscn`, `.tres`, `project.godot`) · Tauri IPC      |

Tier boundaries and resolution rules:
[Supported Languages](https://remgraph.xyz/docs/reference/languages) · Godot extraction:
[Godot Support](https://remgraph.xyz/docs/reference/godot).

---

## Determinism and safety <a href="https://remgraph.xyz/docs/privacy"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/privacy%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Read Privacy & Local-First on remgraph.xyz" /></a>

RemGraph enforces byte-stable node IDs, canonical golden fixtures, deterministic ordering,
project-contained filesystem access, loopback-only Viewer serving, and fail-closed ambiguity
handling. Incremental `sync` is continuously verified against clean full rebuilds. Static graphs
cannot see reflection, dynamic dispatch, or event buses on their own, which is why
[Business Flows](#flows-keep-changes-inside-the-real-business-pipeline) let you declare those
boundaries explicitly.

See [Data Model](https://remgraph.xyz/docs/dev/data-model),
[Equivalence](https://remgraph.xyz/docs/dev/equivalence), and [`SECURITY.md`](SECURITY.md).

<details>
<summary>Troubleshooting quick reference</summary>

| Symptom                                              | Likely cause                                                 | Fix                                                                                                                      |
| :--------------------------------------------------- | :----------------------------------------------------------- | :----------------------------------------------------------------------------------------------------------------------- |
| `explore` misses a team phrase                       | Phrase not declared, invalid `terms.json`, or model missing  | Add a [term](#terms-map-team-language-to-code-symbols); run `rem-graph terms check -p .` and `rem-graph status . --json` |
| Flow step is `missing`, `ambiguous`, or `moved`      | Symbol renamed or shared across files                        | Run `rem-graph flows check -p .`, then update `symbol` or set `file`                                                     |
| Answer opens with "edited since the last index sync" | Files modified after last sync                               | Read the listed files; run `rem-graph sync .` if no watcher is active                                                    |
| Root `sync` refuses and lists modified paths         | Active child layers exist while `main` worktree is dirty     | Commit or stash on `main`; reads keep answering from the last clean sync                                                 |
| Worktree asks for `init --parent`                    | Branch has no registered layer yet                           | Run `rem-graph init <worktree> --parent <parent>`                                                                        |
| Daemon restarts after a heavy sync                   | Footprint crossed `memory_limit_mb` and recycled RAM cleanly | Raise `memory_limit_mb` (or `0` to disable); inspect `daemon.log`                                                        |
| Stale lock after an abrupt crash                     | Previous daemon exited while holding the lock                | Run `rem-graph unlock .`                                                                                                 |

More diagnostics: [Troubleshooting](https://remgraph.xyz/docs/reference/troubleshooting).

</details>

---

## Development

```bash
git clone https://github.com/HungNguyenThac/rem-graph.git
cd rem-graph
make hooks
make check
```

`make check` (`make ci`) runs the full local verification pipeline; `make ui-check` verifies, tests,
and byte-checks the embedded RemGraph Viewer UI bundle; `make pre-ci` adds release packaging and
smoke tests. Read [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`AGENTS.md`](AGENTS.md) before opening
a pull request.

## Documentation <a href="https://remgraph.xyz/docs/"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Browse Docs on remgraph.xyz" /></a>

Full documentation, guides (EN / ZH / VI), and architecture references live at
**[remgraph.xyz/docs](https://remgraph.xyz/docs/)**:

| Guides (`remgraph.xyz`)                                                                       | Deep References (`remgraph.xyz`)                                                                                                                                                    |
| :-------------------------------------------------------------------------------------------- | :---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [Quick start](https://remgraph.xyz/docs/guide/quick-start) — index & query in 2 minutes       | [Documentation home](https://remgraph.xyz/docs/) — complete docs & guide map                                                                                                        |
| [Layer-Lens](https://remgraph.xyz/docs/guide/layer-lens) — multi-worktree branch isolation    | [Architecture](https://remgraph.xyz/docs/dev/architecture) — workspace & runtime architecture                                                                                       |
| [Terms](https://remgraph.xyz/docs/guide/terms) — domain vocabulary mapping                    | [CLI Reference](https://remgraph.xyz/docs/reference/cli) — complete CLI subcommands, flags & examples                                                                               |
| [Business Flows](https://remgraph.xyz/docs/guide/flows) — declared pipelines & CI checks      | [MCP Reference](https://remgraph.xyz/docs/reference/mcp) — transports, tools & client setup                                                                                         |
| [Agent Guard Hooks](https://remgraph.xyz/docs/guide/hooks) — read/search guards & ponytail    | [Viewer UI Reference](https://remgraph.xyz/docs/reference/ui) — RemGraph Viewer UI reference                                                                                        |
| [RemGraph Viewer UI](https://remgraph.xyz/docs/guide/viewer) — 10-view local UI guide         | [Data Model](https://remgraph.xyz/docs/dev/data-model) — SQLite schema & layered storage                                                                                            |
| [Keeping current](https://remgraph.xyz/docs/guide/keeping-current) — shared daemon & sync     | [Supported Languages](https://remgraph.xyz/docs/reference/languages) — 38 language IDs & boundaries                                                                                 |
| [Configuration](https://remgraph.xyz/docs/guide/configuration) — `config.toml` & env vars     | [Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison) — multi-tool benchmark data                                                                              |
| [Privacy & local-first](https://remgraph.xyz/docs/privacy) — zero telemetry & air-gap posture | [Equivalence](https://remgraph.xyz/docs/dev/equivalence) · [Troubleshooting](https://remgraph.xyz/docs/reference/troubleshooting) · [`UPSTREAM.md`](docs/upstream-sync/UPSTREAM.md) |

## Acknowledgments

RemGraph is derived from [sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust)
(see [`NOTICE`](NOTICE)). Many thanks to [sunerpy](https://github.com/sunerpy) for creating and
maintaining the original Rust implementation that laid the foundation for this project.

## License

MIT — see [`LICENSE-MIT`](LICENSE-MIT).
