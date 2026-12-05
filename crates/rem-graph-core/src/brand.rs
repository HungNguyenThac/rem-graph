//! Single source of truth for every name that makes this build distinct from
//! upstream CodeGraph (the `codegraph` binary and its `.codegraph/` data).
//!
//! `rem-graph` must run next to a CodeGraph install on the same machine and the
//! same repository without reading or writing any of its state, so every
//! externally visible name (data directory, environment variables, socket and
//! registry names, MCP server and tool names) is defined here and nowhere else.
//! Production code consumes these constants; it must not spell the literals.
//! The `*_FOREIGN_*` names are the upstream build's: they exist only so this
//! build can *ignore* that state, never to read or write it.

/// Per-project data directory (the "index root").
pub const DATA_DIR: &str = ".rem-graph";

/// Data directory WSL gives a fresh project on a Windows drive.
pub const WSL_DATA_DIR: &str = ".rem-graph-wsl";

/// Prefix shared by every `.rem-graph-*` sibling (WSL root, debug dirs, temp
/// files). The scanner and watcher treat any top-level `.rem-graph-*` as ours.
pub const DATA_DIR_PREFIX: &str = ".rem-graph-";

/// Prefix of the `--debug` diagnostics directory created beside a not-yet
/// created index root (`<project>/.rem-graph-debug-<command>-...`).
pub const DEBUG_DIR_PREFIX: &str = ".rem-graph-debug-";

/// Prefix of the temp files the index-state publisher stages inside the index
/// root.
pub const INDEX_STATE_TMP_PREFIX: &str = ".rem-graph-index-state-publisher-v2-";

/// Upstream CodeGraph's data directory. Ignored by scan and watch so this
/// build never indexes (or reacts to) another build's state in the same repo.
pub const FOREIGN_DATA_DIR: &str = ".codegraph";

/// Prefix of upstream CodeGraph's `.codegraph-*` siblings; ignored like
/// [`FOREIGN_DATA_DIR`].
pub const FOREIGN_DATA_DIR_PREFIX: &str = ".codegraph-";

/// Environment variable that renames the per-project data directory. Every
/// other `REM_GRAPH_*` variable is read next to the code that uses it; none of
/// them may be spelled `CODEGRAPH_*`, so an export made for upstream CodeGraph
/// can never steer this build.
pub const ENV_DIR: &str = "REM_GRAPH_DIR";

/// Discriminator hashed into, and prefixed onto, the out-of-root daemon
/// rendezvous names (`<tmpdir>/rem-graph-v2-<hash>.sock`, the Windows pipe). It is
/// also the hash salt, so no `rem-graph` socket can equal a `codegraph` one for
/// the same project.
pub const RENDEZVOUS_PREFIX: &str = "rem-graph-v2-";

/// Directory under the user state home (`$XDG_STATE_HOME`, `~/.local/state`,
/// `%LOCALAPPDATA%`) holding the global `mcp/` and `http/` daemon registries.
pub const STATE_DIR: &str = "rem-graph";

/// Temp-dir bucket used as the state home when no home directory is known.
pub const STATE_FALLBACK_DIR: &str = "rem-graph-state";

/// Name of the binary (`rem-graph`), also the clap command name and the stem of
/// every file `completions --install` writes, so none can collide with the
/// `codegraph` ones of the global install.
pub const BIN_NAME: &str = "rem-graph";

/// Name this build registers itself under with MCP hosts (the `serverInfo.name`
/// it reports and the key the installer writes). Never `codegraph`.
pub const MCP_SERVER_NAME: &str = "rem-graph";

/// Prefix of every MCP tool name (`rem_graph_explore`, ...), so an agent that
/// also has the global CodeGraph server never confuses the two toolsets.
pub const TOOL_PREFIX: &str = "rem_graph_";

/// `true` when `name` (a top-level directory name) is a data directory of
/// either build: ours, upstream's, or one of their `-*` siblings.
pub fn is_data_dir_name(name: &str) -> bool {
    name == DATA_DIR
        || name == FOREIGN_DATA_DIR
        || name.starts_with(DATA_DIR_PREFIX)
        || name.starts_with(FOREIGN_DATA_DIR_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_names_of_both_builds_are_recognised() {
        for name in [
            ".rem-graph",
            ".rem-graph-wsl",
            ".rem-graph-debug-x",
            ".codegraph",
            ".codegraph-wsl",
            ".codegraph-debug-x",
        ] {
            assert!(is_data_dir_name(name), "{name}");
        }
        for name in [".rem-graphx", ".codegraphx", "rem-graph", "src", ".git"] {
            assert!(!is_data_dir_name(name), "{name}");
        }
    }
}
