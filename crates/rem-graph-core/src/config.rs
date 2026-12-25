//! Configuration module for RemGraph.
//!
//! Project-scoped callers load immutable [`Config`] values from the current
//! [`IndexPaths`] root. Config is optional — a missing current-root file uses all
//! defaults, matching the upstream zero-config UX.
//!
//! ### Config Sources
//! - `max_file_size`: upstream extraction/index.ts:101 (skip files >1MB)
//! - `ignore_dirs`: upstream extraction/index.ts:117-145 (default per-ecosystem dirs)
//! - `watch`: upstream sync/watch-policy.ts (debounce, enable/disable)
//!
//! ### Defaults
//! - app.log_level: "info"
//! - indexing.max_file_size: 1048576 bytes
//! - indexing.ignore_dirs: standard per-ecosystem names (node_modules, target, dist, etc.)
//! - watch.enabled: true
//! - watch.debounce_ms: 2000
//!
//! There is NO process-global config. Every project-scoped operation loads its own
//! immutable [`Config`] with [`Config::load_for_paths`] and passes the returned
//! [`Arc`] down; process bootstrap (which has no addressed project yet) uses
//! [`Config::load_env_or_default`], whose result may only configure the logger.

use crate::IndexPaths;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Top-level configuration.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub app: AppConfig,
    #[serde(default)]
    pub indexing: IndexingConfig,
    #[serde(default)]
    pub watch: WatchConfig,
    /// `[terms]` as written. [`crate::terms`] reads it, so a wrong value there
    /// disables terms alone instead of failing the whole file.
    #[serde(default)]
    pub terms: Option<toml::Value>,
    /// `[flows]` as written, read by [`crate::flows`] for the same reason.
    #[serde(default)]
    pub flows: Option<toml::Value>,
    /// `[daemon]` as written, read by [`Config::daemon_settings`] so a wrong
    /// value there does not fail the whole file and stop indexing.
    #[serde(default)]
    pub daemon: Option<toml::Value>,
    /// `[layers]` as written, read by [`Config::layers_settings`].
    #[serde(default)]
    pub layers: Option<toml::Value>,
    /// `[node]` as written, read by [`Config::node_settings`] so a wrong
    /// value there does not fail the whole file.
    #[serde(default)]
    pub node: Option<toml::Value>,
    /// `[explore]` as written, read by [`Config::explore_settings`] so a wrong
    /// value there does not fail the whole file.
    #[serde(default)]
    pub explore: Option<toml::Value>,
}

/// Environment override for `rem_graph_explore` default mode (`skeleton` or `full`).
pub const EXPLORE_MODE_ENV: &str = "REM_GRAPH_EXPLORE_MODE";

/// `[explore]`: default rendering mode and skeleton budget for
/// `rem_graph_explore` / `rem-graph explore`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ExploreConfig {
    /// Default output mode when the caller omits `mode` (`"full"` or `"skeleton"`).
    pub default_mode: ExploreDefaultMode,
    /// Optional default character cap for `"skeleton"` mode when the caller omits
    /// `maxChars`. Clamped to `[MIN_EXPLORE_MAX_CHARS, budget.max_output_chars]`;
    /// never constrains explicit `"full"` mode.
    pub max_chars: Option<usize>,
    /// Keys not read here, kept so they can be warned about.
    #[serde(flatten)]
    pub unknown: BTreeMap<String, toml::Value>,
}

/// `[explore] default_mode`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExploreDefaultMode {
    /// Include verbatim source snippets up to the tier budget.
    Full,
    /// Return structure, relationships, and ranked symbol signatures with line ranges.
    #[default]
    Skeleton,
}

impl ExploreDefaultMode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Skeleton => "skeleton",
        }
    }
}

/// Parse an [`EXPLORE_MODE_ENV`] value (`"skeleton"` or `"full"`, case-insensitive).
#[must_use]
pub fn parse_explore_mode_env(raw: Option<&str>) -> Option<ExploreDefaultMode> {
    let trimmed = raw?.trim();
    if trimmed.eq_ignore_ascii_case("skeleton") {
        Some(ExploreDefaultMode::Skeleton)
    } else if trimmed.eq_ignore_ascii_case("full") {
        Some(ExploreDefaultMode::Full)
    } else {
        None
    }
}

/// Read [`EXPLORE_MODE_ENV`] from the current process environment.
#[must_use]
pub fn explore_mode_from_env() -> Option<ExploreDefaultMode> {
    parse_explore_mode_env(std::env::var(EXPLORE_MODE_ENV).ok().as_deref())
}

/// Default line threshold above which file-mode `rem_graph_node` without an
/// explicit `limit` returns a structural symbol map instead of whole-file source.
pub const DEFAULT_NODE_LARGE_FILE_LINES: usize = 200;

/// Default ceiling on the lines one explicit file-mode slice may return.
pub const DEFAULT_NODE_MAX_SLICE_LINES: usize = 200;

/// Environment override for the `rem_graph_node` inline output ceiling (UTF-8
/// bytes). `0` disables the inline cap (restoring `MAX_NODE_MAX_OUTPUT_CHARS`);
/// positive values are clamped to `[MIN_NODE_MAX_OUTPUT_CHARS, MAX_NODE_MAX_OUTPUT_CHARS]`.
pub const NODE_MAX_CHARS_ENV: &str = "REM_GRAPH_NODE_MAX_CHARS";

/// Default inline-safe byte ceiling for `rem_graph_node` responses, kept
/// strictly beneath typical ~10 KB agent-harness inline truncation ceilings.
pub const DEFAULT_NODE_INLINE_MAX_CHARS: usize = 9_600;

/// Default byte ceiling for a `rem_graph_node` batch of two or more symbols.
/// The caller asked for each body, so cutting one costs a whole extra request;
/// this matches the ceiling of `rem_graph_explore` in `full` mode.
pub const DEFAULT_NODE_BATCH_MAX_CHARS: usize = 24_000;

/// Minimum configurable `rem_graph_node` output ceiling (bytes).
pub const MIN_NODE_MAX_OUTPUT_CHARS: usize = 2_000;

/// Maximum configurable `rem_graph_node` output ceiling (bytes), matching
/// MCP `MAX_OUTPUT_LENGTH`.
pub const MAX_NODE_MAX_OUTPUT_CHARS: usize = 50_000;

/// Legacy byte ceiling for explicit file-mode slices and symbol maps when the
/// inline ceiling is unset or disabled (`0`).
pub const LEGACY_NODE_SLICE_MAX_BYTES: usize = MAX_NODE_MAX_OUTPUT_CHARS - 5_000;

/// Explicit override for `rem_graph_node` output budget from
/// [`NODE_MAX_CHARS_ENV`] or `[node] max_output_chars`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeMaxCharsOverride {
    /// Explicit `0`: disable the 9.6 KB inline ceiling (restore 50 KB legacy cap).
    Unlimited,
    /// Explicit positive byte ceiling, clamped to
    /// `[MIN_NODE_MAX_OUTPUT_CHARS, MAX_NODE_MAX_OUTPUT_CHARS]`.
    Bytes(usize),
}

/// Resolved output ceilings for all `rem_graph_node` rendering modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeOutputBudget {
    /// Overall response ceiling for single symbols, file views, and Markdown
    /// reads (UTF-8 bytes).
    pub max_bytes: usize,
    /// Response ceiling for a batch of two or more symbols (UTF-8 bytes).
    pub batch_max_bytes: usize,
    /// Line-numbered slice and symbol-map row ceiling inside a file view (UTF-8 bytes).
    pub slice_max_bytes: usize,
    /// Whether file-mode slices must enforce a byte cap even when
    /// `[node] max_slice_lines = 0`.
    pub byte_bounded: bool,
    /// Whether 3+ symbol batches smart-fold large (>120-line / >4.8 KB) bodies
    /// when they do not all fit whole.
    pub smart_fold_enabled: bool,
}

