<div align="center">

<a href="#为什么选择-remgraph">
  <img src="../site/public/rem-graph-logo.svg" width="56" height="56" alt="RemGraph" />
</a>

# RemGraph

**面向开发者与 AI agent 的确定性代码图谱引擎。**

_毫秒级 codebase 智能分析，覆盖每一条 Git 分支，理解团队自己的业务语言。_<br />
_Tree-sitter AST · SQLite/FTS5 · Layer-Lens worktree · 32 MB 离线 embedding · Guard Hooks · 本地 Viewer UI —— 单一原生 Rust 二进制。_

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
  <a href="#安装">安装</a> ·
  <a href="#layer-lens面向每条分支与每个-agent-的共享索引">Layer-Lens</a> ·
  <a href="#terms把团队业务语言映射到代码-symbol">Terms</a> ·
  <a href="#flows让每次改动落在真实的业务主流程内">Flows</a> ·
  <a href="#agent-guard-hooks让-coding-agent-始终基于-graph-工作">Guard Hooks</a> ·
  <a href="#remgraph-viewer-ui在本地可视化你的-codebase">Viewer UI</a> ·
  <a href="#基准测试">基准测试</a> ·
  <a href="#快速上手">快速上手</a> ·
  <a href="#mcp">MCP</a> ·
  <a href="#文档">文档</a>
</p>

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../site/public/rem-graph-overview-dark.svg" />
  <img src="../site/public/rem-graph-overview-light.svg" width="960" alt="RemGraph 架构：源码与领域知识汇入单一原生 Rust 二进制，内置 MVCC SQLite/FTS5、Layer-Lens、32 MB 离线 embedding 与共享 daemon，统一服务 MCP、CLI、Guard Hooks 与本地 Browser Viewer。" />
</picture>

</div>

<br />

> [!TIP]
> **一次索引，分支隔离，流程透明。**
> 在 `main` 上运行单个共享 daemon，让代码审查、方案规划与文档 agent 在 **9 ms** 内查询干净的
> codebase 图谱；同时并行的 coding agent 可在 **8.1 s / 3.0 MiB** 内开启各自隔离的
> `git worktree` 子层 —— 零 LLM 调用、零 API Key，源代码绝不离开本机。

---

## 为什么选择 RemGraph <a href="https://remgraph.xyz/zh/engine"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/engine%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 探索 Engine" /></a>

Coding agent 在大型仓库里反复运行盲目的 `rg` 扫描会迅速耗尽 context window，忽略产品业务术
语，止步于异步事件边界，并在多个并行 `git worktree` 会话复制数 GB 索引时拖垮开发机。

RemGraph 用一份持久化的本地知识图谱取代零散文本搜索 —— symbol 作为字节级稳定的节点，调用、
导入、继承与类型关系作为已解析的边 —— 打包进单一原生 Rust 二进制，内置 SQLite、**38** 种语
言与模板解析器，以及面向 **15+** coding agent 的原生 stdio/HTTP MCP。

### 一个本地二进制，三层能力

