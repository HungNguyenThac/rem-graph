# Install

This page covers installing RemGraph, keeping it up to date and removing it again.

RemGraph is one executable named `rem-graph`. Releases are published on
[GitHub Releases](https://github.com/HungNguyenThac/rem-graph/releases) for Linux, macOS and Windows; the package is not
on crates.io.

## Linux and macOS

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

The script picks the archive for your platform, refuses to continue unless the archive's SHA-256 matches the
release's `SHA256SUMS`, and installs `rem-graph` into `$HOME/.local/bin`. It needs `curl` or `wget`, `tar`, and
`sha256sum` or `shasum`. It does not edit your shell profile: when the directory is not on your `PATH`, it says so,
and adding it is up to you.

Set `REM_GRAPH_INSTALL_DIR` to install somewhere else.

## Windows

In PowerShell 5.1 or later:

```powershell
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

The script verifies the archive the same way and installs `rem-graph.exe` into `%LOCALAPPDATA%\Programs\rem-graph`.
It adds that directory to your **user** `PATH` if it is not there yet; open a new terminal for the change to apply.
`REM_GRAPH_INSTALL_DIR` changes the directory here too.

In Git Bash, MSYS2 or Cygwin, use the PowerShell script: the shell script stops and points you to it.

## The semantic search model

Both scripts also download the `minishlab/potion-code-16M-v2` model (about 32 MB, MIT
licensed) from Hugging Face, pinned to one revision, to add embeddings; `REM_GRAPH_NO_MODEL=1` skips it. The model is optional: without it, semantic search runs on BM25 and Semble's ranking alone. Each file must match the SHA-256 written in the script; nothing is placed
until every file does. The model goes into `${XDG_DATA_HOME:-$HOME/.local/share}/rem-graph/models/potion-code-16M-v2`,
or `%LOCALAPPDATA%\rem-graph\models\potion-code-16M-v2` on Windows; `REM_GRAPH_MODEL_PATH` chooses another directory.

The download is skipped when that directory, or the Hugging Face cache (where tools such as Semble keep it), already
holds a verified copy. A failed or mismatched download does not stop the install: the script warns and `rem-graph`
works without the model. Run the script again to retry. A model installed later is used from the next `sync`, which
embeds the chunks cut without it.

**Optional add-on.** Run the script again with `REM_GRAPH_BLINK=1` to also fetch `minishlab/blink-code-16M` (about 64 MB),
verified the same way, into `blink-code-16M` beside the default model. RemGraph then uses it instead; delete that
directory to go back. The two models' vectors cannot be compared, so run `rem-graph index` in each project already
indexed after switching. Until then search there runs on BM25, and `rem-graph status` says so.
`REM_GRAPH_MODEL_PATH` overrides both models.

`rem-graph explore` and `rem-graph semantic` use the model to add vector similarity when locating code from a
plain-language question. Without the model (as long as semantic chunks exist in the index), both still run BM25 and
Semble's ranking over indexed chunks; only setting `REM_GRAPH_SEMANTIC=0` (or querying an index without chunks) falls
back to graph-only mode.

## Install a specific version

Both scripts install the latest release unless `REM_GRAPH_VERSION` names one. To make an install reproducible, take
the script from the same tag:

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.sh \
  | REM_GRAPH_VERSION=vX.Y.Z sh
```

```powershell
$env:REM_GRAPH_VERSION = "vX.Y.Z"
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.ps1 | iex
```

## Download an archive yourself

Every release carries six archives, one per platform:

| Platform            | Target                       | Archive   |
| ------------------- | ---------------------------- | --------- |
| Linux x86_64        | `x86_64-unknown-linux-musl`  | `.tar.gz` |
| Linux ARM64         | `aarch64-unknown-linux-musl` | `.tar.gz` |
| macOS Intel         | `x86_64-apple-darwin`        | `.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin`       | `.tar.gz` |
| Windows x86_64      | `x86_64-pc-windows-msvc`     | `.zip`    |
| Windows ARM64       | `aarch64-pc-windows-msvc`    | `.zip`    |

The Linux builds are statically linked, so they need no system library. Extract the archive and put `rem-graph` on
your `PATH`.

Each release also has `SHA256SUMS`, and every archive carries a build attestation. To check where an archive was built:

```sh
sha256sum -c SHA256SUMS --ignore-missing
gh attestation verify rem-graph-X.Y.Z-x86_64-unknown-linux-musl.tar.gz \
  --repo HungNguyenThac/rem-graph \
  --signer-workflow HungNguyenThac/rem-graph/.github/workflows/release.yml \
  --deny-self-hosted-runners
```

## Build from source

With a Rust toolchain and a C compiler (SQLite and the language grammars are compiled from source):

```sh
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
```

The package is `rem-graph-rs`; the command it installs is `rem-graph`. The repository pins the Rust version it is
tested with in `rust-toolchain.toml`.

## Check the install

```sh
rem-graph --version
```

If you plan to use the default project-local hooks installed by `rem-graph install` (see
[Connect a coding agent](agents.md)), also confirm `node --version` succeeds; pass `--no-hooks` if
Node.js is not installed.

## Update

Run the install script again. It installs the latest release over the existing executable, or the release
`REM_GRAPH_VERSION` names, with the same checksum verification, and keeps a model that still verifies. With
`cargo install`, run the same `cargo install` command again.

A new release may change how the index is built. When it does, `rem-graph status` reports the index as outdated, and
`rem-graph sync` rebuilds it. Use `rem-graph index --force` only when a command tells you the index needs recovery.
The [CLI reference](../../../cli.md#extraction-version-upgrades) has the details.

## Uninstall

Remove what RemGraph wrote, then the executable:

1. **Stop what is running.** `rem-graph http list` shows background HTTP servers with their log files. Note the log
   path, stop the server with `rem-graph http stop <address>`, then delete the log; the stopped server is no longer
   listed. Quit the agents and editors that use RemGraph, which ends their MCP servers.
2. **Remove the project agent setup.** Inside each configured project, `rem-graph uninstall --target=auto --yes`
   removes the project-local RemGraph MCP entry, hooks, skill, and the fenced RemGraph block in `AGENTS.md` /
   `CLAUDE.md` without touching user-wide configs. If you installed skills separately, `rem-graph skill uninstall`
   removes them as well.
3. **Remove each index.** `rem-graph uninit --force <project>` stops that project's background process and deletes
   its database and settings. The `.rem-graph/` directory stays behind with a few state files and any viewer trails
   you saved; delete the directory to leave nothing.
4. **Remove shell completions**, if you installed them with `rem-graph completions <shell> --install`. Delete the
   completion file; for zsh and elvish, also the line you added to your shell configuration; for PowerShell, also the
   line it added to `Documents\WindowsPowerShell\Microsoft.PowerShell_profile.ps1` in your user folder (or to the
   file `REM_GRAPH_PS_PROFILE` named). The
   [completions reference](../../../cli.md#rem-graph-completions--shell-completions) names the files.
5. **Remove files you asked for**: diagnostic logs written with `--debug-log <FILE>` and graphs written with
   `rem-graph export -o <FILE>` stay where you put them.
6. **Delete the executable**: `$HOME/.local/bin/rem-graph`, or `rem-graph.exe` in `%LOCALAPPDATA%\Programs\rem-graph`
   on Windows, or the directory you chose with `REM_GRAPH_INSTALL_DIR`. With `cargo install`, run
   `cargo uninstall rem-graph-rs`. On Windows, also remove that directory from your user `PATH`.
7. **Delete the model** directory the install script wrote (see [The semantic search model](#the-semantic-search-model)).

Neither `uninstall` nor `uninit` removes the executable. [Data and network](../privacy.md) lists everything RemGraph
writes, including the small registry files running MCP servers keep in your user state directory.