impl NodeOutputBudget {
    /// Whether file-mode `serve_slice_bounded` must apply its byte bound.
    #[must_use]
    pub const fn slice_is_byte_bounded(&self, max_slice_lines: usize) -> bool {
        max_slice_lines > 0 || self.byte_bounded
    }
}

/// Parse a [`NODE_MAX_CHARS_ENV`] value (`"0"` => [`NodeMaxCharsOverride::Unlimited`],
/// positive integer => clamped [`NodeMaxCharsOverride::Bytes`] including positive
/// `usize` overflow, empty/invalid => `None`).
#[must_use]
pub fn parse_node_max_chars_env(raw: Option<&str>) -> Option<NodeMaxCharsOverride> {
    let trimmed = raw?.trim();
    match trimmed.parse::<usize>() {
        Ok(0) => Some(NodeMaxCharsOverride::Unlimited),
        Ok(bytes) => Some(NodeMaxCharsOverride::Bytes(
            bytes.clamp(MIN_NODE_MAX_OUTPUT_CHARS, MAX_NODE_MAX_OUTPUT_CHARS),
        )),
        Err(err) if *err.kind() == std::num::IntErrorKind::PosOverflow => {
            Some(NodeMaxCharsOverride::Bytes(MAX_NODE_MAX_OUTPUT_CHARS))
        }
        Err(_) => None,
    }
}

/// Read [`NODE_MAX_CHARS_ENV`] from the current process environment.
#[must_use]
pub fn node_max_chars_from_env() -> Option<NodeMaxCharsOverride> {
    parse_node_max_chars_env(std::env::var(NODE_MAX_CHARS_ENV).ok().as_deref())
}

/// `[node]`: how `rem_graph_node` / `rem-graph node` behaves on large files and
/// output budgets.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct NodeConfig {
    /// Return a symbol map with line ranges instead of whole-file source when
    /// file-mode `node` is called without `offset`/`limit` on a file longer than
    /// this many lines. `0` disables the threshold (falls back to the 2000-line
    /// whole-file cap).
    pub large_file_lines: usize,
    /// Most lines an explicit file-mode `limit` or line range returns. `0`
    /// disables the ceiling (the 2000-line whole-file cap still applies).
    pub max_slice_lines: usize,
    /// Optional inline output ceiling (UTF-8 bytes) for `rem_graph_node` /
    /// `rem-graph node`. `None` uses the built-in 9,600-byte inline-safe cap;
    /// `Some(0)` disables the inline cap (restoring 50,000 bytes); positive
    /// values are clamped to `[MIN_NODE_MAX_OUTPUT_CHARS, MAX_NODE_MAX_OUTPUT_CHARS]`.
    pub max_output_chars: Option<usize>,
    /// Keys not read here, kept so they can be warned about.
    #[serde(flatten)]
    pub unknown: BTreeMap<String, toml::Value>,
}

impl Default for NodeConfig {
    fn default() -> Self {
        Self {
            large_file_lines: DEFAULT_NODE_LARGE_FILE_LINES,
            max_slice_lines: DEFAULT_NODE_MAX_SLICE_LINES,
            max_output_chars: None,
            unknown: BTreeMap::new(),
        }
    }
}

impl NodeConfig {
    /// `lines`, cut to [`Self::max_slice_lines`] unless that is `0`.
    #[must_use]
    pub fn bounded_slice(&self, lines: usize) -> usize {
        match self.max_slice_lines {
            0 => lines,
            max => lines.min(max),
        }
    }

    /// Resolve effective output budgets with precedence:
    /// `env_override` ([`NODE_MAX_CHARS_ENV`]) > `[node] max_output_chars` >
    /// built-in inline-safe defaults.
    #[must_use]
    pub fn resolve_output_budget(
        &self,
        env_override: Option<NodeMaxCharsOverride>,
    ) -> NodeOutputBudget {
        let cfg_override = self.max_output_chars.map(|v| {
            if v == 0 {
                NodeMaxCharsOverride::Unlimited
            } else {
                NodeMaxCharsOverride::Bytes(
                    v.clamp(MIN_NODE_MAX_OUTPUT_CHARS, MAX_NODE_MAX_OUTPUT_CHARS),
                )
            }
        });
        match env_override.or(cfg_override) {
            Some(NodeMaxCharsOverride::Unlimited) => NodeOutputBudget {
                max_bytes: MAX_NODE_MAX_OUTPUT_CHARS,
                batch_max_bytes: MAX_NODE_MAX_OUTPUT_CHARS,
                slice_max_bytes: LEGACY_NODE_SLICE_MAX_BYTES,
                byte_bounded: false,
                smart_fold_enabled: false,
            },
            other => {
                let (cap, batch_cap) = match other {
                    Some(NodeMaxCharsOverride::Bytes(cap)) => (cap, cap),
                    _ => (DEFAULT_NODE_INLINE_MAX_CHARS, DEFAULT_NODE_BATCH_MAX_CHARS),
                };
                let body_cap = cap
                    .saturating_sub(1_000)
                    .max(cap * 4 / 5)
                    .min(LEGACY_NODE_SLICE_MAX_BYTES);
                NodeOutputBudget {
                    max_bytes: cap,
                    batch_max_bytes: batch_cap,
                    slice_max_bytes: body_cap,
                    byte_bounded: true,
                    smart_fold_enabled: cap < MAX_NODE_MAX_OUTPUT_CHARS,
                }
            }
        }
    }
}

/// `[layers]`: how a child layer of a shared index behaves.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct LayersConfig {
    /// When a child layer re-anchors on its parent.
    pub reanchor: Reanchor,
    /// Keys not read here, kept so they can be warned about.
    #[serde(flatten)]
    pub unknown: BTreeMap<String, toml::Value>,
}

/// `[layers] reanchor`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reanchor {
    /// Only `rem-graph sync --reanchor` re-anchors.
    #[default]
    Manual,
    /// A sync re-anchors when the parent moved past the layer's pin and the
    /// branch already holds the commit the parent indexed.
    Auto,
}

/// `[daemon]`: how the project's shared daemon behaves.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct DaemonConfig {
    /// MCP sessions send their tool calls to the daemon of the project each
    /// call addresses, so one process holds that index in memory. Off: every
    /// session reads the index itself.
    pub share_queries: bool,
    /// The daemon restarts itself, releasing its memory, once its footprint
    /// stays above this. `0` never restarts it.
    pub memory_limit_mb: u64,
    /// Entries of `daemon.log` older than this many days are removed. `0`
    /// keeps them all.
    pub log_retention_days: u32,
    /// Keys not read here, kept so they can be warned about.
    #[serde(flatten)]
    pub unknown: BTreeMap<String, toml::Value>,
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            share_queries: true,
            memory_limit_mb: 1536,
            log_retention_days: 7,
            unknown: BTreeMap::new(),
        }
    }
}

/// `[flows]`: the project's declared business flows.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FlowsConfig {
    /// The declarations' directory, relative to the project root. Default:
    /// `flows` in the index directory.
    pub dir: Option<PathBuf>,
    /// Keys not read here, kept so they can be warned about.
    #[serde(flatten)]
    pub unknown: BTreeMap<String, toml::Value>,
}

/// `[terms]`: the project's query terms table.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct TermsConfig {
    /// The table, relative to the project root. Default: `terms.json` in the
    /// index directory.
    pub file: Option<PathBuf>,
    /// Match phrases without diacritics.
    pub ignore_diacritics: bool,
    /// Have `explore` say which terms it applied.
    pub explore_note: bool,
    /// Keys not read here, kept so they can be warned about: refusing them
    /// would turn terms off over a typo or a setting a later version adds.
    #[serde(flatten)]
    pub unknown: BTreeMap<String, toml::Value>,
}

/// Application settings.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub name: String,
    #[serde(default = "default_log_level")]
    pub log_level: String,
}

