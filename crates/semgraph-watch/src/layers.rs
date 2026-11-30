//! The layers of branches git no longer has (design S4, 3.5).
//!
//! A deleted branch leaves its layer in the store, pinning its ancestors'
//! dead rows. A leaf layer of a deleted branch is removed automatically
//! where a writer already holds the store: at the end of the root's sync
//! (when `main` was just pulled and merged branches are usually deleted) and
//! by `semgraph init --parent`. A renamed branch is a deleted one plus a new
//! one, which `init --parent` gives a layer again in seconds: the store holds
//! derived data, so nothing is lost.

use std::collections::BTreeSet;
use std::path::Path;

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
    Store::reanchor_inputs(paths)
        .is_some_and(|(pin, epoch, head)| reanchor_due(worktree, pin, epoch, head.as_deref()))
}

/// Projects whose last sync found re-anchoring due and did not re-anchor, so
/// a tool answer can say so without asking git on every call.
fn due_registry() -> &'static std::sync::Mutex<BTreeSet<std::path::PathBuf>> {
    static DUE: std::sync::OnceLock<std::sync::Mutex<BTreeSet<std::path::PathBuf>>> =
        std::sync::OnceLock::new();
    DUE.get_or_init(Default::default)
}

fn registry_key(project_root: &Path) -> std::path::PathBuf {
    project_root
        .canonicalize()
        .unwrap_or_else(|_| project_root.to_path_buf())
}

/// Record what the sync of `project_root` that just finished found.
pub(crate) fn note_reanchor_due(project_root: &Path, due: bool) {
    if let Ok(mut registry) = due_registry().lock() {
        let key = registry_key(project_root);
        if due {
            registry.insert(key);
        } else {
            registry.remove(&key);
        }
    }
}

/// Whether the last sync of `project_root` in this process found
/// re-anchoring due (and did not re-anchor).
#[must_use]
pub fn reanchor_noted(project_root: &Path) -> bool {
    due_registry()
        .lock()
        .is_ok_and(|registry| registry.contains(&registry_key(project_root)))
}

/// The branches of the active leaf layers whose branch is not in
/// `branches`: no layer pins them, and no sync of theirs is unfinished.
#[must_use]
pub fn lost_branch_leaves(layers: &[LayerInfo], branches: &BTreeSet<String>) -> Vec<String> {
    layers
        .iter()
        .filter(|layer| layer.status == "active" && !layer.pinned && !layer.mid_sync)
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
    fn a_noted_signal_lasts_until_the_next_sync_clears_it() {
        let project = std::env::temp_dir().join(format!("semgraph-noted-{}", std::process::id()));
        assert!(!reanchor_noted(&project));
        note_reanchor_due(&project, true);
        assert!(reanchor_noted(&project));
        note_reanchor_due(&project, false);
        assert!(!reanchor_noted(&project));
    }

    #[test]
    fn only_unpinned_finished_layers_of_missing_branches_are_lost() {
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
        assert_eq!(lost_branch_leaves(&layers, &branches), ["refs/heads/gone"]);
    }
}
