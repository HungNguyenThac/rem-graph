# 接入编码 Agent

本页说明如何让编码 Agent 或编辑器通过 MCP 使用 RemGraph 的索引，以及接入后 Agent 可以问哪些问题。

<FlowDiagram kind="agentic-mcp-worktrees" locale="zh" aria-label="多个编码助手如何通过本机 MCP（stdio 或 HTTP）连接 RemGraph 的共享索引与隔离工作树。" caption="编码助手通过本机 MCP（stdio 或回环 HTTP）确定性地查询 RemGraph 索引，全程零云端上传。" />

RemGraph 以 MCP 服务的形式运行。配置好的 Agent 用工具调用提出结构性问题，不必逐个搜索和读取文件，得到的回答直接包含相关源码以及它们之间的调用关系。

## 自动写入配置

```sh
rem-graph install --yes --init
```

`install` **仅作用于当前项目目录**（不会修改 `~/.claude.json`、`~/.gemini/config/mcp_config.json` 等用户全局配置；传入 `--global` 会直接拒绝）。单条命令会自动完成以下配置：

1. **MCP 配置**（`rem-graph serve --mcp`）：写入每个支持项目级 MCP 的 Agent 配置文件。
2. **项目级 Hooks**（默认开启，传入 `--no-hooks` 可跳过）：为 **Claude Code**（`.claude/`）、**Antigravity**（`.agents/`）、**Codex**（`.codex/`）和 **Cursor / Grok Build**（`.cursor/`，`--target=cursor` 或 `--target=grok-build`）安装 `search-method-guard`、`large-read-guard` 和内置 `ponytail`（自动检测全局 Ponytail，避免重复注入）。
3. **可选维护/恢复 Skill**（默认关闭，传 `--with-skill` 启用）：写入各 Agent 的项目 skill 目录（`SKILL.md`、`references/{layers,queries,vocabulary}.md` 和 `.rem-graph-skill.json`；日常代码检索已由 MCP `initialize` 指令覆盖）。
4. **项目根目录指令文件**：自动创建或更新 `<project>/AGENTS.md` 与 `<project>/CLAUDE.md` 中的 RemGraph 标记块，保留所有既有内容。
5. **项目索引**（传入 `--init` 时）：建立 `.rem-graph/` 索引，使查询与 guard hooks 立即生效。

支持的 Agent 和编辑器：Claude Code、Cursor / Grok Build（`cursor`、`grok-build`、`grokbuild`、`grok`）、Codex CLI、opencode、Hermes Agent、Gemini CLI、Antigravity IDE、Kiro、Trae、Qoder、Zed、Zuno、VS Code（GitHub Copilot）、GitHub Copilot CLI 和 JetBrains IDE（GitHub Copilot）。由于 `rem-graph install` 仅作用于当前项目（`--global` 会被拒绝），仅支持全局配置的目标（**Hermes Agent**、**GitHub Copilot CLI** 和 **JetBrains IDE**）会被 `rem-graph install` 跳过，需在其用户级配置文件中手动注册 MCP。

| 需要                                            | 运行                                                                          |
| ----------------------------------------------- | ----------------------------------------------------------------------------- |
| 一步安装 MCP、Hooks、精简根指令并建立索引       | `rem-graph install --target=auto --yes --init`                                |
| 指定多个 Agent                                  | `rem-graph install --target=claude,antigravity,codex,grok-build --yes --init` |
| 按需同时安装维护/恢复 SKILL.md                  | `rem-graph install --target=auto --with-skill --yes`                          |
| 跳过 Hooks 安装                                 | `rem-graph install --target=auto --no-hooks --yes`                            |
| 只查看 MCP 配置片段，不写入文件                 | `rem-graph install --print-config cursor`                                     |
| 卸载当前项目配置（MCP、Hooks、Skill、根标记块） | `rem-graph uninstall --target=auto --yes`                                     |

