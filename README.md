<div align="center">

<a href="#why-remgraph">
  <img src="docs/site/public/rem-graph-logo.svg" width="56" height="56" alt="RemGraph" />
</a>

# RemGraph

**The deterministic code graph engine for developers and AI agents.**

_Millisecond codebase intelligence across every Git branch, in your team's own words._<br />
_Tree-sitter AST · SQLite/FTS5 · Layer-Lens worktrees · 32 MB offline embeddings · Guard Hooks · Local Viewer UI — one native Rust binary._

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
  <a href="#install">Install</a> ·
  <a href="#layer-lens-one-shared-index-for-every-branch-and-agent">Layer-Lens</a> ·
  <a href="#terms-bridge-your-teams-words-to-code-names">Terms</a> ·
  <a href="#flows-keep-every-change-inside-the-real-business-pipeline">Flows</a> ·
  <a href="#agent-guard-hooks-keep-coding-agents-on-the-graph">Guard Hooks</a> ·
  <a href="#remgraph-viewer-ui-visualize-your-codebase-locally">Viewer UI</a> ·
  <a href="#benchmarks">Benchmarks</a> ·
  <a href="#quickstart">Quickstart</a> ·
  <a href="#mcp">MCP</a> ·
  <a href="#documentation">Docs</a>
</p>

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/site/public/rem-graph-overview-dark.svg" />
  <img src="docs/site/public/rem-graph-overview-light.svg" width="960" alt="RemGraph architecture: inputs and domain knowledge flow into a single native Rust binary with MVCC SQLite/FTS5, Layer-Lens, 32 MB offline embeddings, and a shared daemon, serving MCP, CLI, Guard Hooks, and the local Browser Viewer." />
</picture>

</div>

<br />

> [!TIP]
> **Index once. Isolate branches. Inspect flows.**
> Run one shared daemon on `main` so review, planning, and docs agents query a clean codebase graph
> in **9 ms**, while parallel coding agents open isolated `git worktree` layers in **8.1 s / 3.0 MiB**
> — zero LLM calls, zero API keys, and zero source code leaving your machine.

---

## Why RemGraph <a href="https://remgraph.xyz/engine"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/engine%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Explore Engine on remgraph.xyz" /></a>

Coding agents burn context windows running blind `rg` sweeps across large repositories, miss product
vocabulary, stop cold at async event boundaries, and choke developer laptops whenever parallel
`git worktree` sessions duplicate multi-gigabyte indexes.

RemGraph replaces ad-hoc text search with one persistent, local knowledge graph — symbols as
byte-stable nodes, calls, imports, inheritance, and types as resolved edges — shipped inside a
single native Rust binary with bundled SQLite, **38** language/template extractors, and native
stdio/HTTP MCP for **15+** coding agents.

### One local binary, three layers

