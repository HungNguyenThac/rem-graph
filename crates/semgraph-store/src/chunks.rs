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

/// What a chunk-index revision is made of (see [`Store::chunk_revision`]).
pub type ChunkRevision = (i64, i64, i64, i64);

/// A file whose chunks are fresh, with what identifies its chunk set: a pass
/// replaces a file's chunks with new ids, so equal `(content_hash, first_id,
/// last_id, chunks)` means the very same rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreshChunkFile {
    pub path: String,
    pub content_hash: String,
    pub first_id: i64,
    pub last_id: i64,
    pub chunks: i64,
}

/// Every fresh file, ordered by path, and the chunks of the ones the caller
/// did not recognize (ordered by path and line), from one snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct ChunkSnapshot {
    pub revision: ChunkRevision,
    pub files: Vec<FreshChunkFile>,
    pub chunks: Vec<StoredChunk>,
}

/// One stored chunk as search reads it back.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredChunk {
    pub file_path: String,
    pub start_line: usize,
    pub end_line: usize,
    pub token_count: usize,
    pub vec: Vec<f32>,
    pub terms: Vec<(String, u32)>,
}

fn read_chunk(row: &rusqlite::Row<'_>) -> rusqlite::Result<(i64, StoredChunk)> {
    let vec: Vec<u8> = row.get(5)?;
    Ok((
        row.get(0)?,
        StoredChunk {
            file_path: row.get(1)?,
            start_line: row.get::<_, i64>(2)? as usize,
            end_line: row.get::<_, i64>(3)? as usize,
            token_count: row.get::<_, i64>(4)? as usize,
            vec: vec
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect(),
            terms: Vec::new(),
        },
    ))
}

