//! Semantic-search rows: Semble-style chunks of each file, the BM25 postings
//! of each chunk's enriched text, and its embedding when a model cut it (an
//! empty `vec` otherwise: BM25 alone searches it).
//!
//! The tables are part of the base schema and stay empty until a semantic
//! pass writes them. Every row hangs off `files.path`, and the delete triggers
//! (`lens.rs`) drop a file record's chunks with it. A changed file keeps its old chunks until the
//! next pass sees `chunk_files.content_hash` differ from `files.content_hash`
//! and replaces them; readers must treat such a file's chunks as stale.

use std::collections::{HashMap, HashSet};

use rusqlite::{OptionalExtension, params};
use semgraph_core::types::FileRecord;

use crate::connection::Store;
use crate::queries::row_to_file;

/// A file needs its chunks cut again when its content moved, or, with a model
/// (`?1` its vectors' byte width), when its chunks were written another width:
/// `chunk_files.vec_bytes` records that width with the chunks (NULL for no
/// chunk, never needing it; -1 for chunks of differing widths, always). The
/// question reads the two file tables and no chunk row.
const FILES_NEEDING_CHUNKS_SQL: &str = "SELECT f.* FROM files f
     LEFT JOIN chunk_files c ON c.path = f.path
     WHERE c.content_hash IS NOT f.content_hash
        OR (?1 >= 0 AND c.vec_bytes <> ?1)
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
    /// Whether any file has chunks. The chunk tables are part of the base
    /// schema, so "before any chunk was written" is a question about rows.
    fn has_chunks(&self) -> rusqlite::Result<bool> {
        self.conn
            .query_row("SELECT EXISTS (SELECT 1 FROM chunk_files)", [], |row| {
                row.get(0)
            })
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
        tx.execute("DELETE FROM chunk_files WHERE path = ?", [path])?;
        // One encoder cut every chunk of a pass, so they share one width.
        let vec_bytes = chunks
            .first()
            .map(|chunk| (chunk.vec.len() * std::mem::size_of::<f32>()) as i64);
        tx.execute(
            "INSERT INTO chunk_files (path, content_hash, vec_bytes) VALUES (?, ?, ?)",
            params![path, content_hash, vec_bytes],
        )?;
        {
            let mut chunk = tx.prepare(
                "INSERT INTO chunks (file_path, start_line, end_line, token_count, vec)
                 VALUES (?, ?, ?, ?, ?)",
            )?;
            let mut term =
                tx.prepare("INSERT INTO chunk_terms (chunk_id, term, tf) VALUES (?, ?, ?)")?;
            // The rid of the chunk just inserted: `rid` is AUTOINCREMENT, so it
            // is the largest, and this transaction holds SQLite's write lock
            // from its `BEGIN` (`configure_connection`), so no other writer's
            // row can come between.
            let mut last_chunk = tx.prepare("SELECT MAX(rid) FROM l_chunks")?;
            for c in chunks {
                let vec: Vec<u8> = c.vec.iter().flat_map(|x| x.to_le_bytes()).collect();
                // Not `Statement::insert`: it needs `changes() == 1` and a visible
                // `last_insert_rowid()`, and neither survives an INSTEAD OF trigger.
                chunk.execute(params![
                    path,
                    c.start_line as i64,
                    c.end_line as i64,
                    c.token_count as i64,
                    vec
                ])?;
                let id: i64 = last_chunk.query_row([], |row| row.get(0))?;
                for (t, tf) in &c.terms {
                    term.execute(params![id, t, tf])?;
                }
            }
        }
        tx.commit()
    }

    /// The searchable chunks, read on demand: those cut from their file's
    /// current content whose embedding is `dim` wide or absent (cut without a
    /// model). `None` before any chunk was written.
    pub fn chunk_view(&self, dim: usize) -> rusqlite::Result<Option<ChunkView<'_>>> {
        if !self.has_chunks()? {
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
        let mut stmt = self.conn.prepare(FILES_NEEDING_CHUNKS_SQL)?;
        let vec_bytes = embed_dim.map_or(-1, |dim| (dim * 4) as i64);
        stmt.query_map([vec_bytes], row_to_file)?.collect()
    }

    /// What names and checks the shared vector segment of the root layer's
    /// chunks (design AD-2), and whether a segment is worth having.
    pub fn root_vectors(&self) -> rusqlite::Result<RootVectors> {
        let (epoch, mid_sync, oldest_pin, children) = self.conn.query_row(
            "SELECT epoch, working_epoch IS NOT NULL,
                    (SELECT IFNULL(MIN(pin), l.epoch) FROM main.layer_lens WHERE ancestor = l.id),
                    EXISTS (SELECT 1 FROM main.layers c WHERE c.id <> l.id AND c.status = 'active')
             FROM main.layers l WHERE l.id = ?1",
            [crate::lens::ROOT],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        let built = self
            .conn
            .query_row(
                "SELECT updated_at FROM main.l_project_metadata
                 WHERE layer = ?1 AND key = ?2 AND died IS NULL",
                params![crate::lens::ROOT, crate::EXTRACTION_VERSION_KEY],
                |r| r.get(0),
            )
            .optional()?;
        Ok(RootVectors {
            built,
            epoch,
            mid_sync,
            oldest_pin,
            children,
        })
    }

    /// What a layer's vector view depends on besides the root segment: this
    /// Store's layer, its epoch, and the epoch it reads each ancestor at.
    /// Equal keys mean equal visible chunk rows, since only a sync changes a
    /// layer with children or a pinned ancestor, and a sync moves the epoch.
    pub fn vector_view_key(&self) -> rusqlite::Result<VectorViewKey> {
        let (epoch, mid_sync) = self.conn.query_row(
            "SELECT epoch, working_epoch IS NOT NULL FROM main.layers WHERE id = ?1",
            [self.layer()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let mut stmt = self.conn.prepare_cached(
            "SELECT v.ancestor, v.pin, a.working_epoch IS NOT NULL FROM main.layer_lens v
             JOIN main.layers a ON a.id = v.ancestor WHERE v.layer = ?1 ORDER BY v.depth",
        )?;
        let mut pins = Vec::new();
        let mut chain_mid_sync = mid_sync;
        for row in stmt.query_map([self.layer()], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, bool>(2)?,
            ))
        })? {
            let (ancestor, pin, ancestor_mid_sync) = row?;
            // The root's own rows past a pin are masked by epoch, so only a
            // layer between this one and the root writing mid-sync matters.
            chain_mid_sync |= ancestor_mid_sync && ancestor != crate::lens::ROOT;
            pins.push((ancestor, pin));
        }
        let root_pin = if self.layer() == crate::lens::ROOT {
            epoch
        } else {
            pins.iter()
                .find(|(ancestor, _)| *ancestor == crate::lens::ROOT)
                .map_or(0, |(_, pin)| *pin)
        };
        Ok(VectorViewKey {
            layer: self.layer(),
            epoch,
            pins,
            root_pin,
            mid_sync: chain_mid_sync,
        })
    }

    /// How many files have chunks cut from their current content: the part of
    /// the index semantic search covers.
    pub fn chunked_file_count(&self) -> rusqlite::Result<i64> {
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

/// The root layer's state a shared vector segment depends on (see
/// [`Store::root_vectors`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootVectors {
    /// When the rebuild that made this database stamped it; `None` before
    /// any rebuild finished.
    pub built: Option<i64>,
    /// The root's epoch: a segment of the root's rows is made at one.
    pub epoch: i64,
    /// A sync of the root began and did not finish: its rows are moving.
    pub mid_sync: bool,
    /// The lowest epoch a layer pins the root at, the root's epoch when none
    /// does: dead rows no pin at or above it sees may be gone from the store.
    pub oldest_pin: i64,
    /// The store has an active layer besides the root.
    pub children: bool,
}

