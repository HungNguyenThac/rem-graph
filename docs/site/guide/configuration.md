# 配置

本页列出影响 RemGraph 索引范围和结果排序的设置。

RemGraph 不需要任何配置即可使用。设置保存在项目 `.rem-graph/` 目录下的两个可选文件中，另有几个环境变量用于调整后台进程。

## `.rem-graph/config.toml`

```toml
[app]
name = "my-project"

[indexing]
exclude = ["static/", "docs/generated/"]
deprioritize = ["vendor/**"]
```

所有表和配置项都是可选的——省略 `[app]` 或任意字段时都会自动采用默认值：

| 设置                        | 默认值                                                           | 作用                                                                                                                                                                                    |
| --------------------------- | ---------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `app.name`                  | `"rem-graph"`                                                    | 项目名称。                                                                                                                                                                              |
| `app.log_level`             | `"info"`                                                         | 日志详细程度，仅在进程启动时从 `APP_CONFIG` 读取一次（默认 `"info"`）。在项目 `.rem-graph/config.toml` 中设置 `app.log_level` 在运行时不会生效。                                        |
| `indexing.exclude`          | 无                                                               | 不纳入索引的路径，写法与 `.gitignore` 规则相同（`static/`、`gen*`）。                                                                                                                   |
| `indexing.include`          | 无                                                               | 即使被 `.gitignore` 排除也要索引的路径，适用于由另一套版本控制系统管理、未纳入 Git 的源码。`exclude` 的优先级更高，`node_modules` 等依赖目录始终不会被重新纳入。                        |
| `indexing.ignore_dirs`      | `node_modules`、`target`、`dist`、`.venv` 等依赖、构建和缓存目录 | 在任意层级跳过的目录名。在这里写入的列表会**替换**默认列表，需要保留的默认目录请一并写上。                                                                                              |
| `indexing.ignore_paths`     | Android 的 `res/` 资源目录                                       | 默认跳过的路径规则，写法与 `.gitignore` 相同。                                                                                                                                          |
| `indexing.max_file_size`    | `1048576`（1 MiB）                                               | 超过此大小的文件只记录，不解析。                                                                                                                                                        |
| `indexing.deprioritize`     | 无                                                               | 仍然索引，但在 `search` 和 `explore` 中排在你自己的代码之后的路径。                                                                                                                     |
| `watch.enabled`             | `true`                                                           | 后台进程是否监听文件。                                                                                                                                                                  |
| `watch.debounce_ms`         | `2000`                                                           | 监听等待一连串变化平息的时间。                                                                                                                                                          |
| `explore.default_mode`      | `"skeleton"`                                                     | 未显式传入 `mode` 时 `explore` 的默认输出模式：`"skeleton"`（结构、签名、行号范围与批量读取提示）或 `"full"`（含完整源码块）。                                                          |
| `explore.max_chars`         | `6000`（skeleton 模式）                                          | 未显式传入 `maxChars` 时 `explore` 在 `"skeleton"` 模式下的默认字符上限（限制在 `2000`..项目 full 模式预算之间，不会限制显式 `"full"` 模式）。                                          |
| `node.large_file_lines`     | `200`                                                            | 文件行数超过该阈值且未传 `offset`/`limit` 时，`node` 先返回符号地图而非整文件源码。设为 `0` 关闭（仍受 2000 行上限约束）。                                                              |
| `node.max_slice_lines`      | `200`                                                            | `node` 显式文件切片（`limit` 或行号范围）单次返回的最大行数。设为 `0` 关闭。                                                                                                            |
| `node.max_output_chars`     | `9600`                                                           | `node` 内联输出字节上限（`2000`–`50000`；未设置时，2 个以上符号的批量读取上限为 `24000`；3 个以上符号仅在放不下时折叠超 120 行的函数体）。设为 `0` 恢复 50,000 字节上限并关闭自动折叠。 |
| `terms.file`                | `.rem-graph/terms.json`                                          | 相对项目根目录的术语表路径，供 `search`、`explore` 与 `semantic` 使用。                                                                                                                 |
| `terms.ignore_diacritics`   | `false`                                                          | 匹配术语短语时忽略变音符号。                                                                                                                                                            |
| `terms.explore_note`        | `false`                                                          | 在 `explore` 输出中注明本次查询命中的术语。                                                                                                                                             |
| `flows.dir`                 | `.rem-graph/flows`                                               | 相对项目根目录的业务流程 JSON 声明目录（`<id>.json` 文件）。                                                                                                                            |
| `daemon.share_queries`      | `true`                                                           | 将 MCP 工具调用转发至项目共享 daemon，使单进程在内存中复用索引。                                                                                                                        |
| `daemon.memory_limit_mb`    | `1536`                                                           | daemon 常驻内存持续超过该 MiB 上限时自动重启以释放内存（`0` 表示不限制）。                                                                                                              |
| `daemon.log_retention_days` | `7`                                                              | 清理早于该天数的 `daemon.log` 记录（`0` 表示全部保留）。                                                                                                                                |
| `layers.reanchor`           | `"manual"`                                                       | 子 worktree 层重新锚定到父索引的时机：`"manual"`（仅通过 `rem-graph sync --reanchor`）或 `"auto"`（父索引前进到当前分支已包含的提交时自动重锚）。                                       |

