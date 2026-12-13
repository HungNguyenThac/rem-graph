# 业务流程（Business Flows）

一次声明构成某项真实业务行为的全部符号、事件、异步任务、UI 页面、配置与测试——让 `explore`、`node`、`impact` 与 `semantic` 的每次回答自动呈现完整流程上下文。

<FlowDiagram kind="business-flows" locale="zh" aria-label="RemGraph 如何将已声明的业务流程 JSON 文件关联到索引符号，并在 CI 中持续校验流程步骤。" caption="已声明的业务流程将入口、事件、UI 与测试锚定到真实符号，并由 rem-graph flows check 自动校验漂移。" />

## 业务流程（Business Flow）与项目术语（Project Term）的区别

静态调用图只能沿直接导入与函数调用追踪，但真实功能往往跨越静态图看不见的边界：消息总线、后台队列、依赖注入接口、UI 视图、配置文件以及端到端测试。**业务流程（Business Flow）** 一次性记录这些关键节点，让下一位开发者或编码助手沿着既有流程扩展，而不是另起炉灶重复实现。

- **业务流程**回答*“同一项业务行为还包含哪些部分？”*，服务于已经定位到代码或使用了流程短语的读者。
- **项目术语**回答*“这些业务词指代哪个代码符号？”*，会直接改变 `explore` 与 `semantic` 的检索内容。

流程中的 `phrases` **不会**改变检索内容。凡是代码标识符里没有出现的业务短语，都应配合一条指向流程 `entry` 符号的[项目术语](terms.md)。

## 前置条件

- **已建立索引的项目**：先运行 `rem-graph init .`（参见[快速上手](quick-start.md)）。
- **清晰的业务边界**：聚焦于人们会要求修改的单一具体行为（例如 `"student-enrollment"`），而不是整个架构层（`"services"`）或整个模块。
- **内置 Agent 指南** _（可选）_：运行 `rem-graph flows guide` 可打印供编码助手在起草或导入流程前阅读的精简规范。

## 核心步骤

### 步骤 1：从入口符号生成流程草稿

对业务入口符号执行 `flows draft`，工具会沿已解析的静态调用链（默认 `--depth 3`，最多 20 步）按调用顺序生成草稿，并根据路径和命名推测角色（`role`）。`draft` 仅向标准输出打印 JSON，不会写入文件。

```bash
rem-graph flows draft EnrollmentController.create -p . --depth 3
```

若存在同名符号，可加 `--file <path>` 消除歧义。务必人工审阅草稿：删去无关的通用工具函数，并补上静态调用图无法连线的环节（事件、队列、定时任务、UI、配置与测试）。

### 步骤 2：完善 `<id>.json` 声明文件

每个流程对应一个独立的 JSON 文件 `<id>.json`，默认存放在 `.rem-graph/flows/` 目录（或 `config.toml` 中 `[flows] dir` 指定的目录）。

```json
{
  "id": "student-enrollment",
  "title": "Student enrollment",
  "description": "A student picks a course; the seat is checked, saved, announced.",
  "phrases": ["enroll a student", "sign up"],
  "related": ["group-enrollment"],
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

**格式与约束：**

- **必填顶层键**：`id`（必须与文件名一致，仅允许字母、数字、`-`、`_`、`.`，且不能以 `.` 开头）、`title`、`description`、`steps`。可选：`phrases`、`related`。存在未知键时该流程会被拒绝跳过，不影响其余流程加载。
- **步骤字段**：必填 `role`，以及 `symbol`、`file` 或两者同时提供。可选：`kind`（`method`、`class`、`component` 等）、`via`（说明跨越非静态边界的方式）与 `note`（简短提示扩展时容易踩坑的位置）。
- **标准角色**：`entry`、`guard`、`logic`、`storage`、`event`、`job`、`ui`、`config`、`test`。其他角色会被接受但产生警告。
- **排除共享工具**：不要把通用日志器、基础仓储或配置加载器写入步骤——否则每个包含该工具的回答都会关联到你的流程，而单次回答最多展示 3 条流程。
- **仅含 `file` 的步骤**：会标记该文件内的所有符号，仅适合测试文件、配置文件与模板，不建议用于大型源码文件。

### 步骤 3：导入流程并按需纳入 Git 版本管理

使用 `flows import` 校验并将声明保存到流程目录（传入 `-` 可从标准输入读取；覆盖已有流程需加 `--force`）：

```bash
rem-graph flows import student-enrollment.json -p .
```

若希望在 PR 中随代码一起评审流程文件，可将其存入仓库目录（例如 `docs/flows`），并在 `.rem-graph/config.toml` 中配置 `[flows]`：

```toml
[app]
name = "my-project"