重复运行会原地幂等更新，保留同一文件中的其他 MCP 服务和用户自定义 Hooks。对于在项目目录外启动 MCP 服务的编辑器（Kiro、Zed、VS Code、Cursor / Grok Build、Trae、Qoder），项目级安装会自动追加 `--path <project>`。[CLI 参考](../../cli.md#rem-graph-install--uninstall--wire-up-ai-agents)列出了各 Agent 使用的配置文件。

## 给 AI Agent 的分步安装手册（Step-by-step Runbook）

当用户要求 AI 在仓库中安装和配置 RemGraph 时，按以下步骤依次执行：

### 步骤 1 — 检查或安装 `rem-graph` 可执行文件

```sh
rem-graph --version
```

若 `PATH` 中未找到 `rem-graph`，先执行安装（详见 [安装](install.md)）：

- **macOS / Linux：** `curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh`
- **Windows (PowerShell)：** `irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex`

确认 `rem-graph --version` 输出版本号，且 `node --version` 可用（项目级 Hooks 依赖 Node.js）。

### 步骤 2 — 在仓库根目录运行一键安装与索引

```sh
rem-graph install --target=auto --yes --init
```

或显式指定团队使用的客户端：

```sh
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init
```

### 步骤 3 — 验证索引、Hooks、Skill 与根目录指令

1. **检查索引状态：**
   ```sh
   rem-graph status .
   ```
   确认输出 `OK (details: status -v | commands: --help)`（需要完整文件/节点/边统计或 `--json` 字段如 `fileCount`、`nodeCount`、`edgeCount` 时再加 `-v` 或 `--json`；仅当 `.rem-graph/rem-graph.db` 或 `.rem-graph/layer.json` 存在时，guard hooks 才会生效）。
2. **检查 Skill 状态（若传入了 `--with-skill`）：**
   ```sh
   rem-graph skill status
   ```
   确认目标客户端的 Skill 均为 `up to date`。
3. **检查 Hooks 文件：**
   - **Claude Code**：`.claude/settings.json` 包含指向 `.claude/hooks/rem-graph/` 的 `PreToolUse`、`SessionStart`、`UserPromptSubmit`、`SubagentStart`。
   - **Antigravity**：`.agents/hooks.json` 包含 `rem-graph-search-guard`、`rem-graph-read-guard`、`rem-graph-ponytail`。
   - **Codex**：`.codex/hooks.json` 包含指向 `.codex/hooks/rem-graph/` 的 `PreToolUse`、`SessionStart`、`UserPromptSubmit`。
   - **Cursor / Grok Build**：`.cursor/hooks.json`（`version: 1`）包含 `sessionStart`、`beforeSubmitPrompt`、`preToolUse`。
4. **检查根目录指令：** 确认 `<project>/AGENTS.md` 与 `<project>/CLAUDE.md` 均包含 `<!-- REM_GRAPH_START -->` … `<!-- REM_GRAPH_END -->` 区块。

### 步骤 4 — 各客户端一次性激活步骤

- **Codex CLI**：信任当前项目并在 Codex 中运行 `/hooks` 批准 `.codex/hooks.json` 中的 hook 哈希。
- **Antigravity IDE / CLI**：Antigravity 的 MCP 仅从用户全局文件读取（`~/.gemini/config/mcp_config.json`，旧版为 `~/.gemini/antigravity/mcp_config.json`），因此 `rem-graph install` 不会改动全局文件，仅安装项目级 `.agents/hooks.json`（如需 `.agents/skills/rem-graph/SKILL.md` 请加 `--with-skill`）。若本机尚未注册全局 MCP，在 `~/.gemini/config/mcp_config.json` 的 `mcpServers` 下添加一次即可（不要写 `type` 字段）：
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
- **所有客户端**：重启 Agent / IDE 会话以加载新的 MCP 与 Hooks。

## 单独管理 Agent Skill

内置维护/恢复 `SKILL.md` 为按需安装（可在 `rem-graph install` 时传 `--with-skill`，或运行 `rem-graph skill install`）。升级 `rem-graph` 后可通过以下子命令安装、检查或刷新：

```sh
rem-graph skill install --yes
rem-graph skill status
rem-graph skill update --dry-run --diff
rem-graph skill update
```

## 手动配置

任何 MCP 客户端都可以自行启动这个服务：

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

服务通过标准输入和标准输出通信。如果希望不论客户端在哪里启动服务，都固定使用同一个项目，请在 `args` 中加上 `"-p", "/path/to/project"`。

## 服务为哪个项目作答

不带 `-p` 启动时，服务按以下顺序寻找项目：

1. 工作目录本身或其上层中最近的、已建立索引的目录；
2. 如果没有找到，而工作目录是仓库或工作区的根目录，则使用其下唯一一个已建立索引的项目（必须恰好只有一个）；
3. 客户端连接时声明的工作区，前提是该工作区已建立索引。

如果都没有找到，所有工具仍然可用，但每次调用都必须用 `projectPath` 指定项目。存在多个已建立索引的项目时，服务不会替你猜测。[MCP 参考](../../mcp.md#project-resolution)

## Agent 可以问什么

| 问题                         | MCP 工具             | 对应的命令行                        |
| ---------------------------- | -------------------- | ----------------------------------- |
| 这块代码是怎么工作的？       | `rem_graph_explore`  | `rem-graph explore "<问题>"`        |
| 查看这个符号或文件           | `rem_graph_node`     | `rem-graph node <名称>`             |
| 它在哪里定义？               | `rem_graph_search`   | `rem-graph search <名称>`           |
| 谁调用了它？                 | `rem_graph_callers`  | `rem-graph callers <名称>`          |
| 它调用了什么？               | `rem_graph_callees`  | `rem-graph callees <名称>`          |
| 改动它会影响哪里？           | `rem_graph_impact`   | `rem-graph impact <名称>`           |
| 哪段代码做这件事？           | `rem_graph_semantic` | `rem-graph semantic "<问题>"`       |
| 这个业务流程由哪些部分组成？ | `rem_graph_flow`     | `rem-graph flows show <id>`         |
| 索引是否最新？               | `rem_graph_status`   | `rem-graph status`（`-v` 查看详情） |
| 哪些文件已建立索引？         | `rem_graph_files`    | `rem-graph files`                   |
| 有没有循环导入？             | `rem_graph_check`    | `rem-graph check`                   |
| 导出整张图                   | `rem_graph_export`   | `rem-graph export`                  |

Agent 的工具列表中默认显示五个核心工具（`explore`、`node`、`search`、`callers` 和 `semantic`），若默认项目声明了至少一个业务流程则自动追加 `flow`；其余工具仍然可以调用。设置 `REM_GRAPH_MCP_TOOLS` 可以自行指定列表，例如 `REM_GRAPH_MCP_TOOLS=explore,node,search,callers,semantic,flow,impact`。所有工具都是只读的，并按 MCP 的约定做了标注，遵循这些标注的 Agent 不会为调用请求确认。

## 通过 HTTP

偏好 HTTP 的编辑器，以及通过 SSH 进行的远程开发，可以使用 streamable HTTP 传输：

```sh
rem-graph serve --http            # 监听 127.0.0.1:8111
rem-graph serve --http --detach   # 同上，在后台运行
rem-graph http list               # 正在运行的 HTTP 服务
rem-graph http stop 127.0.0.1:8111
```

HTTP 服务没有身份验证。除非用 `--http-addr` 指定其他地址，它只监听本机；请保持这样的设置，或在它前面加上你自己的访问控制。[MCP 参考](../../mcp.md)

## 让回答保持最新

服务为它负责的每个已建立索引的项目启动或加入一个后台进程，由它监听文件并更新索引。同一项目上的所有 Agent 和编辑器共用这个进程。详见[保持索引最新](keeping-current.md)。
