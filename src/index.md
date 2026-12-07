---
description: 在本机查询代码符号、调用关系和变更影响。
pageClass: rg-home
aside: false
---

<script setup>
import BlueprintScene from "./.vitepress/theme/components/BlueprintScene.vue";
import HeroIsometricDemo from "./.vitepress/theme/components/HeroIsometricDemo.vue";
</script>

# RemGraph

**去除终端颜色样式时，哪个函数调用了 `strip_ansi`？**

RemGraph 在本机为代码建立索引，让开发者通过命令行、让编码助手通过 MCP 查询同一份代码图谱。下面先通过概念演示视频了解多代理工作流，再用 Click 8.1.7（`874ca2bc`）的一条可复现查询，沿着同一张 30° 等轴测蓝图上的四个固定站点追踪结果：**A** 是原版 Click 8.1.7（`main`），**B** 是同一提交上带示例补丁的对比工作树（并非 Click 发布版本）。菱形边是四个固定站点之间的地图路径，不是函数调用边。

[安装](#安装) · [安装指南](../docs/site/guide/install.md) · [阅读文档](./docs/index.md) · [CLI (English)](../docs/cli.md) · [MCP (English)](../docs/mcp.md)

<HeroIsometricDemo />

## 1. Terms：从自然语言出发

<BlueprintScene
  scene="terms"
  alt="站点 1（Terms）：在 Click 8.1.7 工作树 A 与工作树 B 中，术语 plain terminal output 均通过 Terms Gate 指向 src/click/_compat.py:485 的 strip_ansi。"
  caption="想找“无终端样式的输出”？在两个工作树中，术语 plain terminal output 都指向 strip_ansi。" />

运行 `rem-graph explore 'plain terminal output' --max-files 1 -p A`（再换 `-p B` 重复一次）。两个工作树的输出开头都是：

```text
Terms applied: "plain terminal output" → strip_ansi.
```

A 与 B 都将该术语解析到 `src/click/_compat.py:485` 的 `strip_ansi`。接下来到 Flows 检查声明顺序是否与索引中的实际调用一致。[安装](#安装)

## 2. Flows：声明顺序是否与实际调用一致？

<BlueprintScene
  scene="flows"
  alt="站点 2（Flows）：流程 plain-output 声明了第 1 步 [entry] unstyle（src/click/termui.py:591）和第 2 步 [logic] strip_ansi（src/click/_compat.py:485）。工作树 A 记录了 Observed calls (index): 1 -> 2，工作树 B 则没有这条直接调用边。"
  caption="流程 plain-output 声明了 unstyle 到 strip_ansi 两步；工作树 A 的索引观测到直接调用 1 -> 2，工作树 B 中该直接边消失。" />

运行 `rem-graph flows show plain-output -p A`，再对比 `-p B`：

- **工作树 A（`main`）：** 声明步骤 `1. [entry] unstyle`（`src/click/termui.py:591`）和 `2. [logic] strip_ansi`（`src/click/_compat.py:485`），并带有索引证据 `Observed calls (index): 1 -> 2`。
- **工作树 B（`fixture/plain-output`）：** 两步声明仍在，但没有 `Observed calls (index): 1 -> 2` 这条直接调用边。

前往 Layer-Lens 查看工作树 B 中究竟是谁直接调用了 `strip_ansi`。[安装](#安装)

## 3. Layer-Lens：固定目标，对比直接调用方

<BlueprintScene
  scene="layer-lens"
  alt="站点 3（Layer-Lens）：目标符号 strip_ansi（src/click/_compat.py:485，共 10 个受影响符号）在两个工作树中保持不变，而 src/click/termui.py 中的直接调用方从工作树 A 的 unstyle:591 变为工作树 B 的 plain_terminal_text:603。"
  caption="目标仍是 strip_ansi。在 termui.py 中，直接调用它的函数从 A 的 unstyle 变成了 B 的 plain_terminal_text。" />

运行 `rem-graph impact strip_ansi --depth 1 --file src/click/_compat.py -p A`，再把 `-p A` 换成 `-p B`：

- **A 与 B 保持一致：** 目标均为 `src/click/_compat.py:485` 的 `strip_ansi`，受影响符号均为 10 个。
- **工作树 A（`main`）：** `src/click/termui.py` 中的直接调用方是 `unstyle:591`。
- **工作树 B（`fixture/plain-output`）：** `src/click/termui.py` 中的直接调用方是 `plain_terminal_text:603`。

Depth 1 只列出 `strip_ansi` 的直接调用方，并不表示 `unstyle` 已被删除。[安装](#安装)

## 4. 全景：通过 CLI 复现，或经由 MCP 查询

<BlueprintScene
  scene="overview"
  alt="站点 4（全景 — CLI / MCP）：完整展示 Terms、Flows、Layer-Lens 与 CLI / MCP 四个固定站点组成的等轴测菱形蓝图，代理位于 CLI / MCP 站点，可通过 rem-graph flows show plain-output -p B 或 rem_graph_flow 工具继续排查。"
  caption="四个站点位于同一张蓝图：可通过 CLI 命令在终端查看 plain-output，或让编码助手通过 MCP 工具 rem_graph_flow 查询同一流程。" />

工作树 B 的 `impact` 输出末尾直接给出了所属流程和打开方式：

```text
- `plain-output` Remove terminal styling — step 2/2 [logic] strip_ansi
Whole flow: `rem_graph_flow` with `id` (CLI: `rem-graph flows show <id>`).
```

可以继续运行 `rem-graph flows show plain-output -p B`，或在工作树 B 中调用 MCP 工具 `rem_graph_flow`（参数 `id: plain-output`；已核验的 T2 记录为 CLI 实测输出，未录制 MCP 实时会话）。

- [CLI 参考（English）](../docs/cli.md)
- [MCP 参考（English）](../docs/mcp.md)
- [安装](#安装)

## 安装

Linux / macOS（下载发布包并校验 SHA-256）：

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

Windows（PowerShell 5.1+）：

```powershell
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

或使用 Cargo 从源码构建：

```sh
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
```

下一步：[完整安装指南](../docs/site/guide/install.md) · [快速上手](../docs/site/guide/quick-start.md) · [接入编码助手](../docs/site/guide/agents.md) · [阅读文档](./docs/index.md)
