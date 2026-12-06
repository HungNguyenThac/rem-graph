//! Parity with Semble's chunker (design D16): same chunk text and line range
//! for tree-sitter and line chunking. Fixture: `tools/gen_semble_chunk_parity.py`.

use rem_graph_embed::chunk::chunk_source;
use serde_json::Value;
use tree_sitter::{Language, Parser};

fn grammar(name: &str) -> Language {
    match name {
        "python" => tree_sitter_python::LANGUAGE.into(),
        "rust" => tree_sitter_rust::LANGUAGE.into(),
        "go" => tree_sitter_go::LANGUAGE.into(),
        "javascript" => tree_sitter_javascript::LANGUAGE.into(),
        other => panic!("no grammar for {other}"),
    }
}

#[test]
fn chunks_match_semble() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/semble_chunk_parity.json")).unwrap();
    let mut total = 0;
    for case in fixture["cases"].as_array().unwrap() {
        let path = case["path"].as_str().unwrap();
        let source = case["source"].as_str().unwrap();
        let tree = case["language"].as_str().map(|lang| {
            let mut parser = Parser::new();
            parser.set_language(&grammar(lang)).unwrap();
            parser.parse(source, None).unwrap()
        });
        let got: Vec<(&str, usize, usize)> =
            chunk_source(source, tree.as_ref().map(|t| t.root_node()))
                .iter()
                .map(|s| (&source[s.start..s.end], s.start_line, s.end_line))
                .collect();
        let want: Vec<(&str, usize, usize)> = case["chunks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                let c = c.as_array().unwrap();
                (
                    c[0].as_str().unwrap(),
                    c[1].as_u64().unwrap() as usize,
                    c[2].as_u64().unwrap() as usize,
                )
            })
            .collect();
        assert_eq!(got.len(), want.len(), "{path}: chunk count");
        for (i, (g, w)) in got.iter().zip(&want).enumerate() {
            assert_eq!(g, w, "{path}: chunk {i}");
        }
        total += want.len();
    }
    assert!(total > 50, "fixture holds too few chunks: {total}");
}
