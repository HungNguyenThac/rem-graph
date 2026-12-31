<div align="center">

<a href="#为什么选择-remgraph">
  <img src="../site/public/rem-graph-logo.svg" width="56" height="56" alt="RemGraph" />
</a>

# RemGraph

**面向 AI coding agent 与开发者的本地代码图谱引擎。**

_将 API Token 成本降低 61% 并保持上下文精简。100% 本机运行、零数据外泄，依托确定性调用图、团队术语与可验证业务流。_<br />
_单一原生 Rust 二进制：毫秒级查询、Layer-Lens 多分支隔离工作树、离线语义检索、约束 agent 的 Guard Hooks 与本地 Viewer UI。_

<p>
  <a href="https://remgraph.xyz/zh/"><img src="https://img.shields.io/badge/website-remgraph.xyz-047857?style=flat-square" alt="Website: remgraph.xyz" /></a>
  <a href="https://github.com/HungNguyenThac/rem-graph/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/HungNguyenThac/rem-graph/ci.yml?branch=main&style=flat-square&label=CI&color=047857" alt="CI" /></a>
  <a href="https://github.com/HungNguyenThac/rem-graph/releases"><img src="https://img.shields.io/github/v/release/HungNguyenThac/rem-graph?style=flat-square&color=0f766e" alt="Release" /></a>
  <a href="https://codecov.io/gh/HungNguyenThac/rem-graph"><img src="https://img.shields.io/codecov/c/github/HungNguyenThac/rem-graph/main?style=flat-square&color=047857" alt="Codecov" /></a>
  <a href="https://remgraph.xyz/docs/reference/languages"><img src="https://img.shields.io/badge/languages-38%20IDs-0f766e?style=flat-square" alt="38 Language IDs" /></a>
  <a href="https://remgraph.xyz/docs/reference/mcp"><img src="https://img.shields.io/badge/MCP-15%2B%20agents-047857?style=flat-square" alt="15+ MCP Agents" /></a>
  <a href="../../LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT-334155?style=flat-square" alt="MIT License" /></a>
</p>

<p>
  <a href="../../README.md">English</a> · <strong>简体中文</strong> · <a href="README.vi.md">Tiếng Việt</a> · <a href="https://remgraph.xyz/zh/docs/">remgraph.xyz/zh/docs</a>
</p>

<p>
  <a href="#为什么选择-remgraph">为什么选择 RemGraph</a> ·
  <a href="#应用场景">应用场景</a> ·
  <a href="#安装">安装</a> ·
  <a href="#快速上手">快速上手</a> ·
  <a href="#mcp">MCP</a> ·
  <a href="#agents-与-ide">Agents 与 IDE</a> ·
  <a href="#基准测试">基准测试</a> ·
  <a href="#layer-lens跨-git-worktree-的共享索引">Layer-Lens</a> ·
  <a href="#terms把团队业务语言映射到代码-symbol">Terms</a> ·
  <a href="#flows让改动落在真实的业务主流程内">Flows</a> ·
  <a href="#agent-guard-hooks让-coding-agent-始终基于图谱工作">Guard Hooks</a> ·
  <a href="#remgraph-viewer-ui在本地查看代码图谱">Viewer UI</a> ·
  <a href="#文档">文档</a>
</p>

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../site/public/rem-graph-overview-dark.svg" />
  <img src="../site/public/rem-graph-overview-light.svg" width="960" alt="RemGraph 架构：源码与领域规格汇入单一原生 Rust 二进制，内置 MVCC SQLite/FTS5、Layer-Lens、离线词向量与共享 daemon，统一服务 MCP、CLI、Guard Hooks 与 RemGraph Viewer UI。" />
</picture>

</div>

<br />

> [!TIP]
> **一次索引，分支隔离，流程清晰。**
> 在 `main` 上运行单个共享 daemon，按需以 8.1 s / 3.0 MiB 挂载相互隔离的 `git worktree` 子层。
> 在 Harbor 0.28.0 的 12 项真实任务实测中（`sculta` 95.7K LOC Rust + `enterprise-private` 2.49M LOC
> TS），RemGraph 在 Hydrogen High 上节省 **52.6%** Token、在 Neon Medium 上节省 **61.2%** Token，
> 双模型均达到 **12/12** 通过率，全程零 LLM 调用、零 API Key，源码不离开本机。

---

## 为什么选择 RemGraph <a href="https://remgraph.xyz/zh/engine"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/engine%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 了解引擎" /></a>

Coding agent 在大型代码库里经常靠宽泛的 `rg` 循环反复试探，很快就把上下文窗口烧光。它们不认识团
队的业务说法，遇到异步事件或消息队列就断掉调用链；一旦并行开启多个 `git worktree`，重复的 GB 级
索引又会迅速吃满本机内存。

RemGraph 用持久化本地代码图谱替代临时文本检索。符号按字节稳定编码为节点，调用、导入、继承与类型
关系解析为边。全部能力打包在一个原生 Rust 二进制中，内置 SQLite、38 种语言与模板解析器、可选的
32 MB 离线词向量模型，以及面向 15+ coding agent 的 stdio/HTTP MCP 服务。

