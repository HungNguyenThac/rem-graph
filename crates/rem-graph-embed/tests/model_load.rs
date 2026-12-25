//! `Model::load` accepts the real potion-code-16M-v2 and rejects each kind of
//! broken model with a reason (design item 11: broken model → semantic off).

mod common;

use assert_fs::TempDir;
use rem_graph_embed::{DIM, Model, ModelError};
use serde_json::{Value, json};

const VOCAB: [&str; 4] = ["[PAD]", "[UNK]", "foo", "##bar"];

fn tokenizer() -> Value {
    let vocab: serde_json::Map<String, Value> = VOCAB
        .iter()
        .enumerate()
        .map(|(i, t)| (t.to_string(), json!(i)))
        .collect();
    json!({
        "normalizer": {"type": "BertNormalizer", "clean_text": true, "handle_chinese_chars": true,
                       "strip_accents": null, "lowercase": true},
        "pre_tokenizer": {"type": "BertPreTokenizer"},
        "model": {"type": "WordPiece", "unk_token": "[UNK]", "continuing_subword_prefix": "##",
                  "max_input_chars_per_word": 100, "vocab": vocab},
        // As potion-code-16M-v2 ships them.
        "added_tokens": [
            {"id": 0, "content": "[PAD]", "single_word": true, "lstrip": true, "rstrip": true,
             "normalized": true, "special": true},
            {"id": 1, "content": "[UNK]", "single_word": false, "lstrip": false, "rstrip": false,
             "normalized": false, "special": true}
        ],
        "truncation": {"direction": "Right", "max_length": 512, "strategy": "LongestFirst", "stride": 0}
    })
}

fn safetensors(header: &Value, data_len: usize) -> Vec<u8> {
    let h = header.to_string().into_bytes();
    let mut out = (h.len() as u64).to_le_bytes().to_vec();
    out.extend(h);
    out.extend(std::iter::repeat_n(0x3c, data_len)); // 0x3c3c: a finite f16
    out
}

fn good_header() -> Value {
    let n = VOCAB.len() * DIM * 2;
    json!({"embeddings": {"dtype": "F16", "shape": [VOCAB.len(), DIM], "data_offsets": [0, n]}})
}

fn write_model(tok: &Value, st: &[u8]) -> TempDir {
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.join("tokenizer.json"), tok.to_string()).unwrap();
    std::fs::write(dir.join("model.safetensors"), st).unwrap();
    std::fs::write(dir.join("config.json"), r#"{"normalize": true}"#).unwrap();
    dir
}

