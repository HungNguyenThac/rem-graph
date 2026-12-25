# 安装

本页介绍如何安装 RemGraph、保持更新，以及如何完整卸载。

RemGraph 是一个名为 `rem-graph` 的可执行文件。Linux、macOS 和 Windows 的版本发布在 [GitHub Releases](https://github.com/HungNguyenThac/rem-graph/releases)，没有发布到 crates.io。

## Linux 和 macOS

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

脚本会选择适合当前平台的压缩包，只有在压缩包的 SHA-256 与该版本 `SHA256SUMS` 中的记录一致时才继续，然后把 `rem-graph` 安装到 `$HOME/.local/bin`。脚本需要 `curl` 或 `wget`、`tar`，以及 `sha256sum` 或 `shasum`。它不会修改 shell 配置文件：如果该目录不在 `PATH` 中，脚本会提示，由你自行添加。

设置 `REM_GRAPH_INSTALL_DIR` 可以安装到其他目录。

## Windows

在 PowerShell 5.1 或更高版本中运行：

```powershell
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

脚本以同样的方式校验压缩包，把 `rem-graph.exe` 安装到 `%LOCALAPPDATA%\Programs\rem-graph`。如果该目录还不在**用户** `PATH` 中，脚本会把它加进去；重新打开终端后生效。这里同样可以用 `REM_GRAPH_INSTALL_DIR` 指定目录。

在 Git Bash、MSYS2 或 Cygwin 中请使用 PowerShell 脚本：shell 脚本会停止并提示改用它。

## 语义搜索模型

两个脚本还会从 Hugging Face 下载固定版本的 `minishlab/potion-code-16M-v2` 模型（约 32 MB，MIT 许可），为搜索加入向量；设置 `REM_GRAPH_NO_MODEL=1` 可跳过。模型是可选的：没有模型时，语义搜索只用 BM25 和 Semble 的排序。每个文件都必须与脚本中写明的 SHA-256 一致；只有全部文件都通过校验后才会放入目标目录。模型保存在 `${XDG_DATA_HOME:-$HOME/.local/share}/rem-graph/models/potion-code-16M-v2`，Windows 上为 `%LOCALAPPDATA%\rem-graph\models\potion-code-16M-v2`；可以用 `REM_GRAPH_MODEL_PATH` 指定其他目录。

如果该目录或 Hugging Face 缓存（Semble 等工具会把模型放在那里）中已有通过校验的副本，就不会再下载。下载失败或校验不一致不会中断安装：脚本会给出警告，`rem-graph` 在没有模型时照常工作。重新运行脚本即可重试。之后安装的模型会在下一次 `sync` 时生效，并为之前没有向量的分块补上向量。

**可选附加模型。** 设置 `REM_GRAPH_BLINK=1` 重新运行脚本，会额外下载 `minishlab/blink-code-16M`（约 64 MB），以同样方式校验后放入默认模型旁的 `blink-code-16M` 目录。之后 RemGraph 改用该模型；删除该目录即可换回。两个模型的向量不能互相比较，因此切换后请在每个已建索引的项目中运行 `rem-graph index`。在此之前，这些项目的搜索只用 BM25，`rem-graph status` 会给出说明。`REM_GRAPH_MODEL_PATH` 优先于这两个模型。

`rem-graph explore` 和 `rem-graph semantic` 使用该模型在按自然语言问题定位代码时补充向量相似度。没有该模型时（只要索引中存在语义分块），两者仍会对已索引分块运行 BM25 和 Semble 排序；只有设置了 `REM_GRAPH_SEMANTIC=0`（或查询不含分块的索引）时，才会回退到纯图结构模式。

## 安装指定版本

两个脚本默认安装最新版本，设置 `REM_GRAPH_VERSION` 可以指定版本。需要可复现的安装时，请从同一个标签获取脚本：

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.sh \
  | REM_GRAPH_VERSION=vX.Y.Z sh
```

```powershell
$env:REM_GRAPH_VERSION = "vX.Y.Z"
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.ps1 | iex
```

## 自行下载压缩包

每个版本包含六个压缩包，每个平台一个：

| 平台                | Target                       | 压缩包    |
| ------------------- | ---------------------------- | --------- |
| Linux x86_64        | `x86_64-unknown-linux-musl`  | `.tar.gz` |
| Linux ARM64         | `aarch64-unknown-linux-musl` | `.tar.gz` |
| macOS Intel         | `x86_64-apple-darwin`        | `.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin`       | `.tar.gz` |
| Windows x86_64      | `x86_64-pc-windows-msvc`     | `.zip`    |
| Windows ARM64       | `aarch64-pc-windows-msvc`    | `.zip`    |

Linux 版本是静态链接的，不依赖任何系统库。解压后把 `rem-graph` 放到 `PATH` 中即可。

每个版本还附带 `SHA256SUMS`，每个压缩包都有构建来源证明（attestation）。校验方法：

```sh
sha256sum -c SHA256SUMS --ignore-missing
gh attestation verify rem-graph-X.Y.Z-x86_64-unknown-linux-musl.tar.gz \
  --repo HungNguyenThac/rem-graph \
  --signer-workflow HungNguyenThac/rem-graph/.github/workflows/release.yml \
  --deny-self-hosted-runners
```

## 从源码构建

需要 Rust 工具链和 C 编译器（SQLite 和各语言的语法都从源码编译）：

```sh
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
```

包名是 `rem-graph-rs`，安装的命令是 `rem-graph`。仓库在 `rust-toolchain.toml` 中固定了测试所用的 Rust 版本。

## 检查安装

```sh
rem-graph --version
```

如果准备使用 `rem-graph install` 默认安装的项目级 Hook（见[接入编码 Agent](agents.md)），请同时确认 `node --version` 可用；如未安装 Node.js，可传入 `--no-hooks`。

## 更新

再次运行安装脚本即可。它会以同样的校验方式，把最新版本（或 `REM_GRAPH_VERSION` 指定的版本）安装到现有可执行文件的位置，并保留仍然通过校验的模型。通过 `cargo install` 安装的，再次运行同一条 `cargo install` 命令。

新版本可能会改变索引的构建方式。这种情况下，`rem-graph status` 会报告索引已过期，运行 `rem-graph sync` 即可重建。只有在命令明确提示索引需要恢复时，才使用 `rem-graph index --force`。详见 [CLI 参考](../../cli.md#extraction-version-upgrades)。

## 卸载

先移除 RemGraph 写入的内容，再删除可执行文件：

1. **停止正在运行的服务**：`rem-graph http list` 列出后台 HTTP 服务及其日志文件。先记下日志路径，再用 `rem-graph http stop <地址>` 停止服务，然后删除该日志；服务停止后不会再出现在列表中。退出使用 RemGraph 的 Agent 和编辑器，它们的 MCP 服务会随之结束。
2. **移除项目中的 Agent 配置**：在每个已配置的项目中运行 `rem-graph uninstall --target=auto --yes`，即可移除项目级 MCP 条目、Hook、Skill 以及 `AGENTS.md` / `CLAUDE.md` 中的 RemGraph 区块，不会改动全局配置。如果曾单独安装过 Skill，再运行 `rem-graph skill uninstall`。
3. **移除每个项目的索引**：`rem-graph uninit --force <项目>` 会停止该项目的后台进程，删除数据库和设置。之后 `.rem-graph/` 目录仍会保留几个状态文件以及你在查看器中保存的 Trail；删除这个目录即可不留任何内容。
4. **移除 shell 补全**：如果用 `rem-graph completions <shell> --install` 安装过补全，删除补全文件；zsh 和 elvish 还要删除你添加到 shell 配置中的那一行；PowerShell 还要删除它添加到用户目录下 `Documents\WindowsPowerShell\Microsoft.PowerShell_profile.ps1`（或 `REM_GRAPH_PS_PROFILE` 指定的文件）中的那一行。[补全参考](../../cli.md#rem-graph-completions--shell-completions)列出了这些文件。
5. **删除你指定位置的文件**：用 `--debug-log <文件>` 写出的诊断日志和用 `rem-graph export -o <文件>` 导出的图，都保留在你指定的位置。
6. **删除可执行文件**：`$HOME/.local/bin/rem-graph`，Windows 上是 `%LOCALAPPDATA%\Programs\rem-graph` 中的 `rem-graph.exe`，或你用 `REM_GRAPH_INSTALL_DIR` 指定的目录。通过 `cargo install` 安装的，运行 `cargo uninstall rem-graph-rs`。Windows 上还要从用户 `PATH` 中移除该目录。
7. **删除模型**：删除安装脚本写入的模型目录（见[语义搜索模型](#语义搜索模型)）。

`uninstall` 和 `uninit` 都不会删除可执行文件。[数据与网络](../privacy.md)列出了 RemGraph 写入的全部内容，包括运行中的 MCP 服务在用户状态目录中保留的小型登记文件。
