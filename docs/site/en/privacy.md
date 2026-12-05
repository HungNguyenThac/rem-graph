# Data and network

This page lists everything RemGraph reads, writes and connects to, so you can decide where to run it.

## What it reads

The files of the project you index, within the rules described in [Configuration](guide/configuration.md): what
`.gitignore`, `config.toml` and the default skip lists leave out is never read.

## What it writes

| Where                                                                                                                              | What                                                                                                                                                      | Written by                                                                                                            |
| ---------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| `<project>/.rem-graph/`                                                                                                            | The SQLite index, its settings, a nested `.gitignore` when RemGraph creates the directory, and the background process's lock, socket and log              | `init`, `index`, `sync`, and the background process                                                                   |
| `<project>/.rem-graph/ui/trails/`                                                                                                  | Trails you chose to save in the viewer                                                                                                                    | the viewer, only when you save one                                                                                    |
| `<project>/.rem-graph/diagnostics/`                                                                                                | Diagnostic logs                                                                                                                                           | `init`, `index` and `sync`, only with `--debug`                                                                       |
| The file you name                                                                                                                  | A diagnostic log                                                                                                                                          | `--debug-log <FILE>` on `init`, `index` or `sync`                                                                     |
| The file you name                                                                                                                  | The whole graph as JSON                                                                                                                                   | `rem-graph export -o <FILE>`                                                                                          |
| Your agents' and editors' config files                                                                                             | The `rem-graph` MCP entry, and instruction blocks between `<!-- REM_GRAPH_START -->` and `<!-- REM_GRAPH_END -->`                                         | `rem-graph install`                                                                                                   |
| A project's own agent config files (`.vscode/mcp.json`, `.zed/settings.json` and so on)                                            | A `rem-graph` entry pinned to that project                                                                                                                | `rem-graph init --target=<editor>`                                                                                    |
| Your agents' skill directories                                                                                                     | The RemGraph skill                                                                                                                                        | `rem-graph skill install`                                                                                             |
| Your shell's completion directory                                                                                                  | A completion script                                                                                                                                       | `rem-graph completions <shell> --install`                                                                             |
| `%USERPROFILE%\Documents\WindowsPowerShell\Microsoft.PowerShell_profile.ps1`, or the file in `REM_GRAPH_PS_PROFILE`                | One line that loads the PowerShell completion script                                                                                                      | `rem-graph completions powershell --install`                                                                          |
| Your user state directory: `$XDG_STATE_HOME/rem-graph/`, else `~/.local/state/rem-graph/`; `%LOCALAPPDATA%\rem-graph\` on Windows  | One small file per running MCP server, so `rem-graph mcp list` and `rem-graph http list` can find them, and a log per HTTP server started with `--detach` | `serve --mcp` and `serve --http`. Entries are cleared once the server has exited; the logs stay until you delete them |
| The system temp directory                                                                                                          | The background process's socket, only on filesystems that cannot hold one inside `.rem-graph/`                                                            | the background process                                                                                                |
| `${XDG_DATA_HOME:-$HOME/.local/share}/rem-graph/models/`, `%LOCALAPPDATA%\rem-graph\models\` on Windows, or `REM_GRAPH_MODEL_PATH` | The potion-code-16M-v2 model for semantic search                                                                                                          | the install scripts, unless `REM_GRAPH_NO_MODEL=1`                                                                    |

On a WSL Windows drive the project directory is `.rem-graph-wsl/` instead of `.rem-graph/`, and `REM_GRAPH_DIR`
chooses another name.

[Uninstall](guide/install.md#uninstall) removes all of it.

## What goes online

| Action                                         | Connects to                                                                                              |
| ---------------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| Indexing, sync, every query and every MCP tool | nothing                                                                                                  |
| The install scripts                            | GitHub, to download a release                                                                            |
| The install scripts                            | Hugging Face, to download the model (skipped with `REM_GRAPH_NO_MODEL=1` or when a verified copy exists) |

## What listens for connections

| Server                   | Listens on                                                                                          | Notes                                                                                                                                                                                                                                                                                       |
| ------------------------ | --------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `rem-graph serve --mcp`  | nothing                                                                                             | It talks over standard input and output with the program that started it.                                                                                                                                                                                                                   |
| The background process   | a local socket in `.rem-graph/` (or the system temp directory where the filesystem cannot hold one) | Only processes on the same machine can connect; the project's MCP servers use it.                                                                                                                                                                                                           |
| `rem-graph serve --http` | `127.0.0.1:8111`                                                                                    | `--http-addr` can choose another address, including one other machines can reach. It has **no authentication**, and it accepts any `Host` header unless `REM_GRAPH_HTTP_ALLOWED_HOSTS` lists the allowed ones. Keep it on the local machine, or put your own access control in front of it. |
| `rem-graph ui`           | `127.0.0.1` only                                                                                    | It refuses requests from other sites and opens only files the index names.                                                                                                                                                                                                                  |

The index and its answers contain your source code. Anyone who can reach a RemGraph server can read the code it
indexes.
