---
description: Trace symbols, callers and the impact of code changes locally.
pageClass: rg-home
aside: false
---

<script setup>
import BlueprintScene from "../.vitepress/theme/components/BlueprintScene.vue";
import HeroIsometricDemo from "../.vitepress/theme/components/HeroIsometricDemo.vue";
</script>

# RemGraph

**When removing terminal color, which function calls `strip_ansi`?**

RemGraph indexes your code locally so developers can query it from the terminal and coding agents can query the same graph through MCP. Watch the conceptual multi-agent use-case demo first, then follow one reproducible Click 8.1.7 (`874ca2bc`) query across four fixed stations on one shared 30° isometric blueprint: **A** is stock Click 8.1.7 (`main`), and **B** is a comparison worktree at the same commit with an illustrative patch (not a Click release). Diamond lines are map paths between fixed stations, not call edges.

[Install](#install) · [Install guide](../../docs/site/en/guide/install.md) · [Documentation](./docs/index.md) · [CLI](../../docs/cli.md) · [MCP](../../docs/mcp.md)

<HeroIsometricDemo />

## 1. Terms: start from plain language

<BlueprintScene
  scene="terms"
  alt="Station 1 (Terms): in both Click 8.1.7 worktree A and worktree B, the query term plain terminal output passes through the Terms Gate and resolves to strip_ansi at src/click/_compat.py:485."
  caption="Looking for “plain terminal output”? In both worktrees, that term points to strip_ansi." />

Run `rem-graph explore 'plain terminal output' --max-files 1 -p A` (and repeat with `-p B`). In both worktrees, the output starts with:

```text
Terms applied: "plain terminal output" → strip_ansi.
```

Both A and B resolve the term to `strip_ansi` at `src/click/_compat.py:485`. Next, check whether the declared call order still matches the index at Flows. [Install](#install)

## 2. Flows: does the declared order match observed calls?

<BlueprintScene
  scene="flows"
  alt="Station 2 (Flows): flow plain-output declares step 1 [entry] unstyle at src/click/termui.py:591 and step 2 [logic] strip_ansi at src/click/_compat.py:485. Worktree A shows Observed calls (index): 1 -> 2, while worktree B has no direct 1 -> 2 edge."
  caption="Flow plain-output declares step 1 unstyle and step 2 strip_ansi; worktree A records the direct 1 -> 2 call edge, while worktree B does not." />

Run `rem-graph flows show plain-output -p A`, then compare with `-p B`:

- **Worktree A (`main`):** declares `1. [entry] unstyle` (`src/click/termui.py:591`) and `2. [logic] strip_ansi` (`src/click/_compat.py:485`), followed by `Observed calls (index): 1 -> 2`.
- **Worktree B (`fixture/plain-output`):** keeps both declared steps, with no direct `Observed calls (index): 1 -> 2` line.

Move to Layer-Lens to see what calls `strip_ansi` directly in B. [Install](#install)

## 3. Layer-Lens: keep the target fixed, compare direct callers

<BlueprintScene
  scene="layer-lens"
  alt="Station 3 (Layer-Lens): target strip_ansi at src/click/_compat.py:485 stays unchanged with 10 affected symbols in both worktrees, while the direct caller in src/click/termui.py shifts from unstyle:591 in worktree A to plain_terminal_text:603 in worktree B."
  caption="Same strip_ansi, different direct caller in termui.py: unstyle in A, plain_terminal_text in B." />

Run `rem-graph impact strip_ansi --depth 1 --file src/click/_compat.py -p A`, then switch `-p A` to `-p B`:

- **Unchanged in A and B:** target `strip_ansi` at `src/click/_compat.py:485`, `10 affected symbols` total.
- **Worktree A (`main`):** direct caller in `src/click/termui.py` is `unstyle:591`.
- **Worktree B (`fixture/plain-output`):** direct caller in `src/click/termui.py` is `plain_terminal_text:603`.

Depth 1 lists direct callers of `strip_ansi`; it does not claim that `unstyle` was removed. [Install](#install)

## 4. Overview: rerun from CLI or query over MCP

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
- [Install](#install)

## Install

Linux / macOS (downloads a release binary and verifies SHA-256):

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

Windows (PowerShell 5.1+):

```powershell
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

Or build from source with Cargo:

```sh
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
```

Next steps: [Full install guide](../../docs/site/en/guide/install.md) · [Quick start](../../docs/site/en/guide/quick-start.md) · [Coding agents](../../docs/site/en/guide/agents.md) · [Documentation](./docs/index.md)
