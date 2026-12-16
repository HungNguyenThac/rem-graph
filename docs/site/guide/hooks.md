# Agent 守护钩子（Hooks）

让编码助手始终基于确定性代码图谱工作——拦截高噪声的结构化 `grep`/`rg` 扫描、限制大文件整读并自动附带 Markdown 大纲，同时在每次会话中执行最小改动编码纪律。

<FlowDiagram kind="agent-hooks" locale="zh" aria-label="RemGraph 项目级守护钩子如何在 Claude Code、Codex、Cursor 与 Antigravity 中拦截并引导工具调用。" caption="项目级 search-method-guard、large-read-guard 与 ponytail 钩子将助手引导至 RemGraph MCP、受控切片读取与最小改动 diff。" />

## 为什么 RemGraph 安装项目级钩子？

即使已经接入 MCP 服务，较长的编码助手会话仍容易退回到直接对 `src/` 跑 `rg` 或整文件读取 1,500 行源码。RemGraph 的钩子在 `PreToolUse` 与会话边界即时执行“图谱优先”约束——完全**项目本地（project-local）**，不修改任何全局配置，也无需安装外部 npm 依赖。

三套钩子均由 `rem-graph install --yes --init` 自动安装（可用 `--no-hooks` 跳过，用 `rem-graph uninstall --target=auto --yes` 一键卸载）。

## 前置条件

- **已建立索引的项目**：`search-method-guard` 与 `large-read-guard` 仅在项目根目录存在 `.rem-graph/rem-graph.db` 或 `.rem-graph/layer.json` 时生效。未初始化项目中的所有工具调用都会直接放行。
- **`PATH` 中的 Node.js**：确认 `node --version` 可正常输出。所有钩子脚本均为独立 `.mjs` 文件，仅使用 Node.js 内置模块。

## 三套内置钩子

### 1. `search-method-guard`

挂载于 Shell 命令（`Bash` / `run_command` / `Shell`）、`Grep`（`grep_search`）、`rem_graph_explore` 与 `rem_graph_semantic` 的 `PreToolUse` 阶段：

- **已索引仓库的结构化检索与目录扫描**：拦截针对文件或目录的 `grep` / `egrep` / `fgrep`（仅放行不带文件参数的管道标准输入），并拦截指向已索引代码树的 `rg` / `Grep`，引导改用 `rem_graph_search`、`rem_graph_node`、`rem_graph_callers` 或 `rem_graph_semantic`（`maxSnippetLines: 0`）。针对 `rg` 与 `Grep` 工具，未索引扩展名（`.md`、`.mdx`、`.mdc`、`.markdown`、`.json`、`.jsonc`、`.yaml`、`.toml`）、字面短语（`rg` 传 `-F`）以及单个已定位文件内的搜索可豁免放行。该守卫同时拦截 `find`、`git grep`、全仓库范围的 `git diff` / `git diff -U`（`> 5`），以及已索引目录上的 `ls` / `git ls-files`。
- **Shell 文件倾倒**：对仓库内源码文件执行 `cat`、`head`、`tail`、`less`、`more`、`nl`、`bat` 及非原地修改的 `sed`/`awk` 时，**无论文件大小一律拦截**（引导改用 `rem_graph_node` 或 `Read`）；对 Markdown 文件（含 `sed -n`）则执行与 `large-read-guard` 一致的大小与 Markdown 大纲约束。
- **`rem_graph_explore` 守卫**：拦截单词符号查询（引导使用 `rem_graph_node`、`rem_graph_callers` 或 `rem_graph_impact`）以及超过 4 词的非问句符号列表（引导使用支持单次最多 10 个符号的 `rem_graph_node` `symbols: [...]`）。
- **`rem_graph_semantic` 守卫**：将 `maxSnippetLines` 保持为 `0`（已为默认值，省略或显式传 `0` 均放行，非零值会被拦截；CLI：`--max-snippet-lines 0`），先定位文件位置再按需用 `rem_graph_node(symbols: [...])` 读取符号源码。

### 2. `large-read-guard`

挂载于仓库内代码与 Markdown 文件的 `Read`（Antigravity 中为 `read_file` / `view_file`）`PreToolUse` 阶段：

| 常量                   | 默认值   | 说明                                           |
| ---------------------- | -------- | ---------------------------------------------- |
| `LARGE_READ_LINES`     | `250`    | 超过 250 行的文件必须按有限切片读取。          |
| `MAX_READ_SLICE_LINES` | `200`    | 大文件单次读取切片的最大行数。                 |
| `MAX_READ_CHARS`       | `25_000` | 字符数上限，防止超宽表格或压缩文件冲爆上下文。 |

