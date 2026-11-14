//! Every way an index is built or brought current ends with the semantic chunk
//! pass: `init` (full index), `sync` (cold incremental), the watcher's
//! changed-paths sync, and the migration a sync escalates to on an outdated
//! index. Each step changes something the pass must redo, so dropping the pass
//! from any one of them leaves a file unchunked and fails the step. It also
//! pins two properties of the model wiring: chunks are embedded the way Semble
//! embeds them (`max_length=None`), and a process that started without a model
//! uses one installed later.
//!
//! The model is a tiny synthetic one (four tokens) in `SEMGRAPH_MODEL_PATH`:
//! the pass only needs a model that loads, not a real one.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use semgraph_core::IndexPaths;
use semgraph_store::{CURRENT_EXTRACTION_VERSION, CURRENT_STORAGE_PROTOCOL, checksum_hex};
use serde_json::{Value, json};

const DIM: usize = 256;
const VOCAB: [&str; 4] = ["[PAD]", "[UNK]", "foo", "##bar"];

fn mini_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("semgraph-cli is under crates/")
        .join("crates/semgraph-bench/fixtures/mini")
}

fn copy_tree(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to);
        } else {
            fs::copy(&from, &to).unwrap();
        }
    }
}

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "semgraph-semantic-chunks-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A model `Model::load` accepts: the tokenizer layout potion-code-16M-v2
/// ships, with every embedding row set to the same finite f16.
fn write_model(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    let vocab: serde_json::Map<String, Value> = VOCAB
        .iter()
        .enumerate()
        .map(|(i, t)| (t.to_string(), json!(i)))
        .collect();
    let tokenizer = json!({
        "normalizer": {"type": "BertNormalizer", "clean_text": true, "handle_chinese_chars": true,
                       "strip_accents": null, "lowercase": true},
        "pre_tokenizer": {"type": "BertPreTokenizer"},
        "model": {"type": "WordPiece", "unk_token": "[UNK]", "continuing_subword_prefix": "##",
                  "max_input_chars_per_word": 100, "vocab": vocab},
        "added_tokens": [
            {"id": 0, "content": "[PAD]", "single_word": true, "lstrip": true, "rstrip": true,
             "normalized": true, "special": true},
            {"id": 1, "content": "[UNK]", "single_word": false, "lstrip": false, "rstrip": false,
             "normalized": false, "special": true}
        ],
        "truncation": {"direction": "Right", "max_length": 512, "strategy": "LongestFirst", "stride": 0}
    });
    let data_len = VOCAB.len() * DIM * 2;
    let header = json!({"embeddings": {"dtype": "F16", "shape": [VOCAB.len(), DIM],
                                       "data_offsets": [0, data_len]}})
    .to_string()
    .into_bytes();
    let mut safetensors = (header.len() as u64).to_le_bytes().to_vec();
    safetensors.extend(header);
    safetensors.extend(std::iter::repeat_n(0x3c, data_len));
    fs::write(dir.join("tokenizer.json"), tokenizer.to_string()).unwrap();
    fs::write(dir.join("model.safetensors"), safetensors).unwrap();
    fs::write(dir.join("config.json"), r#"{"normalize": true}"#).unwrap();
}

/// Run the binary; it inherits this process's model environment.
fn cli(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_semgraph"))
        .args(args)
        .env("SEMGRAPH_NO_DAEMON", "1")
        .env("SEMGRAPH_NO_WATCH", "1")
        .output()
        .expect("run semgraph binary");
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn assert_every_file_chunked(project: &Path, after: &str) {
    let status = cli(&["status", "--json", project.to_str().unwrap()]);
    let v: Value = serde_json::from_str(status.trim()).unwrap();
    let semantic = &v["index"]["semantic"];
    assert_eq!(semantic["enabled"], Value::Bool(true), "after {after}: {v}");
    assert_eq!(semantic["reason"], Value::Null, "after {after}: {v}");
    assert!(
        semantic["files"].as_i64().unwrap() >= 3,
        "after {after}: {v}"
    );
    assert_eq!(
        semantic["chunkedFiles"], semantic["files"],
        "after {after}, every file must have current chunks: {v}"
    );
}

fn append(project: &Path, file: &str, line: &str) {
    let path = project.join(file);
    let mut text = fs::read_to_string(&path).unwrap();
    text.push_str(line);
    fs::write(path, text).unwrap();
}

#[test]
fn every_index_and_sync_path_leaves_every_file_chunked() {
    let dir = TestDir::new();
    let model = dir.0.join("model");
    // SAFETY: the only test in this binary, and no other thread is running yet;
    // the in-process watcher sync below reads the same variables. The empty hub
    // keeps a Hugging Face copy on this machine from standing in for the model.
    unsafe {
        std::env::set_var("SEMGRAPH_MODEL_PATH", &model);
        std::env::set_var("HF_HUB_CACHE", dir.0.join("empty-hub"));
        std::env::remove_var("SEMGRAPH_SEMANTIC");
    }
    // A long-running process (the daemon) that found no model picks one up
    // once it is installed, without a restart.
    assert!(semgraph_watch::chunks::semantic_model().is_none());
    write_model(&model);
    assert!(semgraph_watch::chunks::semantic_model().is_some());
    let project = dir.0.join("mini");
    copy_tree(&mini_fixture(), &project);
    let p = project.to_str().unwrap();
    // One comment, so one chunk, whose only real token sits past 512 x the
    // model's median token length (5) chars. Semble embeds chunks with
    // `max_length=None`, which keeps it; a query-style `Some(512)` cuts the
    // text there first and leaves an all-zero vector.
    let past_cut = format!("// {}foo\n", " ".repeat(3000));
    fs::write(project.join("src/long.ts"), past_cut).unwrap();

    // Full index.
    cli(&["init", p]);
    assert_every_file_chunked(&project, "init");
    let db = IndexPaths::resolve(&project, None).unwrap().current_db();
    let vec: Vec<u8> = rusqlite::Connection::open(&db)
        .unwrap()
        .query_row(
            "SELECT vec FROM chunks WHERE file_path = 'src/long.ts'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(
        vec.iter().any(|&b| b != 0),
        "the chunk's token past the query cut must be embedded"
    );

    // Cold incremental sync: the edited file's chunks are stale until the pass.
    append(&project, "src/math.ts", "export const sync = 1;\n");
    cli(&["sync", p]);
    assert_every_file_chunked(&project, "sync");

    // The watcher's changed-paths sync.
    append(&project, "tools/greeter.py", "WATCHED = 1\n");
    let paths = IndexPaths::resolve(&project, None).unwrap();
    semgraph_watch::sync_changed_paths(&project, paths.current_db(), ["tools/greeter.py"])
        .expect("watcher sync");
    assert_every_file_chunked(&project, "watcher sync");

    // A sync on an index built by an older extraction migrates it from scratch.
    let (sequence, extraction, phase) = (100, CURRENT_EXTRACTION_VERSION - 1, "current");
    let identity = paths.project_identity();
    let checksum = checksum_hex(
        sequence,
        CURRENT_STORAGE_PROTOCOL,
        extraction,
        phase,
        identity,
    );
    let [slot0, slot1] = paths.state_slots();
    fs::write(
        &slot0,
        format!(
            "{{\"sequence\":{sequence},\"storageProtocol\":{CURRENT_STORAGE_PROTOCOL},\
             \"extractionVersion\":{extraction},\"phase\":\"{phase}\",\
             \"projectIdentity\":\"{identity}\",\"checksum\":\"{checksum}\"}}\n"
        ),
    )
    .unwrap();
    let _ = fs::remove_file(&slot1);
    let report = cli(&["sync", p]);
    assert!(
        report.contains("0 skipped"),
        "a migration, not a sync: {report}"
    );
    assert_every_file_chunked(&project, "migration");
}