[flows]
# 相对于项目根目录的路径。拒绝绝对路径、`..` 与符号链接。
dir = "docs/flows"
```

流程查看、校验与导入子命令（`list`、`show`、`touched`、`check`、`import`）均支持 `--dir <path>`，便于在 CI 中覆盖 `[flows] dir`（`flows guide` 不接受任何选项；`flows draft` 仅向标准输出打印 JSON，不读写流程目录）。流程文件在每次查询时实时读取，修改后无需运行 `rem-graph sync`。

### 步骤 4：校验符号解析并查看渲染骨架

导入或修改流程后，按以下四步进行验证：

```bash
# 1. 同步索引并校验所有流程的每个步骤
rem-graph sync . && rem-graph flows check -p .

# 2. 查看解析后的流程骨架（完整版与紧凑大纲 outline）
rem-graph flows show student-enrollment -p .
rem-graph flows show student-enrollment --outline -p .

# 3. 确认入口符号已关联到该流程
rem-graph node EnrollmentController.create -p .

# 4. 确认多词短语会在 explore 回答开头展示流程步骤
rem-graph explore "enroll a student" -p .
```

每个步骤会解析为以下四种状态之一：

- `ok`：唯一匹配到一个定义（同一文件中的重载计作一次），或仅含 `file` 的步骤文件存在。
- `moved`：不再位于声明的 `file` 中，但在另一处有唯一定义（`flows check` 仅报告，不会导致退出码非零）。
- `ambiguous`：匹配到多个定义（`flows check` 以非零状态码退出，且该步骤不会打标签）。
- `missing`：未找到任何定义或文件（`flows check` 以非零状态码退出，且该步骤不会打标签）。

`ok` 仅代表匹配唯一，不代表指向了你预期的定义——务必阅读 `flows show <id>` 确认每一步位置与执行顺序无误。

### 步骤 5：在 Git 与 CI 中追踪变更与漂移

RemGraph 绝不会自动改写你的流程声明。重构代码后，可检查本次 diff 触及了哪些流程，并在 CI 中拦截损坏的步骤：

```bash
# 列出自 origin/main 以来涉及变更文件的流程与步骤
rem-graph sync . && rem-graph flows touched -p . --base origin/main

# 在 CI 中拦截 missing、ambiguous 或无法解析的声明
rem-graph sync . && rem-graph flows check -p . --dir docs/flows
```

`flows touched` 默认对比 `HEAD`（或 `--base <ref>` 的合并基点），包含未提交与未跟踪文件，且始终以 `0` 退出作为评审提示。如需查看已声明步骤之外的完整静态调用方与依赖方，请使用 `rem-graph impact`。

## 业务流程在 CLI 与 MCP 回答中的呈现方式

声明完成后，编码助手在调用既有工具时会自动看到流程信息：

| 工具 / 命令                       | 呈现方式                                                                                                                                                                                                                                                                                               |
| --------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `rem_graph_explore` / `explore`   | 当查询包含**两个及以上词**的流程短语时，回答会在任何源码之前**置顶** `### Flows this question names` 区块（最多 2 条流程，长短语优先，占用不超过约 1/5 篇幅预算），按执行顺序列出角色、符号、`path:line`、`via` 与 `note`。单词短语或命中的步骤符号则在文末 `### Business flows` 中列出（最多 3 条）。 |
| `rem_graph_flow`                  | 直接读取流程：不传 `id` 返回所有流程列表及步骤状态；传入 `id` 返回完整骨架（`detail: "full"`，默认）或精简结构（`detail: "outline"`，省略 `note` 与函数签名）。                                                                                                                                        |
| `rem_graph_node` / `node`         | 当查看的符号属于某条有效流程步骤时，在文末附加 `### Business flows`。                                                                                                                                                                                                                                  |
| `rem_graph_impact` / `impact`     | 文末附加 `### Business flows`（`impact --json` 中新增 `flows` 字段）。                                                                                                                                                                                                                                 |
| `rem_graph_semantic` / `semantic` | 返回新增的 `flows` 数组（`[{"id", "title", "steps", "phrase"}]`），截断时附带 `moreFlows`。                                                                                                                                                                                                            |
| `rem_graph_status` / `status`     | 输出汇总行（例如 `Flows: 55, 1 step missing`）。                                                                                                                                                                                                                                                       |

