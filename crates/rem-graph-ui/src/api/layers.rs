//! `GET /api/layers` — the layers of the shared index and the lens this viewer
//! reads through (`rem-graph layers`, read-only).
//!
//! A layer is a branch; the viewer's own layer is the one its worktree has
//! checked out. Each layer reports the pin it holds on every ancestor: the
//! ancestor's epoch minus the pin is how far the parent moved since the layer
//! was made, which is what re-anchoring is for.

use std::path::Path;

use serde_json::{Value, json};

use super::Ctx;
use crate::respond::{ApiError, ApiResult};

fn short(branch: &str) -> &str {
    branch.strip_prefix("refs/heads/").unwrap_or(branch)
}

/// Most paths one list of a layer's changes carries; the totals are exact.
const MAX_CHANGED: usize = 500;

/// `GET /api/layers/<id>` — the files one layer changes against its parents.
pub fn changes(ctx: &Ctx<'_>, id: i64) -> ApiResult<Value> {
    let known = ctx
        .store
        .layers()
        .map_err(|e| ApiError::internal(e.to_string()))?
        .iter()
        .any(|layer| layer.id == id);
    if !known {
        return Err(ApiError::not_found(
            "No layer with that id is in this index.",
            Some("GET /api/layers lists the layers."),
        ));
    }
    let changes = ctx
        .store
        .layer_changes(id)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let capped = |paths: &[String]| -> Value {
        json!({
            "total": paths.len(),
            "items": paths.iter().take(MAX_CHANGED).collect::<Vec<_>>(),
        })
    };
    Ok(json!({
        "id": id,
        "added": capped(&changes.added),
        "modified": capped(&changes.modified),
        "deleted": capped(&changes.deleted),
    }))
}

pub fn build(ctx: &Ctx<'_>) -> ApiResult<Value> {
    let layers = ctx
        .store
        .layers()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let current = ctx.store.layer();
    let name = |id: i64| {
        layers
            .iter()
            .find(|l| l.id == id)
            .and_then(|l| l.branch.as_deref())
            .map_or_else(|| "root".to_string(), |b| short(b).to_string())
    };
    // One git listing for every layer; `None` (git failed, or no main branch)
    // leaves every branch state unknown rather than reading as "deleted".
    let branches = rem_graph_watch::layers::local_branches(ctx.project_root());
    let main = branches.as_ref().map(|set| {
        if set.contains("refs/heads/main") {
            "refs/heads/main"
        } else {
            "refs/heads/master"
        }
    });
    let full = |id: i64| -> Option<String> {
        let layer = layers.iter().find(|l| l.id == id)?;
        layer.branch.clone().or_else(|| main.map(str::to_string))
    };
    let rows: Vec<Value> = layers
        .iter()
        .map(|layer| {
            let worktree = layer.worktree.as_deref();
            let worktree_exists = worktree.is_some_and(|w| Path::new(w).is_dir());
            let parent = layer
                .parent
                .and_then(|id| layers.iter().find(|p| p.id == id));
            let pin_on_parent =
                parent.and_then(|p| layer.pins.iter().find(|pin| pin.ancestor == p.id));
            // Git runs only for a layer whose worktree is there and whose
            // parent has moved past its pin (`reanchor_due` checks that first).
            let reanchor_due = match (worktree, parent, pin_on_parent) {
                (Some(w), Some(p), Some(pin)) if worktree_exists => {
                    rem_graph_watch::layers::reanchor_due(
                        Path::new(w),
                        pin.pin,
                        p.epoch,
                        p.head.as_deref(),
                    )
                }
                _ => false,
            };
            // `deleted`: no such branch any more; `contained`: merged into its
            // parent, or no commits of its own; `present` otherwise.
            let branch_state = match (&branches, full(layer.id)) {
                (Some(set), Some(branch)) if !set.contains(&branch) => json!("deleted"),
                (Some(_), Some(branch)) => {
                    let contained = layer.parent.and_then(full).is_some_and(|parent| {
                        rem_graph_watch::layers::branch_contained_in(
                            ctx.project_root(),
                            &branch,
                            &parent,
                        )
                    });
                    json!(if contained { "contained" } else { "present" })
                }
                _ => Value::Null,
            };
            json!({
                "id": layer.id,
                "branchState": branch_state,
                "branch": layer.branch.as_deref().map(short),
                "parent": layer.parent,
                "worktree": worktree,
                "worktreeExists": worktree_exists,
                "epoch": layer.epoch,
                "status": layer.status,
                "head": layer.head,
                "pinned": layer.pinned,
                "children": layers.iter().filter(|c| c.parent == Some(layer.id)).count(),
                "ownFiles": layer.own_files,
                "current": layer.id == current,
                "reanchorDue": reanchor_due,
                "pins": layer.pins.iter().map(|pin| {
                    let epoch = layers.iter().find(|a| a.id == pin.ancestor).map(|a| a.epoch);
                    json!({
                        "ancestor": pin.ancestor,
                        "branch": name(pin.ancestor),
                        "pin": pin.pin,
                        "epoch": epoch,
                        "behind": epoch.map(|e| e - pin.pin),
                    })
                }).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(json!({
        "layered": layers.len() > 1,
        "current": current,
        "layers": rows,
    }))
}
