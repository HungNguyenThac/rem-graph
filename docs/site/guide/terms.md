# 项目术语表（Terms Gate）

将团队在工单、聊天和产品文档中使用的业务用语，直接映射到代码库中的准确符号名——无需改动一行应用代码。

<FlowDiagram kind="terms-hybrid" locale="zh" aria-label="RemGraph 的 Terms Gate 如何将查询中的业务短语映射到已声明的代码符号：为 explore 扩展检索，并为 semantic 保留最后一条结果展示映射定义。" caption="Terms Gate 确定性地将团队业务短语映射到准确符号（为 explore 扩展本地混合检索，并为 semantic 最后一位保留映射定义）——全程零 LLM 调用。" />

## 何时使用术语（Term）与业务流程（Business Flow）

**术语（Term）** 用于把提问者输入的短语映射到代码中并未直接出现的符号名：领域黑话、非英语表达或内部代称。当查询包含该短语时，`explore`（含 CLI 与 MCP）会自动追加对应的符号名，并像提问者直接写出了这些符号一样进行检索；`semantic` 则按原问题检索，并把最后一条结果留给所声明符号的定义。

- **使用术语**：当人们用代码中不存在的词提问时（_“这些词指代那段代码”_）。术语会改变 **`explore` 的检索内容**以及 **`semantic` 的最后一条结果**。
- **使用业务流程**：当读者已经找到代码，但需要了解同一业务行为涉及的全部关键节点时（_“这些部分共同构成一项业务行为”_）。流程中的 `phrases` 不会改变检索内容。

如果某项功能常以代码标识符中不存在的业务用语被提及，建议**两者同时声明**：术语负责定位入口符号，流程负责展示该行为的其余环节。

