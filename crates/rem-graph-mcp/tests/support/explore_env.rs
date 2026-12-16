//! Shared env serialization and RAII `REM_GRAPH_EXPLORE_MODE` guard for MCP
//! integration tests.

use std::ffi::OsString;
use std::sync::{Mutex, MutexGuard};

static ENV_LOCK: Mutex<()> = Mutex::new(());

/// Acquire the per-binary env lock, recovering from poisoning so one failing
/// test does not cascade-poison the rest of the suite.
pub fn lock_env() -> MutexGuard<'static, ()> {
    ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// RAII guard unsetting `REM_GRAPH_EXPLORE_MODE` for default-mode contract
/// tests so an external `REM_GRAPH_EXPLORE_MODE=full` cannot flake them.
/// Avoids mutating process env when the variable is already unset.
pub struct ExploreModeEnvGuard {
    _lock: MutexGuard<'static, ()>,
    prev: Option<OsString>,
}

impl ExploreModeEnvGuard {
    pub fn unset() -> Self {
        let lock = lock_env();
        let prev = std::env::var_os(rem_graph_core::config::EXPLORE_MODE_ENV);
        if prev.is_some() {
            // SAFETY: serialized by ENV_LOCK across env-sensitive tests in this binary.
            unsafe { std::env::remove_var(rem_graph_core::config::EXPLORE_MODE_ENV) };
        }
        Self { _lock: lock, prev }
    }
}

impl Drop for ExploreModeEnvGuard {
    fn drop(&mut self) {
        if let Some(val) = &self.prev {
            // SAFETY: still holding ENV_LOCK in `self._lock`.
            unsafe { std::env::set_var(rem_graph_core::config::EXPLORE_MODE_ENV, val) };
        }
    }
}
