# Agent 守护钩子（Hooks）

让编码助手始终基于确定性代码图谱工作——将高噪声的结构化 `grep`/`rg` 扫描引导到图谱、限制大文件整读并自动附带 Markdown 大纲，同时在每次会话中执行最小改动编码纪律。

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

该守卫执行 MCP 服务器 `initialize` 指令中的同一策略：查找与追踪已索引代码时先用 RemGraph，再用 Shell。提示只给出**一个**应执行的调用，参数取自该命令：

| 命令想找的内容                 | 建议的调用                                                                                                      |
| ------------------------------ | --------------------------------------------------------------------------------------------------------------- |
| 多个普通词（业务流程或行为）   | 项目声明了 flow 时用 `rem_graph_flow`（`detail: "outline"`）；无明确匹配或未声明 flow 时用 `rem_graph_semantic` |
| 单个符号（可带其他词）         | `rem_graph_callers`，或用 `rem_graph_search` 定位                                                               |
| 声明、单词或文件名             | `rem_graph_search`                                                                                              |
| 2–4 个名称或备选项，或一个目录 | `rem_graph_explore`                                                                                             |
| 源码文件或行区间               | 对同一文件与行区间使用 `rem_graph_node`；多个文件时用一次 `symbols` 批量调用                                    |

- **在已索引代码上标记**：针对目录或 glob 的 `rg`、递归 `grep`、`git grep` 与 `Grep` 工具；`find`、`rg --files`、`git ls-files` 以及目录上的 `ls`；`cat`、`head`、`tail`、`less`、`more`、`nl`、`bat`、`sed`、`awk` 输出源码文件或匹配源码的 glob（**无论大小**）。全仓库 `git diff` 与大于 5 的 `git diff -U` 同样标记。
- **留给 Shell**：字面文本（`rg -F` 搜索短语或大写编码，或仅输出文件名/计数、或经 `head`/`tail` 限制在 80 行以内的任意 `rg -F`），这也是 RemGraph 未命中时的后备方式；在已定位文件内搜索；RemGraph 不索引的扩展名、不含源码的目录，以及用 `find` 查找点文件或无扩展名的完整名称（`Makefile`）；对具体文件的 `ls`、`ls -d` 与项目根目录；经 `rg`/`grep`/`wc` 过滤的源码；以及同一命令中位于已索引源码修改之后的查询，因为此时索引已过期。判断目录是否含源码时最多读取 2,000 个条目，更大的目录树视为含源码。
- **组合命令**：在执行拒绝的客户端上，长命令中某个查询被标记时，提示会说明整条命令均未执行，便于重新发送其余部分。
- **`rem_graph_explore`**：单个名称转到 `rem_graph_node` 或 `rem_graph_callers`；超过四个名称转到一次 `rem_graph_node` 批量调用。任何语言的问句均放行。
- **`rem_graph_semantic`**：只返回位置，因此非零 `maxSnippetLines`（CLI：`--max-snippet-lines`）会被标记；用一次 `rem_graph_node` 批量调用读取其返回的名称。
- 通过 Shell 输出的 **Markdown** 遵循 `large-read-guard`。

#### 被标记的调用会怎样

- **Claude Code 与 Codex**：不拒绝任何调用。调用照常执行，提示随结果一起返回。只改写两种输入：整条命令为 `cat`、`less`、`more`、`nl` 或 `bat` 且输出一个超过 250 行的已索引文件时，改为执行 `rem-graph node <file> --symbols-only`（仅当 `rem-graph` 在 `PATH` 中）；`rem_graph_semantic` 的 `maxSnippetLines` 会被去掉。钩子不限制搜索输出的大小。
- **未加引号的 glob（仅 Claude Code）**：glob 匹配不到任何文件时 zsh 会中止整条命令，例如 `grep --include=*.ts`。钩子会给 `--flag=glob` 以及 `find -name`、`rg -g`、`grep --include` 后面的模式加引号，然后照常执行。钩子不给出权限决定，改后的命令按常规流程检查权限。
- **Cursor / Grok Build 与 Antigravity**：调用被拒绝并附同样的提示，因为其钩子协议没有记载可在放行调用时附带提示的方式。

### 2. `large-read-guard`

挂载于仓库内代码与 Markdown 文件的 `Read`（Antigravity 中为 `read_file` / `view_file`）`PreToolUse` 阶段：

| 常量                   | 默认值   | 说明                                           |
| ---------------------- | -------- | ---------------------------------------------- |
| `LARGE_READ_LINES`     | `250`    | 超过 250 行的文件必须按有限切片读取。          |
| `MAX_READ_SLICE_LINES` | `200`    | 大文件单次读取切片的最大行数。                 |
| `MAX_READ_CHARS`       | `25_000` | 字符数上限，防止超宽表格或压缩文件冲爆上下文。 |

在 Claude Code 与 Codex 上，被标记的 `Read` 照常执行，但切到两项上限以内（保留 `offset`），并附提示；本就在上限内的请求原样执行。在 Cursor 与 Antigravity 上则被拒绝。对代码文件，提示中已知符号指向一次 `rem_graph_node` 批量调用，否则指向该文件的符号地图（`symbolsOnly: true`），并给出 `Edit` 之前可用的有限 `Read`。

`AGENTS.md`、`CLAUDE.md` 与 `GEMINI.md` 属于必须预读的文件：可完整读取，上限为 `MAX_READ_CHARS`。

对于**其他任意**包含至少一个标题的非空 `.md`/`.mdx`/`.markdown` 文件，不带范围限制的 `Read` 无论行数多少都会被标记并附上 Markdown 大纲：`read.mjs` 会在 1.5 秒超时内自动执行

```bash
rem-graph node <relPath> --symbols-only --strict -p <root>
```

并将标题大纲、读取章节的 `rem_graph_node` 调用以及下一段安全可读的行区间附带在提示中，让助手能一步跳到目标章节。不含标题的 Markdown 文件仅在预算范围内（`<= 250` 行且 `<= 25,000` 字符）不被标记，超出预算时仍需按有限切片读取。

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
# 一步安装 MCP、钩子、精简根目录指令并建立索引
rem-graph install --target=auto --yes --init

# 显式指定目标客户端
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init

# 仅安装 MCP 与精简根目录指令，跳过钩子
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
