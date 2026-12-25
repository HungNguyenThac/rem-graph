//! The semantic pass: cut every file whose chunks are missing or stale into
//! Semble chunks and store them with their BM25 postings, each embedded when
//! a model is installed (BM25 alone searches them otherwise; the first pass
//! with a model embeds the chunks cut without one).
//!
//! It runs after the graph is committed, one transaction per file. A file that
//! cannot be read or stored keeps no chunks and is retried by the next pass;
//! the graph never depends on this pass succeeding. With `REM_GRAPH_SEMANTIC=0`
//! it does not run at all.
//!
//! Each file is parsed again here; the extraction's own tree is gone by now.
// ponytail: second tree-sitter parse per file (inside the measured +22% index
// cost); hand the extraction's trees to this pass if the index budget tightens.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use rayon::prelude::*;
use rem_graph_core::node_id::hash_content;
use rem_graph_core::source_file::{SourceText, read_source_file};
use rem_graph_core::types::FileRecord;
use rem_graph_embed::{Model, bm25, chunk};
use rem_graph_store::{ChunkRow, Store};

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

/// Whether semantic search is on: everything but `REM_GRAPH_SEMANTIC=0`. With
/// no model it runs on BM25 and Semble's ranking alone.
pub fn semantic_enabled() -> bool {
    std::env::var_os("REM_GRAPH_SEMANTIC").is_none_or(|v| v != "0")
}

/// The model directory semantic search would use, or why there is none
/// (`REM_GRAPH_SEMANTIC=0`, or no installed model). Cheap: nothing is loaded.
pub fn semantic_model_dir() -> Result<PathBuf, &'static str> {
    if std::env::var_os("REM_GRAPH_SEMANTIC").is_some_and(|v| v == "0") {
        return Err("disabled by REM_GRAPH_SEMANTIC=0");
    }
    rem_graph_embed::find_model_dir().ok_or("no model installed")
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

/// The model that made the index's embeddings, `None` while it holds none. An
/// index that records no model was embedded by potion.
pub fn embedded_by(store: &Store) -> rusqlite::Result<Option<String>> {
    if !store.has_embeddings()? {
        return Ok(None);
    }
    let recorded = store.embedding_model()?;
    Ok(Some(
        recorded.unwrap_or_else(|| rem_graph_embed::POTION.to_string()),
    ))
}

/// The loaded model, when its vectors can be compared with the index's: one
/// index holds one model's embeddings. `None` also when the installed model is
/// another one; BM25 searches until `rem-graph index` rebuilds with it.
pub fn index_model(store: &Store) -> Option<Arc<Model>> {
    let model = semantic_model()?;
    match embedded_by(store) {
        Ok(Some(by)) if by != model.id() => {
            tracing::warn!(
                index = %by,
                installed = model.id(),
                "semantic search on BM25 alone: run `rem-graph index` to embed with the installed model"
            );
            None
        }
        Ok(_) => Some(model),
        Err(error) => {
            tracing::warn!(%error, "semantic search on BM25 alone: cannot tell the index's model");
            None
        }
    }
}

/// [`index_model`] for a pass about to write embeddings: an index holding none
/// takes the installed model and records it first.
fn model_for_pass(store: &Store) -> Option<Arc<Model>> {
    let model = index_model(store)?;
    let record = || -> rusqlite::Result<()> {
        if embedded_by(store)?.is_none() && store.embedding_model()?.as_deref() != Some(model.id())
        {
            store.set_embedding_model(model.id())?;
        }
        Ok(())
    };
    match record() {
        Ok(()) => Some(model),
        Err(error) => {
            tracing::warn!(%error, "semantic pass: cannot record the model, not embedding");
            None
        }
    }
}

/// Embeds a chunk's text into a vector `.0` wide.
pub type Embed<'a> = (usize, &'a (dyn Fn(&str) -> Vec<f32> + Sync));

/// Run the pass, embedding with the installed model if there is one and the
/// index is its own or holds no embedding. Nothing with `REM_GRAPH_SEMANTIC=0`.
///
/// `wal_valve_bytes` is for a bulk index, whose connection does not
/// checkpoint on its own: the pass then folds the log back whenever it passes
/// that size. An incremental sync passes `None`: its writes are one
/// transaction, which cannot be checkpointed before it commits.
pub fn run_chunk_pass(
    store: &mut Store,
    project_root: &Path,
    max_file_size: u64,
    wal_valve_bytes: Option<u64>,
) -> ChunkPassOutcome {
    if !semantic_enabled() {
        return ChunkPassOutcome::default();
    }
    match model_for_pass(store) {
        // `max_length=None`, as Semble embeds chunks: only the tokenizer's own
        // truncation applies. A query's `Some(512)` would first cut the text to
        // 512 x median-token-length chars, dropping tokens from chunks that are
        // mostly whitespace.
        Some(model) => backfill_chunks(
            store,
            project_root,
            max_file_size,
            Some((rem_graph_embed::DIM, &|text| {
                model.encode(text, None).to_vec()
            })),
            wal_valve_bytes,
        ),
        None => backfill_chunks(store, project_root, max_file_size, None, wal_valve_bytes),
    }
}

