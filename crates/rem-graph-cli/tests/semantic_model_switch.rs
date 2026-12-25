//! One index holds one model's embeddings. Both supported models are 256 wide,
//! so only the recorded model keeps their vectors apart: after a switch, search
//! runs on BM25, `status` says so, a sync embeds nothing, and `index` rebuilds
//! with the installed model.

use std::fs;
use std::path::Path;
use std::process::Command;

use rem_graph_core::IndexPaths;
use serde_json::Value;

#[path = "support/synthetic_model.rs"]
mod synthetic_model;
use synthetic_model::write_model;

/// The synthetic model in the Blink add-on's shape: an f32 table and `[PAD]`
/// matched in raw text.
fn write_blink_model(dir: &Path) {
    write_model(dir);
    let path = dir.join("tokenizer.json");
    let mut tok: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for flag in ["single_word", "lstrip", "rstrip", "normalized"] {
        tok["added_tokens"][0][flag] = Value::Bool(false);
    }
    let rows = tok["model"]["vocab"].as_object().unwrap().len();
    fs::write(&path, tok.to_string()).unwrap();
    let len = rows * 256 * 4;
    let header = serde_json::json!({"embeddings": {"dtype": "F32", "shape": [rows, 256],
                                                   "data_offsets": [0, len]}})
    .to_string();
    let mut st = (header.len() as u64).to_le_bytes().to_vec();
    st.extend(header.as_bytes());
    st.extend(std::iter::repeat_n(0x3c, len));
    fs::write(dir.join("model.safetensors"), st).unwrap();
}

/// Run the binary with `model` installed; its stdout and stderr.
fn cli(model: &Path, args: &[&str]) -> (String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(args)
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_NO_WATCH", "1")
        .env("REM_GRAPH_MODEL_PATH", model)
        .env_remove("REM_GRAPH_SEMANTIC")
        .output()
        .expect("run rem-graph binary");
    assert!(output.status.success(), "{args:?}: {output:?}");
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn semantic_status(model: &Path, project: &str) -> Value {
    let (out, _) = cli(model, &["status", "--json", project]);
    serde_json::from_str::<Value>(out.trim()).unwrap()["index"]["semantic"].clone()
}

/// `(file, embedding bytes)` of every chunk, and the recorded model.
fn stored(project: &Path) -> (Vec<(String, i64)>, String) {
    let db = IndexPaths::resolve(project, None).unwrap().current_db();
    let db = rusqlite::Connection::open(db).unwrap();
    let widths = db
        .prepare("SELECT file_path, length(vec) FROM l_chunks WHERE died IS NULL ORDER BY 1")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let model = db
        .query_row(
            "SELECT value FROM l_project_metadata WHERE key = 'embedding_model' AND died IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    (widths, model)
}

#[test]
fn switching_models_never_mixes_their_embeddings() {
    let dir = std::env::temp_dir().join(format!("rem-graph-model-switch-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let (potion, blink) = (dir.join("potion"), dir.join("blink"));
    write_model(&potion);
    write_blink_model(&blink);
    let project = dir.join("project");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("a.ts"), "export function foo() {}\n").unwrap();
    fs::write(project.join("b.ts"), "export function bar() {}\n").unwrap();
    let p = project.to_str().unwrap();
    let widths = |a: i64, b: i64| vec![("a.ts".to_string(), a), ("b.ts".to_string(), b)];

    cli(&potion, &["init", p]);
    assert_eq!(
        stored(&project),
        (widths(1024, 1024), "potion-code-16M-v2".into())
    );
    assert_eq!(semantic_status(&potion, p)["reason"], Value::Null);

    // The add-on is installed over an index potion embedded.
    let status = semantic_status(&blink, p);
    assert_eq!(status["model"], Value::Bool(false), "{status}");
    assert!(
        status["reason"]
            .as_str()
            .unwrap()
            .contains("rem-graph index"),
        "{status}"
    );
    let (_, log) = cli(&blink, &["semantic", "foo", "-p", p]);
    assert!(log.contains("BM25 alone"), "{log}");
    fs::write(project.join("b.ts"), "export function foobar() {}\n").unwrap();
    cli(&blink, &["sync", p]);
    assert_eq!(
        stored(&project),
        (widths(1024, 0), "potion-code-16M-v2".into()),
        "the changed file is chunked without a Blink vector"
    );

    // Back on potion, the next sync embeds what was left without a vector.
    cli(&potion, &["sync", p]);
    assert_eq!(stored(&project).0, widths(1024, 1024));

    cli(&blink, &["index", p]);
    assert_eq!(
        stored(&project),
        (widths(1024, 1024), "blink-code-16M".into())
    );
    assert_eq!(semantic_status(&blink, p)["reason"], Value::Null);

    fs::remove_dir_all(&dir).unwrap();
}
