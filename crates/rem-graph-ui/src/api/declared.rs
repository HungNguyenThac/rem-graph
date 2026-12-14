//! `/api/flows` and `/api/terms` — what the project declares (business flows,
//! query terms), each name looked up in the index as it is now, linked to the
//! other declarations and to the symbols it names; and the writes that edit
//! them.
//!
//! Reads are stateless like the CLI's `flows list`/`terms check`: the
//! declarations are read from disk on every request and nothing is stored in
//! the index, so an edit shows on the next reload without a sync.
//!
//! Writes edit the same files `flows import` and a hand edit do, through the
//! same checks (`Flows::save`, `Terms::save`). Each names the revision of the
//! file the caller last read, so a save never overwrites an edit made since
//! (by hand, by git, by another tab): that is a 409 `conflict`. `--read-only`
//! refuses them all.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rem_graph_core::config::Config;
use rem_graph_core::flows::{Base, Flow, Flows, ROLES, directory};
use rem_graph_core::terms::{SaveError, Terms};
use rem_graph_core::types::{EdgeKind, Node};
use rem_graph_mcp::declarations::node_term_labels;
use rem_graph_mcp::flows::{Names, Resolution, resolve_flow, resolve_name, summary};
use serde::Deserialize;
use serde_json::{Value, json};

use super::Ctx;
use crate::respond::{ApiError, ApiResult};

fn internal(error: impl std::fmt::Display) -> ApiError {
    ApiError::internal(format!("{error:#}"))
}

/// The project's declared flows, read from disk now.
pub fn load_flows(ctx: &Ctx<'_>) -> ApiResult<Flows> {
    let paths = &ctx.state.paths;
    let config = Config::load_for_paths(None, paths).map_err(internal)?;
    Flows::load(
        config.flows.as_ref(),
        ctx.project_root(),
        paths.current_root(),
        None,
    )
    .map_err(internal)
}

pub fn load_terms(ctx: &Ctx<'_>) -> ApiResult<Terms> {
    let paths = &ctx.state.paths;
    let config = Config::load_for_paths(None, paths).map_err(internal)?;
    Terms::load(
        config.terms.as_ref(),
        ctx.project_root(),
        paths.current_root(),
    )
    .map_err(internal)
}

fn refuse_if_read_only(ctx: &Ctx<'_>) -> ApiResult<()> {
    if !ctx.state.read_only {
        return Ok(());
    }
    Err(
        ApiError::refused(ctx.state.read_only_reason.clone().unwrap_or_else(|| {
            "This viewer is running read-only, so declarations cannot be edited.".to_string()
        }))
        .with_hint("Restart without --read-only to let the viewer edit flows and terms."),
    )
}

/// A save refused for what it is: the answer says whether to fix the input,
/// reload, or look at the disk.
fn save_error(error: SaveError) -> ApiError {
    match error {
        SaveError::Invalid(error) => ApiError::bad_request(format!("{error:#}")),
        SaveError::Exists(_) => ApiError::conflict("A flow with this id already exists.")
            .with_hint("Pick another id, or open that flow and edit it."),
        SaveError::Changed(file) => ApiError::conflict(format!(
            "{file} changed on disk since it was loaded here, or was removed."
        ))
        .with_hint("Reload to see the current version, then apply the change again."),
        SaveError::Io(error) => internal(error),
    }
}

/// Every flow's steps looked up once, for the links in both directions.
struct Looked<'a> {
    flows: &'a Flows,
    resolutions: Vec<Vec<Resolution>>,
}

impl<'a> Looked<'a> {
    fn read(ctx: &Ctx<'_>, flows: &'a Flows) -> ApiResult<Self> {
        let resolutions = flows
            .flows
            .iter()
            .map(|flow| resolve_flow(ctx.store, ctx.project_root(), flow).map_err(internal))
            .collect::<ApiResult<_>>()?;
        Ok(Self { flows, resolutions })
    }

    /// The flows with a step that is one of `nodes` or sits inside one (a term
    /// that names a class links the flows through its methods), with the step:
    /// `[{id, title, step, of, role}]`.
    fn holding(&self, nodes: &[Node]) -> Vec<Value> {
        let inside = |step: &Node| {
            nodes.iter().any(|n| {
                step.id == n.id
                    || (step.file_path == n.file_path
                        && step
                            .qualified_name
                            .strip_prefix(n.qualified_name.as_str())
                            .is_some_and(|rest| rest.starts_with(['.', ':', '#'])))
            })
        };
        let mut out = Vec::new();
        for (flow, resolutions) in self.flows.flows.iter().zip(&self.resolutions) {
            for (number, (step, resolution)) in (1..).zip(flow.steps.iter().zip(resolutions)) {
                if !resolution.status.is_broken() && resolution.nodes.iter().any(inside) {
                    out.push(json!({
                        "id": flow.id, "title": flow.title,
                        "step": number, "of": flow.steps.len(), "role": step.role,
                    }));
                }
            }
        }
        out
    }
}

