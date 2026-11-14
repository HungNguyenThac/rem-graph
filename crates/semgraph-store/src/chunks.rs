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

use std::collections::HashSet;

use rusqlite::{OptionalExtension, params};
use semgraph_core::types::FileRecord;

use crate::connection::Store;
use crate::queries::row_to_file;

// ponytail: f32 vectors and one text row per (chunk, term) cost +47% DB on
// semgraph's own source (135 -> 198 MB); f16 vectors and interned term ids
// are the upgrade if size matters. `idx_chunk_terms_term` (covering, so a
// query reads one term's postings without touching the table) roughly doubles
// the postings' share again (VS Code: ~400 MB on a 4.2 GB index).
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
CREATE INDEX IF NOT EXISTS idx_chunk_terms_term ON chunk_terms(term, chunk_id, tf);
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

    /// Bring an existing database's chunk tables up to the current layout
    /// (indexes added since they were created). A no-op before any chunk was
    /// written.
    pub fn ensure_chunk_schema(&mut self) -> rusqlite::Result<()> {
        if self.has_chunk_tables()? {
            self.conn.execute_batch(CHUNK_TABLES)?;
        }
        Ok(())
    }

    /// The searchable chunks, read on demand: those cut from their file's
    /// current content whose embedding is `dim` wide. `None` before any chunk
    /// was written.
    pub fn chunk_view(&self, dim: usize) -> rusqlite::Result<Option<ChunkView<'_>>> {
        if !self.has_chunk_tables()? {
            return Ok(None);
        }
        let mut stmt = self.conn.prepare(
            "SELECT cf.path FROM chunk_files cf LEFT JOIN files f ON f.path = cf.path
             WHERE f.content_hash IS NOT cf.content_hash",
        )?;
        let stale = stmt
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<HashSet<String>>>()?;
        Ok(Some(ChunkView {
            store: self,
            stale,
            vec_bytes: (dim * 4) as i64,
        }))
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
    /// from, or back to, the content its chunks were cut from. `None` before
    /// any chunk was written.
    pub fn chunk_revision(&self) -> rusqlite::Result<Option<(i64, i64, i64)>> {
        if !self.has_chunk_tables()? {
            return Ok(None);
        }
        let (count, max_id) = self.conn.query_row(
            "SELECT COUNT(*), COALESCE(MAX(id), 0) FROM chunks",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok(Some((count, max_id, self.chunked_file_count()?)))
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
        for row in stmt.query_map([], |row| {
            let vec: Vec<u8> = row.get(5)?;
            Ok((
                row.get::<_, i64>(0)?,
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
        })? {
            let (id, chunk) = row?;
            ids.insert(id, out.len());
            out.push(chunk);
        }
        let mut terms = self
            .conn
            .prepare("SELECT chunk_id, term, tf FROM chunk_terms")?;
        for row in terms.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, u32>(2)?,
            ))
        })? {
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

/// One chunk's place: `(id, file path, start line, end line)`, 1-based lines.
pub type ChunkLocation = (i64, String, usize, usize);

/// The searchable chunks of one store, read on demand (see
/// [`Store::chunk_view`]): a query reads the embeddings once, the postings of
/// its own terms, and the locations it asks for, never the whole index.
pub struct ChunkView<'a> {
    store: &'a Store,
    stale: HashSet<String>,
    vec_bytes: i64,
}

impl ChunkView<'_> {
    /// Visit every searchable chunk's `(id, token count, embedding bytes)`.
    pub fn scan(&self, mut visit: impl FnMut(i64, u32, &[u8])) -> rusqlite::Result<()> {
        let mut stmt = self
            .store
            .conn
            .prepare("SELECT id, file_path, token_count, vec FROM chunks WHERE length(vec) = ?")?;
        let mut rows = stmt.query([self.vec_bytes])?;
        while let Some(row) = rows.next()? {
            if self.stale.contains(row.get_ref(1)?.as_str()?) {
                continue;
            }
            visit(row.get(0)?, row.get(2)?, row.get_ref(3)?.as_blob()?);
        }
        Ok(())
    }

    /// The searchable chunks holding `term`: `(id, tf, token count)`.
    pub fn postings(&self, term: &str) -> rusqlite::Result<Vec<(i64, u32, u32)>> {
        let mut stmt = self.store.conn.prepare_cached(
            "SELECT t.chunk_id, t.tf, c.token_count, c.file_path
             FROM chunk_terms t JOIN chunks c ON c.id = t.chunk_id
             WHERE t.term = ?1 AND length(c.vec) = ?2",
        )?;
        let mut rows = stmt.query(params![term, self.vec_bytes])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            if !self.stale.contains(row.get_ref(3)?.as_str()?) {
                out.push((row.get(0)?, row.get(1)?, row.get(2)?));
            }
        }
        Ok(out)
    }

    /// The locations of these chunks.
    pub fn locations(&self, ids: &[i64]) -> rusqlite::Result<Vec<ChunkLocation>> {
        let mut stmt = self.store.conn.prepare_cached(
            "SELECT id, file_path, start_line, end_line FROM chunks WHERE id = ?",
        )?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(loc) = stmt.query_row([id], location).optional()? {
                out.push(loc);
            }
        }
        Ok(out)
    }

    /// Every path with searchable chunks.
    pub fn paths(&self) -> rusqlite::Result<Vec<String>> {
        let mut stmt = self.store.conn.prepare("SELECT path FROM chunk_files")?;
        let paths = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for path in paths {
            let path = path?;
            if !self.stale.contains(&path) {
                out.push(path);
            }
        }
        Ok(out)
    }

    /// Every searchable chunk of these paths.
    pub fn in_paths(&self, paths: &[String]) -> rusqlite::Result<Vec<ChunkLocation>> {
        let mut stmt = self.store.conn.prepare_cached(
            "SELECT id, file_path, start_line, end_line FROM chunks
             WHERE file_path = ? AND length(vec) = ?",
        )?;
        let mut out = Vec::new();
        for path in paths.iter().filter(|p| !self.stale.contains(*p)) {
            for loc in stmt.query_map(params![path, self.vec_bytes], location)? {
                out.push(loc?);
            }
        }
        Ok(out)
    }
}

