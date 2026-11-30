//! The layers of branches git no longer has (design S4, 3.5).
//!
//! A deleted branch leaves its layer in the store, pinning its ancestors'
//! dead rows. A leaf layer of a deleted branch is removed automatically
//! where a writer already holds the store: at the end of the root's sync
//! (when `main` was just pulled and merged branches are usually deleted) and
//! by `semgraph init --parent`. A renamed branch is a deleted one plus a new
//! one, which `init --parent` gives a layer again in seconds: the store holds
//! derived data, so nothing is lost.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::Result;
use semgraph_store::{LayerInfo, Store};

/// The local branches (`refs/heads/...`) of the repository of `worktree`, or
/// `None` when git fails or lists no main branch. Fail closed: a git that
/// answers wrong must never read as every branch deleted.
pub fn local_branches(worktree: &Path) -> Option<BTreeSet<String>> {
    let out = crate::git_pending::git(
        worktree,
        &["for-each-ref", "--format=%(refname)", "refs/heads"],
    )?;
    let branches: BTreeSet<String> = String::from_utf8_lossy(&out)
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    (branches.contains("refs/heads/main") || branches.contains("refs/heads/master"))
        .then_some(branches)
}

/// Whether re-anchoring a child layer checked out at `worktree` would shrink
/// it (design S4, 3.2): its parent moved past the layer's `pin`, and the
/// branch already holds `parent_head`, the commit the parent last indexed
/// from a clean worktree, so after re-anchoring the layer holds only what the
/// branch itself changes. Never guessed: no `parent_head`, or a git that
/// fails, is `false`; git runs only once the parent has moved.
#[must_use]
pub fn reanchor_due(
    worktree: &Path,
    pin: i64,
    parent_epoch: i64,
    parent_head: Option<&str>,
) -> bool {
    parent_epoch > pin
        && parent_head.is_some_and(|head| {
            crate::git_pending::git(worktree, &["merge-base", "--is-ancestor", head, "HEAD"])
                .is_some()
        })
}

/// [`reanchor_due`] for the child layer `paths` works as, checked out at
/// `worktree`; `false` for the root.
#[must_use]
pub fn reanchor_due_for(worktree: &Path, paths: &semgraph_core::IndexPaths) -> bool {
    check_reanchor_due(worktree, paths).is_some()
}

/// The pin on its parent of the child layer `paths` works as, when
/// re-anchoring it is due; `None` otherwise. Git runs only once the parent
/// moved past the pin.
pub(crate) fn check_reanchor_due(
    worktree: &Path,
    paths: &semgraph_core::IndexPaths,
) -> Option<i64> {
    Store::reanchor_inputs(paths)
        .filter(|(pin, epoch, head)| reanchor_due(worktree, *pin, *epoch, head.as_deref()))
        .map(|(pin, ..)| pin)
}

/// Projects whose last sync in this process found re-anchoring due and did
/// not re-anchor, with the layer's pin on its parent then, so a tool answer
/// can say so without asking git on every call.
fn due_registry() -> &'static std::sync::Mutex<BTreeMap<PathBuf, i64>> {
    static DUE: std::sync::OnceLock<std::sync::Mutex<BTreeMap<PathBuf, i64>>> =
        std::sync::OnceLock::new();
    DUE.get_or_init(Default::default)
}

fn registry_key(project_root: &Path) -> PathBuf {
    project_root
        .canonicalize()
        .unwrap_or_else(|_| project_root.to_path_buf())
}

/// Record what the sync of `project_root` that just finished found: the
/// pin re-anchoring is due at, or `None`.
pub(crate) fn note_reanchor_due(project_root: &Path, due: Option<i64>) {
    if let Ok(mut registry) = due_registry().lock() {
        let key = registry_key(project_root);
        match due {
            Some(pin) => registry.insert(key, pin),
            None => registry.remove(&key),
        };
    }
}

/// Whether the last sync of `project_root` in this process found
/// re-anchoring due, and the layer has not been re-anchored since.
///
/// The layer may be re-anchored by another process (`semgraph sync
/// --reanchor` from a terminal) without this process syncing again, since a
/// re-anchoring changes no file. So a noted signal is checked against the
/// store, without git: it holds while the layer still pins its parent where
/// it did and the parent is past that pin. Only a noted project pays the
/// read; every other answer is a map lookup.
#[must_use]
pub fn reanchor_noted(project_root: &Path) -> bool {
    let key = registry_key(project_root);
    let Some(noted) = due_registry()
        .lock()
        .ok()
        .and_then(|registry| registry.get(&key).copied())
    else {
        return false;
    };
    let holds = crate::sync::index_paths(project_root)
        .ok()
        .and_then(|paths| Store::reanchor_inputs(&paths))
        .is_some_and(|(pin, epoch, _)| pin == noted && epoch > pin);
    if !holds && let Ok(mut registry) = due_registry().lock() {
        // Only the entry read above: a sync may have noted a new one since.
        if registry.get(&key) == Some(&noted) {
            registry.remove(&key);
        }
    }
    holds
}

