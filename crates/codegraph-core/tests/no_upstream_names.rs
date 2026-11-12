//! Leak guard (T1): production source must not spell upstream CodeGraph's
//! environment variables, MCP tool names or data-directory name. Every such
//! name is defined once in `codegraph_core::brand`.
//!
//! The bench crate is skipped: its A/B harness drives upstream binaries and
//! sets their `CODEGRAPH_*` variables on purpose.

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

#[test]
fn production_sources_do_not_name_upstream_state() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for entry in fs::read_dir(&crates).unwrap() {
        let krate = entry.unwrap().path();
        if krate.file_name().is_some_and(|n| n == "codegraph-bench") {
            continue;
        }
        if krate.join("src").is_dir() {
            rust_files(&krate.join("src"), &mut files);
        }
    }
    assert!(files.len() > 100, "found only {} files", files.len());

    // (needle, what it would leak). Quoted forms are whole tokens, so
    // `codegraph_core` and `codegraph.json` never match.
    let tokens: &[(&str, &str)] = &[
        ("CODEGRAPH_", "an upstream environment variable"),
        ("\".codegraph\"", "upstream's data directory"),
        ("\"codegraph_explore\"", "an upstream MCP tool name"),
        ("\"codegraph_node\"", "an upstream MCP tool name"),
        ("\"codegraph_search\"", "an upstream MCP tool name"),
        ("mcp__codegraph__", "upstream's MCP permission prefix"),
        ("codegraph-v2-", "upstream's socket prefix"),
    ];
    // Files that name upstream on purpose: `brand` (to ignore its state) and the
    // unit tests that pin the isolation against upstream's literal values.
    let allowed = [
        "codegraph-core/src/brand.rs",
        "codegraph-core/src/index_paths.rs",
        "codegraph-daemon/src/paths.rs",
    ];

    let mut leaks = Vec::new();
    for file in &files {
        let rel = file
            .strip_prefix(&crates)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if allowed.iter().any(|a| rel.ends_with(a)) {
            continue;
        }
        let text = fs::read_to_string(file).unwrap();
        for (line_no, line) in text.lines().enumerate() {
            for (needle, what) in tokens {
                if line.contains(needle) {
                    leaks.push(format!("{rel}:{}: {what}: {}", line_no + 1, line.trim()));
                }
            }
        }
    }
    assert!(
        leaks.is_empty(),
        "upstream names in production sources:\n{}",
        leaks.join("\n")
    );
}
