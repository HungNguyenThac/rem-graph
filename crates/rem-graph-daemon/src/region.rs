//! Which requests a region daemon answers (ARCHITECT 4.3, invariants 2 and 4).
//!
//! A daemon serves one region of one store. Each tool call names a worktree
//! (the one its session announced, or its `projectPath`); before it runs, the
//! daemon re-reads that worktree's branch and region, so a `git switch` between
//! two calls is seen by the second one.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rem_graph_mcp::{RequestGate, RequestRefusal};

use crate::paths::DaemonHome;

/// What a region daemon is: the store it reads and the region of it it serves.
#[derive(Debug, Clone)]
pub(crate) struct RegionGate {
    store_identity: String,
    store_project: PathBuf,
    region: Option<String>,
}

impl RegionGate {
    /// The gate of the daemon living at `home`: its store, and the region it
    /// was started for. The daemon keeps that region for its whole life,
    /// whatever the worktree that started it switches to later.
    pub(crate) fn of(home: &DaemonHome) -> Self {
        Self {
            store_identity: home.index_paths().project_identity().to_string(),
            store_project: home.index_paths().store_project().to_path_buf(),
            region: home.region().map(str::to_string),
        }
    }

    /// The branch heading the region served; `None` for the root region.
    pub(crate) fn region(&self) -> Option<&str> {
        self.region.as_deref()
    }

    #[cfg(test)]
    pub(crate) fn with_region(mut self, region: Option<String>) -> Self {
        self.region = region;
        self
    }

    /// Whether this daemon answers a call for `worktree`.
    pub(crate) fn check(&self, worktree: &Path) -> Result<(), RequestRefusal> {
        self.check_with_layer(worktree).map(|_| ())
    }

    /// Like [`Self::check`], also returning whether `worktree` is a child layer
    /// (needed to reject `--reanchor` on a root worktree before coalescing).
    pub(crate) fn check_with_layer(&self, worktree: &Path) -> Result<bool, RequestRefusal> {
        let not_served = |message: String| RequestRefusal {
            message,
            wrong_region: None,
        };
        let home = DaemonHome::resolve(worktree).map_err(|error| {
            not_served(format!(
                "{} is not served by this daemon: {error:#}",
                worktree.display()
            ))
        })?;
        let paths = home.index_paths();
        if paths.project_identity() != self.store_identity {
            return Err(not_served(format!(
                "{} reads another index than this daemon's ({})",
                worktree.display(),
                self.store_project.display()
            )));
        }
        // A child layer's link names the store, but only a worktree of the
        // same repository may be read as one of its layers.
        if paths.is_child_layer() {
            let ours = rem_graph_core::index_paths::git_common_dir(&self.store_project);
            let theirs = rem_graph_core::index_paths::git_common_dir(paths.project());
            if ours.is_err() || ours != theirs {
                return Err(not_served(format!(
                    "{} is not a worktree of the repository of {}",
                    worktree.display(),
                    self.store_project.display()
                )));
            }
        }
        if home.region() != self.region() {
            let branch = paths.branch().unwrap_or("the root worktree").to_string();
            let name = |region: Option<&str>| region.unwrap_or("the root region").to_string();
            return Err(RequestRefusal {
                message: format!(
                    "{branch} is served by the daemon of {}, not of {}",
                    name(home.region()),
                    name(self.region()),
                ),
                wrong_region: Some((branch, home.region().map(str::to_string))),
            });
        }
        Ok(paths.is_child_layer())
    }

    /// This gate as the MCP handler's [`RequestGate`].
    pub(crate) fn into_request_gate(self) -> RequestGate {
        let gate = Arc::new(self);
        Arc::new(move |worktree: &Path| gate.check(worktree))
    }
}