| 核心能力                                                                    | 解决的问题                                   | 实测结果                                                                                               |
| :-------------------------------------------------------------------------- | :------------------------------------------- | :----------------------------------------------------------------------------------------------------- |
| **Core Graph Engine**                                                       | 盲目 `rg` 扫描与整文件灌入上下文             | 节省 **61.2% / 52.6%** API Token（12/12 通过）；**1.00 / 1.00** Recall@10；249 万行增量同步 **2.15 s** |
| [**Layer-Lens**](#layer-lens跨-git-worktree-的共享索引)                     | 并行 worktree 反复复制 GB 级索引             | 子层 **8.1 s · 3.0 MiB**（39k 文件单仓小 **980×**）                                                    |
| [**Terms**](#terms把团队业务语言映射到代码-symbol)                          | 需求文档写业务词，不写代码 symbol            | 已声明短语 `explore` 命中 **17.3% → 96.4%**（留出对照集 0% 漂移）                                      |
| [**Business Flows**](#flows让改动落在真实的业务主流程内)                    | 静态调用图在事件、队列、UI 与测试边界处中断  | 39k 文件单仓 **55 / 55** 生产流程校验通过 + CI 漂移门禁                                                |
| [**Agent Guard Hooks**](#agent-guard-hooks让-coding-agent-始终基于图谱工作) | Agent 动辄回退到 `grep` 并读取上千行整文件   | 覆盖 4 款客户端的 3 个项目级钩子（限制读取 250 行 / 25K 字符）                                         |
| [**RemGraph Viewer UI**](#remgraph-viewer-ui在本地查看代码图谱)             | 深层调用树在纯文本终端里极难通读             | 内嵌 10 视图本地浏览器界面（`127.0.0.1`），支持 SVG/PNG 导出                                           |
| [**共享 Daemon**](#共享-daemon为多-agent-开发机调优)                        | 多 IDE 与多 Agent 争抢 SQLite 锁并重复占内存 | 39k 文件单仓增量同步内存 **70–525 MiB**，零中断回退                                                    |

---

## 应用场景 <a href="https://remgraph.xyz/zh/use-cases"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/use-cases%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 查看应用场景" /></a>

RemGraph 构建了持久化代码图谱，并结合 `terms`、`flows` 与 `layer-lens`，因此能直接切入大量日常工程场
景，远不止代码检索。在下方每个场景里，agent 读取的都是经过核验的符号与调用链，而不是靠冗长的 grep
片段盲猜：直接省下 Token 与 API 账单、保持上下文精简、100% 本机运行零数据外泄、加快交付，同时减轻本
机内存与硬件负担。

| 应用场景                           | RemGraph 如何介入                                                                                                                                     | 常用工具与视图                                           |
| :--------------------------------- | :---------------------------------------------------------------------------------------------------------------------------------------------------- | :------------------------------------------------------- |
| **精简上下文编码（省钱、零外泄）** | 向模型提供紧凑结构骨架、精确调用方与已验证业务流，而非动辄上千行的整文件；API Token 最高节省 61.2%（双模型 12/12 通过），压低成本且 100% 本机零外泄。 | `rem_graph_explore`、`node`、`callers`、Guard Hooks      |
| **按特性范围自动刷新知识库**       | 精准识别某次提交或 PR 改动了哪个特性（scope）或业务流，只触发受影响特性的知识库与文档更新，避免全仓重算与文档过期。                                   | `flows touched`、`impact`、`explore`                     |
| **快速、可靠的本地与 PR 审查**     | 在本地或 CI 中毫秒级核验影响半径、精确调用方与受影响业务主流程；比让 LLM 直接从原始 diff 猜副作用更快、更省、更安全。                                 | `callers`、`impact`、`flows touched --base origin/main`  |
| **替代易漂移的 Agent 记忆工具**    | 将团队词汇写入 `terms`、端到端流程写入 `flows`，让 agent 首轮就能记住真实业务链路，并始终锚定在活代码上而不是过期的向量记忆里。                       | `terms`、`flows`、`flows check`、`rem_graph_explore`     |
| **安全清理死代码（Dead Code）**    | 在 RemGraph Viewer UI 中带显式排除规则审计未引用符号，并结合调用方与影响分析确认后再删旧代码。                                                        | RemGraph Viewer UI（`#/dead-code`）、`callers`、`impact` |
| **跨语言迁移与 Rust / 原生重写**   | 将 JS、Python 或 Electron 项目迁移到 Rust 或原生应用时，借助 38 种语言解析器、架构依赖图与已声明 `flows` 逐条对齐入口、边界与业务契约。               | `#/architecture`、`#/flow`、`flows`、38 种语言解析器     |
| **多 Agent 并行交付工单**          | 在单个共享 daemon 上挂载隔离的 `git worktree` 子层（每个 `8.1 s · 3.0 MiB`），让编码、审查与文档 agent 并行推进而不吃满开发机内存。                   | `init --parent`、`layers`、共享 daemon                   |

> [!TIP]
> **用 Business Flows 作为可靠的 Agent 业务记忆（及后续规划）：**
> 不少团队引入外部 agent memory 工具后，反而要不断清理过时、不可核验的摘要。RemGraph 的 `flows` 随 Git
> 版本管理，并可在 CI 中通过 `rem-graph flows check` 对齐真实符号，开箱即可承担确定性业务记忆。
> **即将支持：** 扩展 `flows` 直接指向 `plan.md` 与设计文档，让 agent 既读懂代码执行链路，也直接关联背后
> 的业务与架构决策。

---

## 安装 <a href="https://remgraph.xyz/zh/download"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/download%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 下载 RemGraph" /></a>

### 校验版安装脚本（推荐）

自动下载当前平台预编译包，对照 `SHA256SUMS` 校验 SHA-256，并安装原生 `rem-graph` 二进制：

```sh
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

```powershell
# Windows PowerShell 5.1+
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

安装脚本还会一并下载可选的 32 MB `potion-code-16M-v2` 静态词向量表（固定版本与 SHA-256 校验），
用于本机 CPU 离线语义检索。设置 `REM_GRAPH_NO_MODEL=1` 可跳过，或通过 `REM_GRAPH_MODEL_PATH` 指定
自定义路径（[详见安装说明](https://remgraph.xyz/zh/docs/guide/install#the-semantic-search-model)）。

**可选附加模型：**设置 `REM_GRAPH_BLINK=1` 重新运行安装脚本，会额外下载 64 MB 的
`blink-code-16M` 模型，之后 rem-graph 用它代替 potion；已建索引的项目需运行 `rem-graph index`，
删除该模型目录即可换回。

### 从源码编译

已内置 SQLite，无需安装系统级 SQLite 头文件：

```bash
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
# 或从本地源码目录安装：
cargo install --locked --path crates/rem-graph-cli
```

<details>
<summary>锁定版本、预编译归档与来源证明校验</summary>

指定具体 release 标签安装：

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.sh \
  | REM_GRAPH_VERSION=vX.Y.Z sh
```

```powershell
$env:REM_GRAPH_VERSION = "vX.Y.Z"
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.ps1 | iex
```

GitHub Releases 提供的预编译包（Linux 静态 musl + `mimalloc`；macOS 与 Windows 原生构建）：

| 平台                | Target                       | 归档格式  |
| :------------------ | :--------------------------- | :-------- |
| Linux x86_64        | `x86_64-unknown-linux-musl`  | `.tar.gz` |
| Linux ARM64         | `aarch64-unknown-linux-musl` | `.tar.gz` |
| macOS Intel         | `x86_64-apple-darwin`        | `.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin`       | `.tar.gz` |
| Windows x86_64      | `x86_64-pc-windows-msvc`     | `.zip`    |
| Windows ARM64       | `aarch64-pc-windows-msvc`    | `.zip`    |

使用 GitHub CLI 校验构建来源证明：

```bash
gh attestation verify rem-graph-X.Y.Z-x86_64-unknown-linux-musl.tar.gz \
  --repo HungNguyenThac/rem-graph \
  --signer-workflow HungNguyenThac/rem-graph/.github/workflows/release.yml \
  --deny-self-hosted-runners
```

</details>

---

## 快速上手 <a href="https://remgraph.xyz/zh/docs/guide/quick-start"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/docs/guide/quick-start%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 阅读快速上手指南" /></a>

两分钟内完成仓库索引并跑通第一批查询：

```bash
cd /path/to/project
rem-graph init .                                        # 构建索引（文件、节点与边）
rem-graph status .                                      # 健康检查（-v / --json 查看完整统计）
rem-graph search "main" -p .                            # 精确匹配 symbol 及其文件与行号
rem-graph explore "startup and configuration flow" -p . # 源码原文 + 调用链 + 业务流程
REM_GRAPH_UI=1 rem-graph ui                             # 在 127.0.0.1:4747 打开 RemGraph Viewer UI
```

按已知线索挑选对应命令：

| 你手头已有的信息               | 对应命令                                           |
| :----------------------------- | :------------------------------------------------- |
| 精确的 symbol 名称             | `search`、`node`、`callers`、`callees`、`impact`   |
| 只知道行为，不知道 symbol 名字 | 先跑 `semantic`，再把返回的 symbol 交给图谱命令    |
| 跨文件追问「X 是怎么实现的」   | `explore` 传入一句自然语言或 2–4 个标识符          |
| 已声明的业务主流程             | `flows list` · `flows show <id>` · `flows touched` |
| 可视化调用链与模块依赖图       | `REM_GRAPH_UI=1 rem-graph ui`                      |

完整子命令与参数列表见 [CLI Reference](https://remgraph.xyz/docs/reference/cli)。

---

## MCP <a href="https://remgraph.xyz/docs/reference/mcp"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/reference/mcp%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 查看 MCP 参考" /></a>

RemGraph 内置原生 stdio 与 HTTP MCP 服务，支持 15+ 款 coding agent。可在任意 MCP 客户端中手动注册：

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

也可运行 `rem-graph install --print-config <client>`（如 `cursor`、`copilot-cli`、`jetbrains`）仅打
印对应客户端的配置片段，不写入任何文件。

- **多项目路由：** 通过 `projectPath`、client roots 或工作区接管定位项目，并在每个项目下复用同一共享
  daemon。
- **协议与工具裁剪：** 协议协商覆盖 `2024-11-05` 至无状态 `2026-07-28`。可通过 `REM_GRAPH_MCP_TOOLS`
  自定义暴露的工具集（[MCP Reference](https://remgraph.xyz/docs/reference/mcp)）。
- **仅支持全局 MCP 的客户端：** GitHub Copilot CLI、JetBrains IDEs、Hermes Agent 以及 Antigravity
  的 MCP 注册表（`~/.gemini/config/mcp_config.json`）只读取用户级配置，请按上方片段手动注册。

---

## Agents 与 IDE <a href="https://remgraph.xyz/zh/docs/guide/agents"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/docs/guide/agents%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 阅读 Agents 与 IDE 指南" /></a>

一条命令为当前仓库配齐 agent 集成并初始化索引：

```bash
rem-graph install --target=auto --yes --init
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init
rem-graph init --target=kiro .
rem-graph init --target=zed .
```

`rem-graph install`、`rem-graph uninstall` 与 `rem-graph skill` **仅作用于当前项目目录**。命令会
拒绝 `--global` 并忽略用户级目录覆盖变量（`CLAUDE_CONFIG_DIR`、`CODEX_HOME`），绝不改动你的全局
配置。

- **项目级 MCP 与精简根指令：** 为 Claude Code、Cursor / Grok Build、Codex CLI、OpenCode、Gemini
  CLI、Kiro、Zed、VS Code、Trae、Qoder 与 Zuno 写入项目内 MCP 配置及精简根目录指令块
  （`AGENTS.md` / `CLAUDE.md`）。Claude 条目默认带 `"alwaysLoad": true`，首轮对话即可调用。用于维护与恢复的
  `SKILL.md` 为按需安装（传 `--with-skill` 或执行 `rem-graph skill install`）。
- **项目级 Guard Hooks（4 款客户端）：** 默认安装至 Claude Code（`.claude/`）、Antigravity
  （`.agents/`）、Codex（`.codex/`）与 Cursor / Grok Build（`.cursor/`）。附加 `--no-hooks` 可跳过
  钩子，或用 `rem-graph uninstall --target=auto --yes` 完整移除。

<details>
<summary>AI Agent 安装核查表、Claude 插件与精简操作守则</summary>

#### 分步安装核查表

1. 检查 `rem-graph --version`（使用 Guard Hooks 还需 `node --version`），缺少时先安装二进制。
2. 在仓库根目录执行 `rem-graph install --target=auto --yes --init`。
3. 逐项确认：
   - `rem-graph status .` 输出 `OK (...)`（生成 `.rem-graph/rem-graph.db` 或 `.rem-graph/layer.json`
     后读写护栏即生效）。
   - `rem-graph skill status` 显示 `up to date`（若传入了 `--with-skill`）。
   - 对应客户端目录下存在 `.claude/settings.json`、`.agents/hooks.json`、`.codex/hooks.json` 或
     `.cursor/hooks.json`。
   - `AGENTS.md` 与 `CLAUDE.md` 包含 `<!-- REM_GRAPH_START -->` ... `<!-- REM_GRAPH_END -->` 区块。
4. 按客户端完成激活：
   - **Codex：** 信任当前项目并在 Codex 内运行 `/hooks` 批准 `.codex/hooks.json`。
   - **Antigravity：** 在 `~/.gemini/config/mcp_config.json` 中一次性注册 `rem-graph`（`command:
"rem-graph"`，`args: ["serve", "--mcp"]`，不写 `type` 字段）；项目内的 `.agents/hooks.json` 已就绪（如需
     `.agents/skills/rem-graph/SKILL.md`，加 `--with-skill`）。
   - **所有客户端：** 重启 IDE 或 agent 以加载新的 MCP 服务和钩子。

#### 可选 Claude Code 插件分发

```text
/plugin marketplace add HungNguyenThac/rem-graph
/plugin install large-read-guard@rem-graph-tools
/reload-plugins
```

#### 升级后维护内置 skill

```bash
rem-graph skill install --yes
rem-graph skill status
rem-graph skill update --dry-run --diff
```

#### Coding agent 精简操作守则

1. 调研前先运行 `rem-graph status <project>`（仅在需要详细统计时加 `-v` 或 `--json`）。
2. 先窄后宽：已知名称用 `rem_graph_node` 读取定义与调用链，模糊名称用 `rem_graph_search`，未知名称
   用 `rem_graph_semantic`。
3. 查调用路径、架构或跨文件链路时使用 `rem_graph_explore`（先用 `mode: "skeleton"` 定位）。
4. 修改任何共享 symbol 之前先执行 `rem_graph_impact`。
5. 当返回以 `Flows this question names` 开头时，直接沿着这些步骤扩展，不要另起平行实现。
6. 若团队短语未命中且已找到真实 symbol，顺手补入 `.rem-graph/terms.json`。
7. 信任结构索引，只重读被明确标记为过期的文件。
8. 日常追平用 `rem-graph sync <project>`，仅在必要时用 `index` 全量重建。

</details>

参考：[Agents 与 IDE 指南](https://remgraph.xyz/zh/docs/guide/agents) ·
[MCP Reference](https://remgraph.xyz/docs/reference/mcp) ·
[`editors/zed/README.md`](../../editors/zed/README.md)。

---

## 基准测试 <a href="https://remgraph.xyz/zh/benchmarks"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/benchmarks%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 查看交互式基准测试" /></a>

**较 `no-mcp` 最高节省 61.2% Token，双模型全部 12/12 通过。**
基于 **Harbor 0.28.0** 在 `sculta`（95.7K LOC Rust）与 `enterprise-private`（2.49M LOC
TS/NestJS/React 私有 Monorepo）共 12 项确定性任务上，以 `no-mcp` 为 0% 基线，全面对比
**RemGraph** 与 [codebase-memory-mcp 0.13.0](https://github.com/DeusData/codebase-memory-mcp)（`CBM`）、
[oraios/serena 2.1.0](https://github.com/oraios/serena)、
[colbymchenry/codegraph 1.6.7](https://github.com/colbymchenry/codegraph) 及
[GitNexus 1.6.12](https://github.com/abhigyanpatwari/GitNexus)（防泄漏审计 `0/120`）。

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../site/public/rem-graph-benchmarks-dark.svg" />
  <img src="../site/public/rem-graph-benchmarks-light.svg" width="960" alt="Harbor 0.28.0 基准测试：RemGraph 在 Gemini 4 Hydrogen High 节省 52.6% Token、在 Gemini 4 Neon Medium 节省 61.2% Token，双模型 12/12 通过，Recall@10 达 1.00/1.00、零漂移，2.49M LOC 增量同步 2.15 s、峰值内存 1.31 GB。" />
</picture>
</div>

<br />

### 6 组方案完整对比矩阵

> **图例：** `✅` 该行最佳 / 成本最低 · `🔺` 该行成本最高 / 最慢 / 失败 · Agent `%` 表示相对 `no-mcp`（`0.0%` 基线）的变化，负值代表节省。

| 指标                                                         | [![RemGraph](https://img.shields.io/badge/RemGraph-047857?style=flat-square)](https://remgraph.xyz/zh/benchmarks) |     `no-mcp`（0% 基线）     |         CBM `0.13.0`          |         Serena `2.1.0`          |        CodeGraph `1.6.7`        |        GitNexus `1.6.12`         |
| :----------------------------------------------------------- | :---------------------------------------------------------------------------------------------------------------: | :-------------------------: | :---------------------------: | :-----------------------------: | :-----------------------------: | :------------------------------: |
| **Hydrogen High · 12 项任务** _(通过 · % · Token)_           |                                          ✅ **12/12 · −52.6%** _(4.05M)_                                          |   12/12 · 0.0% _(8.55M)_    |   12/12 · −14.9% _(7.27M)_    |     12/12 · −6.0% _(8.03M)_     |     12/12 · +7.0% _(9.15M)_     |   🔺 12/12 · +20.5% _(10.30M)_   |
| &nbsp;&nbsp;↳ `sculta` _(6 项 Rust · 轮次 · 耗时)_           |                                        ✅ **6/6 · −40.6%** · 9.8T · 226.8s                                        | 6/6 · 0.0% · 10.8T · 265.6s | 6/6 · +10.8% · 12.7T · 379.5s |  6/6 · +23.3% · 12.8T · 492.8s  |  6/6 · +40.6% · 13.0T · 449.1s  | 🔺 6/6 · +48.1% · 14.3T · 393.9s |
| &nbsp;&nbsp;↳ `enterprise-private` _(6 项 TS · 轮次 · 耗时)_ |                                       ✅ **6/6 · −58.9%** · 11.2T · 248.1s                                        | 6/6 · 0.0% · 17.7T · 470.0s | 6/6 · −28.5% · 14.0T · 418.2s |  6/6 · −21.5% · 14.0T · 520.7s  |  6/6 · −10.8% · 13.8T · 360.9s  | 🔺 6/6 · +5.8% · 15.2T · 401.8s  |
| **Neon Medium · 12 项任务** _(通过 · % · Token)_             |                                          ✅ **12/12 · −61.2%** _(0.92M)_                                          |   12/12 · 0.0% _(2.37M)_    |   12/12 · +30.9% _(3.11M)_    |   🔺 11/12 · +29.4% _(3.07M)_   |   🔺 11/12 · +13.4% _(2.69M)_   |   🔺 12/12 · +66.4% _(3.95M)_    |
| &nbsp;&nbsp;↳ `sculta` _(6 项 Rust · 轮次 · 耗时)_           |                                        ✅ **6/6 · −63.1%** · 6.5T · 310.0s                                        | 6/6 · 0.0% · 6.2T · 237.3s  | 6/6 · +27.8% · 9.5T · 385.9s  |  6/6 · +10.3% · 9.2T · 387.6s   |   6/6 · +0.6% · 7.8T · 318.7s   | 🔺 6/6 · +76.9% · 10.0T · 461.4s |
| &nbsp;&nbsp;↳ `enterprise-private` _(6 项 TS · 轮次 · 耗时)_ |                                        ✅ **6/6 · −59.2%** · 5.7T · 237.7s                                        | 6/6 · 0.0% · 7.7T · 290.5s  | 6/6 · +34.3% · 8.2T · 341.5s  | 🔺 5/6 · +49.8% · 9.2T · 422.5s | 🔺 5/6 · +27.1% · 7.5T · 290.8s | 🔺 6/6 · +55.2% · 8.8T · 337.1s  |
| **支柱 2 · `sculta` Edge F1** _(P / R)_                      |                                            ✅ **0.97** _(1.00 / 0.95)_                                            |              —              |    ✅ 0.97 _(1.00 / 0.95)_    |      0.92 _(0.94 / 0.89)_       |     ✅ 0.97 _(0.95 / 1.00)_     |     🔺 0.67 _(0.95 / 0.51)_      |
| **支柱 2 · `enterprise` Edge F1** _(P / R)_                  |                                            ✅ **0.89** _(0.85 / 0.94)_                                            |              —              |     0.69 _(0.74 / 0.65)_      |     🔺 0.65 _(0.81 / 0.55)_     |     ✅ 0.89 _(0.85 / 0.94)_     |       0.80 _(0.69 / 0.94)_       |
| **支柱 2 · 检索 Recall@10** _(sculta / ent)_                 |                                      ✅ **1.00 / 1.00** _(R@5: 0.95 / 0.85)_                                      |         0.83 / 0.47         |        🔺 0.48 / 0.00         |           0.75 / 0.23           |           0.80 / 0.77           |          🔺 0.75 / 0.00          |
| **支柱 2 · 编辑后漂移 Drift %** _(sculta / ent)_             |                                               ✅ **0.00% / 0.00%**                                                |              —              |       ✅ 0.00% / 0.00%        |          33.3% / 0.00%          |        🔺 33.3% / 33.3%         |          33.3% / 0.00%           |
| **支柱 1 · 冷索引耗时** _(sculta / ent)_                     |                                                 3.88 s / 149.6 s                                                  |             N/A             |    ✅ **3.59 s / 48.15 s**    |        14.58 s / 202.8 s        |        4.46 s / 115.6 s         |       🔺 253.3 s / 295.3 s       |
| **支柱 1 · 增量同步** _(sculta / ent)_                       |                                              ✅ **371 ms / 2.15 s**                                               |             N/A             |       3.26 s / 53.16 s        |        1.88 s / 45.65 s         |        890 ms / 28.97 s         |      🔺 53.23 s / 243.76 s       |
| **支柱 1 · 峰值内存 RSS** _(sculta / ent)_                   |                                             ✅ **301.6 MB / 1.31 GB**                                             |             N/A             |      235.1 MB / 2.81 GB       |       271.4 MB / 6.10 GB        |       807.3 MB / 5.05 GB        |       🔺 1.74 GB / 6.25 GB       |
| **支柱 1 · MCP Schema 开销** _(`o200k`)_                     |                                            ✅ **1,556 tok** _(6 工具)_                                            |      0 tok _(无 MCP)_       |     6,380 tok _(17 工具)_     |      8,007 tok _(22 LSP)_       |      2,999 tok _(8 工具)_       |    🔺 16,670 tok _(17 工具)_     |

<details>
<summary>Harbor 0.28.0 评测框架、仓库规模与透明权衡说明</summary>

- **评测框架与防泄漏审计：** 基于 **Harbor 0.28.0**（`LocalMacEnvironment`，每次实验独立隔离 `HOME` 与 `mcp_config.json`，双模型共 144 次实验），由自动化脚本核验 `answer.json` 中的精确符号名、调用方文件与业务流路径。防泄漏审计：`0/120` 次竞品与 `no-mcp` 实验访问过 `.rem-graph/` 或 `docs/remgraph/`。
- **两座目标仓库：**
  - `sculta`（`wrong-nebula/sculta`）：300 文件，约 95.7K LOC Rust 工程（30 个术语、8 条业务流；6 项确定性任务）。
  - `enterprise-private`：15,178 文件，约 2.49M LOC 私有 TypeScript/NestJS/React Monorepo（302 个术语、83 条业务流；6 项确定性任务）。
- **透明权衡说明：**
  - **冷索引耗时：** `CBM 0.13.0`（`48.15 s`）与 `CodeGraph 1.6.7`（`115.6 s`）在 `enterprise-private` 上冷索引更快，因为它们不构建离线语义向量。RemGraph（`149.6 s`）同时完成完整调用图与本机 CPU 语义索引，并在增量同步上快 **13×–113×**（`2.15 s` vs `28.97 s – 243.76 s`），峰值内存仅 **1.31 GB**。
  - **Neon Medium `sculta` 耗时：** `no-mcp` 端到端耗时更短（`237.3 s` vs `310.0 s`）、轮次略少（`6.2T` vs `6.5T`），但 RemGraph 将总 Token 消耗压低了 **63.1%**（`452.8K` vs `1.23M`）。

</details>

交互式图表、模型切换与 12 项任务逐项明细：
[remgraph.xyz/zh/benchmarks](https://remgraph.xyz/zh/benchmarks) · 完整评测方法与原始数据：
[Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison)。

---

## Layer-Lens：跨 git worktree 的共享索引 <a href="https://remgraph.xyz/zh/layer-lens"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/layer-lens%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 了解 Layer-Lens" /></a>

一旦同时开启多个 `git worktree`，按目录各自建索引的做法很快就会撑爆磁盘和内存。Layer-Lens 只在
`main` 下维护一份物理 SQLite 存储与一份内存映射（mmap）向量段，每个分支 worktree 只在共享基线上打
开一层轻量的分支隔离 **lens**。

```text
main                    ── 根层：主 daemon 对外服务的干净快照
 └─ buffer/<feature>    ── 共享特性层，锚定到 main 的指定 epoch
     └─ ticket/<f>/1    ── 增量层：仅记录本分支改动过的行（+3.0 MiB）
```

子分支只保存自身增量、直接复用底层词向量，所有 CLI 命令、MCP 工具与 Viewer 界面无需任何改动即可使
用。存在活跃子层期间，根层 `sync` 仅在 `main` 工作区干净时提交，避免草稿改动向下泄漏。子分支在
`git merge` 或 `git rebase` 期间会自动暂停同步（每 30 s 重试），变基后通过
`rem-graph sync --reanchor` 或 `[layers] reanchor = "auto"` 重新锚定。

### 实测对比（39,451 文件单仓，其中 20,039 个索引源码文件；20 文件改动工单）

| 指标                  | 独立全量索引 |       Layer-Lens 子层（`init --parent`） | 优势            |
| :-------------------- | -----------: | ---------------------------------------: | :-------------- |
| 索引创建时间          |        261 s |                                **8.1 s** | **快 32×**      |
| 额外磁盘占用          |    2,949 MiB |                              **3.0 MiB** | **小 980×**     |
| 创建期峰值 RSS        |      1.4 GiB |                              **391 MiB** | **内存低 3.6×** |
| `callers` 延迟（p50） |        10 ms |                                **10 ms** | 零视图开销      |
| 分支隔离度            |     手动复制 | **精确隔离**（每个 worktree 独立调用图） | 零跨分支串扰    |

```bash
rem-graph init ~/src/app                                # 1. 在 main 索引一次（根层 + daemon）
git -C ~/src/app worktree add ../app-t1 -b ticket/f/1
rem-graph init ~/src/app-t1 --parent ~/src/app          # 2. 挂载子层（~8.1 s / 3.0 MiB）
rem-graph layers ~/src/app                              # 3. 查看各分支、父层、锚点与状态
rem-graph sync --reanchor ~/src/app-t1                  # 4. rebase 后推进锚点
rem-graph layers prune --merged -p ~/src/app            # 5. 清理已合并分支的子层
```

<details>
<summary>底层存储机制与多 Agent 协作流</summary>

#### Layer-Lens 底层原理

1. **单一 MVCC SQLite 存储：** 版本化基表（`l_nodes`、`l_edges`、`l_files`、`l_chunks`）跟踪
   `rid`、`layer`、`born`、`died`，配合 `hidden` 墓碑表与 `layer_lens` 祖先锚点。
2. **零查询重写：** 打开 worktree 时在当前连接上物化临时排除表、标准视图（`nodes`、`edges`、
   `files`、`chunks`）及 `INSTEAD OF` 触发器，现有查询原样以 10 ms p50 运行。
3. **共享 mmap 向量段：** 单个 64 字节对齐的向量段（`vectors/root-<epoch>-<rev>.seg`）只在内存中映
   射一次，由各子层按祖先锚点过滤。

#### `main` 与并行 worktree 上的多 Agent 工作流

- **PR 前风险审计（`main`）：** 审查 agent 在 PR 提交前即可在干净的 `main` daemon 上查询
  `callers`、`impact` 与 `flows`（39k 文件单仓 9 ms p50）。
- **基于真实代码写需求（`main`）：** 规划 agent 结合 `explore`、`terms` 与 `flows` 直接附上准确文
  件、待扩展 symbol 与 `note` 约束。
- **随代码演进的架构文档（`main`）：** 文档 agent 直接根据确定性图谱刷新模块关系图。
- **并行工单交付：** 同时跑 5–10 个隔离的 `ticket/<feature>/<id>` worktree，每个仅需
  8.1 s / 3.0 MiB，看到 `main` 加本分支改动且互不干扰。

</details>

指南：[Layer-Lens](https://remgraph.xyz/zh/docs/guide/layer-lens) · Schema：
[Data Model](https://remgraph.xyz/docs/dev/data-model#layered-storage) · CLI 参数：
[CLI Reference](https://remgraph.xyz/docs/reference/cli#rem-graph-init---parent--child-layers-of-one-index)。

---

## Terms：把团队业务语言映射到代码 symbol <a href="https://remgraph.xyz/zh/search"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/search%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 了解 Terms Gate" /></a>

工单与需求里写的是 `"sign up"`、`"payment slip"` 或 `"ansi escape stripping"`，代码里对应的却是
`EnrollmentController.create`、`ReceiptService` 与 `strip_ansi`。一条 **term** 就能把团队短语绑定
到准确的代码 symbol。查询命中已声明短语时，**Terms Gate** 首次即可落到核验过的锚点，全程不调用
LLM。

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

### 实测准确率（39,451 文件单仓，其中 20,039 个索引源码文件）

| 查询集（84 条 term，328 次查询）             | RemGraph（未启用 terms） | RemGraph（启用 terms） | CodeGraph Rust |
| :------------------------------------------- | -----------------------: | ---------------------: | -------------: |
| 已声明团队短语（`explore` 命中）             |                    17.3% |              **96.4%** |            10% |
| 已声明团队短语（`semantic` top-5 包含定义）¹ |                     1.2% |              **85.1%** |              – |
| 未声明 term 的对照流程短语（`explore`）      |                **23.7%** |              **23.7%** |             7% |
| 60 项 commit 任务（自然语言锚点召回）        |                **57.7%** |              **57.7%** |             7% |

¹ 后续在同一项目的 13,528 个已索引文件上以 168 次查询测得；其余各行来自最初的测试。标准答案就是所声明的
符号名，因此该数字说明机制有效，不代表任意问题的准确率（[方法](../benchmark-comparison.md#terms)）。

- **不影响未映射查询：** 留出对照短语保持 23.7% 不变。Terms Gate 仅在出现已声明短语时触发，随后无缝
  衔接 BM25/FTS5、可选的 32 MB 离线 `minishlab/potion-code-16M-v2` 模型与 tree-sitter 图谱遍历。
- **多语言与变音符号兼容：** 开启 `[terms] ignore_diacritics = true` 后，`cafe` 可匹配 `café`，无
  音调越南语可匹配带音调短语。匹配按整词边界工作（不对无空格的中文或日文分词）。
- **CI 持续防漂移：** 在 CI 运行 `rem-graph terms check -p .`，被映射的 symbol 一旦重命名或删除即刻
  报错（`rem-graph terms guide` 查看编写规范）。随时可用 `REM_GRAPH_SEMANTIC=0` 或
  `REM_GRAPH_NO_MODEL=1` 关闭词向量。

指南：[Terms](https://remgraph.xyz/zh/docs/guide/terms) · 评测方法：
[Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison)。

---

## Flows：让改动落在真实的业务主流程内 <a href="https://remgraph.xyz/zh/docs/guide/flows"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/docs/guide/flows%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 阅读 Business Flows 指南" /></a>

静态调用图会在运行时边界停步：事件总线、队列、依赖注入接口、UI 页面、配置文件与端到端测试。
**Business Flow** 一次性把这些关键节点串联起来，并在开发者或 agent 最容易另写平行分支的位置放上
`note` 护栏。

> **Business Flows 与 Terms 的分工：** **term** 回答「这些业务词指哪个 symbol？」，负责提升搜索召
> 回；**Business Flow** 回答「命中之后，这段业务还牵涉哪些环节？」。flow 的 `phrases` 仅控制是否
> 展示该流程，不改变检索排序。（在 RemGraph Viewer UI 中，**Execution Flow** `#/flow` 展示两个
> symbol 之间的静态 A → B 调用路径，**Business Flows** `#/flows` 展示这里声明的端到端业务链路。）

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

- **护栏优先于源码出现：** 命中多词短语时，`explore` 会在源码片段之前先输出
  `### Flows this question names`（含步骤、`path:line`、`via` 与 `note`）。`node` 和 `impact` 显示
  步骤徽章；`flows show <id>` 与 `rem_graph_flow` 可查看完整流程或精简 `--outline`。
- **基于 diff 的审查与 CI 校验：** 用 `rem-graph flows draft <symbol> -p .` 从入口 symbol 自动起草，
  合并前用 `rem-graph flows touched -p . --base origin/main` 查看受影响的链路，并在 CI 运行
  `rem-graph flows check -p .`（39k 文件单仓中 55 / 55 条生产流程全部校验通过）。
- **随 Git 版本管理：** 在 `.rem-graph/config.toml` 配置 `[flows] dir = "docs/flows"` 即可将流程放
  入仓库目录；修改立即生效，无需重新 sync。

指南：[Business Flows](https://remgraph.xyz/zh/docs/guide/flows)。

---

## Agent Guard Hooks：让 coding agent 始终基于图谱工作 <a href="https://remgraph.xyz/zh/hooks"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/hooks%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 了解 Agent Guard Hooks" /></a>

即便连上了 MCP，coding agent 也常惯性退回原始 `rg` 循环与整文件读取。
`rem-graph install --target=auto --yes --init` 会为 Claude Code（`.claude/`）、Antigravity
（`.agents/`）、Codex（`.codex/`）和 Cursor / Grok Build（`.cursor/`）安装 3 个项目级钩子，完全不
修改全局配置：

| 钩子                      | 触发时机                                              | 拦截与约束规则                                                                                                                                                                                                    |
| :------------------------ | :---------------------------------------------------- | :---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **`search-method-guard`** | `PreToolUse`（`Bash`、`Grep`、`explore`、`semantic`） | 把已索引代码上的结构性 `rg`/`grep` 引导到 `rem_graph_search`/`node`/`callers`，标记把 `explore` 当单符号查询的误用以及 `semantic` 片段请求。Claude Code 与 Codex 照常执行并附提示；Cursor 与 Antigravity 则拒绝。 |
| **`large-read-guard`**    | `PreToolUse`（`Read`、`read_file`、`view_file`）      | 将超过 250 行或 25,000 字符的读取收束为 200 行切片；遇到过长 Markdown 文档时自动运行 `rem-graph node <path> --symbols-only --strict` 并附上标题大纲。                                                             |
| **`ponytail`**            | `SessionStart`、`UserPromptSubmit`、`SubagentStart`   | 提示词纪律钩子，引导 agent 保持小范围精准改动而不是大面积重写（支持 `lite`、默认 `full`、`ultra`；输入 `stop ponytail` 可暂停）。若本机已全局安装 Ponytail 则自动去重。                                           |

传入 `--no-hooks` 可跳过钩子安装；运行 `rem-graph uninstall --target=auto --yes` 可完整移除。指南：
[Agent Guard Hooks](https://remgraph.xyz/zh/docs/guide/hooks)。

---

## RemGraph Viewer UI：在本地查看代码图谱 <a href="https://remgraph.xyz/zh/viewer"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/viewer%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 了解 RemGraph Viewer UI" /></a>

直接从 `.rem-graph/` 在浏览器中浏览任意已索引仓库。整套 Svelte 应用内嵌在 `rem-graph` 二进制中，仅
监听本地回环地址（`127.0.0.1:4747`），并对每次请求校验 `Host` 与 `Origin`。

```bash
REM_GRAPH_UI=1 rem-graph ui                # 在 127.0.0.1:4747 打开 RemGraph Viewer UI
REM_GRAPH_UI=1 rem-graph ui --no-open      # 仅打印 URL，不自动拉起浏览器
REM_GRAPH_UI=1 rem-graph ui --read-only    # 禁止一切磁盘写入（trails、flows、terms）
```

| 顺序 | 视图                        | 路由                    | 查看内容                                                                                             |
| :--: | :-------------------------- | :---------------------- | :--------------------------------------------------------------------------------------------------- |
|  1   | **Start**                   | `#/`                    | 索引构成、高扇入 symbol、入口点、语言占比，以及 Flows、Terms、Layer-Lens 与已保存 trail 的实时摘要。 |
|  2   | **Symbol & Type Hierarchy** | `#/symbol`              | 三栏代码阅读器：左侧调用方、中间带调用点行号跳转的源码原文、右侧被调方与 3 跳影响半径。              |
|  3   | **Execution Flow**          | `#/flow`                | 静态 A → B 调用条带，附带置信度信号、跨边界推断跳点与 `Ctrl+K / ⌘K` 路径快搜。                       |
|  4   | **Architecture Map**        | `#/architecture`        | 按依赖分层的模块图，标出文件级循环依赖与跨模块边数，支持一键导出 SVG/PNG。                           |
|  5   | **Business Flows**          | `#/flows`               | 按角色分组的声明式端到端业务链路（`confirmed` 与 `hypothetical`），完整呈现 `via` 与 `note` 护栏。   |
|  6   | **Terms**                   | `#/terms`               | 交互式查看 `.rem-graph/terms.json`、BM25 + 语义重排命中结果与匹配来源。                              |
|  7   | **Layer-Lens**              | `#/layers`              | 活跃根层与各 worktree 子层、父层锚点、分支隔离状态与增量占用。                                       |
|  8   | **Dead Code & File**        | `#/dead-code`, `#/file` | 带显式排除项的未引用 symbol 审计、源码原文阅读器及已保存阅读轨迹（`.rem-graph/ui/trails/`）。        |

指南：[RemGraph Viewer UI](https://remgraph.xyz/zh/docs/guide/viewer) · 参考：
[Viewer UI Reference](https://remgraph.xyz/docs/reference/ui)。

---

## 共享 Daemon：为多 Agent 开发机调优 <a href="https://remgraph.xyz/zh/docs/guide/keeping-current"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/docs/guide/keeping-current%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 阅读保持索引最新指南" /></a>

RemGraph 为每个索引（或分层存储的每个区域）运行单个本地共享 daemon，避免多 IDE 与多 Agent 争抢
SQLite 写锁。在 39k 文件参照单仓中，这个持操作系统锁的唯一写入进程统筹文件监听、增量同步（无改动
0.65 s、单文件改动 1.9 s、峰值内存 70–525 MiB；`TypeScript` 42.4 万行单文件同步 60–68 ms）、热查
询缓存与 32 MB 词向量表。

`.rem-graph/config.toml` 中三项配置支持热重载，无需重启：

```toml
[daemon]
share_queries = true      # 所有 MCP 会话复用同一热 daemon；false 则各自直读
memory_limit_mb = 1536    # 超过该阈值后优雅退出归还内存；0 表示关闭
log_retention_days = 7    # 清理超过 N 天的 daemon.log 条目；0 表示全部保留
```

- **共享缓存（`share_queries`）：** Claude Code、Cursor、Zed、Codex 与 CLI 同时在线时，缓存与词向
  量表只在内存中加载一次。
- **控制开发机内存（`memory_limit_mb`）：** 大规模 pull 或 rebase 后 daemon 优雅退出归还内存，活跃
  MCP 会话自动在进程内继续响应读取，不丢任何工具调用。
- **自动裁剪日志（`log_retention_days`）：** `daemon.log` 在启动时及每 24 小时自动清理。无状态 CI
  作业可设置 `REM_GRAPH_NO_DAEMON=1`；异常残留锁可通过 `rem-graph unlock .` 清除。

指南：[保持索引最新](https://remgraph.xyz/zh/docs/guide/keeping-current)。

---

## 支持的语言 <a href="https://remgraph.xyz/docs/reference/languages"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/reference/languages%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 查看支持的语言" /></a>

RemGraph 将 38 种代码与模板语言 ID 解析到同一套图谱 schema 中：

| 分类               | 支持的语言与框架                                                                                                          |
| :----------------- | :------------------------------------------------------------------------------------------------------------------------ |
| **核心与系统语言** | Rust · Go · C · C++ · C# · Zig · Swift · Kotlin · Java · Scala · Dart                                                     |
| **Web 与脚本语言** | TypeScript · TSX · JavaScript · JSX · Python · Ruby · PHP · Lua · Elixir · OCaml · Haskell · Bash · ArkTS · Pascal · CFML |
| **模板与框架**     | Vue · Svelte · Astro · HTML / 嵌入式模板 · Godot（`GDScript`、`.tscn`、`.tres`、`project.godot`）· Tauri IPC              |

分层能力与解析边界：[Supported Languages](https://remgraph.xyz/docs/reference/languages) · Godot 提取：
[Godot Support](https://remgraph.xyz/docs/reference/godot)。

---

## 确定性与安全性 <a href="https://remgraph.xyz/zh/docs/privacy"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/docs/privacy%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 阅读隐私与本地优先说明" /></a>

RemGraph 坚持按字节稳定的节点 ID、规范黄金测试样本、确定性排序、限制在项目目录内的文件访问、仅本
地回环的 Viewer 服务以及遇歧义即关闭（fail-closed）策略。增量 `sync` 会持续与干净全量重建结果比
对。静态图谱本身看不到反射、动态派发与事件总线，可通过
[Business Flows](#flows让改动落在真实的业务主流程内)显式声明这些运行时边界。

详见 [Data Model](https://remgraph.xyz/docs/dev/data-model)、
[Equivalence](https://remgraph.xyz/docs/dev/equivalence) 与 [`SECURITY.md`](../../SECURITY.md)。

<details>
<summary>常见问题速查</summary>

| 现象                                            | 常见原因                                | 处理方式                                                                                                             |
| :---------------------------------------------- | :-------------------------------------- | :------------------------------------------------------------------------------------------------------------------- |
| `explore` 漏掉团队业务短语                      | 未声明短语、`terms.json` 无效或缺少模型 | 添加 [term](#terms把团队业务语言映射到代码-symbol)；运行 `rem-graph terms check -p .` 与 `rem-graph status . --json` |
| 流程步骤报 `missing`、`ambiguous` 或 `moved`    | symbol 已重命名或在多个文件中重名       | 运行 `rem-graph flows check -p .`，然后更新 `symbol` 或指定 `file`                                                   |
| 返回开头提示 "edited since the last index sync" | 上次同步后文件被修改                    | 读取列出的文件；若未运行 watcher 则执行 `rem-graph sync .`                                                           |
| 根层 `sync` 拒绝并列出已修改路径                | 存在活跃子层且 `main` worktree 不干净   | 在 `main` 上 commit 或 stash；读查询仍基于上次干净同步继续响应                                                       |
| Worktree 提示需要 `init --parent`               | 该分支尚未注册分层                      | 运行 `rem-graph init <worktree> --parent <parent>`                                                                   |
| 重负载同步后 daemon 重启                        | 内存超过 `memory_limit_mb` 并优雅回收   | 调高 `memory_limit_mb`（或设为 `0` 禁用）；查看 `daemon.log`                                                         |
| 异常崩溃后残留锁文件                            | 前一个 daemon 持锁异常退出              | 运行 `rem-graph unlock .`                                                                                            |

更多排障说明：[Troubleshooting](https://remgraph.xyz/docs/reference/troubleshooting)。

</details>

---

## 开发

```bash
git clone https://github.com/HungNguyenThac/rem-graph.git
cd rem-graph
make hooks
make check
```

`make check`（`make ci`）运行完整本地验证流水线；`make ui-check` 校验、测试并按字节比对内嵌的
RemGraph Viewer UI 产物；`make pre-ci` 额外包含发行打包与冒烟测试。提交 pull request 前请阅读
[`CONTRIBUTING.md`](../../CONTRIBUTING.md) 与 [`AGENTS.md`](../../AGENTS.md)。

## 文档 <a href="https://remgraph.xyz/zh/docs/"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/docs/%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 浏览文档" /></a>

完整文档、使用指南（EN / ZH / VI）与架构参考均托管在
**[remgraph.xyz/zh/docs](https://remgraph.xyz/zh/docs/)**：

| 使用指南（`remgraph.xyz`）                                                                   | 深度参考（`remgraph.xyz`）                                                                                                                                                        |
| :------------------------------------------------------------------------------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [快速上手](https://remgraph.xyz/zh/docs/guide/quick-start) —— 2 分钟完成索引与查询           | [文档首页](https://remgraph.xyz/zh/docs/) —— 完整文档与指南导航                                                                                                                   |
| [Layer-Lens](https://remgraph.xyz/zh/docs/guide/layer-lens) —— 多 worktree 分支隔离          | [Architecture](https://remgraph.xyz/docs/dev/architecture) —— workspace 与运行时架构                                                                                              |
| [Terms](https://remgraph.xyz/zh/docs/guide/terms) —— 领域词汇映射                            | [CLI Reference](https://remgraph.xyz/docs/reference/cli) —— 完整 CLI 子命令、参数与示例                                                                                           |
| [Business Flows](https://remgraph.xyz/zh/docs/guide/flows) —— 声明式业务链路与 CI 校验       | [MCP Reference](https://remgraph.xyz/docs/reference/mcp) —— 传输方式、工具集与客户端配置                                                                                          |
| [Agent Guard Hooks](https://remgraph.xyz/zh/docs/guide/hooks) —— 读写/搜索护栏与 ponytail    | [Viewer UI Reference](https://remgraph.xyz/docs/reference/ui) —— RemGraph Viewer UI 参考                                                                                          |
| [RemGraph Viewer UI](https://remgraph.xyz/zh/docs/guide/viewer) —— 10 视图本地界面指南       | [Data Model](https://remgraph.xyz/docs/dev/data-model) —— SQLite schema 与分层存储                                                                                                |
| [保持索引最新](https://remgraph.xyz/zh/docs/guide/keeping-current) —— 共享 daemon 与增量同步 | [Supported Languages](https://remgraph.xyz/docs/reference/languages) —— 38 种语言 ID 与边界说明                                                                                   |
| [配置说明](https://remgraph.xyz/zh/docs/guide/configuration) —— `config.toml` 与环境变量     | [Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison) —— 多工具基准对比数据                                                                                  |
| [隐私与本地优先](https://remgraph.xyz/zh/docs/privacy) —— 零遥测与离线（air-gap）运行        | [Equivalence](https://remgraph.xyz/docs/dev/equivalence) · [Troubleshooting](https://remgraph.xyz/docs/reference/troubleshooting) · [`UPSTREAM.md`](../upstream-sync/UPSTREAM.md) |

## 致谢

RemGraph 衍生自 [sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust)（详见
[`NOTICE`](../../NOTICE)）。感谢 [sunerpy](https://github.com/sunerpy) 创建并维护最初的 Rust 实现，
为本项目打下基础。

## 许可证

MIT —— 详见 [`LICENSE-MIT`](../../LICENSE-MIT)。