| 层级                                                                   | 适用场景                 | 核心能力                                                                                                                                                      |
| :--------------------------------------------------------------------- | :----------------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **Core Graph Engine**                                                  | 开发者与 AI agent        | Tree-sitter AST 提取、MVCC SQLite/FTS5、**9 ms p50** `callers`/`impact`、**32 MB** 离线 CPU embedding（`potion-code-16M-v2`）、Terms Gate 与 Business Flows。 |
| [**Layer-Lens**](#layer-lens面向每条分支与每个-agent-的共享索引)       | 并行 `git worktree` 分支 | `main` 上维护一份共享 SQLite + mmap 向量存储，每个工单分支只需 **3.0 MiB / 8.1 s** 的隔离增量层 —— 比复制整份索引**小 980×**。                                |
| [**RemGraph Viewer UI**](#remgraph-viewer-ui在本地可视化你的-codebase) | 架构与流程审查           | 嵌入式 **10 视图**本地浏览器界面（`127.0.0.1`），涵盖 Symbol trail、Flow strip、Architecture Map、Business Flows、Query Terms、Layer-Lens 与 Dead Code。      |

### 构建在图谱之上的六套实用系统

| 系统                                                                           | 解决的痛点                                   | 实测结果                                                                  |
| :----------------------------------------------------------------------------- | :------------------------------------------- | :------------------------------------------------------------------------ |
| [**Layer-Lens**](#layer-lens面向每条分支与每个-agent-的共享索引)               | 并行 worktree 重复复制 GB 级索引             | 每个子层仅 **8.1 s · 3.0 MiB**（**小 980×**，**10 ms** p50）              |
| [**Terms Gate**](#terms把团队业务语言映射到代码-symbol)                        | 产品文档使用团队业务词，而非代码 symbol 名   | 已声明短语的 `explore` 命中率 **17% → 96%**（留出集 **0%** 偏移）         |
| [**Business Flows**](#flows让每次改动落在真实的业务主流程内)                   | 静态图谱在事件、队列、UI 与 e2e 测试边界中断 | **55 / 55** 生产流程全部解析；支持基于 diff 的 `flows touched` 与 CI 门禁 |
| [**Agent Guard Hooks**](#agent-guard-hooks让-coding-agent-始终基于-graph-工作) | Agent 退回 `grep` 并直接读取上千行整文件     | 跨 **4** 款客户端的 **3** 个项目级 hook（上限 `250` 行 / `25K` 字符）     |
| [**RemGraph Viewer UI**](#remgraph-viewer-ui在本地可视化你的-codebase)         | 纯终端输出下难以阅读深层调用树               | 运行于 loopback `127.0.0.1` 的 **10** 个可视化视图，支持导出 SVG & PNG    |
| [**Shared Daemon**](#shared-daemon为多-agent-开发机调优)                       | 多个 IDE 与 agent 争抢数据库锁和内存         | 同步内存仅 **70–525 MiB**（**低 10×–80×**），零停机进程内降级             |

---

## 安装 <a href="https://remgraph.xyz/zh/download"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/download%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 下载 RemGraph" /></a>

### 经校验的官方安装脚本

自动下载匹配当前平台的预编译包，对照 `SHA256SUMS` 校验 SHA-256 校验和，并安装原生 `rem-graph`
二进制：

```sh
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

```powershell
# Windows PowerShell 5.1+
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

安装脚本还会拉取 **32 MB** 的 `potion-code-16M-v2` 静态 embedding 表（按 revision 与 SHA-256 锁
定），用于离线纯 CPU 语义搜索。设置 `REM_GRAPH_NO_MODEL=1` 可跳过，或通过
`REM_GRAPH_MODEL_PATH` 指定自定义路径
（[详情](https://remgraph.xyz/zh/docs/guide/install#语义搜索模型)）。

### 从 Git 源码构建

已内置 SQLite，无需安装系统级 SQLite 头文件：

```bash
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
# 或从本地检出构建：
cargo install --locked --path crates/rem-graph-cli
```

<details>
<summary>锁定发行版本、预编译归档包与构建出处（provenance）校验</summary>

锁定指定 release tag：

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.sh \
  | REM_GRAPH_VERSION=vX.Y.Z sh
```

```powershell
$env:REM_GRAPH_VERSION = "vX.Y.Z"
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.ps1 | iex
```

GitHub Releases 提供以下原生预编译包（Linux 为静态链接 `mimalloc` 的 musl 构建；macOS 与
Windows 为原生构建）：

| 平台                | Target                       | 归档格式  |
| :------------------ | :--------------------------- | :-------- |
| Linux x86_64        | `x86_64-unknown-linux-musl`  | `.tar.gz` |
| Linux ARM64         | `aarch64-unknown-linux-musl` | `.tar.gz` |
| macOS Intel         | `x86_64-apple-darwin`        | `.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin`       | `.tar.gz` |
| Windows x86_64      | `x86_64-pc-windows-msvc`     | `.zip`    |
| Windows ARM64       | `aarch64-pc-windows-msvc`    | `.zip`    |

使用 GitHub CLI 校验构建出处（provenance）：

```bash
gh attestation verify rem-graph-X.Y.Z-x86_64-unknown-linux-musl.tar.gz \
  --repo HungNguyenThac/rem-graph \
  --signer-workflow HungNguyenThac/rem-graph/.github/workflows/release.yml \
  --deny-self-hosted-runners
```

</details>

---

## Layer-Lens：面向每条分支与每个 agent 的共享索引 <a href="https://remgraph.xyz/zh/layer-lens"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/layer-lens%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 探索 Layer-Lens" /></a>

一旦开启多个并行 `git worktree` 会话，按目录维护独立索引的模式便会迅速失效。**Layer-Lens**
从存储层根治该问题：磁盘上只在 `main` 下维护一份物理 SQLite 数据库和一份内存映射（mmap）向
量段，每个分支 worktree 通过轻量、严格隔离的 **lens** 访问这份共享基座。

```text
main                    ── 根层：由 main daemon 服务的干净主干快照
 └─ buffer/<feature>    ── 共享特性层，锚定到 main 的 epoch
     └─ ticket/<f>/1    ── 增量层：仅保存当前分支改动过的行（+3.0 MiB）
```

### 工作原理

1. **单一物理 MVCC 存储：** 带版本信息的基表（`l_nodes`、`l_edges`、`l_files`、`l_chunks`
   等）跟踪 `rid`、`layer`、`born` 和 `died`，配合 `hidden` 墓碑标记与 `layer_lens` 祖先锚
   点。子分支*仅*写入自身的增量行。
2. **按连接生效的 SQLite lens，零查询改写：** 打开任意 worktree 时自动物化临时排除表、原名
   视图（`nodes`、`edges`、`files`、`chunks`）及 `INSTEAD OF` 触发器。所有 CLI 命令、MCP
   工具与 Viewer 视图无需修改，均以 **10 ms** p50 运行。
3. **共享内存映射向量段：** 单个 64 字节对齐的向量段（`vectors/root-<epoch>-<rev>.seg`）在
   RAM 中仅映射一次，由各子层的祖先锚点做掩码隔离 —— 绝不按 worktree 复制 embedding。
4. **干净根层保护与 rebase 安全：** 只要存在子层，根层 `sync` 就只从干净的 `main` worktree
   提交，防止未提交的草稿改动向下泄漏。遇到 `git merge` 或 `git rebase` 时，子层同步会自动安
   全暂停（每 30 秒重试），之后通过 `rem-graph sync --reanchor` 或 `[layers] reanchor = "auto"`
   前移锚点。

### 实测对比：独立完整副本 vs. Layer-Lens（39,451 文件 monorepo 中的 20 文件工单）

| 指标                             | 独立完整索引 |                         Layer-Lens 子层（`init --parent`） | 优势            |
| :------------------------------- | -----------: | ---------------------------------------------------------: | :-------------- |
| 索引创建时间                     |        261 s |                                                  **8.1 s** | **快 32×**      |
| 额外磁盘占用                     |    2,949 MiB |                                                **3.0 MiB** | **小 980×**     |
| 创建期峰值 RSS                   |      1.4 GiB |                                                **391 MiB** | **内存低 3.6×** |
| `callers` 延迟（p50）            |        10 ms |                                                  **10 ms** | 零视图开销      |
| 分支隔离性（`Click 8.1.7` 实证） |     手工复制 | **精确隔离**（`unstyle:591` vs `plain_terminal_text:603`） | 零跨分支串扰    |

```bash
rem-graph init ~/src/app                                # 1. 对 main 执行一次索引（根层 + daemon）
git -C ~/src/app worktree add ../app-t1 -b ticket/f/1
rem-graph init ~/src/app-t1 --parent ~/src/app          # 2. 挂载子层（约 8.1 s / 3.0 MiB）
rem-graph layers ~/src/app                              # 3. 查看分支、父层、锚点与状态
rem-graph sync --reanchor ~/src/app-t1                  # 4. rebase 后前移锚点
rem-graph layers prune --merged -p ~/src/app            # 5. 清理已合并分支的层
```

<details>
<summary>在 <code>main</code> 与并行 worktree 上解锁的多 agent 工作流</summary>

- **`main` 上的风险与爆炸半径审计：** 审查 agent 在 PR 创建前即可对干净的 `main` daemon 以
  **9 ms** 延迟查询 `callers`、`impact` 与 `flows`。
- **`main` 上有据可依的工单与方案起草：** 规划 agent 结合 `explore`、`terms` 与 `flows`，从第
  一天起就附上精确文件、待扩展 symbol 与 `note` 约束。
- **`main` 上的活架构文档：** 文档 agent 直接从确定性图谱刷新模块依赖图与新人上手指南，告别过
  时 wiki。
- **多 agent 并发交付工单：** 同时运行 5–10 个隔离的 `ticket/<feature>/<id>` worktree，每个仅
  需 **8.1 s / 3.0 MiB** —— 既完整可见 `main` 与本分支修改，又对兄弟 agent 与 `main` 不可见。

</details>

指南：[Layer-Lens](https://remgraph.xyz/zh/docs/guide/layer-lens) · Schema：
[Data Model](https://remgraph.xyz/docs/dev/data-model#layered-storage) · CLI 参数：
[CLI Reference](https://remgraph.xyz/docs/reference/cli#rem-graph-init---parent--child-layers-of-one-index)

---

## Terms：把团队业务语言映射到代码 symbol <a href="https://remgraph.xyz/zh/search"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/search%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 探索 Terms Gate" /></a>

工单、需求文档和 Slack 讨论里常说 `"sign up"`、`"payment slip"` 或 `"ansi escape stripping"`，
而代码里写的是 `EnrollmentController.create`、`ReceiptService` 与 `strip_ansi`。一条 **term**
用一行配置即可把团队领域语言连到精确代码 symbol，让 `explore` 和 `semantic` 首次查询就命中可
靠锚点 —— 零 LLM 调用。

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

### 在 39,451 文件生产级 monorepo 上的实测准确率

| 查询集（84 条 term，328 次查询）          | RemGraph（未配 terms） | RemGraph（启用 terms） | `sunerpy/codegraph-rust` |
| :---------------------------------------- | ---------------------: | ---------------------: | -----------------------: |
| 已声明团队短语（`explore` 命中率）        |                  17.3% |              **96.4%** |                      10% |
| 已声明团队短语（`semantic` top-5 命中率） |                   4.2% |              **71.4%** |                        – |
| 未配 term 的留出流程短语（`explore`）     |              **23.7%** |              **23.7%** |                       7% |
| 60 项 commit 任务（英文自然语言锚点召回） |              **57.7%** |              **57.7%** |                       7% |

- **对未映射查询零干扰：** 留出集短语保持完全一致的 **23.7%** —— Terms Gate 仅在出现已声明短语
  时触发，随后交由 BM25/FTS5、可选的 **32 MB** 纯 CPU 静态模型 `minishlab/potion-code-16M-v2`
  以及精确的 Tree-sitter 图遍历接力完成。
- **多语言与变音符号容错：** 开启 `[terms] ignore_diacritics = true` 后，`cafe` 可匹配 `café`，
  无声调越南语也能匹配带调短语。匹配基于整词边界进行（不会对无空格的中文或日文文本做自动分词）。
- **CI 校验，零漂移：** 在 CI 中运行 `rem-graph terms check -p .`，一旦被映射的 symbol 重命名或
  删除就会立刻报错（编写规范见 `rem-graph terms guide`）。随时可通过 `REM_GRAPH_SEMANTIC=0` 或
  `REM_GRAPH_NO_MODEL=1` 关闭 embedding。

指南：[Project Terms](https://remgraph.xyz/zh/docs/guide/terms) · 基准方法：
[Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison)

---

## Flows：让每次改动落在真实的业务主流程内 <a href="https://remgraph.xyz/zh/docs/guide/flows"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/docs/guide/flows%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 阅读 Business Flows 指南" /></a>

静态调用图会在运行时边界处中断：事件总线、消息队列、依赖注入接口、UI 页面、配置文件与 e2e 测
试。**Business flow** 将这些跨边界的关键节点一次性声明出来，并在贡献者或 coding agent 容易另
起炉灶的位置附上明确的 `note` 护栏。

> **Flows 与 Terms 的区别：** **term** 回答_“这些业务词对应哪个 symbol？”_并提升搜索召回；
> **flow** 回答_“这项行为还牵涉哪些环节？”_，在命中 symbol 或流程短语后展示上下文 —— flow 中
> 的 `phrases` 仅控制流程展示，绝不会改变搜索召回。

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

- **自动浮现护栏约束：** 命中多词短语时，`explore` 会在源码之前先输出
  `### Flows this question names`（包含步骤、`path:line`、`via` 与 `note`）。`node` 和 `impact`
  会标注步骤徽章；`flows show <id>` 与 `rem_graph_flow` 可查看完整流程或紧凑 `--outline` 骨架。
- **基于 diff 的审查与 CI 零漂移：** 用 `rem-graph flows draft <symbol> -p .` 从任意入口 symbol
  生成草稿，合并前通过 `rem-graph flows touched -p . --base origin/main` 审查受影响的业务链路，
  并用 `rem-graph flows check -p .` 接入 CI 门禁（参考 monorepo 中 **55 / 55** 条生产流程全部
  解析通过）。
- **随 Git 版本化管理：** 在 `.rem-graph/config.toml` 中设置 `[flows] dir = "docs/flows"` 即可将
  流程定义纳入 Git 目录 —— 编辑后立即生效，无需重新 sync。

指南：[Business Flows](https://remgraph.xyz/zh/docs/guide/flows)

---

## Agent Guard Hooks：让 coding agent 始终基于 graph 工作 <a href="https://remgraph.xyz/zh/hooks"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/hooks%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 探索 Agent Guard Hooks" /></a>

即便已经接入 MCP，coding agent 仍常退回到原始 `rg`/`grep` 循环和整文件读取，迅速消耗 context
window。`rem-graph install --target=auto --yes --init` 会为 **Claude Code**（`.claude/`）、
**Antigravity**（`.agents/`）、**Codex**（`.codex/`）和 **Cursor / Grok Build**（`.cursor/`）
安装**三个项目级 hook** —— 绝不改动用户全局配置：

| Hook                      | 触发时机                                             | 约束行为                                                                                                                                                              |
| :------------------------ | :--------------------------------------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **`search-method-guard`** | `PreToolUse` (`Bash`, `Grep`, `explore`, `semantic`) | 将针对已索引代码的结构化 `rg`/`grep` 引导至 `rem_graph_search`/`node`/`callers`，拦截单 symbol 误用 `explore`，并在 `semantic` 上强制 `maxSnippetLines: 0`。          |
| **`large-read-guard`**    | `PreToolUse` (`Read`, `read_file`, `view_file`)      | 将超过 **250 行**或 **25,000 字符**的读取限制为 **200 行**切片；遇到超大 Markdown（`.md`）时自动运行 `rem-graph node <path> --symbols-only --strict` 并嵌入标题大纲。 |
| **`ponytail`**            | `SessionStart`, `UserPromptSubmit`, `SubagentStart`  | 内置最小改动纪律（`lite`、默认 `full`、`ultra`；输入 `stop ponytail` 可暂停），若本机已全局安装 Ponytail 会自动去重。                                                 |

传入 `--no-hooks` 可跳过 hook 安装，或通过 `rem-graph uninstall --target=auto --yes` 一键干净卸载。
指南：[Agent Guard Hooks](https://remgraph.xyz/zh/docs/guide/hooks)。

---

## RemGraph Viewer UI：在本地可视化你的 codebase <a href="https://remgraph.xyz/zh/viewer"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/viewer%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 探索 RemGraph Viewer UI" /></a>

直接从 `.rem-graph/` 在浏览器中可视化任意已索引仓库 —— 无论是自家项目还是刚接手的陌生代码库。
整套 Svelte 前端已内嵌在 `rem-graph` 二进制中，严格绑定本地 loopback（`127.0.0.1:4747`），并对
每个请求校验 `Host` 与 `Origin`。

```bash
REM_GRAPH_UI=1 rem-graph ui                # 在 127.0.0.1:4747 启动本地可视化界面
REM_GRAPH_UI=1 rem-graph ui --no-open      # 仅打印 URL，不自动打开浏览器
REM_GRAPH_UI=1 rem-graph ui --read-only    # 禁用所有磁盘写入（trails、flows、terms）
```

| 优先级 | 视图                        | 路由                    | 查看内容                                                                                                           |
| :----: | :-------------------------- | :---------------------- | :----------------------------------------------------------------------------------------------------------------- |
|   1    | **Start**                   | `#/`                    | 索引构成、高扇入（high-fan-in）symbol、入口点、语言分布，以及 Flows、Terms、Layer-Lens 与已保存 trail 的实时摘要。 |
|   2    | **Symbol & Type Hierarchy** | `#/symbol`              | 三栏代码阅读器：左侧 callers，中间带调用点行号槽（gutter）跳转的原始源码，右侧 callees 与 3-hop 爆炸半径。         |
|   3    | **Execution Flow**          | `#/flow`                | 有向 A → B 调用条带，展示置信度信号、合成跨边界跳转以及 `Ctrl+K / ⌘K` 即时路径搜索。                               |
|   4    | **Architecture Map**        | `#/architecture`        | 按依赖分层的模块图谱，标出文件级循环依赖与跨模块边数，支持一键导出 SVG / PNG。                                     |
|   5    | **Business Flows**          | `#/flows`               | 按角色分组展示已声明的端到端业务链路（`confirmed` vs `hypothetical`）及其 `via` 与 `note` 护栏。                   |
|   6    | **Query Terms**             | `#/terms`               | 交互式检视 `.rem-graph/terms.json`、BM25 + 语义重排命中结果与匹配来源。                                            |
|   7    | **Layer-Lens**              | `#/layers`              | 活跃的根层与 worktree 子层、父层锚点、分支隔离状态与增量体积占用。                                                 |
|   8    | **Dead Code & File**        | `#/dead-code`, `#/file` | 带显式排除规则的未引用 symbol 审计、原始文件阅读器与已保存的阅读路径（`.rem-graph/ui/trails/`）。                  |

指南：[Browser Viewer](https://remgraph.xyz/zh/docs/guide/viewer) · 参考文档：
[Viewer UI Reference](https://remgraph.xyz/docs/reference/ui)

---

## Shared Daemon：为多 agent 开发机调优 <a href="https://remgraph.xyz/zh/docs/guide/keeping-current"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/docs/guide/keeping-current%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 阅读保持索引同步指南" /></a>

不同于把嵌入式数据库锁死给单个客户端的做法，RemGraph 为每个索引（或分层存储中的每个区域）运行
**一个本地共享 daemon**。它在单一操作系统锁写入者下统筹实时文件监听、增量同步（**0.65 s**
no-op、**1.9 s** 单文件改动、**70–525 MiB** 峰值内存）、热查询缓存与 32 MB embedding 表。

`.rem-graph/config.toml` 中的三项配置支持热重载，无需重启：

```toml
[daemon]
share_queries = true      # 将所有 MCP 会话路由至同一热 daemon；false 则直读
memory_limit_mb = 1536    # 超过阈值时优雅退出以归还内存；0 表示禁用
log_retention_days = 7    # 清理 daemon.log 中超过 N 天的日志；0 表示全部保留
```

- **多 IDE 与 agent 并发访问（`share_queries`）：** Claude Code、Cursor、Zed、Codex 与 CLI 可同
  时连接，缓存与 embedding 仅在内存中加载一次。
- **全天候开发机稳定性（`memory_limit_mb`）：** 在大规模 pull 或 rebase 后，daemon 优雅退出归还
  内存，同时在线的 MCP 会话自动切换进程内直读，**零工具调用丢失**。
- **无人值守的 `main` 中枢（`log_retention_days`）：** `daemon.log` 在启动时及每 24 小时自动清
  理。无状态 CI 任务可设置 `REM_GRAPH_NO_DAEMON=1`；异常残留锁可通过 `rem-graph unlock .` 安全清
  除。

指南：[保持索引最新](https://remgraph.xyz/zh/docs/guide/keeping-current)

---

## 基准测试 <a href="https://remgraph.xyz/zh/benchmarks"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/benchmarks%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 查看交互式基准测试" /></a>

在 Apple M4 Pro（12 核，48 GB 内存）上横跨 **4 个固定版本公开仓**（`fd`、`express`、`tokio`
9.3 万行、`microsoft/TypeScript` 42.4 万行）与 1 个**未公开的 249 万行企业私有 Monorepo**（11,842
个源码文件、273K 节点、842K 边），与 `no-mcp`（`glob` + `rg` + `read`）、**CodeGraph TS**（[colbymchenry/codegraph](https://github.com/colbymchenry/codegraph)，`v1.6.7`）、**CodeGraph Rust**（[sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust)，`v0.57.1`）以及
**Jakedismo**（[Jakedismo/codegraph-rust](https://github.com/Jakedismo/codegraph-rust)，`1.0.0`）横向实测。

### 1. 真实 AI Agent Token 效率（`o200k_base`，隔离 MCP 沙盒，零工具泄漏）

| 评测套件                                                                | 指标                      | [![RemGraph](https://img.shields.io/badge/RemGraph-047857?style=flat-square)](https://remgraph.xyz/zh/benchmarks) | `no-mcp`（`rg`+`read`）  | CodeGraph TS（`v1.6.7`）  | CodeGraph Rust（`v0.57.1`） |
| :---------------------------------------------------------------------- | :------------------------ | :---------------------------------------------------------------------------------------------------------------: | :----------------------: | :-----------------------: | :-------------------------: |
| **私有 Monorepo（249 万行）**<br>_9 项任务：3 代码 · 3 领域 · 3 业务流_ | **通过率**                |                                                     **9 / 9**                                                     |          8 / 9           |           6 / 9           |            9 / 9            |
|                                                                         | **总 API Token**          |                                             **78,281** _(**−61.2%**)_                                             |         201,603          |     267,352 _(3.4×)_      |      444,907 _(5.7×)_       |
|                                                                         | **实际内容 Token**        |                                             **34,624** _(**−80.9%**)_                                             |         181,449          |     238,621 _(6.9×)_      |      372,504 _(10.8×)_      |
|                                                                         | **业务流任务（3 项）**    |                                           **23,349 tok** _(**−82.3%**)_                                           |       131,957 tok        |        198,776 tok        |         273,563 tok         |
|                                                                         | **原始上下文字符**        |                                                     **87.1K**                                                     |     235.0K _(2.7×)_      |      440.1K _(5.1×)_      |       584.6K _(6.7×)_       |
| **公开仓 `tokio`（9.3 万行）**<br>_9 项任务：6 代码 · 3 领域_           | **通过率 / API Token**    |                                                 **9/9 · 63,017**                                                  |    9/9 · **52,158**¹     |       9/9 · 80,275        |        9/9 · 119,669        |
|                                                                         | **内容 Token / 原始字符** |                                              **27,663 · 45.3K 字符**                                              |   46,465 · 40.2K 字符    |   65,852 · 194.4K 字符    |    81,233 · 176.2K 字符     |
| **多文件调研审计**<br>_249 万行，10 分制核验_                           | **质量 / API Token**      |                                        **9.5/10 · 198,937**² _(100% 路径)_                                        | 7.5/10 · 232,881 _(88%)_ | 9.5/10 · 319,437 _(100%)_ |      6.5/10 · 206,747       |

_¹ 在预训练已覆盖的公开仓（`tokio`）上，`no-mcp` 零 MCP Schema 开销（未缓存总计 `52.2K` vs `63.0K`），但 RemGraph 的实际内容 Token 仍**低 40.5%**（`27.7K` vs `46.5K`），轮次更少（`3` vs `4`）。切到未公开的 249 万行私有仓后，`no-mcp` 增长 **3.87×**，RemGraph 仅增长 **1.24×**。_
_² `9.5/10`（`198,937` Token）测自 RemGraph `v0.63` + Terms/Flows/Guard Hooks；第 3 轮单次试跑详见 [Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison)。_

### 2. 索引耗时、查询延迟、峰值内存与能力对比

| 维度                                      | [![RemGraph](https://img.shields.io/badge/RemGraph-047857?style=flat-square)](https://remgraph.xyz/zh/benchmarks) | CodeGraph TS（`v1.6.7`）           | CodeGraph Rust（`v0.57.1`）       | Jakedismo（`1.0.0`）             |
| :---------------------------------------- | :---------------------------------------------------------------------------------------------------------------- | :--------------------------------- | :-------------------------------- | :------------------------------- |
| **运行时与体积**                          | **原生 Rust · 61.3 MiB · 7.8 ms** 启动                                                                            | Node 22 + WASM · 233.4 MiB · 74 ms | 原生 Rust · 63.0 MiB · **7.1 ms** | 原生 Rust + SurrealKV · 62.6 MiB |
| **是否依赖外部 LLM / API**                | **否**（100% 本机 CPU + 32 MB 离线词向量）                                                                        | 否                                 | 否                                | 是（查询依赖 LLM）               |
| **MCP `tools/list` Schema（`o200k`）**    | **1,025 tok**（5 工具）/ 1,197（含 flow 6 工具）                                                                  | **465 tok**（1 工具）              | 1,378 tok（4 工具）               | 940 tok（4 工具）                |
| **`callers` / `impact` p50（42.4 万行）** | **13.7 ms / 15.9 ms**（**11–12 MiB** RSS）                                                                        | 94.8 ms / 94.7 ms（65–67 MiB）     | 125.9 ms / 128.4 ms（173 MiB）    | 非确定性                         |
| **`node` / `search` p50（42.4 万行）**    | **13.1 ms / 11.9 ms**                                                                                             | 118.9 ms / 93.0 ms                 | 29.3 ms / 29.1 ms                 | –                                |
| **`explore` p50（`--skeleton`）**         | **136 ms**（42.4 万行）· **18.9 ms** 目录（249 万行）                                                             | 511 ms（338 MiB RSS）              | 204 ms（177 MiB RSS）             | –                                |
| **冷索引 — `TypeScript`（42.4 万行）**    | **17.9 s**（AST）/ **22.0 s**（+语义，624 MiB）                                                                   | 86.0 s（1.84 GiB RSS）             | **14.8 s**（仅 AST，507 MiB）     | **超时（>180 s）**               |
| **冷索引 — 249 万行（峰值内存 · 耗时）**  | **1.09 GiB** · 157–195 s _（+100% 语义）_                                                                         | 5.62 GiB · **60.1 s** _（仅 AST）_ | 1.53 GiB · 115.5 s _（仅 AST）_   | 未完成                           |
| **增量 `sync`（42.4 万行：1 / 10 文件）** | **60–68 ms / 6.2 s**（522 MiB）                                                                                   | 173.7 s / **超时（>180 s）**       | 185 ms / 19.4 s（1.0 GiB）        | –                                |
| **多 worktree（`layer-lens`）**           | **是**（**8.1 s · +3.0 MiB**，小 980×）                                                                           | 否（每个 worktree 全量复制）       | 否（每个 worktree 全量复制）      | 否                               |
| **业务术语 `terms`、`flows` 与守护钩子**  | **是**（17% → 96% 命中，CI 检查，3 钩子）                                                                         | 否                                 | 否                                | 否                               |
| **`callers` 图谱一致度（Jaccard）**       | **1.000** 对比 CodeGraph Rust（全部 4 个公开仓）                                                                  | 0.498–0.942                        | 1.000（参照基线）                 | –                                |

交互式图表与分场景拆解：[remgraph.xyz/zh/benchmarks](https://remgraph.xyz/zh/benchmarks) ·
完整评测方法与原始数据：[Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison)。

---

## 支持的语言 <a href="https://remgraph.xyz/docs/reference/languages"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/reference/languages%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 查看支持的语言" /></a>

RemGraph 将 **38 种代码与模板语言 ID** 解析到同一套统一图谱 schema 中：

| 分类               | 支持的语言与框架                                                                                                          |
| :----------------- | :------------------------------------------------------------------------------------------------------------------------ |
| **核心与系统语言** | Rust · Go · C · C++ · C# · Zig · Swift · Kotlin · Java · Scala · Dart                                                     |
| **Web 与脚本语言** | TypeScript · TSX · JavaScript · JSX · Python · Ruby · PHP · Lua · Elixir · OCaml · Haskell · Bash · ArkTS · Pascal · CFML |
| **模板与框架**     | Vue · Svelte · Astro · HTML / Embedded Templates · Godot（`GDScript`、`.tscn`、`.tres`、`project.godot`）· Tauri IPC      |

分级边界与解析规则：[Supported Languages](https://remgraph.xyz/docs/reference/languages) · Godot 提取：
[Godot Support](https://remgraph.xyz/docs/reference/godot)。

---

## 快速上手 <a href="https://remgraph.xyz/zh/docs/guide/quick-start"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/docs/guide/quick-start%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 阅读快速上手" /></a>

```bash
cd /path/to/project
rem-graph init .                                        # 构建索引（files、nodes、edges）
rem-graph status .                                      # 精简健康检查（-v / --json 查看详情）
rem-graph search "main" -p .                            # 精确 symbol 匹配，含文件路径与行号
rem-graph explore "startup and configuration flow" -p . # 原始源码 + 调用轨迹 + 业务流程
REM_GRAPH_UI=1 rem-graph ui                             # 打开 10 视图本地浏览器界面
```

按你手头已知的信息选择合适的查询命令：

| 你已知的信息                     | 推荐命令                                           |
| :------------------------------- | :------------------------------------------------- |
| 精确的 symbol 名称               | `search`、`node`、`callers`、`callees`、`impact`   |
| 知道行为描述，不知道 symbol 名称 | 先用 `semantic`，再把返回的 symbol 传入图谱命令    |
| 跨文件追问“X 是如何工作的”       | 用一句自然语言或 2–4 个标识符调用 `explore`        |
| 业务主流程                       | `flows list` · `flows show <id>` · `flows touched` |
| 可视化探索与模块依赖图           | `REM_GRAPH_UI=1 rem-graph ui`                      |

完整的生命周期、查询、flows、terms 与 Layer-Lens 命令列表请参阅[文档](#文档)下的
[CLI Reference](https://remgraph.xyz/docs/reference/cli)。

---

## MCP <a href="https://remgraph.xyz/docs/reference/mcp"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/reference/mcp%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 阅读 MCP 参考" /></a>

一条命令自动配置支持的 coding agent：

```bash
rem-graph install --yes
rem-graph install --yes --init
rem-graph install --target=codex,claude,kiro --yes
```

或者在任意 MCP 客户端中手动注册 stdio 服务器：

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

- **支持 15+ 客户端：** Claude Code、Cursor、Codex CLI、OpenCode、Gemini CLI、Antigravity IDE、
  Kiro、Zed、VS Code（GitHub Copilot）、GitHub Copilot CLI、JetBrains IDEs、Trae、Qoder、Hermes
  Agent 与 Zuno。
- **首轮 prompt 即刻可用：** 遵循 `CLAUDE_CONFIG_DIR` 与 `CODEX_HOME`，自动为 Claude Code 设置
  `alwaysLoad: true`，为 Copilot CLI 设置 `deferTools: "never"`。
- **多项目与现代 MCP 协议：** 通过 `projectPath`、client roots 或工作区纳管解析目标项目，并复用
  单项目共享 daemon；支持从 `2024-11-05` 到无状态 `2026-07-28` 的协议协商。可通过
  `REM_GRAPH_MCP_TOOLS` 自定义暴露的工具集（[MCP Reference](https://remgraph.xyz/docs/reference/mcp)）。

---

## Agents 与 IDE <a href="https://remgraph.xyz/zh/docs/guide/agents"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/docs/guide/agents%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 阅读 Agents 指南" /></a>

一步完成项目级 MCP 配置、内置 agent skill、根目录说明文件（`AGENTS.md` 与 `CLAUDE.md`）以及全部
三个 [Agent Guard Hooks](#agent-guard-hooks让-coding-agent-始终基于-graph-工作) 的安装（自动识别
**Claude Code**、**Antigravity**、**Codex**、**Cursor / Grok Build**），并同步初始化索引
（`rem-graph install` 仅作用于当前项目，绝不触碰用户全局配置）：

```bash
rem-graph install --target=auto --yes --init
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init
rem-graph init --target=kiro .
rem-graph init --target=zed .
```

使用 `rem-graph uninstall --target=auto --yes` 可移除相同的项目级配置。

<details>
<summary>面向 AI agent 的分步安装手册</summary>

1. **检查或安装二进制：** 运行 `rem-graph --version`（以及用于 hooks 的 `node --version`）。若缺少
   `rem-graph`，请运行
   `curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh`
   （macOS/Linux）或
   `irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex`
   （Windows）。
2. **在仓库根目录执行一键项目配置：** `rem-graph install --target=auto --yes --init`（或显式指定
   `--target=claude,antigravity,codex,grok-build`）。
3. **核验全部组件就位：**
   - 索引：`rem-graph status .` 输出 `OK (...)`（需要完整统计时再加 `-v` 或 `--json`；只要
     `.rem-graph/rem-graph.db` 或 `.rem-graph/layer.json` 存在，读写与搜索护栏即生效）。
   - Skill：`rem-graph skill status` 显示 `current`。
   - Hooks：检查 `.claude/settings.json`（Claude Code）、`.agents/hooks.json`（Antigravity）、
     `.codex/hooks.json`（Codex）或 `.cursor/hooks.json`（Cursor / Grok Build）。
   - 根文档：确认 `<project>/AGENTS.md` 与 `<project>/CLAUDE.md` 包含
     `<!-- REM_GRAPH_START -->` … `<!-- REM_GRAPH_END -->` 区块。
4. **客户端专属启用步骤：**
   - **Codex：** 信任该项目并在 Codex 内运行 `/hooks` 批准 `.codex/hooks.json`。
   - **Antigravity：** 确认已在 `~/.gemini/config/mcp_config.json` 中注册过一次 `rem-graph`
     （`command: "rem-graph"`、`args: ["serve", "--mcp"]`，不要加 `type` 字段；Antigravity MCP 仅
     支持全局配置，而本地 `.agents/skills/` 与 `.agents/hooks.json` 已安装完毕）。
   - **全部客户端：** 重启 agent/IDE 以加载新的 MCP 服务器与 hooks。

</details>

**可选的 Claude Code 插件分发方式：**

```text
/plugin marketplace add HungNguyenThac/rem-graph
/plugin install large-read-guard@rem-graph-tools
/reload-plugins
```

**版本升级后管理内置 agent skill：**

```bash
rem-graph skill install --yes
rem-graph skill status
rem-graph skill update --dry-run --diff
```

<details>
<summary>Coding agent 精简操作手册</summary>

1. 调研代码前先运行 `rem-graph status <project>`（仅在需要完整统计或机器可读字段时才加 `-v` 或
   `--json`）。
2. 从小范围入手：已知名称用 `rem_graph_node` 读取正文与轨迹；部分名称用 `rem_graph_search`；未知
   名称用 `rem_graph_semantic`。
3. 查调用链、架构问题或跨文件流程时使用 `rem_graph_explore`（快速定位可用 `mode: "skeleton"`）。
4. 修改任何共享 symbol 之前先运行 `rem_graph_impact`。
5. 若返回内容以 `Flows this question names` 开头，应沿着这些步骤扩展，不要另写一套平行实现。
6. 当业务短语未命中而你找到了真实 symbol 时，把该映射补录到 `.rem-graph/terms.json`。
7. 信任结构化索引；只重新读取被明确标记为过期（stale）的文件。
8. 日常追赶变更用 `rem-graph sync <project>`；仅在必要时用 `index` 重建。

</details>

集成参考：[CLI Reference](https://remgraph.xyz/docs/reference/cli)、[MCP Reference](https://remgraph.xyz/docs/reference/mcp) 与
[`editors/zed/README.md`](../../editors/zed/README.md)。

---

## 确定性与安全性 <a href="https://remgraph.xyz/zh/docs/privacy"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/docs/privacy%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 阅读隐私与本地优先说明" /></a>

RemGraph 强制保证字节级稳定的节点 ID、规范化 golden fixture、SQLite schema 一致性、确定性排序、
严格限定在项目边界内的文件系统访问、仅限 loopback 的 Viewer UI 服务，以及遇到歧义时的
fail-closed 处理。增量 `sync` 会持续与干净全量重建进行等价性验证。静态图谱本身无法感知反射、
动态派发或事件总线 —— 请声明[业务流程](#flows让每次改动落在真实的业务主流程内)来显式记录这些边
界。详见 [Data Model](https://remgraph.xyz/docs/dev/data-model)、
[Equivalence](https://remgraph.xyz/docs/dev/equivalence) 与 [`SECURITY.md`](../../SECURITY.md)。

<details>
<summary>常见问题速查</summary>

| 现象                                            | 常见原因                                   | 处理方式                                                                                                             |
| :---------------------------------------------- | :----------------------------------------- | :------------------------------------------------------------------------------------------------------------------- |
| `explore` 漏掉团队业务短语                      | 未声明短语、`terms.json` 无效或缺少模型    | 添加 [term](#terms把团队业务语言映射到代码-symbol)；运行 `rem-graph terms check -p .` 与 `rem-graph status . --json` |
| 流程步骤报 `missing`、`ambiguous` 或 `moved`    | symbol 已重命名或在多个文件中重名          | 运行 `rem-graph flows check -p .`，然后更新 `symbol` 或指定 `file`                                                   |
| 返回开头提示 "edited since the last index sync" | 上次同步后文件被修改                       | 读取列出的文件；若未运行 watcher 则执行 `rem-graph sync .`                                                           |
| 根层 `sync` 拒绝并列出已修改路径                | 存在活跃子层且 `main` worktree 不干净      | 在 `main` 上 commit 或 stash；读查询仍会基于上次干净同步继续响应                                                     |
| Worktree 提示需要 `init --parent`               | 该分支尚未注册分层                         | 运行 `rem-graph init <worktree> --parent <parent>`                                                                   |
| 重负载同步后 daemon 重启                        | 内存超过 `memory_limit_mb`，已优雅回收内存 | 调高 `memory_limit_mb`（或设为 `0` 禁用）；查看 `daemon.log`                                                         |
| 异常崩溃后残留锁文件                            | 前一个 daemon 持锁异常退出                 | 运行 `rem-graph unlock .`                                                                                            |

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
Viewer UI 产物；`make pre-ci` 额外包含发行打包与冒烟测试。提交 pull request 前请阅读
[`CONTRIBUTING.md`](../../CONTRIBUTING.md) 与 [`AGENTS.md`](../../AGENTS.md)。

## 文档 <a href="https://remgraph.xyz/zh/docs/"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/zh/docs/%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="在 remgraph.xyz 浏览文档" /></a>

完整文档、交互式指南（EN / ZH / VI）与架构参考均托管在
**[remgraph.xyz/zh/docs](https://remgraph.xyz/zh/docs/)**：

| 使用指南（`remgraph.xyz`）                                                                   | 深度参考（`remgraph.xyz`）                                                                                                                                                        |
| :------------------------------------------------------------------------------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [快速上手](https://remgraph.xyz/zh/docs/guide/quick-start) —— 2 分钟完成索引与查询           | [文档首页](https://remgraph.xyz/zh/docs/) —— 完整文档与指南导航                                                                                                                   |
| [Layer-Lens](https://remgraph.xyz/zh/docs/guide/layer-lens) —— 多 worktree 分支隔离          | [Architecture](https://remgraph.xyz/docs/dev/architecture) —— workspace 与运行时架构                                                                                              |
| [Project terms](https://remgraph.xyz/zh/docs/guide/terms) —— 领域词汇映射                    | [CLI Reference](https://remgraph.xyz/docs/reference/cli) —— 完整 CLI 子命令、参数与示例                                                                                           |
| [Business flows](https://remgraph.xyz/zh/docs/guide/flows) —— 声明式业务链路与 CI 校验       | [MCP Reference](https://remgraph.xyz/docs/reference/mcp) —— 传输方式、工具集与客户端配置                                                                                          |
| [Agent Guard Hooks](https://remgraph.xyz/zh/docs/guide/hooks) —— 读写/搜索护栏与 ponytail    | [Browser Viewer Reference](https://remgraph.xyz/docs/reference/ui) —— RemGraph Viewer UI 参考                                                                                     |
| [Browser Viewer](https://remgraph.xyz/zh/docs/guide/viewer) —— 10 视图本地界面指南           | [Data Model](https://remgraph.xyz/docs/dev/data-model) —— SQLite schema 与分层存储                                                                                                |
| [保持索引最新](https://remgraph.xyz/zh/docs/guide/keeping-current) —— 共享 daemon 与增量同步 | [Supported Languages](https://remgraph.xyz/docs/reference/languages) —— 38 种语言 ID 与边界说明                                                                                   |
| [配置说明](https://remgraph.xyz/zh/docs/guide/configuration) —— `config.toml` 与环境变量     | [Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison) —— 三方基准对比数据                                                                                    |
| [隐私与本地优先](https://remgraph.xyz/zh/docs/privacy) —— 零遥测与离线（air-gap）运行        | [Equivalence](https://remgraph.xyz/docs/dev/equivalence) · [Troubleshooting](https://remgraph.xyz/docs/reference/troubleshooting) · [`UPSTREAM.md`](../upstream-sync/UPSTREAM.md) |

## 致谢

RemGraph 衍生自 [sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust)（详见
[`NOTICE`](../../NOTICE)）。衷心感谢 [sunerpy](https://github.com/sunerpy) 创建并维护最初的 Rust
实现，为本项目奠定了坚实基础。

## 许可证

MIT —— 详见 [`LICENSE-MIT`](../../LICENSE-MIT)。
