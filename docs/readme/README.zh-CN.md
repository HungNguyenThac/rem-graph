<div align="center">

<img src="../site/public/rem-graph-logo.svg" width="52" height="52" alt="RemGraph" />

# RemGraph

**毫秒级确定性代码智能——覆盖每一条分支，听得懂团队自己的业务语言。**

[![CI](https://github.com/HungNguyenThac/rem-graph/actions/workflows/ci.yml/badge.svg)](https://github.com/HungNguyenThac/rem-graph/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/HungNguyenThac/rem-graph)](https://github.com/HungNguyenThac/rem-graph/releases)
[![Codecov](https://codecov.io/gh/HungNguyenThac/rem-graph/branch/main/graph/badge.svg)](https://codecov.io/gh/HungNguyenThac/rem-graph)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](../../LICENSE-MIT)

[English](../../README.md) · [简体中文](README.zh-CN.md) · [Tiếng Việt](README.vi.md)

[为什么选择 RemGraph](#为什么选择-remgraph) · [Layer-Lens](#layer-lens面向每条分支与每个代理的一份共享索引) · [性能对比](#性能对比) · [安装](#安装) · [快速上手](#快速上手) · [MCP](#mcp) · [文档](#文档)

</div>

RemGraph 将 Tree-sitter AST 提取、SQLite/FTS5 检索、确定性图遍历、32 MB 离线静态 embedding 模
型、CLI 与 MCP 服务器整合进单一原生 Rust 二进制。零 LLM 调用、零 API Key，所有数据留在本地。

| **9 ms** p50                              | **8.1 s · 3.0 MiB**                       | **17% → 96%**                        | **70–525 MiB**                         |
| :---------------------------------------- | :---------------------------------------- | :----------------------------------- | :------------------------------------- |
| `callers` 与 `impact` 延迟（**快 245×**） | 隔离的 `git worktree` 子层（**省 980×**） | 团队术语 `explore` 命中率（`terms`） | 增量 `sync` 峰值内存（**低 10×–80×**） |

> [!TIP]
> **把 `main` 分支变成整个代理体系共享的实时代码智能中枢。**
> 借助 [**Layer-Lens**](#layer-lens面向每条分支与每个代理的一份共享索引) 与 `main` 上的共享
> daemon，风险评估、规划起草与知识库代理都能在 **9 ms** 内查询干净的代码图谱；同时并行编码代
> 理可在 **8.1 s / 3.0 MiB** 内挂载各自隔离的 worktree 子层，既不复制数 GB 索引，也不干扰
> `main`。

---

## 为什么选择 RemGraph

编码代理常在大型仓库中消耗大量上下文反复 grep、错过团队业务术语、止步于异步运行时边界，并在
并行 `git worktree` 场景下因复制重型索引拖垮开发机。RemGraph 将源码树转化为一份本地持久化知
识图谱（符号为节点，调用、导入、继承与类型关系为边），并在其上叠加四套核心机制：

| 核心支柱                                                          | 带来的真实价值                                                                                                                           |
| :---------------------------------------------------------------- | :--------------------------------------------------------------------------------------------------------------------------------------- |
| [**Layer-Lens**](#layer-lens面向每条分支与每个代理的一份共享索引) | `main` 上维护一份共享 SQLite + mmap 向量段，同时服务系统代理与每个 worktree 的 **8.1 s / 3.0 MiB** 隔离增量层。                          |
| [**Terms**](#terms把团队自己的业务说法映射到代码名称)             | 一行配置连通多语种业务短语与代码标识符（支持忽略变音符号），将已声明团队短语的 `explore` 命中率从 **17% 提升至 96%**。                   |
| [**Flows**](#flows让每次改动落在真实的业务主流程内)               | 声明端到端业务流程与防重复 `note` 护栏，支持按 diff 审查 `flows touched` 与 CI 校验（**55 / 55** 生产流程全部解析）。                    |
| [**共享 daemon**](#共享-daemon为多代理笔记本而调校)               | 单个常驻热进程支持 `share_queries`、`memory_limit_mb` 与 `log_retention_days` 热重载，同步仅需 **70–525 MiB** 内存并自带无损进程内降级。 |
| **确定性图谱 + 32 MB 静态 Embedding**                             | **8–9 ms** 确定性调用链/影响面遍历结合纯 CPU `potion-code-16M-v2` 语义搜索（自然语言 **58%** 名称 / **63%** 文件召回）。                 |

单一原生 Rust 二进制内置 SQLite，支持 **38** 种语言与模板 ID，以及面向 **15+** 编码代理的
stdio/HTTP MCP。

---

## Layer-Lens：面向每条分支与每个代理的一份共享索引

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../site/public/rem-graph-layer-lens-dark.webp" />
  <img src="../site/public/rem-graph-layer-lens-light.webp" width="940" alt="Layer-Lens 架构：main 上的守护进程提供干净快照，各个 worktree 通过独立分层访问同一份索引。" />
</picture>
</div>

并行 `git worktree` 开发会击穿传统的单目录索引模式。**Layer-Lens** 从存储层彻底解决：磁盘
上只在 `main` 下保存一份物理 SQLite 存储与一份内存映射向量段，每条 worktree 通过轻量级、分
支隔离的**镜头（lens）**访问同一份索引。

```text
main                   ── 根层：由 main daemon 服务的干净主干快照
 └─ buffer/<feature>   ── 特性共享层，锚定 main 的 epoch
     └─ ticket/<f>/1   ── 增量层：仅存储该分支改动的行（+3.0 MiB）
```

### 底层机制

1. **单一 MVCC 物理存储：** 版本化基表（`l_nodes`、`l_edges`、`l_files`、`l_chunks` 等）携
   带 `rid`、`layer`、`born`、`died` 四列，配合 `hidden` 墓碑与 `layer_lens` 祖先锚点。子层
   只落盘本分支的增量改动。
2. **零改动连接级 SQLite 镜头：** 打开任意 worktree 时自动构建临时排除表、原表名视图
   （`nodes`、`edges`、`files`、`chunks`）及 `INSTEAD OF` 触发器。全部 CLI、MCP 工具与图查
   询无需修改即可在 **10 ms** p50 下无缝运行。
3. **共享内存映射向量段：** 单个 64 字节对齐的二进制文件（`vectors/root-<epoch>-<rev>.seg`）
   通过 epoch 掩码供 `main` 与所有子层共享，绝不按 worktree 重复存储 embedding。
4. **干净根层保护与安全锚定：** 存在子层时，根层只在干净的 `main` worktree 上同步，杜绝未提
   交改动向下泄漏，同时读取始终不中断。rebase 后运行 `rem-graph sync --reanchor` 或开启
   `[layers] reanchor = "auto"` 即可前移锚点。

### 代理实战场景

- **`main` 上的风险与影响面核验：** 审查代理在 **9 ms** 内对干净的 `main` daemon 运行
  `callers`、`impact` 与 `flows`，在 PR 开启前评估爆炸半径并拦截破坏性改动。
- **`main` 上的精准工单与方案起草：** 规划代理结合 `explore`、`terms` 与 `flows` 直接附上准
  确文件路径、待扩展符号、受影响流程与 `note` 护栏约束。
- **`main` 上的活架构文档与知识库：** 文档代理持续从确定性图谱刷新模块依赖图与新人指南，彻
  底消除 wiki 过时问题。
- **多编码代理并行交付工单：** 同时拉起 5–10 条隔离的 `ticket/<feature>/<id>` 子层，每条仅需
  **8.1 s / 3.0 MiB** —— 既能看见完整 `main` 与本分支改动，又与兄弟工单及 `main` 严格隔离。

### 独立完整索引 vs. Layer-Lens（39,451 文件仓库中的 20 文件工单）

| 指标                      | 独立完整索引 | 共享索引的一层 | 优势                           |
| :------------------------ | -----------: | -------------: | :----------------------------- |
| 创建耗时                  |        261 s |      **8.1 s** | **快 32×**                     |
| 额外磁盘占用              |    2,949 MiB |    **3.0 MiB** | **省 980×**                    |
| 创建时峰值内存            |      1.4 GiB |    **391 MiB** | **低 3.6×**                    |
| `callers` 查询延迟（p50） |        10 ms |      **10 ms** | 零视图开销                     |
| 分支隔离与父层继承        |            – |         **是** | 分支精准一致，对 `main` 不可见 |

```bash
rem-graph init ~/src/app                                  # 在 main 建根索引并启动 main daemon
git -C ~/src/app worktree add ../app-t1 -b ticket/f/1
rem-graph init ~/src/app-t1 --parent ~/src/app            # 约 8 s / 3 MiB 挂载子层
rem-graph layers ~/src/app                                # 查看分支、父层、锚点与状态
rem-graph sync --reanchor ~/src/app-t1                    # rebase 后前移锚点
```

Schema 契约：[`docs/data-model.md`](../data-model.md#layered-storage) · 命令参数：
[`docs/cli.md`](../cli.md#rem-graph-init---parent--child-layers-of-one-index)。

---

## Terms：把团队自己的业务说法映射到代码名称

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../site/public/rem-graph-terms-dark.webp" />
  <img src="../site/public/rem-graph-terms-light.webp" width="940" alt="Terms 将团队用语映射到代码标识符，供 explore 和 semantic 查询使用。" />
</picture>
</div>

需求文档、聊天讨论和工单说 `"sign up"`、`"payment slip"` 或 `"enroll a student"`，而代码里叫
`EnrollmentService.enroll` 和 `ReceiptService`。**term** 用一行 JSON 连通两者，让 `explore`
与 `semantic` 在遇到团队用语时直达目标代码：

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

| 真实项目查询集（84 条术语、328 次查询） | RemGraph（无 terms） | RemGraph（有 terms） | sunerpy |
| :-------------------------------------- | -------------------: | -------------------: | ------: |
| 已声明的团队短语（`explore`）           |                  17% |              **96%** |     10% |
| 已声明的团队短语（`semantic` Top-5）    |                   4% |              **71%** |       – |
| 未声明 term 的流程短语（`explore`）     |              **24%** |              **24%** |      7% |

- **如何解读评测数据：** 从 17% 到 96% 的提升是在评测者已建立映射的短语上测得的，用于展示机
  制本身而非未映射查询的泛化结果。term 将代码标识符注入检索；流程的 `phrases` 只决定流程如何
  展示，不改变检索召回。
- **多语种与变音符号容错：** 设置 `[terms] ignore_diacritics = true` 后，`cafe` 可匹配已声明
  的 `café`。匹配以完整词为单位，不会从未分词的中文或日文句子中自动提取短语。
- **可复利代理记忆 + CI 守护：** 内置 [代理 skill](../../skills/rem-graph/SKILL.md) 引导代理
  在查清陌生术语后自动补充映射，`rem-graph terms check -p .` 在目标符号重命名或删除时拦截
  CI（编写规范见 `rem-graph terms guide`）。

---

## Flows：让每次改动落在真实的业务主流程内

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../site/public/rem-graph-flows-dark.webp" />
  <img src="../site/public/rem-graph-flows-light.webp" width="940" alt="学生报名流程从控制器经过业务逻辑和事件处理器，连接到界面及端到端测试。" />
</picture>
</div>

静态调用图会止步于运行时边界——事件总线、异步队列、依赖注入接口、前端界面与端到端测试。
**flow** 一次性声明串联这些地标的业务链路，并在最容易走偏的步骤写上 `note` 护栏：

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

- **查询时即刻浮现护栏：** 命中两个及以上词组成的短语时，`explore` 在答案开头展示步骤、
  `note` 与 `via`（单词短语在结尾提示流程名）；`node` 与 `impact` 显示步骤标签，`flows show
<id>` / `rem_graph_flow` 查看完整声明。
- **按 diff 审查改动：** `rem-graph flows touched -p .` 根据已修改文件列出受影响的已声明流程；
  配合 `impact` 排查图谱间接依赖后再确定测试范围。
- **CI 校验的活架构规范：** 用 `rem-graph flows draft` 从入口调用链一键起草声明，用
  `rem-graph flows guide` 统一格式，用 `rem-graph flows check -p .` 在 CI 中捕获漂移（参考
  monorepo 全部 **55 / 55** 个生产流程均无误解析）。

---

## 共享 daemon：为多代理笔记本而调校

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../site/public/rem-graph-daemon-dark.webp" />
  <img src="../site/public/rem-graph-daemon-light.webp" width="940" alt="RemGraph 共享 Daemon 架构：多个 MCP 客户端、IDE 与 CLI 共享一个常驻本地进程，通过热重载的 share_queries、memory_limit_mb 与 log_retention_days 管控资源并提供无损进程内降级。" />
</picture>
</div>

区别于只允许单客户端独占的嵌入式库，RemGraph 为每份索引（分层模式下为每个 region）运行
**单个本地共享 daemon**，通过系统级单写锁统一承载文件监听、增量同步（无变化 **0.65 s**、改
1 文件 **1.9 s**、峰值内存 **70–525 MiB**）、热查询缓存与 32 MB embedding 表。

`config.toml` 中三项热重载开关保存即生效，无需重启：

```toml
[daemon]
share_queries = true      # 所有 MCP 会话复用一个常驻热 daemon；false：各会话直读索引
memory_limit_mb = 1536    # 内存占用超限时优雅退出释放给系统；0 表示关闭限制
log_retention_days = 7    # 自动清理超过 N 天的 daemon.log 记录；0 表示全部保留
```

- **多 IDE + 多代理并发（`share_queries`）：** Claude Code、Cursor、Zed、Codex 与终端 CLI 同
  时连入同一仓库，缓存与 32 MB embedding 表在内存中仅加载一次。
- **全天稳定不爆内存（`memory_limit_mb`）：** 大规模拉取或 rebase 后的峰值内存不会永久滞留——
  超限时 daemon 优雅退出释放内存，在线 MCP 会话自动在进程内回答只读请求，**零调用丢失**。
- **长期值守的 `main` 枢纽（`log_retention_days`）：** 让 `main` daemon 连续数周值守，
  `daemon.log` 在启动及每 24 小时自动清理过期条目。

无状态 CI 可设置 `REM_GRAPH_NO_DAEMON=1`；异常断电遗留过期锁时，运行 `rem-graph unlock .` 安
全清理。

---

## 性能对比

在同一份 **39,451 文件**生产 monorepo（**20,039** 个源码文件、**36.2 万**节点、**108 万**条
边）上对比三款开源 Rust 代码图谱工具：

| 能力维度                               | **RemGraph**                                                       | **[sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust)** | **[Jakedismo/codegraph-rust](https://github.com/Jakedismo/codegraph-rust)** |
| :------------------------------------- | :----------------------------------------------------------------- | :---------------------------------------------------------------------- | :-------------------------------------------------------------------------- |
| 架构方案                               | 确定性图谱 + 32 MB 静态 embedding + 分层存储                       | 确定性图谱，无语义模型                                                  | SurrealDB 图谱 + embedding + LLM 代理                                       |
| 是否依赖外部 LLM / API                 | **否**（100% 本地，纯 CPU）                                        | 否                                                                      | 是（Ollama、OpenAI、Anthropic 等）                                          |
| 多代理并发访问                         | **是**（共享热 daemon + WAL + 无损降级）                           | 单进程 CLI / 各自直读                                                   | 嵌入式单客户端独占锁                                                        |
| 多 worktree 索引（`layer-lens`）       | **是**（每工单 **8.1 s · 3.0 MiB**；干净 `main` 中枢）             | 否（每个 worktree 完整复制）                                            | 否                                                                          |
| `callers` / `impact` 延迟（p50 / p95） | **9 ms / 23–26 ms**（**快 245×**）                                 | 2.2 s / 25.6 s                                                          | 非确定性（受限于 LLM）                                                      |
| `search` / `node` / `callees`（p50）   | **8–9 ms**（**快 25×**）                                           | 215 ms                                                                  | –                                                                           |
| `explore` 延迟（p50）                  | **239 ms**（定位 `72 ms`）                                         | 1.8 s                                                                   | –                                                                           |
| 自然语言定位（名称 / 文件召回）        | **58% / 63%**（**82%** 命中 ≥1 目标文件）                          | 7% / 4%（5% 命中）                                                      | 需要 LLM 服务                                                               |
| 项目词汇（`terms`）                    | **有**（已声明短语 **17% → 96%**）                                 | 无（10%）                                                               | 无                                                                          |
| 业务流程（`flows`）                    | **有**（`touched`、`check`、`draft`；55/55 验证）                  | 无                                                                      | 无                                                                          |
| 增量 `sync`（0 / 1 / 50 文件）         | **0.65 s / 1.9 s / 12.9 s**                                        | 3.3 s / 7.7 s / 28.7 s                                                  | –                                                                           |
| 同步时峰值内存                         | **70–525 MiB**（**低 10×–80×**）                                   | 5.5–5.7 GiB                                                             | –                                                                           |
| 完整冷索引（20,039 文件）              | **223 s** 墙钟 / **477 s** CPU（**1.5 GiB** RSS）                  | 231 s 墙钟 / 924 s CPU（1.9 GiB RSS）                                   | 70 分钟内未完成                                                             |
| 笔记本 daemon 控制项（`config.toml`）  | **有**（`share_queries`、`memory_limit_mb`、`log_retention_days`） | 无                                                                      | 无                                                                          |

在确定性调用图上，RemGraph 与 `sunerpy/codegraph-rust` 逐符号一致（57 个对比符号 Jaccard
**1.000**，精确名称搜索同为 hit@1 **0.88**），同时查询快至 **245×**、冷索引 CPU 消耗接近减
半、同步内存低 **10×–80×**。完整方法与数据见
[`docs/benchmark-comparison.md`](../benchmark-comparison.md)。

---

## 支持语言

RemGraph 在同一套 schema 中解析 **38 种代码与模板语言 ID**（含 29 种一级完整 AST/调用图语
言、嵌入式模板以及 Godot、Tauri 与 JS/TS/Python 生态边）：

TypeScript · TSX · JavaScript · JSX · Rust · Python · Go · Java · C++ · C · C# · Swift · Kotlin ·
Scala · Dart · Ruby · PHP · Lua · Zig · Elixir · OCaml · Haskell · Bash · Vue · Svelte · Astro ·
HTML/Embedded Templates · Godot（`GDScript`、`.tscn`、`.tres`、`project.godot`） · Tauri IPC ·
ArkTS · Pascal · CFML

分级清单与解析边界见 [`docs/languages.md`](../languages.md)。

---

## 安装

### 带校验的 Release 安装器

自动匹配平台归档、校验 `SHA256SUMS` 并安装原生 `rem-graph` 二进制：

```sh
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

```powershell
# Windows PowerShell 5.1+
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

安装器同时拉取 **32 MB** 静态 embedding 表 `potion-code-16M-v2`（按 revision 与 SHA-256 锁
定），供纯 CPU 离线语义搜索使用。可用 `REM_GRAPH_NO_MODEL=1` 跳过或用
`REM_GRAPH_MODEL_PATH` 自定义路径（[详见](../site/en/guide/install.md#the-semantic-search-model)）。

### 从 Git 构建

内置 SQLite：

```bash
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
# 或从本地目录安装：
cargo install --locked --path crates/rem-graph-cli
```

<details>
<summary>锁定版本、预构建归档与构建溯源验证</summary>

锁定精确发布版本：

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.sh \
  | REM_GRAPH_VERSION=vX.Y.Z sh
```

```powershell
$env:REM_GRAPH_VERSION = "vX.Y.Z"
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.ps1 | iex
```

GitHub Releases 提供六平台原生预构建归档（Linux 静态 musl 链接 `mimalloc`；macOS 与 Windows
原生构建）：

| 平台                | Target                       | 归档格式  |
| :------------------ | :--------------------------- | :-------- |
| Linux x86_64        | `x86_64-unknown-linux-musl`  | `.tar.gz` |
| Linux ARM64         | `aarch64-unknown-linux-musl` | `.tar.gz` |
| macOS Intel         | `x86_64-apple-darwin`        | `.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin`       | `.tar.gz` |
| Windows x86_64      | `x86_64-pc-windows-msvc`     | `.zip`    |
| Windows ARM64       | `aarch64-pc-windows-msvc`    | `.zip`    |

使用 GitHub CLI 验证构建溯源：

```bash
gh attestation verify rem-graph-X.Y.Z-x86_64-unknown-linux-musl.tar.gz \
  --repo HungNguyenThac/rem-graph \
  --signer-workflow HungNguyenThac/rem-graph/.github/workflows/release.yml \
  --deny-self-hosted-runners
```

</details>

---

## 快速上手

```bash
cd /path/to/project
rem-graph init .                                        # 构建索引（files、nodes、edges）
rem-graph status .                                      # 精简健康与待同步检查（加 -v / --json 查看详情）
rem-graph search "main" -p .                            # 精确符号与行号
rem-graph explore "startup and configuration flow" -p . # 原文源码 + 调用链 + 匹配流程
```

按已知线索选择最合适的查询命令：

| 你已知                 | 推荐命令                                           |
| :--------------------- | :------------------------------------------------- |
| 精确符号名称           | `search`、`node`、`callers`、`callees`、`impact`   |
| 功能意图，不知符号名   | `semantic`，再将返回符号送入图查询命令             |
| “X 在多文件间如何流转” | `explore` 加一句自然语言或 2–4 个标识符            |
| 业务流程               | `flows list` · `flows show <id>` · `flows touched` |

---

## CLI

生命周期命令（`init`、`sync`、`index`、`status`、`layers`）接受位置路径；研究查询命令接受查
询词或符号名并附带 `-p/--path`：

```bash
# 索引生命周期
rem-graph status .                 # 精简健康与待同步检查（加 -v / --json 查看完整统计）
rem-graph sync .
rem-graph index .                  # 全量干净重建
rem-graph unlock .                 # 清除异常退出遗留的过期锁

# 检索与符号查看
rem-graph search "symbol" -p .     # 别名：query
rem-graph explore "area or flow" -p .
rem-graph semantic "what the code does" -p .
rem-graph node "symbol-or-id" -p .
rem-graph files -p . --format tree

# 调用关系与影响面
rem-graph callers "symbol" -p .
rem-graph callees "symbol" -p .
rem-graph impact "symbol" -p .

# 项目词汇、业务流程与分层索引
rem-graph terms check -p .
rem-graph flows touched -p .
rem-graph layers .

# 服务
rem-graph serve --mcp --path .
rem-graph serve --http --path .
rem-graph mcp list
rem-graph http list
```

完整参考：[`docs/cli.md`](../cli.md)。

---

## MCP

一行命令自动配置支持的编码代理：

```bash
rem-graph install --yes
rem-graph install --yes --init
rem-graph install --target=codex,claude,kiro --yes
```

或在任意 MCP 客户端中手动注册 stdio 服务器：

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

- **支持 15+ 客户端：** Claude Code、Cursor、Codex CLI、OpenCode、Gemini CLI、Antigravity
  IDE、Kiro、Zed、VS Code（GitHub Copilot）、GitHub Copilot CLI、JetBrains IDEs、Trae、Qoder、
  Hermes Agent 与 Zuno。
- **开箱即用：** 遵循 `CLAUDE_CONFIG_DIR` 与 `CODEX_HOME`，默认为 Claude Code 写入
  `alwaysLoad: true`、为 Copilot CLI 写入 `deferTools: "never"`。
- **多项目与新协议兼容：** 支持按调用 `projectPath`、client roots 或工作区识别，每项目共享单
  一写入 daemon，兼容 `2024-11-05` 至无状态 `2026-07-28` 协议协商；可通过
  `REM_GRAPH_MCP_TOOLS` 调整暴露工具（[`docs/mcp.md`](../mcp.md)）。

---

## Agents 与 IDE

一条命令为检测到的代理（**Claude Code**、**Antigravity**、**Codex**、**Cursor / Grok Build**）
安装项目级 MCP 配置、内置 skill、根目录指令（`AGENTS.md` 与 `CLAUDE.md`）、默认三组 hooks
（`search-method-guard`、`large-read-guard` 与内置 `ponytail`，自动检测全局安装避免重复注入）
并初始化索引（`rem-graph install` 仅作用于当前项目，不会改动全局配置；传入 `--no-hooks` 可跳过
hooks）：

```bash
rem-graph install --target=auto --yes --init
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init
rem-graph init --target=kiro .
rem-graph init --target=zed .
```

使用 `rem-graph uninstall --target=auto --yes` 移除项目级配置。

<details>
<summary>给 AI Agent 的分步安装手册</summary>

1. **检查或安装二进制：** 运行 `rem-graph --version`（以及 `node --version` 供 hooks 使用）。如未
   安装，执行
   `curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh`
   （macOS/Linux）或
   `irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex`
   （Windows）。
2. **在仓库根目录一键安装并建索引：**
   `rem-graph install --target=auto --yes --init`（或显式指定
   `--target=claude,antigravity,codex,grok-build`）。
3. **验证安装结果：**
   - 索引：运行 `rem-graph status .`，确认输出 `OK (...)`（需要完整统计或 JSON 字段时再加 `-v`
     或 `--json`；guard hooks 仅在 `.rem-graph/rem-graph.db` 或 `.rem-graph/layer.json` 存在后生效）。
   - Skill：运行 `rem-graph skill status`，确认状态为 `current`。
   - Hooks：检查 `.claude/settings.json`（Claude Code）、`.agents/hooks.json`（Antigravity）、
     `.codex/hooks.json`（Codex）或 `.cursor/hooks.json`（Cursor / Grok Build）。
   - 根指令文件：确认 `<project>/AGENTS.md` 与 `<project>/CLAUDE.md` 均包含
     `<!-- REM_GRAPH_START -->` … `<!-- REM_GRAPH_END -->` 区块。
4. **各客户端一次性激活：**
   - **Codex：** 信任项目并在 Codex 中运行 `/hooks` 批准 `.codex/hooks.json`。
   - **Antigravity：** 确保 `~/.gemini/config/mcp_config.json` 中已全局注册 `rem-graph`
     （`command: "rem-graph"`、`args: ["serve", "--mcp"]`，不含 `type` 字段；项目级
     `.agents/skills/` 与 `.agents/hooks.json` 已安装完成）。
   - **所有客户端：** 重启 Agent / IDE 会话以加载新的 MCP 与 hooks。

</details>

升级后可单独检查或刷新内置代理 skill：

```bash
rem-graph skill install --yes
rem-graph skill status
rem-graph skill update --dry-run --diff
```

<details>
<summary>给编码代理的精简协作守则</summary>

1. 调研前先运行 `rem-graph status <project>`（仅在需要完整统计或机器可读字段时再加 `-v` / `--json`）。
2. 架构理解、排障或跨文件流程优先使用 `rem_graph_explore`。
3. 已知名称时用 `rem_graph_search` 定位，用 `rem_graph_node` 查看源码与调用轨迹。
4. 修改共享符号前运行 `rem_graph_impact`。
5. 回答以 `Flows this question names` 开头时，沿声明步骤扩展，避免重复实现并行流程。
6. 业务说法未命中、随后找到目标代码时，将映射记录到 `.rem-graph/terms.json`。
7. 信任结构索引，仅重读明确标旧的文件。
8. 日常追平使用 `rem-graph sync <project>`，仅在必要时执行全量 `index`。

</details>

完整矩阵：[`docs/cli.md`](../cli.md)、[`docs/mcp.md`](../mcp.md) 与
[`editors/zed/README.md`](../../editors/zed/README.md)。

---

## 确定性与安全

RemGraph 保障字节稳定节点 ID、canonical golden 产物、SQLite schema 一致性、确定性排序、项目
内限定访问及歧义时 fail closed，增量同步持续与全量干净索引对照验证。静态图谱无法单独覆盖反
射、动态分派与事件总线——借助 [flows](#flows让每次改动落在真实的业务主流程内) 衔接这些运行
时边界。详见 [`docs/data-model.md`](../data-model.md)、
[`docs/equivalence.md`](../equivalence.md) 与 [`SECURITY.md`](../../SECURITY.md)。

<details>
<summary>常见故障速查</summary>

| 现象                                            | 常见原因                                         | 处理方式                                                                                                                |
| :---------------------------------------------- | :----------------------------------------------- | :---------------------------------------------------------------------------------------------------------------------- |
| `explore` 未命中团队专用术语                    | 短语未声明、`terms.json` 有误或未安装 32 MB 模型 | 添加 [term](#terms把团队自己的业务说法映射到代码名称)；运行 `rem-graph terms check -p .` 与 `rem-graph status . --json` |
| flow 步骤报 `missing`、`ambiguous` 或 `moved`   | 符号重命名或跨文件重名                           | 运行 `rem-graph flows check -p .`，修正 `symbol` 或补充 `file`                                                          |
| 回答开头提示 "edited since the last index sync" | 上次同步后文件有修改                             | 直接阅读所列文件；无 watcher 时运行 `rem-graph sync .`                                                                  |
| 根层 `sync` 拒绝并列出修改路径                  | 存在活跃子层且 `main` worktree 不干净            | 在 `main` 提交或 stash；读取仍由最近干净同步响应                                                                        |
| worktree 分支提示 `init --parent`               | 该分支尚未注册分层                               | 运行 `rem-graph init <worktree> --parent <parent>`                                                                      |
| 大型同步后 daemon 重启                          | 超过 `memory_limit_mb` 并优雅释放内存            | 调高 `memory_limit_mb`（或设 `0`）；查看 `daemon.log`                                                                   |
| 异常关机后遗留过期锁                            | 上一进程持锁退出                                 | 运行 `rem-graph unlock .`                                                                                               |

更多排查指南：[`docs/troubleshooting.md`](../troubleshooting.md)。

</details>

---

## 开发

```bash
git clone https://github.com/HungNguyenThac/rem-graph.git
cd rem-graph
make hooks
make check
```

`make check`（`make ci`）运行完整本地质量检查；`make pre-ci` 追加发布打包与冒烟测试。提交 PR
前请阅读 [`CONTRIBUTING.md`](../../CONTRIBUTING.md) 与 [`AGENTS.md`](../../AGENTS.md)。

## 文档

- [`docs/README.md`](../README.md) — 文档总览
- [`docs/architecture.md`](../architecture.md) — 工作区与运行时架构
- [`docs/cli.md`](../cli.md) — 完整 CLI 参考
- [`docs/mcp.md`](../mcp.md) — MCP 传输、工具与客户端集成
- [`docs/data-model.md`](../data-model.md) — SQLite schema 与分层存储
- [`docs/languages.md`](../languages.md) — 语言覆盖与分析边界
- [`docs/equivalence.md`](../equivalence.md) — 确定性 golden 契约
- [`docs/benchmark-comparison.md`](../benchmark-comparison.md) — 三工具对比方法与数据
- [`docs/upstream-sync/UPSTREAM.md`](../upstream-sync/UPSTREAM.md) — 上游同步台账
- [`docs/troubleshooting.md`](../troubleshooting.md) — 故障诊断流程

## 致谢

RemGraph 基于原仓库 [sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust) 衍生开
发（详见 [`NOTICE`](../../NOTICE)）。衷心感谢原作者 [sunerpy](https://github.com/sunerpy) 创建并
维护了原版 Rust 实现，为本项目奠定了基础。

## 许可证

MIT — 见 [`LICENSE-MIT`](../../LICENSE-MIT)。
