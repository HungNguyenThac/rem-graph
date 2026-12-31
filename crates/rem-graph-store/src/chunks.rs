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

use rem_graph_core::types::FileRecord;
use rusqlite::{OptionalExtension, params};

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

/// The `project_metadata` key naming the model that made the embeddings.
const EMBEDDING_MODEL_KEY: &str = "embedding_model";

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

    /// Whether any chunk holds an embedding.
    pub fn has_embeddings(&self) -> rusqlite::Result<bool> {
        self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM chunk_files WHERE vec_bytes > 0)",
            [],
            |row| row.get(0),
        )
    }

    /// The model recorded as the maker of the embeddings, if one was.
    pub fn embedding_model(&self) -> rusqlite::Result<Option<String>> {
        self.get_project_metadata(EMBEDDING_MODEL_KEY)
    }

    /// Record `model` as the maker of the embeddings about to be written.
    pub fn set_embedding_model(&self, model: &str) -> rusqlite::Result<()> {
        self.set_project_metadata(EMBEDDING_MODEL_KEY, model)?;
        Ok(())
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
        let tx = crate::connection::TxScope::write(&self.conn)?;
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
    /// chunks (design AD-2).
    pub fn root_vectors(&self) -> rusqlite::Result<RootVectors> {
        let (epoch, oldest_pin) = self.conn.query_row(
            "SELECT epoch,
                    (SELECT IFNULL(MIN(pin), l.epoch) FROM main.layer_lens WHERE ancestor = l.id)
             FROM main.layers l WHERE l.id = ?1",
            [crate::lens::ROOT],
            |r| Ok((r.get(0)?, r.get(1)?)),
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
            oldest_pin,
        })
    }

    /// What a layer's vector view depends on besides the root segment: this
    /// Store's layer, its epoch, and the epoch it reads each ancestor at.
    /// Equal keys mean equal visible chunk rows, since only a sync changes a
    /// layer with children or a pinned ancestor, and a sync moves the epoch.
    pub fn vector_view_key(&self) -> rusqlite::Result<VectorViewKey> {
        let epoch: i64 = self.conn.query_row(
            "SELECT epoch FROM main.layers WHERE id = ?1",
            [self.layer()],
            |r| r.get(0),
        )?;
        let pins = self
            .conn
            .prepare_cached(
                "SELECT ancestor, pin FROM main.layer_lens WHERE layer = ?1 ORDER BY depth",
            )?
            .query_map([self.layer()], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Vec<(i64, i64)>>>()?;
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

impl ChunkRevision {
    /// Whether `self` is strictly newer than `other` within the same database
    /// build (same non-empty `built` stamp and strictly greater `sequence`).
    #[must_use]
    pub fn is_newer_than(&self, other: &Self) -> bool {
        self.built.is_some() && self.built == other.built && self.sequence > other.sequence
    }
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
    /// The lowest epoch a layer pins the root at, the root's epoch when none
    /// does: dead rows no pin at or above it sees may be gone from the store.
    pub oldest_pin: i64,
}

/// Counts of root-layer chunk rows born and soft-deleted in `(seg_epoch, up_to_epoch]`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RootDeltaCounts {
    pub born: usize,
    pub soft_died: usize,
}

impl RootDeltaCounts {
    #[must_use]
    pub fn total(self) -> usize {
        self.born + self.soft_died
    }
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

/// Root-layer chunks born in `(seg_epoch, up_to_epoch]` that are still live at
/// `up_to_epoch`, matching the requested vector width and not excluded by the
/// connection's lens. Literal `p.layer = 1` and `p.born > 1` let SQLite use
/// the partial index `idx_chunks_root_born`, with `p.born > ?1` first so the
/// planner bounds the scan at `seg_epoch`.
const ROOT_DELTA_SINCE_SQL: &str = "SELECT p.rid, p.file_path, p.token_count, p.vec
     FROM main.l_chunks p
     WHERE p.layer = 1 AND p.born > ?1 AND p.born <= ?2 AND p.born > 1
       AND (p.died IS NULL OR p.died > ?2)
       AND +length(p.vec) IN (0, ?3)
       AND NOT EXISTS (SELECT 1 FROM temp.x_chunks x WHERE x.rid = p.rid)
     ORDER BY p.rid";

/// Root-layer chunks born at or before `seg_epoch` that died in
/// `(seg_epoch, up_to_epoch]`. The `(p.layer <> 1 OR p.died IS NOT NULL)`
/// predicate matches the partial index `idx_chunks_nonbase(layer, born, died)`.
// ponytail: `idx_chunks_nonbase` orders `born` before `died`, so `born <= ?1`
// scans retained dead root rows born at or before `seg_epoch`; add a partial
// `(died)` index if long-lived child pins accumulate large dead-row history.
const ROOT_DEATHS_SINCE_SQL: &str = "SELECT p.rid
     FROM main.l_chunks p
     WHERE (p.layer <> 1 OR p.died IS NOT NULL)
       AND p.layer = 1
       AND p.born <= ?1
       AND p.died IS NOT NULL
       AND p.died > ?1
       AND p.died <= ?2
     ORDER BY p.rid";

/// Count of root-layer chunks born in `(seg_epoch, up_to_epoch]`, covered by
/// `idx_chunks_root_born`.
const ROOT_DELTA_BORN_COUNT_SQL: &str = "SELECT COUNT(*)
     FROM main.l_chunks p
     WHERE p.layer = 1 AND p.born > ?1 AND p.born <= ?2 AND p.born > 1";

/// Count of root-layer chunks born at or before `seg_epoch` that died in
/// `(seg_epoch, up_to_epoch]`, covered by `idx_chunks_nonbase`.
const ROOT_DELTA_DIED_COUNT_SQL: &str = "SELECT COUNT(*)
     FROM main.l_chunks p
     WHERE (p.layer <> 1 OR p.died IS NOT NULL)
       AND p.layer = 1
       AND p.born <= ?1
       AND p.died IS NOT NULL
       AND p.died > ?1
       AND p.died <= ?2";

/// Live root-layer chunked file paths, served purely from the covering unique
/// index `u_l_chunk_files(layer, path) WHERE died IS NULL` (zero table seeks).
const ROOT_LIVE_CHUNK_FILES_SQL: &str =
    "SELECT path FROM main.l_chunk_files WHERE layer = 1 AND died IS NULL";

/// Root-layer chunked file paths written in `(seg_epoch, up_to_epoch]`,
/// bounded by `idx_chunk_files_root_born(born) WHERE layer = 1 AND born > 1`.
const ROOT_BORN_CHUNK_FILES_SQL: &str = "SELECT path FROM main.l_chunk_files
     WHERE layer = 1 AND born > ?1 AND born <= ?2 AND born > 1";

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

    /// Whether any file in this chunk view is stale. When `false`, callers can
    /// skip per-file / per-posting staleness lookups in `O(1)`.
    pub fn has_stale(&self) -> bool {
        !self.stale.is_empty()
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
        read.commit()?;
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
        read.commit()?;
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

    /// Visit root-layer chunks born in `(seg_epoch, up_to_epoch]` that are
    /// still live at `up_to_epoch`, have an embedding of the asked width or
    /// empty, and are not excluded by `temp.x_chunks`, in ascending `rid`.
    /// Uses `idx_chunks_root_born` for all valid `seg_epoch >= 1`.
    pub fn root_delta_since(
        &self,
        seg_epoch: i64,
        up_to_epoch: i64,
        mut visit: impl FnMut(i64, &str, u32, &[u8]),
    ) -> rusqlite::Result<()> {
        if seg_epoch >= up_to_epoch {
            return Ok(());
        }
        let sql = if seg_epoch >= 1 {
            ROOT_DELTA_SINCE_SQL
        } else {
            "SELECT p.rid, p.file_path, p.token_count, p.vec
             FROM main.l_chunks p
             WHERE p.layer = 1 AND p.born > ?1 AND p.born <= ?2
               AND (p.died IS NULL OR p.died > ?2)
               AND +length(p.vec) IN (0, ?3)
               AND NOT EXISTS (SELECT 1 FROM temp.x_chunks x WHERE x.rid = p.rid)
             ORDER BY p.rid"
        };
        let mut stmt = self.store.conn.prepare(sql)?;
        let mut rows = stmt.query(params![seg_epoch, up_to_epoch, self.vec_bytes])?;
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

    /// The ascending `rid`s of root-layer chunks born at or before `seg_epoch`
    /// that were soft-deleted in `(seg_epoch, up_to_epoch]`. Uses
    /// `idx_chunks_nonbase`.
    pub fn root_deaths_since(
        &self,
        seg_epoch: i64,
        up_to_epoch: i64,
    ) -> rusqlite::Result<Vec<i64>> {
        if seg_epoch >= up_to_epoch {
            return Ok(Vec::new());
        }
        let mut stmt = self.store.conn.prepare(ROOT_DEATHS_SINCE_SQL)?;
        stmt.query_map(params![seg_epoch, up_to_epoch], |r| r.get(0))?
            .collect()
    }

    /// Count of root-layer chunks born in `(seg_epoch, up_to_epoch]`. Covered
    /// by `idx_chunks_root_born` for all valid `seg_epoch >= 1`.
    pub fn root_born_count(&self, seg_epoch: i64, up_to_epoch: i64) -> rusqlite::Result<usize> {
        if seg_epoch >= up_to_epoch {
            return Ok(0);
        }
        let born_sql = if seg_epoch >= 1 {
            ROOT_DELTA_BORN_COUNT_SQL
        } else {
            "SELECT COUNT(*) FROM main.l_chunks p
             WHERE p.layer = 1 AND p.born > ?1 AND p.born <= ?2"
        };
        let born: i64 =
            self.store
                .conn
                .query_row(born_sql, params![seg_epoch, up_to_epoch], |r| r.get(0))?;
        Ok(born.max(0) as usize)
    }

    /// Separate counts of root-layer chunks born and soft-deleted in
    /// `(seg_epoch, up_to_epoch]`.
    pub fn root_delta_counts(
        &self,
        seg_epoch: i64,
        up_to_epoch: i64,
    ) -> rusqlite::Result<RootDeltaCounts> {
        if seg_epoch >= up_to_epoch {
            return Ok(RootDeltaCounts::default());
        }
        let born = self.root_born_count(seg_epoch, up_to_epoch)?;
        let died: i64 = self.store.conn.query_row(
            ROOT_DELTA_DIED_COUNT_SQL,
            params![seg_epoch, up_to_epoch],
            |r| r.get(0),
        )?;
        Ok(RootDeltaCounts {
            born,
            soft_died: died.max(0) as usize,
        })
    }

    /// Whether any descendant layer currently pins the root layer at exactly
    /// `seg_epoch`. Because pins are created at the root's current epoch and
    /// never move backwards, a pin at `seg_epoch` guarantees no root row born
    /// `<= seg_epoch` that died in `(seg_epoch, ..)` was hard-deleted by a
    /// sync or by `gc_dead_rows`.
    pub fn root_has_pin_at(&self, seg_epoch: i64) -> rusqlite::Result<bool> {
        self.store.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM main.layer_lens WHERE ancestor = ?1 AND pin = ?2)",
            params![crate::lens::ROOT, seg_epoch],
            |r| r.get(0),
        )
    }

    /// Visit every currently live root-layer chunked file path (`died IS NULL`),
    /// streaming `&str` directly from the covering index `u_l_chunk_files`
    /// without main-table seeks or heap `String` allocations.
    pub fn visit_root_live_chunk_files(&self, mut visit: impl FnMut(&str)) -> rusqlite::Result<()> {
        let mut stmt = self.store.conn.prepare(ROOT_LIVE_CHUNK_FILES_SQL)?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            visit(row.get_ref(0)?.as_str()?);
        }
        Ok(())
    }

    /// Visit root-layer chunked file paths born in `(seg_epoch, up_to_epoch]`,
    /// bounded by `idx_chunk_files_root_born` for all valid `seg_epoch >= 1`.
    pub fn visit_root_born_chunk_files(
        &self,
        seg_epoch: i64,
        up_to_epoch: i64,
        mut visit: impl FnMut(&str),
    ) -> rusqlite::Result<()> {
        if seg_epoch >= up_to_epoch {
            return Ok(());
        }
        let sql = if seg_epoch >= 1 {
            ROOT_BORN_CHUNK_FILES_SQL
        } else {
            "SELECT path FROM main.l_chunk_files
             WHERE layer = 1 AND born > ?1 AND born <= ?2"
        };
        let mut stmt = self.store.conn.prepare(sql)?;
        let mut rows = stmt.query(params![seg_epoch, up_to_epoch])?;
        while let Some(row) = rows.next()? {
            visit(row.get_ref(0)?.as_str()?);
        }
        Ok(())
    }

    /// Visit root-layer chunked file paths that were already present at
    /// `<= seg_epoch` and remain live at an historical `up_to_epoch < root.epoch`,
    /// streaming `&str` with zero heap `String` allocations.
    pub fn visit_root_live_base_paths(
        &self,
        seg_epoch: i64,
        up_to_epoch: i64,
        mut visit: impl FnMut(&str),
    ) -> rusqlite::Result<()> {
        let mut stmt = self.store.conn.prepare(
            "SELECT path FROM main.l_chunk_files
             WHERE layer = 1 AND born <= ?1 AND (died IS NULL OR died > ?2)",
        )?;
        let mut rows = stmt.query(params![seg_epoch, up_to_epoch])?;
        while let Some(row) = rows.next()? {
            visit(row.get_ref(0)?.as_str()?);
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

/// A scope that only reads, so it never takes the write lock a write-capable
/// connection's transactions begin with.
fn read_transaction(
    conn: &rusqlite::Connection,
) -> rusqlite::Result<crate::connection::TxScope<'_>> {
    crate::connection::TxScope::read(conn)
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
    use rem_graph_core::types::Language;

    use super::*;

    fn store(name: &str) -> Store {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "rem-graph-chunks-{name}-{}-{:?}.db",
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
                oldest_pin: 1,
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
    }

    #[test]
    fn root_delta_queries_use_partial_indexes_and_never_scan_l_chunks() {
        let mut root_store = store("root-delta-plan");
        root_store.upsert_file(&file("a.rs", "h1")).unwrap();
        root_store
            .replace_file_chunks("a.rs", "h1", &[chunk(1)])
            .unwrap();
        let conn = root_store.connection();

        let explain = |sql: &str, params: &[&dyn rusqlite::ToSql]| -> Vec<String> {
            let mut stmt = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
            stmt.query_map(params, |r| r.get::<_, String>(3))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };

        let delta_plan = explain(ROOT_DELTA_SINCE_SQL, &[&1_i64, &3_i64, &8_i64]);
        assert!(
            delta_plan
                .iter()
                .any(|step| step.contains("idx_chunks_root_born")),
            "root_delta_since must use idx_chunks_root_born: {delta_plan:?}"
        );
        assert!(
            !delta_plan
                .iter()
                .any(|step| step.contains("SCAN p") || step.contains("SCAN l_chunks")),
            "root_delta_since must not scan l_chunks: {delta_plan:?}"
        );

        let deaths_plan = explain(ROOT_DEATHS_SINCE_SQL, &[&1_i64, &3_i64]);
        assert!(
            deaths_plan
                .iter()
                .any(|step| step.contains("idx_chunks_nonbase")),
            "root_deaths_since must use idx_chunks_nonbase: {deaths_plan:?}"
        );
        assert!(
            !deaths_plan
                .iter()
                .any(|step| step.contains("SCAN p") || step.contains("SCAN l_chunks")),
            "root_deaths_since must not scan l_chunks: {deaths_plan:?}"
        );

        let born_count_plan = explain(ROOT_DELTA_BORN_COUNT_SQL, &[&1_i64, &3_i64]);
        assert!(
            born_count_plan
                .iter()
                .any(|step| step.contains("idx_chunks_root_born")),
            "root_delta_count (born) must use idx_chunks_root_born: {born_count_plan:?}"
        );
        assert!(
            !born_count_plan
                .iter()
                .any(|step| step.contains("SCAN p") || step.contains("SCAN l_chunks")),
            "root_delta_count (born) must not scan l_chunks: {born_count_plan:?}"
        );

        let died_count_plan = explain(ROOT_DELTA_DIED_COUNT_SQL, &[&1_i64, &3_i64]);
        assert!(
            died_count_plan
                .iter()
                .any(|step| step.contains("idx_chunks_nonbase")),
            "root_delta_count (died) must use idx_chunks_nonbase: {died_count_plan:?}"
        );
        assert!(
            !died_count_plan
                .iter()
                .any(|step| step.contains("SCAN p") || step.contains("SCAN l_chunks")),
            "root_delta_count (died) must not scan l_chunks: {died_count_plan:?}"
        );

        // Partial index `u_l_chunk_files` uses `DeferredSeek` and reads `path`
        // straight from the index cursor (zero main-table seeks), without the
        // `MULTI-INDEX OR` that `born <= ?1` required.
        let live_files_plan = explain(ROOT_LIVE_CHUNK_FILES_SQL, &[]);
        assert!(
            live_files_plan
                .iter()
                .any(|step| step.contains("u_l_chunk_files")),
            "visit_root_live_chunk_files must use u_l_chunk_files: {live_files_plan:?}"
        );
        assert!(
            !live_files_plan
                .iter()
                .any(|step| step.contains("SCAN") || step.contains("MULTI-INDEX")),
            "visit_root_live_chunk_files must not scan or multi-index: {live_files_plan:?}"
        );

        let born_files_plan = explain(ROOT_BORN_CHUNK_FILES_SQL, &[&1_i64, &3_i64]);
        assert!(
            born_files_plan
                .iter()
                .any(|step| step.contains("idx_chunk_files_root_born")),
            "visit_root_born_chunk_files must use idx_chunk_files_root_born: {born_files_plan:?}"
        );
        assert!(
            !born_files_plan
                .iter()
                .any(|step| step.contains("SCAN l_chunk_files")),
            "visit_root_born_chunk_files must not scan l_chunk_files: {born_files_plan:?}"
        );
    }

    #[test]
    fn root_delta_queries_handle_ephemeral_rows_exclusions_and_empty_range() {
        let mut root_store = store("root-delta-edges");
        let path = root_store.path().to_path_buf();
        // Epoch 1: a.rs (2 chunks), b.rs (1 chunk).
        for (name, rows) in [("a.rs", vec![chunk(1), chunk(5)]), ("b.rs", vec![chunk(1)])] {
            root_store.upsert_file(&file(name, "h1")).unwrap();
            root_store.replace_file_chunks(name, "h1", &rows).unwrap();
        }
        // Pin root at epoch 1 with a child layer so root syncs soft-delete old rows.
        let child_e1 = crate::lens::create_child_layer(
            root_store.connection(),
            "refs/heads/ticket/e1",
            std::path::Path::new("e1"),
            1,
        )
        .unwrap();
        let _ = child_e1;

        let e1_a_ids: Vec<i64> = root_store
            .connection()
            .prepare("SELECT rid FROM l_chunks WHERE file_path = 'a.rs' ORDER BY rid")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(e1_a_ids.len(), 2);

        // Epoch 2: replace a.rs (old 2 chunks die at 2, 1 new chunk born at 2),
        // add ephemeral.rs (born at 2, will die at 3), add wide.rs (wrong dim).
        let mut wide = chunk(1);
        wide.vec = vec![1.0, 2.0, 3.0];
        sync_layer(&path, 1, |s| {
            s.upsert_file(&file("a.rs", "h2")).unwrap();
            s.replace_file_chunks("a.rs", "h2", &[chunk(2)]).unwrap();
            s.upsert_file(&file("ephemeral.rs", "h1")).unwrap();
            s.replace_file_chunks("ephemeral.rs", "h1", &[chunk(1)])
                .unwrap();
            s.upsert_file(&file("wide.rs", "h1")).unwrap();
            s.replace_file_chunks("wide.rs", "h1", &[wide]).unwrap();
        });

        // Pin root at epoch 2 so deleting ephemeral.rs in epoch 3 soft-deletes
        // it (`born = 2, died = 3`) rather than hard-deleting it immediately.
        let _child_e2 = crate::lens::create_child_layer(
            root_store.connection(),
            "refs/heads/ticket/e2",
            std::path::Path::new("e2"),
            1,
        )
        .unwrap();

        // Epoch 3: delete ephemeral.rs (born at 2, died at 3), add c.rs (born at 3).
        sync_layer(&path, 1, |s| {
            s.delete_file_record("ephemeral.rs").unwrap();
            s.upsert_file(&file("c.rs", "h1")).unwrap();
            s.replace_file_chunks("c.rs", "h1", &[chunk(1), chunk(3)])
                .unwrap();
        });
        let ephemeral_dead: i64 = root_store
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM l_chunks WHERE file_path = 'ephemeral.rs' AND born = 2 AND died = 3",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            ephemeral_dead, 1,
            "ephemeral.rs stays soft-deleted in l_chunks"
        );

        // Child pinned at epoch 3 overrides c.rs -> c.rs's root chunks enter temp.x_chunks.
        let child_e3 = crate::lens::create_child_layer(
            root_store.connection(),
            "refs/heads/ticket/e3",
            std::path::Path::new("e3"),
            1,
        )
        .unwrap();
        sync_layer(&path, child_e3, |s| {
            s.upsert_file(&file("c.rs", "h-child")).unwrap();
            s.replace_file_chunks("c.rs", "h-child", &[chunk(9)])
                .unwrap();
        });

        // Check root at epoch 3 against seg_epoch = 1.
        let root_read = Store::open_layer(&path, 1, crate::LensMode::Read).unwrap();
        let root_view = root_read.chunk_view(2).unwrap().unwrap();

        // Empty range (seg_epoch == up_to_epoch) returns empty / 0.
        let mut empty_delta = Vec::new();
        root_view
            .root_delta_since(3, 3, |id, p, _, _| empty_delta.push((id, p.to_string())))
            .unwrap();
        assert!(empty_delta.is_empty());
        assert!(root_view.root_deaths_since(3, 3).unwrap().is_empty());
        assert_eq!(root_view.root_delta_counts(3, 3).unwrap().total(), 0);

        // Delta (1, 3] on root: a.rs (born 2) + c.rs (2 chunks born 3).
        // ephemeral.rs (born 2, died 3) and wide.rs (wrong dim) are omitted.
        let mut root_delta = Vec::new();
        root_view
            .root_delta_since(1, 3, |id, p, _, _| root_delta.push((id, p.to_string())))
            .unwrap();
        assert!(root_delta.is_sorted_by_key(|(id, _)| *id));
        let delta_paths: Vec<&str> = root_delta.iter().map(|(_, p)| p.as_str()).collect();
        assert_eq!(delta_paths, ["a.rs", "c.rs", "c.rs"]);

        // Deaths (1, 3] of rows born <= 1: only e1_a_ids (2 rows).
        // ephemeral.rs was born at 2 (> 1), so it is NOT in root_deaths_since(1, 3).
        let deaths = root_view.root_deaths_since(1, 3).unwrap();
        assert_eq!(deaths, e1_a_ids);

        // Delta counts (1, 3]: born in (1, 3] = 1 (a.rs) + 1 (ephemeral.rs) + 1 (wide.rs) + 2 (c.rs) = 5;
        // died of born <= 1 in (1, 3] = 2 (e1_a_ids). Total = 7.
        assert_eq!(
            root_view.root_delta_counts(1, 3).unwrap(),
            RootDeltaCounts {
                born: 5,
                soft_died: 2,
            }
        );
        assert!(root_view.root_has_pin_at(1).unwrap());
        assert!(root_view.root_has_pin_at(2).unwrap());
        assert!(root_view.root_has_pin_at(3).unwrap());
        assert!(!root_view.root_has_pin_at(99).unwrap());

        // Live base paths at (1, 3]: only b.rs survived unchanged from epoch 1.
        let mut live_base = HashSet::new();
        root_view
            .visit_root_live_base_paths(1, 3, |p| {
                live_base.insert(p.to_string());
            })
            .unwrap();
        assert_eq!(live_base, HashSet::from(["b.rs".to_string()]));

        // Covering-index live minus born > 1 yields the exact same live base set at root.epoch (3).
        let mut covering_live = HashSet::new();
        root_view
            .visit_root_live_chunk_files(|p| {
                covering_live.insert(p.to_string());
            })
            .unwrap();
        root_view
            .visit_root_born_chunk_files(1, 3, |p| {
                covering_live.remove(p);
            })
            .unwrap();
        assert_eq!(covering_live, HashSet::from(["b.rs".to_string()]));

        // Child pinned at epoch 3 excluded c.rs via temp.x_chunks: root_delta_since omits c.rs!
        let child_read = Store::open_layer(&path, child_e3, crate::LensMode::Read).unwrap();
        let child_view = child_read.chunk_view(2).unwrap().unwrap();
        let mut child_delta = Vec::new();
        child_view
            .root_delta_since(1, 3, |id, p, _, _| child_delta.push((id, p.to_string())))
            .unwrap();
        let child_delta_paths: Vec<&str> = child_delta.iter().map(|(_, p)| p.as_str()).collect();
        assert_eq!(child_delta_paths, ["a.rs"]);
    }
}
