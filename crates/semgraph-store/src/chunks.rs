//! Semantic-search rows: Semble-style chunks of each file, one embedding per
//! chunk, and the BM25 postings of the chunk's enriched text.
//!
//! These tables are not part of the graph schema. They are created on the
//! first write, so a database no semantic pass has touched has exactly the
//! graph schema (and the `reference/golden` artifacts never see them).
//! Every row hangs off `files(path)` with `ON DELETE CASCADE`, so deleting a
//! file record drops its chunks. A changed file keeps its old chunks until the
//! next pass sees `chunk_files.content_hash` differ from `files.content_hash`
//! and replaces them; readers must treat such a file's chunks as stale.

use rusqlite::{OptionalExtension, params};
use semgraph_core::types::FileRecord;

use crate::connection::Store;
use crate::queries::row_to_file;

// ponytail: f32 vectors and one text row per (chunk, term) cost +47% DB on
// semgraph's own source (135 -> 198 MB); f16 vectors and interned term ids
// are the upgrade if size matters.
const CHUNK_TABLES: &str = r#"
CREATE TABLE IF NOT EXISTS chunk_files (
    path TEXT PRIMARY KEY REFERENCES files(path) ON DELETE CASCADE,
    content_hash TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS chunks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_path TEXT NOT NULL REFERENCES chunk_files(path) ON DELETE CASCADE,
    start_line INTEGER NOT NULL,
    end_line INTEGER NOT NULL,
    token_count INTEGER NOT NULL,
    vec BLOB NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_chunks_file_path ON chunks(file_path);
CREATE TABLE IF NOT EXISTS chunk_terms (
    chunk_id INTEGER NOT NULL REFERENCES chunks(id) ON DELETE CASCADE,
    term TEXT NOT NULL,
    tf INTEGER NOT NULL,
    PRIMARY KEY (chunk_id, term)
) WITHOUT ROWID;
"#;

/// One chunk ready to store: its 1-based inclusive lines, its embedding, and
/// the term frequencies of its BM25 text with that text's token count.
#[derive(Debug, Clone, PartialEq)]
pub struct ChunkRow {
    pub start_line: usize,
    pub end_line: usize,
    pub vec: Vec<f32>,
    pub token_count: usize,
    pub terms: Vec<(String, u32)>,
}

impl Store {
    fn has_chunk_tables(&self) -> rusqlite::Result<bool> {
        self.conn
            .query_row(
                "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'chunk_files'",
                [],
                |_| Ok(()),
            )
            .optional()
            .map(|row| row.is_some())
    }

    /// Replace `path`'s chunks with `chunks`, cut from content hashing to
    /// `content_hash`, in one transaction. Fails (writing nothing) when `path`
    /// has no file record.
    pub fn replace_file_chunks(
        &mut self,
        path: &str,
        content_hash: &str,
        chunks: &[ChunkRow],
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute_batch(CHUNK_TABLES)?;
        tx.execute("DELETE FROM chunk_files WHERE path = ?", [path])?;
        tx.execute(
            "INSERT INTO chunk_files (path, content_hash) VALUES (?, ?)",
            params![path, content_hash],
        )?;
        {
            let mut chunk = tx.prepare(
                "INSERT INTO chunks (file_path, start_line, end_line, token_count, vec)
                 VALUES (?, ?, ?, ?, ?)",
            )?;
            let mut term =
                tx.prepare("INSERT INTO chunk_terms (chunk_id, term, tf) VALUES (?, ?, ?)")?;
            for c in chunks {
                let vec: Vec<u8> = c.vec.iter().flat_map(|x| x.to_le_bytes()).collect();
                let id = chunk.insert(params![
                    path,
                    c.start_line as i64,
                    c.end_line as i64,
                    c.token_count as i64,
                    vec
                ])?;
                for (t, tf) in &c.terms {
                    term.execute(params![id, t, tf])?;
                }
            }
        }
        tx.commit()
    }

    /// The records of files whose chunks are missing or were cut from other
    /// content, ordered by path.
    pub fn files_needing_chunks(&self) -> rusqlite::Result<Vec<FileRecord>> {
        let sql = if self.has_chunk_tables()? {
            "SELECT f.* FROM files f
             LEFT JOIN chunk_files c ON c.path = f.path
             WHERE c.content_hash IS NOT f.content_hash ORDER BY f.path"
        } else {
            "SELECT * FROM files ORDER BY path"
        };
        let mut stmt = self.conn.prepare(sql)?;
        stmt.query_map([], row_to_file)?.collect()
    }

    /// `(files with current chunks, files)`: how much of the index semantic
    /// search covers.
    pub fn chunk_coverage(&self) -> rusqlite::Result<(i64, i64)> {
        let total = self
            .conn
            .query_row("SELECT COUNT(*) FROM files", [], |row| row.get(0))?;
        if !self.has_chunk_tables()? {
            return Ok((0, total));
        }
        let covered = self.conn.query_row(
            "SELECT COUNT(*) FROM chunk_files c JOIN files f
             ON f.path = c.path AND f.content_hash = c.content_hash",
            [],
            |row| row.get(0),
        )?;
        Ok((covered, total))
    }
}

#[cfg(test)]
mod tests {
    use semgraph_core::types::Language;

    use super::*;

    fn store(name: &str) -> Store {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "semgraph-chunks-{name}-{}-{:?}.db",
            std::process::id(),
            std::time::SystemTime::now()
        ));
        Store::open(&path).expect("open temp store")
    }

    fn file(path: &str, hash: &str) -> FileRecord {
        FileRecord {
            path: path.to_string(),
            content_hash: hash.to_string(),
            language: Language::Rust,
            size: 1,
            modified_at: 1,
            indexed_at: 1,
            node_count: 0,
            errors: vec![],
            generated: false,
        }
    }

    fn chunk(line: usize) -> ChunkRow {
        ChunkRow {
            start_line: line,
            end_line: line + 1,
            vec: vec![0.5, -1.0],
            token_count: 3,
            terms: vec![("foo".into(), 2), ("bar".into(), 1)],
        }
    }

    fn needing(store: &Store) -> Vec<String> {
        let files = store.files_needing_chunks().unwrap();
        files.into_iter().map(|f| f.path).collect()
    }

    fn count(store: &Store, table: &str) -> i64 {
        store
            .connection()
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn untouched_index_has_no_chunk_tables_and_needs_every_file() {
        let store = store("untouched");
        store.upsert_file(&file("b.rs", "h2")).unwrap();
        store.upsert_file(&file("a.rs", "h1")).unwrap();
        assert!(!store.has_chunk_tables().unwrap());
        assert_eq!(needing(&store), ["a.rs", "b.rs"]);
        assert_eq!(store.chunk_coverage().unwrap(), (0, 2));
    }

    #[test]
    fn replace_stores_rows_and_a_changed_hash_needs_the_file_again() {
        let mut store = store("replace");
        store.upsert_file(&file("a.rs", "h1")).unwrap();
        store.upsert_file(&file("b.rs", "h1")).unwrap();
        store
            .replace_file_chunks("a.rs", "h1", &[chunk(1), chunk(5)])
            .unwrap();
        assert_eq!(needing(&store), ["b.rs"]);
        assert_eq!(store.chunk_coverage().unwrap(), (1, 2));
        let vec: Vec<u8> = store
            .connection()
            .query_row("SELECT vec FROM chunks WHERE start_line = 5", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            vec,
            [0.5f32, -1.0]
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect::<Vec<_>>()
        );
        assert_eq!(count(&store, "chunk_terms"), 4);

        // The file changes: its chunks are stale until replaced, and a
        // replacement drops the old rows instead of adding to them.
        store.upsert_file(&file("a.rs", "h2")).unwrap();
        assert_eq!(store.chunk_coverage().unwrap(), (0, 2));
        assert_eq!(store.files_needing_chunks().unwrap().len(), 2);
        store
            .replace_file_chunks("a.rs", "h2", &[chunk(1)])
            .unwrap();
        assert_eq!(count(&store, "chunks"), 1);
        assert_eq!(count(&store, "chunk_terms"), 2);
    }

    #[test]
    fn deleting_the_file_record_cascades_to_every_chunk_row() {
        let mut store = store("cascade");
        store.upsert_file(&file("a.rs", "h1")).unwrap();
        store
            .replace_file_chunks("a.rs", "h1", &[chunk(1)])
            .unwrap();
        store.delete_file_record("a.rs").unwrap();
        for table in ["chunk_files", "chunks", "chunk_terms"] {
            assert_eq!(count(&store, table), 0, "{table}");
        }
    }

    #[test]
    fn a_file_without_a_record_writes_nothing() {
        let mut store = store("orphan");
        assert!(
            store
                .replace_file_chunks("gone.rs", "h", &[chunk(1)])
                .is_err()
        );
        assert!(!store.has_chunk_tables().unwrap());
    }
}