fn read_term(row: &rusqlite::Row<'_>) -> rusqlite::Result<(i64, String, u32)> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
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

    /// A marker that changes whenever the searchable chunks may have: chunk
    /// rows added or removed (ids only grow) or a file's content moving away
    /// from, or back to, the content its chunks were cut from. The last two
    /// parts are the number of fresh files and the sum of their `chunk_files`
    /// rowids, so one file going stale while another comes back in the same
    /// sync still moves it. `None` before any chunk was written.
    pub fn chunk_revision(&self) -> rusqlite::Result<Option<ChunkRevision>> {
        if !self.has_chunk_tables()? {
            return Ok(None);
        }
        let (count, max_id) = self.conn.query_row(
            "SELECT COUNT(*), COALESCE(MAX(id), 0) FROM chunks",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let (fresh, rowid_sum) = self.conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(c.rowid), 0) FROM chunk_files c JOIN files f
             ON f.path = c.path AND f.content_hash = c.content_hash",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok(Some((count, max_id, fresh, rowid_sum)))
    }

    /// The fresh files with what identifies their chunk set, and the chunks
    /// of every fresh file `known` does not recognize, read in one snapshot.
    /// A caller holding the chunks of the files it recognizes rebuilds the
    /// whole fresh set without reading them again. `None` before any chunk
    /// was written.
    pub fn fresh_chunk_update(
        &self,
        known: &dyn Fn(&FreshChunkFile) -> bool,
    ) -> rusqlite::Result<Option<ChunkSnapshot>> {
        if !self.has_chunk_tables()? {
            return Ok(None);
        }
        // A savepoint is a read transaction outside one and a no-op inside
        // one, so the manifest and the rows come from the same snapshot.
        self.conn.execute_batch("SAVEPOINT fresh_chunk_update")?;
        let result = (|| {
            let revision = self.chunk_revision()?.unwrap_or_default();
            let mut stmt = self.conn.prepare(
                "SELECT cf.path, cf.content_hash, MIN(c.id), MAX(c.id), COUNT(c.id)
                 FROM chunk_files cf
                 JOIN files f ON f.path = cf.path AND f.content_hash = cf.content_hash
                 LEFT JOIN chunks c ON c.file_path = cf.path
                 GROUP BY cf.path ORDER BY cf.path",
            )?;
            let files = stmt
                .query_map([], |row| {
                    Ok(FreshChunkFile {
                        path: row.get(0)?,
                        content_hash: row.get(1)?,
                        first_id: row.get::<_, Option<i64>>(2)?.unwrap_or(0),
                        last_id: row.get::<_, Option<i64>>(3)?.unwrap_or(0),
                        chunks: row.get(4)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let unknown: Vec<&str> = files
                .iter()
                .filter(|f| !known(f))
                .map(|f| f.path.as_str())
                .collect();
            let chunks = if unknown.len() == files.len() {
                self.fresh_chunks()?
            } else {
                self.chunks_of_files(&unknown)?
            };
            Ok(ChunkSnapshot {
                revision,
                files,
                chunks,
            })
        })();
        let _ = self.conn.execute_batch("RELEASE fresh_chunk_update");
        result.map(Some)
    }

    /// The chunks of `paths` with their terms, ordered by path and line.
    fn chunks_of_files(&self, paths: &[&str]) -> rusqlite::Result<Vec<StoredChunk>> {
        let mut paths = paths.to_vec();
        paths.sort_unstable();
        let mut chunks_stmt = self.conn.prepare(
            "SELECT id, file_path, start_line, end_line, token_count, vec
             FROM chunks WHERE file_path = ? ORDER BY start_line, id",
        )?;
        let mut terms_stmt = self.conn.prepare(
            "SELECT t.chunk_id, t.term, t.tf FROM chunk_terms t
             JOIN chunks c ON c.id = t.chunk_id WHERE c.file_path = ?",
        )?;
        let mut out = Vec::new();
        for path in paths {
            let mut ids = std::collections::HashMap::new();
            for row in chunks_stmt.query_map([path], read_chunk)? {
                let (id, chunk) = row?;
                ids.insert(id, out.len());
                out.push(chunk);
            }
            for row in terms_stmt.query_map([path], read_term)? {
                let (id, term, tf) = row?;
                if let Some(&i) = ids.get(&id) {
                    out[i].terms.push((term, tf));
                }
            }
        }
        Ok(out)
    }

    /// Every chunk cut from its file's current content, with its terms,
    /// ordered by path and line. Chunks of a changed file are left out until
    /// the next pass replaces them.
    pub fn fresh_chunks(&self) -> rusqlite::Result<Vec<StoredChunk>> {
        if !self.has_chunk_tables()? {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.file_path, c.start_line, c.end_line, c.token_count, c.vec
             FROM chunks c
             JOIN chunk_files cf ON cf.path = c.file_path
             JOIN files f ON f.path = cf.path AND f.content_hash = cf.content_hash
             ORDER BY c.file_path, c.start_line, c.id",
        )?;
        let mut ids = std::collections::HashMap::new();
        let mut out = Vec::new();
        for row in stmt.query_map([], read_chunk)? {
            let (id, chunk) = row?;
            ids.insert(id, out.len());
            out.push(chunk);
        }
        let mut terms = self
            .conn
            .prepare("SELECT chunk_id, term, tf FROM chunk_terms")?;
        for row in terms.query_map([], read_term)? {
            let (id, term, tf) = row?;
            if let Some(&i) = ids.get(&id) {
                out[i].terms.push((term, tf));
            }
        }
        Ok(out)
    }

    /// How many files have chunks cut from their current content: the part of
    /// the index semantic search covers.
    pub fn chunked_file_count(&self) -> rusqlite::Result<i64> {
        if !self.has_chunk_tables()? {
            return Ok(0);
        }
        self.conn.query_row(
            "SELECT COUNT(*) FROM chunk_files c JOIN files f
             ON f.path = c.path AND f.content_hash = c.content_hash",
            [],
            |row| row.get(0),
        )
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
        assert_eq!(store.chunked_file_count().unwrap(), 0);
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
        assert_eq!(store.chunked_file_count().unwrap(), 1);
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
        assert_eq!(store.chunked_file_count().unwrap(), 0);
        assert_eq!(store.files_needing_chunks().unwrap().len(), 2);
        store
            .replace_file_chunks("a.rs", "h2", &[chunk(1)])
            .unwrap();
        assert_eq!(count(&store, "chunks"), 1);
        assert_eq!(count(&store, "chunk_terms"), 2);
    }

    #[test]
    fn fresh_chunks_skip_stale_files_and_the_revision_moves_with_them() {
        let mut store = store("fresh");
        assert_eq!(store.chunk_revision().unwrap(), None);
        store.upsert_file(&file("a.rs", "h1")).unwrap();
        store.upsert_file(&file("b.rs", "h1")).unwrap();
        store
            .replace_file_chunks("b.rs", "h1", &[chunk(5), chunk(1)])
            .unwrap();
        store
            .replace_file_chunks("a.rs", "h1", &[chunk(3)])
            .unwrap();
        let fresh = store.fresh_chunks().unwrap();
        let lines: Vec<_> = fresh
            .iter()
            .map(|c| (c.file_path.as_str(), c.start_line))
            .collect();
        assert_eq!(lines, [("a.rs", 3), ("b.rs", 1), ("b.rs", 5)]);
        assert_eq!(fresh[0].vec, [0.5, -1.0]);
        let mut terms = fresh[0].terms.clone();
        terms.sort();
        assert_eq!(terms, [("bar".to_string(), 1), ("foo".to_string(), 2)]);

        let before = store.chunk_revision().unwrap();
        store.upsert_file(&file("a.rs", "h2")).unwrap();
        let stale = store.chunk_revision().unwrap();
        assert_ne!(stale, before, "a file going stale moves the revision");
        assert_eq!(store.fresh_chunks().unwrap().len(), 2);
        store
            .replace_file_chunks("a.rs", "h2", &[chunk(3)])
            .unwrap();
        let replaced = store.chunk_revision().unwrap();
        assert_ne!(replaced, before, "same count, but new ids");
        assert_ne!(replaced, stale);
    }

    #[test]
    fn one_file_going_stale_while_another_comes_back_moves_the_revision() {
        let mut store = store("swap");
        store.upsert_file(&file("a.rs", "h1")).unwrap();
        store.upsert_file(&file("b.rs", "h1")).unwrap();
        store
            .replace_file_chunks("a.rs", "h1", &[chunk(1)])
            .unwrap();
        store
            .replace_file_chunks("b.rs", "h1", &[chunk(1)])
            .unwrap();
        store.upsert_file(&file("a.rs", "h2")).unwrap();
        let only_b = store.chunk_revision().unwrap();
        // In one sync a.rs reverts to the content its chunks were cut from and
        // b.rs changes: as many fresh files and chunk rows as before.
        store.upsert_file(&file("a.rs", "h1")).unwrap();
        store.upsert_file(&file("b.rs", "h2")).unwrap();
        assert_ne!(store.chunk_revision().unwrap(), only_b);
    }

    #[test]
    fn an_update_reads_only_the_files_the_caller_does_not_hold() {
        let mut store = store("update");
        assert_eq!(store.fresh_chunk_update(&|_| false).unwrap(), None);
        for path in ["a.rs", "b.rs", "c.rs"] {
            store.upsert_file(&file(path, "h1")).unwrap();
            store
                .replace_file_chunks(path, "h1", &[chunk(5), chunk(1)])
                .unwrap();
        }
        store.upsert_file(&file("c.rs", "h2")).unwrap();
        let all = store.fresh_chunk_update(&|_| false).unwrap().unwrap();
        assert_eq!(all.chunks, store.fresh_chunks().unwrap());
        let paths: Vec<_> = all.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["a.rs", "b.rs"], "the stale c.rs is not listed");
        assert_eq!(all.revision, store.chunk_revision().unwrap().unwrap());

        // b.rs gets new chunks; a caller still holding a.rs reads only b.rs.
        store
            .replace_file_chunks("b.rs", "h1", &[chunk(7)])
            .unwrap();
        let held = all.files[0].clone();
        let update = store.fresh_chunk_update(&|f| *f == held).unwrap().unwrap();
        let read: Vec<_> = update
            .chunks
            .iter()
            .map(|c| (c.file_path.as_str(), c.start_line, c.terms.len()))
            .collect();
        assert_eq!(read, [("b.rs", 7, 2)]);
        assert_ne!(update.files[1], all.files[1], "b.rs has new chunk ids");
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