对于**任意**包含至少一个标题的非空 `.md`/`.mdx`/`.markdown` 文件，不带范围限制的 `Read` 无论行数多少都会触发 Markdown 大纲重定向：`read.mjs` 会在 1.5 秒超时内自动执行

```bash
rem-graph node <relPath> --symbols-only --strict -p <root>
```

并将标题大纲以及下一段安全可读的行区间直接附带在拦截提示中，让助手能一步跳到目标章节。不含标题的 Markdown 文件仅在预算范围内（`<= 250` 行且 `<= 25,000` 字符）直接放行，超出预算时仍需按有限切片读取。

### 3. `ponytail`

独立封装的编码纪律钩子（改编自 `DietrichGebert/ponytail`，MIT 许可），挂载于 `SessionStart`、`UserPromptSubmit`（Antigravity 中为 `PreInvocation`，Cursor 中为 `beforeSubmitPrompt`）及 `SubagentStart`（Claude Code）：

- 执行精简优先阶梯（YAGNI → 复用仓库现有工具 → 标准库 → 平台原生能力 → 最小可行 diff）。
- **自动去重**：若本机已全局安装 Ponytail，自动跳过注入，避免重复提示。
- **运行时控制**：默认模式为 `full`；可随时通过 `/ponytail lite`、`/ponytail full`、`/ponytail ultra` 切换，或输入 `stop ponytail` / `normal mode` 在当前会话关闭。

## 各客户端安装文件清单

`rem-graph install` 原生支持四大客户端生态，并完整保留你原有的自定义钩子与 MCP 配置：

| 客户端                  | 钩子配置文件            | 脚本目录                   | 适配器 / 事件                                                              |
| ----------------------- | ----------------------- | -------------------------- | -------------------------------------------------------------------------- |
| **Claude Code**         | `.claude/settings.json` | `.claude/hooks/rem-graph/` | 原生（`PreToolUse`、`SessionStart`、`UserPromptSubmit`、`SubagentStart`）  |
| **Codex CLI**           | `.codex/hooks.json`     | `.codex/hooks/rem-graph/`  | 原生（`PreToolUse`、`SessionStart`、`UserPromptSubmit`）                   |
| **Antigravity**         | `.agents/hooks.json`    | `.agents/hooks/rem-graph/` | `antigravity-adapter.mjs`（`PreToolUse`、`SessionStart`、`PreInvocation`） |
| **Cursor / Grok Build** | `.cursor/hooks.json`    | `.cursor/hooks/rem-graph/` | `cursor-adapter.mjs`（`sessionStart`、`beforeSubmitPrompt`、`preToolUse`） |

> **Codex CLI 一次性步骤**：信任项目目录并在 Codex 内运行 `/hooks`，批准 `.codex/hooks.json` 中的脚本哈希。

## 核心命令

```bash
# 一步安装 MCP、钩子、内置 Skill、根目录指令并建立索引
rem-graph install --target=auto --yes --init

# 显式指定目标客户端
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init

# 仅安装 MCP 与 Skill，跳过钩子
rem-graph install --target=auto --no-hooks --yes

# 干净卸载全部由 RemGraph 管理的 MCP、钩子与 Skill
rem-graph uninstall --target=auto --yes
```

## 故障排查

| 现象                                  | 可能原因                                             | 解决方法                                                                                                                                    |
| ------------------------------------- | ---------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| 执行 `rem-graph install` 后钩子未触发 | 项目尚未建立索引，或尚未重启 IDE / 助手会话。        | 运行 `rem-graph init .`（确认存在 `.rem-graph/rem-graph.db` 或 `.rem-graph/layer.json`）并重启会话。                                        |
| 钩子报 `node: command not found`      | 助手运行环境的 `PATH` 中找不到 Node.js。             | 安装 Node.js（v18+）并确认启动 IDE/CLI 的 Shell 中可执行 `node --version`。                                                                 |
| Codex CLI 忽略 `.codex/hooks.json`    | 尚未在 Codex 中批准钩子哈希。                        | 信任仓库并在 Codex CLI 中运行 `/hooks` 批准 `.codex/hooks.json`。                                                                           |
| Markdown 读取守卫未返回大纲           | `rem-graph` 不在 `PATH` 中，或该文件不包含任何标题。 | 确认 `rem-graph --version` 可用；无标题 Markdown 文件仅在预算范围内（`<= 250` 行且 `<= 25,000` 字符）免大纲放行，超限时仍需按有限切片读取。 |

## 延伸阅读

- [接入编码助手](agents.md)
- [CLI 参考：`rem-graph install` / `uninstall`（English）](../../cli.md#rem-graph-install--uninstall--wire-up-ai-agents)
- [MCP 参考（English）](../../mcp.md)
