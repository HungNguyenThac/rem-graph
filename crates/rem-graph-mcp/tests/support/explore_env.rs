//! Shared env serialization and RAII session env guard
//! (`REM_GRAPH_EXPLORE_MODE` + `REM_GRAPH_NODE_MAX_CHARS`) for MCP integration
//! tests.

use std::ffi::OsString;
use std::sync::{Mutex, MutexGuard};

static ENV_LOCK: Mutex<()> = Mutex::new(());

/// Acquire the per-binary env lock, recovering from poisoning so one failing
/// test does not cascade-poison the rest of the suite.
pub fn lock_env() -> MutexGuard<'static, ()> {
    ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// RAII guard unsetting `REM_GRAPH_EXPLORE_MODE` and `REM_GRAPH_NODE_MAX_CHARS`
/// for default-mode contract tests so external shell overrides cannot flake
/// them. Avoids mutating process env when a variable is already unset.
pub struct ExploreModeEnvGuard {
    _lock: MutexGuard<'static, ()>,
    prev_explore: Option<OsString>,
    prev_node_max: Option<OsString>,
}

impl ExploreModeEnvGuard {
    pub fn unset() -> Self {
        let lock = lock_env();
        let prev_explore = std::env::var_os(rem_graph_core::config::EXPLORE_MODE_ENV);
        if prev_explore.is_some() {
            // SAFETY: serialized by ENV_LOCK across env-sensitive tests in this binary.
            unsafe { std::env::remove_var(rem_graph_core::config::EXPLORE_MODE_ENV) };
        }
        let prev_node_max = std::env::var_os(rem_graph_core::config::NODE_MAX_CHARS_ENV);
        if prev_node_max.is_some() {
            // SAFETY: serialized by ENV_LOCK across env-sensitive tests in this binary.
            unsafe { std::env::remove_var(rem_graph_core::config::NODE_MAX_CHARS_ENV) };
        }
        Self {
            _lock: lock,
            prev_explore,
            prev_node_max,
        }
    }
}

impl Drop for ExploreModeEnvGuard {
    fn drop(&mut self) {
        if let Some(val) = &self.prev_explore {
            // SAFETY: still holding ENV_LOCK in `self._lock`.
            unsafe { std::env::set_var(rem_graph_core::config::EXPLORE_MODE_ENV, val) };
        }
        if let Some(val) = &self.prev_node_max {
            // SAFETY: still holding ENV_LOCK in `self._lock`.
            unsafe { std::env::set_var(rem_graph_core::config::NODE_MAX_CHARS_ENV, val) };
        }
    }
}