/// Which consecutive steps the index confirms with a `calls` edge, as 1-based
/// `(from, to)` step numbers — the same pairs `flows show` prints.
fn observed_calls(ctx: &Ctx<'_>, resolutions: &[Resolution]) -> ApiResult<Vec<(usize, usize)>> {
    let mut steps_by_pair = BTreeMap::<(&str, &str), Vec<usize>>::new();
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
    for (src, dst) in ctx.store.connected_pairs(EdgeKind::Calls, &pairs)? {
        confirmed.extend(
            steps_by_pair[&(src.as_str(), dst.as_str())]
                .iter()
                .map(|&step| (step, step + 1)),
        );
    }
    Ok(confirmed.into_iter().collect())
}

fn place(node: &Node) -> Value {
    json!({
        "id": node.id,
        "name": node.qualified_name,
        "kind": node.kind,
        "file": node.file_path,
        "line": node.start_line,
        "signature": node.signature,
    })
}

pub fn flows(ctx: &Ctx<'_>) -> ApiResult<Value> {
    let edit = json!({
        "readOnly": ctx.state.read_only,
        "readOnlyReason": ctx.state.read_only_reason,
        "roles": ROLES,
    });
    // A directory that cannot be read is an answer, not a failure: the screen
    // says why instead of showing a red error card.
    let flows = match load_flows(ctx) {
        Ok(flows) => flows,
        Err(error) => {
            let mut payload = json!({
                "declared": false, "unreadable": error.message,
                "dir": Value::Null, "flows": [], "problems": [], "warnings": [],
            });
            merge(&mut payload, edit);
            return Ok(payload);
        }
    };
    let looked = Looked::read(ctx, &flows)?;
    // The terms that name a step's symbol, to link the other way. A table that
    // cannot be read never costs the flows their answer.
    let all: Vec<Node> = looked
        .resolutions
        .iter()
        .flatten()
        .flat_map(|r| r.nodes.iter().cloned())
        .collect();
    let labels = load_terms(ctx)
        .ok()
        .and_then(|terms| node_term_labels(ctx.store, &terms, &all).ok())
        .unwrap_or_default();

    let mut items = Vec::new();
    for (flow, resolutions) in flows.flows.iter().zip(&looked.resolutions) {
        let calls = observed_calls(ctx, resolutions)?;
        let steps: Vec<Value> = flow
            .steps
            .iter()
            .zip(resolutions)
            .map(|(step, resolution)| {
                let mut out = json!(step);
                out["status"] = json!(resolution.status);
                out["locations"] = resolution
                    .nodes
                    .iter()
                    .map(|n| {
                        let mut at = place(n);
                        at["terms"] = json!(labels.get(&n.id).cloned().unwrap_or_default());
                        at
                    })
                    .collect();
                out
            })
            .collect();
        items.push(json!({
            "id": flow.id,
            "rev": flows.revisions.get(&flow.id),
            "title": flow.title,
            "description": flow.description,
            "phrases": flow.phrases(),
            "related": flow.related,
            "summary": summary(resolutions),
            "broken": resolutions.iter().any(|r| r.status.is_broken()),
            "steps": steps,
            "observedCalls": calls
                .iter()
                .map(|(from, to)| json!({ "fromStep": from, "toStep": to }))
                .collect::<Vec<_>>(),
        }));
    }
    let mut payload = json!({
        "declared": !flows.flows.is_empty() || !flows.problems.is_empty(),
        "unreadable": Value::Null,
        "dir": flows.dir.display().to_string(),
        "flows": items,
        "problems": flows.problems.iter()
            .map(|p| json!({ "file": p.file, "message": p.message }))
            .collect::<Vec<_>>(),
        "warnings": flows.warnings,
    });
    merge(&mut payload, edit);
    Ok(payload)
}

/// Copy every field of `extra` into `payload`.
fn merge(payload: &mut Value, extra: Value) {
    if let (Some(into), Value::Object(from)) = (payload.as_object_mut(), extra) {
        into.extend(from);
    }
}