`[terms]`、`[flows]`、`[daemon]`、`[layers]`、`[node]` 或 `[explore]` 中出现无效配置项时，仅记录警告并回退该节默认值，不会导致整个配置文件失败。

项目的 `.gitignore` 同样生效，包括根目录和各子目录自己的 `.gitignore`：它们忽略的文件，RemGraph 不会索引。修改 `.rem-graph/config.toml`（`app.log_level` 除外）或任一 `.gitignore` 后，会在下一次 CLI/MCP 调用时生效，无需重启；如果没有后台进程在运行，请执行 `rem-graph sync`。

## `.rem-graph/rem-graph.json`

把 RemGraph 不认识的文件扩展名映射到它能解析的语言：

```json
{
  "extensions": {
    ".blade": "php",
    ".x": "lua"
  }
}
```

扩展名匹配时不区分大小写，开头的点可有可无。RemGraph 不认识的语言名称会被跳过；文件格式错误时会被忽略，并在日志中记录错误，不会中断索引。

除 `extensions` 外，`.rem-graph/rem-graph.json` 还支持可选字段 `deprioritize`（`.gitignore` 风格的模式数组；`config.toml` 中的 `[indexing] deprioritize` 在其后加载并覆盖）以及 `godot.dsl`（`resourceFields`、`idFields`）。[CLI 参考](../../cli.md#custom-extension-mapping-rem-graphrem-graphjson)

## 环境变量

| 变量                               | 用途                                                           |
| ---------------------------------- | -------------------------------------------------------------- |
| `REM_GRAPH_NO_DAEMON=1`            | 在前台运行，不启动后台进程，适用于 CI 和脚本。                 |
| `REM_GRAPH_NO_WATCH=1`             | 保留后台进程，但不再监听文件。                                 |
| `REM_GRAPH_WATCH_DEBOUNCE_MS`      | 监听的等待时间，单位为毫秒。                                   |
| `REM_GRAPH_DAEMON_IDLE_TIMEOUT_MS` | 最后一个使用者离开后，后台进程继续保留的时间。                 |
| `REM_GRAPH_MCP_TOOLS`              | Agent 工具列表中显示哪些 MCP 工具。                            |
| `REM_GRAPH_EXPLORE_MODE`           | 覆盖 `explore` 默认模式（`skeleton` 或 `full`）。              |
| `REM_GRAPH_NODE_MAX_CHARS`         | 覆盖 `node` 内联字节上限（`0` 为 50,000，或 `2000`–`50000`）。 |
| `REM_GRAPH_DIR`                    | 在项目中改用其他目录名代替 `.rem-graph`。                      |
| `REM_GRAPH_UI=1`                   | 开启浏览器查看器（预览）。                                     |

完整列表、取值范围和默认值见 [CLI 参考](../../cli.md#environment-variable-reference)。
