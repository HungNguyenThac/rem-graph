//! `semgraph flows`: the project's declared business flows, looked up in the
//! index it already has.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use clap::{Args, Subcommand};
use semgraph_core::config::Config;
use semgraph_core::flows::{Flow, Flows};
use semgraph_core::types::Node;
use semgraph_mcp::flows::{
    Resolution, Status, mention_json, mentions, render, report, resolve_flow, section, step_name,
};
use semgraph_store::Store;
use serde_json::{Value, json};

use super::{index_paths, open_store, print_json_pretty, resolve_required_project};

#[derive(Debug, Subcommand)]
pub(crate) enum FlowsAction {
    /// List the declared flows and what state their steps are in.
    List(FlowsAt),
    /// Print one flow's skeleton: role, place and signature of every step.
    Show {
        id: String,
        #[command(flatten)]
        at: FlowsAt,
    },
    /// Look every step up again. Fails on a missing or ambiguous step, on an
    /// unreadable declaration, and when there is no flow at all.
    Check(FlowsAt),
}

#[derive(Debug, Args)]
pub(crate) struct FlowsAt {
    /// Project root. Query commands require `-p/--path`; do not append the
    /// project as another positional argument.
    #[arg(short, long)]
    path: Option<PathBuf>,
    /// The declarations' directory, relative to the project root, in place of
    /// `[flows] dir`; for a machine with no `config.toml`, such as CI.
    #[arg(long, value_name = "DIR")]
    dir: Option<PathBuf>,
    #[arg(short = 'j', long = "json")]
    json: bool,
}

struct Project {
    root: PathBuf,
    store: Store,
    flows: Flows,
}

impl Project {
    fn open(at: &FlowsAt) -> Result<Self> {
        let root = resolve_required_project(at.path.clone())?;
        let paths = index_paths(&root)?;
        let config = Config::load_for_paths(None, &paths)?;
        let flows = Flows::load(
            config.flows.as_ref(),
            &root,
            paths.current_root(),
            at.dir.as_deref(),
        )?;
        let store = open_store(&root)?;
        Ok(Self { root, store, flows })
    }

    fn resolve(&self, flow: &Flow) -> Result<Vec<Resolution>> {
        resolve_flow(&self.store, &self.root, flow)
    }

    /// For commands that answer all the same: what was left out, on stderr.
    fn warn(&self) {
        for problem in &self.flows.problems {
            eprintln!("warning: {}: {}", problem.file, problem.message);
        }
        for warning in &self.flows.warnings {
            eprintln!("warning: {warning}");
        }
    }
}

pub(crate) fn run(action: FlowsAction) -> Result<()> {
    match action {
        FlowsAction::List(at) => list(&at),
        FlowsAction::Show { id, at } => show(&id, &at),
        FlowsAction::Check(at) => check(&at),
    }
}

/// The flows `nodes` take part in, for a command that builds its own answer:
/// as data, and as the text that ends it. Empty when none is declared; a
/// declaration that cannot be read is warned about and never costs the answer.
pub(crate) fn held_by(
    root: &Path,
    store: &Store,
    nodes: impl FnOnce() -> Result<Vec<Node>>,
) -> (Vec<Value>, Option<String>) {
    let held = || -> Result<(Vec<Value>, Option<String>)> {
        let paths = index_paths(root)?;
        let config = Config::load_for_paths(None, &paths)?;
        let flows = Flows::load(config.flows.as_ref(), root, paths.current_root(), None)?;
        if flows.flows.is_empty() {
            return Ok(Default::default());
        }
        let nodes = nodes()?;
        let nodes: Vec<&Node> = nodes.iter().collect();
        let held = mentions(store, root, &flows, &nodes, &[])?;
        Ok((held.iter().map(mention_json).collect(), section(&held)))
    };
    held().unwrap_or_else(|error| {
        eprintln!("warning: flows ignored: {error:#}");
        Default::default()
    })
}

/// `3 steps, ok`, or what is wrong with them.
fn state(resolutions: &[Resolution]) -> String {
    let mut parts = vec![format!("{} steps", resolutions.len())];
    for status in [Status::Missing, Status::Ambiguous, Status::Moved] {
        let count = resolutions.iter().filter(|r| r.status == status).count();
        if count > 0 {
            parts.push(format!("{count} {}", status.as_str()));
        }
    }
    if parts.len() == 1 {
        parts.push("ok".to_string());
    }
    parts.join(", ")
}

fn list(at: &FlowsAt) -> Result<()> {
    let project = Project::open(at)?;
    project.warn();
    let mut reports = Vec::new();
    let mut lines = Vec::new();
    for flow in &project.flows.flows {
        let resolutions = project.resolve(flow)?;
        lines.push(format!(
            "{}  {}  ({})",
            flow.id,
            flow.title,
            state(&resolutions)
        ));
        reports.push(report(flow, &resolutions));
    }
    if at.json {
        print_json_pretty(&json!({ "flows": reports }))?;
    } else if lines.is_empty() {
        println!("No flows declared in {}", project.flows.dir.display());
    } else {
        println!("{}", lines.join("\n"));
    }
    Ok(())
}

fn show(id: &str, at: &FlowsAt) -> Result<()> {
    let project = Project::open(at)?;
    project.warn();
    let Some(flow) = project.flows.get(id) else {
        let known: Vec<&str> = project.flows.flows.iter().map(|f| f.id.as_str()).collect();
        bail!(
            "no flow \"{id}\" in {} (declared: {})",
            project.flows.dir.display(),
            if known.is_empty() {
                "none".to_string()
            } else {
                known.join(", ")
            }
        );
    };
    let resolutions = project.resolve(flow)?;
    if at.json {
        print_json_pretty(&report(flow, &resolutions))?;
    } else {
        println!("{}", render(flow, &resolutions));
    }
    Ok(())
}

fn check(at: &FlowsAt) -> Result<()> {
    let project = Project::open(at)?;
    let flows = &project.flows;
    let mut reports = Vec::new();
    let mut lines = Vec::new();
    let mut broken = 0;
    for flow in &flows.flows {
        let resolutions = project.resolve(flow)?;
        lines.push(format!("{}: {}", flow.id, state(&resolutions)));
        for (number, (step, resolution)) in (1..).zip(flow.steps.iter().zip(&resolutions)) {
            if resolution.status != Status::Ok {
                lines.push(format!(
                    "  step {number} [{}] {}: {}",
                    step.role,
                    step_name(step),
                    resolution.status.as_str()
                ));
            }
        }
        broken += resolutions.iter().filter(|r| r.status.is_broken()).count();
        reports.push(report(flow, &resolutions));
    }
    if at.json {
        print_json_pretty(&json!({
            "flows": reports,
            "problems": flows.problems,
            "warnings": flows.warnings,
        }))?;
    } else {
        for problem in &flows.problems {
            lines.push(format!("{}: {}", problem.file, problem.message));
        }
        for warning in &flows.warnings {
            lines.push(format!("warning: {warning}"));
        }
        if !lines.is_empty() {
            println!("{}", lines.join("\n"));
        }
    }
    if flows.flows.is_empty() && flows.problems.is_empty() {
        bail!("no flows declared in {}", flows.dir.display());
    }
    if broken > 0 || !flows.problems.is_empty() {
        bail!(
            "{broken} broken step(s), {} unreadable declaration(s)",
            flows.problems.len()
        );
    }
    Ok(())
}