fn default_log_level() -> String {
    "info".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            name: "rem-graph".to_string(),
            log_level: default_log_level(),
        }
    }
}

/// Indexing configuration.
/// upstream extraction/index.ts:101 (MAX_FILE_SIZE)
/// upstream extraction/index.ts:117-145 (DEFAULT_IGNORE_DIRS)
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct IndexingConfig {
    #[serde(default = "default_max_file_size")]
    pub max_file_size: u64,
    #[serde(default = "default_ignore_dirs")]
    pub ignore_dirs: Vec<String>,
    /// Root-relative path patterns excluded by default, expressed in the
    /// `.gitignore`-style matcher (see [`default_ignore_paths`]). Unlike
    /// [`ignore_dirs`] (single directory basenames matched anywhere), these are
    /// PATH patterns so an Android `res/values` subtree can be excluded while a
    /// same-named component elsewhere is not. Overridable in `config.toml`.
    #[serde(default = "default_ignore_paths")]
    pub ignore_paths: Vec<String>,
    /// Root-relative path patterns skipped during the walk, alongside
    /// `ignore_dirs`/`.gitignore`. Same matcher as `.gitignore` (`static/`,
    /// `docs/gen`, `gen*`); honored by index and sync. Off by default.
    #[serde(default)]
    pub exclude: Vec<String>,
    /// Root-relative path patterns for first-party source to force INTO the
    /// index even when `.gitignore` (or the default `ignore_paths`) would drop
    /// it — the case being a project under a second VCS (SVN, Perforce) that
    /// `.gitignore`s its own real source out of Git yet still wants it indexed.
    /// Same matcher as `.gitignore`/`exclude` (`Tools/`, `Local/ts/`, `gen*`),
    /// matched against root-relative paths. Complements `exclude` (its
    /// opposite). Precedence: a built-in `ignore_dirs` skip
    /// (`node_modules`/`dist`/…) is NEVER re-included, and an explicit
    /// `exclude` still wins over `include`. Off by default (empty = today's
    /// behavior byte-identical). #1063.
    #[serde(default)]
    pub include: Vec<String>,
    /// Root-relative gitignore-style patterns for source that remains indexed
    /// and directly retrievable, but should lose ranking ties to first-party
    /// code. Rules are evaluated in order with last-match-wins semantics;
    /// `!pattern` clears an earlier match. The project's `rem-graph.json`
    /// rules run first and these TOML rules run last, so TOML is authoritative.
    #[serde(default)]
    pub deprioritize: Vec<String>,
}

/// The largest source file extraction parses unless a project raises
/// `indexing.max_file_size`; resolution reads no file extraction would skip.
// upstream extraction/index.ts:101, src/file-limits.ts (`MAX_SOURCE_FILE_SIZE_BYTES`)
// Skip files larger than this (bytes). Generated bundles, minified JS, and
// vendored blobs blow the WASM heap. 1 MB covers essentially all hand-written source.
pub const DEFAULT_MAX_FILE_SIZE: u64 = 1024 * 1024;

fn default_max_file_size() -> u64 {
    DEFAULT_MAX_FILE_SIZE
}

/// Whether `relative_dir` — a project-relative, `/`-separated directory path —
/// is a `build` directory that names a JVM package under a conventional source
/// root (`**/src/<sourceSet>/{java,kotlin,scala}/**/build`) rather than build
/// output. The default `build` prune exempts exactly that directory, not its
/// subtree: the other defaults still apply inside it (upstream #1642).
pub fn is_jvm_source_build_dir(relative_dir: &str) -> bool {
    let segments = relative_dir.split('/').collect::<Vec<_>>();
    let Some(last) = segments.len().checked_sub(1) else {
        return false;
    };
    segments[last] == "build"
        && (0..last).any(|index| {
            segments[index] == "src"
                && index + 2 < last
                && matches!(segments[index + 2], "java" | "kotlin" | "scala")
        })
}

fn default_ignore_dirs() -> Vec<String> {
    // upstream extraction/index.ts:117-145
    // Directory names that are dependency, build, cache, or tooling output across the
    // languages/frameworks RemGraph supports. Excluded by default so the graph reflects
    // your code, not third-party noise, without requiring a .gitignore.
    vec![
        // JS / TS — dependency directories
        "node_modules".to_string(),
        "bower_components".to_string(),
        "jspm_packages".to_string(),
        "web_modules".to_string(),
        ".yarn".to_string(),
        ".pnpm-store".to_string(),
        // JS / TS — framework & bundler build / cache / deploy output
        ".next".to_string(),
        ".nuxt".to_string(),
        ".svelte-kit".to_string(),
        ".turbo".to_string(),
        ".vite".to_string(),
        ".parcel-cache".to_string(),
        ".angular".to_string(),
        ".docusaurus".to_string(),
        "storybook-static".to_string(),
        ".vinxi".to_string(),
        ".nitro".to_string(),
        "out-tsc".to_string(),
        ".vercel".to_string(),
        ".netlify".to_string(),
        ".wrangler".to_string(),
        // Build output (common across ecosystems)
        "dist".to_string(),
        "build".to_string(),
        "out".to_string(),
        ".output".to_string(),
        // Test / coverage
        "coverage".to_string(),
        ".nyc_output".to_string(),
        // Python
        "__pycache__".to_string(),
        "__pypackages__".to_string(),
        ".venv".to_string(),
        "venv".to_string(),
        ".pixi".to_string(),
        ".pdm-build".to_string(),
        ".mypy_cache".to_string(),
        ".pytest_cache".to_string(),
        ".ruff_cache".to_string(),
        ".tox".to_string(),
        ".nox".to_string(),
        ".hypothesis".to_string(),
        ".ipynb_checkpoints".to_string(),
        ".eggs".to_string(),
        // Rust / JVM (Maven, Gradle, Scala)
        "target".to_string(),
        ".gradle".to_string(),
        // .NET
        "obj".to_string(),
        // Vendored deps (Go, PHP/Composer, Ruby/Bundler)
        "vendor".to_string(),
        // Swift / iOS
        ".build".to_string(),
        "Pods".to_string(),
        "Carthage".to_string(),
        "DerivedData".to_string(),
        ".swiftpm".to_string(),
        // Dart / Flutter
        ".dart_tool".to_string(),
        ".pub-cache".to_string(),
        // Godot — .godot is the regenerated engine import/cache dir (never source);
        // addons holds vendored third-party editor plugins / GDScript. Re-include
        // either one by dropping it from a custom indexing.ignore_dirs; a
        // .gitignore negation cannot, because scan_dir prunes every ignore_dirs
        // entry before it evaluates any pattern set.
        ".godot".to_string(),
        "addons".to_string(),
    ]
}

/// Root-relative `.gitignore`-style path patterns excluded by default.
///
/// #1047: Android `res/` resource subdirs hold no code symbols but often make up
/// the bulk of an Android project's files, bloating the index. Each standard
/// subdir is excluded via a `res/<kind>*` prefix pattern so the SAME rule also
/// swallows locale/density variants (`res/values-es/`, `res/drawable-hdpi/`).
///
/// Deliberately NOT excluded: `res/raw/` (real assets) and MyBatis mapper XML
/// under `src/main/resources/` — the per-subdir `res/<kind>` prefixes never
/// match either. Re-include any of these with a `.gitignore` negation
/// (`!res/values/`).
fn default_ignore_paths() -> Vec<String> {
    [
        "res/layout",
        "res/values",
        "res/drawable",
        "res/menu",
        "res/mipmap",
        "res/anim",
        "res/color",
        "res/xml",
        "res/navigation",
    ]
    .iter()
    .map(|stem| format!("{stem}*"))
    .collect()
}

impl Default for IndexingConfig {
    fn default() -> Self {
        Self {
            max_file_size: default_max_file_size(),
            ignore_dirs: default_ignore_dirs(),
            ignore_paths: default_ignore_paths(),
            exclude: Vec::new(),
            include: Vec::new(),
            deprioritize: Vec::new(),
        }
    }
}

