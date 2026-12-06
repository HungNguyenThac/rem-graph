use rusqlite::{Connection, OptionalExtension, params};

use crate::schema::BASE_SCHEMA;

pub const CURRENT_SCHEMA_VERSION: i64 = 13;
pub const FRESH_SCHEMA_DESCRIPTION: &str = "Initial schema includes all migrations";

/// The schema of the layered store (`lens.rs`): physical `l_*` tables read
/// through per-connection views. An index of an earlier schema is not migrated
/// in place: its extraction version is older too, so the state gate classifies
/// it `Outdated` and the next sync or `rem-graph index` rebuilds it.
const LAYERED_SCHEMA_VERSION: i64 = 11;

/// Schema 12 keys a child layer by its branch, records the worktree path last
/// seen with it, and the commit a pinned layer last indexed clean
/// (`layers.branch`, `layers.worktree`, `layers.head`).
const LAYER_BRANCH_SCHEMA_VERSION: i64 = 12;

/// Schema 13 keys each parked reference by what a sync retries it by when a
/// name changes (`l_unresolved_refs.retry_*`), and records the vector width
/// of each file's chunks (`l_chunk_files.vec_bytes`), so neither question a
/// sync asks scans every row it might concern.
const RETRY_KEYS_SCHEMA_VERSION: i64 = 13;

pub fn ensure_schema_and_migrations(conn: &mut Connection) -> rusqlite::Result<()> {
    if get_current_version(conn)? == 0 {
        initialize_fresh_schema(conn)?;
    }

    require_layered_schema(conn)?;
    if get_current_version(conn)? < LAYER_BRANCH_SCHEMA_VERSION {
        refuse_an_unfinished_sync(conn)?;
        key_layers_by_branch(conn)?;
    }
    if get_current_version(conn)? < RETRY_KEYS_SCHEMA_VERSION {
        migrate_to_retry_keys_and_chunk_widths(conn)?;
    }

    // The upstream golden `.schema` includes sqlite_stat1 from maintenance/ANALYZE;
    // rusqlite's bundled SQLite may also emit sqlite_stat4, which the upstream lacks.
    // ANALYZE costs ~100ms+ on large DBs and was previously run on EVERY open. The
    // `.schema` oracle compares the sqlite_stat1 TABLE DEFINITION, not its rows, so
    // skipping re-ANALYZE once sqlite_stat1 exists keeps `.schema` byte-identical
    // while removing the per-open floor that every `sync` paid.
    if !has_sqlite_stat1(conn)? {
        conn.execute_batch("ANALYZE")?;
        conn.execute_batch("DROP TABLE IF EXISTS sqlite_stat4")?;
    }
    Ok(())
}

/// Whether `conn`'s database is at the current schema with nothing
/// [`ensure_schema_and_migrations`] would still do: a writer that may not
/// change the schema (a sync under a shared lease) can open it as it is.
pub(crate) fn is_current_schema(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(get_current_version(conn)? == CURRENT_SCHEMA_VERSION && has_sqlite_stat1(conn)?)
}

fn has_sqlite_stat1(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'sqlite_stat1'",
            [],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Sets `auto_vacuum=INCREMENTAL` on a brand-new DB, returning freelist pages to the
/// OS later via `incremental_vacuum`. SQLite only honours `auto_vacuum` on an empty DB
/// before any page is written — it must run BEFORE `journal_mode=WAL` (which writes the
/// header) and before any table DDL; changing it afterwards would require a full VACUUM
/// that reorders `.schema` and breaks golden Tier-1. We therefore gate on "no tables yet"
/// so existing auto_vacuum=NONE DBs are left untouched. INCREMENTAL keeps `.schema` text
/// identical to a NONE DB (only the unread file-header flag differs).
pub fn configure_auto_vacuum_for_fresh_db(conn: &Connection) -> rusqlite::Result<()> {
    let has_any_table = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' LIMIT 1",
            [],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if !has_any_table {
        conn.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
    }
    Ok(())
}

pub fn get_current_version(conn: &Connection) -> rusqlite::Result<i64> {
    let has_schema_versions = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_versions'",
            [],
            |_| Ok(()),
        )
        .optional()?
        .is_some();

    if !has_schema_versions {
        return Ok(0);
    }

    let version = conn
        .query_row("SELECT MAX(version) FROM schema_versions", [], |row| {
            row.get::<_, Option<i64>>(0)
        })
        .optional()?;

    Ok(version.flatten().unwrap_or(0))
}

