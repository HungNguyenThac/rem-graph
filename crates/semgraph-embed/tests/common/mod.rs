use std::path::{Path, PathBuf};

/// The real model, from `SEMGRAPH_TEST_MODEL_DIR` or the Hugging Face cache.
pub fn real_model_dir() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("SEMGRAPH_TEST_MODEL_DIR") {
        return Some(PathBuf::from(d));
    }
    let home = std::env::var("HOME").ok()?;
    let snaps = Path::new(&home)
        .join(".cache/huggingface/hub/models--minishlab--potion-code-16M-v2/snapshots");
    std::fs::read_dir(snaps)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.join("model.safetensors").exists())
}
