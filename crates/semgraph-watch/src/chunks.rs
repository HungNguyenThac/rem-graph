//! The semantic pass: cut every file whose chunks are missing or stale into
//! Semble chunks, embed each, and store them with their BM25 postings.
//!
//! It runs after the graph is committed, one transaction per file. A file that
//! cannot be read or stored keeps no chunks and is retried by the next pass;
//! the graph never depends on this pass succeeding. Without a model (missing,
//! invalid, or `SEMGRAPH_SEMANTIC=0`) it does not run at all.
//!
//! Each file is parsed again here; the extraction's own tree is gone by now.
// ponytail: second tree-sitter parse per file (inside the measured +22% index
// cost); hand the extraction's trees to this pass if the index budget tightens.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use rayon::prelude::*;
use semgraph_core::node_id::hash_content;
use semgraph_core::source_file::{SourceText, read_source_file};
use semgraph_core::types::FileRecord;
use semgraph_embed::{Model, bm25, chunk};
use semgraph_store::{ChunkRow, Store};

/// What one pass did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ChunkPassOutcome {
    /// Files whose chunks were written (possibly none, for an empty file).
    pub chunked: usize,
    /// Files whose text no longer matches their record; the sync that indexes
    /// the change will bring them back.
    pub stale: usize,
    /// Files that could not be read or stored.
    pub failed: usize,
}

/// The model directory semantic search would use, or why it is off
/// (`SEMGRAPH_SEMANTIC=0`, or no installed model). Cheap: nothing is loaded.
pub fn semantic_model_dir() -> Result<PathBuf, &'static str> {
    if std::env::var_os("SEMGRAPH_SEMANTIC").is_some_and(|v| v == "0") {
        return Err("disabled by SEMGRAPH_SEMANTIC=0");
    }
    semgraph_embed::find_model_dir().ok_or("no model installed")
}

/// The loaded model, when semantic search is on. A successful load is kept for
/// the life of the process; a missing or broken model is looked for again on
/// the next call, so a long-running daemon picks up a model installed (or
/// repaired) after it started. A load failure is logged on every attempt.
pub fn semantic_model() -> Option<Arc<Model>> {
    static LOADED: Mutex<Option<(PathBuf, Arc<Model>)>> = Mutex::new(None);
    let dir = semantic_model_dir().ok()?;
    let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((loaded_dir, model)) = loaded.as_ref()
        && *loaded_dir == dir
    {
        return Some(Arc::clone(model));
    }
    match Model::load(&dir) {
        Ok(model) => {
            let model = Arc::new(model);
            *loaded = Some((dir, Arc::clone(&model)));
            Some(model)
        }
        Err(error) => {
            tracing::warn!(dir = %dir.display(), %error, "semantic search off: model failed to load");
            None
        }
    }
}

/// Run the pass with the installed model, if there is one.
pub fn backfill_chunks_with_model(
    store: &mut Store,
    project_root: &Path,
    max_file_size: u64,
) -> ChunkPassOutcome {
    match semantic_model() {
        // `max_length=None`, as Semble embeds chunks: only the tokenizer's own
        // truncation applies. A query's `Some(512)` would first cut the text to
        // 512 x median-token-length chars, dropping tokens from chunks that are
        // mostly whitespace.
        Some(model) => backfill_chunks(store, project_root, max_file_size, &|text| {
            model.encode(text, None).to_vec()
        }),
        None => ChunkPassOutcome::default(),
    }
}

/// Chunk, embed (`encode`) and store every file that needs it. Never fails:
/// each file's error is logged and counted.
pub fn backfill_chunks(
    store: &mut Store,
    project_root: &Path,
    max_file_size: u64,
    encode: &(dyn Fn(&str) -> Vec<f32> + Sync),
) -> ChunkPassOutcome {
    let mut outcome = ChunkPassOutcome::default();
    // An index whose chunk tables predate an index search reads on demand
    // gets it here, once; search still works without it, only slower.
    if let Err(error) = store.ensure_chunk_schema() {
        tracing::warn!(%error, "semantic pass: cannot update the chunk table layout");
    }
    let files = match store.files_needing_chunks() {
        Ok(files) => files,
        Err(error) => {
            tracing::warn!(%error, "semantic pass skipped: cannot list files");
            return outcome;
        }
    };
    // Chunking and embedding run in parallel, a batch of files at a time so
    // only one batch of vectors is held; writes stay on this connection.
    for batch in files.chunks(FILE_BATCH) {
        let computed: Vec<_> = batch
            .par_iter()
            .map(|file| file_chunks(file, project_root, max_file_size, encode))
            .collect();
        for (file, rows) in batch.iter().zip(computed) {
            write_file(store, file, rows, &mut outcome);
        }
    }
    outcome
}

const FILE_BATCH: usize = 256;

fn write_file(
    store: &mut Store,
    file: &FileRecord,
    rows: std::io::Result<Option<Vec<ChunkRow>>>,
    outcome: &mut ChunkPassOutcome,
) {
    let rows = match rows {
        Ok(Some(rows)) => rows,
        Ok(None) => {
            outcome.stale += 1;
            return;
        }
        Err(error) => {
            tracing::warn!(path = %file.path, %error, "semantic pass: cannot read file");
            outcome.failed += 1;
            return;
        }
    };
    match store.replace_file_chunks(&file.path, &file.content_hash, &rows) {
        Ok(()) => outcome.chunked += 1,
        Err(error) => {
            tracing::warn!(path = %file.path, %error, "semantic pass: cannot store chunks");
            outcome.failed += 1;
        }
    }
}

