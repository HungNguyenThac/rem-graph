# Layer-Lens（多分支工作树隔离）

在几秒内为每个 Git worktree 与并行编码助手提供分支隔离的代码图谱视图——无需复制数 GB 的完整索引。

<FlowDiagram kind="layer-lens-overview" locale="zh" aria-label="RemGraph 的 Layer-Lens 如何共享位于 main 分支的根索引，同时让每个特性或工单 worktree 仅保存自身分支的增量变更。" caption="主分支上的一份共享 SQLite/FTS5 根索引同时服务多个分支隔离的子工作树层（8.1 s · 3.0 MiB 增量）。" />

## 为什么需要 Layer-Lens？

当多位工程师或 AI 编码助手在同一大型单体仓库的多个 `git worktree` 中并行开发时，为每个工作树单独构建完整索引会消耗数分钟 CPU 与数 GB 磁盘和内存。

**Layer-Lens** 将每个 Git 分支视作叠加在根工作树（`main` 或 `master`）共享索引之上的**子层（child layer）**：

- **新建分支无需全量重建**：子层直接继承父层可见的全部内容，仅存储本工作树自身的增量变更。
- **严格的分支隔离**：在工单 worktree 中新增或修改的符号仅对该 worktree 的查询可见，不会污染根层或兄弟分支。
- **支持多层嵌套链路**：原生支持 `main` → `buffer/<feature>` → `ticket/<feature>/<id>` 等多级分层。
- **共享语义向量段**：服务子工作树的后台进程直接读取根层共享的语义向量段（`vectorSource: "segment"`），避免在堆内存中重复加载向量。

### 单体仓库实测开销