/// The branches of the active leaf layers whose branch is not in
/// `branches`: no layer pins them.
///
/// A layer left mid-sync is lost too. Its caller holds the store (the sync
/// lock or the exclusive lease, both store-wide), so no sync of it runs: the
/// mark is a sync that died, and with its branch gone no sync can finish it.
/// Keeping it would pin its ancestors' dead rows for good.
#[must_use]
pub fn lost_branch_leaves(layers: &[LayerInfo], branches: &BTreeSet<String>) -> Vec<String> {
    layers
        .iter()
        .filter(|layer| layer.status == "active" && !layer.pinned)
        .filter_map(|layer| layer.branch.clone())
        .filter(|branch| !branches.contains(branch))
        .collect()
}

/// Remove the leaf layers of branches the repository of `worktree` no longer
/// has, a layer at a time, until none is left (a buffer whose last ticket
/// went becomes a leaf). Returns their branches; each is logged. `store` is
/// a writer of the store: under its exclusive lease, or an isolated sync.
pub fn remove_lost_branch_leaves(store: &Store, worktree: &Path) -> Result<Vec<String>> {
    let Some(branches) = local_branches(worktree) else {
        tracing::warn!(
            worktree = %worktree.display(),
            "cannot list the repository's branches; no layer of a deleted branch is removed"
        );
        return Ok(Vec::new());
    };
    let mut removed = Vec::new();
    loop {
        let lost = lost_branch_leaves(&store.layers()?, &branches);
        if lost.is_empty() {
            return Ok(removed);
        }
        for branch in lost {
            store.remove_layer(&branch)?;
            tracing::info!(%branch, "removed the layer of a deleted branch");
            removed.push(branch);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(id: i64, branch: &str, pinned: bool) -> LayerInfo {
        LayerInfo {
            id,
            branch: Some(format!("refs/heads/{branch}")),
            parent: Some(1),
            worktree: None,
            epoch: 1,
            mid_sync: false,
            status: "active".to_string(),
            head: None,
            pinned,
            own_files: 0,
            pins: Vec::new(),
        }
    }

    struct Dir(std::path::PathBuf);

    impl Dir {
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Fail closed: no repository, or one without its main branch, lists no
    /// branch at all rather than none of the layers' branches.
    #[test]
    fn a_git_that_cannot_answer_lists_nothing() {
        let dir = std::env::temp_dir().join(format!("semgraph-branches-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir = Dir(dir);
        assert_eq!(local_branches(dir.path()), None);
        let git = |args: &[&str]| {
            assert!(
                std::process::Command::new("git")
                    .arg("-C")
                    .arg(dir.path())
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
        };
        git(&["init", "-q", "-b", "trunk"]);
        git(&[
            "-c",
            "user.email=t@example.com",
            "-c",
            "user.name=t",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "x",
        ]);
        assert_eq!(local_branches(dir.path()), None, "no main branch");
        git(&["branch", "main"]);
        assert_eq!(
            local_branches(dir.path()),
            Some(
                ["refs/heads/main", "refs/heads/trunk"]
                    .into_iter()
                    .map(str::to_string)
                    .collect()
            )
        );
    }

    #[test]
    fn a_noted_signal_lasts_while_the_store_bears_it_out() {
        let project = std::env::temp_dir().join(format!("semgraph-noted-{}", std::process::id()));
        assert!(!reanchor_noted(&project));
        note_reanchor_due(&project, Some(1));
        assert!(
            due_registry()
                .lock()
                .unwrap()
                .contains_key(&registry_key(&project))
        );
        note_reanchor_due(&project, None);
        assert!(!reanchor_noted(&project));
        // A note the store no longer bears out (no index here at all, as after
        // a re-anchoring elsewhere moved the pin) is dropped when read.
        note_reanchor_due(&project, Some(1));
        assert!(!reanchor_noted(&project));
        assert!(
            !due_registry()
                .lock()
                .unwrap()
                .contains_key(&registry_key(&project))
        );
    }

    #[test]
    fn only_unpinned_layers_of_missing_branches_are_lost() {
        let branches: BTreeSet<String> = ["refs/heads/main", "refs/heads/kept"]
            .into_iter()
            .map(str::to_string)
            .collect();
        let mut mid = layer(5, "mid", false);
        mid.mid_sync = true;
        let mut removing = layer(6, "removing", false);
        removing.status = "removing".to_string();
        let layers = [
            LayerInfo {
                branch: None,
                parent: None,
                ..layer(1, "", true)
            },
            layer(2, "kept", false),
            layer(3, "gone", false),
            layer(4, "buffer", true),
            mid,
            removing,
        ];
        // A dead sync does not keep a lost layer; a stopped removal is
        // finished by `finish_removals`, not counted again here.
        assert_eq!(
            lost_branch_leaves(&layers, &branches),
            ["refs/heads/gone", "refs/heads/mid"]
        );
    }
}
