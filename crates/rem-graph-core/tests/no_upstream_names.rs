//! Leak guard (T1): production source must not spell upstream CodeGraph's
//! environment variables, MCP tool names, data-directory name, or the installer
//! entries and hooks it writes into agent configs. Every such name is defined
//! once in `rem_graph_core::brand`.
//!
//! Unit-test modules (`#[cfg(test)] mod x { ... }`) are skipped: isolation tests
//! spell upstream's values on purpose. The bench crate is skipped: its A/B
//! harness drives upstream binaries and sets their `CODEGRAPH_*` variables.

use std::fs;
use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// `(line_no, line)` of `text` outside top-level `#[cfg(test)] mod x { ... }`
/// blocks. Relies on rustfmt (enforced by `cargo fmt --check`) putting the
/// module's `mod` line and closing `}` at column 0.
fn production_lines(text: &str) -> Vec<(usize, &str)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if lines[i] == "#[cfg(test)]" {
            let mut j = i + 1;
            while j < lines.len() && lines[j].starts_with("#[") {
                j += 1;
            }
            let item = lines.get(j).copied().unwrap_or("");
            let is_mod = item.starts_with("mod ") || item.starts_with("pub(crate) mod ");
            if is_mod && item.ends_with('{') {
                while j < lines.len() && lines[j] != "}" {
                    j += 1;
                }
                i = j + 1;
                continue;
            }
        }
        out.push((i + 1, lines[i]));
        i += 1;
    }
    out
}

/// (needle, what it would leak).
const TOKENS: &[(&str, &str)] = &[
    ("CODEGRAPH_", "an upstream environment variable"),
    ("\".codegraph\"", "upstream's data directory"),
    ("codegraph_search", "an upstream MCP tool name"),
    ("codegraph_callers", "an upstream MCP tool name"),
    ("codegraph_callees", "an upstream MCP tool name"),
    ("codegraph_impact", "an upstream MCP tool name"),
    ("codegraph_node", "an upstream MCP tool name"),
    ("codegraph_explore", "an upstream MCP tool name"),
    ("codegraph_status", "an upstream MCP tool name"),
    ("codegraph_files", "an upstream MCP tool name"),
    ("codegraph_check", "an upstream MCP tool name"),
    ("codegraph_export", "an upstream MCP tool name"),
    ("mcp__codegraph__", "upstream's MCP permission prefix"),
    ("codegraph-v2-", "upstream's socket prefix"),
    ("codegraph prompt-hook", "upstream's Claude prompt hook"),
    ("command -v codegraph", "upstream's git sync hook"),
    ("codegraph-mcp-server", "upstream's Zuno MCP entry"),
];

fn leaks_in(rel: &str, text: &str) -> Vec<String> {
    let mut leaks = Vec::new();
    for (line_no, line) in production_lines(text) {
        for (needle, what) in TOKENS {
            if line.contains(needle) {
                leaks.push(format!("{rel}:{line_no}: {what}: {}", line.trim()));
            }
        }
    }
    leaks
}

#[test]
fn production_sources_do_not_name_upstream_state() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for entry in fs::read_dir(&crates).unwrap() {
        let krate = entry.unwrap().path();
        if krate.file_name().is_some_and(|n| n == "rem-graph-bench") {
            continue;
        }
        if krate.join("src").is_dir() {
            rust_files(&krate.join("src"), &mut files);
        }
    }
    assert!(files.len() > 100, "found only {} files", files.len());

    let mut leaks = Vec::new();
    for file in &files {
        let rel = file
            .strip_prefix(&crates)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        // `brand` names upstream on purpose, to ignore its state.
        if rel.ends_with("rem-graph-core/src/brand.rs") {
            continue;
        }
        leaks.extend(leaks_in(&rel, &fs::read_to_string(file).unwrap()));
    }
    assert!(
        leaks.is_empty(),
        "upstream names in production sources:\n{}",
        leaks.join("\n")
    );
}

/// The guard itself: a leak in production code is reported, the same text in a
/// unit-test module is not, and code after the module is scanned again.
#[test]
fn guard_flags_production_leaks_and_skips_test_modules() {
    let src = r#"fn a() { servers.remove("codegraph-mcp-server"); }
#[cfg(test)]
mod tests {
    #[test]
    fn t() { let _ = "codegraph prompt-hook"; }
}
fn b() { let _ = "command -v codegraph"; }
"#;
    let leaks = leaks_in("x.rs", src);
    assert_eq!(leaks.len(), 2, "{leaks:?}");
    assert!(leaks[0].starts_with("x.rs:1:"), "{leaks:?}");
    assert!(leaks[1].starts_with("x.rs:7:"), "{leaks:?}");
}