fn initialize_fresh_schema(conn: &mut Connection) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute_batch(BASE_SCHEMA)?;
    tx.execute(
        "INSERT OR IGNORE INTO schema_versions (version, applied_at, description) VALUES (?, ?, ?)",
        params![
            CURRENT_SCHEMA_VERSION,
            now_millis(),
            FRESH_SCHEMA_DESCRIPTION
        ],
    )?;
    tx.commit()
}

/// Schema 11 to 12: `layers` keyed by branch instead of worktree identity. A
/// schema 11 store has only its root layer (nothing could create a child), so
/// the table is rebuilt around that one row and every other table is kept.
fn key_layers_by_branch(conn: &mut Connection) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute_batch(
        "CREATE TABLE layers_v12 (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             branch TEXT UNIQUE,
             parent_id INTEGER REFERENCES layers(id),
             epoch INTEGER NOT NULL,
             working_epoch INTEGER,
             status TEXT NOT NULL,
             worktree TEXT,
             head TEXT
         );
         INSERT INTO layers_v12 (id, branch, parent_id, epoch, working_epoch, status)
             SELECT id, NULL, parent_id, epoch, working_epoch, status FROM layers WHERE id = 1;
         DROP TABLE layers;
         ALTER TABLE layers_v12 RENAME TO layers;",
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO schema_versions (version, applied_at, description) VALUES (?, ?, ?)",
        params![
            LAYER_BRANCH_SCHEMA_VERSION,
            now_millis(),
            "Key child layers by branch"
        ],
    )?;
    tx.commit()
}

/// Schema 12 to 13, in place, in one transaction: the retry keys of every
/// parked reference, as a write computes them, and their indexes (only the
/// rows some key applies to are read, once); and the width of each file's
/// chunks, from the chunks written with its row (same layer, same `born`: one
/// transaction writes both), NULL without chunks and -1 when they differ.
fn migrate_to_retry_keys_and_chunk_widths(conn: &mut Connection) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute_batch(
        "ALTER TABLE l_chunk_files ADD COLUMN vec_bytes INTEGER;
         UPDATE l_chunk_files SET vec_bytes = (
             SELECT CASE WHEN count(*) = 0 THEN NULL
                         WHEN min(length(k.vec)) = max(length(k.vec)) THEN min(length(k.vec))
                         ELSE -1 END
             FROM l_chunks k
             WHERE k.file_path = l_chunk_files.path AND k.layer = l_chunk_files.layer
               AND k.born = l_chunk_files.born);",
    )?;
    tx.execute_batch(
        "ALTER TABLE l_unresolved_refs ADD COLUMN retry_tail TEXT;
         ALTER TABLE l_unresolved_refs ADD COLUMN retry_lower TEXT;
         ALTER TABLE l_unresolved_refs ADD COLUMN retry_class TEXT;
         ALTER TABLE l_unresolved_refs ADD COLUMN retry_member TEXT;",
    )?;
    {
        let mut read = tx.prepare(&format!(
            "SELECT rid, reference_name, reference_kind, language FROM l_unresolved_refs \
             WHERE instr(reference_name, '.') > 0 OR instr(reference_name, ':') > 0 \
             OR language IN ({})",
            crate::queries::retry_lower_languages_sql()
        ))?;
        let mut write = tx.prepare(
            "UPDATE l_unresolved_refs SET retry_tail = ?2, retry_lower = ?3, \
             retry_class = ?4, retry_member = ?5 WHERE rid = ?1",
        )?;
        let mut rows = read.query([])?;
        while let Some(row) = rows.next()? {
            let rid: i64 = row.get(0)?;
            let keys = crate::queries::retry_keys(
                &row.get::<_, String>(1)?,
                &row.get::<_, String>(2)?,
                &row.get::<_, String>(3)?,
            )?;
            if !keys.is_empty() {
                write.execute(params![rid, keys.tail, keys.lower, keys.class, keys.member])?;
            }
        }
    }
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_unresolved_retry_tail ON l_unresolved_refs(retry_tail) WHERE retry_tail IS NOT NULL;
         CREATE INDEX IF NOT EXISTS idx_unresolved_retry_lower ON l_unresolved_refs(retry_lower) WHERE retry_lower IS NOT NULL;
         CREATE INDEX IF NOT EXISTS idx_unresolved_retry_class ON l_unresolved_refs(retry_class) WHERE retry_class IS NOT NULL;
         CREATE INDEX IF NOT EXISTS idx_unresolved_retry_member ON l_unresolved_refs(retry_member) WHERE retry_member IS NOT NULL;",
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO schema_versions (version, applied_at, description) VALUES (?, ?, ?)",
        params![
            RETRY_KEYS_SCHEMA_VERSION,
            now_millis(),
            "Key parked references for retry and record chunk widths"
        ],
    )?;
    tx.commit()
}

