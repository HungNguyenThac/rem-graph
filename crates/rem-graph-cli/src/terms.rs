//! `rem-graph terms check`: the project's terms table, looked up in the index it
//! already has.

use std::path::PathBuf;

use anyhow::{Result, bail};
use rem_graph_core::config::Config;
use rem_graph_core::terms::Terms;
use rem_graph_mcp::declarations::check_terms;
use rem_graph_mcp::flows::Status;

use super::{index_paths, open_store, resolve_required_project};

/// One line per name of every phrase. An ambiguous name is only reported: a
/// term may point at a name many places define, which `search` and `explore`
/// use and `semantic` passes over.
pub(crate) fn check(path: Option<PathBuf>) -> Result<()> {
    let root = resolve_required_project(path)?;
    let paths = index_paths(&root)?;
    let config = Config::load_for_paths(None, &paths)?;
    let terms = Terms::load(config.terms.as_ref(), &root, paths.current_root())?;
    for warning in &terms.warnings {
        eprintln!("warning: {warning}");
    }
    // A check that finds nothing to check must not read as passing, as on a
    // machine whose `config.toml` no longer names the table.
    if terms.entries().next().is_none() && terms.clashes == 0 {
        bail!("no terms declared in this project");
    }
    let store = open_store(&root)?;
    let checked = check_terms(&store, terms.entries())?;
    for term in &checked {
        println!(
            "{:<9} \"{}\" {}",
            term.status.as_str(),
            term.phrase,
            term.name
        );
        for (file, line) in term.candidates.iter() {
            println!("          {file}:{line}");
        }
    }
    let missing = checked
        .iter()
        .filter(|term| term.status == Status::Missing)
        .count();
    if missing > 0 || terms.clashes > 0 {
        bail!(
            "{missing} missing name(s), {} clashing phrase(s)",
            terms.clashes
        );
    }
    Ok(())
}
