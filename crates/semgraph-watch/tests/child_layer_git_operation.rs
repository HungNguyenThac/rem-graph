//! A child layer is what its branch holds: while git merges or rebases that
//! branch, its files may carry conflict markers, so no sync of the layer may
//! write. The watcher syncs by path list, not through the whole-project entry
//! point, so both entry points must refuse. And a sync of the layer that
//! stopped after it wrote is redone from the layer's pins (S9.1b).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use semgraph_core::IndexPaths;
use semgraph_core::index_paths::{LAYER_LINK_FILE, LayerLink, ROOT_LAYER};
use semgraph_store::{IndexLease, RebuildKind, Store, StoreWriteOpen, StoreWritePurpose};
use semgraph_watch::{sync_changed_paths, sync_project_once};

const GIT_ENV: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_NAMESPACE",
    "GIT_PREFIX",
];

fn git(dir: &Path, args: &[&str]) {
    let mut cmd = Command::new("git");
    for name in GIT_ENV {
        cmd.env_remove(name);
    }
    let out = cmd
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn write(root: &Path, path: &str, body: &str) {
    let full = root.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, body).unwrap();
}

/// Row count and highest rowid of every graph table: any write moves one.
fn footprint(db: &Path) -> Vec<(String, i64, i64)> {
    let conn =
        rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    [
        "l_files",
        "l_nodes",
        "l_edges",
        "l_unresolved_refs",
        "l_project_metadata",
    ]
    .iter()
    .map(|table| {
        let (count, max) = conn
            .query_row(
                &format!("SELECT count(*), coalesce(max(rowid), 0) FROM {table}"),
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        ((*table).to_string(), count, max)
    })
    .collect()
}

struct Fixture {
    base: PathBuf,
    root: PathBuf,
    ticket: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// A root worktree on `main` with its index, and a worktree on `ticket/a/1`
/// that is a child layer of it, synced once.
fn fixture(name: &str) -> Fixture {
    let base = std::env::temp_dir().join(format!("semgraph-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let root = base.join("main");
    let ticket = base.join("ticket");
    fs::create_dir_all(&root).unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    write(&root, ".gitignore", ".semgraph/\n");
    write(
        &root,
        "src/app.ts",
        "export function app(): number {\n  return 1;\n}\n",
    );
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "base"]);

    let root_paths = IndexPaths::resolve(&root, None).unwrap();
    semgraph_store::begin_full_rebuild(
        &root_paths,
        RebuildKind::Reindex,
        Instant::now() + Duration::from_secs(30),
        || false,
    )
    .unwrap()
    .open_store()
    .unwrap()
    .finish()
    .unwrap();
    sync_project_once(&root).unwrap();

    git(
        &root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "ticket/a/1",
            ticket.to_str().unwrap(),
        ],
    );
    let ticket = ticket.canonicalize().unwrap();
    let lease = IndexLease::acquire_exclusive_existing(
        &root_paths,
        Instant::now() + Duration::from_secs(30),
        || false,
    )
    .unwrap();
    let StoreWriteOpen::Current(store) =
        Store::open_for_write(&root_paths, lease, StoreWritePurpose::CurrentMutation).unwrap()
    else {
        panic!("the root index is not current");
    };
    store
        .create_child_layer("refs/heads/ticket/a/1", &ticket, ROOT_LAYER)
        .unwrap();
    store.finish_current_mutation().unwrap();
    let own = IndexPaths::resolve_unlinked(&ticket, None).unwrap();
    fs::create_dir_all(own.own_root()).unwrap();
    fs::write(
        own.own_root().join(LAYER_LINK_FILE),
        serde_json::to_vec(&LayerLink {
            root_project: root.canonicalize().unwrap(),
        })
        .unwrap(),
    )
    .unwrap();
    sync_project_once(&ticket).unwrap();
    Fixture { base, root, ticket }
}

#[test]
fn a_layer_mid_merge_or_rebase_refuses_a_path_sync() {
    let fx = fixture("layer-git-op");
    let paths = IndexPaths::resolve(&fx.ticket, None).unwrap();
    assert!(paths.is_child_layer());
    let db = paths.current_db();
    let git_dir = fx.root.join(".git/worktrees/ticket");
    let conflicted = "src/app.ts";

    for (marker, operation) in [("MERGE_HEAD", "a merge"), ("rebase-merge", "a rebase")] {
        if marker == "MERGE_HEAD" {
            fs::write(
                git_dir.join(marker),
                "0000000000000000000000000000000000000000\n",
            )
            .unwrap();
        } else {
            fs::create_dir_all(git_dir.join(marker)).unwrap();
            fs::write(
                git_dir.join(marker).join("head-name"),
                "refs/heads/ticket/a/1\n",
            )
            .unwrap();
        }
        write(
            &fx.ticket,
            conflicted,
            "<<<<<<< HEAD\nexport function app(): number {\n=======\nexport function ours(): number {\n>>>>>>> other\n  return 1;\n}\n",
        );
        let before = footprint(&db);
        let error = sync_changed_paths(&fx.ticket, &db, [conflicted]).unwrap_err();
        assert!(
            format!("{error:#}").contains(&format!("middle of {operation}")),
            "{error:#}"
        );
        assert!(
            error
                .downcast_ref::<semgraph_watch::GitOperationInProgress>()
                .is_some(),
            "the refusal is typed: {error:#}"
        );
        assert_eq!(
            before,
            footprint(&db),
            "{marker}: the layer must not change"
        );
        let _ = fs::remove_file(git_dir.join(marker));
        let _ = fs::remove_dir_all(git_dir.join(marker));
    }

    // Once git finishes, the same path syncs.
    write(
        &fx.ticket,
        conflicted,
        "export function resolved(): number {\n  return 2;\n}\n",
    );
    let before = footprint(&db);
    sync_changed_paths(&fx.ticket, &db, [conflicted]).unwrap();
    assert_ne!(before, footprint(&db), "the resolved file is indexed");
}

/// The function names the ticket's layer sees in `path`.
fn ticket_names(paths: &IndexPaths, path: &str) -> Vec<String> {
    let store =
        Store::open_for_read(paths, Instant::now() + Duration::from_secs(30), || false).unwrap();
    let mut names = store
        .nodes_by_file_path(path)
        .unwrap()
        .into_iter()
        .filter(|node| node.kind == semgraph_core::types::NodeKind::Function)
        .map(|node| node.name)
        .collect::<Vec<_>>();
    names.sort();
    names
}

/// S9.1b: a sync of a child layer stopped after it removed the rows of a file
/// its branch did not change, before it wrote them again: the file's row
/// still matches the worktree, so only a sync redone from the layer's pins
/// brings them back. The redo keeps the pins.
#[test]
fn a_sync_that_stopped_after_it_wrote_is_redone_from_the_pins() {
    let fx = fixture("layer-redo");
    let paths = IndexPaths::resolve(&fx.ticket, None).unwrap();
    let db = paths.current_db();
    assert_eq!(ticket_names(&paths, "src/app.ts"), ["app"]);
    let pins = || {
        rusqlite::Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap()
            .query_row("SELECT group_concat(pin) FROM layer_lens", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap()
    };
    let pinned = pins();

    // What a sync that stopped midway leaves: its mark, the file's nodes
    // gone, and the layer mid-sync.
    let lease = IndexLease::acquire_exclusive_existing(
        &paths,
        Instant::now() + Duration::from_secs(30),
        || false,
    )
    .unwrap();
    let StoreWriteOpen::Current(store) =
        Store::open_for_write(&paths, lease, StoreWritePurpose::IncrementalSync).unwrap()
    else {
        panic!("the ticket's index is not current");
    };
    store.note_sync_writes().unwrap();
    store
        .connection()
        .execute("DELETE FROM nodes WHERE file_path = 'src/app.ts'", [])
        .unwrap();
    store.finish_current_mutation().unwrap();
    assert!(ticket_names(&paths, "src/app.ts").is_empty());

    sync_project_once(&fx.ticket).unwrap();
    assert_eq!(ticket_names(&paths, "src/app.ts"), ["app"]);
    assert_eq!(pins(), pinned);
    assert!(!Store::layer_mid_sync(&paths));
}
