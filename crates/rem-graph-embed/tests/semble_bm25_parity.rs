//! Parity with Semble's sparse channel (design D16): identical identifier
//! tokens and enrichment, BM25 scores within float32 accumulation error (Semble
//! sums into a float32 array). Fixture: `tools/gen_semble_bm25_parity.py`.
//! `tokenize` adds hyphenated code terms Semble lacks (`code_tokens`), so the
//! parity is pinned on `identifier_tokens`.

use rem_graph_embed::bm25::{Bm25, enrich_for_bm25, identifier_tokens as tokenize};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/semble_bm25_parity.json")).unwrap()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn tokens_match_semble() {
    for case in fixture()["tokens"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        assert_eq!(tokenize(text), strings(&case["tokens"]), "{text:?}");
    }
}

#[test]
fn enrichment_matches_semble() {
    for case in fixture()["enrich"].as_array().unwrap() {
        let path = case["path"].as_str().unwrap();
        assert_eq!(
            enrich_for_bm25("body", path),
            case["out"].as_str().unwrap(),
            "{path:?}"
        );
    }
}

#[test]
fn scores_match_semble() {
    let f = fixture();
    let mut index = Bm25::default();
    for c in f["chunks"].as_array().unwrap() {
        let enriched = enrich_for_bm25(c["content"].as_str().unwrap(), c["path"].as_str().unwrap());
        index.add(&tokenize(&enriched));
    }
    let mut nonzero = 0;
    for q in f["queries"].as_array().unwrap() {
        let query = q["query"].as_str().unwrap();
        let got = index.scores(&tokenize(query));
        let want: Vec<f64> = q["scores"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect();
        assert_eq!(got.len(), want.len());
        for (i, (g, w)) in got.iter().zip(&want).enumerate() {
            assert!(
                (g - w).abs() <= 1e-5 * w.abs().max(1.0),
                "{query:?} chunk {i}: {g} vs {w}"
            );
            nonzero += usize::from(*w != 0.0);
        }
    }
    assert!(
        nonzero > 10,
        "fixture exercises too few non-zero scores: {nonzero}"
    );
}
