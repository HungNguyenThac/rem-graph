//! A tiny model `Model::load` accepts, for tests that need semantic search on
//! without the real 32 MB model. Point `REM_GRAPH_MODEL_PATH` at the directory.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

const DIM: usize = 256;
const VOCAB: [&str; 4] = ["[PAD]", "[UNK]", "foo", "##bar"];

/// A model `Model::load` accepts: the tokenizer layout potion-code-16M-v2
/// ships, with every embedding row set to the same finite f16.
pub fn write_model(dir: &Path) {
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