## 故障排查

| 现象                                               | 可能原因                                                           | 解决方法                                                                                                             |
| -------------------------------------------------- | ------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------- |
| `flows check` 对某步骤报 `ambiguous`               | 裸符号名（如 `create`）在索引中命中多个定义。                      | 写全为 `Class.method`（或 `Module::fn`），或为该步骤补充 `"file": "path/to/file"`。                                  |
| `flows check` 报 `moved`                           | 符号已迁移至其他文件，但步骤中仍保留旧的 `"file"` 路径。           | 将 `"file"` 更新为新路径后重新运行 `rem-graph flows check -p .`。                                                    |
| 某个流程 JSON 被跳过但查询未报错                   | JSON 语法有误、存在未知键，或 `id` 与文件名 `<id>.json` 不一致。   | 运行 `rem-graph flows check -p .` 查看具体校验错误并修正。                                                           |
| 在 `explore` 中用流程的 `phrases` 提问却找不到代码 | 流程的 `phrases` 不会修改搜索词，只负责在回答中附带流程区块。      | 为该短语添加一条指向流程 `entry` 符号的[项目术语](terms.md)。                                                        |
| `flows show <id> --outline --json` 执行报错        | `--outline` 是面向人类阅读的精简视图，不能与 `--json` 同时使用。   | 需要结构化输出请用 `rem-graph flows show <id> --json`（或在 MCP 中调用 `rem_graph_flow` 并传 `detail: "outline"`）。 |
| `flows touched` 将步骤列在 `unresolvedSteps` 中    | 该步骤符号处于 `missing` 状态且未声明 `file`，无法判断 diff 影响。 | 先用 `rem-graph flows check -p .` 修复缺失符号，再重新运行 `flows touched`。                                         |

## 最佳实践

- **聚焦关键里程碑**：按执行顺序记录关键交接点（尤其是事件、队列、异步任务、UI、配置与测试），不必穷举所有内部工具函数。若流程过长难以评审，可将变体拆分为独立流程并通过 `related` 互链。
- **保持 `note` 精炼**：当 `explore` 置顶区块触及约 1/5 预算上限时，过长的流程会先裁剪 `via` 与 `note`，再截断末尾步骤。
- **非代码短语必配术语**：只要 `phrases` 中出现代码里没有的业务用语，就在 `terms.json` 中补一条指向 `entry` 符号的映射。

## 速查表

| 操作                     | 命令 / 路径                                                           |
| ------------------------ | --------------------------------------------------------------------- |
| 默认流程目录             | `.rem-graph/flows/<id>.json`                                          |
| 打印 Agent 编写规范      | `rem-graph flows guide`                                               |
| 从入口符号生成流程草稿   | `rem-graph flows draft Class.method -p . --depth 3`                   |
| 导入 / 覆盖流程 JSON     | `rem-graph flows import flow.json -p . [--force]`                     |
| 列出所有流程与步骤状态   | `rem-graph flows list -p .`                                           |
| 查看完整骨架 / 精简大纲  | `rem-graph flows show <id> -p . [--outline]`                          |
| 校验全部流程（CI 门禁）  | `rem-graph sync . && rem-graph flows check -p . --dir docs/flows`     |
| 检查 git diff 触及的流程 | `rem-graph sync . && rem-graph flows touched -p . --base origin/main` |

## 延伸阅读

- [CLI 参考：`rem-graph flows`（English）](../../cli.md#rem-graph-flows--declared-business-flows)
- [MCP 参考：Business flows in answers（English）](../../mcp.md#business-flows-in-answers)
- [项目术语表（Terms Gate）](terms.md)
- [配置](configuration.md)
