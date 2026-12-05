//! A short, canonical base for test directories.
//!
//! macOS's per-user `$TMPDIR` (`/var/folders/…/T/`) is a symlink, so the paths
//! the binary reports (`/private/var/…`, canonical) differ from the ones a test
//! built, and it is ~50 bytes long, so a Unix socket under a test project
//! overflows the 104-byte `sun_path`. `/tmp` is short there; elsewhere the
//! usual temp dir is kept. Either way the result is canonical.

use std::path::PathBuf;

pub fn temp_root() -> PathBuf {
    let base = if cfg!(target_os = "macos") {
        PathBuf::from("/tmp")
    } else {
        std::env::temp_dir()
    };
    base.canonicalize().unwrap_or(base)
}