/// Fail closed: there is no in-place path from the pre-layer tables.
fn require_layered_schema(conn: &Connection) -> rusqlite::Result<()> {
    let current = get_current_version(conn)?;
    if current < LAYERED_SCHEMA_VERSION {
        return Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_SCHEMA),
            Some(format!(
                "index schema {current} predates the layered store (schema \
                 {LAYERED_SCHEMA_VERSION}); rebuild it with `rem-graph index`"
            )),
        ));
    }
    Ok(())
}

/// Fail closed on the writes of a sync that never finished.
///
/// A sync of schema 11 committed file by file and marked its layer mid-sync
/// (`layers.working_epoch`) until it ended; one that died left the layer
/// part-written, and the next sync of that version resumed it. A sync now
/// commits once, so no layer is ever left mid-sync and nothing resumes one:
/// such a layer cannot be told apart from a whole one by any later write, so
/// the index is refused before it is migrated, and rebuilt by hand.
fn refuse_an_unfinished_sync(conn: &Connection) -> rusqlite::Result<()> {
    let unfinished: Option<i64> = conn
        .query_row(
            // Only the root: schema 12 drops every child layer of schema 11.
            "SELECT id FROM layers WHERE id = 1 AND working_epoch IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .optional()?;
    match unfinished {
        None => Ok(()),
        Some(layer) => Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_SCHEMA),
            Some(format!(
                "layer {layer} of the index holds the writes of a sync an earlier \
                 version did not finish; rebuild it with `rem-graph index`"
            )),
        )),
    }
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock must be after Unix epoch")
        .as_millis()
        .try_into()
        .expect("current epoch milliseconds must fit in i64")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_memory_connection_reports_version_zero() {
        let conn = Connection::open_in_memory().unwrap();
        assert_eq!(get_current_version(&conn).unwrap(), 0);
    }

    #[test]
    fn fresh_schema_sets_current_version_and_is_idempotent() {
        let mut conn = Connection::open_in_memory().unwrap();
        ensure_schema_and_migrations(&mut conn).unwrap();
        assert_eq!(get_current_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);

        ensure_schema_and_migrations(&mut conn).unwrap();
        assert_eq!(get_current_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn analyze_runs_once_and_leaves_sqlite_stat1() {
        let mut conn = Connection::open_in_memory().unwrap();
        assert!(!has_sqlite_stat1(&conn).unwrap());
        ensure_schema_and_migrations(&mut conn).unwrap();
        assert!(has_sqlite_stat1(&conn).unwrap());
    }

    #[test]
    fn auto_vacuum_incremental_on_fresh_db_only() {
        let conn = Connection::open_in_memory().unwrap();
        configure_auto_vacuum_for_fresh_db(&conn).unwrap();
        assert_eq!(
            conn.query_row("PRAGMA auto_vacuum", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            2
        );

        conn.execute_batch("CREATE TABLE t (id INTEGER)").unwrap();
        configure_auto_vacuum_for_fresh_db(&conn).unwrap();
        assert_eq!(
            conn.query_row("PRAGMA auto_vacuum", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            2
        );
    }

    /// An index of a schema before the layered store is refused, not migrated:
    /// its tables have other names and the state gate rebuilds it instead.
    #[test]
    fn a_schema_before_the_layered_store_is_refused() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE schema_versions (version INTEGER PRIMARY KEY, applied_at INTEGER NOT NULL, description TEXT);
             INSERT INTO schema_versions VALUES (10, 0, 'pre-layer');
             CREATE TABLE nodes (id TEXT PRIMARY KEY);",
        )
        .unwrap();
        let error = ensure_schema_and_migrations(&mut conn)
            .unwrap_err()
            .to_string();
        assert!(error.contains("predates the layered store"), "{error}");
        assert_eq!(get_current_version(&conn).unwrap(), 10);
    }

    /// A store at schema 11 whose root layer's `working_epoch` is `working`.
    fn schema_11_store(working: Option<i64>) -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        ensure_schema_and_migrations(&mut conn).unwrap();
        conn.execute_batch(
            "DROP TABLE layers;
             CREATE TABLE layers (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 project_identity TEXT NOT NULL UNIQUE,
                 parent_id INTEGER REFERENCES layers(id),
                 epoch INTEGER NOT NULL,
                 working_epoch INTEGER,
                 status TEXT NOT NULL
             );
             INSERT INTO layers (id, project_identity, parent_id, epoch, status)
                 VALUES (1, 'root', NULL, 1, 'active');
             DROP INDEX idx_unresolved_retry_tail; DROP INDEX idx_unresolved_retry_lower;
             DROP INDEX idx_unresolved_retry_class; DROP INDEX idx_unresolved_retry_member;
             ALTER TABLE l_unresolved_refs DROP COLUMN retry_tail;
             ALTER TABLE l_unresolved_refs DROP COLUMN retry_lower;
             ALTER TABLE l_unresolved_refs DROP COLUMN retry_class;
             ALTER TABLE l_unresolved_refs DROP COLUMN retry_member;
             ALTER TABLE l_chunk_files DROP COLUMN vec_bytes;
             DELETE FROM schema_versions;
             INSERT INTO schema_versions (version, applied_at, description) VALUES (11, 0, 'v11');
             INSERT INTO l_project_metadata (key, value, updated_at) VALUES ('kept', 'yes', 0);",
        )
        .unwrap();
        conn.execute(
            "UPDATE layers SET working_epoch = ?1 WHERE id = 1",
            [working],
        )
        .unwrap();
        conn
    }

    /// A schema 11 store whose root a sync left mid-sync is refused before
    /// anything is migrated: no later sync could tell its rows from whole
    /// ones.
    #[test]
    fn a_schema_11_store_left_mid_sync_is_refused() {
        let mut conn = schema_11_store(Some(2));
        let error = ensure_schema_and_migrations(&mut conn).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("rebuild it with `rem-graph index`"),
            "{error}"
        );
        assert_eq!(get_current_version(&conn).unwrap(), 11, "nothing migrated");
    }

    /// A schema 11 store gets `layers` keyed by branch in place and keeps the
    /// rows of every other table.
    #[test]
    fn a_schema_11_store_keys_its_layers_by_branch() {
        let mut conn = schema_11_store(None);
        ensure_schema_and_migrations(&mut conn).unwrap();
        assert_eq!(get_current_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
        let kept: String = conn
            .query_row(
                "SELECT value FROM l_project_metadata WHERE key = 'kept'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(kept, "yes");
        let root: (Option<String>, String) = conn
            .query_row("SELECT branch, status FROM layers WHERE id = 1", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(root, (None, "active".to_string()));
        // Applied once: a second open changes nothing.
        ensure_schema_and_migrations(&mut conn).unwrap();
        let rows: i64 = conn
            .query_row(
                "SELECT count(*) FROM schema_versions WHERE version = 12",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rows, 1);
    }

    #[test]
    fn fresh_schema_dedups_duplicate_edge_identities() {
        let mut conn = Connection::open_in_memory().unwrap();
        ensure_schema_and_migrations(&mut conn).unwrap();
        crate::lens::install(&conn, crate::lens::ROOT, crate::lens::LensMode::Write).unwrap();
        conn.execute_batch(
            "INSERT INTO nodes (id, kind, name, qualified_name, file_path, language, start_line, end_line, start_column, end_column, updated_at)
             VALUES ('function:a','function','a','a','a.rs','rust',1,1,0,0,0),
                    ('function:b','function','b','b','a.rs','rust',2,2,0,0,0);",
        )
        .unwrap();

        let stmt = "INSERT OR IGNORE INTO edges (source, target, kind, metadata, line, col, provenance) VALUES ('function:a','function:b','calls',NULL,5,3,NULL)";
        conn.execute_batch(stmt).unwrap();
        conn.execute_batch(stmt).unwrap();

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM edges", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            count, 1,
            "INSERT OR IGNORE must dedup identical edge identity"
        );
    }

    #[test]
    fn fresh_schema_dedups_null_coordinate_edge_identities() {
        let mut conn = Connection::open_in_memory().unwrap();
        ensure_schema_and_migrations(&mut conn).unwrap();
        crate::lens::install(&conn, crate::lens::ROOT, crate::lens::LensMode::Write).unwrap();
        conn.execute_batch(
            "INSERT INTO nodes (id, kind, name, qualified_name, file_path, language, start_line, end_line, start_column, end_column, updated_at)
             VALUES ('file:a.rs','file','a.rs','a.rs','a.rs','rust',1,1,0,0,0),
                    ('function:a','function','a','a','a.rs','rust',2,2,0,0,0);",
        )
        .unwrap();

        let stmt = "INSERT OR IGNORE INTO edges (source, target, kind, metadata, line, col, provenance) VALUES ('file:a.rs','function:a','contains',NULL,NULL,NULL,NULL)";
        conn.execute_batch(stmt).unwrap();
        conn.execute_batch(stmt).unwrap();

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM edges", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            count, 1,
            "IFNULL folding must dedup coordinate-less (NULL line/col) edges"
        );
    }
}