/// What a layer's view of the chunk rows depends on (see
/// [`Store::vector_view_key`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VectorViewKey {
    pub layer: i64,
    pub epoch: i64,
    /// `(ancestor, pin)`, nearest first.
    pub pins: Vec<(i64, i64)>,
    /// The epoch this layer reads the root's rows at: its own epoch for the
    /// root.
    pub root_pin: i64,
    /// The layer, or a layer between it and the root, is mid-sync: its rows
    /// are moving, so no view of them is kept.
    pub mid_sync: bool,
}

/// One physical chunk row of the root layer, as [`ChunkView::root_rows`]
/// visits it.
#[derive(Debug, Clone, Copy)]
pub struct RootChunk<'r> {
    pub id: i64,
    pub path: &'r str,
    pub token_count: u32,
    /// The embedding's little-endian bytes; empty for a chunk cut without a
    /// model.
    pub vec: &'r [u8],
    pub born: i64,
    /// `None` while the row is live.
    pub died: Option<i64>,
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
                "SELECT seq FROM sqlite_sequence WHERE name = 'l_chunks'",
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
        let read = read_transaction(&self.store.conn)?;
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
        let read = read_transaction(conn)?;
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

    /// Visit every physical chunk row of the root layer whose embedding is of
    /// the asked width or absent, dead rows still in the store included, in
    /// ascending id: what a shared vector segment holds. Which of them a
    /// layer sees is [`Self::root_exclusions`] and each row's epochs.
    pub fn root_rows(&self, mut visit: impl FnMut(RootChunk<'_>)) -> rusqlite::Result<()> {
        let mut stmt = self.store.conn.prepare(
            "SELECT rid, file_path, token_count, vec, born, died FROM main.l_chunks
             WHERE layer = ?1 AND +length(vec) IN (0, ?2) ORDER BY rid",
        )?;
        let mut rows = stmt.query(params![crate::lens::ROOT, self.vec_bytes])?;
        while let Some(row) = rows.next()? {
            visit(RootChunk {
                id: row.get(0)?,
                path: row.get_ref(1)?.as_str()?,
                token_count: row.get(2)?,
                vec: row.get_ref(3)?.as_blob()?,
                born: row.get(4)?,
                died: row.get(5)?,
            });
        }
        Ok(())
    }

    /// The ids of the root layer's rows this connection's lens leaves out
    /// (its exclusion set), ascending: rows the layer replaced or deleted,
    /// rows born after its pin and rows dead at it.
    pub fn root_exclusions(&self) -> rusqlite::Result<Vec<i64>> {
        let mut stmt = self.store.conn.prepare(
            "SELECT x.rid FROM temp.x_chunks x JOIN main.l_chunks p ON p.rid = x.rid
             WHERE p.layer = ?1 ORDER BY x.rid",
        )?;
        stmt.query_map([crate::lens::ROOT], |r| r.get(0))?.collect()
    }

    /// Visit the rows of [`Self::rows`] that layers other than the root
    /// wrote, stale files' included, in ascending id: what a layer's view
    /// holds besides the root segment.
    pub fn layer_rows(&self, mut visit: impl FnMut(i64, &str, u32, &[u8])) -> rusqlite::Result<()> {
        let mut stmt = self.store.conn.prepare(
            "SELECT p.rid, p.file_path, p.token_count, p.vec FROM main.l_chunks p
             WHERE p.layer <> ?1 AND +length(p.vec) IN (0, ?2)
               AND NOT EXISTS (SELECT 1 FROM temp.x_chunks x WHERE x.rid = p.rid)
             ORDER BY p.rid",
        )?;
        let mut rows = stmt.query(params![crate::lens::ROOT, self.vec_bytes])?;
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

/// A transaction that only reads: `DEFERRED`, so it never takes the write
/// lock a write-capable connection's transactions begin with.
fn read_transaction(conn: &rusqlite::Connection) -> rusqlite::Result<rusqlite::Transaction<'_>> {
    rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Deferred)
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
    fn untouched_index_has_no_chunks_and_needs_every_file() {
        let store = store("untouched");
        store.upsert_file(&file("b.rs", "h2")).unwrap();
        store.upsert_file(&file("a.rs", "h1")).unwrap();
        assert!(store.chunk_view(2).unwrap().is_none());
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

    /// The files-needing-chunks query reads the two file tables and never a
    /// chunk row: the width is the one `chunk_files` recorded.
    #[test]
    fn the_width_test_reads_no_chunk() {
        let mut store = store("width-index");
        store.upsert_file(&file("a.rs", "h1")).unwrap();
        store
            .replace_file_chunks("a.rs", "h1", &[chunk(1)])
            .unwrap();
        let mut stmt = store
            .connection()
            .prepare(&format!("EXPLAIN QUERY PLAN {FILES_NEEDING_CHUNKS_SQL}"))
            .unwrap();
        let plan: Vec<String> = stmt
            .query_map([4_i64], |row| row.get(3))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert!(
            !plan
                .iter()
                .any(|step| step.contains("chunks ") && !step.contains("chunk_files")),
            "{plan:?}"
        );

        // The chunk's two elements are eight bytes: a narrower or a wider
        // model asks for the file again, the same width does not.
        let needing = |dim| store.files_needing_chunks(dim).unwrap().len();
        assert_eq!([None, Some(2), Some(1), Some(3)].map(needing), [0, 0, 1, 1]);
    }

    /// Schema 12 to 13 records each file's chunk width from the chunks written
    /// with it: one width, none (never asked again), or several (always).
    #[test]
    fn migrating_to_chunk_widths_reads_each_files_chunks() {
        let mut store = store("width-migration");
        for (path, chunks) in [
            ("one.rs", vec![chunk(1), chunk(2)]),
            ("none.rs", vec![]),
            ("mixed.rs", vec![chunk(1)]),
        ] {
            store.upsert_file(&file(path, "h")).unwrap();
            store.replace_file_chunks(path, "h", &chunks).unwrap();
        }
        let path = store.path().to_path_buf();
        drop(store);
        let raw = rusqlite::Connection::open(&path).unwrap();
        // A second, wider chunk of `mixed.rs`, as no one pass writes.
        raw.execute_batch(
            "INSERT INTO l_chunks (file_path, start_line, end_line, token_count, vec, born)
                 SELECT file_path, 9, 9, 1, zeroblob(12), born FROM l_chunks
                 WHERE file_path = 'mixed.rs';
             ALTER TABLE l_chunk_files DROP COLUMN vec_bytes;
             DROP INDEX idx_unresolved_retry_tail; DROP INDEX idx_unresolved_retry_lower;
             DROP INDEX idx_unresolved_retry_class; DROP INDEX idx_unresolved_retry_member;
             ALTER TABLE l_unresolved_refs DROP COLUMN retry_tail;
             ALTER TABLE l_unresolved_refs DROP COLUMN retry_lower;
             ALTER TABLE l_unresolved_refs DROP COLUMN retry_class;
             ALTER TABLE l_unresolved_refs DROP COLUMN retry_member;
             DELETE FROM schema_versions WHERE version = 13;
             INSERT OR IGNORE INTO schema_versions (version, applied_at, description)
                 VALUES (12, 0, 'v12');",
        )
        .unwrap();
        drop(raw);
        let store = Store::open(&path).unwrap();
        let widths: Vec<(String, Option<i64>)> = store
            .connection()
            .prepare("SELECT path, vec_bytes FROM l_chunk_files ORDER BY path")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(
            widths,
            [
                ("mixed.rs".to_string(), Some(-1)),
                ("none.rs".to_string(), None),
                ("one.rs".to_string(), Some(8)),
            ]
        );
        let needing = |dim| store.files_needing_chunks(dim).unwrap().len();
        assert_eq!([None, Some(2), Some(3)].map(needing), [0, 1, 2]);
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
        for table in ["chunk_files", "chunks", "chunk_terms"] {
            assert_eq!(count(&store, table), 0, "{table}");
        }
    }

    /// What one layer's lens scans: `(id, token count, embedding bytes)`.
    fn lens_scan(view: &ChunkView<'_>) -> Vec<(i64, u32, usize)> {
        let mut out = Vec::new();
        view.scan(|id, len, vec| out.push((id, len, vec.len())))
            .unwrap();
        out
    }

    /// The same rows composed as a vector view composes them: the root's
    /// physical rows less the lens's exclusions and the rows outside the
    /// layer's pin on the root, then the rows its chain wrote, by id.
    fn composed(store: &Store, view: &ChunkView<'_>) -> Vec<(i64, u32, usize)> {
        let key = store.vector_view_key().unwrap();
        let excluded = view.root_exclusions().unwrap();
        assert!(excluded.is_sorted(), "{excluded:?}");
        let mut out = Vec::new();
        view.root_rows(|row| {
            let seen = excluded.binary_search(&row.id).is_err()
                && row.born <= key.root_pin
                && row.died.is_none_or(|died| died > key.root_pin);
            if seen && !view.is_stale(row.path) {
                out.push((row.id, row.token_count, row.vec.len()));
            }
        })
        .unwrap();
        view.layer_rows(|id, path, len, vec| {
            if !view.is_stale(path) {
                out.push((id, len, vec.len()));
            }
        })
        .unwrap();
        out.sort_unstable();
        out
    }

    fn assert_composes(path: &std::path::Path, layer: i64, context: &str) {
        let store = Store::open_layer(path, layer, crate::LensMode::Read).unwrap();
        let view = store.chunk_view(2).unwrap().unwrap();
        let lens = lens_scan(&view);
        assert!(lens.is_sorted(), "the lens scans by id: {context}");
        assert_eq!(composed(&store, &view), lens, "layer {layer}: {context}");
    }

    fn sync_layer(path: &std::path::Path, layer: i64, write: impl FnOnce(&mut Store)) {
        let mut store = Store::open_layer(path, layer, crate::LensMode::Sync).unwrap();
        write(&mut store);
        assert!(
            store.finish_epoch(None).unwrap(),
            "the sync changed layer {layer}"
        );
    }

    /// Design AD-2, 3.5: a layer's chunks are the root's physical rows less
    /// a mask (the lens's exclusions, rows born after its pin on the root and
    /// rows dead at it) plus the rows of the other layers of its chain, in
    /// id order. Checked on a root, a buffer and a ticket, before and after
    /// the root moves on twice under their pins.
    #[test]
    fn a_layer_sees_the_root_rows_less_its_mask_plus_its_chain_rows() {
        let mut root_store = store("compose");
        let path = root_store.path().to_path_buf();
        let mut bare = chunk(7);
        bare.vec = Vec::new();
        let mut wide = chunk(9);
        wide.vec = vec![1.0, 2.0, 3.0];
        for (name, rows) in [
            ("a.rs", vec![chunk(1), chunk(3)]),
            ("b.rs", vec![chunk(1), bare.clone()]),
            ("c.rs", vec![chunk(2), wide]),
        ] {
            root_store.upsert_file(&file(name, "h1")).unwrap();
            root_store.replace_file_chunks(name, "h1", &rows).unwrap();
        }
        let child = |branch: &str, parent: i64| {
            crate::lens::create_child_layer(
                root_store.connection(),
                branch,
                std::path::Path::new(branch),
                parent,
            )
            .unwrap()
        };
        let buffer = child("refs/heads/buffer/x", 1);
        assert_eq!(
            root_store.root_vectors().unwrap(),
            RootVectors {
                built: None,
                epoch: 1,
                mid_sync: false,
                oldest_pin: 1,
                children: true,
            }
        );
        // The buffer cuts a.rs again and deletes c.rs.
        sync_layer(&path, buffer, |s| {
            s.upsert_file(&file("a.rs", "h2")).unwrap();
            s.replace_file_chunks("a.rs", "h2", &[chunk(4)]).unwrap();
            s.delete_file_record("c.rs").unwrap();
        });
        let ticket = child("refs/heads/ticket/x/1", buffer);
        // The ticket adds d.rs, and changes b.rs without cutting it again.
        sync_layer(&path, ticket, |s| {
            s.upsert_file(&file("d.rs", "h1")).unwrap();
            s.replace_file_chunks("d.rs", "h1", &[chunk(1), bare])
                .unwrap();
            s.upsert_file(&file("b.rs", "h9")).unwrap();
        });
        for layer in [1, buffer, ticket] {
            assert_composes(&path, layer, "as written");
        }
        let ticket_key = Store::open_layer(&path, ticket, crate::LensMode::Read)
            .unwrap()
            .vector_view_key()
            .unwrap();
        assert_eq!(ticket_key.root_pin, 1);
        assert_eq!(ticket_key.pins, [(buffer, 2), (1, 1)]);
        assert!(!ticket_key.mid_sync);

        // The root moves on twice: its pinned rows die, new ones are born.
        sync_layer(&path, 1, |s| {
            s.upsert_file(&file("b.rs", "h2")).unwrap();
            s.replace_file_chunks("b.rs", "h2", &[chunk(5)]).unwrap();
        });
        sync_layer(&path, 1, |s| {
            s.upsert_file(&file("e.rs", "h1")).unwrap();
            s.replace_file_chunks("e.rs", "h1", &[chunk(1)]).unwrap();
            s.delete_file_record("a.rs").unwrap();
        });
        let root = root_store.root_vectors().unwrap();
        assert_eq!((root.epoch, root.oldest_pin), (3, 1));
        for layer in [1, buffer, ticket] {
            assert_composes(&path, layer, "after the root moved on");
        }
        // The ticket's key did not move with the root.
        let again = Store::open_layer(&path, ticket, crate::LensMode::Read)
            .unwrap()
            .vector_view_key()
            .unwrap();
        assert_eq!(again, ticket_key);

        // A ticket sync left unfinished marks its view as moving.
        drop(Store::open_layer(&path, ticket, crate::LensMode::Sync).unwrap());
        let moving = Store::open_layer(&path, ticket, crate::LensMode::Read)
            .unwrap()
            .vector_view_key()
            .unwrap();
        assert!(moving.mid_sync);
    }
}
