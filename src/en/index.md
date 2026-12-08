---
description: Local-first deterministic code graph, project vocabulary, business flows, and branch-isolated Layer-Lens for developers and coding agents.
pageClass: rg-home
aside: false
---

<script setup>
import HomeHero from "../.vitepress/theme/components/HomeHero.vue";
import ArchitectureShowcase from "../.vitepress/theme/components/ArchitectureShowcase.vue";
import BlueprintScene from "../.vitepress/theme/components/BlueprintScene.vue";
import LayerLensCompare from "../.vitepress/theme/components/LayerLensCompare.vue";
</script>

<HomeHero
  locale="en"
  install-anchor="#install"
  install-guide-href="/en/docs/guide/install"
  docs-href="/en/docs/"
  cli-href="/en/docs/reference/cli"
  mcp-href="/en/docs/reference/mcp"
  tagline="Local code graph, project vocabulary, and branch-isolated Layer-Lens."
  subtitle="Index a repository once with tree-sitter into local SQLite/FTS5 so developers query from the CLI and coding agents query the exact same graph over MCP—with zero LLM calls and isolated per-worktree layers."
  install-cta="Install RemGraph"
  docs-cta="Read Documentation"
  install-guide-label="Install guide"
  cli-label="CLI Reference"
  mcp-label="MCP Reference" />

<ArchitectureShowcase />

<section class="rg-walkthrough-intro" aria-labelledby="walkthrough-heading">
  <p class="rg-section-eyebrow">REPRODUCIBLE CLI &amp; MCP WALKTHROUGH · CLICK 8.1.7 (874ca2bc)</p>
  <h2 id="walkthrough-heading" class="rg-section-title">When removing terminal color, which function calls <code>strip_ansi</code>?</h2>
  <p class="rg-section-desc">
    Every output below comes from a reproducible local run on stock Click 8.1.7 (<strong>Worktree A · <code>main</code></strong>) compared against a child worktree at the same commit with an illustrative patch (<strong>Worktree B · <code>fixture/plain-output</code></strong>). Diamond lines in the blueprint show map paths between fixed stations, not call edges.
  </p>
</section>

<div class="rg-step-card">

### 1. Terms: start from plain language

<BlueprintScene
  scene="terms"
  alt="Station 1 (Terms): in both Click 8.1.7 worktree A and worktree B, the query term plain terminal output passes through the Terms Gate and resolves to strip_ansi at src/click/_compat.py:485."
  caption="Looking for “plain terminal output”? In both worktrees, that term points to strip_ansi." />

Run `rem-graph explore 'plain terminal output' --max-files 1 -p A` (and repeat with `-p B`). In both worktrees, the output starts with:

```text
Terms applied: "plain terminal output" → strip_ansi.
```

