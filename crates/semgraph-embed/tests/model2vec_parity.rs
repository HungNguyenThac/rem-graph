//! Parity with Python model2vec (design item 2): token ids identical, vectors
//! within cosine 1e-4. Fixture: `tools/gen_model2vec_parity.py`.

mod common;

use semgraph_embed::{Model, QUERY_MAX_TOKENS};
use serde_json::Value;

#[test]
fn matches_python_model2vec() {
    let Some(dir) = common::real_model_dir() else {
        eprintln!("skip: potion-code-16M-v2 not in the Hugging Face cache");
        return;
    };
    let model = Model::load(&dir).unwrap();
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/model2vec_parity.json")).unwrap();
    let ids = |v: &Value| -> Vec<u32> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_u64().unwrap() as u32)
            .collect()
    };
    let mut failures = Vec::new();
    for case in fixture["cases"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        let short: String = text.chars().take(40).collect();
        if model.tokenize(text, None) != ids(&case["ids"]) {
            failures.push(format!("ids differ: {short:?}"));
        }
        if model.tokenize(text, Some(QUERY_MAX_TOKENS)) != ids(&case["query_ids"]) {
            failures.push(format!("query ids differ: {short:?}"));
        }
        let want: Vec<f32> = case["vec"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap() as f32)
            .collect();
        let got = model.encode(text, None);
        if want.iter().all(|&x| x == 0.0) {
            if got.iter().any(|&x| x != 0.0) {
                failures.push(format!("expected zero vector: {short:?}"));
            }
            continue;
        }
        let cos: f32 = got.iter().zip(&want).map(|(a, b)| a * b).sum();
        if (1.0 - cos).abs() >= 1e-4 {
            failures.push(format!("cosine {cos}: {short:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
