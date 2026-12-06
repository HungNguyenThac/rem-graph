use std::path::{Path, PathBuf};

/// The real model, from `REM_GRAPH_TEST_MODEL_DIR` or the Hugging Face cache.
/// `None` skips the calling test, unless `REM_GRAPH_REQUIRE_MODEL=1` turns a
/// missing model into a failure, so a run that must prove parity cannot pass
/// vacuously.
pub fn real_model_dir() -> Option<PathBuf> {
    let dir = find_model_dir();
    if dir.is_none() {
        assert!(
            std::env::var_os("REM_GRAPH_REQUIRE_MODEL").is_none_or(|v| v != "1"),
            "REM_GRAPH_REQUIRE_MODEL=1 but potion-code-16M-v2 was not found \
             (set REM_GRAPH_TEST_MODEL_DIR or populate the Hugging Face cache)"
        );
        eprintln!("skip: potion-code-16M-v2 not found");
    }
    dir
}

fn find_model_dir() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("REM_GRAPH_TEST_MODEL_DIR") {
        return Some(PathBuf::from(d)).filter(|p| p.join("model.safetensors").exists());
    }
    let home = std::env::var("HOME").ok()?;
    let snaps = Path::new(&home)
        .join(".cache/huggingface/hub/models--minishlab--potion-code-16M-v2/snapshots");
    std::fs::read_dir(snaps)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.join("model.safetensors").exists())
}