数据来自[基准对比](../../benchmark-comparison.md#layers)（单个改动 20 个文件的工单工作树 `ticket/feat/1`）：

| 指标                      | 根层 `init`（全量索引） | 子层 `init --parent` |
| ------------------------- | ----------------------- | -------------------- |
| 构建耗时                  | 261 s                   | **8.1 s**            |
| 峰值内存（Peak RSS）      | 1.4 GiB                 | **391 MiB**          |
| 共享存储新增磁盘占用      | 2,949 MiB               | **3.0 MiB**          |
| `callers` 中位延迟（p50） | 10 ms                   | **10 ms**            |
| 无变更 `sync`（子层）     | —                       | **1.5 s**            |

## 前置条件

- **处于具名分支的 Git worktree**：拒绝游离 `HEAD`（detached HEAD），请先用 `git switch -c <branch>` 创建分支。
- **干净的根工作树**：位于 `main`（或 `master`）的根工作树必须已执行 `rem-graph init`，且在创建子层或在存在子层时同步根层期间保持 `git status` 干净（无未提交或未跟踪文件）。

## 核心步骤

### 步骤 1：在 `main` 根工作树建立共享索引

在检出 `main`（或 `master`）的工作树中建立一次根索引：

```bash
rem-graph init ~/src/app
```

**验证：** 确认 `git -C ~/src/app status --short` 输出为空，且 `rem-graph status ~/src/app` 输出 `OK (details: status -v | commands: --help)`（`status -v` 显示 `Index is up to date`，`--json` 返回 `"extractionStatus": "current"`）。

### 步骤 2：创建 Git worktree 并挂载子层

新建特性或工单工作树，再通过 `init --parent` 将该分支挂载为父层的子层：

```bash
# 1. 在新分支上创建工作树
git -C ~/src/app worktree add ~/src/app-ticket-1 -b ticket/feat/1

# 2. 挂载为根索引的子层
rem-graph init ~/src/app-ticket-1 --parent ~/src/app
```

`<parent>` 既可传工作树路径，也可传分支名。若省略 `<parent>`（`rem-graph init ~/src/app-t2 --parent`），`ticket/<feature>/<id>` 分支会自动挂载到已存在且位于其 Git 历史中的 `buffer/<feature>` 层，其他分支则自动挂载到 `main`（或 `master`）。

子层的首次同步会立即执行。此后，在 `~/src/app-ticket-1` 中运行的 `rem-graph sync`、`explore`、`callers`、后台守护进程及 MCP 工具都会自动读写该分支的隔离层。

### 步骤 3：查看分层状态与后台进程信息

使用 `rem-graph layers` 查看仓库级分层概览，使用 `rem-graph status --json`（或用 `-v` 查看精简摘要）查看单个工作树详情：

```bash
# 列出所有层、父层、工作树状态、各自持有的文件数、锚定 pin 与 reanchorDue
rem-graph layers ~/src/app

# 查看子工作树分层元数据详情（含 layerEpoch、pins、reanchorDue、vectorSource）
rem-graph status --json ~/src/app-ticket-1
```

在分层索引的 `status --json` 输出中：

- `layerEpoch` 表示当前层纪元；`pins` 列出每个祖先层的 `{branch, pin, epoch}`（`epoch - pin` 表示祖先层此后推进了多少步）。
- `reanchorDue` 表示子分支已包含父层最近一次干净同步的提交，可以进行重锚定（re-anchor）。
- `vectorSource` 显示 `segment`（共享根向量段）、`heap` 或 `none`。
- `daemonRegion` 标识所属区域守护进程（`root` 或 `buffer/<f>`），并附带 `daemonLayers` 与 `syncQueue`。

### 步骤 4：在变基或合并父分支后重锚定（Re-anchor）

子层会持续按创建时锁定的父层快照读取祖先数据。当你将分支变基（rebase）到 `main` 或合并 `main` 后，父分支的新改动在子层中仍会被视作子层增量，直到执行**重锚定**：

```bash
rem-graph sync --reanchor ~/src/app-ticket-1
```

`sync --reanchor` 会以原子方式将子层锚点更新到父层当前状态，完整同步一次工作树使子层只保留自身差异，并回收不再被任何层引用的父层旧记录。并发查询只会看到重锚定前或后的完整视图，绝不会读到中间态。

如果希望在 `reanchorDue` 触发时自动重锚定（包括后台文件监听触发的同步），可在共享索引的 `.rem-graph/config.toml` 中配置 `[layers]`：

```toml
[app]
name = "my-project"

[layers]
# "manual"（默认）：仅在手动执行 `rem-graph sync --reanchor` 时重锚定
# "auto"：当父层推进到子分支已包含的提交时，同步自动执行重锚定
reanchor = "auto"
```

### 步骤 5：移除或清理已结束的分层

当工单完成或工作树删除后，可安全移除该子层而不影响其他分支：

```bash
# 在仍存在的子工作树中移除该层
rem-graph uninit --force ~/src/app-ticket-1

# 移除工作树已删除的分支层
rem-graph layers rm ticket/feat/1 -p ~/src/app

# 预览并清理已删除分支与已合并进父分支的叶层
rem-graph layers prune --merged --dry-run -p ~/src/app
rem-graph layers prune --merged -p ~/src/app
```

将子层切换到另一个父层只需先执行 `rem-graph uninit --force <worktree>`，再执行 `rem-graph init <worktree> --parent <new-parent>`。

## 运行规则与共享守护进程说明

- **根工作树洁净约束**：存在子层时，根工作树仅在位于 `main`/`master` 且 `git status` 完全干净（含未跟踪文件）时才会同步。若根工作树有改动，`rem-graph sync` 以非零码退出并列出最多 10 个未提交路径；此时读查询仍可正常使用上一次干净同步的快照，后台监听器每 30 秒自动重试一次。
- **在子工作树中切换分支**：`git switch` 会切换读取的分层；若目标分支尚无分层，命令会提示运行 `rem-graph init --parent`。
- **合并 / 变基进行中**：Git 处于 merge 或 rebase 中间状态时同步会自动暂停不写入，监听器每 30 秒重试直至 Git 操作完成。
- **重建根索引**：存在子层时，在根工作树执行 `index`、重建 `init` 或 `uninit` 会被拒绝。若确需重建根层，可运行 `rem-graph init --drop-layers ~/src/app`，随后在各子工作树重新执行 `init --parent`。

## 故障排查

| 现象                                         | 可能原因                                                         | 解决方法                                                                                                                 |
| -------------------------------------------- | ---------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| `init --parent` 因游离 HEAD 拒绝执行         | 目标工作树当前不在具名分支上。                                   | 在工作树中运行 `git switch -c <branch>` 后再执行 `rem-graph init <worktree> --parent <root>`。                           |
| `init --parent` 提示工作树已有独立索引       | 子工作树内已存在独立的 `.rem-graph/` 索引目录。                  | 先执行 `rem-graph uninit --force <worktree>`，再用 `init --parent` 挂载。                                                |
| 存在子层时根工作树 `rem-graph sync` 非零退出 | 根工作树存在未提交/未跟踪文件，或未停留在 `main`/`master`。      | 提交、暂存或清理提示的路径（并切回 `main`/`master`），再运行 `rem-graph sync <root>`。                                   |
| `layers rm` 拒绝移除某层                     | 有其他子层依赖该层，或某个区域守护进程会话正在使用该分支。       | 先移除依赖它的下级子层或关闭占用会话；若此前移除中断导致状态停留在 `removing`，执行 `rem-graph layers prune -p <root>`。 |
| 变基后查询结果末尾持续提示执行 re-anchor     | `reanchorDue` 为真且 `[layers] reanchor` 仍为默认的 `"manual"`。 | 运行 `rem-graph sync --reanchor <worktree>`，或在 `config.toml` 的 `[layers]` 中设置 `reanchor = "auto"`。               |

## 速查表

| 操作                                                    | 命令                                                   |
| ------------------------------------------------------- | ------------------------------------------------------ |
| 初始化共享根索引                                        | `rem-graph init ~/src/app`                             |
| 将子工作树挂载到父层                                    | `rem-graph init ~/src/app-ticket-1 --parent ~/src/app` |
| 自动挂载 `ticket/<f>/<id>` 到 `buffer/<f>`（或 `main`） | `rem-graph init ~/src/app-t2 --parent`                 |
| 查看全部层、锚点与保留的旧记录                          | `rem-graph layers ~/src/app`                           |
| 查看单个子工作树详细层状态                              | `rem-graph status --json ~/src/app-ticket-1`           |
| 变基 / 合并后重锚定子层                                 | `rem-graph sync --reanchor ~/src/app-ticket-1`         |
| 移除单个子工作树分层                                    | `rem-graph uninit --force ~/src/app-ticket-1`          |
| 移除已删除工作树的分支层                                | `rem-graph layers rm <branch> -p ~/src/app`            |
| 清理已删除与已合并的叶层                                | `rem-graph layers prune --merged -p ~/src/app`         |
| 重建根索引并丢弃所有子层                                | `rem-graph init --drop-layers ~/src/app`               |

## 延伸阅读

- [CLI 参考：`rem-graph init --parent`（English）](../../cli.md#rem-graph-init---parent--child-layers-of-one-index)
- [CLI 参考：`rem-graph status` — layers（English）](../../cli.md#rem-graph-status--layers)
- [数据模型：Layered storage（English）](../../data-model.md#layered-storage)
- [基准对比：Layers（English）](../../benchmark-comparison.md#layers)
