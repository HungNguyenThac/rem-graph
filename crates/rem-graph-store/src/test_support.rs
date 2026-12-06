//! Test-only helpers for materializing state-gated index fixtures.

use std::fs::OpenOptions;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use rem_graph_core::IndexPaths;

use crate::{
    CURRENT_EXTRACTION_VERSION, EXTRACTION_VERSION_KEY, IndexLease, StatePhase, Store,
    publish_index_state,
};

/// Complete a freshly created or copied SQLite fixture as a readable `Current`
/// namespace.
///
/// Production code must never repair a database artifact that lacks its state
/// protocol. Tests, however, frequently construct the SQLite bytes directly.
/// This feature-gated helper gives those fixtures the same permanent lock,
/// extraction stamp, and monotonic `Building -> Current` state publication that
/// a successful rebuild would leave behind, without weakening any production
/// read gate.
pub fn finalize_current_test_fixture(paths: &IndexPaths) -> Result<()> {
    let db = paths.current_db();
    ensure!(
        db.is_file(),
        "test fixture database does not exist at {}",
        db.display()
    );

    let lock_path = paths.permanent_lock();
    if !lock_path.exists() {
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&lock_path)
            .with_context(|| format!("create test fixture lock {}", lock_path.display()))?;
        lock.sync_all()
            .with_context(|| format!("sync test fixture lock {}", lock_path.display()))?;
    }

    let lease = IndexLease::acquire_exclusive_existing(
        paths,
        Instant::now() + Duration::from_secs(5),
        || false,
    )
    .context("acquire test fixture lease")?;

    let store = Store::open(&db).context("open test fixture database")?;
    store
        .set_project_metadata(
            EXTRACTION_VERSION_KEY,
            &CURRENT_EXTRACTION_VERSION.to_string(),
        )
        .context("stamp test fixture extraction version")?;
    store
        .restore_default_pragmas()
        .context("checkpoint test fixture database")?;
    drop(store);

    publish_index_state(paths, &lease, StatePhase::Building)
        .context("publish test fixture Building state")?;
    publish_index_state(paths, &lease, StatePhase::Current)
        .context("publish test fixture Current state")?;
    Ok(())
}

/// Inspect a checkpointed, inactive fixture without creating SQLite sidecars.
pub fn open_immutable_fixture(db: &std::path::Path) -> Result<rusqlite::Connection> {
    let uri = crate::connection::read_only_file_uri(db).context("invalid fixture database path")?;
    Ok(rusqlite::Connection::open_with_flags(
        format!("{uri}&immutable=1"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )?)
}

/// Check the epoch invariants of the layered store at `db` (design S3), over
/// its physical tables:
///
/// - no row or hide record of a layer is born or died after the layer's epoch,
///   except at its working epoch while it is mid-sync;
/// - a row or hide record that died, died after it was born;
/// - a rid has at most one live hide record per layer;
/// - layer-local metadata is never versioned: no such row died or is hidden;
/// - (S4) a pin names an existing, active ancestor at or before its epoch, so
///   a layer being removed is pinned by nobody;
/// - (S4) no row, hide record, stat or pin belongs to a layer the store no
///   longer has.
pub fn check_layer_invariants(db: &std::path::Path) -> Result<()> {
    let conn =
        rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let count = |sql: &str| -> Result<i64> { Ok(conn.query_row(sql, [], |r| r.get(0))?) };
    let after_epoch = |col: &str| {
        format!(
            "{col} IS NOT NULL AND {col} > (SELECT epoch FROM layers l WHERE l.id = t.layer) \
             AND {col} IS NOT (SELECT working_epoch FROM layers l WHERE l.id = t.layer)"
        )
    };
    let local = crate::lens::LAYER_LOCAL
        .iter()
        .map(|k| format!("'{k}'"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut tables: Vec<String> = conn
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE 'l\\_%' ESCAPE '\\'",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    tables.push("hidden".to_string());
    for table in &tables {
        // Layer-local metadata is written at the working epoch of a sync that
        // may change no content, and no other layer ever reads it.
        let versioned = if table == "l_project_metadata" {
            format!(" AND key NOT IN ({local})")
        } else {
            String::new()
        };
        let bad = count(&format!(
            "SELECT count(*) FROM {table} t WHERE (({}) OR ({}) OR died <= born){versioned}",
            after_epoch("born"),
            after_epoch("died")
        ))?;
        ensure!(
            bad == 0,
            "{table}: {bad} row(s) born or died past their layer's epoch, or died before born"
        );
    }
    let twins = count(
        "SELECT count(*) FROM (SELECT 1 FROM hidden WHERE died IS NULL \
         GROUP BY tbl, rid, layer HAVING count(*) > 1)",
    )?;
    ensure!(
        twins == 0,
        "{twins} rid(s) with two live hide records in one layer"
    );
    let versioned = count(&format!(
        "SELECT count(*) FROM l_project_metadata p WHERE key IN ({local}) AND (died IS NOT NULL \
         OR EXISTS (SELECT 1 FROM hidden h WHERE h.tbl = 7 AND h.rid = p.rid))"
    ))?;
    ensure!(
        versioned == 0,
        "{versioned} layer-local metadata row(s) died or hidden"
    );
    let bad_pins = count(
        "SELECT count(*) FROM layer_lens v LEFT JOIN layers a ON a.id = v.ancestor \
         WHERE a.id IS NULL OR a.status <> 'active' OR v.pin > a.epoch \
         OR NOT EXISTS (SELECT 1 FROM layers l WHERE l.id = v.layer)",
    )?;
    ensure!(
        bad_pins == 0,
        "{bad_pins} pin(s) on a missing or inactive ancestor, past its epoch, or of a missing layer"
    );
    tables.push("file_stats".to_string());
    for table in &tables {
        let orphans = count(&format!(
            "SELECT count(*) FROM {table} t WHERE NOT EXISTS (SELECT 1 FROM layers l WHERE l.id = t.layer)"
        ))?;
        ensure!(
            orphans == 0,
            "{table}: {orphans} row(s) of a layer the store no longer has"
        );
    }
    Ok(())
}

/// Add a child layer of `parent` for `branch` to the store `store` reads, as
/// `rem-graph init --parent` does before its first sync, without the state
/// protocol: for tests that drive several layers of one store
/// ([`Store::open_layer`]).
pub fn add_child_layer(store: &Store, branch: &str, parent: i64) -> Result<i64> {
    Ok(crate::lens::create_child_layer(
        store.connection(),
        branch,
        std::path::Path::new(branch),
        parent,
    )?)
}