fn location(row: &rusqlite::Row<'_>) -> rusqlite::Result<ChunkLocation> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get::<_, i64>(2)? as usize,
        row.get::<_, i64>(3)? as usize,
    ))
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

    /// The view search reads on demand holds exactly what the whole-index
    /// load held: chunks of files still at the content they were cut from,
    /// with embeddings of the asked width.
    #[test]
    fn a_chunk_view_reads_only_fresh_chunks_of_the_asked_width() {
        let mut store = store("view");
        assert!(store.chunk_view(2).unwrap().is_none());
        for path in ["a.rs", "b.rs", "c.rs"] {
            store.upsert_file(&file(path, "h1")).unwrap();
        }
        store
            .replace_file_chunks("a.rs", "h1", &[chunk(1), chunk(5)])
            .unwrap();
        store
            .replace_file_chunks("b.rs", "h1", &[chunk(2)])
            .unwrap();
        let mut wide = chunk(9);
        wide.vec = vec![1.0, 2.0, 3.0];
        store
            .replace_file_chunks("c.rs", "h1", &[chunk(3), wide])
            .unwrap();
        // b.rs changed after its chunks were cut: stale until the next pass.
        store.upsert_file(&file("b.rs", "h2")).unwrap();

        let view = store.chunk_view(2).unwrap().unwrap();
        let mut scanned = Vec::new();
        view.scan(|id, len, vec| scanned.push((id, len, vec.len())))
            .unwrap();
        let ids: Vec<i64> = scanned.iter().map(|s| s.0).collect();
        let located = view.locations(&ids).unwrap();
        let places: Vec<_> = located.iter().map(|l| (l.1.as_str(), l.2)).collect();
        assert_eq!(places, [("a.rs", 1), ("a.rs", 5), ("c.rs", 3)]);
        assert!(scanned.iter().all(|s| s.1 == 3 && s.2 == 8));

        let foo = view.postings("foo").unwrap();
        assert_eq!(foo.iter().map(|p| p.0).collect::<Vec<_>>(), ids);
        assert!(foo.iter().all(|p| p.1 == 2 && p.2 == 3));
        assert!(view.postings("absent").unwrap().is_empty());

        let mut paths = view.paths().unwrap();
        paths.sort();
        assert_eq!(paths, ["a.rs", "c.rs"]);
        let in_c: Vec<_> = view
            .in_paths(&["c.rs".into(), "b.rs".into()])
            .unwrap()
            .into_iter()
            .map(|l| (l.1, l.2))
            .collect();
        assert_eq!(in_c, [("c.rs".to_string(), 3)]);
    }

    /// A database whose chunk tables predate the term index gets it on the
    /// next write pass.
    #[test]
    fn ensure_chunk_schema_adds_the_term_index_to_older_tables() {
        let mut store = store("upgrade");
        store.ensure_chunk_schema().unwrap();
        assert!(
            !store.has_chunk_tables().unwrap(),
            "no tables before a chunk"
        );
        store.upsert_file(&file("a.rs", "h1")).unwrap();
        store
            .replace_file_chunks("a.rs", "h1", &[chunk(1)])
            .unwrap();
        let has_index = |store: &Store| -> bool {
            store
                .connection()
                .query_row(
                    "SELECT 1 FROM sqlite_master WHERE name = 'idx_chunk_terms_term'",
                    [],
                    |_| Ok(()),
                )
                .optional()
                .unwrap()
                .is_some()
        };
        store
            .connection()
            .execute_batch("DROP INDEX idx_chunk_terms_term")
            .unwrap();
        assert!(!has_index(&store));
        store.ensure_chunk_schema().unwrap();
        assert!(has_index(&store));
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
