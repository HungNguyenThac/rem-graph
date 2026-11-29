use rusqlite::{Connection, OptionalExtension, params};

use crate::schema::BASE_SCHEMA;

pub const CURRENT_SCHEMA_VERSION: i64 = 11;
pub const FRESH_SCHEMA_DESCRIPTION: &str = "Initial schema includes all migrations";

/// The schema of the layered store (`lens.rs`): physical `l_*` tables read
/// through per-connection views. An index of an earlier schema is not migrated
/// in place: its extraction version is older too, so the state gate classifies
/// it `Outdated` and the next sync or `semgraph index` rebuilds it.
const LAYERED_SCHEMA_VERSION: i64 = 11;

/// Migrations of the layered schema, each above [`LAYERED_SCHEMA_VERSION`].
const MIGRATIONS: &[Migration] = &[];

#[derive(Debug, Clone, Copy)]
struct Migration {
    version: i64,
    description: &'static str,
    sql: &'static str,
    /// A `(table, column)` this migration ADDS. When the column is already
    /// present the `sql` is skipped and only the version row is recorded.
    ///
    /// Needed because `ALTER TABLE` has no `IF NOT EXISTS` and
    /// `run_pending_migrations` can legitimately replay a migration over a
    /// database created from a NEWER `BASE_SCHEMA` that already carries the
    /// column. Measured: without this, replaying migration 8 over a
    /// `BASE_SCHEMA` database fails with `duplicate column name: generated`.
    adds_column: Option<(&'static str, &'static str)>,
}

pub fn ensure_schema_and_migrations(conn: &mut Connection) -> rusqlite::Result<()> {
    if get_current_version(conn)? == 0 {
        initialize_fresh_schema(conn)?;
    }

    run_pending_migrations(conn)?;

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

fn run_pending_migrations(conn: &mut Connection) -> rusqlite::Result<()> {
    let current = get_current_version(conn)?;
    if current < LAYERED_SCHEMA_VERSION {
        // Fail closed: there is no in-place path from the pre-layer tables.
        return Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_SCHEMA),
            Some(format!(
                "index schema {current} predates the layered store (schema \
                 {LAYERED_SCHEMA_VERSION}); rebuild it with `semgraph index`"
            )),
        ));
    }
    let mut pending = MIGRATIONS
        .iter()
        .copied()
        .filter(|migration| migration.version > current)
        .collect::<Vec<_>>();
    pending.sort_by_key(|migration| migration.version);

    for migration in pending {
        let tx = conn.transaction()?;
        let already_applied = match migration.adds_column {
            Some((table, column)) => table_has_column(&tx, table, column)?,
            None => false,
        };
        if !already_applied {
            tx.execute_batch(migration.sql)?;
        }
        record_migration(&tx, migration.version, migration.description)?;
        tx.commit()?;
    }

    Ok(())
}

/// Whether `table` already declares `column`, read from `PRAGMA table_info`.
///
/// A missing table reports `false`, so a guarded migration still runs its `sql`
/// and fails loudly there rather than being silently skipped.
fn table_has_column(conn: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        if row.get::<_, String>(1)? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn record_migration(
    conn: &Connection,
    version: i64,
    description: &'static str,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO schema_versions (version, applied_at, description) VALUES (?, ?, ?)",
        params![version, now_millis(), description],
    )?;
    Ok(())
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

    #[test]
    fn fresh_schema_dedups_duplicate_edge_identities() {
        let mut conn = Connection::open_in_memory().unwrap();
        ensure_schema_and_migrations(&mut conn).unwrap();
        crate::lens::install(&conn, crate::lens::ROOT, None, true).unwrap();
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
        crate::lens::install(&conn, crate::lens::ROOT, None, true).unwrap();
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
