//! Which requests a region daemon answers (ARCHITECT 4.3, invariants 2 and 4).
//!
//! A daemon serves one region of one store. Each tool call names a worktree
//! (the one its session announced, or its `projectPath`); before it runs, the
//! daemon re-reads that worktree's branch and region, so a `git switch` between
//! two calls is seen by the second one.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Result;
use semgraph_mcp::{RequestGate, RequestRefusal};

use crate::paths::DaemonHome;

/// What a region daemon is: the store it reads and the region of it it serves.
#[derive(Debug, Clone)]
pub(crate) struct RegionGate {
    store_identity: String,
    store_project: PathBuf,
    region: Option<String>,
}

impl RegionGate {
    /// The gate of the daemon started for `project_root`: its store, and the
    /// region `project_root`'s layer was in at start. The daemon keeps that
    /// region for its whole life, whatever the worktree switches to later.
    pub(crate) fn for_daemon(project_root: &Path) -> Result<Self> {
        let home = DaemonHome::resolve(project_root)?;
        Ok(Self {
            store_identity: home.index_paths().project_identity().to_string(),
            store_project: home.index_paths().store_project().to_path_buf(),
            region: home.region().map(str::to_string),
        })
    }

    /// The branch heading the region served; `None` for the root region.
    pub(crate) fn region(&self) -> Option<&str> {
        self.region.as_deref()
    }

    /// Whether this daemon answers a call for `worktree`.
    pub(crate) fn check(&self, worktree: &Path) -> Result<(), RequestRefusal> {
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
            let ours = semgraph_core::index_paths::git_common_dir(&self.store_project);
            let theirs = semgraph_core::index_paths::git_common_dir(paths.project());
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
        Ok(())
    }

    /// This gate as the MCP handler's [`RequestGate`].
    pub(crate) fn into_request_gate(self) -> RequestGate {
        let gate = Arc::new(self);
        Arc::new(move |worktree: &Path| gate.check(worktree))
    }
}
