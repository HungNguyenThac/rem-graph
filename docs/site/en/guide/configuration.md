# Configuration

This page lists the settings that change what RemGraph indexes and how it ranks results.

RemGraph works without configuration. Settings live in two optional files inside the project's `.rem-graph/`
directory, and a few environment variables tune the background process.

## `.rem-graph/config.toml`

```toml
[app]
name = "my-project"

[indexing]
exclude = ["static/", "docs/generated/"]
deprioritize = ["vendor/**"]
```

Every table and setting is optional — `[app]` and all fields default automatically when omitted:

| Setting                     | Default                                                                                      | What it does                                                                                                                                                                                                                                |
| --------------------------- | -------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `app.name`                  | `"rem-graph"`                                                                                | A name for the project.                                                                                                                                                                                                                     |
| `app.log_level`             | `"info"`                                                                                     | Logger verbosity read once at process startup from `APP_CONFIG` (defaults to `"info"`). Setting `app.log_level` inside a project's `.rem-graph/config.toml` has no effect at runtime.                                                       |
| `indexing.exclude`          | none                                                                                         | Paths left out of the index, written like `.gitignore` rules (`static/`, `gen*`).                                                                                                                                                           |
| `indexing.include`          | none                                                                                         | Paths indexed even though `.gitignore` leaves them out, for source a second version-control system keeps out of Git. `exclude` still wins, and dependency directories such as `node_modules` are never brought back.                        |
| `indexing.ignore_dirs`      | dependency, build and cache directories such as `node_modules`, `target`, `dist` and `.venv` | Directory names skipped at any depth. A list here **replaces** the default list, so repeat the defaults you want to keep.                                                                                                                   |
| `indexing.ignore_paths`     | Android `res/` resource directories                                                          | Path patterns skipped by default, in `.gitignore` form.                                                                                                                                                                                     |
| `indexing.max_file_size`    | `1048576` (1 MiB)                                                                            | Larger files are recorded without being parsed.                                                                                                                                                                                             |
| `indexing.deprioritize`     | none                                                                                         | Paths that stay indexed but rank below your own code in `search` and `explore`.                                                                                                                                                             |
| `watch.enabled`             | `true`                                                                                       | Whether the background process watches the files.                                                                                                                                                                                           |
| `watch.debounce_ms`         | `2000`                                                                                       | How long the watcher waits for a burst of changes to settle.                                                                                                                                                                                |
| `explore.default_mode`      | `"skeleton"`                                                                                 | Default output mode for `explore` when `mode` is omitted: `"skeleton"` (signatures, line ranges, and batch-read hints) or `"full"` (verbatim source blocks).                                                                                |
| `explore.max_chars`         | `6000` (in skeleton mode)                                                                    | Optional default character cap for `explore` in `"skeleton"` mode when `maxChars` is omitted (clamped to `2000`..project full-mode budget; never caps explicit `"full"` mode).                                                              |
| `node.large_file_lines`     | `200`                                                                                        | Line threshold above which file-mode `node` without `offset`/`limit` returns a symbol map first. Set `0` to disable (the 2,000-line cap still applies).                                                                                     |
| `node.max_slice_lines`      | `200`                                                                                        | Maximum lines returned by an explicit file-mode `limit` or line range in `node`. Set `0` to disable.                                                                                                                                        |
| `node.max_output_chars`     | `9600`                                                                                       | Inline output byte ceiling for `node` (`2000`–`50000`; unset, a batch of 2+ symbols gets `24000`; 3+ symbol batches fold >120-line bodies only when they do not all fit). Set `0` to restore the 50,000-byte ceiling without smart-folding. |
| `terms.file`                | `.rem-graph/terms.json`                                                                      | Project-relative path to the project vocabulary table used by `search`, `explore`, and `semantic`.                                                                                                                                          |
| `terms.ignore_diacritics`   | `false`                                                                                      | Match vocabulary phrases regardless of diacritics (for example, Vietnamese or accented Latin text).                                                                                                                                         |
| `terms.explore_note`        | `false`                                                                                      | Have `explore` report which project terms matched the query.                                                                                                                                                                                |
| `flows.dir`                 | `.rem-graph/flows`                                                                           | Project-relative directory holding declared business-flow JSON files (`<id>.json`).                                                                                                                                                         |
| `daemon.share_queries`      | `true`                                                                                       | Route MCP tool calls through the project's shared daemon so one process holds the index in memory.                                                                                                                                          |
| `daemon.memory_limit_mb`    | `1536`                                                                                       | Restart the daemon to release memory once its resident footprint stays above this limit in MiB (`0` disables).                                                                                                                              |
| `daemon.log_retention_days` | `7`                                                                                          | Remove `daemon.log` entries older than this many days (`0` keeps all entries).                                                                                                                                                              |
| `layers.reanchor`           | `"manual"`                                                                                   | When a child worktree layer re-anchors onto its parent: `"manual"` (only `rem-graph sync --reanchor`) or `"auto"` when the parent moves ahead on a commit the branch already contains.                                                      |

An invalid value inside `[terms]`, `[flows]`, `[daemon]`, `[layers]`, `[node]`, or `[explore]` logs a warning and falls back to that section's default rather than failing the whole file.

The project's `.gitignore` files apply too, the root's and each directory's own: what they ignore, RemGraph does not
index. Changes to `.rem-graph/config.toml` (other than `app.log_level`) or to `.gitignore` take effect on the next CLI
or MCP invocation without a restart; run `rem-graph sync` if no background process is running.

## `.rem-graph/rem-graph.json`

Map file extensions RemGraph does not know to a language it parses:

```json
{
  "extensions": {
    ".blade": "php",
    ".x": "lua"
  }
}
```

Keys are matched without the leading dot and case-insensitively. A language name RemGraph does not know is skipped,
and a malformed file is ignored with an error in the log rather than stopping indexing.

Alongside `extensions`, `.rem-graph/rem-graph.json` also accepts optional `deprioritize` (an array of
`.gitignore`-style patterns; `[indexing] deprioritize` in `config.toml` runs after and overrides it) and
`godot.dsl` (`resourceFields`, `idFields`).
[CLI reference](../../../cli.md#custom-extension-mapping-rem-graphrem-graphjson)

## Environment variables

| Variable                           | Use                                                                        |
| ---------------------------------- | -------------------------------------------------------------------------- |
| `REM_GRAPH_NO_DAEMON=1`            | Run in the foreground and start no background process, for CI and scripts. |
| `REM_GRAPH_NO_WATCH=1`             | Keep the background process but stop it watching files.                    |
| `REM_GRAPH_WATCH_DEBOUNCE_MS`      | The watcher's pause, in milliseconds.                                      |
| `REM_GRAPH_DAEMON_IDLE_TIMEOUT_MS` | How long the background process stays after its last client leaves.        |
| `REM_GRAPH_MCP_TOOLS`              | Which MCP tools an agent sees in its tool list.                            |
| `REM_GRAPH_EXPLORE_MODE`           | Override `explore` default mode (`skeleton` or `full`).                    |
| `REM_GRAPH_NODE_MAX_CHARS`         | Override `node` inline byte ceiling (`0` for 50,000, or `2000`–`50000`).   |
| `REM_GRAPH_DIR`                    | Use another directory name inside the project instead of `.rem-graph`.     |
| `REM_GRAPH_UI=1`                   | Turn on the browser viewer (preview).                                      |

The [CLI reference](../../../cli.md#environment-variable-reference) has the complete list with ranges and defaults.