在包含 84 条已声明短语（168 次查询）的[基准对比](../../benchmark-comparison.md#terms)中，声明术语使 `explore` 命中率从 **0.173** 提升至 **0.964**；而未配置术语的保留流程短语则保持不变（**0.237**）。在后续测试中，`semantic` 前 5 条结果包含所声明定义的比例为 **0.851**，不使用术语时为 **0.012**。标准答案就是所声明的符号名，因此这些数字说明机制有效，不代表任意问题的准确率。图索引和英文向量模型都不会自动猜测团队私有词汇——只有显式声明的短语才会被桥接。

## 前置条件

- **已建立索引的项目**：先运行 `rem-graph init .`（参见[快速上手](quick-start.md)），以便在当前索引中校验符号名。
- **真实的业务短语**：直接从工单、PR、客服记录或产品文档中收集，不要凭空臆造同义词。
- **内置 Agent 指南** _（可选）_：随时运行 `rem-graph terms guide`，打印供编码助手在编辑术语表前阅读的精简规范。

## 核心步骤

### 步骤 1：创建 `.rem-graph/terms.json`

默认情况下，RemGraph 读取索引目录下的 `terms.json`（`.rem-graph/terms.json`）。`"terms"` 中的每个键是一条短语，值为单个符号名或符号名数组。

```json
{
  "terms": {
    "sign up": ["EnrollmentService.enroll"],
    "pupil": ["StudentService", "enrollStudent"],
    "payment slip": "ReceiptService"
  }
}
```

**选择符号名与短语的原则：**

- **优先填写 `Class.method` 入口点**：指向业务行为的起点（Controller 动作、命令处理器、定时任务）——通常也是对应业务流程的 `entry` 步骤。`explore` 会从此处自动追踪调用链。`semantic` 只展示仅有一处定义的名称，因此多个类共有的裸方法名不会被展示。
- **把最重要的名称放在最前**：`semantic` 只展示一个定义，即第一个符合条件且尚未出现在结果中的名称。
- **避免过于宽泛的符号名**：多个模块共用的裸名称（如 `create`、`save`、`handle`）会把无关代码拉入结果。
- **优先使用人们真正会说的两三个词**：短语越长，能匹配的问法越少；而常见单词（如 `data`、`list`）会误触发无关查询，既引入噪声又增加检索开销。短语中省略 `a`、`an`、`the`：提问里可自由出现这些冠词，但一旦写进声明就会变为必匹配项（例外：开启 `ignore_diacritics = true` 时不会跳过 `an`）。
- **不要为代码中已有的词建术语**：如果代码本身就叫 `ReceiptService`，则无需再为 `ReceiptService` 声明术语。

**验证：** 确认文件为合法 JSON 且体积不超过 1 MiB（超大文件或符号链接会被拒绝）。

### 步骤 2：通过 `config.toml` 纳入 Git 版本管理（可选）

若希望像代码一样评审和维护术语表，可将其移至仓库内（例如 `docs/rem-graph-terms.json`），并在 `.rem-graph/config.toml` 的 `[terms]` 段中指定路径。

```toml
[app]
name = "my-project"

[terms]
# 相对于项目根目录的路径。拒绝绝对路径、`..` 与符号链接。
file = "docs/rem-graph-terms.json"
# 忽略重音符号差异（例如用 "cafe" 匹配 "café" 或越南语变音符）。
ignore_diacritics = false
# 让 `explore` 输出本次查询命中了哪些术语。
explore_note = false
```

修改 `terms.json` 后会在下一次查询立即生效，无需重新运行 `rem-graph sync`。完整配置项见[配置](configuration.md)。

### 步骤 3：校验所有已声明符号是否存在

即使目标符号在索引中不存在，术语仍会被标记为已应用，因此务必分两步校验：

1. 在索引中直接检索每个符号，确认其指向预期的定义：

```bash
rem-graph search EnrollmentService.enroll -p .
```

2. 同步索引并一次性校验整张术语表：

```bash
rem-graph sync . && rem-graph terms check -p .
```

`terms check` 会为每个映射的符号输出一行状态：

- `ok`：唯一匹配到一个定义（仅在不存在生产代码定义时才计入测试文件定义）。
- `ambiguous`：匹配到多个定义并列出各自的 `file:line` 位置（仅存在歧义不会导致退出码非零）。
- `missing`：未找到任何定义；命令以非零状态码退出。

如果术语表无法读取、两条短语规范化后发生冲突，或尚未声明任何短语，命令同样会以非零状态码退出。

### 步骤 4：用真实业务问题验证术语

使用 `semantic` 或 `explore` 执行一条真实的业务提问，确认短语正确命中并返回预期代码：

```bash
rem-graph semantic "where is sign up handled" -p .
```

在 `semantic` 输出中：

- `terms` 字段列出 `[{"phrase", "names"}]`，展示应用了哪些术语（若目标符号缺失，会附带 `missing` 列表）。
- `score` 为 0 的结果是术语给出的定义，始终排在最后。
- 其余结果只来自问题本身，其 `matched` 字段说明文本或路径包含问题中的哪些词。

若未启用语义搜索，可在 `[terms]` 中设置 `explore_note = true` 并运行：

```bash
rem-graph explore "where is sign up handled" -p .
```

最后，尝试**去掉该术语**后再问同一个问题。如果正确代码本身已经排在首位，可以删掉这条术语以保持表精简。

## 短语匹配规则

了解匹配规则可以避免漏匹配与意外冲突：

| 规则                     | 行为说明                                                                                                                                                          | 示例                                                                    |
| ------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| 整词、保序、不区分大小写 | 词序必须一致；短语前后的其他词不影响匹配。                                                                                                                        | `"where is sign up handled"` 匹配 `"sign up"`。                         |
| 英语词形变化             | 多词短语兼容复数（`-s`、`-es`、`-ies`）及 `-ing`/`-ed`；单词短语仅兼容复数。                                                                                      | `"refund order"` 匹配 `"refunded orders"`。                             |
| 中间连接词               | 词与词之间最多允许插入 3 个冠词或 be 动词（`the`、`a`、`an`、`is`、`are`、`was`、`were`、`be`、`been`、`being`）。开启 `ignore_diacritics = true` 时不包含 `an`。 | `"refund order"` 匹配 `"refund the order"`。                            |
| 不规则变化与倒序         | 不规则词形或词序变化**不会**自动匹配，需按团队实际用法分别声明。                                                                                                  | `"enroll"` ≠ `"enrollment"`；`"order is refunded"` ≠ `"refund order"`。 |
| 代码标识符视作整体       | `load_user`、`UserService.save`、`Store::put` 等标识符算作单个词，短语不会匹配其内部片段。                                                                        | `"user"` 不会匹配 `load_user` 内部。                                    |
| 重叠优先级               | 词数更多的长短语优先；其次是拼写更接近者（原样 → 复数 → `-ing`/`-ed`）；再次是靠前出现者。                                                                        | `"cancel sign up"` 优先于 `"sign up"`。                                 |
| 忽略变音符               | 设置 `[terms] ignore_diacritics = true` 可折叠重音符号。                                                                                                          | `"cafe"` 匹配 `"café"`。                                                |
| 词边界                   | 按空白符与标点分词；不含空格的连续文本（如中文、日文、泰文）不会从长句内部切分匹配子短语。                                                                        | 建议使用带空格分隔的短语或英文/代码关键词。                             |

## 故障排查

| 现象                                                                            | 可能原因                                                                                                                                             | 解决方法                                                                                                  |
| ------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| 所有术语均未生效，但查询仍正常返回结果                                          | 只要存在一处错误（JSON 语法错误、非法顶层键、空短语，或符号名包含空格），查询路径会静默关闭整张表，仅向 `stderr` 或 `daemon.log` 输出警告。          | 运行 `rem-graph terms check -p .` 查看具体报错，修复 `terms.json` 后再次执行 `terms check`。              |
| `terms.json` 中两条短语均未生效                                                 | 两条短语经规范化后映射为同一词序列（例如 `"Sign-Up"` 与 `"sign up"`、开启 `ignore_diacritics = true` 时的 `"café"` 与 `"cafe"`，或重复的 JSON 键）。 | 删除重复项或区分短语写法，并用 `rem-graph terms check -p .` 验证。                                        |
| `explore` 提示 `Term "<phrase>" names <name>, which the index does not define.` | 映射的目标符号已重命名、删除或拼写错误。                                                                                                             | 用 `rem-graph search <new-name> -p .` 查找新名称，更新 `terms.json` 后运行 `rem-graph terms check -p .`。 |
| `[terms] file` 配置被忽略并报警告                                               | 路径为绝对路径、包含 `..`、是符号链接、非普通文件，或超过 1 MiB。                                                                                    | 改为项目内相对路径且体积小于 1 MiB 的普通文件（如 `file = "docs/rem-graph-terms.json"`）。                |
| `rem-graph node` 未在符号上展示已声明的术语标签                                 | 该短语映射的名称处于 `ambiguous` 状态（命中多个定义）。                                                                                              | 将名称细化为 `Class.method` 使其唯一解析；`explore` 仍会使用该名称，而 `semantic` 只展示唯一解析的定义。  |

## 最佳实践

- **纳入 Git 评审**：通过 `[terms] file = "docs/rem-graph-terms.json"` 将术语表放在仓库中，随代码重构同步评审。
- **在 CI 中防漂移**：在 CI 中执行 `rem-graph sync . && rem-graph terms check -p .`，一旦符号改名或删除即可快速报错。
- **结合 `rem-graph status` 巡检**：`rem-graph status` 与 `rem_graph_status` 会自动汇报术语状态（例如 `Terms: 82 phrases, 2 names missing`），`rem-graph sync` 也会在声明损坏时输出警告。

## 速查表

| 操作                   | 命令 / 路径                                      |
| ---------------------- | ------------------------------------------------ |
| 默认术语表路径         | `.rem-graph/terms.json`                          |
| 打印 Agent 编写规范    | `rem-graph terms guide`                          |
| 同步并校验全部术语     | `rem-graph sync . && rem-graph terms check -p .` |
| 校验单个符号名         | `rem-graph search Class.method -p .`             |
| 查看语义检索命中的术语 | `rem-graph semantic "YOUR_DOMAIN_QUESTION" -p .` |
| 查看项目术语健康度     | `rem-graph status -p .`                          |

## 延伸阅读

- [CLI 参考：`rem-graph terms`（English）](../../cli.md#rem-graph-terms--query-terms)
- [MCP 参考：Query terms（English）](../../mcp.md#query-terms)
- [配置](configuration.md)
- [基准对比：Terms（English）](../../benchmark-comparison.md#terms)
