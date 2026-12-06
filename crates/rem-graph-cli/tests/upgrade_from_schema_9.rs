//! Upgrading an index written before the layered store.
//!
//! `tests/fixtures/upgrade_schema_9/rem-graph.db` is the schema-9 database a
//! release build of 3878d52 (extraction version 22) wrote for the mini corpus.
//! Its tables are the plain ones every schema before 11 had. The layered store
//! has no in-place path from them, which is why schema 11 moved the extraction
//! version: such an index reads as outdated and the next sync rebuilds it from
//! source. A namespace that claims to be current over such a database is
//! refused: never migrated, never served, never changed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use rem_graph_bench::oracle::{canonicalize_db, diff_canonical};
use rem_graph_core::IndexPaths;
use rem_graph_store::migrations::CURRENT_SCHEMA_VERSION;
use rem_graph_store::{
    CURRENT_EXTRACTION_VERSION, CURRENT_STORAGE_PROTOCOL, ExtractionStatus, Store, checksum_hex,
};

/// The extraction version of every release that wrote the pre-layer tables at
/// schema 9 or 10.
const PRE_LAYER_EXTRACTION_VERSION: u64 = 22;

/// The edit: one line above everything `src/app.ts` imports from it.
const MATH_EDITED: &str = "// one line down\nexport function add(left: number, right: number): number {\n  return left + right;\n}\n\nexport class Counter {\n  private value = 0;\n\n  increment(step: number = 1): number {\n    this.value = add(this.value, step);\n    return this.value;\n  }\n}\n";

#[test]
fn cli_sync_rebuilds_an_index_from_before_the_layered_store() {
    let dir = TestDir::new("cli");
    let project = plant_schema_9_index(&dir, PRE_LAYER_EXTRACTION_VERSION);
    fs::write(project.join("src/math.ts"), MATH_EDITED).unwrap();

    let status = cli(&["status", path_str(&project), "--json"]);
    assert!(status.ok, "status failed: {}", status.stderr);
    let json: serde_json::Value = serde_json::from_str(&status.stdout).expect("status JSON");
    assert_eq!(
        json["extractionStatus"], "outdated",
        "a pre-layer index must read as outdated: {}",
        status.stdout
    );

    let sync = cli(&["sync", path_str(&project)]);
    assert!(
        sync.ok,
        "sync over a pre-layer index failed:\nstdout:\n{}\nstderr:\n{}",
        sync.stdout, sync.stderr
    );

    let paths = index_paths(&project);
    assert_eq!(Store::extraction_status(&paths), ExtractionStatus::Current);
    assert_eq!(
        schema_version(&open_immutable(&paths.current_db())),
        CURRENT_SCHEMA_VERSION
    );
    let peer_dir = TestDir::new("cli-fresh");
    let peer = peer_dir.path().join("project");
    copy_tree(&mini_fixture(), &peer);
    fs::write(peer.join("src/math.ts"), MATH_EDITED).unwrap();
    let init = cli(&["init", path_str(&peer)]);
    assert!(init.ok, "fresh init failed: {}", init.stderr);
    let rebuilt = canonicalize_db(&paths.current_db()).expect("canonicalize rebuilt index");
    let fresh =
        canonicalize_db(&index_paths(&peer).current_db()).expect("canonicalize fresh index");
    if let Err(report) = diff_canonical(&fresh, &rebuilt, None) {
        panic!("the rebuilt index differs from a fresh init:\n{report}");
    }
}

#[test]
fn a_pre_layer_database_published_as_current_is_refused_untouched() {
    let dir = TestDir::new("refused");
    let project = plant_schema_9_index(&dir, CURRENT_EXTRACTION_VERSION);
    fs::write(project.join("src/math.ts"), MATH_EDITED).unwrap();
    let db = index_paths(&project).current_db();
    let before = fs::read(&db).unwrap();

    let sync = cli(&["sync", path_str(&project)]);
    assert!(
        !sync.ok,
        "sync over a pre-layer database must not succeed:\n{}",
        sync.stdout
    );
    let search = cli(&["search", "add", "-p", path_str(&project)]);
    assert!(
        !search.ok,
        "a pre-layer database must not be served: {}",
        search.stdout
    );
    assert_eq!(fs::read(&db).unwrap(), before, "the database is unchanged");
}

