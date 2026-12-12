# 参与开发

本页面向希望从源码构建、修改 RemGraph 或改进本站点的开发者。

RemGraph 以 MIT 许可开源，代码、问题和拉取请求都在 [GitHub](https://github.com/HungNguyenThac/rem-graph) 上。它是 TypeScript 项目 [colbymchenry/codegraph](https://github.com/colbymchenry/codegraph) 的 Rust 移植版本，独立开发并持续跟进上游；[上游同步记录](https://github.com/HungNguyenThac/rem-graph/blob/main/docs/upstream-sync/UPSTREAM.md)列出了已移植的内容。

## 构建与测试

```sh
git clone https://github.com/HungNguyenThac/rem-graph
cd rem-graph
cargo build --release      # target/release/rem-graph
make check                 # 格式、lint、测试和防护检查：与 CI 相同的门禁
make pre-ci                # make check，外加查看器前端检查和发布包冒烟测试
```

Rust 版本固定在 `rust-toolchain.toml` 中；编译 SQLite 和各语言的语法需要 C 编译器。`ui/` 中的查看器前端只有在重新构建时才需要 Node 和 npm；构建产物已提交到仓库，因此 `cargo build` 从不运行 Node。

## 代码组织

工作区由一组 crate 组成，依赖方向只有一个：从共享类型一直到命令行。

| Crate               | 负责                                  |
| ------------------- | ------------------------------------- |
| `rem-graph-core`    | 共享类型、配置、节点 ID、日志         |
| `rem-graph-extract` | 语言识别，以及基于 tree-sitter 的提取 |
| `rem-graph-store`   | SQLite 表结构、迁移、全文检索和查询   |
| `rem-graph-resolve` | 导入和名称匹配，以及框架解析器        |
| `rem-graph-graph`   | 图遍历、影响范围、搜索排序            |
| `rem-graph-embed`   | 静态 embedding 加载与混合语义排序     |
| `rem-graph-mcp`     | MCP 服务及其工具                      |
| `rem-graph-watch`   | 增量同步和文件监听                    |
| `rem-graph-daemon`  | 后台进程及其锁和登记                  |
| `rem-graph-ui`      | 浏览器查看器的服务端和内嵌前端        |
| `rem-graph-cli`     | `rem-graph` 命令和 Agent 安装器       |
| `rem-graph-bench`   | 等价性校验和基准测试，不随版本发布    |

[架构](../architecture.md)和[数据模型](../data-model.md)两页说明了从文件到答案的流程以及其中用到的表。

## 每次改动都要保证

- **输出确定**：同样的源码和配置得到同样的索引，`sync` 与完整重建结果一致。
- **golden 逐字节稳定**：提取结果与参考产物逐字节比对；有意改变输出时，按[等价性说明](../equivalence.md)重新生成。
- **不含模型运行时**：构建中不能引入任何 AI 服务、LLM、推理、分词器或向量相关的依赖，有专门的防护脚本检查。唯一的 embedding 路径是手写的静态编码器，其模型由安装脚本下载；没有该模型时（只要存在语义分块），`explore` 和 `semantic` 仍会在已索引分块上运行 BM25 与 Semble 排序，只有设置 `REM_GRAPH_SEMANTIC=0`（或查询不含分块的索引）时才会回退到纯图结构输出。
- **出错即停止**：有歧义或不安全的答案保持未解析或直接拒绝。

完整规则（包括提交信息和发布流程）见[贡献者约定](https://github.com/HungNguyenThac/rem-graph/blob/main/AGENTS.md)和 [CONTRIBUTING.md](https://github.com/HungNguyenThac/rem-graph/blob/main/CONTRIBUTING.md)。

## 修改本站点

本站点的指南文字和截图保存在仓库的 `docs/site/` 下，参考文档位于 `docs/`，站点配置与主题位于 `src/.vitepress/`，与它们描述的代码放在一起，因此一个改变界面的拉取请求可以同时更新并验证页面。`docs/site/README.md` 说明了本地预览、构建检查以及截图方法。