/// The file's chunk rows, or `None` when its content is not what its record
/// was indexed from. A file over the size limit, or one that is not source,
/// has no chunks.
fn file_chunks(
    file: &FileRecord,
    project_root: &Path,
    max_file_size: u64,
    encode: &(dyn Fn(&str) -> Vec<f32> + Sync),
) -> std::io::Result<Option<Vec<ChunkRow>>> {
    let (_, source) = read_source_file(&project_root.join(&file.path), &file.path, max_file_size)?;
    if source
        .hash_input()
        .is_some_and(|input| hash_content(&input) != file.content_hash)
    {
        return Ok(None);
    }
    let SourceText::Text(text) = source else {
        return Ok(Some(Vec::new()));
    };
    let tree = semgraph_extract::lang::spec_for_language(file.language).and_then(|spec| {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&spec.tree_sitter_language_for_source(&text))
            .ok()?;
        parser.parse(&text, None)
    });
    let spans = chunk::chunk_source(&text, tree.as_ref().map(|t| t.root_node()));
    Ok(Some(
        spans
            .iter()
            .map(|span| {
                let content = &text[span.start..span.end];
                let tokens = bm25::tokenize(&bm25::enrich_for_bm25(content, &file.path));
                let mut tf: HashMap<String, u32> = HashMap::new();
                for t in &tokens {
                    *tf.entry(t.clone()).or_default() += 1;
                }
                ChunkRow {
                    start_line: span.start_line,
                    end_line: span.end_line,
                    vec: encode(content),
                    token_count: tokens.len(),
                    terms: tf.into_iter().collect(),
                }
            })
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use semgraph_core::types::Language;

    use super::*;

    struct Project {
        root: PathBuf,
        store: Store,
    }

    impl Project {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "semgraph-chunk-pass-{name}-{}-{:?}",
                std::process::id(),
                std::time::SystemTime::now()
            ));
            fs::create_dir_all(&root).unwrap();
            let store = Store::open(&root.join("index.db")).unwrap();
            Self { root, store }
        }

        /// Write `text` and record it as indexed.
        fn index(&self, path: &str, language: Language, text: &str) {
            fs::write(self.root.join(path), text).unwrap();
            self.store
                .upsert_file(&FileRecord {
                    path: path.into(),
                    content_hash: hash_content(text),
                    language,
                    size: text.len() as i64,
                    modified_at: 1,
                    indexed_at: 1,
                    node_count: 0,
                    errors: vec![],
                    generated: false,
                })
                .unwrap();
        }

        fn pass(&mut self) -> ChunkPassOutcome {
            backfill_chunks(&mut self.store, &self.root, 1 << 20, &|t| {
                vec![t.len() as f32]
            })
        }

        fn rows(&self, sql: &str) -> Vec<(String, i64)> {
            let mut stmt = self.store.connection().prepare(sql).unwrap();
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        }
    }

    const RUST: &str =
        "fn alpha() -> u32 {\n    1\n}\n\nfn beta_gamma() -> u32 {\n    alpha() + 2\n}\n";

    #[test]
    fn stores_tree_chunks_with_vectors_and_enriched_terms() {
        let mut p = Project::new("store");
        p.index("lib.rs", Language::Rust, RUST);
        p.index("empty.rs", Language::Rust, "  \n");
        assert_eq!(
            p.pass(),
            ChunkPassOutcome {
                chunked: 2,
                ..Default::default()
            }
        );
        // One merged chunk (the file is under 750 bytes) covering every line.
        let chunks = p.rows("SELECT file_path, end_line FROM chunks");
        assert_eq!(chunks, [("lib.rs".to_string(), 7)]);
        let vec: Vec<u8> = p
            .store
            .connection()
            .query_row("SELECT vec FROM chunks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(vec, (RUST.trim_end().len() as f32).to_le_bytes());
        // Identifier pieces, plus the stem twice from the path enrichment.
        let terms = p.rows("SELECT term, tf FROM chunk_terms ORDER BY term");
        assert!(terms.contains(&("lib".to_string(), 2)), "{terms:?}");
        assert!(terms.contains(&("beta_gamma".to_string(), 1)), "{terms:?}");
        assert!(terms.contains(&("gamma".to_string(), 1)), "{terms:?}");
        assert!(terms.contains(&("alpha".to_string(), 2)), "{terms:?}");
        // Nothing left to do.
        assert_eq!(p.pass(), ChunkPassOutcome::default());
    }

    #[test]
    fn a_failing_file_loses_only_its_chunks_and_is_retried() {
        let mut p = Project::new("isolate");
        p.index("a.rs", Language::Rust, RUST);
        p.index("b.rs", Language::Rust, RUST);
        fs::remove_file(p.root.join("a.rs")).unwrap();
        let outcome = p.pass();
        assert_eq!((outcome.chunked, outcome.failed), (1, 1));
        assert_eq!(p.store.chunked_file_count().unwrap(), 1);
        // The file comes back: the next pass picks up exactly that one.
        fs::write(p.root.join("a.rs"), RUST).unwrap();
        assert_eq!(p.pass().chunked, 1);
        assert_eq!(p.store.chunked_file_count().unwrap(), 2);
    }

    #[test]
    fn content_edited_since_indexing_is_not_chunked() {
        let mut p = Project::new("stale");
        p.index("a.rs", Language::Rust, RUST);
        fs::write(p.root.join("a.rs"), "fn changed() {}\n").unwrap();
        assert_eq!(p.pass().stale, 1);
        assert_eq!(p.store.chunked_file_count().unwrap(), 0);
    }

    #[test]
    fn a_language_without_a_grammar_is_chunked_by_line() {
        let mut p = Project::new("lines");
        p.index("notes.txt", Language::Unknown, "one\ntwo\nthree\n");
        assert_eq!(p.pass().chunked, 1);
        assert_eq!(
            p.rows("SELECT file_path, start_line FROM chunks"),
            [("notes.txt".to_string(), 1)]
        );
    }
}
