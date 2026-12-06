//! `rem-graph flows`: the project's declared business flows, looked up in the
//! index it already has.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Args, Subcommand};
use rem_graph_core::config::Config;
use rem_graph_core::flows::{Flow, Flows, ROLES, declaration, directory};
use rem_graph_core::types::Node;
use rem_graph_mcp::flows::{
    Resolution, Status, index_path, mention_json, mentions, render_steps, report, resolve_flow,
    section, step_name, summary,
};
use rem_graph_store::Store;
use serde_json::{Value, json};

mod draft;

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
    /// Which flows the changed files take part in, and at which step.
    Touched {
        /// Compare with this ref's merge base with `HEAD`. Default: `HEAD`,
        /// the uncommitted changes.
        #[arg(long, value_name = "REF")]
        base: Option<String>,
        #[command(flatten)]
        at: FlowsAt,
    },
    /// Print a draft declaration built from what an entry point calls, to
    /// review, complete and save with `flows import`. Writes nothing.
    Draft {
        /// The entry point, bare or qualified (`Controller.create`).
        symbol: String,
        /// Tell apart same-named definitions: the file it is defined in.
        #[arg(long, value_name = "FILE")]
        file: Option<String>,
        /// How many calls deep to follow.
        #[arg(short, long, default_value_t = 3)]
        depth: usize,
        #[command(flatten)]
        at: FlowsAt,
    },
    /// Check a declaration and save it as `<id>.json`. `-` reads stdin.
    Import {
        source: PathBuf,
        /// Replace the flow already saved under this id.
        #[arg(long)]
        force: bool,
        #[command(flatten)]
        at: FlowsAt,
    },
    /// What a flow is for, its format, and how to declare one that works.
    Guide,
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
        FlowsAction::Touched { base, at } => touched(base.as_deref(), &at),
        FlowsAction::Draft {
            symbol,
            file,
            depth,
            at,
        } => draft::run(&symbol, file, depth, &at),
        FlowsAction::Import { source, force, at } => import(&source, force, &at),
        FlowsAction::Guide => {
            print!("{}", include_str!("flows_guide.md"));
            Ok(())
        }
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
            summary(&resolutions)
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

fn observed_calls(store: &Store, resolutions: &[Resolution]) -> Result<Vec<(usize, usize)>> {
    let mut steps_by_pair = BTreeMap::<_, Vec<usize>>::new();
    for (i, pair) in resolutions.windows(2).enumerate() {
        if pair.iter().any(|r| r.status.is_broken()) {
            continue;
        }
        for source in &pair[0].nodes {
            for target in &pair[1].nodes {
                steps_by_pair
                    .entry((source.id.as_str(), target.id.as_str()))
                    .or_default()
                    .push(i + 1);
            }
        }
    }
    let pairs: Vec<_> = steps_by_pair.keys().copied().collect();
    let mut confirmed = BTreeSet::new();
    for (src, dst) in store.connected_pairs(rem_graph_core::types::EdgeKind::Calls, &pairs)? {
        confirmed.extend(
            steps_by_pair[&(src.as_str(), dst.as_str())]
                .iter()
                .map(|&step| (step, step + 1)),
        );
    }
    Ok(confirmed.into_iter().collect())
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
    let calls = observed_calls(&project.store, &resolutions)?;
    if at.json {
        let mut data = report(flow, &resolutions);
        data["declaredFields"] = json!(["order", "role", "symbol", "file", "kind", "via", "note"]);
        data["locationsSource"] = json!("index");
        for (i, step) in flow.steps.iter().enumerate() {
            data["steps"][i]["statusSource"] = json!(if step.symbol.is_some() {
                "index"
            } else {
                "filesystem"
            });
        }
        data["observedCalls"] = calls
            .iter()
            .map(|(from, to)| json!({"fromStep":from,"toStep":to}))
            .collect();
        print_json_pretty(&data)?;
    } else {
        println!("{}", render_steps(flow, &resolutions, true));
        for (from, to) in calls {
            println!("Observed calls (index): {from} -> {to}");
        }
    }
    Ok(())
}

