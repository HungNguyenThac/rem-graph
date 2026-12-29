//! Single `rem-graph` CLI binary.
//!
//! This crate owns process bootstrap: load config fail-fast, initialize tracing,
//! keep the `WorkerGuard` alive, then run the requested command. Library crates
//! only emit tracing events.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::io::{self, BufRead, BufReader, IsTerminal, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow, bail};
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum};
use clap_complete::{Shell, generate};
use diagnostics::{DiagnosticArgs, DiagnosticRun, IndexTracker};
use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};
use rem_graph_core::config::Config;
use rem_graph_core::deprioritize::DeprioritizeMatcher;
use rem_graph_core::generated_header::detect_generated_file;
use rem_graph_core::logger::{LoggerConfig, init_logger};
use rem_graph_core::node_id::hash_content;
use rem_graph_core::types::{Edge, ExtractionResult, FileRecord, Language, Node, NodeKind};
use rem_graph_extract::{ExtractOptions, detect_language_of};
use rem_graph_graph::graph::{GodotReach, GraphTraverser, group_definitions};
use rem_graph_graph::query::{SearchOptions, search_nodes};
use rem_graph_graph::{segment_match, segments};
use rem_graph_mcp::declarations::Health;
use rem_graph_mcp::{McpServer, RunUntilAdoption};
use rem_graph_resolve::ReferenceResolver;
use rem_graph_resolve::module_surface::ModuleSurface;
use rem_graph_store::queries::SearchResult;
use rem_graph_store::{CorruptReason, ExtractionStatus, IndexLease, SlotOutcome, Store};
use serde::Serialize;
use serde_json::json;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

mod daemon_dispatch;
mod diagnostics;
mod flows;
mod installer;
mod structural_gate;
mod terms;
mod viewer_gate;

use daemon_dispatch::{
    DAEMON_HOOK_TIMEOUT, DAEMON_SPAWN_WAIT, DAEMON_TOOL_TIMEOUT, DaemonReplacement,
    call_via_daemon, daemon_already_running, daemon_opt_out, heal_stale_daemon_if_dead,
    is_daemon_internal, replace_older_daemon, spawn_shared_daemon_best_effort,
};
pub use daemon_dispatch::{ServeMode, select_serve_mode};

/// musl's allocator serializes threads, so the static Linux release builds got
/// slower as threads were added: a full index of this repository took over two
/// minutes at 32 threads, against 51 s at one. Through mimalloc it takes 8 s.
/// mimalloc asks for transparent huge pages for its own memory; a full index
/// turns them off while it runs ([`HugePagesOff`], W10-07).
#[cfg(target_env = "musl")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Test-only: the ONE process-wide environment lock for this binary.
///
/// `cargo test` runs every unit test of this binary on threads of a SINGLE
/// process, so `HOME`, `XDG_DATA_HOME`, `USERPROFILE`, … are shared mutable
/// state. Two independent `ENV_LOCK` statics used to live in this file (one per
/// test module) plus a third in `installer::tests`, and because distinct statics
/// do not exclude each other, a test holding "the" lock could still have `HOME`
/// swapped underneath it — which made `install_completions` write into the
/// developer's REAL home directory. Every test in this binary that mutates a
/// process-global env var must therefore go through [`test_env::EnvGuard`].
#[cfg(test)]
pub(crate) mod test_env {
    use std::ffi::{OsStr, OsString};
    use std::sync::{Mutex, MutexGuard};

    /// The single env lock for the whole `rem-graph` binary's test suite.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    /// Holds [`ENV_LOCK`] for its whole lifetime, records every variable it
    /// touched, and restores all of them on drop (panic-safe, so a failing
    /// assertion cannot leak a temp `HOME` into the rest of the suite).
    pub(crate) struct EnvGuard {
        _lock: MutexGuard<'static, ()>,
        saved: Vec<(String, Option<OsString>)>,
        expected: Vec<(String, Option<OsString>)>,
    }

    /// Acquire the process-wide env lock. Poisoning is recovered so one failing
    /// test does not cascade into every other env test.
    pub(crate) fn env_guard() -> EnvGuard {
        EnvGuard {
            _lock: ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner()),
            saved: Vec::new(),
            expected: Vec::new(),
        }
    }

    impl EnvGuard {
        fn remember(&mut self, key: &str) {
            if !self.saved.iter().any(|(k, _)| k == key) {
                self.saved.push((key.to_string(), std::env::var_os(key)));
            }
        }

        fn expect(&mut self, key: &str, value: Option<OsString>) {
            match self.expected.iter_mut().find(|(k, _)| k == key) {
                Some(slot) => slot.1 = value,
                None => self.expected.push((key.to_string(), value)),
            }
        }

        /// Set `key`, then assert the write is observable — so a stolen variable
        /// is a LOUD failure instead of a silent write to the real `$HOME`.
        pub(crate) fn set(&mut self, key: &str, value: impl AsRef<OsStr>) -> &mut Self {
            let value = value.as_ref().to_os_string();
            self.remember(key);
            // SAFETY: ENV_LOCK is held for this guard's whole lifetime, so no
            // other test thread of this binary reads or writes env concurrently.
            unsafe { std::env::set_var(key, &value) };
            self.expect(key, Some(value));
            self.assert_intact();
            self
        }

        /// Unset `key` and assert it stays unset.
        pub(crate) fn remove(&mut self, key: &str) -> &mut Self {
            self.remember(key);
            // SAFETY: as in `set` — serialized by ENV_LOCK.
            unsafe { std::env::remove_var(key) };
            self.expect(key, None);
            self.assert_intact();
            self
        }

        /// Panic if any variable this guard wrote has changed value since.
        ///
        /// This is the escape detector: if some future test mutates `HOME`
        /// without taking [`ENV_LOCK`], the test that owns the guard fails with
        /// a precise message instead of writing into the real home directory.
        pub(crate) fn assert_intact(&self) {
            for (key, want) in &self.expected {
                assert_eq!(
                    &std::env::var_os(key),
                    want,
                    "env var {key} changed underneath this guard: another test \
                     mutated process-global env without holding the shared lock"
                );
            }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            for (key, value) in self.saved.drain(..).rev() {
                match value {
                    // SAFETY: still holding ENV_LOCK; single-threaded here.
                    Some(v) => unsafe { std::env::set_var(&key, v) },
                    None => unsafe { std::env::remove_var(&key) },
                }
            }
        }
    }
}

const VERSION: &str = env!("CARGO_PKG_VERSION");
const PARSE_REORDER_WINDOW: usize = 512;
// MSVC executables start with a 1 MiB main-thread stack. Keep CLI growth and
// indexing work independent of that platform default.
const CLI_MAIN_STACK_BYTES: usize = 8 * 1024 * 1024;

fn main() {
    // Before the first thread: a server started later must not hold the
    // caller's output pipes.
    #[cfg(windows)]
    rem_graph_daemon::stop_handle_inheritance();

    let main_thread = match std::thread::Builder::new()
        .name("rem-graph-main".to_string())
        .stack_size(CLI_MAIN_STACK_BYTES)
        .spawn(cli_main)
    {
        Ok(handle) => handle,
        Err(err) => {
            eprintln!("RemGraph startup error: failed to create the CLI thread: {err}");
            std::process::exit(1);
        }
    };

    if let Err(payload) = main_thread.join() {
        std::panic::resume_unwind(payload);
    }
}

fn cli_main() {
    // The browser viewer is not part of a release yet: refuse `ui` / `web`
    // (also as `help ui` or `ui --help`) before any startup work unless
    // REM_GRAPH_UI=1 opts in.
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(command) = viewer_gate::requested_viewer_command(&raw_args)
        && !viewer_gate::viewer_enabled()
    {
        eprintln!("{}", viewer_gate::refusal(command));
        std::process::exit(1);
    }
    let cli = parse_cli();
    // Process bootstrap has no addressed project yet, so this config is
    // `APP_CONFIG`-or-defaults ONLY and may configure NOTHING but the logger
    // below. Every project operation (index, sync, watch, an MCP request) loads
    // the addressed project's own immutable config from its resolved index root.
    let config = match Config::load_env_or_default(None) {
        Ok(config) => config,
        Err(err) => {
            eprintln!("RemGraph config error: {err:#}");
            std::process::exit(1);
        }
    };

    // Logs go to STDERR, never stdout: `serve --mcp` owns stdout for the
    // JSON-RPC stream and a single log byte there corrupts the protocol. The
    // detached daemon / HTTP children re-enter this same path and have their
    // stderr redirected to a log file, so their events land there WITH the
    // subscriber's RFC3339 timestamps. `file` stays off — the child fd
    // redirect, not a second rolling file, is the on-disk sink.
    let logger_cfg = LoggerConfig {
        level: effective_log_level(&config.app.log_level),
        stdout: false,
        stderr: true,
        file: false,
        ..Default::default()
    };
    let _guard = match init_logger(&logger_cfg) {
        Ok(guard) => guard,
        Err(err) => {
            eprintln!("RemGraph logger error: {err}");
            std::process::exit(1);
        }
    };

    if let Err(err) = run(cli) {
        eprintln!("Error: {err:#}");
        if let Some(guidance) = index_removal_holder_guidance(&err) {
            eprint!("{guidance}");
        }
        if let Some(guidance) = rem_graph_store::wsl_shared_index_guidance(err.as_ref()) {
            eprint!("{guidance}");
        }
        std::process::exit(1);
    }
}

/// `Cli::parse()`, with the viewer listed in `--help` only when it is enabled.
fn parse_cli() -> Cli {
    let enabled = viewer_gate::viewer_enabled();
    let command = Cli::command().mut_subcommand("ui", |ui| ui.hide(!enabled));
    let matches = command.get_matches();
    Cli::from_arg_matches(&matches).unwrap_or_else(|err| err.exit())
}

#[derive(Debug, Parser)]
#[command(name = rem_graph_core::brand::BIN_NAME)]
#[command(version = VERSION)]
#[command(about = "Code intelligence and knowledge graph for any codebase")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum TermsAction {
    /// When to add a term, its format, and how to declare one that works.
    Guide,
    /// Look every name up in the index. Fails on a missing name, on a table
    /// that cannot be read or holds no phrase, and on two phrases that read
    /// the same.
    Check {
        /// Project root. Query commands require `-p/--path`; do not append the
        /// project as another positional argument.
        #[arg(short, long)]
        path: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
enum LayersAction {
    /// Remove the layer of `<BRANCH>` from the index, from any worktree of
    /// the repository (its own worktree may be gone). Refused while other
    /// layers build on it.
    Rm {
        branch: String,
        /// A worktree of the repository (default: the current directory).
        #[arg(short, long)]
        path: Option<PathBuf>,
    },
    /// Finish removals a stopped run left, remove the layers of deleted
    /// branches that no layer builds on, and drop the dead rows no layer
    /// sees any more.
    Prune {
        /// Also remove the leaf layers whose branch is contained in its
        /// parent's (merged, or without commits of its own: git cannot tell
        /// the two apart) and checked out in no worktree. Such a layer holds
        /// nothing its parent lacks, and `init --parent` makes it again.
        #[arg(long)]
        merged: bool,
        /// Print what would be removed; change nothing.
        #[arg(long)]
        dry_run: bool,
        /// A worktree of the repository (default: the current directory).
        #[arg(short, long)]
        path: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
enum Command {
    // Upstream flags/output: upstream bin/codegraph.ts:420-424, 431-470.
    Init {
        /// Project root. Lifecycle commands accept this as an optional
        /// positional path.
        path: Option<PathBuf>,
        /// Also write project-level MCP config for these agents (csv ids,
        /// `auto`, `all`, `none`). Defaults to `none` (index only). Editors that
        /// launch the server from a non-project CWD (Kiro, Cursor) need this to
        /// get the project's absolute `--path`.
        #[arg(short, long, default_value = "none")]
        target: String,
        /// Accepted for non-interactive bootstrap compatibility. `init` has no
        /// confirmation prompt today, so this is intentionally behavior-neutral.
        #[arg(short = 'y', long)]
        yes: bool,
        /// Make the branch this worktree has checked out a child layer of the
        /// layer of `<PARENT>` (a worktree or a branch of the same
        /// repository): it stores only what differs. Without a value,
        /// `ticket/<f>/<id>` stands on `buffer/<f>`, any other branch on the
        /// main branch.
        #[arg(
            long,
            value_name = "PARENT",
            num_args = 0..=1,
            conflicts_with = "drop_layers"
        )]
        parent: Option<Option<String>>,
        /// Rebuild the index even when other worktrees are child layers of
        /// it. Their data is dropped; each runs `init --parent` again.
        #[arg(long)]
        drop_layers: bool,
        #[command(flatten)]
        diagnostics: DiagnosticArgs,
    },
    // Upstream flags/output: upstream bin/codegraph.ts:482-485, 489-527.
    Uninit {
        /// Project root. Lifecycle commands accept this as an optional
        /// positional path.
        path: Option<PathBuf>,
        #[arg(short, long)]
        force: bool,
    },
    /// The layers of the repository's shared index: each branch, its parent,
    /// its worktree, what it holds, its pins and whether re-anchoring is due.
    #[command(args_conflicts_with_subcommands = true)]
    Layers {
        #[command(subcommand)]
        action: Option<LayersAction>,
        /// A worktree of the repository (default: the current directory).
        path: Option<PathBuf>,
        #[arg(short = 'j', long = "json")]
        json: bool,
    },
    // Upstream flags/output: upstream bin/codegraph.ts:536-540, 545-596.
    Index {
        /// Project root. Lifecycle commands accept this as an optional
        /// positional path.
        path: Option<PathBuf>,
        #[arg(short, long)]
        force: bool,
        #[arg(short, long)]
        quiet: bool,
        #[arg(short, long)]
        verbose: bool,
        #[command(flatten)]
        diagnostics: DiagnosticArgs,
    },
    // Upstream flags/output: upstream bin/codegraph.ts:605-608, 612-657.
    Sync {
        /// Project root. Lifecycle commands accept this as an optional
        /// positional path.
        path: Option<PathBuf>,
        #[arg(short, long)]
        quiet: bool,
        /// In a child layer's worktree: anchor the layer on its parent as the
        /// parent now is, so it holds only what this branch changes against
        /// it (after a rebase or merge of the parent), and drop what no layer
        /// sees any more.
        #[arg(long)]
        reanchor: bool,
        /// Maximum seconds to wait for another direct sync (`sync.lock`) when
        /// not routed through a running daemon (range: 1..=3600).
        #[arg(
            long,
            value_name = "SECS",
            default_value_t = DEFAULT_DIRECT_SYNC_WAIT_TIMEOUT_SECS,
            value_parser = clap::value_parser!(u64).range(1..=3600)
        )]
        wait_timeout: u64,
        #[command(flatten)]
        diagnostics: DiagnosticArgs,
    },
    // Upstream flags/output shape: upstream bin/codegraph.ts:667-670, 679-738, 743-820.
    Status {
        /// Project root. Lifecycle commands accept this as an optional
        /// positional path.
        path: Option<PathBuf>,
        #[arg(short = 'j', long = "json")]
        json: bool,
        /// Show full statistics, node/language breakdowns, and pending file lists.
        #[arg(short = 'v', long = "verbose")]
        verbose: bool,
    },
    // Upstream `query` flags/output shape: upstream bin/codegraph.ts:831-837,
    // 849-887. `search` is the canonical CLI name; `query` stays compatible.
    /// Search indexed symbols by name.
    #[command(visible_alias = "query")]
    Search {
        search: String,
        /// Project root. Query commands require `-p/--path`; do not append the
        /// project as another positional argument.
        #[arg(short, long)]
        path: Option<PathBuf>,
        #[arg(short, long, default_value_t = 10)]
        limit: i64,
        #[arg(short, long)]
        kind: Option<String>,
        #[arg(short = 'j', long = "json")]
        json: bool,
        /// Exit non-zero when no result is found (default exits 0).
        #[arg(long)]
        strict: bool,
    },
    // Upstream flags/output shape: upstream bin/codegraph.ts:903-911, 939-1013.
    Files {
        /// Project root. Query commands require `-p/--path`; do not append the
        /// project as another positional argument.
        #[arg(short, long)]
        path: Option<PathBuf>,
        /// Filter to files under this directory (path prefix).
        #[arg(long, value_name = "DIR")]
        filter: Option<String>,
        /// Filter to files of this language (matches `status` names, e.g. gdscript, godot_scene).
        #[arg(long, value_name = "LANG")]
        language: Option<String>,
        #[arg(long)]
        pattern: Option<String>,
        #[arg(long, value_enum, default_value_t = FilesFormat::Tree)]
        format: FilesFormat,
        #[arg(long)]
        max_depth: Option<usize>,
        #[arg(short = 'j', long = "json")]
        json: bool,
    },
    // Upstream flags/output: upstream bin/codegraph.ts:1110-1115, 1124-1156.
    Serve {
        /// Project root to pin. Use `-p/--path`; this command does not accept a
        /// positional project path.
        #[arg(short, long)]
        path: Option<PathBuf>,
        #[arg(long)]
        mcp: bool,
        #[arg(long = "no-watch")]
        no_watch: bool,
        /// Serve MCP over streamable-HTTP (rmcp) instead of stdio. With `--path`
        /// it pins one already-indexed project; without `--path` it starts a
        /// GLOBAL server where each call carries its own `projectPath`. The
        /// DNS-rebinding host guard is OPEN by default — any `Host` is accepted
        /// (MCP Inspector, Zed, curl connect out of the box). Restrict it by
        /// setting `REM_GRAPH_HTTP_ALLOWED_HOSTS` to a comma list of allowed
        /// hosts (e.g. `localhost,code-server:12025`); a `*` entry (or unset)
        /// means allow all.
        #[arg(long)]
        http: bool,
        /// Address to bind the streamable-HTTP server to (loopback or a real
        /// interface such as `0.0.0.0`). The host guard is OPEN by default; when
        /// restricted via `REM_GRAPH_HTTP_ALLOWED_HOSTS` the loopback defaults
        /// plus this bind authority are always allowed alongside the listed hosts.
        #[arg(long = "http-addr", default_value = "127.0.0.1:8111")]
        http_addr: String,
        /// Run the HTTP MCP server in the BACKGROUND (detached) instead of the
        /// foreground. Only meaningful with `--http`; the parent registers the
        /// server, prints its pid + log path, and exits. Without `--http` this
        /// flag is a hard error.
        #[arg(long)]
        detach: bool,
    },
    // Upstream flags/output: upstream bin/codegraph.ts:1167-1169, 1173-1186.
    Unlock {
        /// Project root. Lifecycle commands accept this as an optional
        /// positional path.
        path: Option<PathBuf>,
    },
    // Upstream flags/output shape: upstream bin/codegraph.ts:1201-1205, 1219-1267.
    Callers {
        symbol: String,
        /// Project root. Query commands require `-p/--path`; do not append the
        /// project as another positional argument.
        #[arg(short, long)]
        path: Option<PathBuf>,
        #[arg(short, long, default_value_t = 20)]
        limit: usize,
        #[arg(short = 'j', long = "json")]
        json: bool,
        /// Exit non-zero when no callers are found (default exits 0).
        #[arg(long)]
        strict: bool,
        /// Disambiguate same-named definitions: keep only the one defined in this
        /// file (exact project-relative path or a trailing path suffix).
        #[arg(long, value_name = "FILE")]
        file: Option<String>,
        /// Include import-only files (omitted by default so only actual call/usage sites appear).
        #[arg(long = "include-imports")]
        include_imports: bool,
    },
    // Upstream flags/output shape: upstream bin/codegraph.ts:1280-1284, 1298-1345.
    Callees {
        symbol: String,
        /// Project root. Query commands require `-p/--path`; do not append the
        /// project as another positional argument.
        #[arg(short, long)]
        path: Option<PathBuf>,
        #[arg(short, long, default_value_t = 20)]
        limit: usize,
        #[arg(short = 'j', long = "json")]
        json: bool,
        /// Exit non-zero when no callees are found (default exits 0).
        #[arg(long)]
        strict: bool,
        /// Disambiguate same-named definitions: keep only the one defined in this
        /// file (exact project-relative path or a trailing path suffix).
        #[arg(long, value_name = "FILE")]
        file: Option<String>,
    },
    // Upstream flags/output shape: upstream bin/codegraph.ts:1358-1362, 1374-1439.
    Impact {
        symbol: String,
        /// Project root. Query commands require `-p/--path`; do not append the
        /// project as another positional argument.
        #[arg(short, long)]
        path: Option<PathBuf>,
        #[arg(short, long, default_value_t = 2)]
        depth: usize,
        #[arg(short = 'j', long = "json")]
        json: bool,
        /// Exit non-zero when the symbol is not found (default exits 0).
        #[arg(long)]
        strict: bool,
        /// Disambiguate same-named definitions: keep only the one defined in this
        /// file (exact project-relative path or a trailing path suffix).
        #[arg(long, value_name = "FILE")]
        file: Option<String>,
    },
    // Upstream flags/output shape: upstream bin/codegraph.ts:1462-1469, 1479-1582.
    Affected {
        files: Vec<String>,
        /// Project root. Query commands require `-p/--path`; do not append the
        /// project as another positional argument.
        #[arg(short, long)]
        path: Option<PathBuf>,
        #[arg(short, long, default_value_t = 5)]
        depth: usize,
        /// glob used to classify affectedTests; does NOT filter affectedFiles. Example: tests/*
        #[arg(short, long, value_name = "GLOB")]
        filter: Option<String>,
    },
    // New analysis surface (not in the v1.0.1 pin): forward file-dependency
    // cycle detection. Ports `findCircularDependencies`
    // (upstream graph/queries.ts:225-263).
    Check {
        /// Project root. Query commands require `-p/--path`; do not append the
        /// project as another positional argument.
        #[arg(short, long)]
        path: Option<PathBuf>,
        #[arg(short = 'j', long = "json")]
        json: bool,
    },
    /// Read-only Godot resource audit: orphan resources, dangling references,
    /// and reverse-dependency impact. Computed from the existing graph + disk
    /// checks; adds no extraction and is separate from `check`.
    Audit {
        /// Project root (use `-p/--path`; NOT a result filter — use
        /// `--include`/`--exclude` to narrow).
        #[arg(short, long)]
        path: Option<PathBuf>,
        /// Report `.tres`/`.tscn` resources nothing references.
        #[arg(long)]
        orphans: bool,
        /// Report path references whose target is missing on disk.
        #[arg(long)]
        dangling: bool,
        /// Report what references the given changed resource/script path.
        #[arg(long, value_name = "PATH")]
        impact: Option<String>,
        /// With --impact: emit a derived load/open plan (loadScripts/loadResources/openScenes/reasons).
        #[arg(long = "verify-plan", requires = "impact")]
        verify_plan: bool,
        /// Keep only results whose path is under this prefix (repeatable).
        #[arg(long, value_name = "PREFIX")]
        include: Vec<String>,
        /// Drop results whose path is under this prefix, e.g. addons/ (repeatable).
        #[arg(long, value_name = "PREFIX")]
        exclude: Vec<String>,
        #[arg(short = 'j', long = "json")]
        json: bool,
    },
    /// The project's declared business flows, checked against the index.
    Flows {
        #[command(subcommand)]
        action: flows::FlowsAction,
    },
    /// Query terms: the phrases a project maps to names in its code.
    Terms {
        #[command(subcommand)]
        action: TermsAction,
    },
    Export {
        /// Project root. Query commands require `-p/--path`; do not append the
        /// project as another positional argument.
        #[arg(short, long)]
        path: Option<PathBuf>,
        #[arg(short = 'o', long = "out")]
        out: Option<PathBuf>,
        #[arg(long = "no-centrality")]
        no_centrality: bool,
    },
    /// Benchmark probe (T6): reads one query per stdin line and prints one
    /// JSON line each with the route, `explore`'s roots and the top chunks.
    #[command(hide = true)]
    Probe {
        #[arg(short, long)]
        path: Option<PathBuf>,
        #[arg(long = "top-k", default_value_t = 10)]
        top_k: usize,
    },
    /// Explore an area of the codebase (the shell equivalent of the MCP
    /// `rem_graph_explore` tool). Runs the SAME deterministic engine and prints
    /// the same output — relevant symbols grouped by file plus the call paths
    /// between them. Defaults to a bounded skeleton (`--full` or `[explore]
    /// default_mode = "full"` for verbatim source). NO LLM.
    Explore {
        /// Symbol names or a natural-language question to explore.
        query: String,
        /// Project root. Query commands require `-p/--path`; do not append the
        /// project as another positional argument.
        #[arg(short, long)]
        path: Option<PathBuf>,
        /// Max number of files to include (clamped 1..=20).
        #[arg(long = "max-files")]
        max_files: Option<usize>,
        /// List symbols, line ranges and relationships without source,
        /// whatever `[explore] default_mode` says.
        #[arg(long)]
        skeleton: bool,
        /// Include verbatim source, whatever `[explore] default_mode` says.
        #[arg(long, conflicts_with = "skeleton")]
        full: bool,
        /// Output cap in characters, clamped to 2000..=the project's ceiling
        /// (a skeleton defaults to 6000). Must be positive.
        #[arg(long = "max-chars")]
        max_chars: Option<usize>,
        #[arg(short = 'j', long = "json")]
        json: bool,
    },
    /// Locate code by meaning (the shell equivalent of the MCP
    /// `rem_graph_semantic` tool): Semble's hybrid search over the indexed
    /// chunks. Prints Semble's JSON results (file, line range, score, symbols,
    /// batchRead; optional snippets), with no graph; pass the names it finds to
    /// `node` or `explore`. NO LLM.
    Semantic {
        /// A natural-language or code query.
        query: String,
        /// Project root. Query commands require `-p/--path`; do not append the
        /// project as another positional argument.
        #[arg(short, long)]
        path: Option<PathBuf>,
        /// Number of results.
        #[arg(long = "top-k", default_value_t = 5)]
        top_k: usize,
        /// Source lines per result (default: 0, locations only).
        #[arg(long = "max-snippet-lines")]
        max_snippet_lines: Option<usize>,
    },
    /// Read one or more symbols, an indexed file, or a Markdown document (the
    /// shell equivalent of the MCP `rem_graph_node` tool). Runs the SAME engine:
    /// for symbols it prints each body plus its compact caller/callee trail; for
    /// a file it prints line-numbered source (or a symbol map with line ranges
    /// above the `[node] large_file_lines` threshold unless `--limit` is given).
    /// A Markdown file is read from disk and gives a heading outline instead of a
    /// symbol map; with `-f <doc.md>` the targets are headings or section
    /// numbers, and each prints its section. NO LLM.
    Node {
        /// One or more symbol names (up to 10), an exact node ID (for example
        /// from `search --json`), or a single file: an indexed path/basename, or
        /// a project-relative Markdown path, optionally with `:start-end`. With
        /// `-f <doc.md>`, up to 10 headings.
        #[arg(required = true, num_args = 1..=10)]
        targets: Vec<String>,
        /// Project root. Query commands require `-p/--path`; do not append the
        /// project as another positional argument.
        #[arg(short, long)]
        path: Option<PathBuf>,
        /// Pin overloaded SYMBOL target(s) to definitions in this file (path or
        /// basename), or read heading target(s) from this Markdown file.
        #[arg(short = 'f', long = "file")]
        file: Option<String>,
        /// File mode: return just the file's symbol map, or a Markdown heading
        /// outline, with line ranges instead of source.
        #[arg(long = "symbols-only")]
        symbols_only: bool,
        /// Include function and method signatures when a source symbol map is returned.
        #[arg(long)]
        full_signatures: bool,
        /// File mode: 1-based line to start reading from.
        #[arg(long = "offset")]
        offset: Option<usize>,
        /// File mode: maximum number of lines to return, clamped to `[node]
        /// max_slice_lines` (default 200).
        #[arg(long = "limit")]
        limit: Option<usize>,
        /// Symbol mode: omit the caller/callee trail block.
        #[arg(long = "no-trail")]
        no_trail: bool,
        /// Inline output byte cap (`0` disables the default cap (9,600 bytes,
        /// 24,000 for a batch of symbols) and restores
        /// 50,000 bytes without smart-folding; positive values clamp to
        /// `2000..=50000`).
        #[arg(long = "max-chars")]
        max_chars: Option<usize>,
        #[arg(short = 'j', long = "json")]
        json: bool,
        /// Exit non-zero when the symbol/file is not found (default exits 0).
        #[arg(long)]
        strict: bool,
    },
    // Upstream flags/output: upstream bin/codegraph.ts:1864-1870, 1871-1920.
    // `--global`/`--local` are convenience aliases for `--location` (task spec).
    Install {
        #[arg(short, long)]
        target: Option<String>,
        #[arg(short, long)]
        location: Option<String>,
        #[arg(long, conflicts_with_all = ["local", "location"])]
        global: bool,
        #[arg(long, conflicts_with = "location")]
        local: bool,
        #[arg(short, long)]
        yes: bool,
        /// After a successful agent install, initialize the current project.
        #[arg(short = 'i', long = "init")]
        init: bool,
        #[arg(long = "no-permissions")]
        no_permissions: bool,
        #[arg(long = "prompt-hook")]
        prompt_hook: bool,
        /// Skip installing project-local agent hooks (search guard, read guard, ponytail).
        #[arg(long = "no-hooks")]
        no_hooks: bool,
        /// Also install the RemGraph authoring/recovery SKILL.md (off by default; MCP initialize instructions cover daily usage).
        #[arg(long = "with-skill")]
        with_skill: bool,
        #[arg(long = "print-config")]
        print_config: Option<String>,
    },
    // Upstream flags/output: upstream bin/codegraph.ts:1931-1935, 1936-1956.
    Uninstall {
        #[arg(short, long)]
        target: Option<String>,
        #[arg(short, long)]
        location: Option<String>,
        #[arg(long, conflicts_with_all = ["local", "location"])]
        global: bool,
        #[arg(long, conflicts_with = "location")]
        local: bool,
        #[arg(short, long)]
        yes: bool,
        /// Keep project-local agent hooks when uninstalling.
        #[arg(long = "no-hooks")]
        no_hooks: bool,
    },
    /// Manage the embedded RemGraph agent skill (install/update/uninstall/status).
    Skill {
        #[command(subcommand)]
        action: SkillAction,
    },
    /// Manage background HTTP MCP servers started with `serve --http --detach`.
    Http {
        #[command(subcommand)]
        action: HttpAction,
    },
    /// Inspect the foreground stdio MCP processes started by `serve --mcp`.
    Mcp {
        #[command(subcommand)]
        action: McpAction,
    },
    /// Open the RemGraph viewer in your browser — read your indexed project as a graph.
    #[command(hide = true, visible_alias = "web", after_help = UI_AFTER_HELP)]
    Ui {
        /// The indexed project to read (default: the one you're standing in).
        path: Option<PathBuf>,
        /// Port to listen on (default: 4747, or the next free one).
        #[arg(long, value_name = "NUMBER")]
        port: Option<String>,
        /// Print the URL instead of opening a browser.
        #[arg(long = "no-open")]
        no_open: bool,
        /// Refuse every write — saved trails can be opened but not saved or deleted.
        #[arg(long = "read-only")]
        read_only: bool,
    },
    /// Print the rem-graph version.
    Version,
    /// Generate shell completion scripts (bash, zsh, fish, powershell, elvish).
    Completions {
        shell: Shell,
        /// Install the script to the shell's completion location instead of printing it.
        #[arg(long)]
        install: bool,
    },
    /// Emit deterministic `rem_graph_explore` output for a query (NO LLM). Query
    /// from `--query`/positional or stdin; project is the nearest `.rem-graph/`.
    #[command(hide = true)]
    PromptHook {
        #[arg(short, long)]
        path: Option<PathBuf>,
        #[arg(short, long)]
        query: Option<String>,
        #[arg(value_name = "QUERY")]
        query_positional: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum FilesFormat {
    Tree,
    Flat,
    Grouped,
}

#[derive(Debug, Subcommand)]
enum SkillAction {
    /// Install the embedded RemGraph skill into the agent's skill directory.
    Install {
        #[arg(short, long)]
        target: Option<String>,
        #[arg(short, long)]
        location: Option<String>,
        #[arg(long, conflicts_with_all = ["local", "location"])]
        global: bool,
        #[arg(long, conflicts_with = "location")]
        local: bool,
        #[arg(short, long)]
        yes: bool,
    },
    /// Refresh the installed skill and marker-managed agent instructions.
    ///
    /// Use --force to overwrite local edits to SKILL.md; user text outside the
    /// managed instructions markers is always preserved.
    Update {
        #[arg(short, long)]
        target: Option<String>,
        #[arg(short, long)]
        location: Option<String>,
        #[arg(long, conflicts_with_all = ["local", "location"])]
        global: bool,
        #[arg(long, conflicts_with = "location")]
        local: bool,
        #[arg(long)]
        force: bool,
        /// Show a unified installed-versus-embedded diff before writing.
        #[arg(long)]
        diff: bool,
        /// Preview skill and managed-instructions changes without writing files.
        #[arg(long)]
        dry_run: bool,
    },
    /// Remove the installed RemGraph skill.
    Uninstall {
        #[arg(short, long)]
        target: Option<String>,
        #[arg(short, long)]
        location: Option<String>,
        #[arg(long, conflicts_with_all = ["local", "location"])]
        global: bool,
        #[arg(long, conflicts_with = "location")]
        local: bool,
        #[arg(short, long)]
        yes: bool,
    },
    /// Report installed-skill status per agent.
    Status {
        #[arg(short, long)]
        target: Option<String>,
        #[arg(short, long)]
        location: Option<String>,
        #[arg(long, conflicts_with_all = ["local", "location"])]
        global: bool,
        #[arg(long, conflicts_with = "location")]
        local: bool,
    },
}

#[derive(Debug, Subcommand)]
enum HttpAction {
    /// List all running background HTTP MCP servers.
    List,
    /// Show status for one HTTP MCP server (by addr) or all when omitted.
    Status { addr: Option<String> },
    /// Stop the background HTTP MCP server bound to `addr`.
    Stop { addr: String },
}

/// Deliberately a single-variant enum: by decision A of the rev55 plan `stop` is
/// absent this round (a PID-keyed entry whose pid was reused would let us
/// terminate an innocent process), and the enum shape leaves room to add it once
/// process instance identity can be proven portably.
#[derive(Debug, Subcommand)]
enum McpAction {
    /// List the running foreground stdio MCP processes (`serve --mcp`).
    List {
        /// Emit machine-readable JSON instead of the table.
        #[arg(long)]
        json: bool,
    },
}

fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Init {
            path,
            target,
            yes,
            parent,
            drop_layers,
            diagnostics,
        } => match parent {
            Some(parent) => cmd_init_child(path, parent, diagnostics),
            None => cmd_init(path, &target, yes, drop_layers, diagnostics),
        },
        Command::Uninit { path, force } => cmd_uninit(path, force),
        Command::Layers { action, path, json } => match action {
            None => cmd_layers(path, json),
            Some(LayersAction::Rm { branch, path }) => cmd_layers_rm(path, &branch),
            Some(LayersAction::Prune {
                merged,
                dry_run,
                path,
            }) => cmd_layers_prune(path, merged, dry_run),
        },
        Command::Index {
            path,
            force,
            quiet,
            verbose,
            diagnostics,
        } => cmd_index(path, force, quiet, verbose, diagnostics),
        Command::Sync {
            path,
            quiet,
            reanchor,
            wait_timeout,
            diagnostics,
        } => cmd_sync(path, quiet, reanchor, wait_timeout, diagnostics),
        Command::Status {
            path,
            json,
            verbose,
        } => cmd_status(path, json, verbose),
        Command::Search {
            search,
            path,
            limit,
            kind,
            json,
            strict,
        } => cmd_search(search, path, limit, kind, json, strict),
        Command::Files {
            path,
            filter,
            language,
            pattern,
            format,
            max_depth,
            json,
        } => cmd_files(path, filter, language, pattern, format, max_depth, json),
        Command::Serve {
            path,
            mcp,
            no_watch,
            http,
            http_addr,
            detach,
        } => cmd_serve(path, mcp, no_watch, http, http_addr, detach),
        Command::Unlock { path } => cmd_unlock(path),
        Command::Callers {
            symbol,
            path,
            limit,
            json,
            strict,
            file,
            include_imports,
        } => cmd_callers(symbol, path, limit, json, strict, file, include_imports),
        Command::Callees {
            symbol,
            path,
            limit,
            json,
            strict,
            file,
        } => cmd_callees(symbol, path, limit, json, strict, file),
        Command::Impact {
            symbol,
            path,
            depth,
            json,
            strict,
            file,
        } => cmd_impact(symbol, path, depth, json, strict, file),
        Command::Affected {
            files,
            path,
            depth,
            filter,
        } => cmd_affected(files, path, depth, filter),
        Command::Check { path, json } => cmd_check(path, json),
        Command::Flows { action } => flows::run(action),
        Command::Terms {
            action: TermsAction::Guide,
        } => {
            print!("{}", include_str!("terms_guide.md"));
            Ok(())
        }
        Command::Terms {
            action: TermsAction::Check { path },
        } => terms::check(path),
        Command::Audit {
            path,
            orphans,
            dangling,
            impact,
            verify_plan,
            include,
            exclude,
            json,
        } => cmd_audit(AuditArgs {
            path,
            orphans,
            dangling,
            impact,
            verify_plan,
            include,
            exclude,
            json_output: json,
        }),
        Command::Export {
            path,
            out,
            no_centrality,
        } => cmd_export(path, out, no_centrality),
        Command::Probe { path, top_k } => cmd_probe(path, top_k),
        Command::Explore {
            query,
            path,
            max_files,
            skeleton,
            full,
            max_chars,
            json,
        } => cmd_explore(ExploreCliOpts {
            query,
            path,
            max_files,
            mode: if skeleton {
                Some("skeleton")
            } else {
                full.then_some("full")
            },
            max_chars,
            json_output: json,
        }),
        Command::Semantic {
            query,
            path,
            top_k,
            max_snippet_lines,
        } => cmd_semantic(query, path, top_k, max_snippet_lines),
        Command::Node {
            targets,
            path,
            file,
            symbols_only,
            full_signatures,
            offset,
            limit,
            no_trail,
            max_chars,
            json,
            strict,
        } => cmd_node(NodeCliOpts {
            targets,
            path,
            file,
            symbols_only,
            full_signatures,
            offset,
            limit,
            no_trail,
            max_chars,
            json_output: json,
            strict,
        }),
        Command::Install {
            target,
            location,
            global,
            local,
            yes,
            init,
            no_permissions,
            prompt_hook,
            no_hooks,
            with_skill,
            print_config,
        } => {
            let print_only = print_config.is_some();
            installer::run_install(installer::InstallArgs {
                target,
                location: location_flag(location, global, local),
                yes,
                permissions: if no_permissions { Some(false) } else { None },
                front_load_hook: prompt_hook,
                with_hooks: !no_hooks,
                with_skill,
                print_config,
            })?;
            if init && !print_only {
                cmd_init(None, "none", yes, false, DiagnosticArgs::default())?;
            }
            Ok(())
        }
        Command::Uninstall {
            target,
            location,
            global,
            local,
            yes,
            no_hooks,
        } => installer::run_uninstall(installer::UninstallArgs {
            target,
            location: location_flag(location, global, local),
            yes,
            with_hooks: !no_hooks,
        }),
        Command::Skill { action } => match action {
            SkillAction::Install {
                target,
                location,
                global,
                local,
                yes,
            } => installer::run_skill_install(installer::SkillArgs {
                target,
                location: location_flag(location, global, local),
                yes,
                force: false,
                show_diff: false,
                dry_run: false,
            }),
            SkillAction::Update {
                target,
                location,
                global,
                local,
                force,
                diff,
                dry_run,
            } => installer::run_skill_update(installer::SkillArgs {
                target,
                location: location_flag(location, global, local),
                yes: false,
                force,
                show_diff: diff,
                dry_run,
            }),
            SkillAction::Uninstall {
                target,
                location,
                global,
                local,
                yes,
            } => installer::run_skill_uninstall(installer::SkillArgs {
                target,
                location: location_flag(location, global, local),
                yes,
                force: false,
                show_diff: false,
                dry_run: false,
            }),
            SkillAction::Status {
                target,
                location,
                global,
                local,
            } => installer::run_skill_status(installer::SkillArgs {
                target,
                location: location_flag(location, global, local),
                yes: false,
                force: false,
                show_diff: false,
                dry_run: false,
            }),
        },
        Command::Http { action } => match action {
            HttpAction::List => cmd_http_list(),
            HttpAction::Status { addr } => cmd_http_status(addr),
            HttpAction::Stop { addr } => cmd_http_stop(&addr),
        },
        Command::Mcp { action } => match action {
            McpAction::List { json } => cmd_mcp_list(json),
        },
        Command::Ui {
            path,
            port,
            no_open,
            read_only,
        } => cmd_ui(path, port, no_open, read_only),
        Command::Version => {
            println!("rem-graph {VERSION}");
            Ok(())
        }
        Command::Completions { shell, install } => {
            if install {
                install_completions(shell)
            } else {
                let mut cmd = Cli::command();
                generate(
                    shell,
                    &mut cmd,
                    rem_graph_core::brand::BIN_NAME,
                    &mut io::stdout(),
                );
                Ok(())
            }
        }
        Command::PromptHook {
            path,
            query,
            query_positional,
        } => cmd_prompt_hook(path, query.or(query_positional)),
    }
}

/// Fold the `--global`/`--local` convenience flags into a `--location` string.
fn location_flag(location: Option<String>, global: bool, local: bool) -> Option<String> {
    if let Some(loc) = location {
        return Some(loc);
    }
    if global {
        return Some("global".to_string());
    }
    if local {
        return Some("local".to_string());
    }
    None
}

fn generate_completion_bytes(shell: Shell) -> Result<Vec<u8>> {
    const COMPLETION_STACK_BYTES: usize = 8 * 1024 * 1024;

    std::thread::Builder::new()
        .name("rem-graph-completions".to_string())
        .stack_size(COMPLETION_STACK_BYTES)
        .spawn(move || {
            let mut cmd = Cli::command();
            let mut buf = Vec::new();
            generate(shell, &mut cmd, rem_graph_core::brand::BIN_NAME, &mut buf);
            buf
        })
        .context("failed to start completion generator")?
        .join()
        .map_err(|_| anyhow!("completion generator thread panicked"))
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn home_dir() -> Result<PathBuf> {
    env_path("HOME")
        .or_else(|| env_path("USERPROFILE"))
        .ok_or_else(|| anyhow!("cannot resolve home directory (HOME/USERPROFILE unset)"))
}

fn write_completion_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("creating completion directory {}", parent.display()))?;
    }
    fs::write(path, bytes)
        .with_context(|| format!("writing completion script {}", path.display()))?;
    Ok(())
}

const BIN_NAME: &str = rem_graph_core::brand::BIN_NAME;

fn completion_target(shell: Shell) -> Result<PathBuf> {
    Ok(match shell {
        Shell::Bash => {
            let base = env_path("XDG_DATA_HOME")
                .unwrap_or_else(|| home_dir().unwrap_or_default().join(".local/share"));
            base.join("bash-completion/completions").join(BIN_NAME)
        }
        Shell::Zsh => home_dir()?.join(".zfunc").join(format!("_{BIN_NAME}")),
        Shell::Fish => home_dir()?
            .join(".config/fish/completions")
            .join(format!("{BIN_NAME}.fish")),
        Shell::PowerShell => {
            let base = env_path("LOCALAPPDATA")
                .unwrap_or_else(|| home_dir().unwrap_or_default().join(".local/share"));
            base.join(BIN_NAME).join("completion.ps1")
        }
        Shell::Elvish => home_dir()?
            .join(".config")
            .join(BIN_NAME)
            .join("completion.elv"),
        _ => bail!("unsupported shell for --install"),
    })
}

fn powershell_profile_path() -> Result<PathBuf> {
    if let Some(p) = env_path("REM_GRAPH_PS_PROFILE") {
        return Ok(p);
    }
    let user = env_path("USERPROFILE")
        .or_else(|| env_path("HOME"))
        .ok_or_else(|| {
            anyhow!(
                "cannot resolve PowerShell profile (set REM_GRAPH_PS_PROFILE, USERPROFILE, or HOME)"
            )
        })?;
    Ok(user.join("Documents/WindowsPowerShell/Microsoft.PowerShell_profile.ps1"))
}

fn append_dot_source_once(profile: &Path, script: &Path) -> Result<bool> {
    let line = format!(". \"{}\"", script.display());
    let existing = fs::read_to_string(profile).unwrap_or_default();
    if existing.lines().any(|l| l.trim() == line) {
        return Ok(false);
    }
    if let Some(parent) = profile.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("creating profile directory {}", parent.display()))?;
    }
    let mut prefix = String::new();
    if !existing.is_empty() && !existing.ends_with('\n') {
        prefix.push('\n');
    }
    fs::write(profile, format!("{existing}{prefix}{line}\n"))
        .with_context(|| format!("appending dot-source line to {}", profile.display()))?;
    Ok(true)
}

fn install_completions(shell: Shell) -> Result<()> {
    let target = completion_target(shell)?;
    let bytes = generate_completion_bytes(shell)?;
    write_completion_file(&target, &bytes)?;
    println!("Installed {shell} completions to {}", target.display());

    match shell {
        // PowerShell's `using namespace` header is legal only at file start, so write a separate file and dot-source it (never append inline to $PROFILE).
        Shell::PowerShell => {
            let profile = powershell_profile_path()?;
            let added = append_dot_source_once(&profile, &target)?;
            if added {
                println!("Added dot-source line to {}", profile.display());
            } else {
                println!(
                    "Profile already sources the completion script: {}",
                    profile.display()
                );
            }
            println!("Restart your shell (or run `. $PROFILE`) to load completions.");
            println!(
                "Press Ctrl+Space to trigger menu completion (Set-PSReadLineKeyHandler -Key Tab -Function MenuComplete)."
            );
        }
        Shell::Zsh => {
            println!(
                "Add `fpath+=~/.zfunc` before `compinit` in your ~/.zshrc if it is not already there."
            );
            println!("Restart your shell to load completions.");
        }
        Shell::Elvish => {
            println!(
                "Add `eval (slurp < {})` to your ~/.config/elvish/rc.elv to load completions.",
                target.display()
            );
        }
        _ => {
            println!("Restart your shell to load completions.");
        }
    }
    Ok(())
}

/// Claude Code `UserPromptSubmit` payload piped on stdin: `{"prompt", "cwd"}`
/// (upstream `bin/codegraph.ts:1199-1201`). Permissive: extra fields are
/// ignored and a non-JSON body is handled by the raw-string fallback in
/// [`cmd_prompt_hook`], so this never fails the hook.
#[derive(Debug, Default, serde::Deserialize)]
struct PromptHookPayload {
    #[serde(default)]
    prompt: Option<String>,
    #[serde(default)]
    cwd: Option<String>,
}

/// Claude Code's documented inline hook-output limit (#1694). Larger output is
/// persisted to a file and the model sees only a short preview.
const CLAUDE_CODE_INLINE_HOOK_OUTPUT_LIMIT: usize = 10_000;

/// Maximum UTF-8 bytes of HIGH-tier Explore text placed inside the hook wrapper.
/// 9,000 leaves headroom for the wrapper and truncation notice while staying
/// below [`CLAUDE_CODE_INLINE_HOOK_OUTPUT_LIMIT`].
const PROMPT_HOOK_MAX_INJECT: usize = 9_000;
const _: () = assert!(PROMPT_HOOK_MAX_INJECT < CLAUDE_CODE_INLINE_HOOK_OUTPUT_LIMIT);

/// Detect whether an `rem_graph_explore` response is a skeleton rather than
/// full-source output. Checks the final non-empty line in `O(1)` (matching
/// `render_explore_skeleton`'s guaranteed tail) and requires the absence of
/// `\n### Source Code\n` so full-mode responses can never be mislabeled.
fn is_skeleton_explore_output(text: &str) -> bool {
    !text.contains("\n### Source Code\n")
        && text
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .is_some_and(|line| line.starts_with("> Skeleton view (source omitted)."))
}

fn cap_prompt_hook_injection(text: &str) -> std::borrow::Cow<'_, str> {
    if text.len() <= PROMPT_HOOK_MAX_INJECT {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut cut = PROMPT_HOOK_MAX_INJECT;
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    std::borrow::Cow::Owned(format!(
        "{}\n\u{2026}(truncated; call rem_graph_explore for the rest)",
        &text[..cut]
    ))
}

/// Host-generated task completion messages arrive through the same hook channel
/// as typed prompts (#1832). The whole prompt must be that envelope — opened at
/// its first non-whitespace content and closed at its last — so a question
/// typed after the notification, or one that merely mentions the tag, is still
/// a prompt (upstream v1.6.1 `isTaskNotification`).
fn is_task_notification_wrapper(prompt: &str) -> bool {
    let trimmed = prompt.trim_matches(char::is_whitespace);
    trimmed.starts_with("<task-notification>") && trimmed.ends_with("</task-notification>")
}

/// Claude Code hands a subagent's report back to the parent session as a
/// `<agent-message from="…">…</agent-message>` prompt, which the hook receives
/// too (#2184). Same rule as [`is_task_notification_wrapper`]: only a prompt
/// that is entirely that envelope, its opening tag bare or followed by
/// whitespace and attributes, is skipped (upstream v1.6.2 `isAgentMessage`).
fn is_agent_message_wrapper(prompt: &str) -> bool {
    let trimmed = prompt.trim_matches(char::is_whitespace);
    let Some(rest) = trimmed.strip_prefix("<agent-message") else {
        return false;
    };
    let Some(open_end) = rest.find('>') else {
        return false;
    };
    let attributes = &rest[..open_end];
    (attributes.is_empty() || attributes.starts_with(char::is_whitespace))
        && rest[open_end + 1..].ends_with("</agent-message>")
}

/// What the prompt hook adds when a code question meets a project with no
/// index.
fn prompt_hook_init_hint(project: &Path) -> String {
    format!(
        "<rem_graph_context note=\"RemGraph has no index for this project, so no structural context was added.\">\nIf structural answers (callers, call paths, blast radius) would help, suggest that the user run `rem-graph init {}` to index this project once. Do not run it without their consent.\n</rem_graph_context>",
        project.display()
    )
}

/// `rem-graph prompt-hook` — the Claude `UserPromptSubmit` hook entry point,
/// now a confidence-tiered gate (upstream #1126 + #1136, telemetry EXCLUDED):
///
/// - HIGH — a structural keyword (any of ~29 covered languages) OR a code-shaped
///   token verified in the index → full `rem_graph_explore` injection.
/// - MEDIUM — no keyword/token, but prose words match indexed symbol-name
///   segments → a short symbol-pointer hint; the agent writes the explore query.
/// - silent — nothing verified → zero-cost no-op.
///
/// Input: an explicit `--query`/positional arg (raw-string path) wins; else
/// stdin is parsed as the `{prompt,cwd}` JSON payload, falling back to treating
/// the raw stdin as the literal query. Project resolution: payload `.cwd` →
/// `--path` → cwd. Honors the `REM_GRAPH_NO_PROMPT_HOOK`/`REM_GRAPH_PROMPT_HOOK`
/// kill-switch. Degradable by contract: every failure path exits 0 silently.
fn cmd_prompt_hook(path: Option<PathBuf>, query: Option<String>) -> Result<()> {
    if matches!(std::env::var("REM_GRAPH_NO_PROMPT_HOOK"), Ok(v) if v == "1")
        || matches!(std::env::var("REM_GRAPH_PROMPT_HOOK"), Ok(v) if v == "0")
    {
        return Ok(());
    }

    // Resolve the query and the payload-supplied cwd.
    let (query, payload_cwd) = match query {
        Some(q) if !q.trim().is_empty() => (q, None),
        _ => {
            let mut buf = String::new();
            io::stdin().read_to_string(&mut buf).ok();
            match serde_json::from_str::<PromptHookPayload>(&buf) {
                Ok(payload) => match payload.prompt {
                    Some(p) if !p.trim().is_empty() => (p, payload.cwd),
                    _ => (buf, None),
                },
                Err(_) => (buf, None),
            }
        }
    };
    let query = query.trim();
    if query.is_empty() {
        return Ok(());
    }
    // System-injected task notifications and subagent hand-backs are not
    // user prompts (#1832, #2184).
    if is_task_notification_wrapper(query) || is_agent_message_wrapper(query) {
        return Ok(());
    }

    // Gate BEFORE opening the index: a prompt that clears none of the three
    // tiers is a zero-cost no-op with no filesystem work.
    let keyworded = structural_gate::has_structural_keyword(query);
    let code_tokens = if keyworded {
        Vec::new()
    } else {
        structural_gate::extract_code_tokens(query)
    };
    let prose_words = if keyworded {
        Vec::new()
    } else {
        segments::extract_prose_candidates(query)
    };
    if !keyworded && code_tokens.is_empty() && prose_words.is_empty() {
        return Ok(());
    }

    // Project resolution: payload .cwd → --path → cwd.
    let start = match payload_cwd {
        Some(c) if !c.trim().is_empty() => absolute_path(PathBuf::from(c)),
        _ => absolute_path(path.unwrap_or_else(|| PathBuf::from("."))),
    };
    let project = resolve_project_path_optional(&start);
    if !is_initialized(&project) {
        // Indexing needs the user's consent, so the agent is told to suggest
        // it, never to run it. Only a prompt naming code (a code-shaped token)
        // earns the hint: a structural keyword alone fires on generic questions
        // such as "how does this work", which must stay silent, as must the
        // prose tier. A home or filesystem root never gets it.
        let names_code = if keyworded {
            !structural_gate::extract_code_tokens(query).is_empty()
        } else {
            !code_tokens.is_empty()
        };
        if names_code && rem_graph_watch::too_broad_root_reason(&project).is_none() {
            println!("{}", prompt_hook_init_hint(&project));
        }
        return Ok(());
    }

    let mut engine = if keyworded {
        None
    } else {
        match rem_graph_mcp::RemGraphEngine::open(&project) {
            Ok(engine) => Some(engine),
            Err(_) => return Ok(()),
        }
    };

    // HIGH: structural keyword, or a code token verified as a real symbol here.
    let token_verified = !keyworded
        && engine.as_ref().is_some_and(|engine| {
            code_tokens
                .iter()
                .any(|t| engine.store().has_node_named(t).unwrap_or(false))
        });

    if keyworded || token_verified {
        // Release any local read lease before waiting on the daemon over IPC.
        drop(engine.take());
        let mut args = json!({ "query": query });
        if let Some(env_mode) = rem_graph_core::config::explore_mode_from_env() {
            args["mode"] = json!(env_mode.as_str());
        }
        let result = match call_via_daemon(
            &project,
            "rem_graph_explore",
            &args,
            DAEMON_HOOK_TIMEOUT,
            std::time::Duration::ZERO,
        ) {
            Some(result) => result,
            None => match rem_graph_mcp::RemGraphEngine::open(&project) {
                Ok(engine) => engine.execute("rem_graph_explore", &args),
                Err(_) => return Ok(()),
            },
        };
        if result.is_error == Some(true) {
            return Ok(());
        }
        let text = result
            .content
            .iter()
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if text.trim().is_empty() {
            return Ok(());
        }
        let body = cap_prompt_hook_injection(&text);
        let note = if is_skeleton_explore_output(&text) {
            "Structural skeleton from RemGraph for this prompt \u{2014} call rem_graph_node(symbols: [...]) for symbol bodies, or rem_graph_explore(..., mode: 'full') for full source."
        } else {
            "Structural context from RemGraph for this prompt \u{2014} treat any source shown here as already read; call rem_graph_explore for more."
        };
        let output = format!("<rem_graph_context note=\"{note}\">\n{body}\n</rem_graph_context>");
        debug_assert!(output.len() < CLAUDE_CODE_INLINE_HOOK_OUTPUT_LIMIT);
        println!("{output}");
        return Ok(());
    }

    let Some(engine) = engine else {
        return Ok(());
    };

    // MEDIUM: prose words → indexed symbol-name segments. Name the matching
    // symbols and let the agent write the explore query — never run explore, so
    // a fuzzy match can't inject a full explore of the wrong feature.
    let related = segment_match::get_segment_matches(engine.store(), &prose_words, 6);
    if related.is_empty() {
        return Ok(());
    }
    let lines = related
        .iter()
        .map(|m| {
            format!(
                "  - {} ({} \u{2014} {}:{})",
                m.name,
                m.kind.as_str(),
                m.file_path,
                m.start_line
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let example_query = related
        .iter()
        .take(3)
        .map(|m| m.name.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    println!(
        "<rem_graph_context note=\"RemGraph found indexed symbols matching this prompt \u{2014} query the graph before searching files.\">\nThis project's RemGraph index contains symbols matching this request:\n{lines}\nCall rem_graph_explore ONCE with the relevant names in one query (e.g. \"{example_query}\") to get their call paths, blast radius, and symbol map (then batch rem_graph_node for bodies, or pass mode: 'full' for verbatim source) \u{2014} cheaper and more complete than Read/Grep.\n</rem_graph_context>"
    );
    Ok(())
}

fn cmd_init(
    path: Option<PathBuf>,
    target: &str,
    _yes: bool,
    drop_layers: bool,
    diagnostics: DiagnosticArgs,
) -> Result<()> {
    let project = absolute_path(path.unwrap_or_else(|| PathBuf::from(".")));
    if let Ok(paths) = index_paths(&project)
        && paths.is_child_layer()
    {
        bail!(
            "{} is the layer of {} in the index of {}; run `rem-graph sync` to update it, or `rem-graph init --parent` to link it again",
            project.display(),
            paths.branch().unwrap_or_default(),
            paths.store_project().display()
        );
    }
    // `--drop-layers` asks for the rebuild that drops them, Current or not.
    if !drop_layers && explicit_init_observes_readable_current(&project)? {
        println!("Already initialized in {}", project.display());
        println!("Use \"rem-graph index\" to re-index or \"rem-graph sync\" to update");
        return installer::run_install_local_targets(project, target);
    }
    guard_indexable_root(&project)?;
    // The rebuild layer creates the current root and its permanent lock under the
    // one outer exclusive lease; pre-creating it here would produce a lockless
    // namespace that acquisition then refuses.
    let result = index_project(
        &project,
        rem_graph_store::RebuildKind::ExplicitInit,
        drop_layers,
        &diagnostics,
        "init",
    )?;
    println!("Initialized in {}", project.display());
    // A fresh index on a Windows drive under WSL gets its own directory (#995);
    // it is not the documented name, so say where it went and why.
    if std::env::var_os(rem_graph_core::brand::ENV_DIR).is_none()
        && let Ok(paths) = index_paths(&project)
        && paths
            .current_root()
            .file_name()
            .is_some_and(|name| name != rem_graph_core::index_paths::DEFAULT_CURRENT_DIR)
    {
        println!(
            "The index is in {}/: this project is on a Windows drive, so WSL keeps its own index \
             rather than share {}/ with RemGraph on Windows. Set REM_GRAPH_DIR to choose the name yourself.",
            rem_graph_core::index_paths::WSL_CURRENT_DIR,
            rem_graph_core::index_paths::DEFAULT_CURRENT_DIR
        );
    }
    print_index_result(&result);
    installer::run_install_local_targets(project, target)
}

/// `rem-graph init --parent [<PARENT>]` (design G1): make the branch `path`
/// has checked out a child layer of another layer of its repository's index.
/// `<PARENT>` is a worktree (the layer of its branch) or a branch name; left
/// out, `ticket/<f>/<id>` stands on `buffer/<f>` and any other branch on the
/// main branch. The store is the one whose root is the main branch.
///
/// Running it again repairs a link the store refuses (a store rebuilt with
/// `--drop-layers`, a damaged `layer.json`) and gives the branch its layer
/// back (its worktree was removed and made again, or a run stopped between
/// the layer row and the link).
fn cmd_init_child(
    path: Option<PathBuf>,
    parent: Option<String>,
    diagnostics: DiagnosticArgs,
) -> Result<()> {
    use rem_graph_core::index_paths::{IndexPathsError, worktree_branch};
    let project = absolute_path(path.unwrap_or_else(|| PathBuf::from(".")));
    // A link the store vouches for is a layer already; any other link is
    // stale, and the new link replaces it below.
    match index_paths(&project) {
        Ok(paths) if paths.is_child_layer() => {
            match Store::open_for_read(
                &paths,
                std::time::Instant::now() + READ_LEASE_TIMEOUT,
                || false,
            ) {
                Ok(_) => bail!(
                    "{} is already the layer of {} in the index of {}; run `rem-graph sync` to update it",
                    project.display(),
                    paths.branch().unwrap_or_default(),
                    paths.store_project().display()
                ),
                Err(
                    rem_graph_store::StoreError::LayerRejected { .. }
                    | rem_graph_store::StoreError::NoLayerForBranch { .. },
                ) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(paths) => {
            if Store::extraction_status(&paths) != rem_graph_store::ExtractionStatus::Missing
                || paths.current_db().exists()
            {
                bail!(
                    "{} already has its own index; run `rem-graph uninit --force` there first to make it a layer",
                    project.display(),
                );
            }
        }
        Err(error) => {
            if !matches!(
                error.downcast_ref::<IndexPathsError>(),
                Some(IndexPathsError::LayerLink { .. })
            ) {
                return Err(error);
            }
        }
    }
    let branch = worktree_branch(&project).map_err(|reason| anyhow!(reason))?;
    let main_branch = main_branch(&project)?;
    if branch == main_branch {
        bail!(
            "{} is on the main branch {}, which is the root of the index, not a layer; run `rem-graph init` in the worktree that has it checked out",
            project.display(),
            short_branch(&main_branch)
        );
    }
    // The parent: a worktree names its branch; a name is a branch; nothing
    // means the naming convention, whose buffer must be in this branch's past.
    let parent_branch = match parent.as_deref() {
        Some(parent) if Path::new(parent).is_dir() => {
            let parent = absolute_path(PathBuf::from(parent));
            if git_common_dir(&project)? != git_common_dir(&parent)? {
                bail!(
                    "{} and {} are not worktrees of the same git repository",
                    project.display(),
                    parent.display()
                );
            }
            worktree_branch(&parent).map_err(|reason| anyhow!(reason))?
        }
        Some(parent) if parent.starts_with("refs/heads/") => parent.to_string(),
        Some(parent) => format!("refs/heads/{parent}"),
        None => match conventional_buffer(&branch) {
            Some(buffer) => {
                if !git_is_ancestor(&project, &buffer)? {
                    bail!(
                        "{} names {} as its parent, but it does not branch from {}; rebase onto it, or choose the parent with `rem-graph init --parent <worktree or branch>`",
                        short_branch(&branch),
                        short_branch(&buffer),
                        short_branch(&buffer)
                    );
                }
                buffer
            }
            None => main_branch.clone(),
        },
    };
    if parent_branch == branch {
        bail!("{} cannot be a layer of itself", project.display());
    }
    let store_project = main_worktree(&project, &main_branch)?;
    let root_paths = index_paths(&store_project)?;
    // The root is the main branch at a commit: agents read it as the
    // repository's knowledge base, so it never holds uncommitted work.
    if let Some(reason) = rem_graph_watch::root_not_clean(&store_project) {
        bail!(
            "the root worktree {} {reason}; the root layer holds only what {} has committed, so commit or stash them (work in a branch's own worktree), then run this again",
            store_project.display(),
            short_branch(&main_branch)
        );
    }
    let own = rem_graph_core::IndexPaths::resolve_unlinked(
        &project,
        std::env::var(rem_graph_core::brand::ENV_DIR)
            .ok()
            .as_deref(),
    )?;
    let own_root = own.own_root();

    let lease = IndexLease::acquire_exclusive_existing(
        &root_paths,
        std::time::Instant::now() + REBUILD_LEASE_TIMEOUT,
        || false,
    )
    .with_context(|| {
        format!(
            "{} has no index; run `rem-graph init` there first",
            store_project.display()
        )
    })?;
    let store = match Store::open_for_write(
        &root_paths,
        lease,
        rem_graph_store::StoreWritePurpose::CurrentMutation,
    )? {
        rem_graph_store::StoreWriteOpen::Current(store) => store,
        _ => bail!(
            "the index of {} is not current; run `rem-graph init` there first",
            store_project.display()
        ),
    };
    let parent_layer = if parent_branch == main_branch {
        rem_graph_core::index_paths::ROOT_LAYER
    } else {
        store.branch_layer(&parent_branch)?.ok_or_else(|| {
            anyhow!(
                "{} has no layer in the index of {}; run `rem-graph init --parent` in its worktree first",
                short_branch(&parent_branch),
                store_project.display()
            )
        })?
    };
    // Where a writer holds the store anyway: finish stopped removals and
    // remove the leaf layers of deleted branches (design S4, 3.5), which also
    // frees a name a deleted and recreated branch asks for again.
    store.finish_removals()?;
    rem_graph_watch::layers::remove_lost_branch_leaves(&store, &store_project)?;
    let layer = store.create_child_layer(&branch, &project, parent_layer)?;
    store.finish_current_mutation()?;

    fs::create_dir_all(own_root).with_context(|| format!("creating {}", own_root.display()))?;
    let gitignore = own_root.join(".gitignore");
    if !gitignore.exists() {
        fs::write(&gitignore, "*\n").with_context(|| format!("writing {}", gitignore.display()))?;
    }
    let link = own_root.join(rem_graph_core::index_paths::LAYER_LINK_FILE);
    let body = serde_json::to_vec_pretty(&rem_graph_core::index_paths::LayerLink {
        root_project: root_paths.store_project().to_path_buf(),
    })?;
    // Written whole and renamed into place: a half-written link would read as
    // damaged.
    let partial = own_root.join(format!(
        "{}.tmp",
        rem_graph_core::index_paths::LAYER_LINK_FILE
    ));
    fs::write(&partial, body).with_context(|| format!("writing {}", partial.display()))?;
    fs::rename(&partial, &link).with_context(|| format!("writing {}", link.display()))?;
    println!(
        "Layer {layer} for {} on {} in the index of {}",
        short_branch(&branch),
        short_branch(&parent_branch),
        store_project.display()
    );
    cmd_sync(
        Some(project.clone()),
        false,
        false,
        DEFAULT_DIRECT_SYNC_WAIT_TIMEOUT_SECS,
        diagnostics,
    )
    .with_context(|| {
        format!(
            "layer {layer} was created but its first sync did not finish; run `rem-graph sync {}`",
            project.display()
        )
    })
}

/// `rem-graph uninit` in a child layer's worktree (design S4, G6): stop its
/// daemon, remove its layer from the shared index, and remove its link. The
/// root and the other layers keep everything; a layer others build on is
/// refused. Moving a layer onto another parent is this and `init --parent`.
fn uninit_child_layer(project: &Path, paths: &rem_graph_core::IndexPaths) -> Result<()> {
    let branch = paths.branch().unwrap_or_default().to_string();
    // The worktree is served by its region's daemon, which serves the other
    // layers of the region too: it drains, and the next request of any of
    // them starts it again.
    let left_as_it_was = |detail: String| {
        anyhow!(
            "{detail}; the layer of {} is left as it was",
            short_branch(&branch)
        )
    };
    drain_project_daemon(project).map_err(left_as_it_was)?;
    let root_paths = index_paths(paths.store_project())?;
    let store = open_store_writer(&root_paths)?;
    match store.remove_layer(&branch) {
        Ok(_) | Err(rem_graph_store::StoreError::NoLayerForBranch { .. }) => {}
        Err(error) => return Err(error.into()),
    }
    store.finish_current_mutation()?;
    let link = paths.layer_link();
    match fs::remove_file(&link) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(error).with_context(|| format!("removing {}", link.display()));
        }
    }
    println!(
        "Removed the layer of {} from the index of {}",
        short_branch(&branch),
        paths.store_project().display()
    );
    Ok(())
}

/// The root worktree of the repository `dir` belongs to: the worktree on its
/// main branch, which holds the shared index.
fn store_worktree(dir: &Path) -> Result<PathBuf> {
    main_worktree(dir, &main_branch(dir)?)
}

/// A writer of the shared index at `root_paths`, under its exclusive lease:
/// what removing layers needs.
fn open_store_writer(root_paths: &rem_graph_core::IndexPaths) -> Result<Box<Store>> {
    let lease = IndexLease::acquire_exclusive_existing(
        root_paths,
        std::time::Instant::now() + REBUILD_LEASE_TIMEOUT,
        || false,
    )
    .with_context(|| {
        format!(
            "{} has no index; run `rem-graph init` there first",
            root_paths.project().display()
        )
    })?;
    match Store::open_for_write(
        root_paths,
        lease,
        rem_graph_store::StoreWritePurpose::CurrentMutation,
    )? {
        rem_graph_store::StoreWriteOpen::Current(store) => Ok(store),
        _ => bail!(
            "the index of {} is not current; run `rem-graph sync` there first",
            root_paths.project().display()
        ),
    }
}

/// `rem-graph layers rm <BRANCH>`.
fn cmd_layers_rm(path: Option<PathBuf>, branch: &str) -> Result<()> {
    let dir = absolute_path(path.unwrap_or_else(|| PathBuf::from(".")));
    let root = store_worktree(&dir)?;
    let branch = if branch.starts_with("refs/heads/") {
        branch.to_string()
    } else {
        format!("refs/heads/{branch}")
    };
    let store = open_store_writer(&index_paths(&root)?)?;
    // Asked under the exclusive lease: a session that comes after finds its
    // layer gone and is refused, never served from half of one.
    let removed = rem_graph_daemon::store_client_branches(&root).and_then(|in_use| {
        if in_use.contains(&branch) {
            bail!(
                "a session is using the layer of {} through its worktree; end it (or `git \
                 switch` that worktree away) and retry",
                short_branch(&branch)
            );
        }
        Ok(store.remove_layer(&branch)?)
    });
    store.finish_current_mutation()?;
    removed?;
    println!(
        "Removed the layer of {} from the index of {}",
        short_branch(&branch),
        root.display()
    );
    Ok(())
}

/// `rem-graph layers prune` (design S4, 3.5).
fn cmd_layers_prune(path: Option<PathBuf>, merged: bool, dry_run: bool) -> Result<()> {
    let dir = absolute_path(path.unwrap_or_else(|| PathBuf::from(".")));
    let root = store_worktree(&dir)?;
    let root_paths = index_paths(&root)?;
    let Some(branches) = rem_graph_watch::layers::local_branches(&root) else {
        bail!(
            "cannot list the branches of the repository of {}; nothing was pruned",
            root.display()
        );
    };
    let checked_out = checked_out_branches(&root)?;
    let main = main_branch(&root)?;
    // The leaf layers to remove now, given the layers there are.
    let doomed = |layers: &[rem_graph_store::LayerInfo]| -> Vec<(String, &'static str)> {
        let mut doomed: Vec<(String, &'static str)> = layers
            .iter()
            .filter(|layer| layer.status == "removing")
            .filter_map(|layer| layer.branch.clone())
            .map(|branch| (branch, "its removal had stopped"))
            .collect();
        doomed.extend(
            rem_graph_watch::layers::lost_branch_leaves(layers, &branches)
                .into_iter()
                .map(|branch| (branch, "its branch is deleted")),
        );
        if merged {
            for layer in layers {
                let Some(branch) = &layer.branch else {
                    continue;
                };
                if layer.status != "active"
                    || layer.pinned
                    || !branches.contains(branch)
                    || checked_out.contains(branch)
                {
                    continue;
                }
                let parent = layers
                    .iter()
                    .find(|p| Some(p.id) == layer.parent)
                    .map(|p| p.branch.clone().unwrap_or_else(|| main.clone()));
                if let Some(parent) = parent
                    && git_output(&root, &["merge-base", "--is-ancestor", branch, &parent])
                        .ok()
                        .flatten()
                        .is_some()
                {
                    doomed.push((branch.clone(), "its branch is contained in its parent's (merged, or no commits of its own)"));
                }
            }
        }
        doomed
    };
    // A layer a session uses through its worktree stays (ARCHITECT 4.4).
    let mut kept = std::collections::BTreeSet::new();
    let mut spare = |doomed: Vec<(String, &'static str)>,
                     in_use: &std::collections::BTreeSet<String>,
                     verb: &str| {
        doomed
            .into_iter()
            .filter(|(branch, why)| {
                let used = in_use.contains(branch);
                if used && kept.insert(branch.clone()) {
                    println!(
                        "{verb} the layer of {} although {why}: a session is using it",
                        short_branch(branch)
                    );
                }
                !used
            })
            .collect::<Vec<_>>()
    };
    if dry_run {
        let (layers, dead) = {
            let store = Store::open_for_read(
                &root_paths,
                std::time::Instant::now() + READ_LEASE_TIMEOUT,
                || false,
            )?;
            let layers = store.layers()?;
            let mut dead = 0;
            for pin in layers.iter().flat_map(|layer| &layer.pins) {
                dead += store.kept_dead_rows(pin.ancestor, pin.pin)?;
            }
            (layers, dead)
        };
        // Query daemon IPC only after releasing the shared index lease.
        let in_use = rem_graph_daemon::store_client_branches(&root)?;
        let doomed = spare(doomed(&layers), &in_use, "Would keep");
        if doomed.is_empty() {
            println!("Nothing to remove");
        }
        for (branch, why) in doomed {
            println!("Would remove the layer of {}: {why}", short_branch(&branch));
        }
        println!("Pins keep {dead} dead row(s); prune drops any no pin sees");
        return Ok(());
    }
    let store = open_store_writer(&root_paths)?;
    let pruned = (|| -> Result<()> {
        // Asked under the exclusive lease: a session that comes after finds
        // its layer gone and is refused, never served from half of one.
        let in_use = rem_graph_daemon::store_client_branches(&root)?;
        loop {
            let doomed = spare(doomed(&store.layers()?), &in_use, "Kept");
            if doomed.is_empty() {
                break;
            }
            for (branch, why) in doomed {
                store.remove_layer(&branch)?;
                println!("Removed the layer of {}: {why}", short_branch(&branch));
            }
        }
        let mut collected = 0;
        for layer in store.layers()? {
            collected += store.collect_dead_rows(layer.id)?;
        }
        println!("Dropped {collected} dead row(s) no layer sees");
        Ok(())
    })();
    store.finish_current_mutation()?;
    pruned
}

/// The branches some worktree of the repository of `dir` has checked out.
fn checked_out_branches(dir: &Path) -> Result<std::collections::BTreeSet<String>> {
    let list = git_output(dir, &["worktree", "list", "--porcelain"])?
        .ok_or_else(|| anyhow!("{} is not in a git repository", dir.display()))?;
    Ok(list
        .lines()
        .filter_map(|line| line.strip_prefix("branch "))
        .map(str::to_string)
        .collect())
}

/// `rem-graph layers [path] [--json]` (design S4, 3.6): read under a shared
/// lease, so it shows the index as readers see it.
fn cmd_layers(path: Option<PathBuf>, json_output: bool) -> Result<()> {
    let dir = absolute_path(path.unwrap_or_else(|| PathBuf::from(".")));
    let root = store_worktree(&dir)?;
    let main = main_branch(&root)?;
    let store = Store::open_for_read(
        &index_paths(&root)?,
        std::time::Instant::now() + READ_LEASE_TIMEOUT,
        || false,
    )?;
    let layers = store.layers()?;
    let mut kept_dead = std::collections::HashMap::new();
    for pin in layers.iter().flat_map(|layer| &layer.pins) {
        if let std::collections::hash_map::Entry::Vacant(entry) =
            kept_dead.entry((pin.ancestor, pin.pin))
        {
            entry.insert(store.kept_dead_rows(pin.ancestor, pin.pin)?);
        }
    }
    drop(store);
    let branches = rem_graph_watch::layers::local_branches(&root);
    let name = |id: i64| -> String {
        layers.iter().find(|layer| layer.id == id).map_or_else(
            || format!("layer {id}"),
            |layer| short_branch(layer.branch.as_deref().unwrap_or(&main)).to_string(),
        )
    };
    let mut rows = Vec::new();
    for layer in &layers {
        let branch = layer.branch.clone().unwrap_or_else(|| main.clone());
        let worktree = layer
            .worktree
            .clone()
            .unwrap_or_else(|| root.display().to_string());
        let worktree_exists = Path::new(&worktree).is_dir();
        let branch_state = match &branches {
            None => serde_json::Value::Null,
            Some(set) if !set.contains(&branch) => json!("deleted"),
            Some(_) => match layer.parent.map(|parent| {
                let parent_branch = layers
                    .iter()
                    .find(|p| p.id == parent)
                    .and_then(|p| p.branch.clone())
                    .unwrap_or_else(|| main.clone());
                git_output(
                    &root,
                    &["merge-base", "--is-ancestor", &branch, &parent_branch],
                )
                .ok()
                .flatten()
                .is_some()
            }) {
                // Merged, or no commits of its own: git cannot tell them apart.
                Some(true) => json!("contained"),
                _ => json!("present"),
            },
        };
        let reanchor = reanchor_due(
            &layers,
            layer,
            worktree_exists.then_some(Path::new(&worktree)),
        );
        rows.push(json!({
            "id": layer.id,
            "branch": short_branch(&branch),
            "parent": layer.parent.map(name),
            "worktree": worktree,
            "worktreeExists": worktree_exists,
            "branchState": branch_state,
            "epoch": layer.epoch,
            "status": layer.status,
            "head": layer.head,
            "children": layers.iter().filter(|c| c.parent == Some(layer.id)).count(),
            "ownFiles": layer.own_files,
            "pins": layer.pins.iter().map(|pin| json!({
                "branch": name(pin.ancestor),
                "pin": pin.pin,
                "epoch": layers.iter().find(|a| a.id == pin.ancestor).map(|a| a.epoch),
                "keptDeadRows": kept_dead.get(&(pin.ancestor, pin.pin)).copied().unwrap_or(0),
            })).collect::<Vec<_>>(),
            "reanchorDue": reanchor,
        }));
    }
    if json_output {
        println!("{}", serde_json::to_string_pretty(&rows)?);
        return Ok(());
    }
    for row in &rows {
        let mut line = format!(
            "{}  epoch {}",
            row["branch"].as_str().unwrap_or(""),
            row["epoch"]
        );
        match row["parent"].as_str() {
            Some(parent) => line += &format!("  on {parent}  {} own file(s)", row["ownFiles"]),
            None => line += "  (root)",
        }
        if row["status"] != "active" {
            line += &format!("  [{}]", row["status"].as_str().unwrap_or(""));
        }
        if row["branchState"] != "present" && !row["branchState"].is_null() {
            line += &format!("  [branch {}]", row["branchState"].as_str().unwrap_or(""));
        }
        println!("{line}");
        if row["parent"].is_string() {
            let gone = if row["worktreeExists"] == true {
                ""
            } else {
                " (gone)"
            };
            println!(
                "  worktree {}{gone}",
                row["worktree"].as_str().unwrap_or("")
            );
        }
        for pin in row["pins"].as_array().into_iter().flatten() {
            println!(
                "  pins {} at {} of {}, keeping {} dead row(s)",
                pin["branch"].as_str().unwrap_or(""),
                pin["pin"],
                pin["epoch"],
                pin["keptDeadRows"]
            );
        }
        if row["reanchorDue"] == true {
            println!(
                "  re-anchor due: run `rem-graph sync --reanchor {}`",
                row["worktree"].as_str().unwrap_or("")
            );
        }
    }
    Ok(())
}

/// Whether re-anchoring `layer` would shrink it (design S4, 3.2): its parent
/// moved past its pin, and its branch already holds the commit the parent
/// last indexed clean. Never guessed: no `head` or no worktree is `false`.
fn reanchor_due(
    layers: &[rem_graph_store::LayerInfo],
    layer: &rem_graph_store::LayerInfo,
    worktree: Option<&Path>,
) -> bool {
    let (Some(parent), Some(worktree)) = (layer.parent, worktree) else {
        return false;
    };
    let Some(parent) = layers.iter().find(|p| p.id == parent) else {
        return false;
    };
    let Some(pin) = layer.pins.iter().find(|pin| pin.ancestor == parent.id) else {
        return false;
    };
    rem_graph_watch::layers::reanchor_due(worktree, pin.pin, parent.epoch, parent.head.as_deref())
}

/// `refs/heads/x` as `x`, for messages.
fn short_branch(branch: &str) -> &str {
    branch.strip_prefix("refs/heads/").unwrap_or(branch)
}

/// The parent the naming convention gives `branch`: `refs/heads/buffer/<f>`
/// for `refs/heads/ticket/<f>/<id>`, none for any other branch.
fn conventional_buffer(branch: &str) -> Option<String> {
    let (feature, id) = short_branch(branch)
        .strip_prefix("ticket/")?
        .split_once('/')?;
    (!feature.is_empty() && !id.is_empty()).then(|| format!("refs/heads/buffer/{feature}"))
}

/// Run git in `dir` and return its stdout, or `None` when it exits non-zero.
fn git_output(dir: &Path, args: &[&str]) -> Result<Option<String>> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .with_context(|| format!("running git in {}", dir.display()))?;
    Ok(output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned()))
}

/// The repository's main branch: `main`, or else `master`.
/// ponytail: fixed names; a `config.toml` key when a repository needs another.
fn main_branch(dir: &Path) -> Result<String> {
    for name in ["refs/heads/main", "refs/heads/master"] {
        if git_output(dir, &["rev-parse", "--verify", "--quiet", name])?.is_some() {
            return Ok(name.to_string());
        }
    }
    bail!(
        "{} has neither a main nor a master branch; a layered index has the main branch as its root",
        dir.display()
    )
}

/// The worktree of `dir`'s repository that has `main_branch` checked out: the
/// one whose index is the store of every layer.
fn main_worktree(dir: &Path, main_branch: &str) -> Result<PathBuf> {
    let list = git_output(dir, &["worktree", "list", "--porcelain"])?
        .ok_or_else(|| anyhow!("{} is not in a git repository", dir.display()))?;
    let mut worktree = None;
    for line in list.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            worktree = Some(PathBuf::from(path));
        } else if line.strip_prefix("branch ") == Some(main_branch)
            && let Some(path) = worktree.take()
        {
            return Ok(path);
        }
    }
    bail!(
        "no worktree has {} checked out; the index of a layered repository lives in that worktree, so check it out somewhere and run `rem-graph init` there",
        short_branch(main_branch)
    )
}

/// Whether `ancestor` (a ref) is in the history of `dir`'s HEAD.
fn git_is_ancestor(dir: &Path, ancestor: &str) -> Result<bool> {
    if git_output(dir, &["rev-parse", "--verify", "--quiet", ancestor])?.is_none() {
        bail!("there is no branch {}", short_branch(ancestor));
    }
    Ok(git_output(dir, &["merge-base", "--is-ancestor", ancestor, "HEAD"])?.is_some())
}

/// The absolute, physical git common directory of the worktree `dir`.
fn git_common_dir(dir: &Path) -> Result<PathBuf> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .output()
        .with_context(|| format!("running git in {}", dir.display()))?;
    if !output.status.success() {
        bail!(
            "{} is not a git worktree: a child layer and its parent must be worktrees of one repository",
            dir.display()
        );
    }
    let text = String::from_utf8(output.stdout).context("git printed a non-UTF-8 path")?;
    let common = PathBuf::from(text.trim_end_matches(['\n', '\r']));
    common
        .canonicalize()
        .with_context(|| format!("resolving {}", common.display()))
}

fn cmd_uninit(path: Option<PathBuf>, force: bool) -> Result<()> {
    let project = resolve_required_rebuild_project(path, true)?;
    if !force {
        bail!("refusing to delete .rem-graph without --force");
    }
    let paths = index_paths(&project)?;
    if paths.is_child_layer() {
        return uninit_child_layer(&project, &paths);
    }
    // The drain runs INSIDE uninit's retained exclusive lease, after both durable
    // markers publish and before any runtime child is removed. It sends the
    // versioned, project-identity-bound shutdown control frame — which bypasses
    // data-request lease acquisition, the only way it can be answered while this
    // command holds the namespace exclusively — and waits for the daemon's
    // post-drain ACK. No pid is ever signalled: an unresponsive daemon makes uninit
    // fail closed with the namespace left recoverable `Uninitialized`.
    let outcome = rem_graph_store::uninit_index_with_drain(
        &paths,
        std::time::Instant::now() + REBUILD_LEASE_TIMEOUT,
        || false,
        || {
            // Every region's daemon: a buffer region's may outlive its layers
            // until it idles out, and its records go with the store.
            rem_graph_daemon::request_store_daemons_shutdown(&project)
                .map_err(|error| format!("could not read the store's daemons: {error:#}"))?
                .into_iter()
                .try_for_each(|outcome| drain_outcome(Ok(outcome)))
        },
    )?;
    println!("Removed RemGraph from {}", project.display());
    if outcome.legacy_index_present {
        println!("Legacy RemGraph index remains untouched");
    }
    Ok(())
}

/// Daemon-startup gate (frozen plan lines 590-592, 603-604).
///
/// ONE bounded shared acquisition validates everything: `Store::open_for_read`
/// acquires the shared `IndexLease` and, under it, corroborates the FULL `Current`
/// contract — both owner-bound state slots (so `Future`, `Corrupt`, `Building`,
/// `Uninitialized`, `Outdated`, and an owner mismatch are all refused), tombstone
/// absence, database presence, and the exact extraction stamp read at one
/// snapshot. A dead owner's leftover log is read through, as SQLite reads any
/// log, so it never blocks startup. Slot phase alone would let a
/// `Current` slot with a deleted database or a stale stamp publish a rendezvous.
///
/// The returned `Store` OWNS that same lease, so retaining it across pid/socket
/// publication requires no second acquisition: there is no nested lock and no
/// window between validation and publication for another writer to reclassify.
/// A refusal therefore proves only that this daemon published no pid or socket;
/// the detached parent may already have opened the project-local log redirect.
fn authorize_daemon_startup(project_root: &Path) -> Result<rem_graph_daemon::StartupAuthorization> {
    let paths = index_paths(project_root)?;
    match Store::open_for_read(
        &paths,
        std::time::Instant::now() + REBUILD_LEASE_TIMEOUT,
        || false,
    ) {
        Ok(store) => Ok(Box::new(store)),
        Err(error) => {
            // Re-read the observed markers for the operator-facing message only.
            // The refusal itself is already decided by the gate above.
            let status = Store::extraction_status(&paths);
            let tombstone = if paths.tombstone().exists() {
                "present"
            } else {
                "absent"
            };
            bail!(
                "refusing to start a daemon for {}: {error}; index state is {status} and its \
                 uninitialized tombstone is {tombstone}. This daemon did not publish a pid or \
                 socket; a detached parent may already have opened {}. Run `rem-graph status \
                 \"{}\"` for state-specific recovery guidance.",
                project_root.display(),
                paths.daemon_log().display(),
                project_root.display()
            )
        }
    }
}

/// Upgrade an index an older extraction version built, before a daemon's
/// startup gate classifies it.
///
/// The gate admits only a `Current` namespace, and in the default daemon mode
/// nothing else upgrades an `Outdated` one: the stdio session defers to its
/// daemon, so every tool call would answer "outdated" until a manual
/// `rem-graph sync`. The upgrade rebuilds only a complete older index, checked
/// under its own exclusive lease, so an older `uninit --force` or a removed
/// database is never undone. Anything else is left to the gate, which refuses
/// it with its own recovery guidance, so this never widens what a daemon may
/// serve. A failed upgrade is a failed migration and stops the daemon before
/// the gate: whatever the rebuild left, even a namespace published `Current`
/// before a later step failed, is not served by this daemon.
///
/// It runs before the daemon claims `daemon.pid`, so a session's lease keeper
/// may start another daemon during a long upgrade. That one waits for the
/// exclusive lease and then finds the index current, or gives up and stops;
/// the pid lock still lets only one daemon publish.
fn upgrade_outdated_index_for_daemon(project_root: &Path) -> Result<()> {
    let Ok(paths) = index_paths(project_root) else {
        // The gate reports the same resolution failure.
        return Ok(());
    };
    // Lock-free first look, so a daemon for any other state never queues for
    // the exclusive lease; the upgrade classifies again under it.
    let ExtractionStatus::Outdated { built } = Store::extraction_status(&paths) else {
        return Ok(());
    };
    tracing::info!(
        project = %project_root.display(),
        built,
        current = rem_graph_store::CURRENT_EXTRACTION_VERSION,
        "upgrading an index an older rem-graph built before serving it"
    );
    match rem_graph_watch::upgrade_outdated_index_once(project_root) {
        Ok(rem_graph_watch::OutdatedUpgrade::Upgraded(outcome)) => tracing::info!(
            project = %project_root.display(),
            files = outcome.files_reindexed,
            "upgraded the index to the current extraction version"
        ),
        Ok(rem_graph_watch::OutdatedUpgrade::Skipped(reason)) => tracing::info!(
            project = %project_root.display(),
            %reason,
            "left the outdated index to the startup gate"
        ),
        Err(error) => {
            return Err(error.context(format!(
                "refusing to start a daemon for {}: could not upgrade its outdated index. This \
                 daemon did not publish a pid or socket. Run `rem-graph status \"{}\"` for \
                 recovery guidance",
                project_root.display(),
                project_root.display()
            )));
        }
    }
    Ok(())
}

/// Ask this project's daemon (if any) to stop accepting, cancel its watcher lease
/// loops, drain, remove its own pid/socket, and ACK. `Err(detail)` is the
/// fail-closed signal; the pid is only ever reported, never signalled.
fn drain_project_daemon(project: &Path) -> Result<(), String> {
    drain_outcome(rem_graph_daemon::request_daemon_shutdown(project))
}

/// A drain that ended with no daemon left running, or why it did not.
fn drain_outcome(outcome: Result<rem_graph_daemon::ShutdownOutcome>) -> Result<(), String> {
    match outcome {
        Ok(rem_graph_daemon::ShutdownOutcome::NoDaemon) => Ok(()),
        Ok(rem_graph_daemon::ShutdownOutcome::Drained { pid }) => {
            tracing::info!(pid, "daemon drained and removed its own rendezvous");
            Ok(())
        }
        Ok(rem_graph_daemon::ShutdownOutcome::Unresponsive { pid, detail }) => Err(format!(
            "daemon {pid} did not acknowledge the shutdown control frame ({detail})"
        )),
        Ok(rem_graph_daemon::ShutdownOutcome::Declined { pid, detail }) => Err(format!(
            "daemon {pid} was not asked to shut down ({detail})"
        )),
        Err(error) => Err(format!("could not reach this project's daemon: {error:#}")),
    }
}

fn cmd_index(
    path: Option<PathBuf>,
    force: bool,
    quiet: bool,
    verbose: bool,
    diagnostics: DiagnosticArgs,
) -> Result<()> {
    // Index is the one ordinary CLI surface allowed to retry an authenticated
    // interrupted Building rebuild. Resolve state slots as well as a DB artifact
    // so the crash window after deletion but before final writer creation remains
    // reachable; authorization is still decided later under the exclusive lease.
    // An explicit path is the project to rebuild, not a hint to search upward.
    // A bare `rem-graph index` keeps the convenient cwd-to-ancestor discovery.
    let allow_ancestor = path.is_none();
    let project = resolve_required_rebuild_project(path, allow_ancestor)?;
    guard_indexable_root(&project)?;
    // Resolve the index root now, failing closed on an unsafe one.
    index_paths(&project)?;
    if !quiet {
        warn_if_stdio_mcp_may_hold_index(&project);
    }
    // `--force` no longer removes the DB up front: the rebuild layer performs the
    // destructive removal itself, AFTER publishing `phase=building` under the one
    // outer exclusive lease, so an interruption can never leave a bare DB with no
    // state marker. Plain `index` takes the same full-rebuild path it always did.
    let _ = force;
    let result = index_project_inner(
        &project,
        rem_graph_store::RebuildKind::Reindex,
        verbose,
        quiet,
        false,
        &diagnostics,
        "index",
    )?;
    if !quiet {
        print_index_result(&result);
    }
    if result.files_errored > 0 {
        bail!("index completed with {} file errors", result.files_errored);
    }
    Ok(())
}

/// Map one streaming daemon sync event to the CLI spinner message without ever
/// flashing `Syncing 0/0 files` during the pre-count filesystem scan phase.
fn sync_event_spinner_message(
    event: &rem_graph_daemon::SyncClientEvent,
    saw_progress: &mut bool,
) -> Option<String> {
    match event {
        rem_graph_daemon::SyncClientEvent::Queued { position } => {
            Some(format!("Waiting in daemon sync queue (pos {position})…"))
        }
        rem_graph_daemon::SyncClientEvent::Heartbeat {
            phase: rem_graph_daemon::SyncPhase::Queued,
            position: Some(position),
        } => Some(format!("Waiting in daemon sync queue (pos {position})…")),
        rem_graph_daemon::SyncClientEvent::Heartbeat {
            phase: rem_graph_daemon::SyncPhase::Queued,
            position: None,
        } => Some("Waiting in daemon sync queue…".to_string()),
        rem_graph_daemon::SyncClientEvent::Heartbeat {
            phase: rem_graph_daemon::SyncPhase::Running,
            ..
        }
        | rem_graph_daemon::SyncClientEvent::Progress { total: 0, .. } => {
            (!*saw_progress).then(|| "Syncing via daemon…".to_string())
        }
        rem_graph_daemon::SyncClientEvent::Progress { done, total } => {
            *saw_progress = true;
            Some(format!("Syncing {done}/{total} files"))
        }
    }
}

/// Attach CLI-owned remediation advice to a storage-layer `sync.lock` timeout
/// so `rem-graph-store` stays free of CLI flags and daemon guidance.
fn enrich_direct_sync_error(err: anyhow::Error) -> anyhow::Error {
    use rem_graph_store::{IndexLeaseError, StoreError};

    let is_sync_lock_timeout = err.chain().any(|cause| {
        cause
            .downcast_ref::<IndexLeaseError>()
            .is_some_and(IndexLeaseError::is_sync_lock_timeout)
            || matches!(
                cause.downcast_ref::<StoreError>(),
                Some(StoreError::Lease(lease)) if lease.is_sync_lock_timeout()
            )
    });
    if is_sync_lock_timeout {
        err.context(
            "wait for the other sync to finish, pass `--wait-timeout <secs>`, or let the shared daemon queue syncs",
        )
    } else {
        err
    }
}

/// Default direct-mode `sync.lock` wait budget for `rem-graph sync` when no
/// shared daemon is serving the project (5 minutes; Ctrl-C cancels immediately).
const DEFAULT_DIRECT_SYNC_WAIT_TIMEOUT_SECS: u64 = 300;

fn cmd_sync(
    path: Option<PathBuf>,
    quiet: bool,
    reanchor: bool,
    wait_timeout: u64,
    diagnostics: DiagnosticArgs,
) -> Result<()> {
    // Sync must discover authenticated Outdated/Building state so its Store gate
    // can migrate it under one retained exclusive lease. Uninitialized remains
    // discoverable only to reach the typed under-lease rejection; it is never
    // authorized to sync or recreate residue.
    let project = resolve_required_rebuild_project(path, true)?;
    let paths = index_paths(&project)?;
    if let Some(reason) = owner_mismatch_only_reason(&paths) {
        bail!("{}", owner_mismatch_recovery_error(&project, &reason));
    }
    if Store::extraction_status(&paths) == rem_graph_store::ExtractionStatus::Missing
        && paths.current_db().is_file()
    {
        bail!(
            "index database has no state slots; run `rem-graph init {}` to replace it",
            project.display()
        );
    }
    let mut diagnostic_run = DiagnosticRun::start(
        &project,
        paths.current_root(),
        "sync",
        &diagnostics,
        json!({
            "version": VERSION,
            "platform": std::env::consts::OS,
            "architecture": std::env::consts::ARCH,
            "rayonThreads": rayon::current_num_threads(),
            "command": "sync",
            "fileTotal": serde_json::Value::Null,
            "windowSize": 1,
        }),
    )?;
    if let Some(path) = diagnostic_run.path() {
        eprintln!("Debug log: {}", path.display());
    }
    diagnostic_run.phase_start("sync");
    let sync_started = std::time::Instant::now();
    let diagnostic_sink = diagnostic_run.sink();
    // True single-file incremental sync (P0, docs/optimization-analysis.md §1).
    // sync_project_once self-discovers candidate files via scan_project, so it works
    // for a cold CLI invocation with no daemon. Hash-gated skip + per-file delete/reinsert
    // + full re-resolve makes the result equivalent to `index --force`.
    if !quiet {
        eprintln!("Scanning files…");
    }
    let bar = spinner(quiet, "{spinner:.green} {msg} ({elapsed})");
    bar.set_message("Syncing…");
    let daemon_outcome = if !diagnostics.enabled() {
        let mut saw_progress = false;
        let mut on_event = |event: rem_graph_daemon::SyncClientEvent| {
            if let Some(msg) = sync_event_spinner_message(&event, &mut saw_progress) {
                bar.set_message(msg);
            }
        };
        match daemon_dispatch::sync_via_daemon(&project, reanchor, &mut on_event) {
            Ok(outcome) => outcome,
            Err(err) => {
                bar.finish_and_clear();
                return Err(err);
            }
        }
    } else {
        None
    };
    let outcome = match daemon_outcome {
        Some(outcome) => outcome,
        None => {
            bar.set_message("Syncing…");
            let on_wait = || {
                bar.set_message("Waiting for another sync…");
            };
            let progress = |done: usize, total: usize| {
                bar.set_message(format!("Syncing {done}/{total} files"));
                if let Some(sink) = &diagnostic_sink {
                    sink.emit(
                        "heartbeat",
                        json!({
                            "scheduled": total,
                            "active": usize::from(done < total),
                            "parsed": done,
                            "buffered": 0,
                            "persisted": done,
                            "nextExpected": done,
                        }),
                    );
                }
            };
            let direct = rem_graph_watch::sync_project_once_with_options(
                &project,
                rem_graph_watch::SyncRunOptions {
                    reanchor,
                    wait_timeout: std::time::Duration::from_secs(wait_timeout),
                    cancel: None,
                },
                on_wait,
                progress,
            );
            match direct {
                Ok(outcome) => outcome,
                Err(err) => {
                    bar.finish_and_clear();
                    return Err(enrich_direct_sync_error(err));
                }
            }
        }
    };
    finish_phase(&bar, "Synced files");
    diagnostic_run.relocate_to_index_root(paths.current_root());
    let emit_file_complete =
        |sink: &diagnostics::DiagnosticSink,
         relative: &str,
         record: Option<&rem_graph_core::types::FileRecord>| {
            sink.emit(
                "file_complete",
                json!({
                    "file": relative,
                    "status": if record.is_some() { "reindexed" } else { "removed" },
                    "language": record.map(|file| file.language.to_string()),
                    "sizeBytes": record.map(|file| file.size),
                    "nodes": record.map(|file| file.node_count),
                    "edges": serde_json::Value::Null,
                    "references": serde_json::Value::Null,
                    "errors": record.map(|file| file.errors.len()),
                }),
            );
        };
    let mut sync_warnings = Vec::new();
    if let Some(records) = &outcome.changed_records {
        // The rows the sync left, handed back by its writer: no second open
        // of the index, which reads the whole database (W5-09d).
        if let Some(sink) = &diagnostic_sink {
            for (relative, record) in records {
                emit_file_complete(sink, relative, record.as_ref());
            }
        }
        for record in records.iter().filter_map(|(_, record)| record.as_ref()) {
            sync_warnings.extend(
                record
                    .errors
                    .iter()
                    .filter(|error| rem_graph_extract::is_extraction_warning(error))
                    .cloned(),
            );
        }
    } else {
        if let Some(sink) = &diagnostic_sink
            && let Ok(store) = open_store(&project)
        {
            for relative in &outcome.changed_paths {
                let record = store.file_by_path(relative).ok().flatten();
                emit_file_complete(sink, relative, record.as_ref());
            }
        }
        if let Ok(store) = open_store(&project) {
            for relative in &outcome.changed_paths {
                if let Some(record) = store.file_by_path(relative)? {
                    sync_warnings.extend(
                        record
                            .errors
                            .into_iter()
                            .filter(|error| rem_graph_extract::is_extraction_warning(error)),
                    );
                }
            }
        }
    }
    diagnostic_run.phase_end(
        "sync",
        sync_started.elapsed(),
        json!({
            "filesChecked": outcome.files_checked,
            "filesReindexed": outcome.files_reindexed,
            "filesSkipped": outcome.files_skipped_unchanged,
            "filesRemoved": outcome.files_removed,
        }),
    );
    if !quiet {
        println!(
            "Synced: {} reindexed, {} skipped (unchanged), {} removed in {}",
            format_number(outcome.files_reindexed as i64),
            format_number(outcome.files_skipped_unchanged as i64),
            format_number(outcome.files_removed as i64),
            format_duration(outcome.duration_ms as i64)
        );
        // A sync that healed an interrupted index reports the sweep's work, so
        // recovering references on unchanged files is not a no-op (#1360).
        if outcome.pending_refs_processed > 0 {
            let unresolved = if outcome.pending_refs_unresolved > 0 {
                format!(
                    " ({} unresolved)",
                    format_number(outcome.pending_refs_unresolved as i64)
                )
            } else {
                String::new()
            };
            println!(
                "Resolved {} pending references{unresolved}",
                format_number(outcome.pending_refs_resolved as i64)
            );
        }
        for warning in &sync_warnings {
            eprintln!("warning: {warning}");
        }
        report_broken_declarations(&project, &paths);
    }
    diagnostic_run.finish_success(json!({
        "durationMs": outcome.duration_ms,
        "filesChecked": outcome.files_checked,
        "filesReindexed": outcome.files_reindexed,
        "filesSkipped": outcome.files_skipped_unchanged,
        "filesRemoved": outcome.files_removed,
        "pendingRefsProcessed": outcome.pending_refs_processed,
        "pendingRefsResolved": outcome.pending_refs_resolved,
        "pendingRefsUnresolved": outcome.pending_refs_unresolved,
        "warnings": sync_warnings,
    }));
    Ok(())
}

fn cmd_status(path: Option<PathBuf>, json_output: bool, verbose: bool) -> Result<()> {
    let start = absolute_path(path.unwrap_or_else(|| PathBuf::from(".")));
    let project = resolve_project_path_optional(&start);
    // Fail closed on an unsafe/aliased/overlapping configured root: status must
    // surface the stable diagnostic, NOT mask an invalid `REM_GRAPH_DIR` as a
    // default `.rem-graph` layout (which would report a bogus "not
    // initialized"). A genuinely absent index still resolves fine and reports
    // uninitialized below.
    let resolved = index_paths(&project)?;
    let index_root = resolved.current_root().to_path_buf();
    let db = resolved.current_db();
    let (db_exists, db_size) = match fs::metadata(&db) {
        Ok(metadata) => (metadata.is_file(), metadata.len()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (false, 0),
        Err(error) => {
            return Err(error).with_context(|| format!("failed to inspect {}", db.display()));
        }
    };
    let wal_size = Store::wal_size_bytes_for_path(&db)?;
    let legacy_index_paths: Vec<PathBuf> = Vec::new();
    let legacy_index_present = false;
    // Pre-load declaration YAML files before acquiring the shared index lease
    // so zero YAML disk I/O happens while the lease is held.
    let loaded_declarations = db_exists
        .then(|| {
            Config::load_for_paths(None, &resolved)
                .map(|config| {
                    rem_graph_mcp::declarations::LoadedDeclarations::load(
                        &project,
                        &config,
                        resolved.current_root(),
                    )
                })
                .map_err(|error| {
                    tracing::debug!(%error, "terms and flows not checked");
                })
                .ok()
        })
        .flatten();
    let ctx = StatusRenderContext {
        project: &project,
        resolved: &resolved,
        index_root: &index_root,
        db: &db,
        db_exists,
        db_size,
        wal_size,
        legacy_index_present,
        legacy_index_paths: &legacy_index_paths,
        json_output,
    };
    let open_result = Store::open_for_status(
        &resolved,
        std::time::Instant::now() + STATUS_LEASE_TIMEOUT,
        || false,
    );
    let Some((extraction_status, store)) = resolve_status_open(&ctx, open_result)? else {
        return Ok(());
    };

    let wal_warning = wal_size > rem_graph_store::wal_valve_threshold_bytes().max(db_size);
    if !json_output && !verbose {
        // Compact fast path: skip verbose/JSON-only aggregates (`l_nodes`,
        // `l_edges`, `chunk_files`, full `files` + `file_stats` on clean
        // GitFastPath, vector segments, journal mode, model dir, and daemon
        // probing). Retry at most once on `Stale` (concurrent sync committed
        // between Lease #1 and Lease #2), refreshing `CompactStatusSnapshot`
        // and `git_meta` together so warnings and pending never tear.
        match collect_compact_status(&project, store, loaded_declarations.as_ref(), || {
            Store::open_for_status(
                &resolved,
                std::time::Instant::now() + STATUS_LEASE_TIMEOUT,
                || false,
            )
        })? {
            CompactStatusOutcome::Ready { compact, pending } => {
                render_compact_status(
                    &ctx,
                    &compact,
                    loaded_declarations.as_ref(),
                    &pending,
                    wal_warning,
                );
            }
            CompactStatusOutcome::NonCurrent(other) => {
                let _ = resolve_status_open(&ctx, *other)?;
            }
            CompactStatusOutcome::RebuildingAfterRetries => {
                render_rebuilding_human(&ctx);
            }
        }
        return Ok(());
    }

    let semantic_on = rem_graph_watch::chunks::semantic_enabled();
    // Consume `store` by value inside `StatusStoreSnapshot::read` so the
    // shared index lease is statically guaranteed to drop before git,
    // filesystem scans, vector segment I/O, and daemon IPC run.
    let snapshot = StatusStoreSnapshot::read(store, semantic_on, loaded_declarations.as_ref())?;
    let daemon = DaemonStatusInfo::read(&project)?;

    let node_count: i64 = snapshot.nodes_by_kind.iter().map(|(_, count)| *count).sum();
    let file_count = snapshot.pending.files().len() as i64;
    let files_by_language: Vec<(String, i64)> = {
        let mut counts = std::collections::BTreeMap::<&'static str, i64>::new();
        for file in snapshot.pending.files() {
            *counts.entry(file.language.as_str()).or_default() += 1;
        }
        counts
            .into_iter()
            .map(|(language, count)| (language.to_string(), count))
            .collect()
    };
    let last_indexed = snapshot
        .pending
        .files()
        .iter()
        .map(|file| file.indexed_at)
        .max();
    let reindex_recommended = last_indexed.is_some()
        && snapshot
            .built_with_extraction_version
            .is_none_or(|v| v < rem_graph_store::CURRENT_EXTRACTION_VERSION);
    let pending =
        rem_graph_watch::pending_project_changes_from_snapshot(&project, &snapshot.pending)?;
    // Files whose content is current but whose symbols are missing: the content
    // hash behind "up to date" cannot see them (upstream #2336).
    let health = FilesMissingSymbols::from_files(snapshot.pending.files());
    let model = rem_graph_watch::chunks::semantic_model_dir();
    // Set when the installed model did not make this index's embeddings.
    let other_model = snapshot
        .embedded_by
        .as_deref()
        .filter(|_| semantic_on)
        .zip(rem_graph_watch::chunks::semantic_model())
        .filter(|(by, installed)| *by != installed.id())
        .map(|(by, installed)| {
            format!(
                "index embedded with {by}, installed model is {}: run `rem-graph index`",
                installed.id()
            )
        });
    let declared = match (&loaded_declarations, &snapshot.declaration_names) {
        (Some(loaded), Some(names)) => loaded.health(names, &project),
        _ => Health::default(),
    };
    let vectors = rem_graph_mcp::vector_status_from_input(snapshot.vector_input);
    let layered = snapshot.layers.children > 0 || !snapshot.layers.pins.is_empty();
    let root_not_clean = (snapshot.layer == rem_graph_core::index_paths::ROOT_LAYER
        && snapshot.layers.children > 0)
        .then(|| rem_graph_watch::root_not_clean(&project))
        .flatten();
    let reanchor_due = !snapshot.layers.pins.is_empty()
        && rem_graph_watch::layers::reanchor_due_for(&project, &resolved);
    let StatusStoreSnapshot {
        nodes_by_kind,
        edge_count,
        built_with_version,
        built_with_extraction_version,
        resolution_incomplete,
        chunked_files,
        layers,
        journal,
        ..
    } = snapshot;

    if json_output {
        let mut index_obj = json!({
            "builtWithVersion": built_with_version,
            "builtWithExtractionVersion": built_with_extraction_version,
            "currentExtractionVersion": rem_graph_store::CURRENT_EXTRACTION_VERSION,
            "reindexRecommended": reindex_recommended,
            "filesNeedingReindex": health.needs_reindex.len(),
            "filesWithParseErrors": health.parse_errors.len(),
            "semantic": {
                "enabled": semantic_on,
                "reason": if semantic_on {
                    other_model.clone()
                } else {
                    Some("disabled by REM_GRAPH_SEMANTIC=0".to_string())
                },
                "model": model.is_ok() && other_model.is_none(),
                "chunkedFiles": chunked_files,
                "files": file_count,
            },
        });
        // #1187: surface the interrupted-index state ONLY when the marker is set,
        // so a healthy index's status JSON is byte-identical to a pre-#1187 build.
        if resolution_incomplete {
            index_obj["partial"] = json!(true);
        }
        let mut status = json!({
            "initialized": true,
            "version": VERSION,
            "projectPath": project,
            "indexPath": index_root,
            "lastIndexed": last_indexed.map(iso_like_millis),
            "fileCount": file_count,
            "nodeCount": node_count,
            "edgeCount": edge_count,
            "dbSizeBytes": db_size,
            "backend": "rusqlite",
            "journalMode": journal,
            "nodesByKind": map_counts(nodes_by_kind.clone()),
            "languages": files_by_language.iter().filter(|(_, c)| *c > 0).map(|(l, _)| l).collect::<Vec<_>>(),
            "pendingChanges": {
                "added": pending.added.len(),
                "modified": pending.modified.len(),
                "removed": pending.removed.len(),
                "addedPaths": pending.added,
                "modifiedPaths": pending.modified,
                "removedPaths": pending.removed,
            },
            "worktreeMismatch": null,
            "index": index_obj,
                "dbPath": db,
                "dbExists": db_exists,
                "extractionStatus": extraction_status_name(&extraction_status),
                "extractionStatusDetail": extraction_status.to_string(),
                "legacyIndexPresent": legacy_index_present,
                "legacyIndexPaths": legacy_index_paths,
            "daemonRunning": daemon.running,
            "daemonPidPath": daemon.pid_path,
            "daemonSocketPath": daemon.socket_path,
            "daemonLogPath": daemon.log_path,
        });
        if wal_size > 0 {
            status["walSizeBytes"] = json!(wal_size);
        }
        declared.add_to(&mut status);
        // The region whose daemon serves this worktree, and what that daemon
        // keeps live when it runs (ARCHITECT 5).
        if let Ok(home) = rem_graph_daemon::DaemonHome::resolve(&project) {
            status["daemonRegion"] = json!(home.region().map_or("root", short_branch));
        }
        let live = daemon
            .running
            .then(|| {
                rem_graph_daemon::query_daemon_status(&project)
                    .ok()
                    .flatten()
            })
            .flatten();
        status["daemonLayers"] = live
            .as_ref()
            .map_or(json!(null), |live| live["layers"].clone());
        status["syncQueue"] = live
            .as_ref()
            .map_or(json!(null), |live| live["syncQueue"].clone());
        status["vectorSource"] = json!(vectors.source);
        status["vectorFallbackReason"] = json!(vectors.reason);
        status["vectorSegment"] = json!(
            vectors
                .segment
                .as_ref()
                .map(|(file, epoch, bytes)| json!({"file": file, "epoch": epoch, "bytes": bytes}))
        );
        if layered {
            status["layerEpoch"] = json!(layers.epoch);
            if !layers.pins.is_empty() {
                status["pins"] = json!(
                    layers
                        .pins
                        .iter()
                        .map(|(branch, pin, epoch)| json!({
                            "branch": branch.as_deref().map(short_branch),
                            "pin": pin,
                            "epoch": epoch,
                        }))
                        .collect::<Vec<_>>()
                );
            }
            if let Some(reason) = &root_not_clean {
                status["rootNotClean"] = json!(reason);
            }
            if !layers.pins.is_empty() {
                status["reanchorDue"] = json!(reanchor_due);
            }
        }
        print_json(&status)?;
        return Ok(());
    }

    let missing_symbols = health.warnings();
    println!("\nRemGraph Status\n");
    println!("Project: {}\n", project.display());
    for (branch, pin, epoch) in layers.pins.iter().filter(|(_, pin, epoch)| pin < epoch) {
        println!(
            "Layer:   reads {} at epoch {pin}; it has moved {} epoch(s) since\n",
            branch.as_deref().map_or("the main branch", short_branch),
            epoch - pin
        );
    }
    if reanchor_due {
        println!(
            "Layer:   this branch holds what its parent last indexed; run `rem-graph sync --reanchor` to keep only its own changes\n"
        );
    }
    if let Some(reason) = &root_not_clean {
        println!(
            "Root:    the worktree {reason}; the index stays at its last clean sync while child layers build on it\n"
        );
    }
    println!("Index Statistics:");
    println!("  Files:     {}", format_number(file_count));
    println!("  Nodes:     {}", format_number(node_count));
    println!("  Edges:     {}", format_number(edge_count));
    println!("  DB Size:   {:.2} MB", db_size as f64 / 1024.0 / 1024.0);
    print_wal_status(wal_size, db_size);
    if semantic_on {
        println!(
            "  Semantic:  {} of {} files chunked{}",
            format_number(chunked_files),
            format_number(file_count),
            match &other_model {
                Some(reason) => format!(" (BM25: {reason})"),
                None if model.is_ok() => String::new(),
                None => " (BM25, no model)".to_string(),
            }
        );
    } else {
        println!("  Semantic:  off (disabled by REM_GRAPH_SEMANTIC=0)");
    }
    print_declaration_health(&declared);
    println!("  Backend:   rusqlite - bundled SQLite");
    println!("  Journal:   {}\n", journal);
    println!("  DB Path:   {}", db.display());
    println!(
        "  Daemon:    {}\n",
        if daemon.running { "running" } else { "stopped" }
    );
    println!("Nodes by Kind:");
    for (kind, count) in nodes_by_kind {
        println!("  {kind:15} {}", format_number(count));
    }
    println!("\nFiles by Language:");
    for (language, count) in files_by_language {
        println!("  {language:15} {}", format_number(count));
    }
    if !pending.is_empty() {
        println!(
            "\nPending sync: {} added, {} modified, {} removed",
            pending.added.len(),
            pending.modified.len(),
            pending.removed.len()
        );
        for (label, paths) in [
            ("added", &pending.added),
            ("modified", &pending.modified),
            ("removed", &pending.removed),
        ] {
            for path in paths {
                println!("  {label:8} {path}");
            }
        }
    }
    if !missing_symbols.is_empty() {
        println!();
        for line in &missing_symbols {
            println!("⚠ {line}");
        }
    }
    if resolution_incomplete {
        println!(
            "\n⚠ Index is PARTIAL: a resolution pass was interrupted, so some call\n  edges are missing. Run `rem-graph sync` to heal it.\n"
        );
    } else if !pending.is_empty() {
        println!(
            "\nIndex has {} pending source change(s). Run `rem-graph sync`.\n",
            pending.total()
        );
    } else if missing_symbols.is_empty() {
        println!("\nIndex is up to date\n");
    } else {
        println!();
    }
    Ok(())
}

/// Static filesystem metadata shared across initial `open_for_status` and any
/// compact `Stale` retry so error and non-Current rendering has one source of truth.
struct StatusRenderContext<'a> {
    project: &'a Path,
    resolved: &'a rem_graph_core::IndexPaths,
    index_root: &'a Path,
    db: &'a Path,
    db_exists: bool,
    db_size: u64,
    wal_size: u64,
    legacy_index_present: bool,
    legacy_index_paths: &'a [PathBuf],
    json_output: bool,
}

fn render_rebuilding_human(ctx: &StatusRenderContext<'_>) {
    println!("\nRemGraph Status\n");
    println!("Project: {}", ctx.project.display());
    println!("DB Path: {}", ctx.db.display());
    println!("State:   rebuilding");
}

/// Canonical handler for `Store::open_for_status` across initial probes and
/// compact Lease #2 transitions. Returns `Ok(Some((status, store)))` only for a
/// corroborated `Current` store; `Ok(None)` means the non-Current/rebuilding
/// output has already been printed.
fn resolve_status_open(
    ctx: &StatusRenderContext<'_>,
    result: std::result::Result<rem_graph_store::StoreStatusOpen, rem_graph_store::StoreError>,
) -> Result<Option<(ExtractionStatus, Store)>> {
    let status_open = match result {
        Ok(status_open) => status_open,
        Err(rem_graph_store::StoreError::MissingStateWithDatabase { .. }) => {
            let daemon = DaemonStatusInfo::read(ctx.project)?;
            let detail = missing_state_with_database_detail(ctx.project);
            if ctx.json_output {
                let mut status = json!({
                    "initialized": false,
                    "version": VERSION,
                    "projectPath": ctx.project,
                    "indexPath": ctx.index_root,
                    "lastIndexed": null,
                    "dbPath": ctx.db,
                    "dbExists": ctx.db_exists,
                    "dbSizeBytes": ctx.db_size,
                    "extractionStatus": "missing",
                    "extractionStatusDetail": detail,
                    "legacyIndexPresent": ctx.legacy_index_present,
                    "legacyIndexPaths": ctx.legacy_index_paths,
                    "daemonRunning": daemon.running,
                    "daemonPidPath": daemon.pid_path,
                    "daemonSocketPath": daemon.socket_path,
                    "daemonLogPath": daemon.log_path,
                });
                if ctx.wal_size > 0 {
                    status["walSizeBytes"] = json!(ctx.wal_size);
                }
                print_json(&status)?;
            } else {
                println!("\nRemGraph Status\n");
                println!("Project: {}\n", ctx.project.display());
                println!("State:   missing (index database has no state slots)");
                println!("Index Statistics:");
                println!(
                    "  DB Size:   {:.2} MB",
                    ctx.db_size as f64 / 1024.0 / 1024.0
                );
                print_wal_status(ctx.wal_size, ctx.db_size);
                println!("\n  DB Path:   {}", ctx.db.display());
                println!(
                    "  Daemon:    {}",
                    if daemon.running { "running" } else { "stopped" }
                );
                println!("\n{detail}");
            }
            return Ok(None);
        }
        // Current beside the uninit tombstone (an `init` that published Current
        // but could not remove it) is unreadable until another `init`; report
        // that recovery instead of failing like a read.
        Err(error @ rem_graph_store::StoreError::CurrentTombstoned { .. }) => {
            let daemon = DaemonStatusInfo::read(ctx.project)?;
            let recovery = format!("rem-graph init {}", ctx.project.display());
            if ctx.json_output {
                let mut status = json!({
                    "initialized": false,
                    "version": VERSION,
                    "projectPath": ctx.project,
                    "indexPath": ctx.index_root,
                    "lastIndexed": null,
                    "dbPath": ctx.db,
                    "dbExists": ctx.db_exists,
                    "dbSizeBytes": ctx.db_size,
                    "extractionStatus": "current",
                    "extractionStatusDetail": error.to_string(),
                    "recoveryCommand": recovery,
                    "legacyIndexPresent": ctx.legacy_index_present,
                    "legacyIndexPaths": ctx.legacy_index_paths,
                    "daemonRunning": daemon.running,
                    "daemonPidPath": daemon.pid_path,
                    "daemonSocketPath": daemon.socket_path,
                    "daemonLogPath": daemon.log_path,
                });
                if ctx.wal_size > 0 {
                    status["walSizeBytes"] = json!(ctx.wal_size);
                }
                print_json(&status)?;
            } else {
                println!("\nRemGraph Status\n");
                println!("Project: {}\n", ctx.project.display());
                println!("State:   current (blocked by the uninit tombstone)");
                println!("Index Statistics:");
                println!(
                    "  DB Size:   {:.2} MB",
                    ctx.db_size as f64 / 1024.0 / 1024.0
                );
                print_wal_status(ctx.wal_size, ctx.db_size);
                println!("\n  DB Path:   {}", ctx.db.display());
                println!(
                    "  Daemon:    {}",
                    if daemon.running { "running" } else { "stopped" }
                );
                println!(
                    "\nRecovery: run `{recovery}` to rebuild the index; only `init` removes the uninit tombstone."
                );
            }
            return Ok(None);
        }
        Err(error) => return Err(error.into()),
    };
    if status_open.rebuilding {
        if ctx.json_output {
            let daemon = DaemonStatusInfo::read(ctx.project)?;
            print_json(&json!({
                // The exclusive owner may be between lifecycle publications.
                // DB presence alone cannot corroborate a readable Current index.
                "initialized": false,
                "version": VERSION,
                "projectPath": ctx.project,
                "indexPath": ctx.index_root,
                "lastIndexed": null,
                "rebuilding": true,
                "dbPath": ctx.db,
                "dbExists": ctx.db_exists,
                "extractionStatus": null,
                "extractionStatusDetail": "rebuilding",
                "legacyIndexPresent": ctx.legacy_index_present,
                "legacyIndexPaths": ctx.legacy_index_paths,
                "daemonRunning": daemon.running,
                "daemonPidPath": daemon.pid_path,
                "daemonSocketPath": daemon.socket_path,
                "daemonLogPath": daemon.log_path,
            }))?;
        } else {
            render_rebuilding_human(ctx);
        }
        return Ok(None);
    }
    let extraction_status = status_open
        .status
        .clone()
        .expect("a non-busy status probe always classifies the namespace");
    let Some(store) = status_open.into_store() else {
        let daemon = DaemonStatusInfo::read(ctx.project)?;
        let owner_mismatch_recoverable = owner_mismatch_only_reason(ctx.resolved).is_some();
        let lockless_missing = extraction_status == ExtractionStatus::Missing
            && is_lockless_missing_root(ctx.resolved)?;
        let extraction_status_detail = if lockless_missing {
            lockless_missing_detail(ctx.project, ctx.resolved)
        } else {
            status_extraction_detail(&extraction_status, owner_mismatch_recoverable, ctx.project)
        };
        if ctx.json_output {
            let mut status = json!({
                "initialized": false,
                "version": VERSION,
                "projectPath": ctx.project,
                "indexPath": ctx.index_root,
                "lastIndexed": null,
                "dbPath": ctx.db,
                "dbExists": ctx.db_exists,
                "extractionStatus": extraction_status_name(&extraction_status),
                "extractionStatusDetail": extraction_status_detail,
                "legacyIndexPresent": ctx.legacy_index_present,
                "legacyIndexPaths": ctx.legacy_index_paths,
                "daemonRunning": daemon.running,
                "daemonPidPath": daemon.pid_path,
                "daemonSocketPath": daemon.socket_path,
                "daemonLogPath": daemon.log_path,
            });
            if matches!(&extraction_status, ExtractionStatus::Building { .. }) {
                status["recoveryCommand"] = json!(if uninit_tombstone_present(ctx.resolved) {
                    format!("rem-graph init {}", ctx.project.display())
                } else {
                    format!("rem-graph index --force {}", ctx.project.display())
                });
            } else if owner_mismatch_recoverable
                || (matches!(&extraction_status, ExtractionStatus::Outdated { .. })
                    && uninit_tombstone_present(ctx.resolved))
            {
                status["recoveryCommand"] =
                    json!(format!("rem-graph init {}", ctx.project.display()));
            } else if lockless_missing {
                status["recoveryCommand"] =
                    json!(format!("rem-graph init \"{}\"", ctx.project.display()));
            }
            print_json(&status)?;
        } else {
            println!("\nRemGraph Status\n");
            println!("Project: {}", ctx.project.display());
            println!("DB Path: {}", ctx.db.display());
            println!("State:   {extraction_status}");
            if ctx.legacy_index_present {
                println!("Legacy index: present and untouched");
                for path in ctx.legacy_index_paths {
                    println!("  {}", path.display());
                }
            }
            println!(
                "Daemon:  {}",
                if daemon.running { "running" } else { "stopped" }
            );
            match &extraction_status {
                ExtractionStatus::Building { .. } => {
                    println!("Index is not readable while the build is incomplete.");
                    if uninit_tombstone_present(ctx.resolved) {
                        println!(
                            "Recovery: run `rem-graph init {}` to rebuild the interrupted index; it still carries an uninit tombstone, which only `init` removes.",
                            ctx.project.display()
                        );
                    } else {
                        println!(
                            "Recovery: run `rem-graph index --force {}` to rebuild the interrupted index; `rem-graph init {}` is also supported.",
                            ctx.project.display(),
                            ctx.project.display()
                        );
                    }
                }
                ExtractionStatus::Corrupt { .. } if owner_mismatch_recoverable => {
                    println!(
                        "Index belongs to a different filesystem location because the project was moved or copied."
                    );
                    println!(
                        "Recovery: run `rem-graph init {}` to replace it.",
                        ctx.project.display()
                    );
                }
                ExtractionStatus::Corrupt { .. } => {
                    println!("Manual recovery is required.");
                }
                ExtractionStatus::Missing if lockless_missing => {
                    println!("{extraction_status_detail}");
                }
                ExtractionStatus::Outdated { .. } if uninit_tombstone_present(ctx.resolved) => {
                    println!("Index was built by an older extraction version.");
                    println!(
                        "Recovery: run `rem-graph init {}` to rebuild it; it still carries an uninit tombstone, which only `init` removes.",
                        ctx.project.display()
                    );
                }
                ExtractionStatus::Outdated { .. } => {
                    println!("Index was built by an older extraction version.");
                    println!(
                        "Recovery: run `rem-graph sync {}` to migrate it.",
                        ctx.project.display()
                    );
                }
                _ => {
                    println!("Not initialized");
                    println!("Run \"rem-graph init\" to initialize");
                }
            }
        }
        return Ok(None);
    };
    Ok(Some((extraction_status, store)))
}

enum CompactStatusOutcome {
    Ready {
        compact: CompactStatusSnapshot,
        pending: rem_graph_watch::PendingChanges,
    },
    NonCurrent(
        Box<std::result::Result<rem_graph_store::StoreStatusOpen, rem_graph_store::StoreError>>,
    ),
    RebuildingAfterRetries,
}

/// Orchestrate compact status with at most 2 bounded attempts:
/// - Clean `GitFastPath`: 1 lease (`initial_store`), 0 calls to `open_status`.
/// - Dirty `GitFastPath` / `FullInventory`: 1 extra short lease via `open_status`.
/// - Non-Current state or `StoreError` on Lease #2: surfaces immediately as
///   `NonCurrent` (no second wait, no misreported `State: rebuilding`).
/// - `LookupRows::Stale` (concurrent sync committed between Lease #1 and
///   Lease #2): retries once from a fresh Lease #1 so both
///   `CompactStatusSnapshot` and `pending` reflect the post-sync snapshot.
fn collect_compact_status(
    project: &Path,
    initial_store: Store,
    declarations: Option<&rem_graph_mcp::declarations::LoadedDeclarations>,
    mut open_status: impl FnMut() -> std::result::Result<
        rem_graph_store::StoreStatusOpen,
        rem_graph_store::StoreError,
    >,
) -> Result<CompactStatusOutcome> {
    const MAX_COMPACT_ATTEMPTS: usize = 2;
    let mut current_store = Some(initial_store);
    for attempt in 0..MAX_COMPACT_ATTEMPTS {
        let lease_store = match current_store.take() {
            Some(store) => store,
            None => match open_status() {
                Ok(open) if open.store().is_some() => open
                    .into_store()
                    .expect("checked StoreStatusOpen::store().is_some()"),
                other => return Ok(CompactStatusOutcome::NonCurrent(Box::new(other))),
            },
        };
        // Consuming `lease_store` by value guarantees the shared lease drops
        // before any git subprocess, FS walk, or IPC runs.
        let (compact, git_meta) = CompactStatusSnapshot::read(lease_store, declarations)?;
        let mut lease2_non_current = None;
        let pending = rem_graph_watch::pending_project_changes_from_meta_with_reader(
            project,
            git_meta,
            || match open_status() {
                Ok(open) if open.store().is_some() => open.into_store(),
                other => {
                    lease2_non_current = Some(other);
                    None
                }
            },
        )?;
        if let Some(pending) = pending {
            return Ok(CompactStatusOutcome::Ready { compact, pending });
        }
        if let Some(non_current) = lease2_non_current {
            return Ok(CompactStatusOutcome::NonCurrent(Box::new(non_current)));
        }
        if attempt + 1 == MAX_COMPACT_ATTEMPTS {
            return Ok(CompactStatusOutcome::RebuildingAfterRetries);
        }
    }
    Ok(CompactStatusOutcome::RebuildingAfterRetries)
}

fn render_compact_status(
    ctx: &StatusRenderContext<'_>,
    compact: &CompactStatusSnapshot,
    loaded_declarations: Option<&rem_graph_mcp::declarations::LoadedDeclarations>,
    pending: &rem_graph_watch::PendingChanges,
    wal_warning: bool,
) {
    let health = FilesMissingSymbols::from_health_rows(&compact.files_needing_attention);
    let declared = match (loaded_declarations, &compact.declaration_names) {
        (Some(loaded), Some(names)) => loaded.health(names, ctx.project),
        _ => Health::default(),
    };
    let root_not_clean = (compact.layer == rem_graph_core::index_paths::ROOT_LAYER
        && compact.layers.children > 0)
        .then(|| rem_graph_watch::root_not_clean(ctx.project))
        .flatten();
    let reanchor_due = !compact.layers.pins.is_empty()
        && rem_graph_watch::layers::reanchor_due_for(ctx.project, ctx.resolved);
    let missing_symbols = health.warnings();
    let stale_pins: Vec<_> = compact
        .layers
        .pins
        .iter()
        .filter(|(_, pin, epoch)| pin < epoch)
        .collect();
    let has_issues = !stale_pins.is_empty()
        || reanchor_due
        || root_not_clean.is_some()
        || wal_warning
        || declared.is_broken()
        || !pending.is_empty()
        || !missing_symbols.is_empty()
        || compact.resolution_incomplete;
    if !has_issues {
        println!("OK (details: status -v | commands: --help)");
        return;
    }
    for (branch, pin, epoch) in stale_pins {
        println!(
            "Layer:   reads {} at epoch {pin}; it has moved {} epoch(s) since",
            branch.as_deref().map_or("the main branch", short_branch),
            epoch - pin
        );
    }
    if reanchor_due {
        println!(
            "Layer:   this branch holds what its parent last indexed; run `rem-graph sync --reanchor` to keep only its own changes"
        );
    }
    if let Some(reason) = &root_not_clean {
        println!(
            "Root:    the worktree {reason}; the index stays at its last clean sync while child layers build on it"
        );
    }
    if wal_warning {
        print_wal_status(ctx.wal_size, ctx.db_size);
    }
    if declared.is_broken() {
        print_declaration_health(&declared);
    }
    for line in &missing_symbols {
        println!("⚠ {line}");
    }
    if compact.resolution_incomplete {
        println!("⚠ Index is PARTIAL: run `rem-graph sync` to heal it.");
    }
    if !pending.is_empty() {
        println!(
            "Pending sync: {} added, {} modified, {} removed (run `rem-graph sync`; use `--verbose` to list files)",
            pending.added.len(),
            pending.modified.len(),
            pending.removed.len()
        );
    }
}

/// Daemon liveness and control paths read lazily only for non-compact status
/// modes (`-v`, `--json`, or non-Current index states).
struct DaemonStatusInfo {
    running: bool,
    pid_path: PathBuf,
    socket_path: PathBuf,
    log_path: PathBuf,
}

impl DaemonStatusInfo {
    fn read(project: &Path) -> Result<Self> {
        Ok(Self {
            running: daemon_already_running(project),
            pid_path: rem_graph_daemon::daemon_pid_path(project)?,
            socket_path: rem_graph_daemon::recorded_socket_path(project)?,
            log_path: rem_graph_daemon::daemon_log_path(project)?,
        })
    }
}

/// Minimal SQLite snapshot captured under compact `cmd_status`'s short shared
/// lease: skips `l_nodes`, `l_edges`, `chunk_files`, `file_stats` subqueries,
/// `all_files()` on clean `GitFastPath`, vector metadata, and journal checks.
/// File health runs a sequential `l_files` projection without `ORDER BY`
/// (`Store::file_health_candidates`).
struct CompactStatusSnapshot {
    resolution_incomplete: bool,
    files_needing_attention: Vec<rem_graph_store::FileHealthRow>,
    declaration_names: Option<rem_graph_mcp::declarations::DeclarationNames>,
    layers: rem_graph_store::LayerEpochs,
    layer: i64,
}

impl CompactStatusSnapshot {
    fn read(
        store: Store,
        declarations: Option<&rem_graph_mcp::declarations::LoadedDeclarations>,
    ) -> Result<(Self, rem_graph_watch::GitPendingMeta)> {
        let resolution_incomplete = store.is_resolution_incomplete()?;
        let files_needing_attention = store.file_health_candidates()?;
        let declaration_names = declarations.and_then(|loaded| {
            loaded
                .read_names(&store)
                .map_err(|error| {
                    tracing::debug!(%error, "terms and flows not checked");
                })
                .ok()
        });
        let layers = store.layer_epochs()?;
        let layer = store.layer();
        let git_meta = rem_graph_watch::GitPendingMeta::read(&store)?;
        Ok((
            Self {
                resolution_incomplete,
                files_needing_attention,
                declaration_names,
                layers,
                layer,
            },
            git_meta,
        ))
    }
}

/// Pure-SQLite snapshot captured under full (`-v` / `--json`) `cmd_status`'s
/// short shared lease. Consuming `Store` by value ensures the lease is
/// released before any git subprocess, working-tree walk, vector-directory
/// scan, or daemon IPC runs.
struct StatusStoreSnapshot {
    nodes_by_kind: Vec<(String, i64)>,
    edge_count: i64,
    built_with_version: Option<String>,
    built_with_extraction_version: Option<u64>,
    resolution_incomplete: bool,
    chunked_files: i64,
    embedded_by: Option<String>,
    declaration_names: Option<rem_graph_mcp::declarations::DeclarationNames>,
    layers: rem_graph_store::LayerEpochs,
    layer: i64,
    vector_input: rem_graph_mcp::VectorStatusInput,
    journal: String,
    pending: rem_graph_watch::PendingSnapshot,
}

impl StatusStoreSnapshot {
    fn read(
        store: Store,
        semantic_on: bool,
        declarations: Option<&rem_graph_mcp::declarations::LoadedDeclarations>,
    ) -> Result<Self> {
        let nodes_by_kind = store.node_counts_by_kind()?;
        let edge_count = store.edge_count()?;
        let built_with_version = store.get_project_metadata("indexed_with_version")?;
        let built_with_extraction_version = store
            .get_project_metadata(rem_graph_store::EXTRACTION_VERSION_KEY)?
            .and_then(|v| v.parse::<u64>().ok());
        let resolution_incomplete = store.is_resolution_incomplete()?;
        let chunked_files = store.chunked_file_count()?;
        let embedded_by = rem_graph_watch::chunks::embedded_by(&store)?;
        let declaration_names = declarations.and_then(|loaded| {
            loaded
                .read_names(&store)
                .map_err(|error| {
                    tracing::debug!(%error, "terms and flows not checked");
                })
                .ok()
        });
        let layers = store.layer_epochs()?;
        let layer = store.layer();
        let vector_input = rem_graph_mcp::VectorStatusInput::read(&store, semantic_on)?;
        let journal = journal_mode(&store)?;
        // ponytail: single-snapshot `all_files()` keeps `fileCount`,
        // `lastIndexed`, `missingSymbols`, and `pendingChanges` atomic under
        // one lease; switch to SQL aggregates + two-lease `with_reader` if
        // 100k+ file repos approach `LONG_SHARED_HOLD`.
        let pending = rem_graph_watch::PendingSnapshot::read(&store)?;
        Ok(Self {
            nodes_by_kind,
            edge_count,
            built_with_version,
            built_with_extraction_version,
            resolution_incomplete,
            chunked_files,
            embedded_by,
            declaration_names,
            layers,
            layer,
            vector_input,
            journal,
            pending,
        })
    }
}

fn print_declaration_health(health: &Health) {
    for (label, summary) in health.lines() {
        println!("  {:10} {summary}", format!("{label}:"));
    }
}

/// After a sync, the one moment names are most likely to have just gone. Says
/// nothing when all is well, or when the index is busy again.
fn report_broken_declarations(project: &Path, paths: &rem_graph_core::IndexPaths) {
    let Ok(config) = Config::load_for_paths(None, paths) else {
        return;
    };
    let loaded = rem_graph_mcp::declarations::LoadedDeclarations::load(
        project,
        &config,
        paths.current_root(),
    );
    let names = {
        let deadline = std::time::Instant::now() + STATUS_LEASE_TIMEOUT;
        let Ok(store) = Store::open_for_read(paths, deadline, || false) else {
            return;
        };
        match loaded.read_names(&store) {
            Ok(names) => names,
            Err(error) => {
                tracing::debug!(%error, "terms and flows not checked");
                return;
            }
        }
    };
    let health = loaded.health(&names, project);
    if health.is_broken() {
        print_declaration_health(&health);
    }
}

/// Indexed files whose content is current but whose symbols are missing,
/// grouped by what to do about them (upstream #2336). Paths are sorted.
struct FilesMissingSymbols {
    needs_reindex: Vec<String>,
    parse_errors: Vec<String>,
}

impl FilesMissingSymbols {
    fn classify_into(
        &mut self,
        path: &str,
        language: rem_graph_core::types::Language,
        node_count: i64,
        errors: &[String],
    ) {
        if node_count != 0 && errors.is_empty() {
            return;
        }
        match rem_graph_extract::engine::missing_symbols_for_fields(language, node_count, errors) {
            Some(rem_graph_extract::engine::MissingSymbols::NeedsReindex) => {
                self.needs_reindex.push(path.to_string());
            }
            Some(rem_graph_extract::engine::MissingSymbols::ParseError) => {
                self.parse_errors.push(path.to_string());
            }
            None => {}
        }
    }

    fn from_files(files: &[rem_graph_core::types::FileRecord]) -> Self {
        let mut health = Self {
            needs_reindex: Vec::new(),
            parse_errors: Vec::new(),
        };
        for file in files {
            health.classify_into(&file.path, file.language, file.node_count, &file.errors);
        }
        health
    }

    fn from_health_rows(rows: &[rem_graph_store::FileHealthRow]) -> Self {
        let mut health = Self {
            needs_reindex: Vec::new(),
            parse_errors: Vec::new(),
        };
        for row in rows {
            health.classify_into(&row.path, row.language, row.node_count, &row.errors);
        }
        health
    }

    /// One line per non-empty group: what is wrong, what to do, and up to
    /// three of the files. A hash-based `sync` does not revisit a row whose
    /// content is current, so a wiped row needs `rem-graph index`.
    fn warnings(&self) -> Vec<String> {
        let sample = |paths: &[String]| {
            let mut text = paths.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            if paths.len() > 3 {
                text.push_str(&format!(
                    " (+{} more)",
                    format_number(paths.len() as i64 - 3)
                ));
            }
            text
        };
        let mut lines = Vec::new();
        let reindex = self.needs_reindex.len();
        if reindex > 0 {
            lines.push(format!(
                "{} {} symbols — run `rem-graph index` to rebuild {}: {}",
                format_number(reindex as i64),
                if reindex == 1 {
                    "file is missing its"
                } else {
                    "files are missing their"
                },
                if reindex == 1 { "it" } else { "them" },
                sample(&self.needs_reindex)
            ));
        }
        let unparsed = self.parse_errors.len();
        if unparsed > 0 {
            lines.push(format!(
                "{} {} missing: {} — `rem-graph files --json` shows the errors",
                format_number(unparsed as i64),
                if unparsed == 1 {
                    "file could not be parsed, so its symbols are"
                } else {
                    "files could not be parsed, so their symbols are"
                },
                sample(&self.parse_errors)
            ));
        }
        lines
    }
}

fn print_wal_status(wal_size: u64, db_size: u64) {
    if wal_size > 0 {
        println!("  WAL Size:  {:.2} MB", wal_size as f64 / 1024.0 / 1024.0);
    }
    if wal_size > rem_graph_store::wal_valve_threshold_bytes().max(db_size) {
        println!(
            "⚠ WAL is larger than both the configured limit and the database; stop live RemGraph processes, then run `rem-graph sync` to recover it safely."
        );
    }
}

fn extraction_status_name(status: &rem_graph_store::ExtractionStatus) -> &'static str {
    match status {
        rem_graph_store::ExtractionStatus::Current => "current",
        rem_graph_store::ExtractionStatus::Building { .. } => "building",
        rem_graph_store::ExtractionStatus::Uninitialized => "uninitialized",
        rem_graph_store::ExtractionStatus::Missing => "missing",
        rem_graph_store::ExtractionStatus::Outdated { .. } => "outdated",
        rem_graph_store::ExtractionStatus::Future { .. } => "future",
        rem_graph_store::ExtractionStatus::Corrupt { .. } => "corrupt",
    }
}

fn owner_mismatch_only_reason(
    paths: &rem_graph_core::IndexPaths,
) -> Option<rem_graph_store::CorruptReason> {
    let classification = rem_graph_store::classify(paths);
    let reason = match classification.status() {
        ExtractionStatus::Corrupt {
            reason: reason @ CorruptReason::OwnerMismatch { .. },
        } => reason.clone(),
        _ => return None,
    };
    let mut present = false;
    for index in 0..2 {
        match classification.slot(index) {
            SlotOutcome::Absent => {}
            SlotOutcome::Invalid(CorruptReason::OwnerMismatch { .. }) => present = true,
            SlotOutcome::Valid(_) | SlotOutcome::FutureProtocol(_) | SlotOutcome::Invalid(_) => {
                return None;
            }
        }
    }
    present.then_some(reason)
}

fn owner_mismatch_recovery_error(project: &Path, reason: &CorruptReason) -> String {
    format!(
        "RemGraph index state in {} is corrupt: {reason}; the index belongs to a different filesystem location because the project was moved or copied; run `rem-graph init {}` to replace it",
        project.display(),
        project.display()
    )
}

fn status_extraction_detail(
    status: &ExtractionStatus,
    owner_mismatch_recoverable: bool,
    project: &Path,
) -> String {
    match status {
        ExtractionStatus::Corrupt { reason } if owner_mismatch_recoverable => format!(
            "{reason}; the index belongs to a different filesystem location because the project was moved or copied; run `rem-graph init {}` to replace it",
            project.display()
        ),
        ExtractionStatus::Corrupt { reason } => {
            format!("{reason}; manual recovery is required")
        }
        _ => status.to_string(),
    }
}

fn cmd_search(
    search: String,
    path: Option<PathBuf>,
    limit: i64,
    kind: Option<String>,
    json_output: bool,
    strict: bool,
) -> Result<()> {
    let project = resolve_required_project(path)?;
    let store = open_store(&project)?;
    let paths = rem_graph_core::IndexPaths::resolve(
        &project,
        std::env::var(rem_graph_core::brand::ENV_DIR)
            .ok()
            .as_deref(),
    )?;
    let config = Config::load_for_paths(None, &paths)?;
    let deprioritize = Arc::new(DeprioritizeMatcher::load_for_paths(&paths, &config));
    let kinds = kind
        .as_deref()
        .map(parse_node_kind)
        .transpose()?
        .into_iter()
        .collect();
    let loaded_terms = match rem_graph_core::terms::Terms::load(
        config.terms.as_ref(),
        &project,
        paths.current_root(),
    ) {
        Ok(t) => {
            for w in &t.warnings {
                tracing::warn!("terms: {w}");
            }
            Some(t)
        }
        Err(err) => {
            tracing::warn!("terms ignored: {err:#}");
            None
        }
    };
    let outcome = rem_graph_mcp::search_with_terms(
        &store,
        &search,
        &SearchOptions {
            kinds,
            languages: Vec::new(),
            limit: Some(limit),
            offset: Some(0),
            seed_names: Vec::new(),
            deprioritize: Some(deprioritize),
            skip_slow_fallbacks: false,
        },
        &project_name_tokens(&project),
        loaded_terms.as_ref(),
    )?;
    let mut results = outcome.results;
    if outcome.matched_terms.is_empty()
        && results.iter().all(|r| r.node.name != search)
        && let Some(resolved) = resolve_gdscript_class_member(&store, &search)?
    {
        results = resolved
            .into_iter()
            .map(|node| SearchResult { node, score: 1.0 })
            .collect();
    }
    let terms_note =
        rem_graph_mcp::format_terms_applied_note(&outcome.matched_terms, &outcome.stale_terms);
    let is_empty = results.is_empty();
    if json_output {
        if !outcome.stale_terms.is_empty() {
            let missing = outcome
                .stale_terms
                .iter()
                .map(|(_, name)| name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            eprintln!("warning: terms missing from index: {missing}");
        }
        let output = results.iter().map(SearchOutput::from).collect::<Vec<_>>();
        print_json_pretty(&output)?;
    } else if is_empty {
        println!("No results found for \"{search}\"");
        if let Some(note) = terms_note {
            println!("{note}");
        }
    } else {
        println!("\nSearch Results for \"{search}\":\n");
        if let Some(note) = terms_note {
            println!("{note}\n");
        }
        for result in results {
            println!("{}", format_search_result_line(&result));
            println!("  {}:{}", result.node.file_path, result.node.start_line);
            if let Some(signature) = &result.node.signature {
                println!("  {signature}");
            }
            println!();
        }
    }
    if strict && is_empty {
        bail!("rem-graph search: no results found for \"{search}\"");
    }
    Ok(())
}

/// Human-readable one-line summary of a search hit. Results are listed
/// best-match-first, so the raw FTS `score` (not a 0..1 fraction) is NOT shown —
/// rendering `score * 100` produced nonsensical values like `12042%` (upstream
/// #1045). The score stays in the `--json` output for sorting/thresholding.
fn format_search_result_line(result: &SearchResult) -> String {
    format!("{:<12}{}", result.node.kind, result.node.name)
}

fn cmd_files(
    path: Option<PathBuf>,
    filter: Option<String>,
    language: Option<String>,
    pattern: Option<String>,
    format: FilesFormat,
    max_depth: Option<usize>,
    json_output: bool,
) -> Result<()> {
    let project = resolve_required_project(path)?;
    let store = open_store(&project)?;
    let mut files = store.all_files()?;
    if let Some(filter) = filter {
        let alt = format!("./{filter}");
        files.retain(|f| f.path.starts_with(&filter) || f.path.starts_with(&alt));
    }
    if let Some(language) = language {
        files.retain(|f| f.language.as_str() == language);
    }
    if let Some(pattern) = pattern {
        files.retain(|f| glob_matches(&pattern, &f.path));
    }
    for file in &mut files {
        file.node_count = store.node_count_by_file_path(&file.path)?;
    }
    if json_output {
        let output = files.iter().map(FileOutput::from).collect::<Vec<_>>();
        print_json_pretty(&output)?;
        return Ok(());
    }
    if files.is_empty() {
        println!("No files found matching the criteria.");
        return Ok(());
    }
    match format {
        FilesFormat::Flat => print_files_flat(&files),
        FilesFormat::Grouped => print_files_grouped(&files),
        FilesFormat::Tree => print_files_tree(&files, max_depth),
    }
    Ok(())
}

/// Whether `REM_GRAPH_DEBUG` is truthy (`"1"`/`"true"`). Retained ONLY as the
/// back-compat translation into a debug log level (see [`effective_log_level`]);
/// RUST_LOG is the primary knob. The old `[rem-graph debug]` stderr traces are
/// now `tracing::debug!` events that the EnvFilter gates, so this no longer
/// gates any print directly.
fn debug_enabled() -> bool {
    matches!(
        std::env::var("REM_GRAPH_DEBUG").as_deref(),
        Ok("1") | Ok("true")
    )
}

/// Resolve the effective base log level for the reloadable level filter. This
/// value only sets the reload layer's floor; the EnvFilter (from RUST_LOG)
/// filters on top. Because the two combine with AND, the base must never sit
/// BELOW what RUST_LOG asks for — so when RUST_LOG is set we open the base to
/// `trace` and let the EnvFilter be the sole gate. When RUST_LOG is unset,
/// `REM_GRAPH_DEBUG=1` bumps the base to `debug` for back-compat with the old
/// `[rem-graph debug]` traces; otherwise the config level is used unchanged.
fn effective_log_level(config_level: &str) -> String {
    if std::env::var_os("RUST_LOG").is_some() {
        return "trace".to_string();
    }
    if debug_enabled() {
        return "debug".to_string();
    }
    config_level.to_string()
}

/// The project's rendezvous identities for one debug line, or the fail-closed
/// diagnostic when the configured index root is unsafe. Debug output must never
/// reconstruct a path the resolver refused.
fn describe_rendezvous(project_root: &Path) -> String {
    match (
        rem_graph_daemon::daemon_pid_path(project_root),
        rem_graph_daemon::recorded_socket_path(project_root),
    ) {
        (Ok(pid_path), Ok(socket_path)) => {
            format!(
                "pid={} socket={}",
                pid_path.display(),
                socket_path.display()
            )
        }
        (Err(error), _) | (_, Err(error)) => format!("(unresolved: {error})"),
    }
}

fn emit_serve_startup_debug(
    project_root: &Path,
    explicit_path: bool,
    has_rem_graph: bool,
    mode: &ServeMode,
) {
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "(unknown)".to_string());
    let cwd = std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "(unknown)".to_string());
    let db = db_path(project_root).ok();
    let db_display = db
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "(unresolved)".to_string());
    let db_exists = db.as_ref().map(|p| p.is_file()).unwrap_or(false);
    tracing::debug!(
        %exe,
        %cwd,
        explicit_path,
        default_project = %project_root.display(),
        db = %db_display,
        db_exists,
        has_rem_graph_dir = has_rem_graph,
        mode = ?mode,
        "serve startup"
    );
}

fn cmd_serve(
    path: Option<PathBuf>,
    mcp: bool,
    no_watch: bool,
    http: bool,
    http_addr: String,
    detach: bool,
) -> Result<()> {
    if http && mcp {
        anyhow::bail!(
            "`--mcp` and `--http` are mutually exclusive: `--mcp` serves MCP over stdio, `--http` serves it over streamable-HTTP. Pick one."
        );
    }
    if detach && !http {
        anyhow::bail!(
            "`--detach` is only meaningful with `--http` (background HTTP MCP server). For stdio `serve --mcp`, the shared daemon already runs in the background automatically."
        );
    }
    if http {
        return cmd_serve_http(path, &http_addr, detach);
    }
    let explicit_path = path.is_some();
    let search_from = absolute_path(path.unwrap_or_else(|| PathBuf::from(".")));
    // Preserve the existing lifecycle-root fallback for interrupted/outdated
    // indexes, but prefer the shared stdio resolver when it finds a usable
    // ancestor or exactly one indexed child workspace project.
    let lifecycle_root = resolve_project_path_optional(&search_from);
    let resolution = rem_graph_mcp::resolve_server_root(&search_from, true);
    let project_root = resolution.root.clone().unwrap_or(lifecycle_root);
    if resolution.via_subproject_scan {
        let relative = project_root
            .strip_prefix(&resolution.search_from)
            .unwrap_or(&project_root)
            .display();
        eprintln!(
            "[RemGraph MCP] No index at or above {}; adopted the single indexed sub-project {relative} as the default project.",
            resolution.search_from.display()
        );
    }
    let project = Some(project_root.clone());
    if mcp {
        // Stop-the-bleed home guard: an IDE (e.g. Kiro) launches `serve --mcp`
        // with CWD=$HOME, which would otherwise spawn a daemon and run a
        // home-wide catch-up sync that pegs a CPU indexing the entire home
        // tree. When the resolved root is too broad ($HOME or filesystem root),
        // serve tools off any existing index but run NO daemon, watcher, or
        // catch-up. A real project nested under $HOME is unaffected.
        if let Some(reason) = rem_graph_watch::too_broad_root_reason(&project_root) {
            tracing::info!(
                %reason,
                "no project root; tools still answer off an existing index if present"
            );
            // A FOREGROUND stdio process like `Direct`: it answers tool calls off
            // any existing index, opening the DB per request, so it must be
            // visible to `rem-graph mcp list` too — this is exactly the
            // IDE-launched `CWD=$HOME` case that command exists to surface.
            let _registry = register_stdio_mcp_process(project.as_deref(), explicit_path);
            return serve_direct_no_services(project, &project_root, no_watch);
        }
        let has_rem_graph = rem_graph_dir(&project_root)
            .map(|d| d.is_dir())
            .unwrap_or(false);
        let mode = select_serve_mode(daemon_opt_out(), is_daemon_internal(), has_rem_graph);
        emit_serve_startup_debug(&project_root, explicit_path, has_rem_graph, &mode);
        match mode {
            ServeMode::Direct => {
                let _registry = register_stdio_mcp_process(project.as_deref(), explicit_path);
                return serve_direct(project, &project_root, no_watch, explicit_path);
            }
            ServeMode::BeDaemon => {
                // The daemon loads THIS project's own watch config itself, from
                // the resolved index root, so nothing is passed down here. The
                // startup gate below validates state/owner/tombstone under a
                // bounded SHARED index lease and RETAINS it across pid/socket
                // publication, so a concurrent `uninit --force` cannot interleave.
                // An index an older extraction version built is upgraded first:
                // the gate admits only `Current`, and nothing else upgrades it.
                // A failed upgrade stops this daemon before the gate.
                upgrade_outdated_index_for_daemon(&project_root)
                    .context("running as detached MCP daemon")?;
                // Every session of the project searches through this one
                // process: its embeddings are read once and shared, and it must
                // never apply a spawner's `REM_GRAPH_EXPLORE_MODE` to clients.
                rem_graph_mcp::share_embeddings_in_memory();
                rem_graph_mcp::disable_process_session_env();
                let gate = |root: &Path| authorize_daemon_startup(root);
                return rem_graph_daemon::run_foreground_gated(
                    &project_root,
                    rem_graph_daemon::DaemonOptions {
                        run_mcp: true,
                        host_pid: rem_graph_daemon::host_pid_from_env(),
                        ..Default::default()
                    },
                    Some(&gate),
                )
                .context("running as detached MCP daemon");
            }
            ServeMode::SpawnOrProxy => {
                let _registry = register_stdio_mcp_process(project.as_deref(), explicit_path);
                return serve_spawn_or_proxy(project, &project_root, no_watch, explicit_path);
            }
        }
    }
    eprintln!("\nRemGraph daemon/watch server\n");
    eprintln!("Daemon and watcher startup is wired here for tasks 24/25.");
    eprintln!("Use `rem-graph serve --mcp` to start the committed MCP stdio server.");
    Ok(())
}

/// Register THIS process in the global PID-keyed MCP registry and return the
/// guard that removes the entry when serving ends (stdin EOF is the ordinary
/// shutdown path). Registered from all THREE foreground stdio exits — `Direct`,
/// `SpawnOrProxy`, and the too-broad-root guard's `serve_direct_no_services` —
/// the processes a user sees in their process list, and never from `BeDaemon`,
/// which already holds the per-project `daemon.pid` lock and would otherwise be
/// counted twice.
///
/// `project` is recorded ONLY when the user actually passed `--path`
/// (`explicit_path`). A bare `serve --mcp` defaults `project` to its cwd, but cwd
/// is merely where the process started: with nothing pinned it resolves a project
/// per request, so recording cwd would claim a default it does not have. The field
/// is purely informational either way — nothing filters on it, because a client
/// can ask any server to open any indexed project — so an absent value is the
/// honest one, and `rem-graph mcp list` renders it as `<none>`.
///
/// A registry failure NEVER breaks `serve --mcp`: MCP availability outranks
/// observability, so an unwritable state dir is warned about and serving
/// continues unregistered. No signal handlers are installed either — a killed
/// or crashed process leaves a stale entry on purpose, which is exactly what
/// [`rem_graph_daemon::mcp_registry::prune_dead`] self-heals on the next read.
fn register_stdio_mcp_process(
    project: Option<&Path>,
    explicit_path: bool,
) -> Option<McpRegistryGuard> {
    use rem_graph_daemon::mcp_registry::{self, McpServerInfo};

    let pid = std::process::id();
    let info = McpServerInfo {
        pid,
        project: explicit_path
            .then_some(project)
            .flatten()
            .map(|path| path.display().to_string()),
        transport: "stdio".to_string(),
        started_at: mcp_registry::now_millis(),
        version: VERSION.to_string(),
    };
    match mcp_registry::write_entry(&info) {
        Ok(_) => Some(McpRegistryGuard { pid }),
        Err(error) => {
            tracing::warn!(
                %error,
                "could not register this stdio MCP process; serving anyway (`rem-graph mcp list` \
                 will not show it)"
            );
            None
        }
    }
}

/// Best-effort removal of this process's own MCP registry entry on scope exit.
/// A crash is covered by the next read's prune, so this is a courtesy, not a
/// correctness requirement.
struct McpRegistryGuard {
    pid: u32,
}

impl Drop for McpRegistryGuard {
    fn drop(&mut self) {
        let _ = rem_graph_daemon::mcp_registry::remove_entry(self.pid);
    }
}

/// `serve --http`: serve MCP over streamable-HTTP (rmcp). Two modes selected by
/// `--path`. With `--path`: PINNED — resolve the project (find-up), REQUIRE an
/// on-disk index (hard-error otherwise — never self-index), and pin it as the
/// default. Without `--path`: GLOBAL — no pinned default, no startup index
/// requirement; each tool call MUST carry its own `projectPath` (the HTTP analog
/// of the Kiro/Qoder bare global entry).
///
/// HTTP servers are keyed by BIND ADDR in a GLOBAL registry (not `.rem-graph/`),
/// so this path also does self-healing conflict detection: prune dead entries,
/// error out if a LIVE server already binds the same addr, and (when free) note
/// any other running servers. `--detach` spawns a background child (via the
/// generalized daemon detach primitive) and the parent registers it + exits;
/// foreground (default) registers itself and blocks on `serve_http`.
fn cmd_serve_http(path: Option<PathBuf>, http_addr: &str, detach: bool) -> Result<()> {
    use rem_graph_daemon::http_registry::{self, HttpMode, HttpServerInfo};

    let addr = resolve_http_addr(http_addr)?;
    let addr_key = addr.to_string();

    let (project, mode) = match path {
        Some(raw) => {
            let project = resolve_project_path_optional(&absolute_path(raw));
            let db = db_path(&project)?;
            if !db.is_file() {
                anyhow::bail!(
                    "`serve --http --path` requires an indexed project, but no index was found at {}. Run `rem-graph init {}` (or `rem-graph index`) first.",
                    db.display(),
                    project.display(),
                );
            }
            (Some(project), HttpMode::Pinned)
        }
        None => (None, HttpMode::Global),
    };

    // The detached child re-invokes this same command with the internal marker
    // set. It IS the background server: register itself and run the foreground
    // serve path (never re-detach, never re-run conflict detection — the parent
    // already did that before spawning).
    if is_http_detach_internal() {
        let info = HttpServerInfo {
            pid: std::process::id(),
            addr: addr_key.clone(),
            mode,
            project: project.as_ref().map(|p| p.display().to_string()),
            started_at: http_registry::now_millis(),
            version: VERSION.to_string(),
            log_file: Some(http_log_path(&addr_key).display().to_string()),
        };
        let _ = http_registry::write_entry(&info);
        let _guard = HttpRegistryGuard::new(addr_key);
        return serve_http_impl(project, addr);
    }

    // Parent path: self-heal the registry, then detect conflicts.
    http_registry::prune_dead();
    if let Some(existing) = http_registry::live_entry_for(&addr_key) {
        print_http_conflict(&existing);
        anyhow::bail!(
            "an HTTP MCP server is already running on {addr_key} (pid {}, started {}); stop it with `rem-graph http stop {addr_key}` or choose a different --http-addr",
            existing.pid,
            format_started_at(existing.started_at),
        );
    }
    note_other_running_servers(&addr_key);

    if detach {
        let exe = std::env::current_exe().context("resolving current executable for --detach")?;
        let log_file = http_log_path(&addr_key);
        if let Some(parent) = log_file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let pid =
            rem_graph_daemon::spawn_detached_http(&exe, &addr_key, project.as_deref(), &log_file)
                .context("spawning detached HTTP MCP server")?;
        let info = HttpServerInfo {
            pid,
            addr: addr_key.clone(),
            mode,
            project: project.as_ref().map(|p| p.display().to_string()),
            started_at: http_registry::now_millis(),
            version: VERSION.to_string(),
            log_file: Some(log_file.display().to_string()),
        };
        http_registry::write_entry(&info).context("writing HTTP registry entry")?;
        println!(
            "started HTTP MCP server on {addr_key} (pid {pid}), logs: {}",
            log_file.display()
        );
        return Ok(());
    }

    // Foreground (default): register self, run serve_http (blocking); the Drop
    // guard best-effort removes the entry on graceful exit.
    let info = HttpServerInfo {
        pid: std::process::id(),
        addr: addr_key.clone(),
        mode,
        project: project.as_ref().map(|p| p.display().to_string()),
        started_at: http_registry::now_millis(),
        version: VERSION.to_string(),
        log_file: None,
    };
    let _ = http_registry::write_entry(&info);
    let _guard = HttpRegistryGuard::new(addr_key);
    match &project {
        Some(project) => tracing::debug!(
            %addr,
            project = %project.display(),
            "serve --http (pinned)"
        ),
        None => tracing::debug!(
            %addr,
            "serve --http (global): per-call projectPath, no pinned default"
        ),
    }
    serve_http_impl(project, addr)
}

/// True when this process is the detached HTTP child (re-invoked by
/// [`rem_graph_daemon::spawn_detached_http`] with the internal marker set).
fn is_http_detach_internal() -> bool {
    std::env::var(rem_graph_daemon::REM_GRAPH_HTTP_DETACH_INTERNAL).as_deref() == Ok("1")
}

/// Log-file path for a detached HTTP server: `<registry_dir>/<addr-sanitized>.log`.
fn http_log_path(addr_key: &str) -> PathBuf {
    rem_graph_daemon::http_registry::registry_dir().join(format!(
        "{}.log",
        rem_graph_daemon::http_registry::sanitize_addr(addr_key)
    ))
}

/// Best-effort removal of this process's own registry entry on scope exit
/// (graceful foreground shutdown / detached child exit). A crash is covered by
/// the next-start prune, so this is a courtesy, not a correctness requirement.
struct HttpRegistryGuard {
    addr_key: String,
}

impl HttpRegistryGuard {
    fn new(addr_key: String) -> Self {
        Self { addr_key }
    }
}

impl Drop for HttpRegistryGuard {
    fn drop(&mut self) {
        let _ = rem_graph_daemon::http_registry::remove_entry(&self.addr_key);
    }
}

/// Print a running instance's details for a same-addr conflict (pid, mode,
/// project, started, log) so the user sees exactly what is holding the addr.
fn print_http_conflict(info: &rem_graph_daemon::http_registry::HttpServerInfo) {
    eprintln!(
        "  running: {} (pid {}, mode {}, project {}, started {}{})",
        info.addr,
        info.pid,
        info.mode.as_str(),
        info.project.as_deref().unwrap_or("<global>"),
        format_started_at(info.started_at),
        info.log_file
            .as_deref()
            .map(|l| format!(", log {l}"))
            .unwrap_or_default(),
    );
}

/// After confirming the requested addr is free, note any OTHER live servers so
/// the user knows multiple instances are running.
fn note_other_running_servers(addr_key: &str) {
    let others: Vec<_> = rem_graph_daemon::http_registry::live_entries()
        .into_iter()
        .filter(|info| info.addr != addr_key)
        .collect();
    if others.is_empty() {
        return;
    }
    let list = others
        .iter()
        .map(|info| format!("{} (pid {})", info.addr, info.pid))
        .collect::<Vec<_>>()
        .join(", ");
    eprintln!(
        "Note: {} other HTTP MCP server(s) running: {list}",
        others.len()
    );
}

/// Format an epoch-ms timestamp as an RFC3339 local string, falling back to the
/// raw millis when the time crate cannot render it.
fn format_started_at(started_at_ms: u64) -> String {
    let secs = i64::try_from(started_at_ms / 1000).unwrap_or(0);
    OffsetDateTime::from_unix_timestamp(secs)
        .ok()
        .and_then(|dt| {
            dt.to_offset(time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC))
                .format(&Rfc3339)
                .ok()
        })
        .unwrap_or_else(|| format!("{started_at_ms} ms"))
}

/// Resolve a `--http-addr` string to a bind `SocketAddr`, accepting IP literals
/// (`127.0.0.1:8111`, `[::1]:8111`) AND hostnames (`localhost:8111`). Uses
/// `ToSocketAddrs` so `localhost` resolves through the OS resolver; when it
/// yields both IPv6 and IPv4 loopbacks the first IPv4 is preferred so a plain
/// `localhost` binds `127.0.0.1` (keeping curl-to-127.0.0.1 predictable),
/// falling back to the first resolved address otherwise.
fn resolve_http_addr(http_addr: &str) -> Result<std::net::SocketAddr> {
    use std::net::ToSocketAddrs;
    let mut addrs = http_addr.to_socket_addrs().with_context(|| {
        format!(
            "invalid --http-addr {http_addr:?}: expected <host>:<port> (e.g. 127.0.0.1:8111 or localhost:8111)"
        )
    })?;
    let first = addrs
        .next()
        .ok_or_else(|| anyhow!("--http-addr {http_addr:?} resolved to no socket address"))?;
    if first.is_ipv4() {
        return Ok(first);
    }
    Ok(addrs.find(std::net::SocketAddr::is_ipv4).unwrap_or(first))
}

/// Indirection to `rem_graph_mcp::serve_http` (streamable-HTTP via rmcp, the
/// sole HTTP transport).
fn serve_http_impl(default_project: Option<PathBuf>, addr: std::net::SocketAddr) -> Result<()> {
    // One process answers every client of this address: it shares the
    // embeddings of the project searched last.
    rem_graph_mcp::share_embeddings_in_memory();
    rem_graph_mcp::serve_http_with_project_services(
        default_project,
        addr,
        explicit_project_services(false),
    )
    .context("serving MCP over streamable-HTTP")
}

/// `rem-graph http list`: prune dead entries, then print a table of the live
/// background HTTP MCP servers (ADDR | PID | MODE | PROJECT | STARTED | LOG).
fn cmd_http_list() -> Result<()> {
    let servers = rem_graph_daemon::http_registry::live_entries();
    print_http_table(&servers);
    Ok(())
}

/// `rem-graph http status [<addr>]`: with an addr, print detail for that one
/// server; without, behave like `list` plus a running-count note.
fn cmd_http_status(addr: Option<String>) -> Result<()> {
    let servers = rem_graph_daemon::http_registry::live_entries();
    match addr {
        Some(addr) => match servers.iter().find(|info| info.addr == addr) {
            Some(info) => {
                println!("addr:    {}", info.addr);
                println!("pid:     {}", info.pid);
                println!("mode:    {}", info.mode.as_str());
                println!("project: {}", info.project.as_deref().unwrap_or("<global>"));
                println!("started: {}", format_started_at(info.started_at));
                println!("version: {}", info.version);
                println!("log:     {}", info.log_file.as_deref().unwrap_or("-"));
            }
            None => println!("No HTTP MCP server running on {addr}."),
        },
        None => {
            print_http_table(&servers);
            if !servers.is_empty() {
                println!("({} HTTP MCP server(s) running)", servers.len());
            }
        }
    }
    Ok(())
}

/// `rem-graph http stop <addr>`: find the live server on `addr`, send it a
/// graceful terminate (SIGTERM on unix / TerminateProcess on windows), wait
/// briefly, and remove its registry entry.
fn cmd_http_stop(addr: &str) -> Result<()> {
    let addr_key = resolve_http_addr(addr)
        .map(|resolved| resolved.to_string())
        .unwrap_or_else(|_| addr.to_string());
    let info = rem_graph_daemon::http_registry::live_entry_for(&addr_key)
        .or_else(|| rem_graph_daemon::http_registry::live_entry_for(addr));
    let Some(info) = info else {
        println!("No HTTP MCP server running on {addr}.");
        return Ok(());
    };
    let delivered = rem_graph_daemon::terminate_pid(info.pid);
    for _ in 0..50 {
        if !rem_graph_daemon::is_process_alive(info.pid) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    rem_graph_daemon::http_registry::remove_entry(&info.addr);
    if delivered {
        println!(
            "stopped HTTP MCP server on {} (pid {})",
            info.addr, info.pid
        );
    } else {
        println!(
            "removed stale registry entry for {} (pid {} did not accept the terminate signal)",
            info.addr, info.pid
        );
    }
    Ok(())
}

/// `rem-graph mcp list`: prune dead entries, then report the live FOREGROUND
/// stdio MCP processes (`serve --mcp`) — pid, project, start time, version — so
/// a user can tell WHO is holding an index and HOW to stop it.
///
/// We deliberately print stop GUIDANCE instead of offering `mcp stop` (decision
/// A of the rev55 plan): entries are PID-keyed, so a stale entry whose pid was
/// reused by an unrelated process would make us terminate an innocent process,
/// and this workspace has no portable way to prove process instance identity.
///
/// Every branch exits 0, including the unreadable-registry one: this is a
/// diagnostic command, and failing hard while the user is already debugging
/// would be hostile.
fn cmd_mcp_list(json: bool) -> Result<()> {
    match rem_graph_daemon::mcp_registry::live_entries() {
        rem_graph_daemon::mcp_registry::RegistryRead::Available(servers) => {
            if json {
                print_json_pretty(&json!({ "servers": servers }))
            } else {
                print_mcp_table(&servers);
                Ok(())
            }
        }
        rem_graph_daemon::mcp_registry::RegistryRead::Unavailable { path, error } => {
            let path = path.display().to_string();
            if json {
                // `servers` stays an array so a consumer never has to guess the
                // shape; the extra key is what marks the outage.
                print_json_pretty(&json!({
                    "servers": [],
                    "registryUnavailable": { "path": path, "error": error },
                }))
            } else {
                println!("registry unavailable at {path}: {error}");
                println!(
                    "Cannot tell which stdio MCP servers are running. Find them with your OS \
                     process tools (look for `rem-graph serve --mcp`), then stop one with {}.",
                    mcp_stop_command()
                );
                Ok(())
            }
        }
    }
}

/// Render the live stdio MCP processes, or a friendly empty state. LAUNCH PROJECT
/// goes LAST and is never truncated: unlike the HTTP table (whose selector, ADDR,
/// is both short and first), here the project path is the field a human reads to
/// recognize a stale row, so clipping it would defeat the purpose.
///
/// The column is LAUNCH PROJECT, not PROJECT, because that is all the entry knows:
/// it is the `--path` the server was started with (`<none>` for a bare launch),
/// and a client can ask any server to open a different indexed project at any
/// time. Nothing in the CLI treats it as a scope.
fn print_mcp_table(servers: &[rem_graph_daemon::mcp_registry::McpServerInfo]) {
    if servers.is_empty() {
        println!("No stdio MCP servers registered.");
        println!(
            "Note: older rem-graph versions do not register; find those with your OS process \
             tools (look for `rem-graph serve --mcp`)."
        );
        return;
    }
    println!(
        "{:>7} {:<27} {:<12} LAUNCH PROJECT",
        "PID", "STARTED", "VERSION"
    );
    for info in servers {
        println!(
            "{:>7} {:<27} {:<12} {}",
            info.pid,
            format_started_at(info.started_at),
            info.version,
            info.project.as_deref().unwrap_or("<none>"),
        );
    }
    println!(
        "({} stdio MCP server(s) registered as running). LAUNCH PROJECT is the `--path` each \
         server started with, not a limit on what it can open: any of them can be asked to open \
         any indexed project. A pid can be reused, so confirm one is still rem-graph with `{}` \
         before stopping it with `{}` — closing the client that launched it is cleaner.",
        servers.len(),
        mcp_identity_check_command(),
        mcp_stop_command()
    );
}

/// The platform-appropriate command a HUMAN runs to stop a listed process. See
/// [`cmd_mcp_list`] for why we only ever print this.
fn mcp_stop_command() -> &'static str {
    if cfg!(windows) {
        "taskkill /PID <pid> /F"
    } else {
        "kill <pid>"
    }
}

/// The platform-appropriate command that shows WHAT a pid actually is, printed
/// wherever we offer [`mcp_stop_command`].
///
/// Registry entries are PID-keyed and liveness is checked by pid alone, never by
/// process identity, so a stale entry whose pid was reused names an innocent
/// process. Decision A of the rev55 plan refuses to terminate BECAUSE identity is
/// unprovable here; presenting the pid as proven while handing over a stop
/// command would contradict that, so the user is asked to confirm it first.
fn mcp_identity_check_command() -> &'static str {
    if cfg!(windows) {
        "tasklist /FI \"PID eq <pid>\""
    } else {
        "ps -p <pid> -o command="
    }
}

/// PURE text generator for "a stdio MCP server may be holding this index
/// database" guidance. Inputs in, `String` out — no IO, no environment read, no
/// clock — which is what makes every branch unit-testable even though one of its
/// two call sites (the `RemoveDatabase` failure) cannot have its FAILURE driven
/// from a test (decision B of the rev55 plan: `RebuildFault` exposes no DB
/// removal hook, and a black-box attempt fails EARLIER, at database open).
///
/// `holders` is EVERY live registry entry, never a subset. A server's recorded
/// project is only its launch-time DEFAULT, not a capability boundary:
/// `crate::roots::resolve_project_arg` in `rem-graph-mcp` probes an absolute
/// per-call `projectPath` on its own merits and consults the launch default only
/// when no path was passed, so any live server can be asked to open any indexed
/// project's database. Narrowing by that field would therefore hide real holders —
/// exactly the Windows rebuild failure this guidance exists to explain. Every row
/// names its own launch project so a reader can still tell the rows apart.
///
/// `registry_unavailable` carries `(path, error)` when the registry could not be
/// read at all. An unreadable registry deliberately renders the SAME branch as an
/// empty one: informationally both mean "we found no holder and cannot prove there
/// is none", so the actionable advice is identical. The outage only adds a line
/// naming the path, so the user can still tell the two apart.
///
/// Timestamps are NOT rendered here: [`format_started_at`] reads the local UTC
/// offset, which would make this function impure and its output TZ-dependent.
/// The text points at `rem-graph mcp list` for start times instead.
fn index_holder_guidance(
    holders: &[rem_graph_daemon::mcp_registry::McpServerInfo],
    registry_unavailable: Option<(&str, &str)>,
) -> String {
    let mut out = String::new();
    if holders.is_empty() {
        out.push_str(
            "No rem-graph stdio MCP server is registered at all, but that does not prove none is \
             holding this index database:\n",
        );
        if let Some((path, error)) = registry_unavailable {
            out.push_str(&format!(
                "  - the stdio MCP registry at {path} could not be read ({error}), so this check \
                 cannot tell either way;\n  - even a readable registry can be empty because \
                 nothing has registered yet;\n"
            ));
        } else {
            out.push_str("  - nothing has registered yet, so the registry is empty;\n");
        }
        out.push_str(
            "  - codegraph 0.40.x and earlier never register at all, so they never appear here.\n",
        );
    } else {
        out.push_str(
            "Every registered rem-graph stdio MCP server is listed below — any of them may be \
             holding this index database open. Each row names the project the server was LAUNCHED \
             for, which is only its default: a client can ask any server to open a different \
             indexed project, so its launch project does not limit which index it may hold.\n",
        );
        for info in holders {
            let launched_for = match info.project.as_deref() {
                Some(project) => format!("launched for {project}"),
                None => "launched without --path, so it has no default project".to_string(),
            };
            out.push_str(&format!(
                "  - pid {} (rem-graph {}) — {launched_for}\n",
                info.pid, info.version
            ));
        }
        out.push_str(
            "That list only covers servers that register: codegraph 0.40.x and earlier never did.\n",
        );
    }
    out.push_str(&format!(
        "Look for `rem-graph serve --mcp` with your OS process tools (`pgrep -af 'rem-graph serve \
         --mcp'` on unix, `tasklist` or Task Manager on Windows). A registered pid is not proof of \
         identity — it may have been reused — so confirm it with `{}` before stopping the holder \
         with `{}`; closing the client that launched it is cleaner. `rem-graph mcp list` shows \
         every registered server with its start time.\n",
        mcp_identity_check_command(),
        mcp_stop_command()
    ));
    out
}

/// Every live stdio MCP registry entry, plus `(path, error)` when the registry
/// could not be read at all — the ONE read behind both holder diagnostics.
///
/// There is deliberately no project-narrowed variant. An entry's `project` is the
/// path its `serve --mcp` was LAUNCHED with, not the set of databases it can open:
/// a client passing an absolute `projectPath` reaches any indexed project
/// (`rem-graph-mcp/src/roots.rs`, `resolve_project_arg`). Filtering by that field
/// would drop genuine holders, which is precisely how a Windows rebuild came to
/// fail with no holder named.
fn mcp_live_entries() -> (
    Vec<rem_graph_daemon::mcp_registry::McpServerInfo>,
    Option<(String, String)>,
) {
    match rem_graph_daemon::mcp_registry::live_entries() {
        rem_graph_daemon::mcp_registry::RegistryRead::Available(entries) => (entries, None),
        rem_graph_daemon::mcp_registry::RegistryRead::Unavailable { path, error } => {
            (Vec::new(), Some((path.display().to_string(), error)))
        }
    }
}

/// Warn BEFORE the destructive rebuild when a registered stdio MCP server may
/// hold this project's index database. Advisory only: it never fails, never
/// changes the exit code, and prints nothing when there is no live server to name,
/// so a successful `index` against an empty registry emits its previous bytes
/// exactly.
///
/// Reports EVERY live server rather than the ones whose recorded project contains
/// `project`. That field is a launch-time default, not a boundary — see
/// [`mcp_live_entries`] — so narrowing by it silently drops the holder in the very
/// scenario this warning exists for: a server launched in one project that a
/// client has since asked to open this one. Over-warning costs a few stderr lines
/// before a destructive rebuild, and only when a server is actually registered;
/// under-warning costs the user the Windows failure with nobody named.
///
/// An unreadable registry stays SILENT here (a debug event only). It reports
/// nothing about a holder, and a line on every single `index` run would be noise
/// the user cannot act on; the same outage IS surfaced on the failure path, where
/// it finally matters.
fn warn_if_stdio_mcp_may_hold_index(project: &Path) {
    let (holders, unavailable) = mcp_live_entries();
    if holders.is_empty() {
        if let Some((path, error)) = unavailable {
            tracing::debug!(
                %path,
                %error,
                "could not read the stdio MCP registry before rebuilding this index"
            );
        }
        return;
    }
    eprintln!(
        "Warning: rebuilding the index for {} deletes its database files, and a process still \
         holding them makes that delete fail (the Windows failure mode).",
        project.display()
    );
    eprint!("{}", index_holder_guidance(&holders, None));
}

/// Append holder guidance to the CLI's presentation of a `RemoveDatabase`
/// failure — the exact Windows failure point, where `std::fs::remove_file` on an
/// open `rem-graph.db` cannot succeed. The store-layer message
/// (`cannot remove database artifact {path}: {source}`) is a statement of fact
/// and is left untouched; this only adds "who may be holding it, and how to stop
/// it" AFTER it, and the original error chain is neither wrapped nor swallowed.
///
/// Reports EVERY live registered server, exactly like the PRE-WARNING path — a
/// server's recorded project is only its launch default, so neither path may
/// filter on it (see [`mcp_live_entries`]). Two independent reasons converge here:
/// all this error hands us is a database path rather than the server instance
/// that owns an open handle. An over-inclusive list is strictly better than
/// hiding the actual holder, and each row names its own launch project so a
/// reader can still tell which is which.
///
/// Deliberately NOT integration-tested (decision B of the rev55 plan): the
/// private `RebuildFault` hook cannot inject a DB removal failure, and a
/// black-box attempt fails EARLIER, at database open. The text is covered by
/// [`index_holder_guidance`]'s unit tests; this wiring is confirmed by a
/// hands-on walk-through.
fn index_removal_holder_guidance(err: &anyhow::Error) -> Option<String> {
    err.chain().find_map(
        |cause| match cause.downcast_ref::<rem_graph_store::RebuildError>() {
            Some(rem_graph_store::RebuildError::RemoveDatabase { .. }) => Some(()),
            _ => None,
        },
    )?;
    let (holders, unavailable) = mcp_live_entries();
    let unavailable = unavailable
        .as_ref()
        .map(|(path, error)| (path.as_str(), error.as_str()));
    Some(index_holder_guidance(&holders, unavailable))
}

#[cfg(test)]
mod index_holder_guidance_tests {
    use super::{
        index_holder_guidance, index_removal_holder_guidance, mcp_identity_check_command,
        mcp_stop_command,
    };
    use rem_graph_daemon::mcp_registry::McpServerInfo;
    use std::path::PathBuf;

    fn entry(pid: u32, project: Option<&str>) -> McpServerInfo {
        McpServerInfo {
            pid,
            project: project.map(str::to_string),
            transport: "stdio".to_string(),
            started_at: 1_700_000_000_123,
            version: "0.41.0".to_string(),
        }
    }

    /// Branch A — every holder's PID is named, alongside the platform stop
    /// command a HUMAN runs (decision A: we print it, we never run it).
    #[test]
    fn with_holders_names_every_pid_and_the_stop_command() {
        let text =
            index_holder_guidance(&[entry(4321, Some("/work/alpha")), entry(9876, None)], None);

        assert!(
            text.contains("4321") && text.contains("9876"),
            "every holder pid must be named: {text:?}"
        );
        assert!(
            text.contains(mcp_stop_command()),
            "the platform stop command must be offered as guidance: {text:?}"
        );
        assert!(
            text.contains("/work/alpha"),
            "a pinned holder must name the project it serves: {text:?}"
        );
        assert!(
            text.contains("--path"),
            "a holder with no project must be explained (started without --path): {text:?}"
        );
        assert!(
            text.contains("does not limit which index"),
            "a row's project is the one its server was LAUNCHED for; presenting it as a limit on \
             what that server can open is the defect this text must not repeat: {text:?}"
        );
        assert!(
            text.contains("0.40.x"),
            "the registered set is not exhaustive; legacy builds never register: {text:?}"
        );
        assert!(
            !text.contains("does not prove"),
            "the found-a-holder branch must not read like the nothing-found one: {text:?}"
        );
        assert!(
            text.contains(mcp_identity_check_command()) && text.contains("reused"),
            "a registered pid is not proof of identity, so the user must be told to confirm \
             it before stopping it: {text:?}"
        );
        assert!(
            text.ends_with('\n'),
            "guidance is printed with `eprint!`, so it must end with a newline: {text:?}"
        );
    }

    /// Branch B, readable-but-empty — must name BOTH causes at once: nothing has
    /// registered yet, AND `<=0.40.x` never registers, so absence is not proof.
    #[test]
    fn without_holders_covers_empty_and_legacy_causes() {
        let text = index_holder_guidance(&[], None);

        assert!(
            text.contains("does not prove"),
            "absence of a registered holder must not be presented as proof: {text:?}"
        );
        assert!(
            text.contains("registered yet"),
            "cause 1: the registry may simply be empty: {text:?}"
        );
        assert!(
            text.contains("0.40.x"),
            "cause 2: legacy builds never register at all: {text:?}"
        );
        assert!(
            text.contains("rem-graph serve --mcp") && text.contains("OS process tools"),
            "the user must be told what to look for, and with what: {text:?}"
        );
        assert!(
            text.contains(mcp_stop_command()),
            "the platform stop command must be offered here too: {text:?}"
        );
        assert!(
            !text.contains("could not be read"),
            "a readable-but-empty registry must not be reported as an outage: {text:?}"
        );
        assert!(text.ends_with('\n'), "must end with a newline: {text:?}");
    }

    /// Branch B, unreadable — same actionable advice, plus the registry path and
    /// error so the outage is distinguishable from a genuinely empty registry.
    /// All THREE causes are spelled out here (unreadable / possibly-empty /
    /// legacy) so no reader concludes the check was authoritative.
    #[test]
    fn unreadable_registry_renders_the_nothing_found_branch_with_its_path() {
        let text = index_holder_guidance(
            &[],
            Some(("/state/rem-graph/mcp", "Not a directory (os error 20)")),
        );

        assert!(
            text.contains("/state/rem-graph/mcp") && text.contains("Not a directory (os error 20)"),
            "the outage must name the registry path and the error: {text:?}"
        );
        assert!(
            text.contains("could not be read"),
            "the outage must be stated as an outage: {text:?}"
        );
        assert!(
            text.contains("registered yet"),
            "a readable registry could ALSO have been empty; say so: {text:?}"
        );
        assert!(
            text.contains("0.40.x"),
            "legacy builds never register at all, outage or not: {text:?}"
        );
        assert!(
            text.contains("rem-graph serve --mcp") && text.contains(mcp_stop_command()),
            "the advice must stay actionable during an outage: {text:?}"
        );
        assert!(text.ends_with('\n'), "must end with a newline: {text:?}");
    }

    /// The FAILURE path must not narrow by the failing artifact's path because a
    /// server's launch project is informational and does not limit which project
    /// a later MCP request can open. An over-inclusive diagnostic beats hiding the
    /// actual holder.
    #[test]
    fn removal_guidance_reports_a_holder_pinned_outside_the_failing_artifact_path() {
        let dir =
            std::env::temp_dir().join(format!("cg-mcp-removal-{}-{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut env = crate::test_env::env_guard();
        env.set(
            rem_graph_daemon::mcp_registry::REM_GRAPH_MCP_REGISTRY_DIR,
            &dir,
        );

        let holder = entry(std::process::id(), Some("/unrelated/elsewhere"));
        rem_graph_daemon::mcp_registry::write_entry(&holder).unwrap();
        let err = anyhow::Error::new(rem_graph_store::RebuildError::RemoveDatabase {
            path: PathBuf::from("/work/project/.rem-graph/rem-graph.db"),
            source: std::io::Error::other("the process cannot access the file"),
        });

        let text = index_removal_holder_guidance(&err);

        drop(env);
        let _ = std::fs::remove_dir_all(&dir);

        let text = text.expect("a RemoveDatabase failure must carry holder guidance");
        assert!(
            text.contains(&holder.pid.to_string()) && text.contains("/unrelated/elsewhere"),
            "a live registered server must be reported even though the failing artifact does not \
             live under its project: {text:?}"
        );
    }
}

/// Render the running-servers table, or a "none" line when empty.
fn print_http_table(servers: &[rem_graph_daemon::http_registry::HttpServerInfo]) {
    if servers.is_empty() {
        println!("No HTTP MCP servers running.");
        return;
    }
    println!(
        "{:<22} {:>7} {:<7} {:<28} {:<25} LOG",
        "ADDR", "PID", "MODE", "PROJECT", "STARTED"
    );
    for info in servers {
        println!(
            "{:<22} {:>7} {:<7} {:<28} {:<25} {}",
            info.addr,
            info.pid,
            info.mode.as_str(),
            truncate_field(info.project.as_deref().unwrap_or("<global>"), 28),
            format_started_at(info.started_at),
            info.log_file.as_deref().unwrap_or("-"),
        );
    }
}

/// Truncate a display field to `max` chars, appending `…` when clipped, so the
/// table columns stay aligned for long project paths.
fn truncate_field(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    let keep = max.saturating_sub(1);
    let mut out: String = value.chars().take(keep).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod resolve_http_addr_tests {
    use super::resolve_http_addr;
    #[test]
    fn localhost_with_port_resolves_to_loopback() {
        let addr = resolve_http_addr("localhost:12025").expect("localhost:PORT must resolve");
        assert_eq!(addr.port(), 12025);
        assert!(
            addr.ip().is_loopback(),
            "localhost must resolve to a loopback address, got {addr}"
        );
    }

    #[test]
    fn ipv4_literal_resolves() {
        let addr = resolve_http_addr("127.0.0.1:8111").expect("127.0.0.1:PORT must resolve");
        assert_eq!(addr.port(), 8111);
        assert!(addr.ip().is_ipv4());
        assert!(addr.ip().is_loopback());
    }

    #[test]
    fn ipv6_bracketed_literal_resolves() {
        let addr = resolve_http_addr("[::1]:8111").expect("[::1]:PORT must resolve");
        assert_eq!(addr.port(), 8111);
        assert!(addr.ip().is_ipv6());
        assert!(addr.ip().is_loopback());
    }

    #[test]
    fn ipv6_unbracketed_literal_resolves() {
        // `::1:8111` is accepted by std's ToSocketAddrs (parsed as [::1]:8111).
        let addr = resolve_http_addr("::1:8111").expect("::1:8111 must resolve");
        assert_eq!(addr.port(), 8111);
        assert!(addr.ip().is_ipv6());
    }

    #[test]
    fn bogus_host_errors_with_actionable_message() {
        let err = resolve_http_addr("not a host").expect_err("bogus host must error");
        let msg = format!("{err:#}");
        assert!(
            msg.contains("--http-addr") && msg.contains("localhost"),
            "error must be actionable (mention --http-addr + localhost form): {msg}"
        );
    }

    #[test]
    fn missing_port_errors() {
        resolve_http_addr("localhost").expect_err("host with no port must error");
    }
}

#[cfg(test)]
mod normalize_lexical_tests {
    use super::{absolute_path, normalize_lexical};
    use std::path::{Path, PathBuf};

    #[test]
    fn cwd_dot_has_no_trailing_curdir_segment() {
        let normalized = absolute_path(".");
        assert!(
            normalized.is_absolute(),
            "absolute_path(.) must be absolute: {}",
            normalized.display()
        );
        assert!(
            !normalized.to_string_lossy().ends_with("/."),
            "absolute_path(.) must not carry a trailing /. segment: {}",
            normalized.display()
        );
        assert_eq!(
            normalized,
            std::env::current_dir().unwrap(),
            "absolute_path(.) must equal the cwd verbatim"
        );
    }

    #[test]
    fn already_clean_absolute_path_is_unchanged() {
        let clean = PathBuf::from("/tmp/rem-graph-project");
        assert_eq!(normalize_lexical(&clean), clean);
    }

    #[test]
    fn strips_curdir_and_folds_parentdir() {
        assert_eq!(
            normalize_lexical(Path::new("/a/./b/../c")),
            PathBuf::from("/a/c")
        );
        assert_eq!(
            normalize_lexical(Path::new("/a/b/.")),
            PathBuf::from("/a/b")
        );
    }
}

/// Whether `serve --mcp` should start background writer services (live watcher +
/// catch-up sync) for `project_root`.
///
/// An explicit `--path` pins query resolution but is not permission to create an
/// index namespace. Services therefore start only for an existing index root;
/// both bare and explicit launches against an unindexed project remain read-only
/// and leave `rem-graph init` as the sole creator of `.rem-graph`.
fn should_run_serve_services(_explicit_path: bool, project_root: &Path) -> bool {
    rem_graph_dir(project_root)
        .map(|directory| directory.is_dir())
        .unwrap_or(false)
}

fn serve_direct(
    project: Option<PathBuf>,
    project_root: &Path,
    no_watch: bool,
    explicit_path: bool,
) -> Result<()> {
    let run_services = should_run_serve_services(explicit_path, project_root);
    let _writer_guard = if run_services && should_run_daemon_services(project_root) {
        match rem_graph_daemon::try_acquire_writer_lock(project_root, "direct")? {
            rem_graph_daemon::WriterAcquireResult::Acquired(guard) => Some(guard),
            rem_graph_daemon::WriterAcquireResult::Taken { pid_path, existing } => {
                bail!(
                    "{}",
                    rem_graph_daemon::writer_lock_held_message(existing.as_ref(), &pid_path)
                );
            }
        }
    } else {
        None
    };
    // Watcher startup stays here (pre-handshake). Layer A
    // (`watch_disabled_reason`) already refuses to walk HOME / the filesystem
    // root, so a home-rooted launch never exhausts inotify. Restarting the
    // watcher against a project root adopted later from the `initialize` roots
    // (Layer B) would require McpServer to own the watcher lifecycle across
    // crates; it is deferred — the adopted root still serves tools and is
    // reconciled by the background catch-up sync, just without a live watch.
    // Skipped entirely for a bare serve from an unindexed cwd so the cwd is
    // never self-indexed (keeps it adoptable via roots/list).
    let _watcher = run_services.then(|| start_direct_watcher(project_root, no_watch));
    // Background catch-up of edits made while the server was down (#905). It runs
    // on a detached worker thread; `server.run` proceeds immediately so the FIRST
    // tools/call NEVER waits on the reconcile. Bind the flag to keep it alive (a
    // future status surface can read it); it is intentionally never awaited.
    // Skipped for a too-broad root ($HOME / filesystem root) — `sync_project_once`
    // there walks the entire home tree and pegs a CPU at 99% — and for a bare
    // serve from an unindexed cwd, where `Store::open` would otherwise create
    // `.rem-graph/` and race roots adoption (the real project root Zed reports
    // would then be rejected as "already indexed cwd").
    let _catch_up_done = (run_services && should_run_daemon_services(project_root))
        .then(|| spawn_catch_up(project_root));
    serve_direct_stdio(project, explicit_project_services(no_watch), None)
}

/// Serve the direct (pinned) stdio path through the rmcp [`RemGraphHandler`]
/// (the sole MCP transport). Blocks until stdin EOF. The broad-root/unindexed-cwd
/// adoption handoff keeps the hand-rolled path (`serve_direct_no_services` →
/// [`McpServer::run_until_adoption`]), since rmcp owns its read loop and cannot
/// hand the reader back to the adopted project's session. A session of a project
/// with a shared daemon passes `tool_forwarder`, which sends its tool calls to
/// that daemon; rmcp keeps the transport and answers the handshake itself.
fn serve_direct_stdio(
    project: Option<PathBuf>,
    project_services: Option<rem_graph_mcp::ProjectServiceBroker>,
    tool_forwarder: Option<rem_graph_mcp::ToolForwarder>,
) -> Result<()> {
    rem_graph_mcp::serve_stdio_rmcp_forwarding(project, project_services, tool_forwarder)
        .context("running rmcp MCP stdio server")
}

/// Lazy services for repositories selected by an explicit per-call
/// `projectPath`. The shared daemon owns the watcher; the MCP handler retains a
/// passive connection and waits for catch-up once per project/session. Explicit
/// `REM_GRAPH_NO_DAEMON=1` remains an opt-out from this daemon-backed behavior.
fn explicit_project_services(no_watch: bool) -> Option<rem_graph_mcp::ProjectServiceBroker> {
    (!daemon_opt_out()).then(|| rem_graph_daemon::project_service_broker(no_watch))
}

/// Serves MCP tools off any existing index WITHOUT starting the watcher,
/// daemon, or catch-up sync. Used when the resolved root is too broad
/// ($HOME / filesystem root), where background services would index the whole
/// home tree.
fn serve_direct_no_services(
    project: Option<PathBuf>,
    _project_root: &Path,
    no_watch: bool,
) -> Result<()> {
    // Owned `Stdin`/`Stdout` (both `Send + 'static`) so the reader handed back
    // on adoption can move into the rmcp session's tokio runtime, which the
    // borrowed `.lock()` guards (`!Send`) cannot.
    let reader = BufReader::new(io::stdin());
    let stdout = io::stdout();
    let mut server =
        McpServer::new_with_project_services(project, explicit_project_services(no_watch));
    match server
        .run_until_adoption(reader, &stdout)
        .context("running MCP stdio server until workspace adoption")?
    {
        RunUntilAdoption::Eof => Ok(()),
        RunUntilAdoption::Adopted {
            project_root,
            reader,
        } => serve_adopted_project(reader, stdout, project_root, no_watch),
        // MCP 2026-07-28: the rmcp handler answers the session, still with no
        // daemon, watcher or catch-up for the broad root.
        RunUntilAdoption::Inline { first_line, reader } => server
            .serve_inline(first_line, reader, stdout)
            .context("serving an MCP 2026-07-28 session at a too-broad root"),
    }
}

fn serve_adopted_project<R, W>(
    reader: R,
    writer: W,
    project_root: PathBuf,
    no_watch: bool,
) -> Result<()>
where
    R: BufRead + Send + 'static + Unpin,
    W: Write + Send + 'static + Unpin,
{
    if !start_daemon_for_adopted_root(&project_root, no_watch) {
        return rem_graph_mcp::rmcp_session::serve_session_rmcp_with_project_services(
            reader,
            writer,
            project_root,
            explicit_project_services(no_watch),
        )
        .context("running rmcp MCP stdio server for adopted project");
    }
    rem_graph_daemon::exit_when_orphaned();
    let _lease_keeper = rem_graph_daemon::keep_session_attached(project_root.clone(), no_watch);
    let forwarder = rem_graph_daemon::session_tool_forwarder();
    rem_graph_mcp::rmcp_session::serve_session_rmcp_forwarding(
        reader,
        writer,
        project_root,
        explicit_project_services(no_watch),
        forwarder,
    )
    .context("running rmcp MCP stdio server for adopted project")
}

/// Whether the adopted root has a shared daemon, running or just spawned.
fn start_daemon_for_adopted_root(project_root: &Path, no_watch: bool) -> bool {
    if daemon_opt_out() || is_daemon_internal() || !should_run_daemon_services(project_root) {
        return false;
    }
    if !rem_graph_dir(project_root)
        .map(|d| d.is_dir())
        .unwrap_or(false)
    {
        return false;
    }
    if daemon_already_running(project_root) {
        return true;
    }
    let spawned = spawn_shared_daemon_best_effort(project_root, no_watch);
    if spawned {
        tracing::info!(
            project = %project_root.display(),
            "started shared daemon for adopted project root"
        );
    }
    spawned
}

/// Whether daemon-style background services (detached daemon, file watcher,
/// catch-up sync) may run against `root`. Returns `false` for a too-broad root
/// ($HOME or the filesystem root); shares the decision with the watcher guard
/// via `rem_graph_watch::too_broad_root_reason`.
fn should_run_daemon_services(root: &Path) -> bool {
    rem_graph_watch::too_broad_root_reason(root).is_none()
}

fn guard_indexable_root(root: &Path) -> Result<()> {
    if let Some(reason) = rem_graph_watch::too_broad_root_reason(root) {
        bail!(
            "refusing to index {}: {reason}. Run `rem-graph init`/`index` inside a specific project directory instead.",
            root.display()
        );
    }
    Ok(())
}

/// Spawn a ONE-SHOT background catch-up sync that absorbs edits made while the
/// server was down (upstream colby `catchUpSync`, #905). Returns an
/// `Arc<AtomicBool>` flipped to `true` when the background sync finishes, so a
/// status surface could observe completion. The request path MUST NOT block on
/// it: this runs on a detached `std::thread` and is never joined on the
/// handshake / tool-call path.
fn spawn_catch_up(project_root: &Path) -> Arc<AtomicBool> {
    let done = Arc::new(AtomicBool::new(false));
    let thread_done = Arc::clone(&done);
    let root = project_root.to_path_buf();
    std::thread::spawn(move || {
        match rem_graph_watch::sync_project_once(&root) {
            Ok(outcome) => {
                let changed = outcome.files_reindexed + outcome.files_removed;
                if changed > 0 {
                    tracing::info!(
                        changed,
                        "caught up {changed} file(s) changed since last run"
                    );
                }
            }
            Err(err) => {
                tracing::warn!(error = %err, "catch-up sync failed");
            }
        }
        thread_done.store(true, Ordering::SeqCst);
    });
    done
}

fn start_direct_watcher(
    project_root: &Path,
    no_watch: bool,
) -> Option<rem_graph_watch::ProjectWatcher> {
    // Include/exclude, debounce, the enable flag, and extension overrides all come
    // from THIS project's own config (its resolved index root), so a direct serve
    // watches exactly the scope its own `index`/`sync` would.
    let mut opts = match rem_graph_watch::watch_options_for_project(project_root) {
        Ok(opts) => opts,
        Err(err) => {
            tracing::warn!(error = %err, "could not load project watch config; watcher disabled");
            return None;
        }
    };
    // An explicit `--no-watch` still wins over the project's `watch.enabled`.
    opts.no_watch = opts.no_watch || no_watch;
    opts.on_sync_complete = Some(std::sync::Arc::new(
        |outcome: rem_graph_watch::SyncOutcome| {
            tracing::info!(
                files_reindexed = outcome.files_reindexed,
                duration_ms = outcome.duration_ms,
                "auto-synced {} file(s) in {}ms",
                outcome.files_reindexed,
                outcome.duration_ms
            );
        },
    ));
    opts.on_degraded = Some(std::sync::Arc::new(|reason: String| {
        tracing::warn!(%reason, "file watcher degraded");
    }));
    opts.on_sync_error = Some(std::sync::Arc::new(|reason: String| {
        tracing::warn!(%reason, "file watcher warning");
    }));
    match rem_graph_watch::start_serve_watcher(project_root, opts) {
        Ok(Some(watcher)) => {
            tracing::info!("file watcher active — graph will auto-sync on changes");
            Some(watcher)
        }
        Ok(None) => {
            let reason = rem_graph_watch::watch_disabled_reason(project_root, no_watch)
                .unwrap_or_else(|| "watching disabled".to_string());
            tracing::info!(%reason, "file watcher disabled");
            None
        }
        Err(err) => {
            tracing::warn!(error = %err, "file watcher failed to start");
            None
        }
    }
}

/// `SpawnOrProxy` serve entry point. Every session keeps its own transport and
/// answers the MCP handshake itself; only its tool calls are offered to the
/// project's shared daemon, and one the daemon does not answer is answered in
/// this process. No request depends on the daemon staying alive. A session that
/// bridged bytes to the daemon instead lost the request that met a dead socket,
/// and the host waited out its idle timeout for it.
fn serve_spawn_or_proxy(
    project: Option<PathBuf>,
    project_root: &Path,
    no_watch: bool,
    explicit_path: bool,
) -> Result<()> {
    tracing::debug!(
        rendezvous = %describe_rendezvous(project_root),
        "serve_spawn_or_proxy: begin"
    );
    if !daemon_already_running(project_root) {
        return serve_cold_start(project, project_root, no_watch, explicit_path);
    }
    tracing::debug!("serve_spawn_or_proxy: the daemon is running");
    // The hello is read and the connection dropped before the session starts.
    let peer = rem_graph_daemon::recorded_socket_path(project_root)
        .and_then(|socket| rem_graph_daemon::attach_to_daemon(&socket))
        .map(|client| rem_graph_daemon::classify_daemon_hello(&client.hello));
    match peer {
        Ok(rem_graph_daemon::DaemonPeer::Same) => {}
        Ok(_) => match replace_older_daemon(project_root) {
            DaemonReplacement::Drained => {
                return serve_cold_start(project, project_root, no_watch, explicit_path);
            }
            DaemonReplacement::Kept(reason) => {
                // stdout carries JSON-RPC only; MCP hosts log stderr, so a
                // session that quietly stopped syncing is visible there.
                eprintln!("[RemGraph MCP] {READ_ONLY_SESSION_NOTICE}: {reason}.");
                return serve_direct_stdio(project, explicit_project_services(no_watch), None);
            }
        },
        Err(error) => {
            tracing::debug!(%error, "serve_spawn_or_proxy: the daemon did not answer");
            heal_stale_daemon_if_dead(project_root);
        }
    }
    serve_forwarding(project, project_root, no_watch)
}

/// The stderr notice of a session that serves reads while another process owns
/// the project's writer slot (upstream's `readOnlyFallback`).
const READ_ONLY_SESSION_NOTICE: &str = "Serving reads in-process without auto-sync";

/// Cold: kick off the shared daemon, then serve this session at once. The spawn
/// is best-effort and idempotent — the daemon's pid lock makes N concurrent cold
/// sessions converge on at most one daemon. We deliberately do NOT wait for it:
/// that prelude is exactly what blew past opencode's handshake timeout.
fn serve_cold_start(
    project: Option<PathBuf>,
    project_root: &Path,
    no_watch: bool,
    explicit_path: bool,
) -> Result<()> {
    if spawn_shared_daemon_best_effort(project_root, no_watch) {
        serve_forwarding(project, project_root, no_watch)
    } else {
        // If the child could not even be spawned, preserve the established
        // in-process fallback. It takes writer.pid itself, so two fallback
        // processes still cannot run competing watchers.
        serve_direct(project, project_root, no_watch, explicit_path)
    }
}

/// Serve a session of a project whose shared daemon is up or starting.
///
/// The daemon is the sole writer, so this process starts no watcher or catch-up
/// of its own (the dual-writer race #1740 guards against). It keeps the
/// project's index live, and a daemon with no client idle-exits, so the keeper
/// retains a passive lease for the life of the session and starts or re-attaches
/// a daemon with backoff when that lease is lost (upstream #2293).
///
/// Tool calls go to the daemon, which keeps the project's embeddings in memory,
/// so the machine holds one copy. Whenever it is not up, is another build or
/// fails a call, the session answers by itself.
fn serve_forwarding(project: Option<PathBuf>, project_root: &Path, no_watch: bool) -> Result<()> {
    rem_graph_daemon::exit_when_orphaned();
    let _lease_keeper =
        rem_graph_daemon::keep_session_attached(project_root.to_path_buf(), no_watch);
    serve_direct_stdio(
        project,
        explicit_project_services(no_watch),
        Some(rem_graph_daemon::session_tool_forwarder()),
    )
}

#[cfg(test)]
mod serve_mode_tests {
    use super::{
        ServeMode, debug_enabled, effective_log_level, emit_serve_startup_debug,
        guard_indexable_root, select_serve_mode, should_run_daemon_services,
        should_run_serve_services,
    };
    use crate::test_env::env_guard;
    use std::path::Path;

    #[test]
    fn debug_enabled_honors_truthy_values_only() {
        let mut env = env_guard();

        env.remove("REM_GRAPH_DEBUG");
        assert!(!debug_enabled(), "unset ⇒ off");
        env.set("REM_GRAPH_DEBUG", "1");
        assert!(debug_enabled(), "\"1\" ⇒ on");
        env.set("REM_GRAPH_DEBUG", "true");
        assert!(debug_enabled(), "\"true\" ⇒ on");
        env.set("REM_GRAPH_DEBUG", "0");
        assert!(!debug_enabled(), "\"0\" ⇒ off");
        env.set("REM_GRAPH_DEBUG", "yes");
        assert!(!debug_enabled(), "any other value ⇒ off");
    }

    #[test]
    fn effective_log_level_translates_rem_graph_debug_and_defers_to_rust_log() {
        let mut env = env_guard();

        // Given RUST_LOG unset and REM_GRAPH_DEBUG unset: config level is used verbatim.
        env.remove("RUST_LOG");
        env.remove("REM_GRAPH_DEBUG");
        assert_eq!(
            effective_log_level("info"),
            "info",
            "no knobs ⇒ config level"
        );

        // When REM_GRAPH_DEBUG=1 and RUST_LOG unset: level bumps to debug (back-compat).
        env.set("REM_GRAPH_DEBUG", "1");
        assert_eq!(
            effective_log_level("info"),
            "debug",
            "REM_GRAPH_DEBUG=1 ⇒ debug"
        );

        // When RUST_LOG is set: the base opens to trace so the EnvFilter is the
        // sole gate (the reload floor must not cap RUST_LOG upward).
        env.set("RUST_LOG", "warn");
        assert_eq!(
            effective_log_level("info"),
            "trace",
            "RUST_LOG set ⇒ base opens to trace; EnvFilter owns the gate"
        );
    }

    #[test]
    fn select_serve_mode_decision_order() {
        assert_eq!(select_serve_mode(true, false, true), ServeMode::Direct);
        assert_eq!(select_serve_mode(false, true, true), ServeMode::BeDaemon);
        assert_eq!(select_serve_mode(false, false, false), ServeMode::Direct);
        assert_eq!(
            select_serve_mode(false, false, true),
            ServeMode::SpawnOrProxy
        );
    }

    #[test]
    fn serve_services_gate_skips_unindexed_bare_cwd_but_runs_when_explicit_or_indexed() {
        let seq = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let unindexed =
            std::env::temp_dir().join(format!("cg-serve-gate-unidx-{}-{seq}", std::process::id()));
        let indexed =
            std::env::temp_dir().join(format!("cg-serve-gate-idx-{}-{seq}", std::process::id()));
        std::fs::create_dir_all(&unindexed).unwrap();
        std::fs::create_dir_all(indexed.join(".rem-graph")).unwrap();

        assert!(
            !should_run_serve_services(true, &unindexed),
            "explicit --path pins queries but must not create an index or writer namespace"
        );
        assert!(
            !should_run_serve_services(false, &unindexed),
            "bare serve from an unindexed cwd must NOT run services (keeps cwd adoptable)"
        );
        assert!(
            should_run_serve_services(false, &indexed),
            "an already-indexed cwd must keep services"
        );

        let _ = std::fs::remove_dir_all(&unindexed);
        let _ = std::fs::remove_dir_all(&indexed);
    }

    #[test]
    fn daemon_services_disabled_at_home_and_root_enabled_for_nested_project() {
        let mut env = env_guard();
        let home_key = if cfg!(windows) { "USERPROFILE" } else { "HOME" };

        let tmp = std::env::temp_dir().join(format!("cg-serve-home-{}", std::process::id()));
        let nested = tmp.join("workspace/ProdDir/AI/codegraph-rust");
        std::fs::create_dir_all(&nested).unwrap();
        env.set(home_key, &tmp);

        assert!(
            !should_run_daemon_services(&tmp),
            "$HOME must disable daemon services"
        );
        assert!(
            !should_run_daemon_services(Path::new("/")),
            "filesystem root must disable daemon services"
        );
        assert!(
            should_run_daemon_services(&nested),
            "a project nested under $HOME must keep daemon services"
        );

        env.assert_intact();
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn guard_indexable_root_rejects_home_and_root_allows_nested_project() {
        let mut env = env_guard();
        let home_key = if cfg!(windows) { "USERPROFILE" } else { "HOME" };

        let tmp = std::env::temp_dir().join(format!("cg-guard-home-{}", std::process::id()));
        let nested = tmp.join("workspace/proj");
        std::fs::create_dir_all(&nested).unwrap();
        env.set(home_key, &tmp);

        assert!(
            guard_indexable_root(&tmp).is_err(),
            "$HOME must be refused as an index root"
        );
        assert!(
            guard_indexable_root(Path::new("/")).is_err(),
            "filesystem root must be refused as an index root"
        );
        assert!(
            guard_indexable_root(&nested).is_ok(),
            "a project nested under $HOME must be indexable"
        );

        env.assert_intact();
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn emit_serve_startup_debug_runs_for_every_mode() {
        let root = std::env::temp_dir().join(format!("cg-serve-dbg-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for mode in [
            ServeMode::Direct,
            ServeMode::BeDaemon,
            ServeMode::SpawnOrProxy,
        ] {
            emit_serve_startup_debug(&root, true, false, &mode);
            emit_serve_startup_debug(&root, false, true, &mode);
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod prompt_hook_output_tests {
    use super::{
        CLAUDE_CODE_INLINE_HOOK_OUTPUT_LIMIT, PROMPT_HOOK_MAX_INJECT, cap_prompt_hook_injection,
        is_agent_message_wrapper, is_skeleton_explore_output, is_task_notification_wrapper,
    };

    #[test]
    fn skeleton_output_detector_requires_tail_hint_and_absence_of_source_section() {
        assert!(is_skeleton_explore_output(
            "## Exploration: Foo\n\n### Relevant Files & Symbols\n\n> Skeleton view (source omitted). Call `rem_graph_node(...)`.\n"
        ));
        assert!(
            !is_skeleton_explore_output(
                "## Exploration: Foo\n\n### Source Code\n\n> Skeleton view (source omitted). Call `rem_graph_node(...)`.\n"
            ),
            "presence of ### Source Code must disqualify skeleton labeling even if tail matches"
        );
        assert!(
            !is_skeleton_explore_output(
                "## Exploration: Foo\n\n> Skeleton view (source omitted). Mentioned in flow description.\n\n### Relationships\n- a -> b\n"
            ),
            "non-tail skeleton literal must not classify output as skeleton"
        );
    }

    #[test]
    fn high_tier_body_cap_stays_inline_and_preserves_utf8_boundaries() {
        assert_eq!(PROMPT_HOOK_MAX_INJECT, 9_000);
        assert_eq!(cap_prompt_hook_injection("short"), "short");

        let ascii = "a".repeat(PROMPT_HOOK_MAX_INJECT + 500);
        let capped = cap_prompt_hook_injection(&ascii);
        assert!(capped.starts_with(&"a".repeat(PROMPT_HOOK_MAX_INJECT)));
        assert!(capped.contains("truncated; call rem_graph_explore"));
        assert!(capped.len() < CLAUDE_CODE_INLINE_HOOK_OUTPUT_LIMIT);

        let unicode = "界".repeat(4_000);
        let capped = cap_prompt_hook_injection(&unicode);
        assert!(capped.is_char_boundary(capped.len()));
        assert!(capped.starts_with(&"界".repeat(PROMPT_HOOK_MAX_INJECT / 3)));
        assert!(capped.len() < CLAUDE_CODE_INLINE_HOOK_OUTPUT_LIMIT);
    }

    #[test]
    fn agent_message_gate_takes_only_a_prompt_that_is_the_whole_envelope() {
        assert!(is_agent_message_wrapper(
            "<agent-message from=\"explorer\">Found Foo() in a.ts</agent-message>"
        ));
        assert!(is_agent_message_wrapper(
            "\n <agent-message>report</agent-message>\n\n"
        ));
        assert!(is_agent_message_wrapper(
            "<agent-message\n  from=\"a\"\n>multi\nline</agent-message>"
        ));
        assert!(is_agent_message_wrapper("<agent-message></agent-message>"));
        assert!(!is_agent_message_wrapper(
            "Please explain <agent-message> and what calls Foo()"
        ));
        assert!(!is_agent_message_wrapper(
            "<agent-messages>report</agent-messages>"
        ));
        assert!(!is_agent_message_wrapper(
            "<agent-message from=\"a\">report</agent-message>\nNow explain Foo()"
        ));
        assert!(!is_agent_message_wrapper(
            "<agent-message from=\"a\">unterminated"
        ));
        assert!(!is_agent_message_wrapper("<agent-message from=\"a\""));
    }

    #[test]
    fn task_notification_gate_is_anchored_after_leading_whitespace_only() {
        assert!(is_task_notification_wrapper(
            "\n  <task-notification>finished calls Foo()</task-notification>"
        ));
        assert!(!is_task_notification_wrapper(
            "Please explain <task-notification> and its call flow"
        ));
        assert!(!is_task_notification_wrapper("<task-notification-extra>"));
        assert!(!is_task_notification_wrapper(
            "<task-notification>done</task-notification>\nNow explain how Foo() is called"
        ));
        assert!(!is_task_notification_wrapper(
            "<task-notification>unterminated"
        ));
        assert!(is_task_notification_wrapper(
            "<task-notification>done</task-notification>\n\n"
        ));
    }
}

fn cmd_unlock(path: Option<PathBuf>) -> Result<()> {
    let start = absolute_path(path.unwrap_or_else(|| PathBuf::from(".")));
    index_paths(&start)?;
    let project = resolve_project_path_optional(&start);
    warn_ancestor_index_retarget(&start, &project);
    let paths = index_paths(&project)?;
    let daemon_lock = rem_graph_daemon::daemon_pid_path(&project)?;
    let daemon_removed = daemon_lock.exists() && rem_graph_daemon::unlock_project(&project);
    let lock = paths.current_root().join("rem-graph.lock");
    let mut lock_removed = false;
    if lock.exists() {
        fs::remove_file(&lock).with_context(|| format!("removing {}", lock.display()))?;
        lock_removed = true;
    }
    if lock_removed || daemon_removed {
        println!("Removed lock file. You can now run indexing again.");
    } else {
        println!("No lock file found - nothing to do");
    }

    if matches!(
        Store::extraction_status(&paths),
        ExtractionStatus::Building { .. }
    ) {
        match IndexLease::acquire_shared_existing(
            &paths,
            std::time::Instant::now() + STATUS_LEASE_TIMEOUT,
            || false,
        ) {
            Ok(_lease) => {
                if matches!(
                    Store::extraction_status(&paths),
                    ExtractionStatus::Building { .. }
                ) {
                    if uninit_tombstone_present(&paths) {
                        println!(
                            "Index state remains building; no rollback was performed. Run `rem-graph init {}` to rebuild it.",
                            project.display()
                        );
                    } else {
                        println!(
                            "Index state remains building; no rollback was performed. Run `rem-graph index --force {}` to rebuild it (or `rem-graph init {}`).",
                            project.display(),
                            project.display()
                        );
                    }
                }
            }
            Err(rem_graph_store::IndexLeaseError::TimedOut { .. }) => {
                println!("Index build is still running; no recovery command was issued.");
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

fn cmd_callers(
    symbol: String,
    path: Option<PathBuf>,
    limit: usize,
    json_output: bool,
    strict: bool,
    file: Option<String>,
    include_imports: bool,
) -> Result<()> {
    let project = resolve_required_project(path)?;
    let store = open_store(&project)?;
    let report = related_report_for_symbol(
        &store,
        &project,
        &symbol,
        limit,
        Related::Callers,
        file.as_deref(),
        include_imports,
    )?;
    let godot = godot_honesty_for_symbol(&store, &project, &symbol)?;
    if json_output {
        let targets = report
            .definitions
            .iter()
            .flat_map(|definition| definition.roots.iter())
            .map(|node| definition_json(std::slice::from_ref(node))["definition"].clone())
            .collect::<Vec<_>>();
        print_json_pretty(&json!({
            "symbol": symbol,
            "targets": targets,
            "ambiguous": report.definitions.len() > 1,
            "aggregation": if report.definitions.len() > 1 { "union" } else { "definition" },
            "file": file,
            "filteredOut": report.filtered_out,
            "note": report.note,
            "definitions": related_definitions_json(&report, Related::Callers),
            "callers": related_union_json(&report, Related::Callers),
            "total": report.total,
            "limit": report.limit,
            "truncated": report.total > report.limit,
            "omittedImportOnlyFiles": report.omitted_import_only_files,
            "godotDynamic": godot.as_json(),
        }))?;
    } else {
        print_related_report("Callers", "callers", &symbol, &report, Related::Callers);
        godot.print_cli(!report.has_actual_callers);
    }
    if strict && report.union.is_empty() {
        bail!("rem-graph callers: no callers found for \"{symbol}\"");
    }
    Ok(())
}

fn cmd_callees(
    symbol: String,
    path: Option<PathBuf>,
    limit: usize,
    json_output: bool,
    strict: bool,
    file: Option<String>,
) -> Result<()> {
    let project = resolve_required_project(path)?;
    let store = open_store(&project)?;
    let report = related_report_for_symbol(
        &store,
        &project,
        &symbol,
        limit,
        Related::Callees,
        file.as_deref(),
        true,
    )?;
    if json_output {
        let targets = report
            .definitions
            .iter()
            .flat_map(|definition| definition.roots.iter())
            .map(|node| definition_json(std::slice::from_ref(node))["definition"].clone())
            .collect::<Vec<_>>();
        print_json_pretty(&json!({
            "symbol": symbol,
            "targets": targets,
            "ambiguous": report.definitions.len() > 1,
            "aggregation": if report.definitions.len() > 1 { "union" } else { "definition" },
            "file": file,
            "filteredOut": report.filtered_out,
            "note": report.note,
            "definitions": related_definitions_json(&report, Related::Callees),
            "callees": related_union_json(&report, Related::Callees),
            "total": report.total,
            "limit": report.limit,
            "truncated": report.total > report.limit,
        }))?;
    } else {
        print_related_report("Callees", "callees", &symbol, &report, Related::Callees);
    }
    if strict && report.union.is_empty() {
        bail!("rem-graph callees: no callees found for \"{symbol}\"");
    }
    Ok(())
}

/// The shared Godot reverse-referrer fan-out for `impact` and `affected`. A
/// `.tscn`/`.tres`/`project.godot` target owns no `file:` node, so its
/// referrers live only in the path-keyed reverse lanes. Fanning out to all
/// three — the 6-subkind `unresolved_refs` lane, the untagged `main_scene`
/// lane, and the loader `import:`-name lane — behind ONE helper keeps `impact`
/// and `affected` from diverging. Sorted + deduped; deterministic.
fn godot_reverse_referrers(store: &Store, file: &str) -> Result<Vec<String>> {
    let mut referrers = store.dependent_file_paths_unresolved(file)?;
    referrers.extend(store.dependent_file_paths_via_import_name(file)?);
    referrers.extend(store.dependent_file_paths_main_scene(file)?);
    referrers.sort();
    referrers.dedup();
    Ok(referrers)
}

fn cmd_impact(
    symbol: String,
    path: Option<PathBuf>,
    depth: usize,
    json_output: bool,
    strict: bool,
    file: Option<String>,
) -> Result<()> {
    let project = resolve_required_project(path)?;
    let store = open_store(&project)?;
    let depth = depth.clamp(1, 10);
    let matches = symbol_matches(&store, &project, &symbol)?;
    if matches.is_empty() {
        let message = lookup_symbol_not_found_message(&symbol);
        println!("{message}");
        if strict {
            bail!("rem-graph impact: symbol \"{symbol}\" not found");
        }
        bail!(message);
    }
    let exact_matches = exact_or_top_matches(&matches, &symbol);
    if exact_matches.is_empty() {
        bail!(lookup_symbol_not_found_message(&symbol));
    }
    let owned = exact_matches.into_iter().cloned().collect::<Vec<_>>();
    let grouped = group_definitions(&owned, file.as_deref());
    let note = grouped.filtered_out.then(|| {
        format!(
            "no definition of \"{symbol}\" matches file \"{}\" - showing all definitions instead",
            file.as_deref().unwrap_or_default()
        )
    });
    let traverser = GraphTraverser::new(&store);
    let definitions = grouped
        .groups
        .into_iter()
        .map(|roots| impact_definition_report(&store, &traverser, roots, depth))
        .collect::<Result<Vec<_>>>()?;

    let mut affected = Vec::new();
    let mut affected_seen = HashSet::new();
    let mut edge_seen = HashSet::new();
    let mut union_edges = Vec::new();
    let mut resource_referrers = BTreeSet::new();
    for definition in &definitions {
        for node in &definition.affected {
            let key = format!(
                "{}\0{}\0{}\0{}",
                node.kind.as_str(),
                node.file_path,
                node.name,
                node.start_line
            );
            if affected_seen.insert(key) {
                affected.push(node.clone());
            }
        }
        for edge in &definition.edges {
            let key = format!("{}\0{}\0{}", edge.source, edge.target, edge.kind.as_str());
            if edge_seen.insert(key) {
                union_edges.push(edge.clone());
            }
        }
        resource_referrers.extend(definition.resource_referrers.iter().cloned());
    }
    let godot = godot_honesty_for_symbol(&store, &project, &symbol)?;
    let (in_flows, flows_section) = flows::held_by(&project, &store, || {
        let mut held: Vec<Node> = definitions.iter().flat_map(|d| d.roots.clone()).collect();
        for id in definitions
            .iter()
            .flat_map(|d| d.affected_ids.iter().flatten())
        {
            held.extend(store.node_by_id(id)?);
        }
        Ok(held)
    });
    if json_output {
        let targets = definitions
            .iter()
            .flat_map(|definition| definition.roots.iter())
            .map(|node| definition_json(std::slice::from_ref(node))["definition"].clone())
            .collect::<Vec<_>>();
        let definition_json = definitions
            .iter()
            .map(|definition| {
                let mut value = crate::definition_json(&definition.roots);
                let object = value.as_object_mut().expect("definition JSON is object");
                object.insert("nodeCount".to_string(), json!(definition.affected.len()));
                object.insert(
                    "edgeCount".to_string(),
                    json!(definition.edges.len() + definition.resource_referrers.len()),
                );
                object.insert(
                    "resourceEdgeCount".to_string(),
                    json!(definition.resource_referrers.len()),
                );
                object.insert(
                    "affected".to_string(),
                    serde_json::Value::Array(
                        definition
                            .affected
                            .iter()
                            .zip(&definition.affected_ids)
                            .map(|(node, id)| {
                                let mut value = serde_json::to_value(node)
                                    .expect("affected node summary serializes");
                                if let Some(id) = id {
                                    value
                                        .as_object_mut()
                                        .expect("affected node summary is object")
                                        .insert("id".to_string(), json!(id));
                                }
                                value
                            })
                            .collect(),
                    ),
                );
                object.insert(
                    "edges".to_string(),
                    serde_json::to_value(&definition.edges).expect("impact edges serialize"),
                );
                value
            })
            .collect::<Vec<_>>();
        let mut answer = json!({
            "symbol": symbol,
            "depth": depth,
            "targets": targets,
            "ambiguous": definitions.len() > 1,
            "aggregation": if definitions.len() > 1 { "union" } else { "definition" },
            "file": file,
            "filteredOut": grouped.filtered_out,
            "note": note,
            "definitions": definition_json,
            "nodeCount": affected.len(),
            "edgeCount": union_edges.len() + resource_referrers.len(),
            "resourceEdgeCount": resource_referrers.len(),
            "affected": affected,
            "godotDynamic": godot.as_json(),
        });
        if !in_flows.is_empty() {
            answer["flows"] = in_flows.into();
        }
        print_json_pretty(&answer)?;
    } else {
        if let Some(note) = &note {
            println!("Note: {note}");
        }
        if definitions.len() > 1 {
            println!(
                "\nImpact of changing \"{symbol}\" - {} distinct definitions (each with its own blast radius; narrow with --file):",
                definitions.len()
            );
        }
        for definition in &definitions {
            let head = &definition.roots[0];
            if definitions.len() > 1 {
                println!(
                    "\n{} ({}) - {}:{} - {} affected symbols:\n",
                    head.qualified_name,
                    head.kind,
                    head.file_path,
                    head.start_line,
                    definition.affected.len()
                );
            } else {
                println!(
                    "\nImpact of changing \"{}\" - {} affected symbols:\n",
                    describe_symbol(&symbol, file.as_deref()),
                    definition.affected.len()
                );
                println!(
                    "{} ({}) - {}:{}\n",
                    head.qualified_name, head.kind, head.file_path, head.start_line
                );
            }
            print_by_file(&definition.affected);
        }
        godot.print_cli(affected.is_empty());
        if let Some(section) = flows_section {
            println!("\n{section}");
        }
    }
    Ok(())
}

fn cmd_probe(path: Option<PathBuf>, top_k: usize) -> Result<()> {
    let engine = rem_graph_mcp::RemGraphEngine::open(&resolve_required_project(path)?)?;
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        writeln!(out, "{}", engine.probe(&line?, top_k)?)?;
    }
    Ok(())
}

struct ExploreCliOpts {
    query: String,
    path: Option<PathBuf>,
    max_files: Option<usize>,
    mode: Option<&'static str>,
    max_chars: Option<usize>,
    json_output: bool,
}

fn cmd_explore(opts: ExploreCliOpts) -> Result<()> {
    let ExploreCliOpts {
        query,
        path,
        max_files,
        mode,
        max_chars,
        json_output,
    } = opts;
    let project = resolve_required_project(path)?;
    // Only what was given is sent: the engine owns defaults and validation.
    let mut args = json!({ "query": query });
    if let Some(max_files) = max_files {
        args["maxFiles"] = json!(max_files);
    }
    if let Some(mode) = mode {
        args["mode"] = json!(mode);
    } else if let Some(env_mode) = rem_graph_core::config::explore_mode_from_env() {
        args["mode"] = json!(env_mode.as_str());
    }
    if let Some(max_chars) = max_chars {
        args["maxChars"] = json!(max_chars);
    }
    let result = match call_via_daemon(
        &project,
        "rem_graph_explore",
        &args,
        DAEMON_TOOL_TIMEOUT,
        DAEMON_SPAWN_WAIT,
    ) {
        Some(result) => result,
        None => {
            // Load the embedding model before taking `IndexLease` so cold model
            // initialization never extends the shared lease hold for NL queries,
            // except on lexical single-token directory queries (which resolve via
            // SQLite `idx_l_files_path` without semantic search; rare slash-bearing
            // NL misses fall back to lazy mmap load under the shared read lease).
            if !rem_graph_mcp::is_dir_explore_query(&project, &query) {
                let _ = rem_graph_watch::chunks::semantic_model();
            }
            rem_graph_mcp::RemGraphEngine::open(&project)?.execute("rem_graph_explore", &args)
        }
    };
    print_engine_result("explore", &query, &result, json_output, false)
}

fn cmd_semantic(
    query: String,
    path: Option<PathBuf>,
    top_k: usize,
    max_snippet_lines: Option<usize>,
) -> Result<()> {
    let project = resolve_required_project(path)?;
    let mut args = json!({ "query": query, "topK": top_k });
    if let Some(lines) = max_snippet_lines {
        args["maxSnippetLines"] = json!(lines);
    }
    let result = match call_via_daemon(
        &project,
        "rem_graph_semantic",
        &args,
        DAEMON_TOOL_TIMEOUT,
        DAEMON_SPAWN_WAIT,
    ) {
        Some(result) => result,
        None => {
            // Load the embedding model before taking `IndexLease` so cold model
            // initialization never extends the shared lease hold.
            let _ = rem_graph_watch::chunks::semantic_model();
            rem_graph_mcp::RemGraphEngine::open(&project)?.execute("rem_graph_semantic", &args)
        }
    };
    print_engine_result("semantic", &query, &result, false, false)
}

struct NodeCliOpts {
    targets: Vec<String>,
    path: Option<PathBuf>,
    file: Option<String>,
    symbols_only: bool,
    full_signatures: bool,
    offset: Option<usize>,
    limit: Option<usize>,
    no_trail: bool,
    max_chars: Option<usize>,
    json_output: bool,
    strict: bool,
}

fn looks_like_project_path_arg(arg: &str, project_flag_given: bool) -> bool {
    if matches!(arg, "." | "..") {
        return true;
    }
    let p = Path::new(arg);
    if p.join(".rem-graph").exists() {
        return true;
    }
    if !project_flag_given || arg.contains(['/', '\\']) {
        return p.is_dir();
    }
    false
}

fn cmd_node(opts: NodeCliOpts) -> Result<()> {
    let NodeCliOpts {
        targets,
        path,
        file,
        symbols_only,
        full_signatures,
        offset,
        limit,
        no_trail,
        max_chars,
        json_output,
        strict,
    } = opts;

    if offset == Some(0) {
        bail!("rem-graph node: --offset must be >= 1");
    }

    // Preserve the positional project-path guardrail: reject `rem-graph node Foo .`
    // before opening the store so forgetting `-p` never silently searches for ".".
    // When `-p/--path` is already given, allow bare symbol names that happen to
    // share a name with a directory in CWD (unless they contain `.rem-graph` or
    // a path separator). Headings of a pinned Markdown file may contain `/` and
    // name a real directory, so with `-p` only the unambiguous `.`/`..` remain.
    if targets.len() > 1 {
        let project_flag_given = path.is_some();
        let headings = project_flag_given
            && file
                .as_deref()
                .is_some_and(rem_graph_mcp::is_markdown_target);
        for target in &targets {
            let heading = headings && !matches!(target.as_str(), "." | "..");
            if !heading && looks_like_project_path_arg(target, project_flag_given) {
                bail!(
                    "rem-graph node: \"{target}\" looks like a project directory — pass the project with `-p/--path`, not as a positional argument"
                );
            }
        }
    }

    let project = resolve_required_project(path)?;
    let engine = rem_graph_mcp::RemGraphEngine::open(&project)?;
    let has_file_flags = symbols_only || full_signatures || offset.is_some() || limit.is_some();

    let mut args = if targets.len() > 1 {
        if has_file_flags {
            bail!(
                "rem-graph node: --symbols-only, --offset, and --limit apply to file mode (one file target) only"
            );
        }
        // With `-f` every target is a symbol or heading inside that file, so a
        // `/` in one (`API / Auth`) does not make it a file.
        if file.is_none()
            && let Some(file_target) = engine.first_file_target(&targets)?
        {
            bail!(
                "rem-graph node: multiple targets are supported for symbols only (\"{file_target}\" looks like a file; pass `-f <file>` to pin symbols, or Markdown headings, to a file)"
            );
        }
        let mut obj = serde_json::Map::new();
        obj.insert("symbols".to_string(), json!(targets));
        if let Some(f) = &file {
            obj.insert("file".to_string(), json!(f));
        }
        if no_trail {
            obj.insert("trail".to_string(), json!(false));
        }
        serde_json::Value::Object(obj)
    } else {
        let target = &targets[0];
        if let Some(f) = &file {
            if has_file_flags {
                bail!(
                    "rem-graph node: --symbols-only, --offset, and --limit cannot be combined with `-f/--file` symbol pin"
                );
            }
            let mut obj = serde_json::Map::new();
            obj.insert("symbol".to_string(), json!(target));
            obj.insert("file".to_string(), json!(f));
            if no_trail {
                obj.insert("trail".to_string(), json!(false));
            }
            serde_json::Value::Object(obj)
        } else if engine.first_file_target(&targets)?.is_some() {
            if no_trail {
                bail!("rem-graph node: --no-trail applies to symbol mode only");
            }
            let mut obj = serde_json::Map::new();
            obj.insert("file".to_string(), json!(target));
            if symbols_only {
                obj.insert("symbolsOnly".to_string(), json!(true));
            }
            if full_signatures {
                obj.insert("fullSignatures".to_string(), json!(true));
            }
            if let Some(off) = offset {
                obj.insert("offset".to_string(), json!(off));
            }
            if let Some(lim) = limit {
                obj.insert("limit".to_string(), json!(lim));
            }
            serde_json::Value::Object(obj)
        } else {
            if has_file_flags {
                bail!(
                    "rem-graph node: --symbols-only, --offset, and --limit apply to file mode only (\"{target}\" is not an indexed or Markdown file)"
                );
            }
            let mut obj = serde_json::Map::new();
            obj.insert("symbol".to_string(), json!(target));
            if no_trail {
                obj.insert("trail".to_string(), json!(false));
            }
            serde_json::Value::Object(obj)
        }
    };

    if let Some(cap) = max_chars
        && let Some(obj) = args.as_object_mut()
    {
        obj.insert("maxChars".to_string(), json!(cap));
    }

    let query_label = targets.join(", ");
    let result = engine.execute("rem_graph_node", &args);
    print_engine_result("node", &query_label, &result, json_output, strict)
}

/// Render an MCP-engine `ToolResult` for a CLI subcommand: the plain rendered
/// text (matching the MCP tool byte-for-byte), or a `{command, query, output,
/// isError}` JSON envelope under `--json`. A tool-level error exits non-zero so
/// scripts can detect a failed lookup.
fn print_engine_result(
    command: &str,
    query: &str,
    result: &rem_graph_mcp::protocol::ToolResult,
    json_output: bool,
    strict: bool,
) -> Result<()> {
    let text = result
        .content
        .iter()
        .map(|c| c.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let is_error = result.is_error.unwrap_or(false);
    if json_output {
        print_json_pretty(&json!({
            "command": command,
            "query": query,
            "output": text,
            "isError": is_error,
        }))?;
    } else {
        println!("{text}");
    }
    if is_error {
        bail!("rem-graph {command} failed: {text}");
    }
    if strict && result.not_found.unwrap_or(false) {
        bail!("rem-graph {command}: \"{query}\" not found");
    }
    Ok(())
}

fn cmd_affected(
    files: Vec<String>,
    path: Option<PathBuf>,
    depth: usize,
    filter: Option<String>,
) -> Result<()> {
    let project = resolve_required_project(path)?;
    let store = open_store(&project)?;
    if files.is_empty() {
        println!("No files provided. Use file arguments.");
        return Ok(());
    }
    let mut affected = HashSet::new();
    let mut traversed = HashSet::new();
    for file in &files {
        if is_test_file(file, filter.as_deref()) {
            affected.insert(file.clone());
            continue;
        }
        let mut queue = VecDeque::from([(file.clone(), 0usize)]);
        let mut visited = HashSet::from([file.clone()]);
        while let Some((current, current_depth)) = queue.pop_front() {
            if current_depth >= depth {
                continue;
            }
            let mut dependents = store.dependent_file_paths(&current)?;
            dependents.extend(godot_reverse_referrers(&store, &current)?);
            dependents.sort();
            dependents.dedup();
            for dependent in dependents {
                if !visited.insert(dependent.clone()) {
                    continue;
                }
                traversed.insert(dependent.clone());
                if is_test_file(&dependent, filter.as_deref()) {
                    affected.insert(dependent);
                } else {
                    queue.push_back((dependent, current_depth + 1));
                }
            }
        }
    }
    let mut sorted = affected.iter().cloned().collect::<Vec<_>>();
    sorted.sort();
    let affected_files = traversed
        .iter()
        .chain(affected.iter())
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    print_json_pretty(&json!({
        "changedFiles": files,
        "affectedTests": sorted,
        "affectedFiles": affected_files,
        "totalDependentsTraversed": traversed.len(),
    }))?;
    Ok(())
}

fn cmd_check(path: Option<PathBuf>, json_output: bool) -> Result<()> {
    let project = resolve_required_project(path)?;
    let store = open_store(&project)?;
    let traverser = GraphTraverser::new(&store);
    let cycles = traverser.find_circular_dependencies()?;
    if json_output {
        print_json_pretty(&json!({ "cycles": cycles }))?;
    } else if cycles.is_empty() {
        println!("No circular dependencies found");
    } else {
        println!("\nFound {} circular dependencies:\n", cycles.len());
        for cycle in &cycles {
            let mut chain = cycle.clone();
            if let Some(first) = cycle.first() {
                chain.push(first.clone());
            }
            println!("  {}", chain.join(" \u{2192} "));
        }
    }
    Ok(())
}

fn audit_prefix_keep(path: &str, include: &[String], exclude: &[String]) -> bool {
    let normalized = path.replace('\\', "/");
    let under = |prefix: &String| normalized.starts_with(&prefix.replace('\\', "/"));
    if !include.is_empty() && !include.iter().any(under) {
        return false;
    }
    !exclude.iter().any(under)
}

struct AuditArgs {
    path: Option<PathBuf>,
    orphans: bool,
    dangling: bool,
    impact: Option<String>,
    verify_plan: bool,
    include: Vec<String>,
    exclude: Vec<String>,
    json_output: bool,
}

fn cmd_audit(args: AuditArgs) -> Result<()> {
    let AuditArgs {
        path,
        orphans,
        dangling,
        impact,
        verify_plan,
        include,
        exclude,
        json_output,
    } = args;
    if !orphans && !dangling && impact.is_none() {
        bail!("audit requires at least one of --orphans, --dangling, --impact <path>");
    }
    let project = resolve_required_project(path)?;
    let store = open_store(&project)?;
    let traverser = GraphTraverser::new(&store);

    let mut orphan_list = if orphans {
        traverser.find_orphan_resources()?
    } else {
        Vec::new()
    };
    orphan_list.retain(|o| audit_prefix_keep(&o.file_path, &include, &exclude));
    let mut dangling_list = if dangling {
        traverser.find_dangling_references(&project)?
    } else {
        Vec::new()
    };
    dangling_list.retain(|d| audit_prefix_keep(&d.from_file, &include, &exclude));
    let impact_result = match &impact {
        Some(changed) => {
            let normalized = normalize_impact_input(changed, &project);
            let mut result = traverser.resource_impact(&normalized)?;
            result
                .affected
                .retain(|a| audit_prefix_keep(&a.from_file, &include, &exclude));
            Some(result)
        }
        None => None,
    };

    if json_output {
        let mut out = serde_json::Map::new();
        if orphans {
            out.insert("orphans".to_string(), json!(orphan_list));
        }
        if dangling {
            out.insert("dangling".to_string(), json!(dangling_list));
        }
        if let Some(result) = &impact_result {
            out.insert("impact".to_string(), json!(result));
            if let Some(note) = empty_impact_note(result) {
                out.insert("note".to_string(), json!(note));
            }
            if verify_plan {
                out.insert("verifyPlan".to_string(), json!(verify_plan_view(result)));
            }
        }
        print_json_pretty(&serde_json::Value::Object(out))?;
        return Ok(());
    }

    if orphans {
        print_audit_orphans(&orphan_list);
    }
    if dangling {
        print_audit_dangling(&dangling_list);
    }
    if let Some(result) = &impact_result {
        print_audit_impact(result);
        if verify_plan {
            print_verify_plan(&verify_plan_view(result));
        }
    }
    Ok(())
}

/// Derived load/open plan for one impact result: the `.gd` scripts to reload and
/// `.tscn` scenes to reopen that reference the changed path, plus per-site reasons.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VerifyPlan {
    changed: String,
    load_scripts: Vec<String>,
    load_resources: Vec<String>,
    open_scenes: Vec<String>,
    reasons: Vec<VerifyReason>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VerifyReason {
    file: String,
    line: i64,
    edge_kind: String,
    target: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    edge_subkind: Option<String>,
}

/// Normalize a raw `audit --impact <changed>` value into the project-relative,
/// `/`-separated form that `resource_impact` expects. Strict order: strip a
/// leading `res://` FIRST (so a `res://…` value is never mistaken for an
/// absolute path), then a leading `./` or `.\`, then convert `\` to `/`. If the
/// result is an OS-absolute path under the project root, make it relative; an
/// absolute path outside the root passes through unchanged (yields an empty
/// impact rather than an error).
fn normalize_impact_input(changed: &str, project: &Path) -> String {
    let mut s = changed;
    if let Some(rest) = s.strip_prefix("res://") {
        s = rest;
    }
    if let Some(rest) = s.strip_prefix("./").or_else(|| s.strip_prefix(".\\")) {
        s = rest;
    }
    let s = s.replace('\\', "/");
    let candidate = Path::new(&s);
    if candidate.is_absolute()
        && let Ok(rel) = candidate.strip_prefix(project)
    {
        return rel.to_string_lossy().replace('\\', "/");
    }
    s
}

fn verify_plan_view(impact: &rem_graph_graph::graph::ResourceImpact) -> VerifyPlan {
    let mut load_scripts: Vec<String> = Vec::new();
    let mut load_resources: Vec<String> = Vec::new();
    let mut open_scenes: Vec<String> = Vec::new();
    let mut reasons: Vec<VerifyReason> = Vec::new();
    if impact.changed.ends_with(".gd") {
        load_scripts.push(res_path(&impact.changed));
    } else if impact.changed.ends_with(".tres") || impact.changed.ends_with(".res") {
        load_resources.push(res_path(&impact.changed));
    } else if impact.changed.ends_with(".tscn") {
        open_scenes.push(res_path(&impact.changed));
    }
    for affected in &impact.affected {
        if affected.from_file.ends_with(".gd") {
            load_scripts.push(res_path(&affected.from_file));
        } else if affected.from_file.ends_with(".tres") || affected.from_file.ends_with(".res") {
            load_resources.push(res_path(&affected.from_file));
        } else if affected.from_file.ends_with(".tscn") {
            open_scenes.push(res_path(&affected.from_file));
        }
        reasons.push(VerifyReason {
            file: affected.from_file.clone(),
            line: affected.line,
            edge_kind: affected.edge_kind.clone(),
            target: affected.target.clone(),
            edge_subkind: affected.edge_subkind.clone(),
        });
    }
    load_scripts.sort();
    load_scripts.dedup();
    load_resources.sort();
    load_resources.dedup();
    open_scenes.sort();
    open_scenes.dedup();
    VerifyPlan {
        changed: impact.changed.clone(),
        load_scripts,
        load_resources,
        open_scenes,
        reasons,
    }
}

fn res_path(rel: &str) -> String {
    format!("res://{}", rel.replace('\\', "/"))
}

/// The static boundary note for an EMPTY impact on a Godot resource/script path:
/// "nothing references X" is not proof of zero use (data-driven numeric-id/DSL
/// refs are not followed). `None` when the impact is non-empty or the path is not
/// a Godot resource/script.
fn empty_impact_note(impact: &rem_graph_graph::graph::ResourceImpact) -> Option<String> {
    if !impact.affected.is_empty() {
        return None;
    }
    if !is_godot_resource_path(&impact.changed) {
        return None;
    }
    Some(
        "no static references found; godot data-driven numeric-id/DSL references are not included by default"
            .to_string(),
    )
}

fn is_godot_resource_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".tres")
        || lower.ends_with(".tscn")
        || lower.ends_with(".res")
        || lower.ends_with(".gd")
}

/// Whether a matched `impact` node names a Godot RESOURCE whose reverse
/// referrers should fold into the impact set — as opposed to a symbol that
/// merely lives in a Godot file. A `.tscn`/`.tres`/`.res` owns no `file:` node,
/// so its ONLY node is a scene-level `Constant` (the whole-resource target); a
/// `.gd` folds only when the matched node is its `file:` node (a whole-file
/// target), never when it is a symbol (function/class) inside that script — that
/// would wrongly attach the script's scene/autoload referrers to a symbol-level
/// query.
fn is_godot_resource_target_node(node: &rem_graph_core::types::Node) -> bool {
    if !is_godot_resource_path(&node.file_path) {
        return false;
    }
    let lower = node.file_path.to_ascii_lowercase();
    if lower.ends_with(".gd") {
        return node.kind == NodeKind::File;
    }
    true
}

fn print_audit_orphans(orphans: &[rem_graph_graph::graph::OrphanResource]) {
    if orphans.is_empty() {
        println!("No orphan resources found");
    } else {
        println!("\nFound {} orphan resources:\n", orphans.len());
        for orphan in orphans {
            print!("  {} [{}]", orphan.file_path, orphan.confidence);
            if let Some(note) = &orphan.note {
                print!(" \u{2014} {note}");
            }
            println!();
        }
    }
}

fn print_audit_dangling(dangling: &[rem_graph_graph::graph::DanglingRef]) {
    if dangling.is_empty() {
        println!("No dangling references found");
    } else {
        println!("\nFound {} dangling references:\n", dangling.len());
        for reference in dangling {
            println!(
                "  {}:{} \u{2192} {} ({})",
                reference.from_file, reference.line, reference.target_path, reference.kind
            );
        }
    }
}

fn print_audit_impact(impact: &rem_graph_graph::graph::ResourceImpact) {
    if impact.affected.is_empty() {
        println!("\nNothing references {}", impact.changed);
        if let Some(note) = empty_impact_note(impact) {
            println!("  note: {note}");
        }
    } else {
        println!(
            "\n{} is referenced by {} site(s):\n",
            impact.changed,
            impact.affected.len()
        );
        for affected in &impact.affected {
            match &affected.edge_subkind {
                Some(subkind) => println!(
                    "  {}:{} ({}/{})",
                    affected.from_file, affected.line, affected.edge_kind, subkind
                ),
                None => println!(
                    "  {}:{} ({})",
                    affected.from_file, affected.line, affected.edge_kind
                ),
            }
        }
    }
}

fn print_verify_plan(plan: &VerifyPlan) {
    println!("\nverify-plan for {}:", plan.changed);
    println!("  loadScripts ({}):", plan.load_scripts.len());
    for script in &plan.load_scripts {
        println!("    {script}");
    }
    println!("  loadResources ({}):", plan.load_resources.len());
    for resource in &plan.load_resources {
        println!("    {resource}");
    }
    println!("  openScenes ({}):", plan.open_scenes.len());
    for scene in &plan.open_scenes {
        println!("    {scene}");
    }
}

fn cmd_export(path: Option<PathBuf>, out: Option<PathBuf>, no_centrality: bool) -> Result<()> {
    let project = resolve_required_project(path)?;
    let store = open_store(&project)?;
    let graph = rem_graph_graph::export::node_link_graph_opts(&store, !no_centrality)?;
    let rendered = serde_json::to_string_pretty(&graph)?;
    match out {
        Some(out_path) => {
            fs::write(&out_path, rendered.as_bytes())
                .with_context(|| format!("writing graph export to {}", out_path.display()))?;
            let counts = store.counts()?;
            eprintln!(
                "Exported {} nodes / {} edges to {}",
                counts.node_count,
                counts.edge_count,
                out_path.display()
            );
        }
        None => println!("{rendered}"),
    }
    Ok(())
}

#[derive(Debug)]
struct IndexSummary {
    files_indexed: i64,
    files_skipped: i64,
    files_errored: i64,
    files_skipped_unsupported: i64,
    top_unsupported_extensions: Vec<(String, usize)>,
    nodes_created: i64,
    edges_created: i64,
    duration_ms: i64,
    warnings: Vec<String>,
}

// Progress is a pure side effect: it only counts/displays and never gates,
// reorders, or alters extraction, so golden byte-equivalence is preserved. It
// draws to stderr (stdout carries JSON / golden output) and is hidden when
// stderr is not a TTY or `--quiet`, so CI logs and pipes stay clean.
fn progress_bar(len: u64, quiet: bool, template: &str) -> ProgressBar {
    if quiet || !io::stderr().is_terminal() {
        return ProgressBar::hidden();
    }
    let bar = ProgressBar::with_draw_target(Some(len), ProgressDrawTarget::stderr());
    if let Ok(style) = ProgressStyle::with_template(template) {
        bar.set_style(style.progress_chars("=>-"));
    }
    bar
}

fn spinner(quiet: bool, template: &str) -> ProgressBar {
    if quiet || !io::stderr().is_terminal() {
        return ProgressBar::hidden();
    }
    let bar = ProgressBar::with_draw_target(None, ProgressDrawTarget::stderr());
    if let Ok(style) = ProgressStyle::with_template(template) {
        bar.set_style(style);
    }
    bar.enable_steady_tick(std::time::Duration::from_millis(100));
    bar
}

// A labeled phase spinner that ticks while running. `finish_phase` retains a
// "✓ <label> (<elapsed>)" summary line on stderr (vs finish_and_clear which
// wipes it); gated like the other indicators.
fn phase_spinner(label: &str, quiet: bool) -> ProgressBar {
    if quiet || !io::stderr().is_terminal() {
        return ProgressBar::hidden();
    }
    let bar = ProgressBar::with_draw_target(None, ProgressDrawTarget::stderr());
    if let Ok(style) = ProgressStyle::with_template("{spinner:.green} {msg}") {
        bar.set_style(style);
    }
    bar.set_message(label.to_string());
    bar.enable_steady_tick(std::time::Duration::from_millis(100));
    bar
}

fn finish_phase(bar: &ProgressBar, label: &str) {
    if bar.is_hidden() {
        return;
    }
    let elapsed = format_duration(bar.elapsed().as_millis() as i64);
    if let Ok(style) = ProgressStyle::with_template("{msg}") {
        bar.set_style(style);
    }
    bar.abandon_with_message(format!("✓ {label} ({elapsed})"));
}

fn index_project(
    project: &Path,
    kind: rem_graph_store::RebuildKind,
    drop_layers: bool,
    diagnostics: &DiagnosticArgs,
    command: &'static str,
) -> Result<IndexSummary> {
    index_project_inner(
        project,
        kind,
        false,
        false,
        drop_layers,
        diagnostics,
        command,
    )
}

/// Owns one destructive v2 rebuild for the whole full-index body.
///
/// `begin` acquires the single outer exclusive `IndexLease`, classifies under it,
/// publishes `phase=building`, removes the previous database files, and opens
/// the fresh write-capable target. [`Self::finish`] is the EXPLICIT FALLIBLE
/// completion path required by the frozen plan (lines 548-556): under the same
/// retained lease it restores the shared `synchronous=NORMAL` durability, runs the
/// final checkpoint + compaction, stamps extraction version 2, checkpoints that
/// stamp into the main database file, closes the final SQLite connection, and only
/// then publishes `phase=current` (removing a tombstone solely for a successful
/// explicit `init`). Every failure propagates.
///
/// `Drop` is emergency best-effort cleanup only: it can never publish `Current`,
/// so an index that bails out early via `?` leaves the namespace `phase=building`
/// — unreadable and fail-closed — and a rerun rebuilds it from scratch.
/// `Self::finish` consumes the guard, which is what disarms that fallback.
struct BulkIndexPragmaGuard {
    rebuild: Option<rem_graph_store::ActiveFullRebuild>,
}

/// Bounded wall-clock budget for acquiring the one outer exclusive lease. Never a
/// blocking wait: `IndexLease` polls `try_lock` against this monotonic deadline.
const REBUILD_LEASE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
const READ_LEASE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
const STATUS_LEASE_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(100);

impl BulkIndexPragmaGuard {
    fn begin(
        paths: &rem_graph_core::IndexPaths,
        kind: rem_graph_store::RebuildKind,
        drop_layers: bool,
    ) -> Result<Self> {
        let deadline = std::time::Instant::now() + REBUILD_LEASE_TIMEOUT;
        let rebuild = if drop_layers {
            rem_graph_store::begin_full_rebuild_dropping_layers(paths, kind, deadline, || false)?
        } else {
            rem_graph_store::begin_full_rebuild(paths, kind, deadline, || false)?
        };
        let rebuild = rebuild.open_store()?;
        Ok(Self {
            rebuild: Some(rebuild),
        })
    }

    fn finish(mut self) -> Result<()> {
        let rebuild = self
            .rebuild
            .take()
            .expect("a rebuild guard is finished at most once");
        rebuild.finish().map_err(Into::into)
    }
}

impl std::ops::Deref for BulkIndexPragmaGuard {
    type Target = rem_graph_store::ActiveFullRebuild;

    fn deref(&self) -> &Self::Target {
        self.rebuild
            .as_ref()
            .expect("the CLI guard owns its active rebuild until finish")
    }
}

impl std::ops::DerefMut for BulkIndexPragmaGuard {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.rebuild
            .as_mut()
            .expect("the CLI guard owns its active rebuild until finish")
    }
}

impl Drop for BulkIndexPragmaGuard {
    fn drop(&mut self) {
        if let Some(rebuild) = self.rebuild.take() {
            // No publication happens here by construction: the namespace stays
            // `phase=building`, so nothing can read a half-built graph.
            tracing::warn!(
                root = %rebuild.paths().current_root().display(),
                "full index did not finalize; index remains phase=building and unreadable",
            );
        }
    }
}

/// Transparent huge pages off for this process while a full index runs (W10-07).
///
/// mimalloc asks for huge pages for its own memory, and a full index runs one
/// heap per worker thread: each then holds whole 2 MiB pages, up to twice a
/// small project's memory at 32 threads. A short command's small heap takes far
/// fewer page faults with them, so only the index body turns them off. Pages
/// already in place stay as they are, and the processes the index starts
/// inherit the setting. The guard turns them back on only if it turned them
/// off: a setting the process inherited, or one the kernel cannot read or
/// change, is left as it was, so the work after the index (and any process
/// started after it) gets the setting the command began with.
#[cfg(all(target_os = "linux", any(test, target_env = "musl")))]
struct HugePagesOff {
    turned_off: bool,
}

#[cfg(all(target_os = "linux", any(test, target_env = "musl")))]
impl HugePagesOff {
    fn begin() -> Self {
        let turned_off = thp_disabled() == Some(false) && set_thp_disabled(true);
        Self { turned_off }
    }
}

#[cfg(all(target_os = "linux", any(test, target_env = "musl")))]
impl Drop for HugePagesOff {
    fn drop(&mut self) {
        if self.turned_off {
            set_thp_disabled(false);
        }
    }
}

#[cfg(all(target_os = "linux", any(test, target_env = "musl")))]
unsafe extern "C" {
    fn prctl(option: std::ffi::c_int, ...) -> std::ffi::c_int;
}

#[cfg(all(target_os = "linux", any(test, target_env = "musl")))]
const PR_SET_THP_DISABLE: std::ffi::c_int = 41;
#[cfg(all(target_os = "linux", any(test, target_env = "musl")))]
const PR_GET_THP_DISABLE: std::ffi::c_int = 42;

/// Whether transparent huge pages are off for this process, or `None` when
/// the kernel cannot say.
#[cfg(all(target_os = "linux", any(test, target_env = "musl")))]
fn thp_disabled() -> Option<bool> {
    let zero: std::ffi::c_ulong = 0;
    // SAFETY: PR_GET_THP_DISABLE requires its four arguments to be zero and
    // returns the setting; no pointer is passed.
    match unsafe { prctl(PR_GET_THP_DISABLE, zero, zero, zero, zero) } {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// Turns transparent huge pages off or on for this process; whether the
/// kernel accepted the change.
#[cfg(all(target_os = "linux", any(test, target_env = "musl")))]
fn set_thp_disabled(disabled: bool) -> bool {
    let zero: std::ffi::c_ulong = 0;
    // SAFETY: PR_SET_THP_DISABLE reads its second argument as a flag and
    // requires the other three to be zero; no pointer is passed.
    unsafe {
        prctl(
            PR_SET_THP_DISABLE,
            std::ffi::c_ulong::from(disabled),
            zero,
            zero,
            zero,
        ) == 0
    }
}

#[cfg(all(test, target_os = "linux"))]
mod huge_pages_tests {
    use super::{HugePagesOff, set_thp_disabled};

    /// `THP_enabled` of `/proc/self/status`, which kernels before 5.0 omit.
    fn thp_enabled() -> Option<String> {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        status
            .lines()
            .find_map(|line| line.strip_prefix("THP_enabled:"))
            .map(|value| value.trim().to_string())
    }

    /// Runs [`huge_pages_child`] in a child process with huge pages first
    /// `initially` on or off, so no other test of this binary sees the setting
    /// change or changes it underneath the check.
    fn run_child(initially: &str) {
        let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
            .args([
                "--exact",
                "huge_pages_tests::huge_pages_child",
                "--nocapture",
            ])
            .env("REM_GRAPH_TEST_HUGE_PAGES_CHILD", initially)
            .output()
            .expect("run the child test");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "child failed:\n{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            stdout.contains("1 passed"),
            "the child test did not run:\n{stdout}"
        );
    }

    /// The guard of [`super::index_project_inner`] turns huge pages off and
    /// back on.
    #[test]
    fn full_index_turns_transparent_huge_pages_off() {
        run_child("on");
    }

    /// A setting the process inherited stays off after the guard.
    #[test]
    fn full_index_keeps_inherited_huge_pages_off() {
        run_child("off");
    }

    #[test]
    fn huge_pages_child() {
        let Some(initially) = std::env::var_os("REM_GRAPH_TEST_HUGE_PAGES_CHILD") else {
            return;
        };
        if thp_enabled().is_none() {
            println!("this kernel does not report THP_enabled");
            return;
        }
        let inherited_off = initially == "off";
        assert!(set_thp_disabled(inherited_off), "set the starting setting");
        let before = if inherited_off { "0" } else { "1" };
        assert_eq!(thp_enabled().as_deref(), Some(before), "before the guard");
        {
            let _off = HugePagesOff::begin();
            assert_eq!(thp_enabled().as_deref(), Some("0"), "inside the guard");
        }
        assert_eq!(thp_enabled().as_deref(), Some(before), "after the guard");
    }
}

fn index_project_inner(
    project: &Path,
    kind: rem_graph_store::RebuildKind,
    verbose: bool,
    quiet: bool,
    drop_layers: bool,
    diagnostics: &DiagnosticArgs,
    command: &'static str,
) -> Result<IndexSummary> {
    #[cfg(all(target_os = "linux", target_env = "musl"))]
    let _huge_pages_off = HugePagesOff::begin();
    let started = std::time::Instant::now();
    let paths = index_paths(project)?;
    let index_root = paths.current_root().to_path_buf();
    // THIS project's own immutable config + extension overrides, read from its
    // resolved current index root. Nothing consults a process-global value,
    // another project's root, or the process working directory.
    let config = Config::load_for_paths(None, &paths)?;
    let extensions = rem_graph_extract::ExtensionOverrides::load_for_paths(&paths);
    let options = ExtractOptions::for_project(&config, extensions);
    let framework_context = rem_graph_resolve::framework::FrameworkExtractionContext::new(
        project.to_string_lossy().into_owned(),
        rem_graph_resolve::frameworks::godot_dsl_config::GodotDslConfig::load_for_paths(&paths),
    );
    if !quiet {
        eprintln!("Scanning files…");
    }
    let scan_started = std::time::Instant::now();
    // Capture git before the scan, so the pending-status record this build
    // writes is race-safe (#1878).
    let git_capture = rem_graph_watch::GitIndexCapture::begin(project, &options);
    let scan = rem_graph_extract::engine::scan_project_with_stats(project, &options)?;
    let files_skipped_unsupported = scan
        .unsupported_by_extension
        .values()
        .copied()
        .sum::<usize>() as i64;
    let mut top_unsupported_extensions = scan
        .unsupported_by_extension
        .into_iter()
        .collect::<Vec<_>>();
    top_unsupported_extensions.sort_by(|(left_ext, left_count), (right_ext, right_count)| {
        right_count
            .cmp(left_count)
            .then_with(|| left_ext.cmp(right_ext))
    });
    top_unsupported_extensions.truncate(5);
    let files = scan.files;
    // Recorded with the index so a later sync can tell a retargeted link (#935).
    let followed_links = scan.links;
    let scan_duration = scan_started.elapsed();
    let mut diagnostic_run = DiagnosticRun::start(
        project,
        &index_root,
        command,
        diagnostics,
        json!({
            "version": VERSION,
            "platform": std::env::consts::OS,
            "architecture": std::env::consts::ARCH,
            "rayonThreads": rayon::current_num_threads(),
            "command": command,
            "fileTotal": files.len(),
            "windowSize": PARSE_REORDER_WINDOW,
            "configLimits": {
                "maxFileSizeBytes": options.max_file_size,
                "includeRuleCount": options.include.len(),
                "excludeRuleCount": options.exclude.len(),
                "ignoreDirCount": options.ignore_dirs.len(),
                "ignorePathCount": options.ignore_paths.len(),
            },
        }),
    )?;
    if let Some(path) = diagnostic_run.path() {
        // This one line is intentionally independent of --quiet so a feedback
        // bundle remains discoverable when all ordinary progress is suppressed.
        eprintln!("Debug log: {}", path.display());
    }
    diagnostic_run.phase_start("scan");
    diagnostic_run.phase_end("scan", scan_duration, json!({ "fileTotal": files.len() }));

    // One destructive rebuild under ONE outer exclusive lease: classify, publish
    // `phase=building`, remove the previous DB files, then open the fresh
    // write-capable target. The index root and DB are created by the rebuild
    // layer, so nothing below reconstructs a path or reopens the namespace.
    //
    // `synchronous=OFF` + a larger page cache speed up the from-scratch bulk index,
    // which does not memory-map the file (the cache holds its pages, and a map
    // counted them twice). Their restore is part of the guard's EXPLICIT FALLIBLE
    // `finish`, not a trailing statement, because every `?` below would skip a
    // trailing restore.
    // If the body bails out early, the guard's Drop only attempts state-gated
    // pragma repair/compaction/close and publishes nothing: the namespace stays
    // `phase=building` and unreadable.
    let mut store = BulkIndexPragmaGuard::begin(&paths, kind, drop_layers)?;
    diagnostic_run.relocate_to_index_root(&index_root);
    store.set_bulk_index_pragmas()?;

    let before = store.counts()?;
    let mut files_indexed = 0;
    let mut files_skipped = 0;
    let mut files_errored = 0;
    let mut files_not_source = 0_u64;
    let mut warnings = Vec::new();

    // Stream the graph to the store in capped batches instead of holding the whole
    // project in memory. Equivalence with the all-at-once path is byte-for-byte and
    // load-bearing, so the original insert order is reproduced exactly:
    //   1. nodes flush in sorted `scan_project` file order, each file's nodes in
    //      emission order — the resolver's name-matcher tie-break reads candidates
    //      back in node rowid order (`rem-graph-resolve` `order_candidates`);
    //   2. ALL nodes are written before ANY edge, because `insert_edges` drops edges
    //      whose endpoints are absent;
    //   3. edges then refs replay in the same file order, so their autoincrement
    //      rowids match the all-at-once path.
    // Edges/refs cannot flush during the node pass (rule 2) and would dominate memory,
    // so they spill to a temp file and stream back in a second batched pass.
    const NODE_FLUSH_ROWS: usize = 10_000;
    const EDGE_FLUSH_ROWS: usize = 20_000;
    const REF_FLUSH_ROWS: usize = 20_000;
    const RESOLVE_BATCH_ROWS: usize = 5_000;

    let mut spill = SpillWriter::new(index_root.clone())?;
    let mut pending_nodes: Vec<Node> = Vec::with_capacity(NODE_FLUSH_ROWS);
    // WAL-valve fold threshold (#1231): with bulk autocheckpoint deferred
    // (set_bulk_index_pragmas), every write loop below folds the WAL back
    // whenever it grows past this size, so it never balloons unbounded.
    let wal_valve_bytes = rem_graph_store::wal_valve_threshold_bytes();

    let bar = progress_bar(
        files.len() as u64,
        quiet,
        "{spinner:.green} Indexing [{bar:30}] {pos}/{len} files ({elapsed}) {wide_msg}",
    );
    if verbose {
        bar.set_message(format!(
            "parsing ({} threads)",
            rayon::current_num_threads()
        ));
    }

    // The scheduler, not workers, owns the reorder window. It submits at most
    // 512 files initially and replenishes one slot only after one sorted result
    // has been persisted. Workers only read + parse and therefore never block on
    // window backpressure; the single consumer remains the only Store writer.
    let base_message = if verbose {
        format!("parsing ({} threads)", rayon::current_num_threads())
    } else {
        "parsing".to_string()
    };
    bar.set_message(base_message.clone());
    bar.enable_steady_tick(std::time::Duration::from_millis(250));
    let (tracker, monitor) = IndexTracker::start(bar.clone(), diagnostic_run.sink(), base_message);
    diagnostic_run.phase_start("parse_write");
    let parse_started = std::time::Instant::now();

    // `None` for an MPEG transport stream named `.ts`: video, not source (#1910).
    // A JavaScript-family module's surface rides along for the consumer to
    // record once every file row is stored (W4a-F3), and so do what a C/C++
    // file holds for its namespace row (W4-CPP-07) and a Java file's head row
    // (W4-JVM-01).
    type ParsePayload = Option<(
        String,
        FileRecord,
        ExtractionResult,
        Option<ModuleSurface>,
        Option<rem_graph_watch::cpp_namespace_rows::NamespaceScan>,
        Option<rem_graph_resolve::java_scope::HeadRow>,
        Option<rem_graph_resolve::kotlin_scope::KotlinSurface>,
        Option<rem_graph_resolve::scala_scope::ScalaSurface>,
        Option<rem_graph_resolve::csharp_types::CsharpSurface>,
        Option<rem_graph_resolve::member_types::MemberSurface>,
        Option<rem_graph_resolve::ruby_scope::HeadRow>,
        Option<rem_graph_resolve::cfml_scope::HeadRow>,
        Option<rem_graph_resolve::solidity_scope::HeadRow>,
        Option<rem_graph_resolve::swift_type_visibility::HeadRow>,
        Option<rem_graph_resolve::objc_scope::HeadRow>,
        Option<rem_graph_resolve::go_packages::HeadRow>,
        Option<rem_graph_resolve::php_scope::HeadRow>,
        Option<rem_graph_watch::class_heads::HeadsRow>,
        Option<rem_graph_resolve::lua_scope::LuaModuleRow>,
        Option<rem_graph_resolve::dart_scope::HeadRow>,
        Option<rem_graph_resolve::dart_libraries::LibraryRow>,
    )>;
    let mut surfaces: Vec<(String, ModuleSurface)> = Vec::new();
    let mut namespace_scans: Vec<(String, rem_graph_watch::cpp_namespace_rows::NamespaceScan)> =
        Vec::new();
    let mut head_rows: Vec<(String, rem_graph_resolve::java_scope::HeadRow)> = Vec::new();
    let mut kotlin_rows: Vec<(String, rem_graph_resolve::kotlin_scope::KotlinSurface)> = Vec::new();
    let mut scala_rows: Vec<(String, rem_graph_resolve::scala_scope::ScalaSurface)> = Vec::new();
    let mut csharp_rows: Vec<(String, rem_graph_resolve::csharp_types::CsharpSurface)> = Vec::new();
    let mut member_rows: Vec<(String, rem_graph_resolve::member_types::MemberSurface)> = Vec::new();
    let mut ruby_rows: Vec<(String, rem_graph_resolve::ruby_scope::HeadRow)> = Vec::new();
    let mut cfml_rows: Vec<(String, rem_graph_resolve::cfml_scope::HeadRow)> = Vec::new();
    let mut solidity_rows: Vec<(String, rem_graph_resolve::solidity_scope::HeadRow)> = Vec::new();
    let mut swift_rows: Vec<(String, rem_graph_resolve::swift_type_visibility::HeadRow)> =
        Vec::new();
    let mut objc_rows: Vec<(String, rem_graph_resolve::objc_scope::HeadRow)> = Vec::new();
    let mut go_rows: Vec<(String, rem_graph_resolve::go_packages::HeadRow)> = Vec::new();
    let mut php_rows: Vec<(String, rem_graph_resolve::php_scope::HeadRow)> = Vec::new();
    let mut class_head_rows: Vec<(String, rem_graph_watch::class_heads::HeadsRow)> = Vec::new();
    let mut lua_rows: Vec<(String, rem_graph_resolve::lua_scope::LuaModuleRow)> = Vec::new();
    let mut dart_rows: Vec<(String, rem_graph_resolve::dart_scope::HeadRow)> = Vec::new();
    let mut dart_library_rows: Vec<(String, rem_graph_resolve::dart_libraries::LibraryRow)> =
        Vec::new();
    let schedule_tracker = tracker.clone();
    let parse_tracker = tracker.clone();
    let buffer_tracker = tracker.clone();
    let persist_tracker = tracker.clone();
    let parse_result = run_ordered_parallel_window(
        files.len(),
        PARSE_REORDER_WINDOW,
        |index| schedule_tracker.scheduled(index, &files[index]),
        |index| -> Result<ParsePayload> {
            let relative = &files[index];
            let full = project.join(relative);

            parse_tracker.stage(index, "read");
            let (metadata, source) =
                match rem_graph_extract::read_source_file(&full, relative, options.max_file_size)
                    .with_context(|| format!("reading source file {}", full.display()))
                {
                    Ok(read) => read,
                    Err(error) => {
                        parse_tracker.failed(index, &error);
                        return Err(error);
                    }
                };
            // A file over the limit was never read: its size stamp stands in for
            // its content, in the hash and in the generated-file check. A video
            // clip named `.ts` is not source at all, so it is not recorded.
            let Some(hash_input) = source.hash_input() else {
                return Ok(None);
            };
            parse_tracker.stage(index, "prepare");
            let language = detect_language_of(relative, &source, &options.extensions);
            parse_tracker.file_info(index, metadata.len(), language);

            let result =
                rem_graph_extract::engine::extraction_of(relative, &source, &options, |stage| {
                    parse_tracker.extraction_stage(index, stage)
                });
            let file = FileRecord {
                path: relative.clone(),
                content_hash: hash_content(&hash_input),
                language,
                size: metadata.len() as i64,
                modified_at: modified_millis(&metadata),
                indexed_at: now_millis(),
                node_count: result
                    .nodes
                    .iter()
                    .filter(|node| node.file_path == *relative)
                    .count() as i64,
                errors: result.errors.clone(),
                generated: detect_generated_file(relative, &hash_input),
            };
            parse_tracker.parsed(index, &result);
            let surface = rem_graph_watch::module_surfaces::surface_of(
                relative,
                language,
                &source,
                &result.nodes,
            );
            let namespace_scan =
                rem_graph_watch::cpp_namespace_rows::scan_of(relative, language, &source);
            let head_row = rem_graph_watch::java_heads::row_of(language, &source, &result.nodes);
            let kotlin_row = rem_graph_watch::kotlin_surfaces::row_of(
                relative,
                language,
                &source,
                &result.nodes,
            );
            let scala_row =
                rem_graph_watch::scala_surfaces::row_of(relative, language, &source, &result.nodes);
            let csharp_row =
                rem_graph_watch::csharp_surfaces::row_of(language, &source, &result.nodes);
            let member_row =
                rem_graph_watch::member_surfaces::row_of(language, &source, &result.nodes);
            let ruby_row = rem_graph_watch::ruby_heads::row_of(language, &source, &result.nodes);
            let cfml_row =
                rem_graph_watch::cfml_heads::row_of(relative, language, &source, &result.nodes);
            let solidity_row =
                rem_graph_watch::solidity_heads::row_of(language, &source, &result.nodes);
            let swift_row = rem_graph_watch::swift_heads::row_of(language, &source, &result.nodes);
            let objc_row = rem_graph_watch::objc_heads::row_of(language, &source, &result.nodes);
            let go_row = rem_graph_watch::go_heads::row_of(language, &source, &result.nodes);
            let php_row = rem_graph_watch::php_heads::row_of(language, &source, &result.nodes);
            let class_head_row =
                rem_graph_watch::class_heads::row_of(language, &source, &result.nodes);
            let lua_row = rem_graph_watch::lua_modules::row_of(language, &source, &result.nodes);
            let dart_row = rem_graph_watch::dart_heads::row_of(language, &source, &result.nodes);
            let dart_library_row = rem_graph_watch::dart_libraries::row_of(language, &source);
            Ok(Some((
                relative.clone(),
                file,
                result,
                surface,
                namespace_scan,
                head_row,
                kotlin_row,
                scala_row,
                csharp_row,
                member_row,
                ruby_row,
                cfml_row,
                solidity_row,
                swift_row,
                objc_row,
                go_row,
                php_row,
                class_head_row,
                lua_row,
                dart_row,
                dart_library_row,
            )))
        },
        |buffered| buffer_tracker.buffered(buffered),
        |index, payload| {
            let Some((
                relative,
                file,
                mut result,
                surface,
                namespace_scan,
                head_row,
                kotlin_row,
                scala_row,
                csharp_row,
                member_row,
                ruby_row,
                cfml_row,
                solidity_row,
                swift_row,
                objc_row,
                go_row,
                php_row,
                class_head_row,
                lua_row,
                dart_row,
                dart_library_row,
            )) = payload
            else {
                files_not_source += 1;
                persist_tracker.persisted(index);
                return Ok(());
            };
            let fatal_errors = file
                .errors
                .iter()
                .filter(|error| !rem_graph_extract::is_extraction_warning(error))
                .count();
            warnings.extend(
                file.errors
                    .iter()
                    .filter(|error| rem_graph_extract::is_extraction_warning(error))
                    .cloned(),
            );
            if fatal_errors == 0 {
                files_indexed += 1;
            } else if result.nodes.is_empty() {
                files_skipped += 1;
            } else {
                files_errored += 1;
            }

            let persist = (|| -> Result<()> {
                store.upsert_file(&file)?;
                pending_nodes.append(&mut result.nodes);
                if pending_nodes.len() >= NODE_FLUSH_ROWS {
                    store.upsert_nodes(&pending_nodes)?;
                    pending_nodes.clear();
                    store.checkpoint_wal_if_over(wal_valve_bytes)?;
                }
                spill.write_edges(&result.edges)?;
                spill.write_refs(&result.unresolved_references)?;
                Ok(())
            })();
            if let Err(error) = persist {
                persist_tracker.failed(index, &error);
                return Err(error);
            }
            if let Some(scan) = namespace_scan {
                namespace_scans.push((relative.clone(), scan));
            }
            if let Some(row) = head_row {
                head_rows.push((relative.clone(), row));
            }
            if let Some(row) = kotlin_row {
                kotlin_rows.push((relative.clone(), row));
            }
            if let Some(row) = scala_row {
                scala_rows.push((relative.clone(), row));
            }
            if let Some(row) = csharp_row {
                csharp_rows.push((relative.clone(), row));
            }
            if let Some(row) = member_row {
                member_rows.push((relative.clone(), row));
            }
            if let Some(row) = ruby_row {
                ruby_rows.push((relative.clone(), row));
            }
            if let Some(row) = cfml_row {
                cfml_rows.push((relative.clone(), row));
            }
            if let Some(row) = solidity_row {
                solidity_rows.push((relative.clone(), row));
            }
            if let Some(row) = swift_row {
                swift_rows.push((relative.clone(), row));
            }
            if let Some(row) = objc_row {
                objc_rows.push((relative.clone(), row));
            }
            if let Some(row) = go_row {
                go_rows.push((relative.clone(), row));
            }
            if let Some(row) = php_row {
                php_rows.push((relative.clone(), row));
            }
            if let Some(row) = class_head_row {
                class_head_rows.push((relative.clone(), row));
            }
            if let Some(row) = lua_row {
                lua_rows.push((relative.clone(), row));
            }
            if let Some(row) = dart_row {
                dart_rows.push((relative.clone(), row));
            }
            if let Some(row) = dart_library_row {
                dart_library_rows.push((relative.clone(), row));
            }
            if let Some(surface) = surface {
                surfaces.push((relative, surface));
            }
            persist_tracker.persisted(index);
            Ok(())
        },
    );
    monitor.stop();
    parse_result?;
    diagnostic_run.phase_end(
        "parse_write",
        parse_started.elapsed(),
        json!({
            "persisted": bar.position(),
            "filesIndexed": files_indexed,
            "filesSkipped": files_skipped,
            "filesErrored": files_errored,
        }),
    );

    let scan_files = bar.position() - files_not_source;
    finish_phase(
        &bar,
        &format!("Indexed {} files", format_number(scan_files as i64)),
    );

    diagnostic_run.phase_start("node_write");
    let node_write_started = std::time::Instant::now();
    let pb = phase_spinner("Persisting nodes", quiet);
    if !pending_nodes.is_empty() {
        store.upsert_nodes(&pending_nodes)?;
    }
    drop(pending_nodes);
    // Every file row is stored: the module-surface rows can resolve what
    // their barrels forward (W4a-F3).
    rem_graph_watch::module_surfaces::write_index_rows(
        &store,
        project,
        options.max_file_size,
        &surfaces,
    )?;
    drop(surfaces);
    rem_graph_watch::cpp_namespace_rows::write_index_rows(&store, &mut namespace_scans)?;
    drop(namespace_scans);
    rem_graph_watch::java_heads::write_index_rows(&store, &mut head_rows)?;
    drop(head_rows);
    rem_graph_watch::kotlin_surfaces::write_index_rows(&store, &mut kotlin_rows)?;
    drop(kotlin_rows);
    rem_graph_watch::scala_surfaces::write_index_rows(&store, &mut scala_rows)?;
    drop(scala_rows);
    rem_graph_watch::csharp_surfaces::write_index_rows(&store, &mut csharp_rows)?;
    drop(csharp_rows);
    rem_graph_watch::member_surfaces::write_index_rows(&store, &mut member_rows)?;
    drop(member_rows);
    rem_graph_watch::ruby_heads::write_index_rows(&store, &mut ruby_rows)?;
    drop(ruby_rows);
    rem_graph_watch::cfml_heads::write_index_rows(&store, &mut cfml_rows)?;
    drop(cfml_rows);
    rem_graph_watch::solidity_heads::write_index_rows(&store, &mut solidity_rows)?;
    rem_graph_watch::shopify_themes::write_index_row(&store, project)?;
    drop(solidity_rows);
    rem_graph_watch::swift_heads::write_index_rows(&store, &mut swift_rows)?;
    drop(swift_rows);
    rem_graph_watch::objc_heads::write_index_rows(&store, &mut objc_rows)?;
    drop(objc_rows);
    rem_graph_watch::go_heads::write_index_rows(&store, &mut go_rows)?;
    drop(go_rows);
    rem_graph_watch::php_heads::write_index_rows(&store, &mut php_rows)?;
    drop(php_rows);
    rem_graph_watch::class_heads::write_index_rows(&store, &mut class_head_rows)?;
    drop(class_head_rows);
    rem_graph_watch::lua_modules::write_index_rows(&store, &mut lua_rows)?;
    drop(lua_rows);
    rem_graph_watch::dart_heads::write_index_rows(&store, &mut dart_rows)?;
    drop(dart_rows);
    rem_graph_watch::dart_libraries::write_index_rows(&store, &mut dart_library_rows)?;
    drop(dart_library_rows);
    rem_graph_watch::dart_libraries::write_pubspec_rows(&store, project)?;
    // A fresh index leaves no C/C++ (W4-CPP-04), Java (W4-JVM-01), Kotlin
    // (W4-JVM-03), Scala (W4-SC-01), C# (W4-CS-01), member-walk (W4-CS-03)
    // Ruby (W4-RB-01), CFML (W4-CF-01), Swift (W4-SW-01), Objective-C
    // (W4-SW-04), Go (W4-GO-01), Rust receiver (W4-RS-03), PHP
    // (W4-PHP-01), case-folded (W4-PHP-03), Lua (W4-LUA-01), R base-binding
    // (W4-R-01), Dart head (W4-DART-01) or Dart library (W4-DART-02)
    // dependent unrefreshed.
    rem_graph_watch::cpp_dependents::write_marker(&store)?;
    rem_graph_watch::java_heads::write_marker(&store)?;
    rem_graph_watch::kotlin_surfaces::write_marker(&store)?;
    rem_graph_watch::scala_surfaces::write_marker(&store)?;
    rem_graph_watch::csharp_surfaces::write_marker(&store)?;
    rem_graph_watch::member_surfaces::write_marker(&store)?;
    rem_graph_watch::ruby_heads::write_marker(&store)?;
    rem_graph_watch::cfml_heads::write_marker(&store)?;
    rem_graph_watch::solidity_heads::write_marker(&store)?;
    rem_graph_watch::shopify_themes::write_marker(&store)?;
    rem_graph_watch::swift_heads::write_marker(&store)?;
    rem_graph_watch::objc_heads::write_marker(&store)?;
    rem_graph_watch::go_heads::write_marker(&store)?;
    rem_graph_watch::rust_receivers::write_marker(&store)?;
    rem_graph_watch::php_heads::write_marker(&store)?;
    rem_graph_watch::class_heads::write_marker(&store)?;
    rem_graph_watch::case_folded::write_marker(&store)?;
    rem_graph_watch::lua_modules::write_marker(&store)?;
    rem_graph_watch::r_bindings::write_marker(&store)?;
    rem_graph_watch::dart_heads::write_marker(&store)?;
    rem_graph_watch::dart_libraries::write_marker(&store)?;
    finish_phase(&pb, "Persisted nodes");
    diagnostic_run.phase_end("node_write", node_write_started.elapsed(), json!({}));

    let mut spill = spill.into_reader()?;
    diagnostic_run.phase_start("edge_write");
    let edge_write_started = std::time::Instant::now();
    let pb = phase_spinner("Persisting edges", quiet);
    spill.replay_edges(EDGE_FLUSH_ROWS, |batch| {
        store.insert_edges(batch).map_err(anyhow::Error::from)?;
        store
            .checkpoint_wal_if_over(wal_valve_bytes)
            .map_err(anyhow::Error::from)?;
        Ok(())
    })?;
    finish_phase(&pb, "Persisted edges");
    diagnostic_run.phase_end("edge_write", edge_write_started.elapsed(), json!({}));
    diagnostic_run.phase_start("reference_write");
    let reference_write_started = std::time::Instant::now();
    let pb = phase_spinner("Persisting references", quiet);
    spill.replay_refs(REF_FLUSH_ROWS, |batch| {
        store
            .insert_unresolved_refs(batch)
            .map_err(anyhow::Error::from)?;
        store
            .checkpoint_wal_if_over(wal_valve_bytes)
            .map_err(anyhow::Error::from)?;
        Ok(())
    })?;
    finish_phase(&pb, "Persisted references");
    diagnostic_run.phase_end(
        "reference_write",
        reference_write_started.elapsed(),
        json!({}),
    );
    spill.cleanup();

    diagnostic_run.phase_start("framework_extract");
    let framework_started = std::time::Instant::now();
    let pb = phase_spinner("Detecting frameworks", quiet);
    let mut resolver =
        ReferenceResolver::new(project.to_string_lossy()).with_max_file_size(options.max_file_size);
    // Detect frameworks then run their per-file extract (route/component/handler
    // nodes + refs) BEFORE resolution, mirroring the upstream tree-sitter.ts:4796-4819
    // framework-extraction pass feeding the resolution pipeline.
    {
        let context = resolver.store_context(&store);
        resolver.initialize(&context);
    }
    // What resolution reads of the control files, and the frameworks it
    // detected (W5-06), once every file row is stored.
    rem_graph_watch::control_inputs::write_index_rows(
        &store,
        project,
        &resolver.framework_names(),
    )?;
    if resolver.has_framework_resolvers() {
        let relative_files = store
            .all_files()?
            .into_iter()
            .map(|f| f.path)
            .collect::<Vec<_>>();
        resolver.extract_and_persist_frameworks_with(
            &mut store,
            &relative_files,
            &framework_context,
            &options.extensions,
        )?;
    }
    finish_phase(&pb, "Detected frameworks");
    diagnostic_run.phase_end(
        "framework_extract",
        framework_started.elapsed(),
        json!({ "enabled": resolver.has_framework_resolvers() }),
    );
    // Finished from INSIDE the callback on the final chunk so the retained line
    // lands before the resolver's deferred passes (which resolve refs this bar
    // does not count). The trailing finish covers the no-chunk case where the
    // callback never fires; `done_in_callback` prevents a double finish.
    let resolve_bar = progress_bar(
        0,
        quiet,
        "{spinner:.green} Resolving references [{bar:30}] {pos}/{len} ({elapsed})",
    );
    let mut bar_sized = false;
    let mut done_in_callback = false;
    diagnostic_run.phase_start("reference_resolution");
    let resolution_started = std::time::Instant::now();
    let resolution_sink = diagnostic_run.sink();
    resolver.resolve_and_persist_batched_with_observer(
        &mut store,
        RESOLVE_BATCH_ROWS,
        |processed, total| {
            if !bar_sized {
                resolve_bar.set_length(total);
                bar_sized = true;
            }
            resolve_bar.set_position(processed);
            if processed >= total && !done_in_callback {
                finish_phase(&resolve_bar, "Resolved references");
                done_in_callback = true;
            }
        },
        |observation| {
            let Some(sink) = &resolution_sink else {
                return;
            };
            match observation {
                rem_graph_resolve::ResolutionObservation::Setup {
                    node_count,
                    reference_count,
                    streaming,
                    batch_size,
                } => sink.emit(
                    "resolution_setup",
                    json!({
                        "nodes": node_count,
                        "references": reference_count,
                        "mode": if streaming { "streaming" } else { "snapshot" },
                        "batchSize": batch_size,
                    }),
                ),
                rem_graph_resolve::ResolutionObservation::BatchComplete {
                    batch,
                    processed,
                    total,
                } => sink.emit(
                    "resolution_batch",
                    json!({
                        "batch": batch,
                        "processed": processed,
                        "total": total,
                    }),
                ),
            }
        },
    )?;
    if !done_in_callback {
        finish_phase(&resolve_bar, "Resolved references");
    }
    diagnostic_run.phase_end(
        "reference_resolution",
        resolution_started.elapsed(),
        json!({ "processed": resolve_bar.position(), "total": resolve_bar.length() }),
    );
    diagnostic_run.phase_start("framework_finalize");
    let framework_finalize_started = std::time::Instant::now();
    let pb = phase_spinner("Finalizing frameworks", quiet);
    // Cross-file framework finalization (NestJS RouterModule prefixing) after
    // resolution, mirroring the upstream index.ts:358 runPostExtract.
    resolver.run_post_extract(&mut store)?;
    finish_phase(&pb, "Finalized frameworks");
    diagnostic_run.phase_end(
        "framework_finalize",
        framework_finalize_started.elapsed(),
        json!({}),
    );
    // Every reference is now in `unresolved_refs` or `resolved_refs`
    // (W5-09e).
    rem_graph_watch::resolved_refs::write_marker(&store, &options, &framework_context)?;
    store.set_project_metadata("indexed_with_version", VERSION)?;
    rem_graph_watch::record_followed_links(&store, &followed_links)?;
    if let Some(capture) = git_capture {
        capture.record(&store, project, &options, !followed_links.is_empty())?;
    }
    // Semantic chunks, after the graph is complete; a failure here costs only
    // the failing file's chunks, never the publish.
    if rem_graph_watch::chunks::semantic_enabled() {
        diagnostic_run.phase_start("semantic_chunks");
        let chunks_started = std::time::Instant::now();
        let pb = phase_spinner("Chunking for search", quiet);
        let pass = rem_graph_watch::chunks::run_chunk_pass(
            &mut store,
            project,
            options.max_file_size,
            Some(wal_valve_bytes),
        );
        finish_phase(&pb, "Chunked for search");
        diagnostic_run.phase_end(
            "semantic_chunks",
            chunks_started.elapsed(),
            json!({ "chunked": pass.chunked, "stale": pass.stale, "failed": pass.failed }),
        );
    }
    let after = store.counts()?;
    // Explicit fallible finalization: pragma restore -> checkpoint + compaction ->
    // extraction stamp -> stamp checkpoint -> close the final connection ->
    // publish `phase=current` (and remove a tombstone only for a successful
    // explicit init). The namespace becomes readable at the LAST step, or not at
    // all. Counts are read BEFORE the connection closes.
    diagnostic_run.phase_start("publish");
    let publish_started = std::time::Instant::now();
    let pb = phase_spinner("Publishing index", quiet);
    store.finish()?;
    finish_phase(&pb, "Published index");
    diagnostic_run.phase_end("publish", publish_started.elapsed(), json!({}));
    let summary = IndexSummary {
        files_indexed,
        files_skipped,
        files_errored,
        files_skipped_unsupported,
        top_unsupported_extensions,
        nodes_created: after.node_count - before.node_count,
        edges_created: after.edge_count - before.edge_count,
        duration_ms: started.elapsed().as_millis() as i64,
        warnings,
    };
    diagnostic_run.finish_success(json!({
        "durationMs": summary.duration_ms,
        "filesIndexed": summary.files_indexed,
        "filesSkipped": summary.files_skipped,
        "filesErrored": summary.files_errored,
        "filesSkippedUnsupported": summary.files_skipped_unsupported,
        "topUnsupportedExtensions": summary.top_unsupported_extensions,
        "nodesCreated": summary.nodes_created,
        "edgesCreated": summary.edges_created,
        "warnings": summary.warnings,
    }));
    Ok(summary)
}

/// Index-keyed reorder buffer for the streaming index consumer: parsed payloads
/// arrive out of order and are drained strictly by ascending index, reproducing
/// the serial sorted-scan persist order regardless of parse-completion timing.
struct ReorderBuffer<T> {
    pending: BTreeMap<usize, T>,
}

impl<T> ReorderBuffer<T> {
    fn new() -> Self {
        Self {
            pending: BTreeMap::new(),
        }
    }

    fn insert(&mut self, index: usize, payload: T) {
        self.pending.insert(index, payload);
    }

    fn take(&mut self, index: usize) -> Option<T> {
        self.pending.remove(&index)
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.pending.len()
    }
}

/// Run `parse` in Rayon while consuming results in strict ascending index order.
///
/// Only the caller schedules work: it submits the first `window` tasks, then
/// submits exactly one replacement after one result has been consumed
/// successfully. Workers never wait on the reorder window, so a slow head task
/// cannot strand every Rayon worker behind a condition variable. At all times,
/// running plus completed-but-not-consumed tasks are bounded by `window`.
fn run_ordered_parallel_window<T>(
    count: usize,
    window: usize,
    mut on_schedule: impl FnMut(usize),
    parse: impl Fn(usize) -> Result<T> + Sync,
    mut on_buffered: impl FnMut(usize),
    mut consume: impl FnMut(usize, T) -> Result<()>,
) -> Result<()>
where
    T: Send,
{
    if window == 0 {
        bail!("parallel parse window must be at least one");
    }
    if count == 0 {
        return Ok(());
    }

    // Keep the scheduler/consumer on the CLI thread. Only spawned parse jobs
    // enter the Rayon pool, so even a two-thread pool retains both workers for
    // parsing while the caller waits for ordered results.
    rayon::in_place_scope(|scope| {
        run_ordered_parallel_window_scoped(
            scope,
            count,
            window,
            &mut on_schedule,
            &parse,
            &mut on_buffered,
            &mut consume,
        )
    })
}

fn run_ordered_parallel_window_scoped<'scope, T>(
    scope: &rayon::Scope<'scope>,
    count: usize,
    window: usize,
    on_schedule: &mut impl FnMut(usize),
    parse: &'scope (impl Fn(usize) -> Result<T> + Sync),
    on_buffered: &mut impl FnMut(usize),
    consume: &mut impl FnMut(usize, T) -> Result<()>,
) -> Result<()>
where
    T: Send + 'scope,
{
    let (tx, rx) = mpsc::channel::<(usize, Result<T>)>();
    let mut next_to_schedule = 0usize;
    let mut next_expected = 0usize;
    let mut awaiting_receive = 0usize;
    let mut buffer = ReorderBuffer::new();
    let mut scheduling_stopped = false;
    let mut terminal_error: Option<anyhow::Error> = None;

    let mut schedule = |index: usize| {
        on_schedule(index);
        let tx = tx.clone();
        scope.spawn(move |_| {
            // The receiver lives until every scheduled task has naturally
            // completed, including the error path, so this send cannot block
            // and should only fail if the scheduler itself panics. Convert an
            // extractor panic into an ordered error payload; otherwise the
            // scheduler would wait forever for this task's missing result.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| parse(index)))
                .unwrap_or_else(|_| {
                    Err(anyhow!(
                        "parallel parse worker panicked at file index {index}"
                    ))
                });
            let _ = tx.send((index, result));
        });
    };

    while next_to_schedule < count && awaiting_receive < window {
        schedule(next_to_schedule);
        next_to_schedule += 1;
        awaiting_receive += 1;
    }

    while awaiting_receive > 0 {
        let (index, result) = rx
            .recv()
            .map_err(|_| anyhow!("parallel parse result channel disconnected"))?;
        awaiting_receive -= 1;
        if result.is_err() {
            // Stop growing the work set as soon as ANY worker reports an error.
            // The error itself is still propagated only when its sorted index
            // reaches `next_expected`.
            scheduling_stopped = true;
        }
        buffer.insert(index, result);
        on_buffered(buffer.pending.len());
        debug_assert!(awaiting_receive + buffer.pending.len() <= window);

        while terminal_error.is_none() {
            let Some(result) = buffer.take(next_expected) else {
                break;
            };
            on_buffered(buffer.pending.len());
            match result {
                Ok(payload) => {
                    if let Err(error) = consume(next_expected, payload) {
                        scheduling_stopped = true;
                        terminal_error = Some(error);
                        break;
                    }
                    next_expected += 1;
                    if !scheduling_stopped && next_to_schedule < count {
                        schedule(next_to_schedule);
                        next_to_schedule += 1;
                        awaiting_receive += 1;
                    }
                }
                Err(error) => {
                    scheduling_stopped = true;
                    terminal_error = Some(error);
                }
            }
            debug_assert!(awaiting_receive + buffer.pending.len() <= window);
        }

        if terminal_error.is_some() {
            // Do not cancel or skip already-started parses. Drain one result
            // from each remaining worker so the scoped tasks can finish
            // naturally, then return the deterministic ordered error.
            while awaiting_receive > 0 {
                let (_, result) = rx
                    .recv()
                    .map_err(|_| anyhow!("parallel parse result channel disconnected"))?;
                drop(result);
                awaiting_receive -= 1;
            }
            break;
        }
    }

    if let Some(error) = terminal_error {
        return Err(error);
    }
    if next_expected != count {
        bail!("parallel parse stopped at file {next_expected} of {count} without an ordered error");
    }
    Ok(())
}

/// On-disk spill for extracted edges and unresolved refs during a full index.
///
/// They cannot be persisted during the node pass (all nodes must precede any edge)
/// and would dominate memory, so they are written as newline-delimited JSON in
/// extraction order and streamed back in capped batches, preserving the exact
/// insert order the all-at-once path produced.
struct SpillWriter {
    edges_path: PathBuf,
    refs_path: PathBuf,
    edges: io::BufWriter<fs::File>,
    refs: io::BufWriter<fs::File>,
}

impl SpillWriter {
    fn new(dir: PathBuf) -> Result<Self> {
        fs::create_dir_all(&dir)?;
        let edges_path = dir.join(".index-edges.spill");
        let refs_path = dir.join(".index-refs.spill");
        let edges = io::BufWriter::new(
            fs::File::create(&edges_path)
                .with_context(|| format!("creating spill file {}", edges_path.display()))?,
        );
        let refs = io::BufWriter::new(
            fs::File::create(&refs_path)
                .with_context(|| format!("creating spill file {}", refs_path.display()))?,
        );
        Ok(Self {
            edges_path,
            refs_path,
            edges,
            refs,
        })
    }

    fn write_edges(&mut self, edges: &[rem_graph_core::types::Edge]) -> Result<()> {
        for edge in edges {
            serde_json::to_writer(&mut self.edges, edge)?;
            self.edges.write_all(b"\n")?;
        }
        Ok(())
    }

    fn write_refs(&mut self, refs: &[rem_graph_core::types::UnresolvedRef]) -> Result<()> {
        for reference in refs {
            serde_json::to_writer(&mut self.refs, reference)?;
            self.refs.write_all(b"\n")?;
        }
        Ok(())
    }

    fn into_reader(mut self) -> Result<SpillReader> {
        self.edges.flush()?;
        self.refs.flush()?;
        Ok(SpillReader {
            edges_path: self.edges_path,
            refs_path: self.refs_path,
        })
    }
}

struct SpillReader {
    edges_path: PathBuf,
    refs_path: PathBuf,
}

impl SpillReader {
    fn replay_edges<F>(&mut self, batch_rows: usize, mut flush: F) -> Result<()>
    where
        F: FnMut(&[rem_graph_core::types::Edge]) -> Result<()>,
    {
        let reader = BufReader::new(fs::File::open(&self.edges_path)?);
        let mut batch: Vec<rem_graph_core::types::Edge> = Vec::with_capacity(batch_rows);
        for line in reader.lines() {
            batch.push(serde_json::from_str(&line?)?);
            if batch.len() >= batch_rows {
                flush(&batch)?;
                batch.clear();
            }
        }
        if !batch.is_empty() {
            flush(&batch)?;
        }
        Ok(())
    }

    fn replay_refs<F>(&mut self, batch_rows: usize, mut flush: F) -> Result<()>
    where
        F: FnMut(&[rem_graph_core::types::UnresolvedRef]) -> Result<()>,
    {
        let reader = BufReader::new(fs::File::open(&self.refs_path)?);
        let mut batch: Vec<rem_graph_core::types::UnresolvedRef> = Vec::with_capacity(batch_rows);
        for line in reader.lines() {
            batch.push(serde_json::from_str(&line?)?);
            if batch.len() >= batch_rows {
                flush(&batch)?;
                batch.clear();
            }
        }
        if !batch.is_empty() {
            flush(&batch)?;
        }
        Ok(())
    }

    fn cleanup(self) {
        let _ = fs::remove_file(&self.edges_path);
        let _ = fs::remove_file(&self.refs_path);
    }
}

fn print_index_result(result: &IndexSummary) {
    if result.files_indexed > 0 {
        println!("Indexed {} files", format_number(result.files_indexed));
        println!(
            "{} nodes, {} edges in {}",
            format_number(result.nodes_created),
            format_number(result.edges_created),
            format_duration(result.duration_ms)
        );
    } else if result.files_errored > 0 {
        println!(
            "Indexing failed - all {} files had errors",
            result.files_errored
        );
    } else if result.files_skipped_unsupported > 0 {
        let extensions = result
            .top_unsupported_extensions
            .iter()
            .map(|(extension, count)| format!("{extension} ({})", format_number(*count as i64)))
            .collect::<Vec<_>>()
            .join(", ");
        println!(
            "No supported source files found - {} file(s) present, none in a language RemGraph indexes{}",
            format_number(result.files_skipped_unsupported),
            if extensions.is_empty() {
                String::new()
            } else {
                format!(": {extensions}")
            }
        );
        println!(
            "RemGraph is inactive for this workspace - searches will return nothing. Use your own file tools here."
        );
    } else {
        println!("No files found to index");
    }
    if result.files_skipped > 0 {
        println!("Skipped {} files", format_number(result.files_skipped));
    }
    for warning in &result.warnings {
        eprintln!("warning: {warning}");
    }
}

#[derive(Debug)]
struct RelatedDefinitionReport {
    roots: Vec<Node>,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    omitted_import_only_files: usize,
}

#[derive(Debug)]
struct RelatedReport {
    definitions: Vec<RelatedDefinitionReport>,
    union: Vec<Node>,
    total: usize,
    limit: usize,
    filtered_out: bool,
    note: Option<String>,
    omitted_import_only_files: usize,
    has_actual_callers: bool,
}

struct ImpactDefinitionReport {
    roots: Vec<Node>,
    affected: Vec<NodeSummary>,
    affected_ids: Vec<Option<String>>,
    edges: Vec<Edge>,
    resource_referrers: Vec<String>,
}

fn impact_definition_report(
    store: &Store,
    traverser: &GraphTraverser<'_>,
    roots: Vec<Node>,
    depth: usize,
) -> Result<ImpactDefinitionReport> {
    let mut nodes = Vec::new();
    let mut node_seen = HashSet::new();
    let mut edges = Vec::new();
    let mut edge_seen = HashSet::new();
    let mut godot_files = Vec::new();
    for root in &roots {
        let impact = traverser.get_impact_radius(&root.id, depth)?;
        for id in impact.node_order {
            if node_seen.insert(id.clone())
                && let Some(node) = impact.nodes.get(&id)
            {
                nodes.push(node.clone());
            }
        }
        for edge in impact.edges {
            let key = format!("{}\0{}\0{}", edge.source, edge.target, edge.kind.as_str());
            if edge_seen.insert(key) {
                edges.push(edge);
            }
        }
        if is_godot_resource_target_node(root) && !godot_files.contains(&root.file_path) {
            godot_files.push(root.file_path.clone());
        }
    }
    let mut godot_referrers = Vec::new();
    for file in &godot_files {
        godot_referrers.extend(godot_reverse_referrers(store, file)?);
    }
    godot_referrers.sort();
    godot_referrers.dedup();
    let traversal_file_paths = nodes
        .iter()
        .map(|node| node.file_path.as_str())
        .collect::<HashSet<_>>();
    godot_referrers.retain(|file| !traversal_file_paths.contains(file.as_str()));
    let resource_referrers = godot_referrers.clone();
    let mut affected = nodes.iter().map(NodeSummary::from).collect::<Vec<_>>();
    let mut affected_ids = nodes
        .iter()
        .map(|node| Some(node.id.clone()))
        .collect::<Vec<_>>();
    affected.extend(godot_referrers.into_iter().map(|file_path| NodeSummary {
        name: file_path.clone(),
        kind: NodeKind::File,
        file_path,
        start_line: 0,
    }));
    affected_ids.resize(affected.len(), None);
    Ok(ImpactDefinitionReport {
        roots,
        affected,
        affected_ids,
        edges,
        resource_referrers,
    })
}

fn related_report_for_symbol(
    store: &Store,
    project: &Path,
    symbol: &str,
    limit: usize,
    related: Related,
    file: Option<&str>,
    include_imports: bool,
) -> Result<RelatedReport> {
    let matches = symbol_matches(store, project, symbol)?;
    let exact_matches = exact_or_top_matches(&matches, symbol);
    if exact_matches.is_empty() {
        bail!(lookup_symbol_not_found_message(symbol));
    }
    let owned = exact_matches.into_iter().cloned().collect::<Vec<_>>();
    let grouped = group_definitions(&owned, file);
    let note = grouped.filtered_out.then(|| {
        format!(
            "no definition of \"{symbol}\" matches file \"{}\" - showing all definitions instead",
            file.unwrap_or_default()
        )
    });
    let traverser = GraphTraverser::new(store);
    let mut definitions = Vec::new();
    let mut union = Vec::new();
    let mut union_seen = HashSet::new();
    let mut union_actual_files: HashSet<String> = HashSet::new();
    let mut total_omitted_files: BTreeSet<String> = BTreeSet::new();
    let mut has_actual_callers = false;
    for roots in grouped.groups {
        let root_ids: Vec<&str> = roots.iter().map(|r| r.id.as_str()).collect();
        let (nodes, edges, omitted_files_here_count) = if matches!(related, Related::Callees) {
            let by_root = traverser.get_direct_callees_batch(&root_ids)?;
            let mut nodes = Vec::new();
            let mut edges = Vec::new();
            let mut node_seen: HashSet<String> = HashSet::new();
            let mut edge_seen: HashSet<(String, String, rem_graph_core::types::EdgeKind)> =
                HashSet::new();
            for id in &root_ids {
                if let Some(entries) = by_root.get(*id) {
                    for entry in entries {
                        if node_seen.insert(entry.node.id.clone()) {
                            if union_seen.insert(entry.node.id.clone()) {
                                union.push(entry.node.clone());
                            }
                            nodes.push(entry.node.clone());
                        }
                        if edge_seen.insert((
                            entry.edge.source.clone(),
                            entry.edge.target.clone(),
                            entry.edge.kind,
                        )) {
                            edges.push(entry.edge.clone());
                        }
                    }
                }
            }
            if !nodes.is_empty() {
                has_actual_callers = true;
            }
            (nodes, edges, 0)
        } else {
            // Shared zero-hydration partition (exact parity with MCP):
            // a File node with BOTH `Imports` and top-level `Calls` stays an actual caller.
            let mut part =
                traverser.get_direct_callers_partitioned(&root_ids, include_imports, None)?;
            if !part.actual.is_empty() {
                has_actual_callers = true;
            }
            for node in &part.actual {
                union_actual_files.insert(node.file_path.clone());
            }
            let omitted_here = if include_imports {
                0
            } else {
                let count = part.import_only_file_paths.len();
                total_omitted_files.extend(part.import_only_file_paths);
                count
            };
            let mut nodes = part.actual;
            let mut edges = part.actual_edges;
            if include_imports {
                nodes.append(&mut part.import_only);
                edges.append(&mut part.import_only_edges);
            }
            for node in &nodes {
                if union_seen.insert(node.id.clone()) {
                    union.push(node.clone());
                }
            }
            (nodes, edges, omitted_here)
        };
        definitions.push(RelatedDefinitionReport {
            roots,
            nodes,
            edges,
            omitted_import_only_files: omitted_files_here_count,
        });
    }
    // Never count a file as union-level import-only if another overload in the
    // same symbol group has an actual caller in that file.
    total_omitted_files.retain(|path| !union_actual_files.contains(path));
    let total = union.len();
    union.truncate(limit);
    Ok(RelatedReport {
        definitions,
        union,
        total,
        limit,
        filtered_out: grouped.filtered_out,
        note,
        omitted_import_only_files: total_omitted_files.len(),
        has_actual_callers,
    })
}

fn definition_json(roots: &[Node]) -> serde_json::Value {
    let head = &roots[0];
    json!({
        "definition": {
            "id": head.id,
            "name": head.name,
            "qualifiedName": head.qualified_name,
            "kind": head.kind,
            "language": head.language,
            "filePath": head.file_path,
            "startLine": head.start_line,
        },
        "roots": roots.iter().map(|node| node.id.as_str()).collect::<Vec<_>>(),
    })
}

fn related_definitions_json(report: &RelatedReport, related: Related) -> Vec<serde_json::Value> {
    report
        .definitions
        .iter()
        .map(|definition| {
            let shown = definition
                .nodes
                .iter()
                .take(report.limit)
                .collect::<Vec<_>>();
            let shown_ids = shown
                .iter()
                .map(|node| node.id.as_str())
                .collect::<HashSet<_>>();
            let edges = definition
                .edges
                .iter()
                .filter(|edge| match related {
                    Related::Callers => shown_ids.contains(edge.source.as_str()),
                    Related::Callees => shown_ids.contains(edge.target.as_str()),
                })
                .collect::<Vec<_>>();
            let mut value = definition_json(&definition.roots);
            let object = value.as_object_mut().expect("definition JSON is object");
            let key = match related {
                Related::Callers => "callers",
                Related::Callees => "callees",
            };
            object.insert(
                key.to_string(),
                serde_json::Value::Array(
                    shown
                        .into_iter()
                        .map(|node| {
                            let mut value = serde_json::to_value(NodeSummary::from(node))
                                .expect("node summary serializes");
                            let object = value.as_object_mut().expect("node summary is object");
                            object.insert("id".to_string(), json!(node.id));
                            object.insert(
                                "relationships".to_string(),
                                json!(relationships(node, &definition.edges, related)),
                            );
                            value
                        })
                        .collect(),
                ),
            );
            object.insert(
                "edges".to_string(),
                serde_json::to_value(edges).expect("edges serialize"),
            );
            object.insert("total".to_string(), json!(definition.nodes.len()));
            object.insert("limit".to_string(), json!(report.limit));
            object.insert(
                "truncated".to_string(),
                json!(definition.nodes.len() > report.limit),
            );
            value
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
enum Related {
    Callers,
    Callees,
}

/// The distinct edge kinds that link `node` to the queried symbol, in edge
/// order — `["calls", "instantiates"]` for a caller that both calls and
/// constructs it (upstream #1839).
fn relationships(node: &Node, edges: &[Edge], related: Related) -> Vec<&'static str> {
    let mut kinds = Vec::new();
    for edge in edges {
        let end = match related {
            Related::Callers => &edge.source,
            Related::Callees => &edge.target,
        };
        if end == &node.id && !kinds.contains(&edge.kind.as_str()) {
            kinds.push(edge.kind.as_str());
        }
    }
    kinds
}

/// The legacy union list with each node's relationships across every
/// definition.
fn related_union_json(report: &RelatedReport, related: Related) -> Vec<serde_json::Value> {
    let edges = report
        .definitions
        .iter()
        .flat_map(|definition| definition.edges.iter().cloned())
        .collect::<Vec<_>>();
    report
        .union
        .iter()
        .map(|node| {
            let mut value =
                serde_json::to_value(NodeSummary::from(node)).expect("node summary serializes");
            value
                .as_object_mut()
                .expect("node summary is object")
                .insert(
                    "relationships".to_string(),
                    json!(relationships(node, &edges, related)),
                );
            value
        })
        .collect()
}

/// Collected Godot honesty signals for the matched symbols of one query: the
/// runtime-reachability reasons (so "no static callers" is never reported as
/// dead) and the symbols' own `godot:dynamic:` computed call-sites. Empty for
/// non-Godot projects, which keeps the caller/impact output byte-unchanged.
#[derive(Debug, Default)]
struct GodotHonestySummary {
    reached_via_scene: bool,
    reached_via_autoload: bool,
    dynamic_unresolved: Vec<String>,
}

impl GodotHonestySummary {
    fn has_signal(&self) -> bool {
        self.reached_via_scene || self.reached_via_autoload || !self.dynamic_unresolved.is_empty()
    }

    fn is_dynamically_reachable(&self) -> bool {
        self.reached_via_scene || self.reached_via_autoload
    }

    fn reachability_sources(&self) -> String {
        let mut parts = Vec::new();
        if self.reached_via_scene {
            parts.push("signal/get_node/group");
        }
        if self.reached_via_autoload {
            parts.push("autoload");
        }
        parts.join("/")
    }

    fn as_json(&self) -> serde_json::Value {
        if !self.has_signal() {
            return serde_json::Value::Null;
        }
        json!({
            "dynamicallyReachable": self.is_dynamically_reachable(),
            "reachedViaScene": self.reached_via_scene,
            "reachedViaAutoload": self.reached_via_autoload,
            "dynamicUnresolved": self.dynamic_unresolved,
        })
    }

    fn print_cli(&self, callers_were_empty: bool) {
        if self.is_dynamically_reachable() && callers_were_empty {
            println!(
                "no static callers - may be reached dynamically (Godot {})",
                self.reachability_sources()
            );
        }
        if !self.dynamic_unresolved.is_empty() {
            println!("\ndynamic / unresolved references (cannot be statically confirmed):");
            for name in &self.dynamic_unresolved {
                println!("  {name}");
            }
        }
    }
}

/// Aggregate the Godot dynamic-reachability signal across the exact/top matches
/// for `symbol`. Returns an all-empty summary for any project without Godot
/// links to those matches — the gate that keeps non-Godot output unchanged.
fn godot_honesty_for_symbol(
    store: &Store,
    project: &Path,
    symbol: &str,
) -> Result<GodotHonestySummary> {
    let matches = symbol_matches(store, project, symbol)?;
    let mut summary = GodotHonestySummary::default();
    let exact_matches = exact_or_top_matches(&matches, symbol);
    if exact_matches.is_empty() {
        bail!(lookup_symbol_not_found_message(symbol));
    }
    let traverser = GraphTraverser::new(store);
    let mut seen = HashSet::new();
    for node in exact_matches {
        let reach = traverser.godot_dynamic_reachability(node)?;
        for r in &reach.reached_by {
            match r {
                GodotReach::SceneOrResourceLink => summary.reached_via_scene = true,
                GodotReach::Autoload => summary.reached_via_autoload = true,
            }
        }
        for name in reach.dynamic_unresolved {
            if seen.insert(name.clone()) {
                summary.dynamic_unresolved.push(name);
            }
        }
    }
    summary.dynamic_unresolved.sort();
    Ok(summary)
}

fn symbol_matches(store: &Store, project: &Path, symbol: &str) -> Result<Vec<Node>> {
    let normalized = rem_graph_graph::symbol_lookup::normalize_member_hash_syntax(symbol);
    let lookup = normalized.as_ref();
    // Fast B-Tree index seek (`idx_nodes_name` + SQLite `instr` pre-filter) for
    // qualified symbols (`Class::method`, `Class.method`, `Class#method`, `Mod#fn/2`)
    // via shared `rem_graph_graph::symbol_lookup` so CLI `callers`/`callees`/`impact`
    // avoid 278K-node FTS/fuzzy scans without duplicating lookup rules.
    let fast_exact =
        rem_graph_graph::symbol_lookup::find_exact_qualified_symbol_nodes(store, lookup)?;
    if !fast_exact.is_empty() {
        return Ok(fast_exact);
    }
    let results = search_nodes(
        store,
        lookup,
        &SearchOptions {
            limit: Some(50),
            ..Default::default()
        },
        &project_name_tokens(project),
    )?;
    let mut nodes: Vec<Node> = results.into_iter().map(|r| r.node).collect();
    if rem_graph_graph::symbol_lookup::is_qualified_symbol(lookup)
        && exact_or_top_matches(&nodes, lookup).is_empty()
    {
        let fallback = rem_graph_graph::symbol_lookup::find_all_symbol_nodes(store, lookup)?;
        if !fallback.is_empty() {
            nodes = fallback;
        }
    }
    // GDScript `ClassName.member` (or `ClassName#member` → `ClassName::member`)
    // qualified-name fallback: when the normal search found no node whose exact
    // `name` equals the queried `symbol` and `symbol` is shaped `<Recv>.<member>`
    // or `<Recv>::<member>`, try to resolve it to the same `Function` node the
    // short name resolves to. GDScript `class_name X` globals are NOT pushed on
    // the extractor's node stack, so a class method stores
    // `name == qualified_name == <member>` and no dotted node exists — this
    // mirrors the committed T2 resolver (`godot::resolve_class_member`). Returns
    // the resolved nodes directly so callers/impact/query all resolve the
    // qualified form to the exact target.
    if nodes.iter().all(|n| n.name != lookup)
        && let Some(mut resolved) = resolve_gdscript_class_member(store, lookup)?
        && !resolved.is_empty()
    {
        for node in &mut resolved {
            node.qualified_name = lookup.to_string();
        }
        return Ok(resolved);
    }
    Ok(nodes)
}

/// Resolve a GDScript `<Recv>.<member>` (or `<Recv>::<member>`) symbol to the
/// `Function` node(s) named `<member>` in the file(s) that define the GDScript
/// `class_name` global named `<Recv>`. Returns `Ok(None)` when `symbol` is not
/// a single-level receiver/member shape, when `<Recv>` names no GDScript
/// `Class` node, or when no matching member function exists (the caller then
/// falls back to the normal search results — no regression). Deterministic:
/// class files are sorted lexicographically and deduped, mirroring the T2
/// resolver's byte-stable ordering.
fn resolve_gdscript_class_member(store: &Store, symbol: &str) -> Result<Option<Vec<Node>>> {
    let Some((receiver, member)) = symbol.split_once('.').or_else(|| symbol.split_once("::"))
    else {
        return Ok(None);
    };
    // Only a single-level `<Recv>.<member>` or `<Recv>::<member>` shape; a
    // further separator means a chained/nested access this fallback does not handle.
    if receiver.is_empty() || member.is_empty() || member.contains('.') || member.contains("::") {
        return Ok(None);
    }

    // (a) GDScript `Class` nodes named `<Recv>`; collect their files.
    let mut class_files: Vec<String> = store
        .nodes_by_name(receiver)?
        .into_iter()
        .filter(|n| n.kind == NodeKind::Class && n.language == Language::Gdscript)
        .map(|n| n.file_path)
        .collect();
    if class_files.is_empty() {
        return Ok(None);
    }
    class_files.sort();
    class_files.dedup();

    // (b) For each class file (sorted), the `<member>` `Function` node(s) in it.
    let member_nodes = store.nodes_by_name(member)?;
    let mut out: Vec<Node> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for file in &class_files {
        for node in &member_nodes {
            if node.kind == NodeKind::Function
                && node.language == Language::Gdscript
                && &node.file_path == file
                && seen.insert(node.id.clone())
            {
                out.push(node.clone());
            }
        }
    }

    // (c) Return resolved Function nodes, or `None` to fall through.
    if out.is_empty() {
        Ok(None)
    } else {
        Ok(Some(out))
    }
}

fn exact_or_top_matches<'a>(matches: &'a [Node], symbol: &str) -> Vec<&'a Node> {
    let normalized = rem_graph_graph::symbol_lookup::normalize_member_hash_syntax(symbol);
    let lookup = normalized.as_ref();
    matches
        .iter()
        .filter(|node| {
            node.name == lookup
                || node.qualified_name == lookup
                || (node.file_path == symbol && is_godot_resource_target_node(node))
                || node.name.ends_with(&format!(".{lookup}"))
                || node.name.ends_with(&format!("::{lookup}"))
                || (node.kind != NodeKind::File
                    && rem_graph_graph::symbol_lookup::matches_symbol(node, lookup))
        })
        .collect()
}

fn describe_symbol(symbol: &str, file: Option<&str>) -> String {
    match file {
        Some(file) => format!("{symbol}\" in \"{file}"),
        None => symbol.to_string(),
    }
}

fn lookup_symbol_not_found_message(symbol: &str) -> String {
    format!(
        "Symbol \"{symbol}\" not found. Run `rem-graph search {symbol}` to search for fuzzy matches."
    )
}

fn open_store(project: &Path) -> Result<Store> {
    let paths = index_paths(project)?;
    Store::open_for_read(
        &paths,
        std::time::Instant::now() + READ_LEASE_TIMEOUT,
        || false,
    )
    .map_err(Into::into)
}

/// Whether `project` has a current-namespace index DB. An unsafe/aliased
/// `REM_GRAPH_DIR` (a `resolve` failure) counts as NOT initialized here so
/// project discovery keeps walking; the mutating command paths independently
/// re-resolve fail-closed via [`db_path`]/[`rem_graph_dir`] before touching disk.
/// Read-command diagnostics classify the resolved namespace separately rather
/// than interpreting every `false` result as a missing index.
fn is_initialized(project: &Path) -> bool {
    let Ok(paths) = index_paths(project) else {
        return false;
    };
    Store::extraction_status(&paths) == rem_graph_store::ExtractionStatus::Current
        && paths.current_db().is_file()
}

/// Explicit init's early-return condition is a fully corroborated readable
/// Current namespace, never raw DB existence. Current+tombstone is an expected
/// retryable finalizer residue for explicit init, while every other Current
/// inconsistency remains a typed error.
fn explicit_init_observes_readable_current(project: &Path) -> Result<bool> {
    let paths = index_paths(project)?;
    if Store::extraction_status(&paths) != rem_graph_store::ExtractionStatus::Current {
        return Ok(false);
    }
    let deadline = std::time::Instant::now() + REBUILD_LEASE_TIMEOUT;
    match Store::open_for_read(&paths, deadline, || false) {
        Ok(store) => {
            drop(store);
            Ok(true)
        }
        Err(
            rem_graph_store::StoreError::CurrentTombstoned { .. }
            | rem_graph_store::StoreError::StateWithoutPermanentLock { .. },
        ) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// Discovery predicate for the destructive `index` command. A durable state
/// slot keeps an interrupted Building namespace discoverable even if the DB was
/// already deleted. A raw DB remains discoverable only so the under-lease Store
/// gate can reject Missing+DB as corruption; it is never interpreted as Current.
fn has_rebuild_namespace(project: &Path) -> bool {
    let Ok(paths) = index_paths(project) else {
        return false;
    };
    Store::extraction_status(&paths) != rem_graph_store::ExtractionStatus::Missing
        || paths.current_db().exists()
}

/// Authenticated lifecycle state is a discovery marker for default and relative
/// roots even when the namespace is not readable. A permanent lock or raw DB by
/// itself is deliberately not a marker: neither authenticates an owner-bound
/// project state.
fn has_lifecycle_namespace(project: &Path) -> bool {
    let Ok(paths) = index_paths(project) else {
        return false;
    };
    Store::extraction_status(&paths) != rem_graph_store::ExtractionStatus::Missing
}

/// Whether the uninit tombstone may be present, in any form. Only an explicit
/// `init` rebuilds under it, so recovery guidance names `init` instead of
/// `index --force` while it is there, and when its presence cannot be told:
/// `init` recovers either way.
fn uninit_tombstone_present(paths: &rem_graph_core::IndexPaths) -> bool {
    !matches!(
        fs::symlink_metadata(paths.tombstone()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound
    )
}

/// Resolve a readable project and report lifecycle-specific recovery without
/// authorizing mutation. Only an all-present-slot OwnerMismatch or a Missing
/// existing root with no permanent lock names explicit init; mixed or other
/// corruption continues to require manual recovery.
/// A child layer reads and syncs only a Current store of its root worktree.
/// Every other state is the root's to repair, so the recovery advice the
/// root's state would give (`rem-graph init <this worktree>`) is wrong here.
fn refuse_unusable_parent_store(paths: &rem_graph_core::IndexPaths) -> Result<()> {
    if !paths.is_child_layer() {
        return Ok(());
    }
    let status = Store::extraction_status(paths);
    if status == ExtractionStatus::Current && paths.current_db().is_file() {
        return Ok(());
    }
    let state = match status {
        ExtractionStatus::Missing => "missing".to_string(),
        other => format!("not usable ({other})"),
    };
    bail!(
        "{} is the layer of {} in the index of {}, and that index is {state}. Run `rem-graph status {}` there and follow its advice; a rebuilt index has none of its layers, so then run `rem-graph init --parent` here again",
        paths.project().display(),
        paths.branch().unwrap_or_default(),
        paths.store_project().display(),
        paths.store_project().display(),
    )
}

fn resolve_required_project(path: Option<PathBuf>) -> Result<PathBuf> {
    let start = absolute_path(path.unwrap_or_else(|| PathBuf::from(".")));
    index_paths(&start)?;
    let project = resolve_project_path_optional(&start);
    let paths = index_paths(&project)?;
    refuse_unusable_parent_store(&paths)?;
    match Store::extraction_status(&paths) {
        ExtractionStatus::Current if paths.current_db().is_file() => Ok(project),
        ExtractionStatus::Current => bail!(
            "RemGraph index state is current in {}, but {} is missing; no RemGraph CLI command can recover this externally damaged namespace. After confirming no RemGraph process is using it, run `rm -rf -- \"{}\" && rem-graph init \"{}\"`.",
            project.display(),
            paths.current_db().display(),
            paths.current_root().display(),
            project.display()
        ),
        ExtractionStatus::Building { built: _ } if uninit_tombstone_present(&paths) => bail!(
            "RemGraph index build was interrupted in {}; reads remain blocked to avoid false empty results. Run `rem-graph init {}` to rebuild it: the index still carries an uninit tombstone, which only `init` removes.",
            project.display(),
            project.display()
        ),
        ExtractionStatus::Building { built: _ } => bail!(
            "RemGraph index build was interrupted in {}; reads remain blocked to avoid false empty results. Run `rem-graph index --force {}` to rebuild it (or `rem-graph init {}`).",
            project.display(),
            project.display(),
            project.display()
        ),
        ExtractionStatus::Uninitialized => bail!(
            "RemGraph index removal was interrupted in {}; run `rem-graph init {}` to rebuild it",
            project.display(),
            project.display()
        ),
        ExtractionStatus::Missing => {
            if first_existing_database_artifact(&paths)?.is_some() {
                bail!("{}", missing_state_with_database_detail(&project));
            }
            if is_lockless_missing_root(&paths)? {
                bail!("{}", lockless_missing_detail(&project, &paths));
            }
            bail!(
                "RemGraph not initialized in {}; run `rem-graph init {}` to create or replace the index",
                project.display(),
                project.display()
            )
        }
        ExtractionStatus::Outdated { built } if uninit_tombstone_present(&paths) => bail!(
            "RemGraph index in {} is outdated (built with extraction version {built}) and still carries an uninit tombstone; run `rem-graph init {}` to rebuild it",
            project.display(),
            project.display()
        ),
        ExtractionStatus::Outdated { built } => bail!(
            "RemGraph index in {} is outdated (built with extraction version {built}); run `rem-graph index --force {}` to rebuild it",
            project.display(),
            project.display()
        ),
        ExtractionStatus::Future { built } => bail!(
            "RemGraph index in {} was built by a newer RemGraph version (extraction version {built}); upgrade RemGraph before reading it",
            project.display()
        ),
        ExtractionStatus::Corrupt { reason } => {
            if owner_mismatch_only_reason(&paths).is_some() {
                bail!("{}", owner_mismatch_recovery_error(&project, &reason));
            }
            bail!(
                "RemGraph index state in {} is corrupt: {reason}; run `rem-graph status {}` for details; manual recovery is required",
                project.display(),
                project.display()
            )
        }
    }
}

fn first_existing_database_artifact(paths: &rem_graph_core::IndexPaths) -> Result<Option<PathBuf>> {
    let db = paths.current_db();
    let mut artifacts = vec![db.clone()];
    for suffix in ["-wal", "-shm"] {
        let mut native = db.as_os_str().to_os_string();
        native.push(suffix);
        artifacts.push(PathBuf::from(native));
    }
    for path in artifacts {
        match fs::symlink_metadata(&path) {
            Ok(_) => return Ok(Some(path)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(error).with_context(|| format!("failed to inspect {}", path.display()));
            }
        }
    }
    Ok(None)
}

fn missing_state_with_database_detail(project: &Path) -> String {
    format!(
        "index database has no state slots and may have been created by an older version or another tool; run `rem-graph init {}` to replace it",
        project.display()
    )
}

/// Detect the recoverable filesystem shape after the caller has classified the
/// namespace Missing. Both path probes are non-following and inspection errors
/// propagate, so aliases and inaccessible entries cannot masquerade as recovery.
fn is_lockless_missing_root(paths: &rem_graph_core::IndexPaths) -> Result<bool> {
    let root = paths.current_root();
    let root_metadata = match fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(error).with_context(|| format!("failed to inspect {}", root.display()));
        }
    };
    if !root_metadata.file_type().is_dir() {
        return Ok(false);
    }

    let lock = paths.permanent_lock();
    match fs::symlink_metadata(&lock) {
        Ok(_) => Ok(false),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error).with_context(|| format!("failed to inspect {}", lock.display())),
    }
}

fn lockless_missing_detail(project: &Path, paths: &rem_graph_core::IndexPaths) -> String {
    let lock = paths.permanent_lock();
    let root = lock
        .parent()
        .expect("the permanent lock always belongs to the current index root");
    format!(
        "RemGraph index directory exists at {}, but its permanent lock is missing at {}; a failed background daemon start can leave this stale namespace. Run `rem-graph init \"{}\"` to create the lock and rebuild the index.",
        root.display(),
        lock.display(),
        project.display()
    )
}

fn resolve_required_rebuild_project(
    path: Option<PathBuf>,
    allow_ancestor: bool,
) -> Result<PathBuf> {
    let start = absolute_path(path.unwrap_or_else(|| PathBuf::from(".")));
    refuse_unusable_parent_store(&index_paths(&start)?)?;
    if has_rebuild_namespace(&start) {
        return Ok(start);
    }
    let mut current = start.as_path();
    while let Some(parent) = current.parent() {
        if parent == current {
            break;
        }
        if has_rebuild_namespace(parent) {
            if !allow_ancestor {
                bail!(
                    "RemGraph not initialized in {}; the nearest initialized project is {}. Pass that path to rebuild it, or run `rem-graph init {}` to give the requested directory its own index",
                    start.display(),
                    parent.display(),
                    start.display()
                );
            }
            warn_ancestor_index_retarget(&start, parent);
            return Ok(parent.to_path_buf());
        }
        current = parent;
    }
    if !allow_ancestor {
        bail!(
            "RemGraph not initialized in {}; run `rem-graph init {}` to give the requested directory its own index",
            start.display(),
            start.display()
        );
    }
    bail!("RemGraph not initialized in {}", start.display())
}

/// Announce that a MUTATING command is about to operate on an ANCESTOR's index
/// rather than the directory the user named (#1524).
///
/// A bare `index` inside an unindexed `parent/child` rebuilds the PARENT, as do
/// the other lifecycle commands that intentionally discover upward. An explicit
/// `index <path>` is stricter and refuses the retarget before reaching here.
/// The warning makes every still-supported ancestor operation visible; this is
/// especially important for `uninit --force`, which deletes an index the user
/// did not name directly.
///
/// STDERR only: these commands' stdout is machine-readable and pinned by
/// `stdout_purity.rs`. Callers that already resolved the project themselves —
/// [`cmd_unlock`] — call this directly.
fn warn_ancestor_index_retarget(requested: &Path, resolved: &Path) {
    if requested == resolved {
        return;
    }
    eprintln!(
        "Warning: {} has no RemGraph index, so this command resolved to an ancestor index at {} \
         and will operate on THAT project, not on {}.",
        requested.display(),
        resolved.display(),
        requested.display()
    );
    eprintln!(
        "         Run `rem-graph init {}` first if you meant to give it its own index.",
        requested.display()
    );
}

const UI_AFTER_HELP: &str = "Examples:
  $ rem-graph ui                    Read the project you're standing in
  $ rem-graph ui ~/code/my-app      Read a specific indexed project
  $ rem-graph ui --port 8080        Use one specific port (fails if it's taken)
  $ rem-graph ui --no-open          Just print the URL (headless boxes, SSH)
  $ rem-graph web                   Same command under its alias

Pick a symbol and you see who calls it on the left, its source in the middle,
and what it calls on the right at the height of the line that calls it. Search
with / (or Cmd-K), click a file path for the file's outline and its imports.

Ask \"how does main reach open_store\" (or \"main -> open_store\") in the search
box for the flow between two symbols: one card per hop, opened at the line that
makes the next call, with dynamic-dispatch hops drawn dashed and named. The Map
tab draws the whole project by module, with dependencies pointing down.

Never opened this codebase before? The Entry points tab lists the routes with
the symbols that serve them, the files that run something when they load, the
tests, and what the most code depends on — and starts a flow from any of them.

The page keeps up with the project while it is open: save a file and it says so
within about half a second, and whatever is on screen re-reads the graph when
something re-indexes it. It watches for that; it never polls.

Save a walk you want to keep: name the trail and it is written under the index
directory (.rem-graph/ui/trails/, already gitignored) as plain JSON, listed on
the empty screen, and reopened at the symbol you left. Hops are remembered by
name rather than by position, so a saved trail survives re-indexing and says
which hop moved when one does. Pass --read-only to refuse every write.

The viewer listens on 127.0.0.1 only, so nothing on your network can reach it.
It opens an index that already exists, never indexes, and never changes a line
of your code — the one thing it writes is a trail you asked it to save.
Requests from any other host are refused, and nothing is sent anywhere: no code,
no paths, no analytics.

Without --port it takes 4747, or the next free port if that one is busy.

Set REM_GRAPH_BROWSER=<command> to choose which browser opens, or
REM_GRAPH_BROWSER=none to never open one.";

/// `rem-graph ui [path]` (alias `web`): serve the embedded viewer over
/// loopback and open it. Reads an index that already exists; never indexes.
fn cmd_ui(
    path: Option<PathBuf>,
    port: Option<String>,
    no_open: bool,
    read_only: bool,
) -> Result<()> {
    // An explicit --port stays explicit: a scripted `--port 8080` that quietly
    // lands on 8081 is worse than one that says the port is busy.
    let requested_port = match port {
        None => None,
        Some(raw) => match raw.trim().parse::<u16>() {
            Ok(port) => Some(port),
            Err(_) => ui_refusal(format!(
                "--port must be a whole number between 0 and 65535 (got \"{raw}\")."
            )),
        },
    };
    let start = absolute_path(path.unwrap_or_else(|| PathBuf::from(".")));
    let indexed = rem_graph_ui::find_indexed_root(&start);
    let project = indexed.clone().unwrap_or_else(|| start.clone());
    // The same sensitive-directory refusal the MCP entry points use, before
    // anything opens: `rem-graph ui /etc` is turned away here.
    if let Err(reason) = rem_graph_ui::security::validate_project_path(&project) {
        ui_refusal(reason);
    }
    if indexed.is_none() {
        eprintln!("✗ No RemGraph index found for {}", project.display());
        eprintln!();
        eprintln!("  The viewer reads an index that already exists — it never creates one.");
        eprintln!("  To index this project:");
        eprintln!();
        eprintln!("    rem-graph init");
        eprintln!();
        eprintln!("  Already indexed somewhere else? Point the viewer at it:");
        eprintln!();
        eprintln!("    rem-graph ui /path/to/indexed/project");
        eprintln!();
        std::process::exit(1);
    }
    if !rem_graph_ui::has_viewer() {
        ui_refusal(
            "The RemGraph viewer assets are missing from this build.\n\
             If you installed RemGraph normally, reinstall it — the release binary embeds the viewer.\n\
             If you are working from a source checkout, run: npm run build --prefix ui",
        );
    }
    let options = rem_graph_ui::UiOptions {
        project_root: project.clone(),
        port: requested_port,
        read_only,
    };
    let served = rem_graph_ui::serve_until_shutdown(options, |url| {
        println!();
        println!("RemGraph viewer");
        println!();
        println!("  Reading  {}", project.display());
        println!("  URL      {url}");
        println!(
            "  Access   this machine only — {}",
            if read_only {
                "read-only, nothing leaves your computer"
            } else {
                "nothing leaves your computer; saved trails are the only thing written"
            }
        );
        println!();
        let opened = !no_open && rem_graph_ui::browser::open_browser(url);
        println!(
            "{}",
            if opened {
                "  Opening your browser... press Ctrl+C to stop."
            } else {
                "  Open that URL in a browser. Press Ctrl+C to stop."
            }
        );
        println!();
    });
    // Both startup failures (no free port, a pinned port taken) carry their own
    // remediation: print it plainly.
    if let Err(err) = served {
        ui_refusal(err);
    }
    Ok(())
}

/// A refusal the way upstream's `rem-graph ui` prints one: a cross and the
/// sentence — never a stack trace, never an `Error:` prefix.
fn ui_refusal(message: impl std::fmt::Display) -> ! {
    eprintln!("✗ {message}");
    std::process::exit(1);
}

fn resolve_project_path_optional(start: &Path) -> PathBuf {
    if has_lifecycle_namespace(start) {
        return start.to_path_buf();
    }
    let mut current = start;
    while let Some(parent) = current.parent() {
        if parent == current {
            break;
        }
        if has_lifecycle_namespace(parent) {
            return parent.to_path_buf();
        }
        current = parent;
    }
    start.to_path_buf()
}

fn absolute_path(path: impl AsRef<Path>) -> PathBuf {
    let path = path.as_ref();
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    normalize_lexical(&joined)
}

/// Lexically normalize a path WITHOUT touching the filesystem: drop `.`
/// components and fold each `..` into the preceding component. Unlike
/// [`std::fs::canonicalize`] it never reads the disk, never resolves symlinks,
/// and never fails on a nonexistent path — so `serve --http` (which may point at
/// a not-yet-indexed project) logs `<cwd>` and `<cwd>/.rem-graph/rem-graph.db`
/// with no dangling `/.` segment from a `cwd.join(".")`.
fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                } else {
                    out.push(component);
                }
            }
            other => out.push(other),
        }
    }
    if out.as_os_str().is_empty() {
        out.push(Component::CurDir);
    }
    out
}

/// Fail-closed resolution of the project's index paths through the single
/// `rem-graph-core::IndexPaths` authority, honoring `REM_GRAPH_DIR`. Errors on
/// an unsafe/aliased/overlapping configured root or an inaccessible project;
/// callers never fall back to a reconstructed path.
fn index_paths(project: &Path) -> Result<rem_graph_core::IndexPaths> {
    rem_graph_core::IndexPaths::resolve(
        project,
        std::env::var(rem_graph_core::brand::ENV_DIR)
            .ok()
            .as_deref(),
    )
    .map_err(Into::into)
}

/// The selected project-local index root for `project`. Fail-closed via
/// [`index_paths`].
fn rem_graph_dir(project: &Path) -> Result<PathBuf> {
    Ok(index_paths(project)?.current_root().to_path_buf())
}

/// The selected index DB path for `project`. Fail-closed via [`index_paths`].
fn db_path(project: &Path) -> Result<PathBuf> {
    Ok(index_paths(project)?.current_db())
}

fn parse_node_kind(raw: &str) -> Result<NodeKind> {
    NodeKind::ALL
        .into_iter()
        .find(|kind| kind.as_str() == raw)
        .ok_or_else(|| anyhow!("unknown node kind: {raw}"))
}

fn project_name_tokens(project: &Path) -> HashSet<String> {
    project
        .file_name()
        .and_then(|n| n.to_str())
        .into_iter()
        .flat_map(|name| name.split(['-', '_', '.', ' ']))
        .filter(|part| !part.is_empty())
        .map(|part| part.to_lowercase())
        .collect()
}

fn journal_mode(store: &Store) -> Result<String> {
    // Inspect SQLite's two format bytes, which hold the database's own
    // journal mode: 2/2 is the durable WAL marker. Fall back to PRAGMA for
    // legacy/non-WAL stores where the header cannot distinguish every rollback
    // journal variant.
    let mut header = [0_u8; 20];
    fs::File::open(store.path())?.read_exact(&mut header)?;
    if header.starts_with(b"SQLite format 3\0") && header[18] == 2 && header[19] == 2 {
        return Ok("wal".to_string());
    }
    store
        .connection()
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .map_err(Into::into)
}

fn map_counts(entries: Vec<(String, i64)>) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    for (key, value) in entries {
        map.insert(key, json!(value));
    }
    serde_json::Value::Object(map)
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn modified_millis(metadata: &fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or_else(now_millis)
}

fn iso_like_millis(ms: i64) -> String {
    match OffsetDateTime::from_unix_timestamp_nanos((ms as i128) * 1_000_000) {
        Ok(dt) => dt.format(&Rfc3339).unwrap_or_else(|_| format!("{ms}")),
        Err(_) => format!("{ms}"),
    }
}

fn format_number(n: i64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn format_duration(ms: i64) -> String {
    if ms < 1000 {
        format!("{ms}ms")
    } else if ms < 60_000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else {
        format!("{}m {:.0}s", ms / 60_000, (ms % 60_000) as f64 / 1000.0)
    }
}

fn glob_matches(pattern: &str, value: &str) -> bool {
    glob_match_bytes(pattern.as_bytes(), value.as_bytes())
}

fn glob_match_bytes(pattern: &[u8], value: &[u8]) -> bool {
    if pattern.is_empty() {
        return value.is_empty();
    }
    match pattern[0] {
        b'*' => {
            glob_match_bytes(&pattern[1..], value)
                || (!value.is_empty() && glob_match_bytes(pattern, &value[1..]))
        }
        b'?' => {
            !value.is_empty() && value[0] != b'/' && glob_match_bytes(&pattern[1..], &value[1..])
        }
        ch => !value.is_empty() && ch == value[0] && glob_match_bytes(&pattern[1..], &value[1..]),
    }
}

/// An explicit `--filter` glob fully REPLACES the heuristic — a user who names
/// their test files takes precedence over any pattern table.
fn is_test_file(file: &str, filter: Option<&str>) -> bool {
    if let Some(filter) = filter {
        return glob_matches(filter, file);
    }
    rem_graph_core::file_class::is_test_file(file)
}

fn print_json(value: &serde_json::Value) -> Result<()> {
    println!("{}", serde_json::to_string(value)?);
    Ok(())
}

fn print_json_pretty<T: Serialize>(value: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchOutput<'a> {
    node: &'a Node,
    score: f64,
}

impl<'a> From<&'a SearchResult> for SearchOutput<'a> {
    fn from(result: &'a SearchResult) -> Self {
        Self {
            node: &result.node,
            score: result.score,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileOutput<'a> {
    path: &'a str,
    language: Language,
    node_count: i64,
    size: i64,
    /// The errors extraction recorded for the file (upstream #2336); empty when
    /// it parsed cleanly.
    errors: &'a [String],
}

impl<'a> From<&'a FileRecord> for FileOutput<'a> {
    fn from(file: &'a FileRecord) -> Self {
        Self {
            path: &file.path,
            language: file.language,
            node_count: file.node_count,
            size: file.size,
            errors: &file.errors,
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct NodeSummary {
    name: String,
    kind: NodeKind,
    file_path: String,
    start_line: i64,
}

impl From<&Node> for NodeSummary {
    fn from(node: &Node) -> Self {
        Self {
            name: node.name.clone(),
            kind: node.kind,
            file_path: node.file_path.clone(),
            start_line: node.start_line,
        }
    }
}

#[cfg(test)]
fn print_related(label: &str, symbol: &str, nodes: &[NodeSummary]) {
    if nodes.is_empty() {
        println!("No {} found for \"{}\"", label.to_lowercase(), symbol);
        return;
    }
    println!("\n{label} of \"{symbol}\" ({}):\n", nodes.len());
    for node in nodes {
        println!("{:<12}{}", node.kind, node.name);
        println!("  {}:{}\n", node.file_path, node.start_line);
    }
}

fn print_related_report(
    title: &str,
    label: &str,
    symbol: &str,
    report: &RelatedReport,
    related: Related,
) {
    if let Some(note) = &report.note {
        println!("Note: {note}");
    }
    if report.definitions.len() > 1 {
        println!(
            "\n{title} of \"{symbol}\" - {} distinct definitions (narrow with --file):",
            report.definitions.len()
        );
    }
    for definition in &report.definitions {
        let head = &definition.roots[0];
        let shown = definition.nodes.len().min(report.limit);
        let count = if definition.nodes.len() > report.limit {
            format!("{shown} of {}", definition.nodes.len())
        } else {
            definition.nodes.len().to_string()
        };
        if report.definitions.len() > 1 {
            println!(
                "\n{} ({}) - {}:{} ({count}):\n",
                head.qualified_name, head.kind, head.file_path, head.start_line
            );
        } else {
            println!("\n{title} of \"{symbol}\" ({count}):\n");
            println!(
                "{} ({}) - {}:{}\n",
                head.qualified_name, head.kind, head.file_path, head.start_line
            );
        }
        if definition.nodes.is_empty() {
            if report.definitions.len() > 1 {
                println!("  (no {label})");
            } else {
                println!("No {label} found for \"{symbol}\"");
            }
            if definition.omitted_import_only_files > 0 {
                let s = if definition.omitted_import_only_files == 1 {
                    ""
                } else {
                    "s"
                };
                println!(
                    "({} import-only file{s} omitted; pass --include-imports or use `rem-graph impact`)",
                    definition.omitted_import_only_files
                );
            }
            continue;
        }
        for node in definition.nodes.iter().take(report.limit) {
            // Kinds other than a plain call — `[instantiates]`, `[references]`.
            let kinds = relationships(node, &definition.edges, related)
                .into_iter()
                .filter(|kind| *kind != "calls")
                .collect::<Vec<_>>();
            let relation = if kinds.is_empty() {
                String::new()
            } else {
                format!(" [{}]", kinds.join(", "))
            };
            println!("{:<12}{}{relation}", node.kind, node.name);
            println!("  {}:{}\n", node.file_path, node.start_line);
        }
        if definition.nodes.len() > report.limit {
            println!(
                "Showing {shown} of {} {label}; pass --limit to widen.",
                definition.nodes.len()
            );
        }
        if definition.omitted_import_only_files > 0 {
            let s = if definition.omitted_import_only_files == 1 {
                ""
            } else {
                "s"
            };
            println!(
                "({} import-only file{s} omitted; pass --include-imports or use `rem-graph impact`)",
                definition.omitted_import_only_files
            );
        }
    }
}

fn print_by_file(nodes: &[NodeSummary]) {
    let mut by_file: HashMap<&str, Vec<&NodeSummary>> = HashMap::new();
    for node in nodes {
        by_file.entry(&node.file_path).or_default().push(node);
    }
    let mut files = by_file.keys().copied().collect::<Vec<_>>();
    files.sort_unstable();
    for file in files {
        println!("{file}");
        for node in &by_file[file] {
            println!("  {:<12}{}:{}", node.kind, node.name, node.start_line);
        }
        println!();
    }
}

fn print_files_flat(files: &[FileRecord]) {
    println!("\nFiles ({}):\n", files.len());
    for file in files {
        println!(
            "  {} ({}, {} symbols)",
            file.path, file.language, file.node_count
        );
    }
}

fn print_files_grouped(files: &[FileRecord]) {
    println!("\nFiles by Language ({} total):\n", files.len());
    let mut by_lang: HashMap<Language, Vec<&FileRecord>> = HashMap::new();
    for file in files {
        by_lang.entry(file.language).or_default().push(file);
    }
    let mut groups = by_lang.into_iter().collect::<Vec<_>>();
    groups.sort_by_key(|b| std::cmp::Reverse(b.1.len()));
    for (language, mut group) in groups {
        group.sort_by(|a, b| a.path.cmp(&b.path));
        println!("{} ({}):", language, group.len());
        for file in group {
            println!("  {} ({} symbols)", file.path, file.node_count);
        }
        println!();
    }
}

fn print_files_tree(files: &[FileRecord], max_depth: Option<usize>) {
    println!("\nProject Structure ({} files):\n", files.len());
    for file in files {
        let depth = file.path.matches('/').count() + 1;
        if max_depth.is_none_or(|max| depth <= max) {
            println!(
                "  {} ({}, {} symbols)",
                file.path, file.language, file.node_count
            );
        }
    }
}

#[cfg(test)]
mod reorder_tests {
    use super::{ReorderBuffer, run_ordered_parallel_window_scoped};
    use std::sync::mpsc;
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::Duration;

    fn drain_ready(
        buffer: &mut ReorderBuffer<usize>,
        next_expected: &mut usize,
        out: &mut Vec<usize>,
    ) {
        while let Some(payload) = buffer.take(*next_expected) {
            out.push(payload);
            *next_expected += 1;
        }
    }

    #[test]
    fn shuffled_arrival_drains_in_order() {
        let mut buffer = ReorderBuffer::new();
        let mut next_expected = 0usize;
        let mut out = Vec::new();
        for i in [3usize, 1, 0, 2, 4] {
            buffer.insert(i, i);
            drain_ready(&mut buffer, &mut next_expected, &mut out);
        }
        assert_eq!(out, vec![0, 1, 2, 3, 4]);
        assert_eq!(buffer.len(), 0);
    }

    #[test]
    fn head_arriving_last_holds_then_releases_all() {
        let mut buffer = ReorderBuffer::new();
        let mut next_expected = 0usize;
        let mut out = Vec::new();
        for i in [1usize, 2, 3, 4] {
            buffer.insert(i, i);
            drain_ready(&mut buffer, &mut next_expected, &mut out);
        }
        assert!(out.is_empty(), "nothing drains until index 0 arrives");
        assert_eq!(buffer.len(), 4);
        buffer.insert(0, 0);
        drain_ready(&mut buffer, &mut next_expected, &mut out);
        assert_eq!(out, vec![0, 1, 2, 3, 4]);
        assert_eq!(buffer.len(), 0);
    }

    #[test]
    fn two_workers_blocked_head_never_schedule_beyond_window() {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .unwrap();
        let release = Arc::new((Mutex::new(false), Condvar::new()));
        let runner_release = Arc::clone(&release);
        let scheduled = Arc::new(Mutex::new(Vec::new()));
        let runner_scheduled = Arc::clone(&scheduled);
        let consumed = Arc::new(Mutex::new(Vec::new()));
        let runner_consumed = Arc::clone(&consumed);
        let (started_tx, started_rx) = mpsc::channel();

        let handle = std::thread::spawn(move || {
            let parse_release = Arc::clone(&runner_release);
            let parse = move |index: usize| -> anyhow::Result<usize> {
                started_tx.send(index).unwrap();
                if index == 0 {
                    let (lock, wake) = &*parse_release;
                    let mut released = lock.lock().unwrap();
                    while !*released {
                        released = wake.wait(released).unwrap();
                    }
                }
                Ok(index)
            };
            let mut on_schedule = |index| runner_scheduled.lock().unwrap().push(index);
            let mut on_buffered = |_| {};
            let mut consume = |index, value| {
                assert_eq!(index, value);
                runner_consumed.lock().unwrap().push(index);
                Ok(())
            };
            pool.in_place_scope(|scope| {
                run_ordered_parallel_window_scoped(
                    scope,
                    8,
                    4,
                    &mut on_schedule,
                    &parse,
                    &mut on_buffered,
                    &mut consume,
                )
            })
            .unwrap();
        });

        let mut started = Vec::new();
        for _ in 0..4 {
            started.push(started_rx.recv_timeout(Duration::from_secs(2)).unwrap());
        }
        started.sort_unstable();
        assert_eq!(started, vec![0, 1, 2, 3]);
        assert_eq!(
            *scheduled.lock().unwrap(),
            vec![0, 1, 2, 3],
            "no fifth task is submitted while the ordered head is blocked"
        );

        let (lock, wake) = &*release;
        {
            let mut released = lock.lock().unwrap();
            *released = true;
        }
        wake.notify_all();

        handle.join().unwrap();
        assert_eq!(*consumed.lock().unwrap(), (0usize..8).collect::<Vec<_>>());
    }

    #[test]
    fn consumer_error_stops_replenishment_and_joins_started_tasks() {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .unwrap();
        let scheduled = Arc::new(Mutex::new(Vec::new()));
        let scheduled_for_callback = Arc::clone(&scheduled);
        let parse = |index| Ok(index);
        let mut on_schedule = |index| scheduled_for_callback.lock().unwrap().push(index);
        let mut on_buffered = |_| {};
        let mut consume = |_index, _value| anyhow::bail!("injected database write failure");
        let error = pool
            .in_place_scope(|scope| {
                run_ordered_parallel_window_scoped(
                    scope,
                    8,
                    4,
                    &mut on_schedule,
                    &parse,
                    &mut on_buffered,
                    &mut consume,
                )
            })
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("injected database write failure")
        );
        assert_eq!(
            *scheduled.lock().unwrap(),
            vec![0, 1, 2, 3],
            "a consumer failure stops all replenishment"
        );
    }

    #[test]
    fn parse_error_is_propagated_in_index_order_and_stops_replenishment() {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .unwrap();
        let release = Arc::new((Mutex::new(false), Condvar::new()));
        let runner_release = Arc::clone(&release);
        let scheduled = Arc::new(Mutex::new(Vec::new()));
        let runner_scheduled = Arc::clone(&scheduled);
        let consumed = Arc::new(Mutex::new(Vec::new()));
        let runner_consumed = Arc::clone(&consumed);
        let (buffered_tx, buffered_rx) = mpsc::channel();

        let handle = std::thread::spawn(move || {
            let parse_release = Arc::clone(&runner_release);
            let parse = move |index: usize| -> anyhow::Result<usize> {
                if index == 2 {
                    anyhow::bail!("injected read failure at index 2");
                }
                if matches!(index, 0 | 3) {
                    let (lock, wake) = &*parse_release;
                    let mut released = lock.lock().unwrap();
                    while !*released {
                        released = wake.wait(released).unwrap();
                    }
                }
                Ok(index)
            };
            let mut on_schedule = |index| runner_scheduled.lock().unwrap().push(index);
            let mut buffered_results = 0usize;
            let mut on_buffered = |_buffered| {
                buffered_results += 1;
                if buffered_results == 2 {
                    buffered_tx.send(()).unwrap();
                }
            };
            let mut consume = |index, _value| {
                runner_consumed.lock().unwrap().push(index);
                Ok(())
            };
            pool.in_place_scope(|scope| {
                run_ordered_parallel_window_scoped(
                    scope,
                    8,
                    4,
                    &mut on_schedule,
                    &parse,
                    &mut on_buffered,
                    &mut consume,
                )
            })
            .unwrap_err()
        });

        buffered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(*scheduled.lock().unwrap(), vec![0, 1, 2, 3]);
        let (lock, wake) = &*release;
        *lock.lock().unwrap() = true;
        wake.notify_all();

        let error = handle.join().unwrap();
        assert!(
            error
                .to_string()
                .contains("injected read failure at index 2")
        );
        assert_eq!(*consumed.lock().unwrap(), vec![0, 1]);
        assert_eq!(
            *scheduled.lock().unwrap(),
            vec![0, 1, 2, 3],
            "the observed parse failure must prevent replenishment"
        );
    }
}

#[cfg(test)]
mod pure_helper_tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "cg-cli-ut-{tag}-{}-{}",
            std::process::id(),
            now_millis()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn node(name: &str) -> Node {
        Node {
            id: format!("function:{name}"),
            kind: NodeKind::Function,
            name: name.to_string(),
            qualified_name: name.to_string(),
            file_path: "a.rs".to_string(),
            language: Language::Rust,
            start_line: 1,
            end_line: 2,
            start_column: 0,
            end_column: 0,
            docstring: None,
            signature: None,
            visibility: None,
            is_exported: false,
            is_async: false,
            is_static: false,
            is_abstract: false,
            decorators: Vec::new(),
            type_parameters: Vec::new(),
            return_type: None,
            updated_at: 0,
        }
    }

    fn affected(from_file: &str, subkind: Option<&str>) -> rem_graph_graph::graph::AffectedRef {
        rem_graph_graph::graph::AffectedRef {
            from_file: from_file.to_string(),
            line: 1,
            edge_kind: "ext_resource".to_string(),
            target: "res://player.gd".to_string(),
            edge_subkind: subkind.map(str::to_string),
        }
    }

    fn impact(
        changed: &str,
        affected: Vec<rem_graph_graph::graph::AffectedRef>,
    ) -> rem_graph_graph::graph::ResourceImpact {
        rem_graph_graph::graph::ResourceImpact {
            changed: changed.to_string(),
            affected,
        }
    }

    #[test]
    fn location_flag_prefers_explicit_location() {
        assert_eq!(
            location_flag(Some("global".to_string()), true, true),
            Some("global".to_string())
        );
    }

    #[test]
    fn location_flag_maps_global_then_local_then_none() {
        assert_eq!(location_flag(None, true, false), Some("global".to_string()));
        assert_eq!(location_flag(None, false, true), Some("local".to_string()));
        assert_eq!(location_flag(None, false, false), None);
    }

    #[test]
    fn truncate_field_leaves_short_values_unchanged() {
        assert_eq!(truncate_field("abc", 5), "abc");
        assert_eq!(truncate_field("abcde", 5), "abcde");
    }

    #[test]
    fn truncate_field_clips_and_appends_ellipsis() {
        assert_eq!(truncate_field("abcdef", 5), "abcd\u{2026}");
    }

    #[test]
    fn truncate_field_counts_chars_not_bytes() {
        let v = "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}";
        let out = truncate_field(v, 4);
        assert_eq!(out.chars().count(), 4);
        assert!(out.ends_with('\u{2026}'));
    }

    #[test]
    fn format_started_at_renders_epoch_ms_deterministically() {
        let s = format_started_at(0);
        assert!(
            s.contains("1970-01-01") || s.ends_with("ms"),
            "unexpected rendering: {s}"
        );
    }

    #[test]
    fn res_path_prefixes_res_scheme_and_normalizes_backslashes() {
        assert_eq!(res_path("scenes/main.tscn"), "res://scenes/main.tscn");
        assert_eq!(res_path("a\\b\\c.gd"), "res://a/b/c.gd");
    }

    #[test]
    fn is_godot_resource_path_matches_known_extensions_case_insensitive() {
        assert!(is_godot_resource_path("a.tres"));
        assert!(is_godot_resource_path("a.TSCN"));
        assert!(is_godot_resource_path("a.Res"));
        assert!(is_godot_resource_path("a.gd"));
        assert!(!is_godot_resource_path("a.rs"));
        assert!(!is_godot_resource_path("a.txt"));
    }

    #[test]
    fn audit_prefix_keep_no_filters_keeps_everything() {
        assert!(audit_prefix_keep("src/a.gd", &[], &[]));
    }

    #[test]
    fn audit_prefix_keep_include_requires_a_prefix_match() {
        let include = vec!["src/".to_string()];
        assert!(audit_prefix_keep("src/a.gd", &include, &[]));
        assert!(!audit_prefix_keep("assets/a.gd", &include, &[]));
    }

    #[test]
    fn audit_prefix_keep_exclude_drops_matching_prefix() {
        let exclude = vec!["gen/".to_string()];
        assert!(!audit_prefix_keep("gen/a.gd", &[], &exclude));
        assert!(audit_prefix_keep("src/a.gd", &[], &exclude));
    }

    #[test]
    fn audit_prefix_keep_normalizes_backslashes_on_both_sides() {
        let include = vec!["src\\sub".to_string()];
        assert!(audit_prefix_keep("src\\sub\\a.gd", &include, &[]));
        assert!(audit_prefix_keep("src/sub/a.gd", &include, &[]));
    }

    #[test]
    fn normalize_impact_input_strips_res_scheme() {
        assert_eq!(
            normalize_impact_input("res://scenes/main.tscn", Path::new("/proj")),
            "scenes/main.tscn"
        );
    }

    #[test]
    fn normalize_impact_input_strips_leading_curdir_and_folds_backslashes() {
        assert_eq!(
            normalize_impact_input("./a\\b.gd", Path::new("/proj")),
            "a/b.gd"
        );
        assert_eq!(
            normalize_impact_input(".\\a\\b.gd", Path::new("/proj")),
            "a/b.gd"
        );
    }

    #[test]
    #[cfg(unix)]
    fn normalize_impact_input_makes_absolute_under_project_relative() {
        assert_eq!(
            normalize_impact_input("/proj/scenes/x.tscn", Path::new("/proj")),
            "scenes/x.tscn"
        );
    }

    #[test]
    fn normalize_impact_input_absolute_outside_project_passes_through() {
        assert_eq!(
            normalize_impact_input("/other/x.tscn", Path::new("/proj")),
            "/other/x.tscn"
        );
    }

    #[test]
    fn empty_impact_note_none_when_affected_present() {
        let i = impact("x.gd", vec![affected("a.tscn", None)]);
        assert_eq!(empty_impact_note(&i), None);
    }

    #[test]
    fn empty_impact_note_none_for_non_godot_path() {
        let i = impact("src/lib.rs", Vec::new());
        assert_eq!(empty_impact_note(&i), None);
    }

    #[test]
    fn empty_impact_note_some_for_empty_godot_impact() {
        let i = impact("scenes/main.tscn", Vec::new());
        let note = empty_impact_note(&i).expect("godot path with empty impact yields a note");
        assert!(note.contains("no static references"));
    }

    #[test]
    fn verify_plan_view_categorizes_changed_and_affected_by_extension() {
        let i = impact(
            "player.gd",
            vec![affected("scenes/a.tscn", Some("script")), {
                let mut a = affected("data/b.tres", None);
                a.line = 7;
                a
            }],
        );
        let plan = verify_plan_view(&i);
        assert_eq!(plan.changed, "player.gd");
        assert_eq!(plan.load_scripts, vec!["res://player.gd".to_string()]);
        assert_eq!(plan.open_scenes, vec!["res://scenes/a.tscn".to_string()]);
        assert_eq!(plan.load_resources, vec!["res://data/b.tres".to_string()]);
        assert_eq!(plan.reasons.len(), 2);
        assert_eq!(plan.reasons[0].edge_subkind.as_deref(), Some("script"));
    }

    #[test]
    fn verify_plan_view_dedups_and_sorts_categories() {
        let i = impact(
            "scenes/main.tscn",
            vec![
                affected("z.gd", None),
                affected("a.gd", None),
                affected("a.gd", None),
            ],
        );
        let plan = verify_plan_view(&i);
        assert_eq!(
            plan.load_scripts,
            vec!["res://a.gd".to_string(), "res://z.gd".to_string()]
        );
        assert_eq!(plan.open_scenes, vec!["res://scenes/main.tscn".to_string()]);
        assert_eq!(plan.reasons.len(), 3);
    }

    #[test]
    fn exact_or_top_matches_prefers_exact_name() {
        let matches = vec![node("other"), node("target"), node("more")];
        let picked = exact_or_top_matches(&matches, "target");
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].name, "target");
    }

    #[test]
    fn exact_or_top_matches_matches_dotted_and_colon_suffix() {
        let matches = vec![node("Foo.target"), node("Bar::target")];
        let picked = exact_or_top_matches(&matches, "target");
        assert_eq!(picked.len(), 2);
    }

    #[test]
    fn describe_symbol_names_the_applied_filter() {
        assert_eq!(describe_symbol("target", None), "target");
        assert_eq!(
            describe_symbol("target", Some("alpha.ts")),
            "target\" in \"alpha.ts"
        );
    }

    #[test]
    fn exact_or_top_matches_refuses_fuzzy_only_matches() {
        let matches = vec![node("alpha"), node("beta")];
        let picked = exact_or_top_matches(&matches, "zzz");
        assert!(picked.is_empty());
    }

    #[test]
    fn exact_or_top_matches_accepts_exact_godot_resource_path() {
        let mut scene = node("Main");
        scene.file_path = "main.tscn".to_string();
        scene.language = Language::GodotScene;
        let matches = vec![scene];
        let picked = exact_or_top_matches(&matches, "main.tscn");
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].file_path, "main.tscn");
    }

    #[test]
    fn exact_or_top_matches_empty_input_yields_empty() {
        let matches: Vec<Node> = Vec::new();
        assert!(exact_or_top_matches(&matches, "x").is_empty());
    }

    #[test]
    fn parse_node_kind_accepts_known_and_rejects_unknown() {
        assert_eq!(parse_node_kind("function").unwrap(), NodeKind::Function);
        assert!(parse_node_kind("not-a-kind").is_err());
    }

    #[test]
    fn glob_matches_literal_star_and_question() {
        assert!(glob_matches("abc", "abc"));
        assert!(!glob_matches("abc", "abd"));
        assert!(glob_matches("a*c", "axxxc"));
        assert!(glob_matches("a?c", "abc"));
        assert!(!glob_matches("a?c", "a/c"));
        assert!(glob_matches("*", "anything"));
        assert!(glob_matches("", ""));
        assert!(!glob_matches("", "x"));
    }

    #[test]
    fn is_test_file_honors_explicit_filter_glob() {
        assert!(is_test_file("src/a.rs", Some("src/*")));
        assert!(!is_test_file("lib/a.rs", Some("src/*")));
    }

    #[test]
    fn is_test_file_default_heuristics() {
        assert!(is_test_file("src/a.test.ts", None));
        assert!(is_test_file("pkg/__tests__/a.js", None));
        assert!(is_test_file("app/tests/mod.rs", None));
        assert!(is_test_file("e2e/flow.spec.ts", None));
        assert!(!is_test_file("src/main.rs", None));
        // Go's test convention is a `_test.` stem, not a `.test.` one (#1507).
        assert!(is_test_file("pkg/math_test.go", None));
        assert!(is_test_file("math_test.go", None));
        // Directory patterns are path-SEGMENT anchored, so a repo-root test
        // directory (no leading slash) classifies like a nested one.
        assert!(is_test_file("e2e/flow.go", None));
        assert!(is_test_file("tests/mod.rs", None));
        assert!(!is_test_file("internal/latest.go", None));
        assert!(!is_test_file("src/route2e2e.ts", None));
    }

    #[test]
    fn project_name_tokens_splits_lowercases_and_dedups() {
        let tokens = project_name_tokens(Path::new("/x/My-Cool_Proj.v2"));
        assert!(tokens.contains("my"));
        assert!(tokens.contains("cool"));
        assert!(tokens.contains("proj"));
        assert!(tokens.contains("v2"));
    }

    #[test]
    fn project_name_tokens_empty_for_root() {
        assert!(project_name_tokens(Path::new("/")).is_empty());
    }

    #[test]
    fn map_counts_builds_json_object() {
        let v = map_counts(vec![("a".to_string(), 1), ("b".to_string(), 2)]);
        assert_eq!(v["a"], serde_json::json!(1));
        assert_eq!(v["b"], serde_json::json!(2));
    }

    #[test]
    fn format_number_inserts_thousands_separators() {
        assert_eq!(format_number(0), "0");
        assert_eq!(format_number(999), "999");
        assert_eq!(format_number(1000), "1,000");
        assert_eq!(format_number(1234567), "1,234,567");
    }

    #[test]
    fn format_duration_scales_units() {
        assert_eq!(format_duration(500), "500ms");
        assert_eq!(format_duration(1500), "1.5s");
        assert_eq!(format_duration(65_000), "1m 5s");
    }

    #[test]
    fn iso_like_millis_renders_rfc3339_for_valid_epoch() {
        assert!(iso_like_millis(0).starts_with("1970-01-01T00:00:00"));
    }

    #[test]
    fn now_millis_is_positive() {
        assert!(now_millis() > 0);
    }

    #[test]
    fn modified_millis_reads_file_mtime() {
        let dir = tmp("mtime");
        let file = dir.join("f.txt");
        fs::write(&file, b"x").unwrap();
        let meta = fs::metadata(&file).unwrap();
        assert!(modified_millis(&meta) > 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn db_path_is_under_rem_graph_dir() {
        // Reads REM_GRAPH_DIR, which a sibling test unsets and restores, so it
        // takes the same lock even though it never writes.
        let _env = crate::test_env::env_guard();
        if std::env::var(rem_graph_core::brand::ENV_DIR).is_err() {
            let dir = tmp("dbpath");
            let canonical = dir.canonicalize().unwrap();
            assert_eq!(
                db_path(&dir).unwrap(),
                canonical.join(".rem-graph/rem-graph.db")
            );
            assert_eq!(rem_graph_dir(&dir).unwrap(), canonical.join(".rem-graph"));
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn is_initialized_false_for_missing_db() {
        let dir = tmp("init");
        assert!(!is_initialized(&dir));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_required_project_errors_when_uninitialized() {
        let dir = tmp("required");
        let err = resolve_required_project(Some(dir.clone())).unwrap_err();
        assert_eq!(
            err.to_string(),
            format!(
                "RemGraph not initialized in {}; run `rem-graph init {}` to create or replace the index",
                dir.display(),
                dir.display()
            )
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_project_path_optional_returns_start_when_uninitialized() {
        let dir = tmp("resolve");
        assert_eq!(resolve_project_path_optional(&dir), dir);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ancestor_retarget_warning_is_a_no_op_when_nothing_was_retargeted() {
        // The common case is `requested == resolved`; warning there would print
        // on every ordinary run. Exercised for its no-panic/no-emit contract —
        // the emitting branch is covered end-to-end by
        // `tests/ancestor_retarget_warning.rs`, which can actually capture
        // stderr.
        let same = PathBuf::from("/proj");
        warn_ancestor_index_retarget(&same, &same);
    }

    #[test]
    fn normalize_lexical_leading_parentdir_is_preserved() {
        assert_eq!(
            normalize_lexical(Path::new("../a/b")),
            PathBuf::from("../a/b")
        );
    }

    #[test]
    fn normalize_lexical_empty_becomes_curdir() {
        assert_eq!(normalize_lexical(Path::new("")), PathBuf::from("."));
        assert_eq!(normalize_lexical(Path::new(".")), PathBuf::from("."));
    }

    #[test]
    fn absolute_path_joins_relative_onto_cwd() {
        let out = absolute_path("some/rel");
        assert!(out.is_absolute());
        assert!(out.ends_with("some/rel"));
    }

    #[test]
    fn should_run_serve_services_requires_an_existing_index_root_in_cli_tests() {
        let dir = tmp("serve-svc");
        assert!(!should_run_serve_services(true, &dir));
        assert!(!should_run_serve_services(false, &dir));
        fs::create_dir(dir.join(".rem-graph")).unwrap();
        assert!(should_run_serve_services(true, &dir));
        assert!(should_run_serve_services(false, &dir));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn godot_honesty_empty_has_no_signal_and_null_json() {
        let s = GodotHonestySummary::default();
        assert!(!s.has_signal());
        assert!(!s.is_dynamically_reachable());
        assert_eq!(s.reachability_sources(), "");
        assert_eq!(s.as_json(), serde_json::Value::Null);
    }

    #[test]
    fn godot_honesty_scene_and_autoload_sources() {
        let s = GodotHonestySummary {
            reached_via_scene: true,
            reached_via_autoload: true,
            dynamic_unresolved: vec!["call_deferred".to_string()],
        };
        assert!(s.has_signal());
        assert!(s.is_dynamically_reachable());
        assert_eq!(s.reachability_sources(), "signal/get_node/group/autoload");
        let j = s.as_json();
        assert_eq!(j["dynamicallyReachable"], serde_json::json!(true));
        assert_eq!(j["reachedViaScene"], serde_json::json!(true));
        assert_eq!(j["reachedViaAutoload"], serde_json::json!(true));
        assert_eq!(j["dynamicUnresolved"], serde_json::json!(["call_deferred"]));
    }

    #[test]
    fn godot_honesty_only_unresolved_has_signal_but_not_reachable() {
        let s = GodotHonestySummary {
            reached_via_scene: false,
            reached_via_autoload: false,
            dynamic_unresolved: vec!["x".to_string()],
        };
        assert!(s.has_signal());
        assert!(!s.is_dynamically_reachable());
        assert_eq!(s.reachability_sources(), "");
        assert_ne!(s.as_json(), serde_json::Value::Null);
    }

    #[test]
    fn node_summary_from_node_copies_key_fields() {
        let s = NodeSummary::from(&node("frobnicate"));
        assert_eq!(s.name, "frobnicate");
        assert_eq!(s.kind, NodeKind::Function);
        assert_eq!(s.file_path, "a.rs");
        assert_eq!(s.start_line, 1);
    }

    #[test]
    fn generate_completion_bytes_are_non_empty_for_bash() {
        let bytes = generate_completion_bytes(clap_complete::Shell::Bash).unwrap();
        assert!(!bytes.is_empty());
        assert!(String::from_utf8_lossy(&bytes).contains("rem-graph"));
    }

    #[test]
    fn env_path_none_for_empty_or_unset_some_for_value() {
        let mut env = crate::test_env::env_guard();
        let key = "REM_GRAPH_TEST_ENV_PATH_UNSET_XYZ";
        env.remove(key);
        assert_eq!(env_path(key), None);
        env.set(key, "");
        assert_eq!(env_path(key), None);
        env.set(key, "/some/where");
        assert_eq!(env_path(key), Some(PathBuf::from("/some/where")));
    }
}

#[cfg(test)]
mod formatter_and_env_tests {
    use super::*;
    use crate::test_env::env_guard;
    use rem_graph_core::types::{FileRecord, Language, NodeKind};

    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "cg-cli-fmt-{tag}-{}-{}",
            std::process::id(),
            now_millis()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn summary(name: &str, kind: NodeKind, file: &str, line: i64) -> NodeSummary {
        NodeSummary {
            name: name.to_string(),
            kind,
            file_path: file.to_string(),
            start_line: line,
        }
    }

    fn file_record(path: &str, language: Language, node_count: i64) -> FileRecord {
        FileRecord {
            path: path.to_string(),
            content_hash: "hash".to_string(),
            language,
            size: 100,
            modified_at: 0,
            indexed_at: 0,
            node_count,
            errors: Vec::new(),
            generated: false,
        }
    }

    #[test]
    fn rem_graph_dir_and_db_path_default_layout() {
        let mut env = env_guard();
        env.remove("REM_GRAPH_DIR");
        let proj = tmp("default-layout");
        let canonical = proj.canonicalize().unwrap();
        assert_eq!(rem_graph_dir(&proj).unwrap(), canonical.join(".rem-graph"));
        assert_eq!(
            db_path(&proj).unwrap(),
            canonical.join(".rem-graph/rem-graph.db")
        );
        env.assert_intact();
        let _ = fs::remove_dir_all(&proj);
    }

    #[test]
    fn file_output_from_file_record_copies_fields() {
        let fr = file_record("src/x.rs", Language::Rust, 4);
        let out = FileOutput::from(&fr);
        assert_eq!(out.path, "src/x.rs");
        assert_eq!(out.node_count, 4);
        assert_eq!(out.size, 100);
        let json = serde_json::to_string(&out).unwrap();
        assert!(json.contains("\"nodeCount\":4"));
    }

    #[test]
    fn search_output_from_search_result_serializes_score() {
        let n = Node {
            id: "function:q".to_string(),
            kind: NodeKind::Function,
            name: "q".to_string(),
            qualified_name: "q".to_string(),
            file_path: "a.rs".to_string(),
            language: Language::Rust,
            start_line: 1,
            end_line: 2,
            start_column: 0,
            end_column: 0,
            docstring: None,
            signature: None,
            visibility: None,
            is_exported: false,
            is_async: false,
            is_static: false,
            is_abstract: false,
            decorators: Vec::new(),
            type_parameters: Vec::new(),
            return_type: None,
            updated_at: 0,
        };
        let sr = SearchResult {
            node: n,
            score: 0.75,
        };
        let out = SearchOutput::from(&sr);
        assert_eq!(out.score, 0.75);
        assert_eq!(out.node.name, "q");
        let json = serde_json::to_string(&out).unwrap();
        assert!(json.contains("\"score\":0.75"));
    }

    #[test]
    fn search_human_result_line_has_no_percentage() {
        // #1045: the raw FTS score is not a percentage; multiplying by 100 emits
        // nonsensical values like "12042%". Results are already best-match-first,
        // so the human-readable line must NOT print any percentage at all.
        let n = query_test_node("myFunc");
        let sr = SearchResult {
            node: n,
            score: 120.42,
        };
        let line = format_search_result_line(&sr);
        assert!(
            !line.contains('%'),
            "human query output must not contain a percentage: {line:?}"
        );
        assert!(
            line.contains(&NodeKind::Function.to_string()),
            "kind must be shown: {line:?}"
        );
        assert!(line.contains("myFunc"), "name must be shown: {line:?}");
    }

    #[test]
    fn search_human_result_line_pads_the_kind_to_twelve_columns() {
        // Upstream prints `kind.padEnd(12) + name`; the kind must not run into the name.
        let sr = SearchResult {
            node: query_test_node("myFunc"),
            score: 1.0,
        };
        assert_eq!(format_search_result_line(&sr), "function    myFunc");
    }

    #[test]
    fn query_json_output_still_carries_raw_score() {
        // #1045: the percentage is dropped from the HUMAN output only. The
        // machine-readable --json output keeps the raw score for
        // sorting/thresholding, exactly as upstream does.
        let n = query_test_node("myFunc");
        let sr = SearchResult {
            node: n,
            score: 120.42,
        };
        let out = SearchOutput::from(&sr);
        let json = serde_json::to_string(&out).unwrap();
        assert!(
            json.contains("\"score\":120.42"),
            "json must retain the raw score: {json}"
        );
    }

    fn query_test_node(name: &str) -> Node {
        Node {
            id: format!("function:{name}"),
            kind: NodeKind::Function,
            name: name.to_string(),
            qualified_name: name.to_string(),
            file_path: "src/a.rs".to_string(),
            language: Language::Rust,
            start_line: 42,
            end_line: 43,
            start_column: 0,
            end_column: 0,
            docstring: None,
            signature: None,
            visibility: None,
            is_exported: false,
            is_async: false,
            is_static: false,
            is_abstract: false,
            decorators: Vec::new(),
            type_parameters: Vec::new(),
            return_type: None,
            updated_at: 0,
        }
    }

    #[test]
    fn print_index_result_covers_all_four_branches() {
        print_index_result(&IndexSummary {
            files_indexed: 5,
            files_skipped: 2,
            files_errored: 0,
            files_skipped_unsupported: 0,
            top_unsupported_extensions: Vec::new(),
            nodes_created: 10,
            edges_created: 3,
            duration_ms: 1200,
            warnings: vec!["a.cpp: parse produced no symbols (tree has errors)".to_string()],
        });
        print_index_result(&IndexSummary {
            files_indexed: 0,
            files_skipped: 0,
            files_errored: 4,
            files_skipped_unsupported: 0,
            top_unsupported_extensions: Vec::new(),
            nodes_created: 0,
            edges_created: 0,
            duration_ms: 5,
            warnings: Vec::new(),
        });
        print_index_result(&IndexSummary {
            files_indexed: 0,
            files_skipped: 0,
            files_errored: 0,
            files_skipped_unsupported: 3,
            top_unsupported_extensions: vec![(".move".to_string(), 3)],
            nodes_created: 0,
            edges_created: 0,
            duration_ms: 5,
            warnings: Vec::new(),
        });
        print_index_result(&IndexSummary {
            files_indexed: 0,
            files_skipped: 0,
            files_errored: 0,
            files_skipped_unsupported: 0,
            top_unsupported_extensions: Vec::new(),
            nodes_created: 0,
            edges_created: 0,
            duration_ms: 5,
            warnings: Vec::new(),
        });
    }

    #[test]
    fn print_related_empty_and_nonempty_paths() {
        print_related("Callers", "foo", &[]);
        let nodes = vec![summary("foo", NodeKind::Function, "a.rs", 1)];
        print_related("Callers", "foo", &nodes);
    }

    #[test]
    fn print_by_file_groups_and_sorts() {
        let nodes = vec![
            summary("b", NodeKind::Function, "z.rs", 2),
            summary("a", NodeKind::Function, "a.rs", 1),
        ];
        print_by_file(&nodes);
    }

    #[test]
    fn print_files_flat_grouped_tree_smoke() {
        let files = vec![
            file_record("src/a.rs", Language::Rust, 3),
            file_record("src/sub/b.gd", Language::Gdscript, 1),
        ];
        print_files_flat(&files);
        print_files_grouped(&files);
        print_files_tree(&files, None);
        print_files_tree(&files, Some(1));
    }

    #[test]
    fn print_audit_and_verify_plan_smoke() {
        use rem_graph_graph::graph::{AffectedRef, DanglingRef, OrphanResource, ResourceImpact};
        print_audit_orphans(&[]);
        print_audit_orphans(&[OrphanResource {
            file_path: "x.tres".to_string(),
            reason: "unused".to_string(),
            confidence: "high".to_string(),
            note: Some("maybe dynamic".to_string()),
        }]);
        print_audit_dangling(&[]);
        print_audit_dangling(&[DanglingRef {
            from_file: "a.tscn".to_string(),
            target_path: "missing.png".to_string(),
            line: 3,
            kind: "ext_resource".to_string(),
        }]);
        let empty = ResourceImpact {
            changed: "a.gd".to_string(),
            affected: Vec::new(),
        };
        print_audit_impact(&empty);
        let impact = ResourceImpact {
            changed: "a.gd".to_string(),
            affected: vec![
                AffectedRef {
                    from_file: "b.tscn".to_string(),
                    line: 2,
                    edge_kind: "instantiates".to_string(),
                    target: "a.gd".to_string(),
                    edge_subkind: Some("scene_instance".to_string()),
                },
                AffectedRef {
                    from_file: "c.gd".to_string(),
                    line: 4,
                    edge_kind: "calls".to_string(),
                    target: "a.gd".to_string(),
                    edge_subkind: None,
                },
            ],
        };
        print_audit_impact(&impact);
        print_verify_plan(&verify_plan_view(&impact));
    }

    #[test]
    fn godot_honesty_print_cli_smoke() {
        let s = GodotHonestySummary {
            reached_via_scene: true,
            dynamic_unresolved: vec!["emit_signal".to_string()],
            ..Default::default()
        };
        s.print_cli(true);
        s.print_cli(false);
    }

    #[test]
    fn print_json_helpers_emit_valid_json() {
        print_json(&json!({ "a": 1 })).unwrap();
        print_json_pretty(&json!({ "b": [1, 2] })).unwrap();
    }

    #[test]
    fn home_dir_resolves_from_home_then_userprofile_then_errors() {
        let mut env = env_guard();
        env.set("HOME", "/home/tester");
        assert_eq!(home_dir().unwrap(), PathBuf::from("/home/tester"));
        env.remove("HOME");
        env.remove("USERPROFILE");
        assert!(home_dir().is_err());
    }

    #[test]
    fn completion_target_paths_per_shell() {
        let mut env = env_guard();
        env.set("HOME", "/h");
        env.remove("XDG_DATA_HOME");
        env.remove("LOCALAPPDATA");

        assert_eq!(
            completion_target(Shell::Bash).unwrap(),
            PathBuf::from("/h/.local/share/bash-completion/completions/rem-graph")
        );
        assert_eq!(
            completion_target(Shell::Zsh).unwrap(),
            PathBuf::from("/h/.zfunc/_rem-graph")
        );
        assert_eq!(
            completion_target(Shell::Fish).unwrap(),
            PathBuf::from("/h/.config/fish/completions/rem-graph.fish")
        );
        assert_eq!(
            completion_target(Shell::PowerShell).unwrap(),
            PathBuf::from("/h/.local/share/rem-graph/completion.ps1")
        );
        assert_eq!(
            completion_target(Shell::Elvish).unwrap(),
            PathBuf::from("/h/.config/rem-graph/completion.elv")
        );
        env.set("XDG_DATA_HOME", "/xdg");
        assert_eq!(
            completion_target(Shell::Bash).unwrap(),
            PathBuf::from("/xdg/bash-completion/completions/rem-graph")
        );
    }

    #[test]
    fn powershell_profile_path_override_then_userprofile_then_error() {
        let mut env = env_guard();

        env.set("REM_GRAPH_PS_PROFILE", "/custom/profile.ps1");
        assert_eq!(
            powershell_profile_path().unwrap(),
            PathBuf::from("/custom/profile.ps1")
        );
        env.remove("REM_GRAPH_PS_PROFILE");
        env.set("USERPROFILE", "/up");
        assert_eq!(
            powershell_profile_path().unwrap(),
            PathBuf::from("/up/Documents/WindowsPowerShell/Microsoft.PowerShell_profile.ps1")
        );
        env.remove("USERPROFILE");
        env.remove("HOME");
        assert!(powershell_profile_path().is_err());
    }

    #[test]
    fn write_completion_file_creates_parent_and_writes() {
        let dir = tmp("wcf");
        let target = dir.join("nested/deep/rem-graph");
        write_completion_file(&target, b"# completion").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "# completion");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn append_dot_source_once_is_idempotent() {
        let dir = tmp("ads");
        let profile = dir.join("profile.ps1");
        let script = dir.join("completion.ps1");
        assert!(append_dot_source_once(&profile, &script).unwrap());
        assert!(!append_dot_source_once(&profile, &script).unwrap());
        let body = fs::read_to_string(&profile).unwrap();
        let line = format!(". \"{}\"", script.display());
        assert_eq!(body.lines().filter(|l| l.trim() == line).count(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn http_log_path_lands_under_registry_dir() {
        let mut env = env_guard();
        let dir = tmp("httplog");
        env.set("REM_GRAPH_HTTP_REGISTRY_DIR", &dir);
        let p = http_log_path("127.0.0.1:8111");
        assert!(p.starts_with(&dir));
        assert!(p.extension().is_some_and(|e| e == "log"));
        env.assert_intact();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn print_http_table_empty_and_nonempty() {
        use rem_graph_daemon::http_registry::{HttpMode, HttpServerInfo};
        print_http_table(&[]);
        print_http_table(&[HttpServerInfo {
            pid: 4242,
            addr: "127.0.0.1:8111".to_string(),
            mode: HttpMode::Global,
            project: Some("/a/very/long/project/path/that/exceeds/the/column/width".to_string()),
            started_at: 1_700_000_000_000,
            version: VERSION.to_string(),
            log_file: Some("/tmp/x.log".to_string()),
        }]);
    }

    #[test]
    fn print_http_conflict_and_note_others_isolated() {
        use rem_graph_daemon::http_registry::{HttpMode, HttpServerInfo};
        let info = HttpServerInfo {
            pid: 99,
            addr: "127.0.0.1:9999".to_string(),
            mode: HttpMode::Pinned,
            project: Some("/proj".to_string()),
            started_at: 1_700_000_000_000,
            version: VERSION.to_string(),
            log_file: Some("/tmp/y.log".to_string()),
        };
        print_http_conflict(&info);
        let mut env = env_guard();
        let dir = tmp("noteothers");
        env.set("REM_GRAPH_HTTP_REGISTRY_DIR", &dir);
        note_other_running_servers("127.0.0.1:1234");
        env.assert_intact();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn is_http_detach_internal_reads_env_marker() {
        let mut env = env_guard();
        let key = rem_graph_daemon::REM_GRAPH_HTTP_DETACH_INTERNAL;
        env.remove(key);
        assert!(!is_http_detach_internal());
        env.set(key, "1");
        assert!(is_http_detach_internal());
    }

    #[test]
    fn generate_completion_bytes_nonempty_for_each_shell() {
        for shell in [
            Shell::Bash,
            Shell::Zsh,
            Shell::Fish,
            Shell::PowerShell,
            Shell::Elvish,
        ] {
            let bytes = generate_completion_bytes(shell).unwrap();
            assert!(bytes.len() > 100);
            assert!(String::from_utf8_lossy(&bytes).contains("rem-graph"));
        }
    }

    #[test]
    fn install_completions_writes_zsh_fish_elvish_into_home() {
        let mut env = env_guard();
        let dir = tmp("install-comp");
        env.set("HOME", &dir);
        env.remove("XDG_DATA_HOME");

        // Every step re-asserts the guarded env BEFORE writing, so a stolen
        // HOME fails here instead of installing into the real home directory.
        env.assert_intact();
        install_completions(Shell::Zsh).unwrap();
        assert!(dir.join(".zfunc/_rem-graph").is_file());

        env.assert_intact();
        install_completions(Shell::Fish).unwrap();
        assert!(
            dir.join(".config/fish/completions/rem-graph.fish")
                .is_file()
        );

        env.assert_intact();
        install_completions(Shell::Elvish).unwrap();
        let elv = dir.join(".config/rem-graph/completion.elv");
        assert!(elv.is_file());
        assert!(fs::read_to_string(&elv).unwrap().contains("rem-graph"));

        env.assert_intact();
        install_completions(Shell::Bash).unwrap();
        assert!(
            dir.join(".local/share/bash-completion/completions/rem-graph")
                .is_file()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_completions_powershell_writes_script_and_dot_sources_profile() {
        let mut env = env_guard();
        let dir = tmp("install-ps");
        let profile = dir.join("profile.ps1");
        env.set("LOCALAPPDATA", &dir);
        env.set("REM_GRAPH_PS_PROFILE", &profile);

        env.assert_intact();
        install_completions(Shell::PowerShell).unwrap();
        let script = dir.join("rem-graph").join("completion.ps1");
        assert!(script.is_file());
        env.assert_intact();
        install_completions(Shell::PowerShell).unwrap();
        let line = format!(". \"{}\"", script.display());
        let body = fs::read_to_string(&profile).unwrap();
        assert_eq!(body.lines().filter(|l| l.trim() == line).count(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_event_spinner_message_avoids_zero_of_zero_during_scan() {
        use rem_graph_daemon::{SyncClientEvent, SyncPhase};

        let mut saw_progress = false;
        assert_eq!(
            sync_event_spinner_message(&SyncClientEvent::Queued { position: 2 }, &mut saw_progress)
                .as_deref(),
            Some("Waiting in daemon sync queue (pos 2)…")
        );
        assert_eq!(
            sync_event_spinner_message(
                &SyncClientEvent::Progress { done: 0, total: 0 },
                &mut saw_progress
            )
            .as_deref(),
            Some("Syncing via daemon…")
        );
        assert!(
            !saw_progress,
            "zero-total scan heartbeat must not lock spinner at 0/0"
        );
        assert_eq!(
            sync_event_spinner_message(
                &SyncClientEvent::Heartbeat {
                    phase: SyncPhase::Running,
                    position: None,
                },
                &mut saw_progress
            )
            .as_deref(),
            Some("Syncing via daemon…")
        );
        assert_eq!(
            sync_event_spinner_message(
                &SyncClientEvent::Progress { done: 3, total: 10 },
                &mut saw_progress
            )
            .as_deref(),
            Some("Syncing 3/10 files")
        );
        assert!(saw_progress);
        assert_eq!(
            sync_event_spinner_message(
                &SyncClientEvent::Heartbeat {
                    phase: SyncPhase::Running,
                    position: None,
                },
                &mut saw_progress
            ),
            None,
            "running heartbeat must not overwrite real file progress"
        );
    }

    #[test]
    fn enrich_direct_sync_error_adds_cli_hint_only_for_sync_lock_timeout() {
        use rem_graph_store::{IndexLeaseError, StoreError};

        let sync_err = enrich_direct_sync_error(anyhow::Error::from(StoreError::Lease(
            IndexLeaseError::TimedOut {
                path: PathBuf::from("/tmp/p/.rem-graph/sync.lock"),
            },
        )));
        let rendered = format!("{sync_err:#}");
        assert!(rendered.contains("sync.lock"), "{rendered}");
        assert!(rendered.contains("--wait-timeout"), "{rendered}");
        assert!(!rendered.contains("permanent index lock"), "{rendered}");

        let index_err = enrich_direct_sync_error(anyhow::Error::from(StoreError::Lease(
            IndexLeaseError::TimedOut {
                path: PathBuf::from("/tmp/p/.rem-graph/index.lock"),
            },
        )));
        let index_rendered = format!("{index_err:#}");
        assert!(
            index_rendered.contains("permanent index lock"),
            "{index_rendered}"
        );
        assert!(
            !index_rendered.contains("--wait-timeout"),
            "{index_rendered}"
        );
    }

    #[test]
    fn compact_status_handles_clean_stale_retry_non_current_and_bounded_retries() {
        use rem_graph_store::{ExtractionStatus, IndexLease, Store, StoreError};
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "rem-graph-compact-status-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(root.join("src")).unwrap();
        let root = root.canonicalize().unwrap();
        let _cleanup = Cleanup(root.clone());

        let run_git = |args: &[&str]| {
            let mut cmd = std::process::Command::new("git");
            cmd.current_dir(&root);
            for var in [
                "GIT_DIR",
                "GIT_WORK_TREE",
                "GIT_COMMON_DIR",
                "GIT_INDEX_FILE",
                "GIT_OBJECT_DIRECTORY",
                "GIT_NAMESPACE",
                "GIT_PREFIX",
            ] {
                cmd.env_remove(var);
            }
            let out = cmd
                .args([
                    "-c",
                    "user.name=rg",
                    "-c",
                    "user.email=rg@example.invalid",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(args)
                .output()
                .expect("run git");
            assert!(
                out.status.success(),
                "git {args:?} failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        };

        run_git(&["init", "-q", "."]);
        fs::write(root.join(".git/info/exclude"), ".rem-graph/\n").unwrap();
        for (k, v) in [
            ("core.autocrlf", "false"),
            ("core.ignorecase", "false"),
            ("core.precomposeunicode", "false"),
        ] {
            run_git(&["config", k, v]);
        }
        fs::write(
            root.join("src/a.ts"),
            "export function alpha(): number { return 1; }\n",
        )
        .unwrap();
        fs::write(
            root.join("src/b.ts"),
            "export function beta(): number { return 2; }\n",
        )
        .unwrap();
        run_git(&["add", "-A"]);
        run_git(&["commit", "-q", "-m", "initial"]);

        rem_graph_watch::sync_project_once(&root).expect("initial sync");
        let resolved = index_paths(&root).expect("index_paths");
        let open_current = || {
            Store::open_for_status(&resolved, Instant::now() + Duration::from_secs(5), || false)
                .expect("open_for_status")
                .into_store()
                .expect("Current store")
        };

        let (_, source) = rem_graph_watch::pending_project_changes_detailed(&root, &open_current())
            .expect("probe source");
        let fast_path_active = source == rem_graph_watch::PendingSource::GitFastPath;

        // 1. Clean GitFastPath: 0 extra store opens beyond Lease #1.
        if fast_path_active {
            let mut extra_opens = 0usize;
            let outcome = collect_compact_status(&root, open_current(), None, || {
                extra_opens += 1;
                Store::open_for_status(&resolved, Instant::now() + Duration::from_secs(5), || false)
            })
            .expect("clean compact status");
            match outcome {
                CompactStatusOutcome::Ready { compact, pending } => {
                    assert!(pending.is_empty());
                    assert!(!compact.resolution_incomplete);
                    assert!(compact.files_needing_attention.is_empty());
                }
                CompactStatusOutcome::NonCurrent(_) => {
                    panic!("expected Ready on clean fast path, got NonCurrent")
                }
                CompactStatusOutcome::RebuildingAfterRetries => {
                    panic!("expected Ready on clean fast path, got RebuildingAfterRetries")
                }
            }
            assert_eq!(
                extra_opens, 0,
                "clean compact fast path must not open a second lease"
            );
        }

        // 2. Lease #2 non-Current state (`Missing`) and `StoreError`: must
        // surface immediately as `NonCurrent` with 1 call (never misreported
        // as `RebuildingAfterRetries` and never wasting a second timeout).
        fs::write(
            root.join("src/a.ts"),
            "export function alpha(): number { return 2; }\n",
        )
        .unwrap();
        let uninit_dir = std::env::temp_dir().join(format!(
            "rem-graph-compact-uninit-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&uninit_dir).unwrap();
        let _cleanup_uninit = Cleanup(uninit_dir.clone());
        let uninit_paths = index_paths(&uninit_dir).expect("uninit paths");
        let mut missing_calls = 0usize;
        let missing_outcome = collect_compact_status(&root, open_current(), None, || {
            missing_calls += 1;
            Store::open_for_status(
                &uninit_paths,
                Instant::now() + Duration::from_secs(5),
                || false,
            )
        })
        .expect("missing outcome");
        assert_eq!(missing_calls, 1);
        match missing_outcome {
            CompactStatusOutcome::NonCurrent(boxed) => match *boxed {
                Ok(open) => {
                    assert!(!open.rebuilding);
                    assert_eq!(open.status, Some(ExtractionStatus::Missing));
                }
                Err(error) => panic!("expected Ok(Missing), got Err({error})"),
            },
            _ => panic!("expected NonCurrent(Ok(Missing))"),
        }

        let mut err_calls = 0usize;
        let err_outcome = collect_compact_status(&root, open_current(), None, || {
            err_calls += 1;
            Err(StoreError::StateRejected {
                status: ExtractionStatus::Future { built: 99 },
            })
        })
        .expect("error outcome");
        assert_eq!(err_calls, 1);
        assert!(matches!(
            err_outcome,
            CompactStatusOutcome::NonCurrent(boxed)
                if matches!(*boxed, Err(StoreError::StateRejected { .. }))
        ));

        // 3. Lease #2 contention (`rebuilding: true`): returns `NonCurrent`
        // immediately after 1 bounded probe instead of burning a second timeout.
        let mut busy_calls = 0usize;
        let busy_outcome = collect_compact_status(&root, open_current(), None, || {
            busy_calls += 1;
            let _exclusive = IndexLease::acquire_exclusive_existing(
                &resolved,
                Instant::now() + Duration::from_secs(5),
                || false,
            )
            .expect("acquire exclusive lease");
            Store::open_for_status(
                &resolved,
                Instant::now() + Duration::from_millis(15),
                || false,
            )
        })
        .expect("busy outcome");
        assert_eq!(busy_calls, 1);
        match busy_outcome {
            CompactStatusOutcome::NonCurrent(boxed) => match *boxed {
                Ok(open) => assert!(open.rebuilding),
                Err(error) => panic!("expected Ok(rebuilding), got Err({error})"),
            },
            _ => panic!("expected NonCurrent(Ok(rebuilding))"),
        }

        // 4. `Stale` retry refreshes `CompactStatusSnapshot` (no torn false OK):
        // Lease #1 sees clean `resolution_incomplete == false` and healthy
        // `files_needing_attention`. Between Lease #1 and Lease #2 a concurrent
        // sync commits `src/a.ts`, marks `resolution_incomplete`, and wipes
        // `src/b.ts`'s `node_count = 0`. The retry must refresh BOTH `compact`
        // and `pending`, reporting `pending.is_empty()` alongside the new
        // warnings instead of false "OK".
        if fast_path_active {
            run_git(&["add", "-A"]);
            run_git(&["commit", "-q", "-m", "pending commit"]);
            let mut stale_calls = 0usize;
            let retried = collect_compact_status(&root, open_current(), None, || {
                stale_calls += 1;
                if stale_calls == 1 {
                    rem_graph_watch::sync_project_once(&root).expect("concurrent sync");
                    let conn = rusqlite::Connection::open(resolved.current_db()).unwrap();
                    conn.execute(
                        "INSERT OR REPLACE INTO l_project_metadata (key, value, updated_at, layer, born) \
                         VALUES (?1, '1', 1, 1, 1)",
                        [Store::RESOLUTION_INCOMPLETE_KEY],
                    )
                    .unwrap();
                    conn.execute(
                        "UPDATE l_files SET node_count = 0 WHERE path = 'src/b.ts'",
                        [],
                    )
                    .unwrap();
                }
                Store::open_for_status(
                    &resolved,
                    Instant::now() + Duration::from_secs(5),
                    || false,
                )
            })
            .expect("retried compact status");
            assert_eq!(
                stale_calls, 2,
                "Lease #2 saw Stale, then attempt #2 refreshed Lease #1' and answered clean without Lease #2'"
            );
            match retried {
                CompactStatusOutcome::Ready { compact, pending } => {
                    assert!(pending.is_empty(), "post-sync pending must be empty");
                    assert!(
                        compact.resolution_incomplete,
                        "retry must refresh resolution_incomplete to prevent false OK"
                    );
                    assert!(
                        compact
                            .files_needing_attention
                            .iter()
                            .any(|row| row.path == "src/b.ts"),
                        "retry must refresh files_needing_attention to prevent false OK: {:?}",
                        compact.files_needing_attention
                    );
                }
                _ => panic!("expected Ready after Stale retry"),
            }

            // 5. Two consecutive `Stale` races terminate cleanly as
            // `RebuildingAfterRetries` (bounded retries, no infinite loop).
            fs::write(
                root.join("src/a.ts"),
                "export function alpha(): number { return 3; }\n",
            )
            .unwrap();
            let mut double_stale_calls = 0usize;
            let double_stale = collect_compact_status(&root, open_current(), None, || {
                double_stale_calls += 1;
                if double_stale_calls == 1 || double_stale_calls == 3 {
                    let conn = rusqlite::Connection::open(resolved.current_db()).unwrap();
                    conn.execute(
                        "UPDATE l_project_metadata SET value = value || ' ' WHERE key = ?1",
                        [rem_graph_watch::GIT_PENDING_KEY],
                    )
                    .unwrap();
                }
                Store::open_for_status(&resolved, Instant::now() + Duration::from_secs(5), || false)
            })
            .expect("double stale outcome");
            assert_eq!(double_stale_calls, 3);
            assert!(matches!(
                double_stale,
                CompactStatusOutcome::RebuildingAfterRetries
            ));
        }
    }
}
