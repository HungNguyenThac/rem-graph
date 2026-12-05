use std::path::{Path, PathBuf};

/// Git runs in `base/master`. Give it a relative destination so that a
/// canonical Windows drive prefix never enters its worktree metadata.
pub fn from_master(base: &Path, target: &Path) -> PathBuf {
    Path::new("..").join(target.strip_prefix(base).expect("worktree inside fixture"))
}
