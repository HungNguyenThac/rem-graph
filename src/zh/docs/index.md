---
description: "RemGraph 使用指南与参考文档目录：本地安装、快速上手、MCP 接入、Hook、配置、浏览器查看器与 CLI/MCP 参考。"
---

# RemGraph 文档

[安装并检查版本](../../../docs/site/guide/install.md)后，在项目根目录初始化索引或一键配置编码 Agent：

```sh
rem-graph init .
rem-graph status . -v
rem-graph install --target=auto --yes --init
```

索引保存在项目的 `.rem-graph/` 目录。按顶栏搜索（`⌘K` / `Ctrl+K`）可即时检索全部指南、CLI 命令与 MCP 工具。

## 使用指南

<div class="rg-docs-grid">
<div class="rg-docs-card">

[什么是 RemGraph](../../../docs/site/guide/what-is-rem-graph.md)

整体架构、确定性解析、本机混合检索、术语表（Terms）、业务流程（Flows）与 Layer-Lens。

</div>
<div class="rg-docs-card">

[安装](../../../docs/site/guide/install.md)

macOS、Linux 与 Windows 预编译包，附 SHA-256 校验与构建溯源验证。

</div>
<div class="rg-docs-card">

[快速上手](../../../docs/site/guide/quick-start.md)

用示例项目演练 `status`、`node`、`explore`、`search`、`callers` 与 `impact`。

</div>
<div class="rg-docs-card">

[接入编码助手](../../../docs/site/guide/agents.md)

一键完成项目级 MCP、默认 Hook、内嵌 Skill 与各客户端激活配置。

</div>
<div class="rg-docs-card">

[Agent 守护钩子（Hooks）](../../../docs/site/guide/hooks.md)

项目级 `search-method-guard`、`large-read-guard`（附 Markdown 大纲）与 `ponytail`，原生适配 4 大客户端。

</div>
<div class="rg-docs-card">

[项目术语表（Terms）](../../../docs/site/guide/terms.md)

在 `terms.json` 中将业务短语与非英语用语映射到准确符号，提升 `explore` 与 `semantic` 命中率。

</div>
<div class="rg-docs-card">

[业务流程（Flows）](../../../docs/site/guide/flows.md)

在 `.rem-graph/flows/` 中声明跨事件、异步任务、UI 与测试的完整业务行为，并在回答中自动呈现。

</div>
<div class="rg-docs-card">

[Layer-Lens（多分支工作树）](../../../docs/site/guide/layer-lens.md)

基于共享 `main` 根索引构建分支隔离子层，掌握 `init --parent`、`sync --reanchor` 与 `layers prune`。

</div>
<div class="rg-docs-card">

[配置](../../../docs/site/guide/configuration.md)

配置 `.rem-graph/config.toml`（`[indexing]`、`[explore]`、`[node]`、`[terms]`、`[flows]`、`[daemon]`、`[layers]`）。

</div>
<div class="rg-docs-card">

[浏览器查看器](../../../docs/site/guide/viewer.md)

在本地浏览器中查看调用方、类型层级、调用路径、模块结构图与未达代码。

</div>
<div class="rg-docs-card">

[保持索引同步](../../../docs/site/guide/keeping-current.md)

共享后台进程、文件监听、手动 `sync`、CI `affected` 测试筛选与锁恢复。

</div>
</div>

## 参考文档（English）

<div class="rg-docs-grid">
<div class="rg-docs-card">

[CLI 参考（English）](../../../docs/cli.md)

`rem-graph` 全部子命令、参数、Hook 与环境变量完整清单。

</div>
<div class="rg-docs-card">

[MCP 参考（English）](../../../docs/mcp.md)

全部 12 个 MCP 工具、`skeleton`/`maxChars` 模式、Markdown 文档读取、stdio 与 HTTP 传输。

</div>
<div class="rg-docs-card">

[浏览器查看器参考（English）](../../../docs/ui.md)

本地回环 API、实时更新、安全边界与前端开发说明。

</div>
<div class="rg-docs-card">

[支持的语言（English）](../../../docs/languages.md)

38 种代码与模板语言 ID、三档提取能力与自定义扩展名映射。

</div>
<div class="rg-docs-card">

[Godot 支持（English）](../../../docs/godot.md)

GDScript、`.tscn`、`.tres`、`.gdshader` 静态分析与 `rem-graph audit` 资源检查。

</div>
<div class="rg-docs-card">

[故障排查（English）](../../../docs/troubleshooting.md)

定位索引缓慢（`--debug`）、Hook/Node 排查、`--global` 变更、锁/WAL 警告与 WSL `/mnt/`。

</div>
</div>

## 架构与基准（English）

<div class="rg-docs-grid">
<div class="rg-docs-card">

[架构设计（English）](../../../docs/architecture.md)

工作区 Crate 依赖图、索引数据流、后台进程生命周期与确定性边界。

</div>
<div class="rg-docs-card">

[数据模型（English）](../../../docs/data-model.md)

SQLite 表结构、FTS5 全文索引、多分支分层存储、迁移与连接策略。

</div>
<div class="rg-docs-card">

[等价性说明（English）](../../../docs/equivalence.md)

节点 ID 公式、Oracle 层级、逐字节 Golden 契约与重新生成规则。

</div>
<div class="rg-docs-card">

[语法清单（English）](../../../docs/grammar-manifest.md)

Tree-sitter 语法、自定义提取器与 `tree-sitter-md` 文档大纲支持。

</div>
<div class="rg-docs-card">

[嵌入式提取（English）](../../../docs/embedded-extraction.md)

Vue、Svelte、Astro、Razor、Liquid 与 MyBatis 嵌入式区域的行号映射策略。

</div>
<div class="rg-docs-card">

[基准测试（English）](../../../docs/benchmark.md)

固定语料库、压测命令、A/B 对比协议与可复现证据要求。

</div>
<div class="rg-docs-card">

[基准测试结果（English）](../../../docs/benchmark-results.md)

当前基准快照状态以及发布可验证对比结果的检查清单。

</div>
<div class="rg-docs-card">

[基准对比（English）](../../../docs/benchmark-comparison.md)

延迟、召回率、Terms 增益与 Layer-Lens 实测方法及局限说明。

</div>
</div>

## 更多

<div class="rg-docs-grid">
<div class="rg-docs-card">

[常见问题](../../../docs/site/reference/faq.md)

关于隐私、`.rem-graph/`、紧凑 `status`、Hook、索引锁与 WSL 的常见解答。

</div>
<div class="rg-docs-card">

[社区](../../../docs/site/reference/community.md)

官方 GitHub Issues、版本发布、自助支持与开源贡献渠道。

</div>
<div class="rg-docs-card">

[隐私](../../../docs/site/privacy.md)

RemGraph 读取与写入文件的完整清单、离线承诺与端口监听说明。

</div>
<div class="rg-docs-card">

[开发者](../../../docs/site/developers.md)

从源码构建、工作区 Crate 说明、核心不变量与文档站点开发流程。

</div>
</div>