/// Copy the mini corpus into `dir`, create a namespace with the current binary,
/// then replace its database with the schema-9 one and publish it as a current
/// index of `extraction_version`.
fn plant_schema_9_index(dir: &TestDir, extraction_version: u64) -> PathBuf {
    let project = dir.path().join("project");
    copy_tree(&mini_fixture(), &project);
    let init = cli(&["init", path_str(&project)]);
    assert!(init.ok, "init failed: {}", init.stderr);

    let paths = index_paths(&project);
    let db = paths.current_db();
    for sidecar in ["-wal", "-shm"] {
        let _ = fs::remove_file(PathBuf::from(format!("{}{sidecar}", db.display())));
    }
    fs::copy(schema_9_database(), &db).expect("plant the schema-9 database");
    stage_state_slot(
        &paths,
        2,
        CURRENT_STORAGE_PROTOCOL,
        extraction_version,
        "current",
    );
    assert_eq!(
        schema_version(&open_immutable(&db)),
        9,
        "the fixture is a schema-9 index"
    );
    project
}

fn schema_version(conn: &rusqlite::Connection) -> i64 {
    conn.query_row("SELECT MAX(version) FROM schema_versions", [], |row| {
        row.get(0)
    })
    .expect("schema version")
}

/// `immutable=1` takes no lock and leaves no `-wal`/`-shm` beside the index.
fn open_immutable(db: &Path) -> rusqlite::Connection {
    rusqlite::Connection::open_with_flags(
        format!("{}?immutable=1", sqlite_file_uri(db)),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
    .expect("open index")
}

/// `path` as an absolute SQLite `file:` URI: a Windows verbatim prefix (`\\?\`)
/// is dropped and every byte outside the unreserved set is percent-encoded.
fn sqlite_file_uri(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let text = text.strip_prefix("//?/").unwrap_or(&text);
    let mut uri = String::from("file://");
    if !text.starts_with('/') {
        uri.push('/');
    }
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~:".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

fn mini_fixture() -> PathBuf {
    workspace_root().join("crates/rem-graph-bench/fixtures/mini")
}

fn schema_9_database() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/upgrade_schema_9/rem-graph.db")
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("rem-graph-cli is under crates/")
        .to_path_buf()
}

fn index_paths(project: &Path) -> IndexPaths {
    IndexPaths::resolve(project, None).expect("resolve index paths")
}

fn path_str(path: &Path) -> &str {
    path.to_str().expect("utf-8 test path")
}

/// Author one authoritative state slot and remove its companion, the same way
/// `upgrade_from_v054.rs` stages protocol records.
fn stage_state_slot(
    paths: &IndexPaths,
    sequence: u64,
    storage_protocol: u64,
    extraction_version: u64,
    phase: &str,
) {
    let identity = paths.project_identity();
    let checksum = checksum_hex(
        sequence,
        storage_protocol,
        extraction_version,
        phase,
        identity,
    );
    let body = format!(
        "{{\"sequence\":{sequence},\"storageProtocol\":{storage_protocol},\
         \"extractionVersion\":{extraction_version},\"phase\":\"{phase}\",\
         \"projectIdentity\":\"{identity}\",\"checksum\":\"{checksum}\"}}\n"
    );
    let [slot0, slot1] = paths.state_slots();
    fs::write(&slot0, body).expect("stage authoritative state slot");
    let _ = fs::remove_file(&slot1);
}

struct Run {
    stdout: String,
    stderr: String,
    ok: bool,
}

fn cli(args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(args)
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_NO_WATCH", "1")
        .env_remove("REM_GRAPH_DIR")
        .output()
        .expect("run rem-graph binary");
    Run {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        ok: output.status.success(),
    }
}

fn copy_tree(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to);
        } else {
            fs::copy(&from, &to).unwrap();
        }
    }
}

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "rem-graph-upgrade-schema-9-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