/// A step is touched when a changed file is the one it declares or one it
/// resolves to. Reads the index as it is, so sync it to the changed code first.
fn touched(base: Option<&str>, at: &FlowsAt) -> Result<()> {
    #[derive(serde::Serialize)]
    struct UnresolvedStep<'a> {
        flow: &'a str,
        step: usize,
        of: usize,
        symbol: &'a str,
        status: Status,
    }
    let project = Project::open(at)?;
    project.warn();
    let changed: BTreeSet<String> = rem_graph_watch::changed_files(&project.root, base)?
        .into_iter()
        .collect();
    let mut reports = Vec::new();
    let mut lines = Vec::new();
    let mut unresolved = Vec::new();
    let mut possible = Vec::new();
    for flow in &project.flows.flows {
        if changed.is_empty() {
            break;
        }
        let resolutions = project.resolve(flow)?;
        let mut steps = Vec::new();
        let mut text = Vec::new();
        for (number, (step, resolution)) in (1..).zip(flow.steps.iter().zip(&resolutions)) {
            let mut files: BTreeSet<_> = resolution
                .nodes
                .iter()
                .map(|n| n.file_path.as_str())
                .filter(|file| changed.contains(*file))
                .collect();
            if resolution.status == Status::Ambiguous && !files.is_empty() {
                if at.json {
                    possible.push(json!({"flow":flow.id,"step":number,"symbol":step_name(step),"status":resolution.status,"candidateFiles":files}));
                } else {
                    lines.push(format!(
                        "{} step {number} [{}] {} possibly touched (ambiguous): {}",
                        flow.id,
                        step.role,
                        step_name(step),
                        files.iter().copied().collect::<Vec<_>>().join(", ")
                    ));
                }
                files.clear();
            }
            let declared = step.file.as_deref().map(index_path);
            if let Some(file) = declared.as_deref().filter(|f| changed.contains(*f)) {
                files.insert(file);
            }
            if files.is_empty() {
                if resolution.status == Status::Missing
                    && step.file.is_none()
                    && let Some(symbol) = step.symbol.as_deref()
                {
                    unresolved.push(UnresolvedStep {
                        flow: &flow.id,
                        step: number,
                        of: flow.steps.len(),
                        symbol,
                        status: resolution.status,
                    });
                }
                continue;
            }
            let listed: Vec<&str> = files.iter().copied().collect();
            let state = match resolution.status {
                Status::Ok => String::new(),
                Status::Ambiguous => " (declared path)".to_string(),
                status => format!(" ({})", status.as_str()),
            };
            text.push(format!(
                "  step {number}/{} [{}] {}{state}: {}",
                flow.steps.len(),
                step.role,
                step_name(step),
                listed.join(", ")
            ));
            steps.push(json!({
                "step": number,
                "role": step.role,
                "symbol": step_name(step),
                "status": resolution.status,
                "files": files,
            }));
        }
        if !steps.is_empty() {
            lines.push(format!("{}  {}", flow.id, flow.title));
            lines.extend(text);
            reports.push(json!({ "id": flow.id, "title": flow.title, "steps": steps }));
        }
    }
    if at.json {
        let mut result = json!({ "changedFiles": changed, "flows": reports });
        if !possible.is_empty() {
            result["possibleSteps"] = json!(possible);
        }
        if !unresolved.is_empty() {
            result["unresolvedSteps"] = json!(unresolved);
        }
        print_json_pretty(&result)?;
    } else if project.flows.flows.is_empty() {
        println!("No flows declared in {}", project.flows.dir.display());
    } else if lines.is_empty() && unresolved.is_empty() {
        println!("No flow touched by {} changed file(s)", changed.len());
    } else {
        if !unresolved.is_empty() {
            lines.push("Unresolved steps (impact unknown):".to_string());
            for s in unresolved {
                lines.push(format!(
                    "  {} step {}/{}: {} ({})",
                    s.flow,
                    s.step,
                    s.of,
                    s.symbol,
                    s.status.as_str()
                ));
            }
        }
        println!("{}", lines.join("\n"));
    }
    Ok(())
}

fn import(source: &Path, force: bool, at: &FlowsAt) -> Result<()> {
    let root = resolve_required_project(at.path.clone())?;
    let paths = index_paths(&root)?;
    let config = Config::load_for_paths(None, &paths)?;
    let json = if source == Path::new("-") {
        std::io::read_to_string(std::io::stdin())?
    } else {
        std::fs::read_to_string(source).with_context(|| format!("read {}", source.display()))?
    };
    let flow = declaration(&json)?;
    let dir = directory(
        config.flows.as_ref(),
        &root,
        paths.current_root(),
        at.dir.as_deref(),
    )?;
    let target = dir.join(format!("{}.json", flow.id));
    if !force && target.symlink_metadata().is_ok() {
        bail!("{} exists; pass --force to replace it", target.display());
    }
    std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    // Renamed into place, so a reader never sees half a file and a link at the
    // target is replaced, not written through.
    let partial = dir.join(format!(".{}.json.partial", flow.id));
    let _ = std::fs::remove_file(&partial);
    std::fs::File::options()
        .write(true)
        .create_new(true)
        .open(&partial)
        .and_then(|mut file| file.write_all(json.as_bytes()))
        .and_then(|()| std::fs::rename(&partial, &target))
        .with_context(|| format!("write {}", target.display()))?;
    let store = open_store(&root)?;
    let resolutions = resolve_flow(&store, &root, &flow)?;
    println!("Saved {} ({})", target.display(), summary(&resolutions));
    // Saved all the same: the steps may be code still to be written.
    for (number, (step, resolution)) in (1..).zip(flow.steps.iter().zip(&resolutions)) {
        if resolution.status != Status::Ok {
            eprintln!(
                "warning: step {number} [{}] {}: {}",
                step.role,
                step_name(step),
                resolution.status.as_str()
            );
        }
    }
    for step in flow
        .steps
        .iter()
        .filter(|step| !ROLES.contains(&step.role.as_str()))
    {
        eprintln!(
            "warning: role {:?} is not one of {}",
            step.role,
            ROLES.join(", ")
        );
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
        lines.push(format!("{}: {}", flow.id, summary(&resolutions)));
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