fn load_err(tok: &Value, st: &[u8]) -> String {
    let dir = write_model(tok, st);
    match Model::load(dir.path()) {
        Ok(_) => panic!("broken model loaded"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn real_model_loads() {
    let Some(dir) = common::real_model_dir() else {
        return;
    };
    assert_eq!(Model::load(&dir).unwrap().vocab_size(), 63_457);
}

#[test]
fn tiny_valid_fixture_loads() {
    let dir = write_model(
        &tokenizer(),
        &safetensors(&good_header(), VOCAB.len() * DIM * 2),
    );
    assert_eq!(Model::load(dir.path()).unwrap().vocab_size(), VOCAB.len());
}

#[test]
fn broken_header_length_exceeds_file() {
    let mut st = safetensors(&good_header(), VOCAB.len() * DIM * 2);
    st[..8].copy_from_slice(&(u64::MAX / 2).to_le_bytes());
    assert!(load_err(&tokenizer(), &st).contains("exceeds file size"));
}

#[test]
fn broken_header_json() {
    let mut st = safetensors(&good_header(), VOCAB.len() * DIM * 2);
    st[8] = b'#';
    assert!(load_err(&tokenizer(), &st).contains("not valid JSON"));
}

#[test]
fn broken_dtype() {
    let mut h = good_header();
    h["embeddings"]["dtype"] = json!("BF16");
    assert!(
        load_err(&tokenizer(), &safetensors(&h, VOCAB.len() * DIM * 2))
            .contains("dtype must be F16 or F32")
    );
}

/// The Blink add-on: an F32 table and added tokens all matched in raw text.
#[test]
fn blink_shaped_fixture_loads_under_its_own_id() {
    let mut tok = tokenizer();
    for flag in ["single_word", "lstrip", "rstrip", "normalized"] {
        tok["added_tokens"][0][flag] = json!(false);
    }
    let n = VOCAB.len() * DIM * 4;
    let h = json!({"embeddings": {"dtype": "F32", "shape": [VOCAB.len(), DIM], "data_offsets": [0, n]}});
    let dir = write_model(&tok, &safetensors(&h, n));
    let model = Model::load(dir.path()).unwrap();
    assert_eq!(model.id(), rem_graph_embed::BLINK);
    // [PAD] inside a word splits it; potion's only matches it as a word.
    assert_eq!(
        model
            .tokenize("x[PAD]x", None)
            .iter()
            .filter(|&&id| id == 0)
            .count(),
        1
    );
}

#[test]
fn broken_shape_vs_vocab() {
    let mut h = good_header();
    h["embeddings"]["shape"] = json!([VOCAB.len() + 1, DIM]);
    assert!(
        load_err(&tokenizer(), &safetensors(&h, VOCAB.len() * DIM * 2)).contains("does not match")
    );
}

#[test]
fn broken_data_truncated() {
    let st = safetensors(&good_header(), VOCAB.len() * DIM * 2 - 1);
    assert!(load_err(&tokenizer(), &st).contains("data_offsets"));
}

#[test]
fn broken_tokenizer_types() {
    let st = safetensors(&good_header(), VOCAB.len() * DIM * 2);
    for (ptr, val, msg) in [
        ("/normalizer/type", json!("NFC"), "BertNormalizer"),
        (
            "/normalizer/lowercase",
            json!(false),
            "unsupported BertNormalizer",
        ),
        (
            "/pre_tokenizer/type",
            json!("Whitespace"),
            "BertPreTokenizer",
        ),
        ("/model/type", json!("BPE"), "WordPiece"),
        ("/model/unk_token", json!("<unk>"), "not in vocab"),
        ("/model/vocab/foo", json!(0), "not a permutation"),
        ("/model/vocab/foo", json!(9), "not a permutation"),
        (
            "/added_tokens/1/single_word",
            json!(true),
            "unsupported added token",
        ),
        (
            "/added_tokens/1/lstrip",
            json!(true),
            "unsupported added token",
        ),
        (
            "/added_tokens/0/normalized",
            json!(false),
            "unsupported added token",
        ),
        (
            "/added_tokens/0/rstrip",
            json!(false),
            "unsupported added token",
        ),
        (
            "/added_tokens/0/content",
            json!("<mask>"),
            "unsupported added token",
        ),
        (
            "/truncation/direction",
            json!("Left"),
            "unsupported truncation",
        ),
    ] {
        let mut t = tokenizer();
        *t.pointer_mut(ptr).unwrap() = val;
        let err = load_err(&t, &st);
        assert!(err.contains(msg), "{ptr}: {err}");
    }
}

#[test]
fn missing_file_and_bad_json_name_the_file() {
    let dir = TempDir::new().unwrap();
    assert!(matches!(
        Model::load(dir.path()),
        Err(ModelError::Io {
            file: "tokenizer.json",
            ..
        })
    ));
    std::fs::write(dir.join("tokenizer.json"), "{").unwrap();
    assert!(matches!(
        Model::load(dir.path()),
        Err(ModelError::Json {
            file: "tokenizer.json",
            ..
        })
    ));
}

#[test]
fn broken_missing_embeddings_tensor() {
    let n = VOCAB.len() * DIM * 2;
    let h =
        json!({"vectors": {"dtype": "F16", "shape": [VOCAB.len(), DIM], "data_offsets": [0, n]}});
    assert!(load_err(&tokenizer(), &safetensors(&h, n)).contains("unsupported tensor"));
    let h = json!({"__metadata__": {"format": "pt"}});
    assert!(load_err(&tokenizer(), &safetensors(&h, n)).contains("no tensor named embeddings"));
}

/// model2vec applies optional `weights`/`mapping` tensors; the encoder does
/// not, so loading one must fail instead of silently encoding differently.
#[test]
fn broken_extra_weights_tensor() {
    let n = VOCAB.len() * DIM * 2;
    let mut h = good_header();
    h["weights"] = json!({"dtype": "F16", "shape": [VOCAB.len()], "data_offsets": [n, n + 8]});
    h["__metadata__"] = json!({"format": "pt"});
    assert!(
        load_err(&tokenizer(), &safetensors(&h, n + 8)).contains("unsupported tensor \"weights\"")
    );
}

#[test]
fn config_read_error_is_not_treated_as_missing() {
    let dir = write_model(
        &tokenizer(),
        &safetensors(&good_header(), VOCAB.len() * DIM * 2),
    );
    std::fs::remove_file(dir.join("config.json")).unwrap();
    assert!(
        Model::load(dir.path()).is_ok(),
        "missing config.json is allowed"
    );
    std::fs::create_dir(dir.join("config.json")).unwrap(); // unreadable as a file
    assert!(matches!(
        Model::load(dir.path()),
        Err(ModelError::Io {
            file: "config.json",
            ..
        })
    ));
}