/// Chunk, embed (`embed`, when given) and store every file that needs it.
/// Never fails: each file's error is logged and counted.
pub fn backfill_chunks(
    store: &mut Store,
    project_root: &Path,
    max_file_size: u64,
    embed: Option<Embed<'_>>,
    wal_valve_bytes: Option<u64>,
) -> ChunkPassOutcome {
    let mut outcome = ChunkPassOutcome::default();
    let files = match store.files_needing_chunks(embed.map(|(dim, _)| dim)) {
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
            .map(|file| file_chunks(file, project_root, max_file_size, embed))
            .collect();
        for (file, rows) in batch.iter().zip(computed) {
            write_file(store, file, rows, &mut outcome);
            // A failed write that took the sync's transaction with it: every
            // later write fails too, and the sync reports it when it ends.
            if store.sync_transaction_lost() {
                tracing::warn!("semantic pass stopped: the sync transaction was rolled back");
                return outcome;
            }
            // One transaction per file rewrites the postings index's pages
            // over and over: with autocheckpoint deferred the log outgrows
            // the database many times over unless it is folded back here.
            if let Some(threshold) = wal_valve_bytes
                && let Err(error) = store.checkpoint_wal_if_over(threshold)
            {
                tracing::warn!(%error, "semantic pass: cannot fold the write-ahead log");
            }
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
    embed: Option<Embed<'_>>,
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
    let tree = rem_graph_extract::lang::spec_for_language(file.language).and_then(|spec| {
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
                    vec: embed.map_or_else(Vec::new, |(_, encode)| encode(content)),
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

    use rem_graph_core::types::Language;

    use super::*;

    struct Project {
        root: PathBuf,
        store: Store,
    }

    impl Project {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "rem-graph-chunk-pass-{name}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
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
            backfill_chunks(
                &mut self.store,
                &self.root,
                1 << 20,
                Some((1, &|t| vec![t.len() as f32])),
                None,
            )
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

    /// Without a model a file still gets its chunks and BM25 terms, with no
    /// vector; the first pass with a model embeds them, and then rests.
    #[test]
    fn without_a_model_chunks_keep_their_terms_and_a_model_embeds_them_later() {
        let mut p = Project::new("no-model");
        p.index("lib.rs", Language::Rust, RUST);
        let outcome = backfill_chunks(&mut p.store, &p.root, 1 << 20, None, None);
        assert_eq!(outcome.chunked, 1);
        let bytes = p.rows("SELECT file_path, length(vec) FROM chunks");
        assert_eq!(bytes, [("lib.rs".to_string(), 0)]);
        let terms = p.rows("SELECT term, tf FROM chunk_terms ORDER BY term");
        assert!(terms.contains(&("alpha".to_string(), 2)), "{terms:?}");
        assert_eq!(
            backfill_chunks(&mut p.store, &p.root, 1 << 20, None, None),
            ChunkPassOutcome::default()
        );
        assert_eq!(
            p.pass().chunked,
            1,
            "a model embeds what was cut without one"
        );
        let bytes = p.rows("SELECT file_path, length(vec) FROM chunks");
        assert_eq!(bytes, [("lib.rs".to_string(), 4)]);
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

    /// A bulk index defers WAL autocheckpointing, so the pass must fold the
    /// log itself: left alone it holds every file's transaction.
    #[test]
    fn a_bulk_pass_folds_the_deferred_write_ahead_log() {
        let wal_after = |name: &str, valve: Option<u64>| {
            let mut p = Project::new(name);
            p.index("a.rs", Language::Rust, RUST);
            p.index("b.rs", Language::Rust, RUST);
            p.store.set_bulk_index_pragmas().unwrap();
            let outcome = backfill_chunks(&mut p.store, &p.root, 1 << 20, None, valve);
            assert_eq!(outcome.chunked, 2);
            assert_eq!(p.store.chunked_file_count().unwrap(), 2);
            p.store.wal_size_bytes().unwrap()
        };
        assert!(wal_after("wal-unbounded", None) > 0);
        assert_eq!(wal_after("wal-valve", Some(0)), 0);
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