/// Watch configuration.
/// upstream sync/watch-policy.ts
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct WatchConfig {
    #[serde(default = "default_watch_enabled")]
    pub enabled: bool,
    #[serde(default = "default_watch_debounce_ms")]
    pub debounce_ms: u64,
}

fn default_watch_enabled() -> bool {
    // upstream sync/watch-policy.ts
    // File watcher enabled by default; disabled via REM_GRAPH_NO_WATCH=1 or on WSL2 /mnt/* drives
    true
}

fn default_watch_debounce_ms() -> u64 {
    // upstream sync/watch-policy.ts
    // Debounce window for file-watcher events (default 2000ms, clamped to [100ms, 60s])
    2000
}

impl Default for WatchConfig {
    fn default() -> Self {
        Self {
            enabled: default_watch_enabled(),
            debounce_ms: default_watch_debounce_ms(),
        }
    }
}

impl Config {
    /// Read and parse a TOML file at `path`.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("reading config file: {}", path.display()))?;
        let cfg: Config =
            toml::from_str(&raw).with_context(|| format!("parsing TOML: {}", path.display()))?;
        Ok(cfg)
    }

    /// Load an immutable config for one resolved project's current index root.
    ///
    /// Precedence is deliberately narrow and project-authoritative:
    ///
    /// 1. explicit `cli_path`;
    /// 2. the process-wide `APP_CONFIG` override;
    /// 3. [`IndexPaths::config_toml`] for this project.
    ///
    /// A missing current-root config returns defaults. An explicitly selected
    /// CLI or environment path must exist and parse successfully. This API never
    /// consults the process working directory or another project's paths, and it
    /// does not cache across calls.
    pub fn load_for_paths(cli_path: Option<&Path>, paths: &IndexPaths) -> Result<Arc<Self>> {
        if let Some(path) = cli_path {
            return Self::from_path(path).map(Arc::new);
        }
        if let Some(path) = std::env::var_os("APP_CONFIG") {
            return Self::from_path(PathBuf::from(path)).map(Arc::new);
        }

        let project_config = paths.config_toml();
        let config = if project_config
            .try_exists()
            .with_context(|| format!("checking config file: {}", project_config.display()))?
        {
            Self::from_path(project_config)?
        } else {
            Self::default()
        };
        Ok(Arc::new(config))
    }

    /// The `[daemon]` settings, and what to warn about: a section that cannot
    /// be read gives the defaults, and an unknown key is ignored.
    #[must_use]
    pub fn daemon_settings(&self) -> (DaemonConfig, Vec<String>) {
        let Some(written) = &self.daemon else {
            return (DaemonConfig::default(), Vec::new());
        };
        match written.clone().try_into::<DaemonConfig>() {
            Ok(settings) => {
                let warnings = settings
                    .unknown
                    .keys()
                    .map(|key| format!("unknown [daemon] key `{key}` ignored"))
                    .collect();
                (settings, warnings)
            }
            Err(error) => (
                DaemonConfig::default(),
                vec![format!("[daemon] ignored, using the defaults: {error}")],
            ),
        }
    }

    /// The `[layers]` settings, and what to warn about; a section that cannot
    /// be read leaves the defaults (re-anchor only on request).
    pub fn layers_settings(&self) -> (LayersConfig, Vec<String>) {
        let Some(written) = &self.layers else {
            return (LayersConfig::default(), Vec::new());
        };
        match written.clone().try_into::<LayersConfig>() {
            Ok(settings) => {
                let warnings = settings
                    .unknown
                    .keys()
                    .map(|key| format!("unknown [layers] key `{key}` ignored"))
                    .collect();
                (settings, warnings)
            }
            Err(error) => (
                LayersConfig::default(),
                vec![format!("[layers] ignored, using the defaults: {error}")],
            ),
        }
    }

    /// The `[node]` settings, and what to warn about: each field is parsed
    /// fail-safely so one bad field resets only itself (leaving valid sibling
    /// settings intact), and unknown keys are warned about and ignored.
    #[must_use]
    pub fn node_settings(&self) -> (NodeConfig, Vec<String>) {
        let Some(written) = &self.node else {
            return (NodeConfig::default(), Vec::new());
        };
        let Some(table) = written.as_table() else {
            return (
                NodeConfig::default(),
                vec!["[node] ignored, using the defaults: expected a TOML table".to_string()],
            );
        };
        let mut settings = NodeConfig::default();
        let mut warnings = Vec::new();
        for (key, value) in table {
            match key.as_str() {
                "large_file_lines" => match value.clone().try_into::<usize>() {
                    Ok(v) => settings.large_file_lines = v,
                    Err(error) => warnings.push(format!(
                        "[node] ignored `large_file_lines`, using default: {error}"
                    )),
                },
                "max_slice_lines" => match value.clone().try_into::<usize>() {
                    Ok(v) => settings.max_slice_lines = v,
                    Err(error) => warnings.push(format!(
                        "[node] ignored `max_slice_lines`, using default: {error}"
                    )),
                },
                "max_output_chars" => match value.clone().try_into::<usize>() {
                    Ok(v) => settings.max_output_chars = Some(v),
                    Err(error) => warnings.push(format!(
                        "[node] ignored `max_output_chars`, using default: {error}"
                    )),
                },
                other => {
                    settings.unknown.insert(other.to_string(), value.clone());
                    warnings.push(format!("unknown [node] key `{other}` ignored"));
                }
            }
        }
        (settings, warnings)
    }

    /// The `[explore]` settings, and what to warn about: each field is parsed
    /// fail-safe independently so an invalid `max_chars` (wrong type or `0`)
    /// only falls back to `None` with a warning without resetting a valid
    /// `default_mode`, and unknown keys are warned about and ignored.
    #[must_use]
    pub fn explore_settings(&self) -> (ExploreConfig, Vec<String>) {
        let Some(written) = &self.explore else {
            return (ExploreConfig::default(), Vec::new());
        };
        let Some(table) = written.as_table() else {
            return (
                ExploreConfig::default(),
                vec!["[explore] ignored, using the defaults: expected a TOML table".to_string()],
            );
        };
        let mut settings = ExploreConfig::default();
        let mut warnings = Vec::new();
        for (key, value) in table {
            match key.as_str() {
                "default_mode" => match value.clone().try_into::<ExploreDefaultMode>() {
                    Ok(mode) => settings.default_mode = mode,
                    Err(error) => warnings.push(format!(
                        "[explore] default_mode ignored, using default: {error}"
                    )),
                },
                "max_chars" => match value.as_integer() {
                    Some(n) if n > 0 => match usize::try_from(n) {
                        Ok(valid) => settings.max_chars = Some(valid),
                        Err(_) => warnings.push(
                            "[explore] max_chars ignored, using default: integer out of range"
                                .to_string(),
                        ),
                    },
                    Some(_) => warnings.push(
                        "[explore] max_chars ignored, using default: must be a positive integer"
                            .to_string(),
                    ),
                    None => warnings.push(
                        "[explore] max_chars ignored, using default: expected a positive integer"
                            .to_string(),
                    ),
                },
                _ => {
                    settings.unknown.insert(key.clone(), value.clone());
                    warnings.push(format!("unknown [explore] key `{key}` ignored"));
                }
            }
        }
        (settings, warnings)
    }

    /// Load the PROCESS-BOOTSTRAP config, before any project is addressed.
    ///
    /// Precedence is exactly the project-independent prefix of
    /// [`Config::load_for_paths`]: an explicit `cli_path`, then the process-wide
    /// `APP_CONFIG` override, then all defaults. It never infers a project root
    /// from the process working directory or reads project-local configuration.
    ///
    /// The result may ONLY configure process-wide bootstrap concerns (the logger
    /// level). It is never the configuration source for a project operation — a
    /// global HTTP server, sync, watcher, or extraction pass loads the addressed
    /// project's own config through [`Config::load_for_paths`].
    pub fn load_env_or_default(cli_path: Option<&Path>) -> Result<Arc<Self>> {
        if let Some(path) = cli_path {
            return Self::from_path(path).map(Arc::new);
        }
        if let Some(path) = std::env::var_os("APP_CONFIG") {
            return Self::from_path(PathBuf::from(path)).map(Arc::new);
        }
        Ok(Arc::new(Self::default()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static APP_CONFIG_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Panic-safe process-environment mutation for APP_CONFIG precedence tests.
    /// The serialization lock is retained until after the previous value is
    /// restored, including when an assertion unwinds through this guard.
    struct AppConfigEnvGuard {
        previous: Option<std::ffi::OsString>,
        _lock: std::sync::MutexGuard<'static, ()>,
    }

    impl AppConfigEnvGuard {
        fn set(value: Option<&Path>) -> Self {
            let lock = APP_CONFIG_ENV_LOCK
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let previous = std::env::var_os("APP_CONFIG");
            // SAFETY: every APP_CONFIG read/mutation in this test module that can
            // overlap these tests is serialized by APP_CONFIG_ENV_LOCK. Drop
            // restores the prior value while the same lock is still held.
            match value {
                Some(path) => unsafe { std::env::set_var("APP_CONFIG", path) },
                None => unsafe { std::env::remove_var("APP_CONFIG") },
            }
            Self {
                previous,
                _lock: lock,
            }
        }

        fn unset() -> Self {
            Self::set(None)
        }
    }

    impl Drop for AppConfigEnvGuard {
        fn drop(&mut self) {
            // SAFETY: the serialization guard is still held while restoring the
            // process environment on both normal return and panic unwind.
            match self.previous.take() {
                Some(value) => unsafe { std::env::set_var("APP_CONFIG", value) },
                None => unsafe { std::env::remove_var("APP_CONFIG") },
            }
        }
    }

    #[test]
    fn jvm_source_build_dirs_are_package_segments_not_output() {
        for kept in [
            "src/main/java/build",
            "src/main/java/com/acme/build",
            "module/src/test/kotlin/build",
            "src/androidTest/scala/x/build",
        ] {
            assert!(is_jvm_source_build_dir(kept), "{kept}");
        }
        for pruned in [
            "build",
            "app/build",
            "src/build",
            "src/main/build",
            "src/main/java",
            "src/main/resources/build",
            "lib/src/main/java/build/inner",
        ] {
            assert!(!is_jvm_source_build_dir(pruned), "{pruned}");
        }
    }

    #[test]
    fn test_default_config_parses() {
        let toml_str = r#"
[app]
name = "test-project"
log_level = "debug"

[indexing]
max_file_size = 2097152

[watch]
enabled = true
debounce_ms = 5000
"#;
        let cfg: Config = toml::from_str(toml_str).expect("should parse");
        assert_eq!(cfg.app.name, "test-project");
        assert_eq!(cfg.app.log_level, "debug");
        assert_eq!(cfg.indexing.max_file_size, 2097152);
        assert_eq!(cfg.watch.debounce_ms, 5000);
    }

    #[test]
    fn test_empty_toml_uses_defaults() {
        let toml_str = r#"
[app]
name = "my-project"
"#;
        let cfg: Config = toml::from_str(toml_str).expect("should parse");
        assert_eq!(cfg.app.name, "my-project");
        assert_eq!(cfg.app.log_level, "info"); // default
        assert_eq!(cfg.indexing.max_file_size, 1048576); // default
        assert!(cfg.indexing.ignore_dirs.len() >= 40); // should have many defaults
        assert!(cfg.watch.enabled); // default
        assert_eq!(cfg.watch.debounce_ms, 2000); // default
        assert!(cfg.indexing.exclude.is_empty()); // off by default
        assert!(cfg.indexing.deprioritize.is_empty()); // ranking-only, off by default
    }

    #[test]
    fn test_exclude_parses_and_defaults_empty() {
        let with_exclude = r#"
[app]
name = "p"

[indexing]
exclude = ["static/", "docs/gen"]
"#;
        let cfg: Config = toml::from_str(with_exclude).expect("should parse");
        assert_eq!(cfg.indexing.exclude, vec!["static/", "docs/gen"]);

        let without = r#"
[app]
name = "p"

[indexing]
max_file_size = 2097152
"#;
        let cfg: Config = toml::from_str(without).expect("should parse");
        assert!(cfg.indexing.exclude.is_empty());
    }

    #[test]
    fn test_deprioritize_parses_and_preserves_rule_order() {
        let config = r#"
[app]
name = "p"

[indexing]
deprioritize = ["vendor/**", "!vendor/first-party/**", "generated/**"]
"#;
        let cfg: Config = toml::from_str(config).expect("should parse");
        assert_eq!(
            cfg.indexing.deprioritize,
            vec!["vendor/**", "!vendor/first-party/**", "generated/**"]
        );
    }

    #[test]
    fn test_include_parses_and_defaults_empty() {
        let with_include = r#"
[app]
name = "p"

[indexing]
include = ["Tools/", "Local/ts/"]
"#;
        let cfg: Config = toml::from_str(with_include).expect("should parse");
        assert_eq!(cfg.indexing.include, vec!["Tools/", "Local/ts/"]);

        let without = r#"
[app]
name = "p"

[indexing]
max_file_size = 2097152
"#;
        let cfg: Config = toml::from_str(without).expect("should parse");
        assert!(cfg.indexing.include.is_empty());

        assert!(IndexingConfig::default().include.is_empty());
    }

    #[test]
    fn test_missing_file_returns_defaults() {
        let _env = AppConfigEnvGuard::unset();
        let cfg = Config::load_env_or_default(None).expect("should not error on missing file");
        assert_eq!(cfg.app.log_level, "info");
        assert_eq!(cfg.indexing.max_file_size, 1048576);
        assert!(cfg.watch.enabled);
        assert_eq!(cfg.watch.debounce_ms, 2000);
    }

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cg-config-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn from_path_reads_and_parses_a_toml_file() {
        let dir = temp_dir("from-path");
        let path = dir.join("config.toml");
        std::fs::write(
            &path,
            "[app]\nname = \"disk-project\"\nlog_level = \"warn\"\n",
        )
        .unwrap();

        let cfg = Config::from_path(&path).expect("from_path parses");
        assert_eq!(cfg.app.name, "disk-project");
        assert_eq!(cfg.app.log_level, "warn");
        assert_eq!(cfg.indexing.max_file_size, default_max_file_size());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_without_an_app_section_parses() {
        let cfg: Config = toml::from_str("[watch]\nenabled = false\n").expect("parses");
        assert_eq!(cfg.app.name, "rem-graph");
        assert!(!cfg.watch.enabled);
    }

    #[test]
    fn from_path_errors_on_missing_and_malformed_files() {
        let missing = Config::from_path("/tmp/cg-config-does-not-exist.toml");
        assert!(missing.is_err());

        let dir = temp_dir("malformed");
        let path = dir.join("config.toml");
        std::fs::write(&path, "this is not = valid toml [[[").unwrap();
        assert!(Config::from_path(&path).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_env_or_default_prefers_explicit_cli_path() {
        let dir = temp_dir("cli-path");
        let path = dir.join("explicit.toml");
        std::fs::write(&path, "[app]\nname = \"explicit\"\nlog_level = \"error\"\n").unwrap();

        let cfg = Config::load_env_or_default(Some(&path)).expect("bootstrap config");
        assert_eq!(cfg.app.name, "explicit");
        assert_eq!(cfg.app.log_level, "error");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_env_or_default_honors_app_config_then_falls_back_to_defaults() {
        let dir = temp_dir("bootstrap-env");
        let path = dir.join("env.toml");
        std::fs::write(&path, "[app]\nname = \"env\"\nlog_level = \"trace\"\n").unwrap();
        {
            let _env = AppConfigEnvGuard::set(Some(&path));
            let cfg = Config::load_env_or_default(None).expect("bootstrap config");
            assert_eq!(cfg.app.name, "env");
            assert_eq!(cfg.app.log_level, "trace");
        }
        {
            let _env = AppConfigEnvGuard::unset();
            let cfg = Config::load_env_or_default(None).expect("bootstrap config");
            assert_eq!(cfg.app.log_level, default_log_level());
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_env_or_default_does_not_infer_project_config_from_cwd() {
        const CHILD_MARKER: &str = "REM_GRAPH_CONFIG_BOOTSTRAP_CHILD";

        if std::env::var_os(CHILD_MARKER).is_some() {
            let cfg = Config::load_env_or_default(None).unwrap();
            assert_eq!(cfg.app.name, "rem-graph");
            assert_eq!(cfg.app.log_level, default_log_level());
            return;
        }

        let outer = temp_dir("bootstrap-no-cwd-project");
        std::fs::create_dir_all(outer.join(".rem-graph")).unwrap();
        std::fs::write(
            outer.join(".rem-graph/config.toml"),
            "[app]\nname = \"cwd-project\"\nlog_level = \"error\"\n",
        )
        .unwrap();

        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg("config::tests::load_env_or_default_does_not_infer_project_config_from_cwd")
            .arg("--nocapture")
            .current_dir(&outer)
            .env(CHILD_MARKER, "1")
            .env_remove("APP_CONFIG")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "child failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );

        let _ = std::fs::remove_dir_all(outer);
    }

    fn project_paths(label: &str) -> (PathBuf, IndexPaths) {
        let project = temp_dir(label);
        let paths = IndexPaths::resolve(&project, None).expect("resolve project paths");
        (project, paths)
    }

    fn write_current_config(paths: &IndexPaths, contents: &str) {
        let path = paths.config_toml();
        std::fs::create_dir_all(path.parent().expect("config has parent")).unwrap();
        std::fs::write(path, contents).unwrap();
    }

    #[test]
    fn load_for_paths_prefers_explicit_cli_path_over_app_config_and_project() {
        let (project, paths) = project_paths("scoped-explicit");
        write_current_config(&paths, "[app]\nname = \"project\"\n");

        let override_path = project.join("override.toml");
        std::fs::write(&override_path, "[app]\nname = \"override\"\n").unwrap();
        let explicit_path = project.join("explicit.toml");
        std::fs::write(&explicit_path, "[app]\nname = \"explicit\"\n").unwrap();
        let _env = AppConfigEnvGuard::set(Some(&override_path));

        let config = Config::load_for_paths(Some(&explicit_path), &paths).unwrap();
        assert_eq!(config.app.name, "explicit");

        let _ = std::fs::remove_dir_all(project);
    }

    #[test]
    fn load_for_paths_reads_only_the_resolved_current_root() {
        let _env = AppConfigEnvGuard::unset();
        let (project, paths) = project_paths("scoped-current-root");
        write_current_config(
            &paths,
            "[app]\nname = \"current-root\"\n[indexing]\nmax_file_size = 321\n",
        );

        let config = Config::load_for_paths(None, &paths).unwrap();
        assert_eq!(config.app.name, "current-root");
        assert_eq!(config.indexing.max_file_size, 321);

        let _ = std::fs::remove_dir_all(project);
    }

    #[test]
    fn load_for_paths_missing_current_config_returns_defaults() {
        let _env = AppConfigEnvGuard::unset();
        let (project, paths) = project_paths("scoped-missing");

        let config = Config::load_for_paths(None, &paths).unwrap();
        assert_eq!(config.app.name, "rem-graph");
        assert_eq!(config.app.log_level, "info");
        assert_eq!(config.indexing.max_file_size, default_max_file_size());
        assert!(config.indexing.include.is_empty());
        assert!(config.indexing.exclude.is_empty());

        let _ = std::fs::remove_dir_all(project);
    }

    #[test]
    fn layers_settings_default_to_manual_and_survive_a_wrong_value() {
        let settings = |text: &str| toml::from_str::<Config>(text).unwrap().layers_settings();
        assert_eq!(settings("").0.reanchor, Reanchor::Manual);
        assert_eq!(
            settings("[layers]\nreanchor = \"auto\"\n"),
            (
                LayersConfig {
                    reanchor: Reanchor::Auto,
                    unknown: BTreeMap::new()
                },
                Vec::new()
            )
        );
        let (wrong, warnings) = settings("[layers]\nreanchor = \"always\"\n");
        assert_eq!(wrong.reanchor, Reanchor::Manual);
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn daemon_settings_default_read_and_survive_a_wrong_value() {
        let settings = |text: &str| toml::from_str::<Config>(text).unwrap().daemon_settings();
        assert_eq!(settings(""), (DaemonConfig::default(), Vec::new()));

        let (read, warnings) = settings(
            "[daemon]\nshare_queries = false\nmemory_limit_mb = 0\nlog_retention_days = 3\ntypo = 1\n",
        );
        assert!(!read.share_queries);
        assert_eq!((read.memory_limit_mb, read.log_retention_days), (0, 3));
        assert_eq!(warnings, ["unknown [daemon] key `typo` ignored"]);

        let (fallback, warnings) = settings("[daemon]\nmemory_limit_mb = \"big\"\n");
        assert_eq!(fallback, DaemonConfig::default());
        assert_eq!(warnings.len(), 1, "{warnings:?}");
    }

    #[test]
    fn node_settings_default_read_and_survive_a_wrong_value() {
        let settings = |text: &str| toml::from_str::<Config>(text).unwrap().node_settings();
        assert_eq!(settings(""), (NodeConfig::default(), Vec::new()));
        assert_eq!(NodeConfig::default().large_file_lines, 200);

        let (read, warnings) = settings("[node]\nlarge_file_lines = 0\nextra = true\n");
        assert_eq!(read.large_file_lines, 0);
        assert_eq!(warnings, ["unknown [node] key `extra` ignored"]);

        let (custom, warnings) = settings("[node]\nlarge_file_lines = 150\n");
        assert_eq!(custom.large_file_lines, 150);
        assert!(warnings.is_empty());

        let (fallback, warnings) = settings("[node]\nlarge_file_lines = \"many\"\n");
        assert_eq!(fallback, NodeConfig::default());
        assert_eq!(warnings.len(), 1, "{warnings:?}");
    }

    #[test]
    fn node_max_slice_lines_defaults_bounds_and_survives_a_wrong_value() {
        let settings = |text: &str| toml::from_str::<Config>(text).unwrap().node_settings();
        assert_eq!(NodeConfig::default().max_slice_lines, 200);
        assert_eq!(NodeConfig::default().bounded_slice(500), 200);
        assert_eq!(NodeConfig::default().bounded_slice(50), 50);

        let (off, warnings) = settings("[node]\nmax_slice_lines = 0\n");
        assert_eq!(off.bounded_slice(500), 500);
        assert!(warnings.is_empty());

        for wrong in ["\"many\"", "-1"] {
            let (fallback, warnings) = settings(&format!("[node]\nmax_slice_lines = {wrong}\n"));
            assert_eq!(fallback, NodeConfig::default());
            assert!(warnings[0].contains("[node] ignored"), "{warnings:?}");
        }
    }

    #[test]
    fn node_max_output_chars_parses_clamps_precedence_and_opt_out() {
        let settings = |text: &str| toml::from_str::<Config>(text).unwrap().node_settings();
        let default_budget = NodeConfig::default().resolve_output_budget(None);
        assert_eq!(default_budget.max_bytes, DEFAULT_NODE_INLINE_MAX_CHARS);
        assert_eq!(
            default_budget.slice_max_bytes,
            DEFAULT_NODE_INLINE_MAX_CHARS - 1_000
        );
        assert!(default_budget.slice_is_byte_bounded(0));
        assert!(default_budget.smart_fold_enabled);

        // Config clamp floor/ceiling and `0` opt-out.
        let (low, warnings) = settings("[node]\nmax_output_chars = 500\n");
        assert!(warnings.is_empty());
        let low_budget = low.resolve_output_budget(None);
        assert_eq!(low_budget.max_bytes, MIN_NODE_MAX_OUTPUT_CHARS);
        assert_eq!(low_budget.slice_max_bytes, 1_600);
        assert!(low_budget.smart_fold_enabled);

        let (high, _) = settings("[node]\nmax_output_chars = 999999\n");
        let high_budget = high.resolve_output_budget(None);
        assert_eq!(high_budget.max_bytes, MAX_NODE_MAX_OUTPUT_CHARS);
        assert_eq!(high_budget.slice_max_bytes, LEGACY_NODE_SLICE_MAX_BYTES);
        assert!(high_budget.slice_is_byte_bounded(0));
        assert!(!high_budget.smart_fold_enabled);

        // Sentinel-free `46_000..=50_000`: exact `max_bytes` and `byte_bounded`
        // stay enforced even when `max_slice_lines = 0`.
        let (cap46, _) = settings("[node]\nmax_output_chars = 46000\nmax_slice_lines = 0\n");
        let b46 = cap46.resolve_output_budget(None);
        assert_eq!(b46.max_bytes, 46_000);
        assert_eq!(b46.slice_max_bytes, LEGACY_NODE_SLICE_MAX_BYTES);
        assert!(b46.slice_is_byte_bounded(0));

        // Per-field fail-safe: invalid `max_output_chars` preserves valid sibling fields.
        let (partial, partial_warnings) = settings(
            "[node]\nlarge_file_lines = 500\nmax_slice_lines = 0\nmax_output_chars = \"10k\"\n",
        );
        assert_eq!(partial.large_file_lines, 500);
        assert_eq!(partial.max_slice_lines, 0);
        assert_eq!(partial.max_output_chars, None);
        assert_eq!(partial_warnings.len(), 1, "{partial_warnings:?}");

        let (off, _) = settings("[node]\nmax_output_chars = 0\n");
        let off_budget = off.resolve_output_budget(None);
        assert_eq!(off_budget.max_bytes, MAX_NODE_MAX_OUTPUT_CHARS);
        assert_eq!(off_budget.slice_max_bytes, LEGACY_NODE_SLICE_MAX_BYTES);
        assert!(!off_budget.slice_is_byte_bounded(0));
        assert!(!off_budget.smart_fold_enabled);

        // Env override takes precedence over config; PosOverflow clamps to MAX; invalid falls back.
        let (cfg_12k, _) = settings("[node]\nmax_output_chars = 12000\n");
        assert_eq!(
            parse_node_max_chars_env(Some("0")),
            Some(NodeMaxCharsOverride::Unlimited)
        );
        assert_eq!(
            parse_node_max_chars_env(Some(" 8500 ")),
            Some(NodeMaxCharsOverride::Bytes(8_500))
        );
        assert_eq!(
            parse_node_max_chars_env(Some("100")),
            Some(NodeMaxCharsOverride::Bytes(MIN_NODE_MAX_OUTPUT_CHARS))
        );
        assert_eq!(
            parse_node_max_chars_env(Some("999999999999999999999999999999")),
            Some(NodeMaxCharsOverride::Bytes(MAX_NODE_MAX_OUTPUT_CHARS))
        );
        assert_eq!(parse_node_max_chars_env(Some("bogus")), None);
        assert_eq!(parse_node_max_chars_env(Some("-5")), None);
        assert_eq!(parse_node_max_chars_env(None), None);

        assert_eq!(
            cfg_12k
                .resolve_output_budget(parse_node_max_chars_env(Some("7500")))
                .max_bytes,
            7_500
        );
        assert_eq!(
            cfg_12k
                .resolve_output_budget(parse_node_max_chars_env(Some("bogus")))
                .max_bytes,
            12_000
        );
        assert_eq!(
            cfg_12k
                .resolve_output_budget(parse_node_max_chars_env(Some("0")))
                .max_bytes,
            MAX_NODE_MAX_OUTPUT_CHARS
        );
    }

    #[test]
    fn explore_settings_default_read_and_survive_a_wrong_value() {
        let settings = |text: &str| toml::from_str::<Config>(text).unwrap().explore_settings();
        assert_eq!(settings(""), (ExploreConfig::default(), Vec::new()));
        assert_eq!(
            ExploreConfig::default().default_mode,
            ExploreDefaultMode::Skeleton
        );

        let (skeleton, warnings) = settings("[explore]\ndefault_mode = \"skeleton\"\n");
        assert_eq!(skeleton.default_mode, ExploreDefaultMode::Skeleton);
        assert!(warnings.is_empty());

        let (with_unknown, warnings) = settings("[explore]\ndefault_mode = \"full\"\nextra = 1\n");
        assert_eq!(with_unknown.default_mode, ExploreDefaultMode::Full);
        assert_eq!(warnings, ["unknown [explore] key `extra` ignored"]);

        let (fallback, warnings) = settings("[explore]\ndefault_mode = \"brief\"\n");
        assert_eq!(fallback, ExploreConfig::default());
        assert_eq!(warnings.len(), 1, "{warnings:?}");

        let (wrong_type, warnings) = settings("[explore]\ndefault_mode = 42\n");
        assert_eq!(wrong_type, ExploreConfig::default());
        assert_eq!(warnings.len(), 1, "{warnings:?}");
    }

    #[test]
    fn load_for_paths_reports_malformed_current_config() {
        let _env = AppConfigEnvGuard::unset();
        let (project, paths) = project_paths("scoped-malformed");
        write_current_config(&paths, "this is not = valid toml [[[");

        let error = Config::load_for_paths(None, &paths).unwrap_err();
        let message = format!("{error:#}");
        assert!(
            message.contains("parsing TOML"),
            "unexpected error: {message}"
        );
        assert!(
            message.contains(&paths.config_toml().display().to_string()),
            "error must name the project config: {message}"
        );

        let _ = std::fs::remove_dir_all(project);
    }

    #[test]
    fn load_for_paths_keeps_two_projects_isolated_without_app_config() {
        let _env = AppConfigEnvGuard::unset();
        let (alpha_project, alpha_paths) = project_paths("scoped-alpha");
        let (beta_project, beta_paths) = project_paths("scoped-beta");
        write_current_config(
            &alpha_paths,
            "[app]\nname = \"alpha\"\n[indexing]\nmax_file_size = 111\ninclude = [\"alpha/**\"]\nexclude = [\"beta/**\"]\n",
        );
        write_current_config(
            &beta_paths,
            "[app]\nname = \"beta\"\n[indexing]\nmax_file_size = 222\ninclude = [\"beta/**\"]\nexclude = [\"alpha/**\"]\n",
        );

        let alpha = Config::load_for_paths(None, &alpha_paths).unwrap();
        let beta = Config::load_for_paths(None, &beta_paths).unwrap();
        assert!(!Arc::ptr_eq(&alpha, &beta));
        assert_eq!(alpha.indexing.max_file_size, 111);
        assert_eq!(alpha.indexing.include, ["alpha/**"]);
        assert_eq!(alpha.indexing.exclude, ["beta/**"]);
        assert_eq!(beta.indexing.max_file_size, 222);
        assert_eq!(beta.indexing.include, ["beta/**"]);
        assert_eq!(beta.indexing.exclude, ["alpha/**"]);

        let _ = std::fs::remove_dir_all(alpha_project);
        let _ = std::fs::remove_dir_all(beta_project);
    }

    #[test]
    fn load_for_paths_app_config_intentionally_overrides_two_projects() {
        let (alpha_project, alpha_paths) = project_paths("override-alpha");
        let (beta_project, beta_paths) = project_paths("override-beta");
        write_current_config(&alpha_paths, "[app]\nname = \"alpha\"\n");
        write_current_config(&beta_paths, "[app]\nname = \"beta\"\n");
        let override_path = alpha_project.join("global-override.toml");
        std::fs::write(
            &override_path,
            "[app]\nname = \"global\"\n[indexing]\nmax_file_size = 777\ninclude = [\"shared/**\"]\nexclude = [\"private/**\"]\n",
        )
        .unwrap();
        let _env = AppConfigEnvGuard::set(Some(&override_path));

        let alpha = Config::load_for_paths(None, &alpha_paths).unwrap();
        let beta = Config::load_for_paths(None, &beta_paths).unwrap();
        for config in [&alpha, &beta] {
            assert_eq!(config.app.name, "global");
            assert_eq!(config.indexing.max_file_size, 777);
            assert_eq!(config.indexing.include, ["shared/**"]);
            assert_eq!(config.indexing.exclude, ["private/**"]);
        }

        let _ = std::fs::remove_dir_all(alpha_project);
        let _ = std::fs::remove_dir_all(beta_project);
    }

    #[test]
    fn load_for_paths_reads_project_config_and_ignores_cwd_config() {
        const CHILD_PROJECT: &str = "REM_GRAPH_CONFIG_CWD_CHILD_PROJECT";

        if let Some(project) = std::env::var_os(CHILD_PROJECT) {
            let paths = IndexPaths::resolve(Path::new(&project), None).unwrap();
            let config = Config::load_for_paths(None, &paths).unwrap();
            assert_eq!(config.app.name, "project");
            return;
        }

        let outer = temp_dir("scoped-no-legacy");
        let project = outer.join("project");
        std::fs::create_dir_all(project.join(".rem-graph")).unwrap();
        std::fs::write(
            project.join(".rem-graph/config.toml"),
            "[app]\nname = \"project\"\n",
        )
        .unwrap();
        std::fs::create_dir_all(outer.join(".rem-graph")).unwrap();
        std::fs::write(
            outer.join(".rem-graph/config.toml"),
            "[app]\nname = \"unrelated-cwd\"\n",
        )
        .unwrap();

        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg("config::tests::load_for_paths_reads_project_config_and_ignores_cwd_config")
            .arg("--nocapture")
            .current_dir(&outer)
            .env(CHILD_PROJECT, &project)
            .env_remove("APP_CONFIG")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "child failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );

        let _ = std::fs::remove_dir_all(outer);
    }

    #[test]
    fn indexing_config_default_carries_ignore_dirs_and_empty_exclude() {
        let indexing = IndexingConfig::default();
        assert_eq!(indexing.max_file_size, default_max_file_size());
        assert!(indexing.ignore_dirs.contains(&"node_modules".to_string()));
        assert!(indexing.ignore_dirs.contains(&"target".to_string()));
        assert!(indexing.exclude.is_empty());

        let watch = WatchConfig::default();
        assert!(watch.enabled);
        assert_eq!(watch.debounce_ms, default_watch_debounce_ms());
    }

    #[test]
    fn default_ignore_paths_cover_android_res_dirs() {
        // #1047: Android res/ resource subdirs hold no code symbols and bloat the
        // index. Each standard subdir is excluded by default via a prefix pattern
        // whose form also swallows locale/density variants (res/values-es, ...).
        let paths = default_ignore_paths();
        for stem in [
            "res/layout",
            "res/values",
            "res/drawable",
            "res/menu",
            "res/mipmap",
            "res/anim",
            "res/color",
            "res/xml",
            "res/navigation",
        ] {
            assert!(
                paths.iter().any(|p| p == &format!("{stem}*")),
                "expected a `{stem}*` default ignore pattern, got: {paths:?}"
            );
        }
    }

    #[test]
    fn default_ignore_paths_preserve_res_raw_and_resources() {
        // #1047 exclusions to PRESERVE: res/raw/ holds real assets, and MyBatis
        // mapper XML lives under src/main/resources/ (NOT res/). No default
        // pattern may match either.
        let paths = default_ignore_paths();
        assert!(
            !paths.iter().any(|p| p.contains("res/raw")),
            "res/raw must never be excluded: {paths:?}"
        );
        assert!(
            !paths
                .iter()
                .any(|p| p.starts_with("res*") || p == "res/" || p == "res"),
            "a bare res/ rule would wrongly catch resources/: {paths:?}"
        );
    }

    #[test]
    fn indexing_config_default_carries_android_res_ignore_paths() {
        let indexing = IndexingConfig::default();
        assert!(indexing.ignore_paths.contains(&"res/values*".to_string()));
        assert!(indexing.ignore_paths.contains(&"res/drawable*".to_string()));
    }

    #[test]
    fn ignore_paths_parses_and_overrides_default() {
        let with_override = r#"
[app]
name = "p"

[indexing]
ignore_paths = ["custom/gen*"]
"#;
        let cfg: Config = toml::from_str(with_override).expect("should parse");
        assert_eq!(cfg.indexing.ignore_paths, vec!["custom/gen*"]);
    }
    /// Two loads of the SAME project return independent immutable values, so no
    /// caller can observe (or mutate) a shared process-wide config instance.
    #[test]
    fn repeated_loads_are_independent_immutable_values() {
        let _env = AppConfigEnvGuard::unset();
        let (project, paths) = project_paths("no-singleton");
        write_current_config(&paths, "[app]\nname = \"scoped\"\n");

        let first = Config::load_for_paths(None, &paths).unwrap();
        let second = Config::load_for_paths(None, &paths).unwrap();
        assert!(
            !Arc::ptr_eq(&first, &second),
            "load_for_paths must not hand back a cached/shared instance"
        );
        assert_eq!(first.app.name, "scoped");
        assert_eq!(second.app.name, "scoped");

        let _ = std::fs::remove_dir_all(project);
    }

    #[test]
    fn explore_settings_parses_max_chars_fail_safe_per_field() {
        // Valid default_mode + valid max_chars
        let cfg: Config = toml::from_str(
            r#"
[explore]
default_mode = "skeleton"
max_chars = 8000
"#,
        )
        .unwrap();
        let (settings, warnings) = cfg.explore_settings();
        assert_eq!(settings.default_mode, ExploreDefaultMode::Skeleton);
        assert_eq!(settings.max_chars, Some(8000));
        assert!(warnings.is_empty());

        // Invalid max_chars (0) must NOT reset a valid non-default `default_mode`!
        let cfg_zero: Config = toml::from_str(
            r#"
[explore]
default_mode = "full"
max_chars = 0
"#,
        )
        .unwrap();
        let (settings, warnings) = cfg_zero.explore_settings();
        assert_eq!(settings.default_mode, ExploreDefaultMode::Full);
        assert_eq!(settings.max_chars, None);
        assert_eq!(warnings.len(), 1);

        // Invalid max_chars (string) must NOT reset a valid non-default `default_mode`!
        let cfg_bad: Config = toml::from_str(
            r#"
[explore]
default_mode = "full"
max_chars = "not-a-number"
extra_key = 1
"#,
        )
        .unwrap();
        let (settings, warnings) = cfg_bad.explore_settings();
        assert_eq!(settings.default_mode, ExploreDefaultMode::Full);
        assert_eq!(settings.max_chars, None);
        assert_eq!(warnings.len(), 2);

        // Env parser
        assert_eq!(
            parse_explore_mode_env(Some("SKELETON")),
            Some(ExploreDefaultMode::Skeleton)
        );
        assert_eq!(
            parse_explore_mode_env(Some(" full ")),
            Some(ExploreDefaultMode::Full)
        );
        assert_eq!(parse_explore_mode_env(Some("invalid")), None);
        assert_eq!(parse_explore_mode_env(None), None);
    }
}
