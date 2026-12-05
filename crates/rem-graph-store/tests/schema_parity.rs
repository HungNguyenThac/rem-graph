use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rem_graph_store::Store;
use rem_graph_store::migrations::CURRENT_SCHEMA_VERSION;

const GOLDEN_SCHEMA: &str = include_str!("../../../reference/golden/colby.schema.sql");

/// Monotonic per-process serial that makes every [`TestDir`] name unique.
///
/// A wall-clock timestamp alone is NOT sufficient. `SystemTime::now()` has
/// nanosecond resolution on Linux but is only updated at the system timer tick on
/// Windows (~15.6 ms), so two of this target's tests — run concurrently in
/// threads of ONE process, hence one pid — can observe the SAME `as_nanos()`
/// value and derive the same directory name, making the second `create_dir` fail
/// with `ERROR_ALREADY_EXISTS`. The serial cannot collide by construction.
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

#[test]
fn fresh_database_schema_matches_upstream_golden() {
    let tempdir = TestDir::new();
    let db_path = tempdir.path().join("rem-graph.db");
    let store = Store::open(&db_path).unwrap();
    drop(store);

    let actual = sqlite_schema(&db_path);
    assert_eq!(normalize_schema(GOLDEN_SCHEMA), normalize_schema(&actual));
}

#[test]
fn reopening_database_does_not_rerun_migrations() {
    let tempdir = TestDir::new();
    let db_path = tempdir.path().join("rem-graph.db");

    let first = Store::open(&db_path).unwrap();
    let first_count = schema_version_count(first.connection());
    let first_max = first.schema_version().unwrap();
    drop(first);

    let second = Store::open(&db_path).unwrap();
    let second_count = schema_version_count(second.connection());
    let second_max = second.schema_version().unwrap();

    assert_eq!(first_count, 2);
    assert_eq!(first_count, second_count);
    assert_eq!(first_max, CURRENT_SCHEMA_VERSION);
    assert_eq!(first_max, second_max);
}

#[test]
fn fresh_database_has_unique_edge_identity_index() {
    let tempdir = TestDir::new();
    let db_path = tempdir.path().join("rem-graph.db");
    let store = Store::open(&db_path).unwrap();
    drop(store);

    let conn = rusqlite::Connection::open(&db_path).unwrap();
    let index_sql: Option<String> = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'index' AND name = 'idx_edges_identity'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let sql = index_sql.expect("idx_edges_identity must exist on a fresh DB");
    assert!(sql.contains("UNIQUE"), "index must be UNIQUE: {sql}");
    assert!(sql.contains("source"));
    assert!(sql.contains("target"));
    assert!(sql.contains("kind"));
    assert!(
        sql.contains("IFNULL(line, -1)"),
        "must fold NULL line: {sql}"
    );
    assert!(sql.contains("IFNULL(col, -1)"), "must fold NULL col: {sql}");
}

fn sqlite_schema(db_path: &Path) -> String {
    let conn = rusqlite::Connection::open(db_path).unwrap();
    let mut stmt = conn
        .prepare("SELECT name, type, sql FROM sqlite_master WHERE sql IS NOT NULL ORDER BY rowid")
        .unwrap();
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    let mut raw = String::new();
    for (name, kind, sql) in rows {
        raw.push_str(&sql);
        if kind == "table" && sql.starts_with("CREATE VIRTUAL TABLE") {
            let mut col_stmt = conn
                .prepare("SELECT name FROM pragma_table_info(?1)")
                .unwrap();
            let cols = col_stmt
                .query_map([&name], |row| row.get::<_, String>(0))
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap()
                .join(",");
            raw.push_str(&format!("\n/* {name}({cols}) */"));
        }
        raw.push_str(";\n");
    }
    raw
}

fn schema_version_count(conn: &rusqlite::Connection) -> i64 {
    conn.query_row("SELECT COUNT(*) FROM schema_versions", [], |row| row.get(0))
        .unwrap()
}

fn normalize_schema(schema: &str) -> String {
    schema
        .split(';')
        .map(normalize_statement)
        .filter(|statement| !statement.is_empty())
        .collect::<Vec<_>>()
        .join(";\n")
        + ";\n"
}

fn normalize_statement(statement: &str) -> String {
    statement
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
        .replace("CREATE TABLE IF NOT EXISTS ", "CREATE TABLE ")
        .replace("CREATE INDEX IF NOT EXISTS ", "CREATE INDEX ")
        .replace(
            "CREATE VIRTUAL TABLE IF NOT EXISTS ",
            "CREATE VIRTUAL TABLE ",
        )
        .replace("CREATE TRIGGER IF NOT EXISTS ", "CREATE TRIGGER ")
}

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new() -> Self {
        let name = format!(
            "rem-graph-store-schema-parity-{}-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
