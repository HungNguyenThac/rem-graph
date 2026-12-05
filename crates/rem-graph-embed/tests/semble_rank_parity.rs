//! Parity with Semble's ranking after retrieval (design D16): RRF mix with
//! alpha, file-coherence, path-keyword, definition and embedded-symbol
//! boosts, path penalties and file saturation. Same chunks, same order, same
//! scores. Fixture: `tools/gen_semble_rank_parity.py`.

use rem_graph_embed::search::{ChunkMeta, rank};
use serde_json::Value;

fn pairs(v: &Value) -> Vec<(usize, f64)> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_u64().unwrap() as usize, p[1].as_f64().unwrap()))
        .collect()
}

#[test]
fn ranking_matches_semble() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/semble_rank_parity.json")).unwrap();
    let raw = fixture["chunks"].as_array().unwrap();
    let chunks: Vec<ChunkMeta> = raw
        .iter()
        .map(|c| ChunkMeta {
            file_path: c["path"].as_str().unwrap().to_owned(),
            start_line: c["start"].as_u64().unwrap() as usize,
            end_line: c["end"].as_u64().unwrap() as usize,
        })
        .collect();
    let content = |i: usize| raw[i]["content"].as_str().map(str::to_owned);
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() >= 20);
    for case in cases {
        let query = case["query"].as_str().unwrap();
        let top_k = case["top_k"].as_u64().unwrap() as usize;
        let got = rank(
            &chunks,
            &pairs(&case["semantic"]),
            &pairs(&case["bm25"]),
            query,
            top_k,
            &content,
        );
        let want = pairs(&case["ranked"]);
        let ids = |v: &[(usize, f64)]| v.iter().map(|p| p.0).collect::<Vec<_>>();
        assert_eq!(ids(&got), ids(&want), "{query:?} top_k={top_k}");
        for ((_, g), (_, w)) in got.iter().zip(&want) {
            assert!((g - w).abs() < 1e-12, "{query:?}: score {g} vs {w}");
        }
    }
}