| Layer                                                                         | Built for                        | What you get                                                                                                                                                            |
| :---------------------------------------------------------------------------- | :------------------------------- | :---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Core Graph Engine**                                                         | Developers & AI agents           | Tree-sitter AST extraction, MVCC SQLite/FTS5, **9 ms p50** `callers`/`impact`, **32 MB** offline CPU embeddings (`potion-code-16M-v2`), Terms Gate, and Business Flows. |
| [**Layer-Lens**](#layer-lens-one-shared-index-for-every-branch-and-agent)     | Parallel `git worktree` branches | One shared SQLite + mmap vector store on `main` with **3.0 MiB / 8.1 s** branch-isolated delta layers per ticket — **980× smaller** than copying the index.             |
| [**RemGraph Viewer UI**](#remgraph-viewer-ui-visualize-your-codebase-locally) | Architecture & flow reviews      | Embedded **10-view** local browser reader on `127.0.0.1` for Symbol trails, Flow strips, Architecture Maps, Business Flows, Query Terms, Layer-Lens, and Dead Code.     |

### Six practical systems on top of the graph

| System                                                                           | Problem solved                                       | Verified outcome                                                             |
| :------------------------------------------------------------------------------- | :--------------------------------------------------- | :--------------------------------------------------------------------------- |
| [**Layer-Lens**](#layer-lens-one-shared-index-for-every-branch-and-agent)        | Parallel worktrees duplicate GB-scale indexes        | **8.1 s · 3.0 MiB** per child layer (**980×** smaller, **10 ms** p50)        |
| [**Terms Gate**](#terms-bridge-your-teams-words-to-code-names)                   | Product specs use team phrases, not symbol names     | **17% → 96%** `explore` hit rate on declared phrases (**0%** held-out drift) |
| [**Business Flows**](#flows-keep-every-change-inside-the-real-business-pipeline) | Static graphs stop at events, queues, UI & e2e specs | **55 / 55** production flows resolved; diff-aware `flows touched` & CI gate  |
| [**Agent Guard Hooks**](#agent-guard-hooks-keep-coding-agents-on-the-graph)      | Agents fall back to `grep` and dump 1,000-line files | **3** project-local hooks across **4** clients (`250`-line / `25K`-char cap) |
| [**RemGraph Viewer UI**](#remgraph-viewer-ui-visualize-your-codebase-locally)    | Reading deep call trees in plain terminal output     | **10** visual views on loopback `127.0.0.1` with SVG & PNG export            |
| [**Shared Daemon**](#shared-daemon-tuned-for-multi-agent-laptops)                | Multiple IDEs and agents fight over DB locks and RAM | **70–525 MiB** sync RAM (**10×–80×** lower), zero-downtime fallback          |

---

## Install <a href="https://remgraph.xyz/download"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/download%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Download RemGraph on remgraph.xyz" /></a>

### Verified release installer

Downloads the matching platform archive, verifies its SHA-256 checksum against `SHA256SUMS`, and
installs the native `rem-graph` binary:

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
([details](https://remgraph.xyz/docs/guide/install#the-semantic-search-model)).

### Build from Git

SQLite is bundled — no system SQLite headers required:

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

## Layer-Lens: one shared index for every branch and agent <a href="https://remgraph.xyz/layer-lens"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/layer-lens%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Explore Layer-Lens on remgraph.xyz" /></a>

Per-folder code indexes break down the moment you spin up parallel `git worktree` sessions.
**Layer-Lens** fixes this at the storage layer: one physical SQLite store and one memory-mapped
vector segment live under `main`, while each branch worktree opens a lightweight, strictly isolated
**lens** onto that shared base.

```text
main                    ── root layer: clean snapshot served by the main daemon
 └─ buffer/<feature>    ── shared feature layer, pinned to main's epoch
     └─ ticket/<f>/1    ── delta layer: stores only rows this branch changes (+3.0 MiB)
```

### How it works

1. **Single physical MVCC store:** Versioned base tables (`l_nodes`, `l_edges`, `l_files`,
   `l_chunks`, …) track `rid`, `layer`, `born`, and `died` alongside `hidden` tombstones and
   `layer_lens` ancestor pins. Child branches store _only_ their own delta rows.
2. **Per-connection SQLite lens, zero query rewrite:** Opening any worktree materializes temporary
   exclusion tables, plain-named views (`nodes`, `edges`, `files`, `chunks`), and `INSTEAD OF`
   triggers. Every CLI command, MCP tool, and Viewer screen runs unchanged at **10 ms** p50.
3. **Shared memory-mapped vector segment:** One 64-byte-aligned segment
   (`vectors/root-<epoch>-<rev>.seg`) is mapped once in RAM and masked by each child's ancestor pin
   — embeddings are never copied per worktree.
4. **Clean-root guard & rebase safety:** While child layers exist, root `sync` only commits from a
   clean `main` worktree so uncommitted scratch edits never leak downward. Child sync pauses cleanly
   during `git merge` or `git rebase` (retrying every 30 s) and re-anchors via
   `rem-graph sync --reanchor` or `[layers] reanchor = "auto"`.

### Measured impact: separate copy vs. Layer-Lens (20-file ticket on a 39,451-file monorepo)

| Metric                                 | Separate full index |                     Layer-Lens child (`init --parent`) | Advantage               |
| :------------------------------------- | ------------------: | -----------------------------------------------------: | :---------------------- |
| Index creation time                    |               261 s |                                              **8.1 s** | **32× faster**          |
| Extra disk space                       |           2,949 MiB |                                            **3.0 MiB** | **980× smaller**        |
| Peak RSS during creation               |             1.4 GiB |                                            **391 MiB** | **3.6× lower RAM**      |
| `callers` latency (p50)                |               10 ms |                                              **10 ms** | Zero view overhead      |
| Branch isolation (`Click 8.1.7` proof) |       Manual copies | **Exact** (`unstyle:591` vs `plain_terminal_text:603`) | Zero cross-branch bleed |

```bash
rem-graph init ~/src/app                                # 1. index main once (root + daemon)
git -C ~/src/app worktree add ../app-t1 -b ticket/f/1
rem-graph init ~/src/app-t1 --parent ~/src/app          # 2. attach child layer (~8.1 s / 3.0 MiB)
rem-graph layers ~/src/app                              # 3. inspect branches, parents, pins & state
rem-graph sync --reanchor ~/src/app-t1                  # 4. advance pin after rebase
rem-graph layers prune --merged -p ~/src/app            # 5. clean up merged branch layers
```

<details>
<summary>Multi-agent workflows unlocked on <code>main</code> and parallel worktrees</summary>

- **Risk & blast-radius audit on `main`:** Review agents query `callers`, `impact`, and `flows`
  against the clean `main` daemon in **9 ms** before a pull request even opens.
- **Grounded ticket & spec authoring on `main`:** Planning agents combine `explore`, `terms`, and
  `flows` to attach exact files, symbols to extend, and `note` constraints from day one.
- **Living architecture docs on `main`:** Documentation agents refresh module maps and onboarding
  guides directly from the deterministic graph instead of letting wikis drift.
- **Concurrent multi-agent ticket delivery:** Run 5–10 isolated `ticket/<feature>/<id>` worktrees
  at **8.1 s / 3.0 MiB** each — full visibility into `main` plus local branch edits, invisible to
  sibling agents and `main`.

</details>

Guide: [Layer-Lens](https://remgraph.xyz/docs/guide/layer-lens) · Schema:
[Data Model](https://remgraph.xyz/docs/dev/data-model#layered-storage) · CLI flags:
[CLI Reference](https://remgraph.xyz/docs/reference/cli#rem-graph-init---parent--child-layers-of-one-index)

---

## Terms: bridge your team's words to code names <a href="https://remgraph.xyz/search"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/search%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Explore Terms Gate on remgraph.xyz" /></a>

Tickets, specs, and Slack threads say `"sign up"`, `"payment slip"`, or `"ansi escape stripping"`,
while the codebase says `EnrollmentController.create`, `ReceiptService`, and `strip_ansi`. A **term**
connects your team's domain language to exact code symbols in one line so `explore` and `semantic`
land on the verified anchor on the first try — with zero LLM calls.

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

### Measured accuracy on a 39,451-file production monorepo

| Query set (84 terms, 328 queries)                | RemGraph (without terms) | RemGraph (with terms) | `sunerpy/codegraph-rust` |
| :----------------------------------------------- | -----------------------: | --------------------: | -----------------------: |
| Declared team phrases (`explore` hit)            |                    17.3% |             **96.4%** |                      10% |
| Declared team phrases (`semantic` top-5 hit)     |                     4.2% |             **71.4%** |                        – |
| Held-out flow phrases without a term (`explore`) |                **23.7%** |             **23.7%** |                       7% |
| 60 commit tasks (plain-English anchor recall)    |                **57.7%** |             **57.7%** |                       7% |

- **Zero distortion on unmapped queries:** Held-out phrases stay identical at **23.7%** — Terms Gate
  only fires when a declared phrase appears, then hands off to BM25/FTS5, the optional **32 MB**
  CPU-only `minishlab/potion-code-16M-v2` static model, and exact tree-sitter graph traversal.
- **Multilingual & diacritic-tolerant:** With `[terms] ignore_diacritics = true`, `cafe` matches
  `café` and unaccented Vietnamese matches accented phrases. Matching operates on whole words (it
  does not segment unspaced Chinese or Japanese text).
- **CI-checked, zero drift:** Run `rem-graph terms check -p .` in CI to fail loudly whenever a
  mapped symbol is renamed or deleted (`rem-graph terms guide` for authoring conventions). Opt out
  of embeddings anytime via `REM_GRAPH_SEMANTIC=0` or `REM_GRAPH_NO_MODEL=1`.

Guide: [Project Terms](https://remgraph.xyz/docs/guide/terms) · Benchmark methodology:
[Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison)

---

## Flows: keep every change inside the real business pipeline <a href="https://remgraph.xyz/docs/guide/flows"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/guide/flows%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Read Business Flows guide on remgraph.xyz" /></a>

Static call graphs stop at runtime boundaries: event buses, queues, dependency-injected interfaces,
UI screens, config files, and end-to-end tests. A **business flow** declares those connected
landmarks once with explicit `note` guardrails right where a contributor or coding agent would
otherwise build a parallel path.

> **Flows vs. Terms:** A **term** answers _"which symbol do these domain words mean?"_ and expands
> search recall. A **flow** answers _"what else belongs to this behavior?"_ once a symbol or flow
> phrase matches — flow `phrases` control flow display and never alter search recall.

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

- **Guardrails surfaced automatically:** Matching a multi-word phrase opens `explore` with
  `### Flows this question names` (steps, `path:line`, `via`, and `note`) ahead of source code.
  `node` and `impact` show step badges; `flows show <id>` and `rem_graph_flow` inspect the full or
  compact `--outline` skeleton.
- **Diff-aware review & CI zero-drift:** Scaffold from any entry symbol with
  `rem-graph flows draft <symbol> -p .`, review touched pipelines before merge with
  `rem-graph flows touched -p . --base origin/main`, and gate CI with `rem-graph flows check -p .`
  (**55 / 55** production flows resolved cleanly on the reference monorepo).
- **Git-tracked team specs:** Store flows in a versioned folder (for example `docs/flows`) via
  `[flows] dir = "docs/flows"` in `.rem-graph/config.toml` — edits take effect immediately with no
  re-sync required.

Guide: [Business Flows](https://remgraph.xyz/docs/guide/flows)

---

## Agent Guard Hooks: keep coding agents on the graph <a href="https://remgraph.xyz/hooks"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/hooks%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Explore Agent Guard Hooks on remgraph.xyz" /></a>

Even with MCP connected, coding agents default to raw `rg`/`grep` loops and full-file reads that
burn context windows. `rem-graph install --target=auto --yes --init` installs **three project-local
hooks** across **Claude Code** (`.claude/`), **Antigravity** (`.agents/`), **Codex** (`.codex/`),
and **Cursor / Grok Build** (`.cursor/`) — with zero edits to global user configs:

| Hook                      | Trigger                                              | What it enforces                                                                                                                                                                                             |
| :------------------------ | :--------------------------------------------------- | :----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **`search-method-guard`** | `PreToolUse` (`Bash`, `Grep`, `explore`, `semantic`) | Redirects structural `rg`/`grep` on indexed code to `rem_graph_search`/`node`/`callers`, blocks single-symbol `explore` misuse, and enforces `maxSnippetLines: 0` on `semantic`.                             |
| **`large-read-guard`**    | `PreToolUse` (`Read`, `read_file`, `view_file`)      | Caps reads over **250 lines** or **25,000 chars** to **200-line** slices; for oversized Markdown (`.md`), runs `rem-graph node <path> --symbols-only --strict` and embeds the heading outline automatically. |
| **`ponytail`**            | `SessionStart`, `UserPromptSubmit`, `SubagentStart`  | Bundled minimal-diff discipline (`lite`, `full` default, `ultra`; `stop ponytail` to pause) that auto-dedupes if you already have Ponytail installed globally.                                               |

Pass `--no-hooks` to skip hook installation, or remove everything cleanly with
`rem-graph uninstall --target=auto --yes`. Guide:
[Agent Guard Hooks](https://remgraph.xyz/docs/guide/hooks).

---

## RemGraph Viewer UI: visualize your codebase locally <a href="https://remgraph.xyz/viewer"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/viewer%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Explore RemGraph Viewer UI on remgraph.xyz" /></a>

Visualize any indexed repository — your own or an unfamiliar one — straight from `.rem-graph/` in
your browser. The entire Svelte bundle is embedded inside the `rem-graph` binary and served strictly
on loopback (`127.0.0.1:4747`) with `Host` and `Origin` verification on every request.

```bash
REM_GRAPH_UI=1 rem-graph ui                # open local viewer on 127.0.0.1:4747
REM_GRAPH_UI=1 rem-graph ui --no-open      # print URL without launching a browser
REM_GRAPH_UI=1 rem-graph ui --read-only    # disable all disk writes (trails, flows, terms)
```

| Priority | View                        | Route                   | What you inspect                                                                                                                              |
| :------: | :-------------------------- | :---------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------- |
|    1     | **Start**                   | `#/`                    | Index composition, high-fan-in symbols, entry points, language breakdown, and live summaries for Flows, Terms, Layer-Lens, and Saved trails.  |
|    2     | **Symbol & Type Hierarchy** | `#/symbol`              | Three-pane reader: callers on the left, verbatim source with call-site gutter links in the center, callees + 3-hop blast radius on the right. |
|    3     | **Execution Flow**          | `#/flow`                | Directed A → B call strips with confidence signals, synthesized boundary hops, and `Ctrl+K / ⌘K` instant path search.                         |
|    4     | **Architecture Map**        | `#/architecture`        | Dependency-layered module map with file-level cycles, cross-module edge counts, and one-click SVG / PNG export.                               |
|    5     | **Business Flows**          | `#/flows`               | Declared end-to-end pipelines grouped by role (`confirmed` vs `hypothetical`) with `via` and `note` guardrails.                               |
|    6     | **Query Terms**             | `#/terms`               | Interactive inspection of `.rem-graph/terms.json`, BM25 + semantic rerank hits, and match provenance.                                         |
|    7     | **Layer-Lens**              | `#/layers`              | Active root and worktree child layers, parent pins, branch isolation state, and delta footprint.                                              |
|    8     | **Dead Code & File**        | `#/dead-code`, `#/file` | Unreferenced symbol audit with explicit exclusions, verbatim file reader, and saved reading trails (`.rem-graph/ui/trails/`).                 |

Guide: [Browser Viewer](https://remgraph.xyz/docs/guide/viewer) · Reference:
[Viewer UI Reference](https://remgraph.xyz/docs/reference/ui)

---

## Shared daemon: tuned for multi-agent laptops <a href="https://remgraph.xyz/docs/guide/keeping-current"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/guide/keeping-current%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Read Keeping Current guide on remgraph.xyz" /></a>

Instead of locking an embedded database to a single client, RemGraph runs **one shared local
daemon** per index (or per region in a layered store). It coordinates live file watching,
incremental sync (**0.65 s** no-op, **1.9 s** single-file edit, **70–525 MiB** peak RAM), warm
query caches, and the 32 MB embedding table under one OS-locked writer.

Three settings in `.rem-graph/config.toml` hot-reload without restarting:

```toml
[daemon]
share_queries = true      # route all MCP sessions to one warm daemon; false: read directly
memory_limit_mb = 1536    # exit cleanly to return RAM past this threshold; 0 disables
log_retention_days = 7    # prune daemon.log entries older than N days; 0 keeps all
```

- **Concurrent IDEs & agents (`share_queries`):** Keep Claude Code, Cursor, Zed, Codex, and CLI
  connected at once while loading caches and embeddings only once in RAM.
- **All-day laptop stability (`memory_limit_mb`):** After large pulls or rebases, the daemon exits
  cleanly to return RAM while active MCP sessions answer reads in-process with **zero dropped tool
  calls**.
- **Unattended `main` hubs (`log_retention_days`):** `daemon.log` prunes itself at startup and
  every 24 hours. For stateless CI jobs, set `REM_GRAPH_NO_DAEMON=1`; clear a stale lock safely with
  `rem-graph unlock .`.

Guide: [Keeping Current](https://remgraph.xyz/docs/guide/keeping-current)

---

## Benchmarks <a href="https://remgraph.xyz/benchmarks"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/benchmarks%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="View Interactive Benchmarks on remgraph.xyz" /></a>

Benchmarked on an Apple M4 Pro (12 cores, 48 GB RAM) across **four pinned public repos** (`fd`,
`express`, `tokio` 93K LOC, `microsoft/TypeScript` 424K LOC) and an **unseen 2.49M LOC private
enterprise monorepo** (11,842 code files, 273K nodes, 842K edges), against `no-mcp`
(`glob` + `rg` + `read`), **CodeGraph TS** ([colbymchenry/codegraph](https://github.com/colbymchenry/codegraph),
`v1.6.7`), **CodeGraph Rust** ([sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust),
`v0.57.1`), and **Jakedismo** ([Jakedismo/codegraph-rust](https://github.com/Jakedismo/codegraph-rust),
`1.0.0`).

### 1. Live AI Agent Token Efficiency (`o200k_base`, isolated MCP sandboxes, 0 tool leaks)

| Benchmark Suite                                                           | Metric                         | [![RemGraph](https://img.shields.io/badge/RemGraph-047857?style=flat-square)](https://remgraph.xyz/benchmarks) |  `no-mcp` (`rg`+`read`)  |  CodeGraph TS (`v1.6.7`)  | CodeGraph Rust (`v0.57.1`) |
| :------------------------------------------------------------------------ | :----------------------------- | :------------------------------------------------------------------------------------------------------------: | :----------------------: | :-----------------------: | :------------------------: |
| **Private Monorepo (2.49M LOC)**<br>_9 tasks: 3 Code · 3 Domain · 3 Flow_ | **Pass rate**                  |                                                   **9 / 9**                                                    |          8 / 9           |           6 / 9           |           9 / 9            |
|                                                                           | **Total API tokens**           |                                           **78,281** _(**−61.2%**)_                                            |         201,603          |     267,352 _(3.4×)_      |      444,907 _(5.7×)_      |
|                                                                           | **Actual content tokens**      |                                           **34,624** _(**−80.9%**)_                                            |         181,449          |     238,621 _(6.9×)_      |     372,504 _(10.8×)_      |
|                                                                           | **Business-flow tasks (3)**    |                                         **23,349 tok** _(**−82.3%**)_                                          |       131,957 tok        |        198,776 tok        |        273,563 tok         |
|                                                                           | **Raw context chars**          |                                                   **87.1K**                                                    |     235.0K _(2.7×)_      |      440.1K _(5.1×)_      |      584.6K _(6.7×)_       |
| **Public `tokio` (93K LOC)**<br>_9 tasks: 6 Code · 3 Domain_              | **Pass / API tokens**          |                                                **9/9 · 63,017**                                                |    9/9 · **52,158**¹     |       9/9 · 80,275        |       9/9 · 119,669        |
|                                                                           | **Content tokens / Raw chars** |                                             **27,663 · 45.3K ch**                                              |    46,465 · 40.2K ch     |    65,852 · 194.4K ch     |     81,233 · 176.2K ch     |
| **Multi-File Research Audit**<br>_2.49M LOC, 10-pt rubric_                | **Quality / API tokens**       |                                      **9.5/10 · 198,937**² _(100% paths)_                                      | 7.5/10 · 232,881 _(88%)_ | 9.5/10 · 319,437 _(100%)_ |      6.5/10 · 206,747      |

_¹ On memorized public repos (`tokio`), `no-mcp` pays zero MCP schema tokens (`52.2K` vs `63.0K` uncached total), while RemGraph still sends **40.5% fewer content tokens** (`27.7K` vs `46.5K`) in fewer turns (`3` vs `4`). On the unseen 2.49M LOC monorepo, `no-mcp` jumps **3.87×** while RemGraph scales **1.24×**._
_² `9.5/10` at `198,937` tokens was measured on RemGraph `v0.63` + Terms/Flows/Guard Hooks; see [Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison) for single-shot Round 3 notes._

### 2. Indexing, Query Latency, RAM & Capabilities

| Dimension                                    | [![RemGraph](https://img.shields.io/badge/RemGraph-047857?style=flat-square)](https://remgraph.xyz/benchmarks) | CodeGraph TS (`v1.6.7`)            | CodeGraph Rust (`v0.57.1`)          | Jakedismo (`1.0.0`)                |
| :------------------------------------------- | :------------------------------------------------------------------------------------------------------------- | :--------------------------------- | :---------------------------------- | :--------------------------------- |
| **Runtime & footprint**                      | **Native Rust · 61.3 MiB · 7.8 ms** startup                                                                    | Node 22 + WASM · 233.4 MiB · 74 ms | Native Rust · 63.0 MiB · **7.1 ms** | Native Rust + SurrealKV · 62.6 MiB |
| **External LLM / API required**              | **No** (100% local CPU + 32 MB offline embeddings)                                                             | No                                 | No                                  | Yes (LLM-bound queries)            |
| **MCP `tools/list` schema (`o200k`)**        | **1,025 tok** (5 tools) / 1,197 (6 w/ flows)                                                                   | **465 tok** (1 tool)               | 1,378 tok (4 tools)                 | 940 tok (4 tools)                  |
| **`callers` / `impact` p50 (424K LOC)**      | **13.7 ms / 15.9 ms** (**11–12 MiB** RSS)                                                                      | 94.8 ms / 94.7 ms (65–67 MiB)      | 125.9 ms / 128.4 ms (173 MiB)       | Non-deterministic                  |
| **`node` / `search` p50 (424K LOC)**         | **13.1 ms / 11.9 ms**                                                                                          | 118.9 ms / 93.0 ms                 | 29.3 ms / 29.1 ms                   | –                                  |
| **`explore` p50 (`--skeleton`)**             | **136 ms** (424K) · **18.9 ms** dir (2.49M)                                                                    | 511 ms (338 MiB RSS)               | 204 ms (177 MiB RSS)                | –                                  |
| **Cold index — `TypeScript` (424K LOC)**     | **17.9 s** (AST) / **22.0 s** (+sem, 624 MiB)                                                                  | 86.0 s (1.84 GiB RSS)              | **14.8 s** (AST-only, 507 MiB)      | **Timeout (>180 s)**               |
| **Cold index — 2.49M LOC (Peak RAM · Wall)** | **1.09 GiB** · 157–195 s _(+100% semantic)_                                                                    | 5.62 GiB · **60.1 s** _(AST-only)_ | 1.53 GiB · 115.5 s _(AST-only)_     | Did not finish                     |
| **Incremental `sync` (424K: 1 / 10 files)**  | **60–68 ms / 6.2 s** (522 MiB)                                                                                 | 173.7 s / **Timeout (>180 s)**     | 185 ms / 19.4 s (1.0 GiB)           | –                                  |
| **Multi-worktree (`layer-lens`)**            | **Yes** (**8.1 s · +3.0 MiB**, 980× smaller)                                                                   | No (full copy per worktree)        | No (full copy per worktree)         | No                                 |
| **Domain `terms`, `flows` & Guard Hooks**    | **Yes** (17% → 96% hit, CI checks, 3 hooks)                                                                    | No                                 | No                                  | No                                 |
| **`callers` graph parity (Jaccard)**         | **1.000** vs CodeGraph Rust (all 4 public repos)                                                               | 0.498–0.942                        | 1.000 (reference)                   | –                                  |

Interactive charts & task breakdown: [remgraph.xyz/benchmarks](https://remgraph.xyz/benchmarks) ·
Full methodology & raw runs: [Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison).

---

## Supported languages <a href="https://remgraph.xyz/docs/reference/languages"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/reference/languages%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Read Supported Languages on remgraph.xyz" /></a>

RemGraph parses **38 code and template language IDs** into one unified graph schema:

| Category                   | Supported languages & frameworks                                                                                          |
| :------------------------- | :------------------------------------------------------------------------------------------------------------------------ |
| **Core & Systems**         | Rust · Go · C · C++ · C# · Zig · Swift · Kotlin · Java · Scala · Dart                                                     |
| **Web & Scripting**        | TypeScript · TSX · JavaScript · JSX · Python · Ruby · PHP · Lua · Elixir · OCaml · Haskell · Bash · ArkTS · Pascal · CFML |
| **Templates & Frameworks** | Vue · Svelte · Astro · HTML / Embedded Templates · Godot (`GDScript`, `.tscn`, `.tres`, `project.godot`) · Tauri IPC      |

Tier boundaries and resolution rules: [Supported Languages](https://remgraph.xyz/docs/reference/languages) · Godot extraction:
[Godot Support](https://remgraph.xyz/docs/reference/godot).

---

## Quickstart <a href="https://remgraph.xyz/docs/guide/quick-start"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/guide/quick-start%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Read Quick Start on remgraph.xyz" /></a>

```bash
cd /path/to/project
rem-graph init .                                        # build index (files, nodes, edges)
rem-graph status .                                      # compact health check (-v / --json for details)
rem-graph search "main" -p .                            # exact symbol matches with file & line
rem-graph explore "startup and configuration flow" -p . # verbatim source + call trails + flows
REM_GRAPH_UI=1 rem-graph ui                             # open 10-view local browser viewer
```

Pick the right query for what you already know:

| What you know                     | Command                                                    |
| :-------------------------------- | :--------------------------------------------------------- |
| An exact symbol name              | `search`, `node`, `callers`, `callees`, `impact`           |
| The behavior, not the symbol name | `semantic`, then feed returned symbols into graph commands |
| "How does X work" across files    | `explore` with one plain sentence or 2–4 identifiers       |
| The business workflow             | `flows list` · `flows show <id>` · `flows touched`         |
| Visual exploration & module map   | `REM_GRAPH_UI=1 rem-graph ui`                              |

For the full list of lifecycle, query, flows, terms, and Layer-Lens commands, see the
[CLI Reference](https://remgraph.xyz/docs/reference/cli) under [Documentation](#documentation).

---

## MCP <a href="https://remgraph.xyz/docs/reference/mcp"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/reference/mcp%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Read MCP Reference on remgraph.xyz" /></a>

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
  stateless `2026-07-28`. Customize exposed tools via `REM_GRAPH_MCP_TOOLS`
  ([MCP Reference](https://remgraph.xyz/docs/reference/mcp)).

---

## Agents and IDEs <a href="https://remgraph.xyz/docs/guide/agents"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/guide/agents%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Read Agents Guide on remgraph.xyz" /></a>

Install project-local MCP configuration, the embedded agent skill, root instructions (`AGENTS.md`
and `CLAUDE.md`), and all three [Agent Guard Hooks](#agent-guard-hooks-keep-coding-agents-on-the-graph)
for detected clients (**Claude Code**, **Antigravity**, **Codex**, **Cursor / Grok Build**) and
initialize the index in one step (`rem-graph install` is project-local only and never touches
user-wide configs):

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
   `rem-graph` is missing, run
   `curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh`
   (macOS/Linux) or
   `irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex`
   (Windows).
2. **Run one-shot project setup from the repo root:**
   `rem-graph install --target=auto --yes --init` (or explicit
   `--target=claude,antigravity,codex,grok-build`).
3. **Verify everything is in place:**
   - Index: `rem-graph status .` prints `OK (...)` (pass `-v` or `--json` for full stats; read and
     search guards activate once `.rem-graph/rem-graph.db` or `.rem-graph/layer.json` exists).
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

**Optional Claude Code plugin distribution:**

```text
/plugin marketplace add HungNguyenThac/rem-graph
/plugin install large-read-guard@rem-graph-tools
/reload-plugins
```

**Manage the embedded agent skill after upgrades:**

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

Integration references: [CLI Reference](https://remgraph.xyz/docs/reference/cli), [MCP Reference](https://remgraph.xyz/docs/reference/mcp), and
[`editors/zed/README.md`](editors/zed/README.md).

---

## Determinism & safety <a href="https://remgraph.xyz/docs/privacy"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/privacy%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Read Privacy & Local-First on remgraph.xyz" /></a>

RemGraph enforces byte-stable node IDs, canonical golden fixtures, SQLite schema parity,
deterministic ordering, project-contained filesystem access, loopback-only Viewer UI serving, and
fail-closed ambiguity handling. Incremental `sync` is continuously verified against clean full
rebuilds. Static graphs cannot observe reflection, dynamic dispatch, or event buses on their own —
declare [business flows](#flows-keep-every-change-inside-the-real-business-pipeline) to document
those boundaries explicitly. See [Data Model](https://remgraph.xyz/docs/dev/data-model),
[Equivalence](https://remgraph.xyz/docs/dev/equivalence), and [`SECURITY.md`](SECURITY.md).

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
and byte-checks the embedded Viewer UI bundle; `make pre-ci` adds release packaging and smoke tests.
Read [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`AGENTS.md`](AGENTS.md) before opening a pull
request.

## Documentation <a href="https://remgraph.xyz/docs/"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Browse Docs on remgraph.xyz" /></a>

Full documentation, interactive guides (EN / ZH / VI), and architecture references live at
**[remgraph.xyz/docs](https://remgraph.xyz/docs/)**:

| Guides (`remgraph.xyz`)                                                                       | Deep References (`remgraph.xyz`)                                                                                                                                                    |
| :-------------------------------------------------------------------------------------------- | :---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [Quick start](https://remgraph.xyz/docs/guide/quick-start) — index & query in 2 minutes       | [Documentation home](https://remgraph.xyz/docs/) — complete docs & guide map                                                                                                        |
| [Layer-Lens](https://remgraph.xyz/docs/guide/layer-lens) — multi-worktree branch isolation    | [Architecture](https://remgraph.xyz/docs/dev/architecture) — workspace & runtime architecture                                                                                       |
| [Project terms](https://remgraph.xyz/docs/guide/terms) — domain vocabulary mapping            | [CLI Reference](https://remgraph.xyz/docs/reference/cli) — complete CLI subcommands, flags & examples                                                                               |
| [Business flows](https://remgraph.xyz/docs/guide/flows) — declared pipelines & CI checks      | [MCP Reference](https://remgraph.xyz/docs/reference/mcp) — transports, tools & client setup                                                                                         |
| [Agent Guard Hooks](https://remgraph.xyz/docs/guide/hooks) — read/search guards & ponytail    | [Browser Viewer Reference](https://remgraph.xyz/docs/reference/ui) — RemGraph Viewer UI reference                                                                                   |
| [Browser Viewer](https://remgraph.xyz/docs/guide/viewer) — 10-view local UI guide             | [Data Model](https://remgraph.xyz/docs/dev/data-model) — SQLite schema & layered storage                                                                                            |
| [Keeping current](https://remgraph.xyz/docs/guide/keeping-current) — shared daemon & sync     | [Supported Languages](https://remgraph.xyz/docs/reference/languages) — 38 language IDs & boundaries                                                                                 |
| [Configuration](https://remgraph.xyz/docs/guide/configuration) — `config.toml` & env vars     | [Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison) — three-way benchmark data                                                                               |
| [Privacy & local-first](https://remgraph.xyz/docs/privacy) — zero telemetry & air-gap posture | [Equivalence](https://remgraph.xyz/docs/dev/equivalence) · [Troubleshooting](https://remgraph.xyz/docs/reference/troubleshooting) · [`UPSTREAM.md`](docs/upstream-sync/UPSTREAM.md) |

## Acknowledgments

RemGraph is derived from [sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust)
(see [`NOTICE`](NOTICE)). Many thanks to [sunerpy](https://github.com/sunerpy) for creating and
maintaining the original Rust implementation that laid the foundation for this project.

## License

MIT — see [`LICENSE-MIT`](LICENSE-MIT).