Both A and B resolve the term to `strip_ansi` at `src/click/_compat.py:485`. Next, verify whether the declared flow order still matches observed index edges. [Jump to Install](#install)

</div>

<div class="rg-step-card">

### 2. Flows: does the declared order match observed calls?

<BlueprintScene
  scene="flows"
  alt="Station 2 (Flows): flow plain-output declares step 1 [entry] unstyle at src/click/termui.py:591 and step 2 [logic] strip_ansi at src/click/_compat.py:485. Worktree A shows Observed calls (index): 1 -> 2, while worktree B has no direct 1 -> 2 edge."
  caption="Flow plain-output declares step 1 unstyle and step 2 strip_ansi; worktree A records the direct 1 -> 2 call edge, while worktree B does not." />

Run `rem-graph flows show plain-output -p A`, then compare with `-p B`:

- **Worktree A (`main`):** declares `1. [entry] unstyle` (`src/click/termui.py:591`) and `2. [logic] strip_ansi` (`src/click/_compat.py:485`), followed by `Observed calls (index): 1 -> 2`.
- **Worktree B (`fixture/plain-output`):** keeps both declared steps, with no direct `Observed calls (index): 1 -> 2` line.

Move to Layer-Lens to see what calls `strip_ansi` directly in worktree B. [Jump to Install](#install)

</div>

<div class="rg-step-card">

### 3. Layer-Lens: keep the target fixed, compare direct callers

<LayerLensCompare
  locale="en"
  alt="Station 3 (Layer-Lens): target strip_ansi at src/click/_compat.py:485 stays unchanged with 10 affected symbols in both worktrees, while the direct caller in src/click/termui.py shifts from unstyle:591 in worktree A to plain_terminal_text:603 in worktree B."
  caption="Same strip_ansi, different direct caller in termui.py: unstyle in A, plain_terminal_text in B." />

Run `rem-graph impact strip_ansi --depth 1 --file src/click/_compat.py -p A`, then switch `-p A` to `-p B`:

- **Unchanged in A and B:** target `strip_ansi` at `src/click/_compat.py:485`, `10 affected symbols` total.
- **Worktree A (`main`):** direct caller in `src/click/termui.py` is `unstyle:591`.
- **Worktree B (`fixture/plain-output`):** direct caller in `src/click/termui.py` is `plain_terminal_text:603`.

Depth 1 lists direct callers of `strip_ansi`; it does not claim that `unstyle` was removed. [Jump to Install](#install)

</div>

<div class="rg-step-card">

### 4. CLI & MCP: one engine for humans and coding agents

<BlueprintScene
  scene="overview"
  alt="Station 4 (Overview — CLI / MCP): full 4-station isometric diamond connecting Terms, Flows, Layer-Lens and CLI / MCP, with the agent positioned at CLI / MCP to inspect plain-output via rem-graph flows show plain-output -p B or the rem_graph_flow MCP tool."
  caption="All four stations share one map: inspect flow plain-output from the terminal via CLI or from an agent via MCP tool rem_graph_flow." />

The `impact` output for worktree B ends with the flow link:

```text
- `plain-output` Remove terminal styling — step 2/2 [logic] strip_ansi
Whole flow: `rem_graph_flow` with `id` (CLI: `rem-graph flows show <id>`).
```

Continue with `rem-graph flows show plain-output -p B`, or invoke the MCP tool `rem_graph_flow` with `id: plain-output` against worktree B (the verified T2 evidence transcript records CLI invocations rather than a live MCP session).

- [CLI reference](../../docs/cli.md)
- [MCP reference](../../docs/mcp.md)
- [Jump to Install](#install)

</div>

<section class="rg-install-section">
  <p class="rg-section-eyebrow">GET STARTED IN SECONDS</p>

## Install

<div class="rg-install-grid">
<div class="rg-install-card">

### Linux / macOS

Downloads a release binary and verifies SHA-256:

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

</div>
<div class="rg-install-card">

### Windows (PowerShell 5.1+)

Downloads a release binary and verifies SHA-256:

```powershell
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

</div>
<div class="rg-install-card">

### Cargo (from source)

Builds directly from Git with locked dependencies:

```sh
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
```

</div>
</div>

<div class="rg-next-grid">
  <a class="rg-next-card" href="/en/docs/guide/install">
    <strong>Full Install Guide</strong>
    <span>Checksum verification, semantic model setup, and version pinning.</span>
  </a>
  <a class="rg-next-card" href="/en/docs/guide/quick-start">
    <strong>Quick Start</strong>
    <span>Index your first repository and run explore, callers, and impact.</span>
  </a>
  <a class="rg-next-card" href="/en/docs/guide/agents">
    <strong>Coding Agents &amp; MCP</strong>
    <span>Connect Claude Code, Cursor, Zed, Codex, Copilot, and Kiro.</span>
  </a>
  <a class="rg-next-card" href="/en/docs/">
    <strong>Documentation</strong>
    <span>Browse guides, CLI &amp; MCP references, architecture, and benchmarks.</span>
  </a>
</div>

</section>
