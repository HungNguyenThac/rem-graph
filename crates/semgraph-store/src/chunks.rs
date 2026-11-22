//! Semantic-search rows: Semble-style chunks of each file, the BM25 postings
//! of each chunk's enriched text, and its embedding when a model cut it (an
//! empty `vec` otherwise: BM25 alone searches it).
//!
//! These tables are not part of the graph schema. They are created on the
//! first write, so a database no semantic pass has touched has exactly the
//! graph schema (and the `reference/golden` artifacts never see them).
//! Every row hangs off `files(path)` with `ON DELETE CASCADE`, so deleting a
//! file record drops its chunks. A changed file keeps its old chunks until the
//! next pass sees `chunk_files.content_hash` differ from `files.content_hash`
//! and replaces them; readers must treat such a file's chunks as stale.

use std::collections::{HashMap, HashSet};

use rusqlite::{OptionalExtension, params};
use semgraph_core::types::FileRecord;

use crate::connection::Store;
use crate::queries::row_to_file;

// ponytail: f32 vectors and one text row per (chunk, term) cost +47% DB on
// semgraph's own source (135 -> 198 MB); f16 vectors and interned term ids
// are the upgrade if size matters. `idx_chunk_terms_term` (covering, so a
// query reads one term's postings without touching the table) roughly doubles
// the postings' share again (VS Code: ~400 MB on a 4.2 GB index).
// `idx_chunks_file_vec` carries each chunk's embedding width beside its path:
// the question every sync asks ([`Store::files_needing_chunks`]) is answered
// from it, without reading the chunk rows. It replaces `idx_chunks_file_path`,
// whose lookups its first column serves.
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
DROP INDEX IF EXISTS idx_chunks_file_path;
CREATE INDEX IF NOT EXISTS idx_chunks_file_vec ON chunks(file_path, length(vec));
CREATE TABLE IF NOT EXISTS chunk_terms (
    chunk_id INTEGER NOT NULL REFERENCES chunks(id) ON DELETE CASCADE,
    term TEXT NOT NULL,
    tf INTEGER NOT NULL,
    PRIMARY KEY (chunk_id, term)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS idx_chunk_terms_term ON chunk_terms(term, chunk_id, tf);
"#;

/// Each width test is a range on `idx_chunks_file_vec`, so a file whose chunks
/// are all `?1` wide costs two index seeks: written as `!=`, the test read
/// every chunk row of the index, the whole table on every sync.
const FILES_NEEDING_CHUNKS_SQL: &str = "SELECT f.* FROM files f
     LEFT JOIN chunk_files c ON c.path = f.path
     WHERE c.content_hash IS NOT f.content_hash
        OR (?1 >= 0 AND (
            EXISTS (SELECT 1 FROM chunks k WHERE k.file_path = f.path AND length(k.vec) < ?1)
            OR EXISTS (SELECT 1 FROM chunks k WHERE k.file_path = f.path AND length(k.vec) > ?1)))
     ORDER BY f.path";

/// One chunk ready to store: its 1-based inclusive lines, its embedding (empty
/// without a model), and the term frequencies of its BM25 text with that
/// text's token count.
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
    /// current content whose embedding is `dim` wide or absent (cut without a
    /// model). `None` before any chunk was written.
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
    /// content, ordered by path. With `embed_dim` (a model is there), also those
    /// holding a chunk whose embedding is not that wide: cut before the model
    /// was installed, so the pass embeds them now.
    pub fn files_needing_chunks(
        &self,
        embed_dim: Option<usize>,
    ) -> rusqlite::Result<Vec<FileRecord>> {
        if !self.has_chunk_tables()? {
            let mut stmt = self.conn.prepare("SELECT * FROM files ORDER BY path")?;
            return stmt.query_map([], row_to_file)?.collect();
        }
        let mut stmt = self.conn.prepare(FILES_NEEDING_CHUNKS_SQL)?;
        let vec_bytes = embed_dim.map_or(-1, |dim| (dim * 4) as i64);
        stmt.query_map([vec_bytes], row_to_file)?.collect()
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

/// What tells one state of the stored chunk rows from another, for a process
/// that holds them between queries: the `chunks` AUTOINCREMENT high-water mark,
/// which every chunk written moves, a digest of the file contents the chunks
/// were cut from, which a file's chunks leaving moves, and when the index was
/// built, which a rebuild moves. Chunk rows are never updated in place, so
/// equal revisions of one database mean equal rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkRevision {
    sequence: i64,
    files: u64,
    /// When the rebuild that made this database stamped it; `None` for a
    /// database no rebuild finished. Within one build a chunk id is never
    /// used twice, which is what [`ChunkView::snapshot_since`] relies on.
    built: Option<i64>,
}

/// What [`ChunkView::snapshot`] and [`ChunkView::snapshot_since`] read
/// besides the rows they visit.
#[derive(Debug)]
pub struct ChunkSnapshot {
    /// The revision the rows are at.
    pub revision: ChunkRevision,
    /// The content hash each chunked file's chunks were cut from, by path:
    /// what the revision digests. A file cut into no chunks is here too.
    pub files: HashMap<String, String>,
}

/// The embedding pass every query makes, in the order SQLite stores the rows.
/// The unary `+` keeps it a walk of the table: `idx_chunks_file_vec` holds the
/// width too, and a scan that skipped through it would read the rows in path
/// order, one seek each.
const CHUNK_ROWS_SQL: &str =
    "SELECT id, file_path, token_count, vec FROM chunks WHERE +length(vec) IN (0, ?)";

/// The rows of [`CHUNK_ROWS_SQL`] written after an id, in the same order: a
/// walk of the table from that id on.
const CHUNK_ROWS_SINCE_SQL: &str = "SELECT id, file_path, token_count, vec FROM chunks
     WHERE id > ?1 AND +length(vec) IN (0, ?2) ORDER BY id";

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
    /// Visit every searchable chunk's `(id, token count, embedding bytes)`; the
    /// bytes are empty for a chunk cut without a model.
    pub fn scan(&self, mut visit: impl FnMut(i64, u32, &[u8])) -> rusqlite::Result<()> {
        self.rows(|id, path, len, vec| {
            if !self.stale.contains(path) {
                visit(id, len, vec);
            }
        })
    }

    /// Every chunk row [`Self::scan`] reads, stale files' included, with its
    /// file: `(id, file path, token count, embedding bytes)`, in scan order.
    fn rows(&self, mut visit: impl FnMut(i64, &str, u32, &[u8])) -> rusqlite::Result<()> {
        let mut stmt = self.store.conn.prepare(CHUNK_ROWS_SQL)?;
        let mut rows = stmt.query([self.vec_bytes])?;
        while let Some(row) = rows.next()? {
            visit(
                row.get(0)?,
                row.get_ref(1)?.as_str()?,
                row.get(2)?,
                row.get_ref(3)?.as_blob()?,
            );
        }
        Ok(())
    }

    /// Whether `path`'s chunks were cut from other content than its record
    /// holds now: [`Self::scan`] and the other reads leave such a file out.
    pub fn is_stale(&self, path: &str) -> bool {
        self.stale.contains(path)
    }

    /// The revision of the chunk rows as this connection sees them now.
    pub fn revision(&self) -> rusqlite::Result<ChunkRevision> {
        self.revision_of(|_, _| {})
    }

    /// [`Self::revision`], handing `file` each `(path, content hash)` it
    /// digests.
    fn revision_of(&self, mut file: impl FnMut(&str, &str)) -> rusqlite::Result<ChunkRevision> {
        use std::hash::{Hash as _, Hasher as _};

        let conn = &self.store.conn;
        let sequence = conn
            .query_row(
                "SELECT seq FROM sqlite_sequence WHERE name = 'chunks'",
                [],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(0);
        let mut files = std::collections::hash_map::DefaultHasher::new();
        let mut stmt =
            conn.prepare_cached("SELECT path, content_hash FROM chunk_files ORDER BY path")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let (path, hash) = (row.get_ref(0)?.as_str()?, row.get_ref(1)?.as_str()?);
            path.hash(&mut files);
            hash.hash(&mut files);
            file(path, hash);
        }
        let built = conn
            .query_row(
                "SELECT updated_at FROM project_metadata WHERE key = ?1",
                [crate::EXTRACTION_VERSION_KEY],
                |row| row.get(0),
            )
            .optional()?;
        Ok(ChunkRevision {
            sequence,
            files: files.finish(),
            built,
        })
    }

    /// Every row of [`Self::rows`] together with the revision they are at,
    /// read in one transaction so no write can fall between the two.
    pub fn snapshot(
        &self,
        visit: impl FnMut(i64, &str, u32, &[u8]),
    ) -> rusqlite::Result<ChunkSnapshot> {
        let read = self.store.conn.unchecked_transaction()?;
        let snapshot = self.revision_and_files()?;
        self.rows(visit)?;
        read.finish()?;
        Ok(snapshot)
    }

    fn revision_and_files(&self) -> rusqlite::Result<ChunkSnapshot> {
        let mut files = HashMap::new();
        let revision = self.revision_of(|path, hash| {
            files.insert(path.to_string(), hash.to_string());
        })?;
        Ok(ChunkSnapshot { revision, files })
    }

    /// For a holder of [`Self::snapshot`]'s rows at `since`: visit the rows
    /// written after it, in scan order, and report the files as they are now.
    /// Read in one transaction, as a snapshot is.
    ///
    /// Within one build of a database, chunk ids only grow and a file's chunks
    /// leave all together, when the file is cut again or is gone. The rows at
    /// `since` that are still there are therefore unchanged, and the rows
    /// visited here are every other row. The ones that left are those of a
    /// file visited here, or whose entry in [`ChunkSnapshot::files`] is gone
    /// or names another content hash. This reads a file's chunks from what
    /// the revision itself reads them from, its hash and its chunk ids: a
    /// file cut again from the same content into no chunks, which changes
    /// neither, is not seen, here or by comparing revisions.
    ///
    /// `None` when `since` is of another build, or ahead of this database: the
    /// holder then reads a snapshot.
    pub fn snapshot_since(
        &self,
        since: &ChunkRevision,
        mut visit: impl FnMut(i64, &str, u32, &[u8]),
    ) -> rusqlite::Result<Option<ChunkSnapshot>> {
        let conn = &self.store.conn;
        let read = conn.unchecked_transaction()?;
        let snapshot = self.revision_and_files()?;
        if since.built.is_none()
            || snapshot.revision.built != since.built
            || snapshot.revision.sequence < since.sequence
        {
            return Ok(None);
        }
        {
            let mut stmt = conn.prepare(CHUNK_ROWS_SINCE_SQL)?;
            let mut rows = stmt.query(params![since.sequence, self.vec_bytes])?;
            while let Some(row) = rows.next()? {
                visit(
                    row.get(0)?,
                    row.get_ref(1)?.as_str()?,
                    row.get(2)?,
                    row.get_ref(3)?.as_blob()?,
                );
            }
        }
        read.finish()?;
        Ok(Some(snapshot))
    }

    /// The searchable chunks holding `term`: `(id, tf, token count)`.
    pub fn postings(&self, term: &str) -> rusqlite::Result<Vec<(i64, u32, u32)>> {
        let mut stmt = self.store.conn.prepare_cached(
            "SELECT t.chunk_id, t.tf, c.token_count, c.file_path
             FROM chunk_terms t JOIN chunks c ON c.id = t.chunk_id
             WHERE t.term = ?1 AND length(c.vec) IN (0, ?2)",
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

    /// Every stored chunk holding `term`, searchable or not: `(id, tf)`, read
    /// from the term index alone. For a caller that holds the chunk rows
    /// ([`Self::snapshot`]) and so knows each one's length and file without
    /// the row lookup per chunk that [`Self::postings`] pays.
    pub fn term_rows(&self, term: &str) -> rusqlite::Result<Vec<(i64, u32)>> {
        let mut stmt = self
            .store
            .conn
            .prepare_cached("SELECT chunk_id, tf FROM chunk_terms WHERE term = ?1")?;
        stmt.query_map([term], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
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
             WHERE file_path = ? AND length(vec) IN (0, ?)",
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
        let files = store.files_needing_chunks(None).unwrap();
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

    /// Cut without a model, a file's chunks are searched by BM25 alone, and the
    /// first pass with a model embeds them.
    #[test]
    fn chunks_cut_without_a_model_are_searched_and_embedded_once_one_is_there() {
        let mut store = store("no-model");
        store.upsert_file(&file("a.rs", "h1")).unwrap();
        let mut bare = chunk(1);
        bare.vec = Vec::new();
        store.replace_file_chunks("a.rs", "h1", &[bare]).unwrap();
        {
            let view = store.chunk_view(2).unwrap().unwrap();
            let mut scanned = Vec::new();
            view.scan(|id, _, vec| scanned.push((id, vec.len())))
                .unwrap();
            assert_eq!(scanned.len(), 1, "{scanned:?}");
            assert_eq!(scanned[0].1, 0, "no embedding");
            assert_eq!(view.postings("foo").unwrap().len(), 1);
        }
        assert!(needing(&store).is_empty(), "no model: nothing to redo");
        let with_model: Vec<_> = store
            .files_needing_chunks(Some(2))
            .unwrap()
            .into_iter()
            .map(|f| f.path)
            .collect();
        assert_eq!(with_model, ["a.rs"]);
        store
            .replace_file_chunks("a.rs", "h1", &[chunk(1)])
            .unwrap();
        assert!(store.files_needing_chunks(Some(2)).unwrap().is_empty());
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
        assert_eq!(store.files_needing_chunks(None).unwrap().len(), 2);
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

    /// The width test of the files-needing-chunks query seeks the path and
    /// width index and never visits a chunk row; tables that predate the index
    /// get it, and lose the one it replaces, on the next write pass.
    #[test]
    fn the_width_test_seeks_the_path_and_width_index() {
        let mut store = store("width-index");
        store.upsert_file(&file("a.rs", "h1")).unwrap();
        store
            .replace_file_chunks("a.rs", "h1", &[chunk(1)])
            .unwrap();
        let indexes = |store: &Store| -> Vec<String> {
            let mut stmt = store
                .connection()
                .prepare(
                    "SELECT name FROM sqlite_master
                     WHERE type = 'index' AND name LIKE 'idx_chunks_%' ORDER BY name",
                )
                .unwrap();
            let names = stmt.query_map([], |row| row.get(0)).unwrap();
            names.map(Result::unwrap).collect()
        };
        assert_eq!(indexes(&store), ["idx_chunks_file_vec"]);
        store
            .connection()
            .execute_batch(
                "DROP INDEX idx_chunks_file_vec;
                 CREATE INDEX idx_chunks_file_path ON chunks(file_path);",
            )
            .unwrap();
        store.ensure_chunk_schema().unwrap();
        assert_eq!(indexes(&store), ["idx_chunks_file_vec"]);

        let mut stmt = store
            .connection()
            .prepare(&format!("EXPLAIN QUERY PLAN {FILES_NEEDING_CHUNKS_SQL}"))
            .unwrap();
        let plan: Vec<String> = stmt
            .query_map([4_i64], |row| row.get(3))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let seeks: Vec<&String> = plan.iter().filter(|step| step.contains(" k ")).collect();
        assert_eq!(seeks.len(), 2, "{plan:?}");
        for (seek, bound) in seeks.iter().zip(["<expr><?", "<expr>>?"]) {
            assert!(
                seek.contains("idx_chunks_file_vec (file_path=? AND") && seek.contains(bound),
                "{plan:?}"
            );
        }

        // The chunk's two elements are eight bytes: a narrower or a wider
        // model asks for the file again, the same width does not.
        let needing = |dim| store.files_needing_chunks(dim).unwrap().len();
        assert_eq!([None, Some(2), Some(1), Some(3)].map(needing), [0, 0, 1, 1]);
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