pub fn terms(ctx: &Ctx<'_>) -> ApiResult<Value> {
    let edit = json!({
        "readOnly": ctx.state.read_only,
        "readOnlyReason": ctx.state.read_only_reason,
    });
    let terms = match load_terms(ctx) {
        Ok(terms) => terms,
        Err(error) => {
            let mut payload = json!({
                "declared": false, "unreadable": error.message,
                "phrases": [], "clashes": 0, "warnings": [], "rev": Value::Null,
            });
            merge(&mut payload, edit);
            return Ok(payload);
        }
    };
    let declared: Vec<_> = terms.declared().collect();
    let names = Names::read(
        ctx.store,
        declared
            .iter()
            .flat_map(|(_, names, _)| names.iter().map(String::as_str)),
    )
    .map_err(internal)?;
    // Flows are optional here: unreadable ones only leave the links out.
    let flows = load_flows(ctx).ok();
    let looked = match &flows {
        Some(flows) => Some(Looked::read(ctx, flows)?),
        None => None,
    };

    let mut by_name: HashMap<&str, Value> = HashMap::new();
    let mut phrases = Vec::new();
    for (phrase, phrase_names, applies) in &declared {
        let mut rows = Vec::new();
        for name in *phrase_names {
            let row = by_name.entry(name.as_str()).or_insert_with(|| {
                // A term's name carries no file or kind; the real definition
                // wins over a test's stand-in (as `terms check` reads it).
                let found = resolve_name(&names, name, None, None, true);
                json!({
                    "name": name,
                    "status": found.status,
                    "locations": found.nodes.iter().map(place).collect::<Vec<_>>(),
                    "flows": looked.as_ref().map(|l| l.holding(&found.nodes)).unwrap_or_default(),
                })
            });
            rows.push(row.clone());
        }
        // The flows that answer to this very phrase, by their own `phrases`.
        let wanted = phrase.to_lowercase();
        let by_phrase: Vec<Value> = flows
            .iter()
            .flat_map(|f| &f.flows)
            .filter(|f| f.phrases().iter().any(|p| p.to_lowercase() == wanted))
            .map(|f| json!({ "id": f.id, "title": f.title }))
            .collect();
        phrases.push(json!({
            "phrase": phrase,
            "applies": applies,
            "names": rows,
            "flows": by_phrase,
        }));
    }
    let mut payload = json!({
        "declared": !phrases.is_empty() || terms.clashes > 0,
        "unreadable": Value::Null,
        "rev": terms.revision,
        "phrases": phrases,
        "clashes": terms.clashes,
        "warnings": terms.warnings,
    });
    merge(&mut payload, edit);
    Ok(payload)
}

/* ---------------------------------------------------------------- writes -- */

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveFlow {
    flow: Flow,
    /// The revision the caller read; absent creates a flow that must be new.
    base: Option<String>,
}

fn flows_dir(ctx: &Ctx<'_>) -> ApiResult<std::path::PathBuf> {
    let paths = &ctx.state.paths;
    let config = Config::load_for_paths(None, paths).map_err(internal)?;
    directory(
        config.flows.as_ref(),
        ctx.project_root(),
        paths.current_root(),
        None,
    )
    .map_err(internal)
}

/// `POST /api/flows` — create a flow, or replace the one the caller read.
pub fn save_flow(ctx: &Ctx<'_>, body: &[u8]) -> ApiResult<Value> {
    refuse_if_read_only(ctx)?;
    let request: SaveFlow = serde_json::from_slice(body)
        .map_err(|e| ApiError::bad_request(format!("The flow could not be read: {e}")))?;
    let mut text = serde_json::to_string_pretty(&request.flow).map_err(internal)?;
    text.push('\n');
    let base = match &request.base {
        Some(rev) => Base::Replace(rev),
        None => Base::Create,
    };
    let (flow, _) = Flows::save(&flows_dir(ctx)?, &text, base).map_err(save_error)?;
    let mut payload = flows(ctx)?;
    payload["saved"] = json!(flow.id);
    Ok(payload)
}

/// `DELETE /api/flows/<id>?base=<rev>`.
pub fn delete_flow(ctx: &Ctx<'_>, id: &str, base: Option<&str>) -> ApiResult<Value> {
    refuse_if_read_only(ctx)?;
    let Some(base) = base else {
        return Err(ApiError::bad_request(
            "Deleting a flow needs the revision it was read at: DELETE /api/flows/<id>?base=<rev>.",
        ));
    };
    Flows::remove(&flows_dir(ctx)?, id, base).map_err(save_error)?;
    let mut payload = flows(ctx)?;
    payload["deleted"] = json!(id);
    Ok(payload)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveTerms {
    phrases: Vec<SavePhrase>,
    base: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavePhrase {
    phrase: String,
    names: Vec<String>,
}

/// `POST /api/terms` — replace the whole table the caller read.
pub fn save_terms(ctx: &Ctx<'_>, body: &[u8]) -> ApiResult<Value> {
    refuse_if_read_only(ctx)?;
    let request: SaveTerms = serde_json::from_slice(body)
        .map_err(|e| ApiError::bad_request(format!("The terms could not be read: {e}")))?;
    let paths = &ctx.state.paths;
    let config = Config::load_for_paths(None, paths).map_err(internal)?;
    let table: Vec<(String, Vec<String>)> = request
        .phrases
        .into_iter()
        .map(|p| (p.phrase.trim().to_string(), p.names))
        .collect();
    Terms::save(
        config.terms.as_ref(),
        ctx.project_root(),
        paths.current_root(),
        &table,
        &request.base,
    )
    .map_err(save_error)?;
    terms(ctx)
}
