//! Child layers of a shared index (design `layered-index-store.md`, S2: a
//! child layer on a parent; S3: a parent that syncs while children pin it).
//!
//! Every worktree here is a git worktree of one repository. A child layer is
//! checked against an independent index of a worktree with the same tree:
//! `graph_diff` of the two must be empty (criteria 1a, 1b), and two tickets of
//! one parent never see each other's rows (criterion 5). The rest covers the
//! three checks a child makes when it opens the store and the preconditions
//! of `init --parent` (G1).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use semgraph_bench::oracle::{CanonicalDb, canonicalize_db_at, diff_canonical};

const MATH: &str = "export function add(left: number, right: number): number {\n  return left + right;\n}\n\nexport class Counter {\n  private value = 0;\n\n  increment(step: number = 1): number {\n    this.value = add(this.value, step);\n    return this.value;\n  }\n}\n";
const APP: &str = "import { Counter, add } from './math';\nimport { twice } from './util';\n\nexport function runDemo(): number {\n  const counter = new Counter();\n  counter.increment(add(1, twice(2)));\n  return counter.increment();\n}\n";
const UTIL: &str = "import { add } from './math';\n\nexport function twice(x: number): number {\n  return add(x, x);\n}\n";
const OLD: &str = "export function legacy(): number {\n  return 1;\n}\n";
const GREETER: &str = "def greet(name):\n    return 'hi ' + name\n";

/// A ticket's change: one edit that moves every declaration of `math.ts`
/// (so the files that import it resolve again), one edited dependent, one
/// added file and one deleted file.
fn ticket_change(tree: &Path) {
    write(
        tree,
        "src/math.ts",
        &format!(
            "// ticket\n{MATH}\nexport function sub(a: number, b: number): number {{\n  return add(a, -b);\n}}\n"
        ),
    );
    write(
        tree,
        "src/util.ts",
        "import { add, sub } from './math';\n\nexport function twice(x: number): number {\n  return sub(add(x, x), 0);\n}\n",
    );
    write(
        tree,
        "src/extra.ts",
        "import { twice } from './util';\n\nexport function quad(x: number): number {\n  return twice(twice(x));\n}\n",
    );
    fs::remove_file(tree.join("src/old.ts")).unwrap();
}

/// A buffer's change, under the tickets of a three-layer chain.
fn buffer_change(tree: &Path) {
    write(
        tree,
        "src/util.ts",
        &format!(
            "{UTIL}\nexport function thrice(x: number): number {{\n  return add(twice(x), x);\n}}\n"
        ),
    );
}

/// Another ticket's change, disjoint from [`ticket_change`].
fn other_change(tree: &Path) {
    write(
        tree,
        "src/app.ts",
        &format!("{APP}\nexport function onlyInOther(): number {{\n  return runDemo();\n}}\n"),
    );
}

fn write(tree: &Path, path: &str, body: &str) {
    let path = tree.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

struct Repo {
    base: PathBuf,
}

impl Repo {
    /// A repository whose `master` worktree holds the base tree, committed.
    fn new(label: &str) -> Self {
        let base = std::env::temp_dir().join(format!(
            "semgraph-layers-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(base.join("master")).unwrap();
        let repo = Self {
            base: base.canonicalize().unwrap(),
        };
        let master = repo.path("master");
        for (path, body) in [
            ("src/math.ts", MATH),
            ("src/app.ts", APP),
            ("src/util.ts", UTIL),
            ("src/old.ts", OLD),
            ("tools/greeter.py", GREETER),
        ] {
            write(&master, path, body);
        }
        git(&master, &["init", "-q", "-b", "main"]);
        git(&master, &["add", "."]);
        git(
            &master,
            &[
                "-c",
                "user.email=t@example.com",
                "-c",
                "user.name=t",
                "commit",
                "-qm",
                "base",
            ],
        );
        repo
    }

    fn path(&self, name: &str) -> PathBuf {
        self.base.join(name)
    }

    /// A new worktree on a new branch `name` at the base commit.
    fn worktree(&self, name: &str) -> PathBuf {
        self.worktree_on(name, name, "main")
    }

    /// A new worktree `dir` on a new branch `branch` made at `from`.
    fn worktree_on(&self, dir: &str, branch: &str, from: &str) -> PathBuf {
        let path = self.path(dir);
        git(
            &self.path("master"),
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                branch,
                path.to_str().unwrap(),
                from,
            ],
        );
        path.canonicalize().unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .status()
        .expect("run git");
    assert!(status.success(), "git {args:?} failed in {}", dir.display());
}

struct Run {
    stdout: String,
    stderr: String,
    ok: bool,
}

fn semgraph(args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_semgraph"))
        .args(args)
        .env("SEMGRAPH_SEMANTIC", "0")
        .env_remove("SEMGRAPH_DIR")
        .output()
        .expect("run semgraph");
    Run {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        ok: output.status.success(),
    }
}

#[track_caller]
fn ok(args: &[&str]) -> Run {
    let run = semgraph(args);
    assert!(
        run.ok,
        "semgraph {args:?} failed: stdout={} stderr={}",
        run.stdout, run.stderr
    );
    run
}

/// Run `args`, which must fail, and return its stderr.
#[track_caller]
fn refused(args: &[&str]) -> String {
    let run = semgraph(args);
    assert!(
        !run.ok,
        "semgraph {args:?} succeeded: stdout={} stderr={}",
        run.stdout, run.stderr
    );
    run.stderr
}

fn s(path: &Path) -> &str {
    path.to_str().unwrap()
}

/// Whether `semgraph search` in `worktree` lists a symbol named `name`
/// (a result line is `<kind>  <name>`; search also lists near matches).
fn finds(worktree: &Path, name: &str) -> bool {
    ok(&["search", name, "-p", s(worktree)])
        .stdout
        .lines()
        .any(|line| line.split_whitespace().nth(1) == Some(name))
}

fn init_parent(child: &Path, parent: &Path) -> Run {
    ok(&["init", "--parent", s(parent), s(child)])
}

/// Commit everything in `dir`.
fn commit(dir: &Path, message: &str) {
    git(dir, &["add", "-A"]);
    git(
        dir,
        &[
            "-c",
            "user.email=t@example.com",
            "-c",
            "user.name=t",
            "commit",
            "-qm",
            message,
        ],
    );
}

/// The store row of the layer of the branch `worktree` has checked out, as
/// `(id, parent_id)`, read without touching the store in `root`.
fn layer_row(root: &Path, worktree: &Path) -> (i64, i64) {
    let output = Command::new("git")
        .arg("-C")
        .arg(worktree)
        .args(["symbolic-ref", "HEAD"])
        .output()
        .unwrap();
    let branch = String::from_utf8(output.stdout).unwrap().trim().to_string();
    let conn = rusqlite::Connection::open_with_flags(
        format!(
            "file:{}?immutable=1",
            root.join(".semgraph/semgraph.db").display()
        ),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
    .unwrap();
    conn.query_row(
        "SELECT id, parent_id FROM layers WHERE branch = ?1",
        [&branch],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap_or_else(|error| panic!("no layer for {branch}: {error}"))
}

fn layer_of(root: &Path, worktree: &Path) -> i64 {
    layer_row(root, worktree).0
}

/// What `layer` of the store in `root` sees, read from a copy of the store
/// (canonicalizing opens it for write).
fn view(root: &Path, layer: i64) -> CanonicalDb {
    let copy = std::env::temp_dir().join(format!(
        "semgraph-layers-view-{}-{}.db",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::copy(root.join(".semgraph/semgraph.db"), &copy).unwrap();
    let graph = canonicalize_db_at(&copy, layer).unwrap();
    for suffix in ["", "-wal", "-shm"] {
        let _ = fs::remove_file(format!("{}{suffix}", copy.display()));
    }
    graph
}

/// The graph of an independent index of `worktree`.
fn independent(worktree: &Path) -> CanonicalDb {
    ok(&["init", s(worktree)]);
    view(worktree, 1)
}

#[track_caller]
fn assert_same(expected: &CanonicalDb, actual: &CanonicalDb, what: &str) {
    if let Err(diff) = diff_canonical(expected, actual, None) {
        panic!("{what}: {diff:?}");
    }
}

/// The paths whose bytes differ between two [`snapshot`]s.
fn changed(
    before: &BTreeMap<PathBuf, Vec<u8>>,
    after: &BTreeMap<PathBuf, Vec<u8>>,
) -> Vec<PathBuf> {
    before
        .keys()
        .chain(after.keys())
        .filter(|path| before.get(*path) != after.get(*path))
        .cloned()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Every file under `dir` with its bytes, to prove a refused command changed
/// nothing.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        let Ok(entries) = fs::read_dir(&next) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                files.insert(path.clone(), fs::read(&path).unwrap_or_default());
            }
        }
    }
    files
}

/// Criterion 1a: a ticket that differs from master in a few files sees what
/// an independent index of its tree sees, and master's view does not move.
#[test]
fn a_ticket_layer_matches_an_independent_index_of_its_tree() {
    let repo = Repo::new("ticket");
    let master = repo.path("master");
    let ticket = repo.worktree("ticket");
    let control = repo.worktree("control");
    ok(&["init", s(&master)]);
    let master_before = view(&master, 1);

    let created = init_parent(&ticket, &master);
    assert!(
        created.stdout.contains("0 reindexed"),
        "an unchanged tree inherits every file: {}",
        created.stdout
    );
    let layer = layer_of(&master, &ticket);
    assert_same(&master_before, &view(&master, layer), "a fresh layer");

    ticket_change(&ticket);
    let synced = ok(&["sync", s(&ticket)]);
    assert!(synced.stdout.contains("1 removed"), "{}", synced.stdout);
    ticket_change(&control);
    assert_same(
        &independent(&control),
        &view(&master, layer),
        "the ticket against an independent index of the same tree",
    );
    assert_same(
        &master_before,
        &view(&master, 1),
        "master after the ticket's sync",
    );

    // The CLI reads of each worktree answer from its own layer.
    assert!(finds(&ticket, "quad"));
    assert!(!finds(&master, "quad"));
    assert!(finds(&master, "legacy"));
    assert!(!finds(&ticket, "legacy"));

    // A sync with nothing to do is a no-op for the ticket too.
    assert!(ok(&["sync", s(&ticket)]).stdout.contains("0 reindexed"));
    assert_same(
        &view(&control, 1),
        &view(&master, layer),
        "the ticket after a second sync",
    );
}

/// Criteria 1b and 5: master, buffer, two tickets of the buffer. Each layer
/// sees its own tree, and neither ticket sees the other's rows.
#[test]
fn a_three_layer_chain_isolates_each_layer() {
    let repo = Repo::new("chain");
    let master = repo.path("master");
    let buffer = repo.worktree("buffer");
    let ticket = repo.worktree("ticket");
    let other = repo.worktree("other");
    ok(&["init", s(&master)]);

    // The buffer changes before its tickets pin it.
    init_parent(&buffer, &master);
    buffer_change(&buffer);
    ok(&["sync", s(&buffer)]);
    for tree in [&ticket, &other] {
        buffer_change(tree);
    }
    init_parent(&ticket, &buffer);
    init_parent(&other, &buffer);
    ticket_change(&ticket);
    other_change(&other);
    ok(&["sync", s(&ticket)]);
    ok(&["sync", s(&other)]);

    let control_buffer = repo.worktree("control-buffer");
    buffer_change(&control_buffer);
    let control_ticket = repo.worktree("control-ticket");
    buffer_change(&control_ticket);
    ticket_change(&control_ticket);
    let control_other = repo.worktree("control-other");
    buffer_change(&control_other);
    other_change(&control_other);
    let control_master = repo.worktree("control-master");

    assert_same(&independent(&control_master), &view(&master, 1), "master");
    assert_same(
        &independent(&control_buffer),
        &view(&master, layer_of(&master, &buffer)),
        "buffer",
    );
    assert_same(
        &independent(&control_ticket),
        &view(&master, layer_of(&master, &ticket)),
        "ticket of the buffer",
    );
    assert_same(
        &independent(&control_other),
        &view(&master, layer_of(&master, &other)),
        "other ticket of the buffer",
    );

    // Criterion 5, through the CLI: what one ticket adds, the other never sees.
    assert!(finds(&ticket, "quad"));
    assert!(!finds(&other, "quad"));
    assert!(finds(&other, "onlyInOther"));
    assert!(!finds(&ticket, "onlyInOther"));
    // The buffer's `thrice`: the other ticket inherits it, the ticket that
    // rewrote `util.ts` hides it, and master never had it.
    assert!(finds(&other, "thrice"));
    assert!(!finds(&ticket, "thrice"));
    assert!(!finds(&master, "thrice"));

    // S3: a buffer with children syncs; its tickets keep the buffer they
    // pinned, and a ticket made afterwards pins the new one.
    write(&buffer, "src/late.ts", LATE);
    let tickets = [layer_of(&master, &ticket), layer_of(&master, &other)];
    let before: Vec<_> = tickets.iter().map(|layer| view(&master, *layer)).collect();
    let master_before = view(&master, 1);
    ok(&["sync", s(&buffer)]);
    invariants(&master);
    for (layer, graph) in tickets.iter().zip(&before) {
        assert_same(
            graph,
            &view(&master, *layer),
            &format!("ticket {layer} after its buffer synced"),
        );
    }
    assert_same(
        &master_before,
        &view(&master, 1),
        "master after the buffer synced",
    );
    write(&control_buffer, "src/late.ts", LATE);
    ok(&["sync", s(&control_buffer)]);
    assert_same(
        &view(&control_buffer, 1),
        &view(&master, layer_of(&master, &buffer)),
        "the buffer after its sync",
    );
    let third = repo.worktree("third");
    buffer_change(&third);
    write(&third, "src/late.ts", LATE);
    init_parent(&third, &buffer);
    assert_same(
        &view(&control_buffer, 1),
        &view(&master, layer_of(&master, &third)),
        "a ticket made after the buffer synced",
    );
    assert!(finds(&third, "late"));
    assert!(!finds(&ticket, "late"));
}

const LATE: &str = "export function late(): number {\n  return 2;\n}\n";

/// Check the epoch invariants of the store in `root`.
#[track_caller]
fn invariants(root: &Path) {
    semgraph_store::test_support::check_layer_invariants(&root.join(".semgraph/semgraph.db"))
        .unwrap();
}

/// `semgraph status --json` of `worktree`.
fn status(worktree: &Path) -> serde_json::Value {
    serde_json::from_str(&ok(&["status", s(worktree), "--json"]).stdout).unwrap()
}

/// `(epoch, working_epoch)` of layer `layer` of the store in `root`.
fn epoch(root: &Path, layer: i64) -> (i64, Option<i64>) {
    let conn = rusqlite::Connection::open_with_flags(
        format!(
            "file:{}?immutable=1",
            root.join(".semgraph/semgraph.db").display()
        ),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
    .unwrap();
    conn.query_row(
        "SELECT epoch, working_epoch FROM layers WHERE id = ?1",
        [layer],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}

/// `layers.head` of layer `layer` of the store in `root`.
fn head(root: &Path, layer: i64) -> Option<String> {
    let conn = rusqlite::Connection::open_with_flags(
        format!(
            "file:{}?immutable=1",
            root.join(".semgraph/semgraph.db").display()
        ),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
    .unwrap();
    conn.query_row("SELECT head FROM layers WHERE id = ?1", [layer], |r| {
        r.get(0)
    })
    .unwrap()
}

/// The commit HEAD of `dir` names.
fn rev(dir: &Path) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// Step `step` of the main branch's history in [`a_root_syncs_while_a_child_pins_it`].
fn master_change(tree: &Path, step: u32) {
    match step {
        1 => {
            write(tree, "src/math.ts", &format!("// moved\n{MATH}"));
            write(
                tree,
                "src/fresh.ts",
                "import { add } from './math';\n\nexport function brandNew(): number {\n  return add(1, 2);\n}\n",
            );
        }
        2 => fs::remove_file(tree.join("tools/greeter.py")).unwrap(),
        _ => write(
            tree,
            "src/fresh.ts",
            "import { add } from './math';\n\nexport function brandNewer(): number {\n  return add(2, 3);\n}\n",
        ),
    }
}

/// Design S3, criteria 1c and 6: the root syncs three times (change, add,
/// delete, change again) while a ticket pins it. The ticket's graph does not
/// move and matches an independent index of its tree; the root's matches an
/// independent index of its own, through search too; a ticket made afterwards
/// pins the new root. A sync that changes no content does not move the epoch.
#[test]
fn a_root_syncs_while_a_child_pins_it() {
    let repo = Repo::new("root-sync");
    let master = repo.path("master");
    let ticket = repo.worktree("ticket");
    let control_ticket = repo.worktree("control-ticket");
    ok(&["init", s(&master)]);
    init_parent(&ticket, &master);
    let layer = layer_of(&master, &ticket);
    ticket_change(&ticket);
    ok(&["sync", s(&ticket)]);
    ticket_change(&control_ticket);
    let ticket_graph = independent(&control_ticket);
    assert_same(&ticket_graph, &view(&master, layer), "the ticket");

    for step in 1..=3 {
        master_change(&master, step);
        commit(&master, &format!("step {step}"));
        ok(&["sync", s(&master)]);
        invariants(&master);
        assert_eq!(epoch(&master, 1), (1 + i64::from(step), None));
        // A pinned layer records the commit it indexed; a leaf does not.
        assert_eq!(head(&master, 1), Some(rev(&master)));
        assert_eq!(head(&master, layer), None);
        assert_same(
            &ticket_graph,
            &view(&master, layer),
            &format!("the ticket after the root's sync {step}"),
        );
    }
    // Made from `main` as it now is.
    let control_master = repo.worktree("control-master");
    assert_same(&independent(&control_master), &view(&master, 1), "the root");
    assert!(finds(&master, "brandNewer"));
    assert!(!finds(&master, "brandNew"));
    assert!(!finds(&master, "greet"));
    assert!(finds(&ticket, "greet"));
    assert!(!finds(&ticket, "brandNewer"));

    // Nothing to do, or only a file's stat: the epoch stays.
    ok(&["sync", s(&master)]);
    let math = master.join("src/math.ts");
    fs::write(&math, fs::read(&math).unwrap()).unwrap();
    ok(&["sync", s(&master)]);
    assert_eq!(epoch(&master, 1), (4, None));

    let ticket_status = status(&ticket);
    assert_eq!(
        ticket_status["pins"],
        serde_json::json!([{"branch": null, "pin": 1, "epoch": 4}])
    );
    assert_eq!(ticket_status["layerDirty"], false);
    let root_status = status(&master);
    assert_eq!(root_status["layerEpoch"], 4);
    assert!(root_status.get("rootNotClean").is_none(), "{root_status}");

    let late = repo.worktree("late");
    init_parent(&late, &master);
    assert_same(
        &view(&control_master, 1),
        &view(&master, layer_of(&master, &late)),
        "a ticket made after the root synced",
    );
    invariants(&master);
}

/// Design S3 (D4): the root of a store with children holds only what the
/// main branch committed. A dirty root worktree, tracked change or untracked
/// file, syncs nothing; without children it syncs as before.
#[test]
fn a_dirty_root_with_children_does_not_sync() {
    let repo = Repo::new("dirty-root");
    let master = repo.path("master");
    let ticket = repo.worktree("ticket");
    ok(&["init", s(&master)]);
    write(&master, "src/draft.ts", "export const draft = 1;\n");
    ok(&["sync", s(&master)]);
    // A single-layer index reports no layer fields.
    assert!(status(&master).get("layerEpoch").is_none());
    assert!(finds(&master, "draft"));
    fs::remove_file(master.join("src/draft.ts")).unwrap();
    let (before, _) = epoch(&master, 1);
    ok(&["sync", s(&master)]);
    // Deleting rows nobody pins leaves no row at the new epoch, yet it moves.
    assert_eq!(epoch(&master, 1), (before + 1, None));
    init_parent(&ticket, &master);

    let store = master.join(".semgraph");
    let before = snapshot(&store);
    write(&master, "src/math.ts", &format!("// dirty\n{MATH}"));
    let error = refused(&["sync", s(&master)]);
    assert!(
        error.contains("uncommitted path(s): src/math.ts"),
        "{error}"
    );
    git(&master, &["checkout", "--", "src/math.ts"]);
    // A config that hides untracked files from `git status` does not hide
    // them from the check: the sync's scan would index them.
    git(&master, &["config", "status.showUntrackedFiles", "no"]);
    write(&master, "src/draft.ts", "export const draft = 1;\n");
    let error = refused(&["sync", s(&master)]);
    assert!(error.contains("src/draft.ts"), "{error}");
    assert_eq!(changed(&before, &snapshot(&store)), Vec::<PathBuf>::new());
    let dirty = status(&master);
    assert!(
        dirty["rootNotClean"]
            .as_str()
            .is_some_and(|reason| reason.contains("src/draft.ts")),
        "{dirty}"
    );

    commit(&master, "draft");
    ok(&["sync", s(&master)]);
    assert!(finds(&master, "draft"));
    assert!(!finds(&ticket, "draft"));
    invariants(&master);
}

/// Design S3: a parent's sync that fails after it began leaves the parent
/// mid-sync. Its children see what they pinned; no layer is pinned on it
/// until a sync finishes, which then gives a new child the parent's tree.
#[cfg(unix)]
#[test]
fn a_failed_parent_sync_leaves_its_children_alone() {
    use std::os::unix::fs::PermissionsExt;

    let repo = Repo::new("parent-fails");
    let master = repo.path("master");
    let buffer = repo.worktree("buffer");
    let ticket = repo.worktree("ticket");
    ok(&["init", s(&master)]);
    init_parent(&buffer, &master);
    init_parent(&ticket, &buffer);
    let buffer_layer = layer_of(&master, &buffer);
    let ticket_layer = layer_of(&master, &ticket);
    let pinned = view(&master, ticket_layer);

    buffer_change(&buffer);
    write(&buffer, "tools/late.py", "def late():\n    return 2\n");
    let tools = buffer.join("tools");
    fs::set_permissions(&tools, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(&tools).is_ok() {
        // Running as root: permissions do not stop the scan.
        fs::set_permissions(&tools, fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    refused(&["sync", s(&buffer)]);
    fs::set_permissions(&tools, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        epoch(&master, buffer_layer).1.is_some(),
        "the buffer is mid-sync"
    );
    invariants(&master);
    assert_same(&pinned, &view(&master, ticket_layer), "the ticket");

    let second = repo.worktree("second");
    let error = refused(&["init", "--parent", s(&buffer), s(&second)]);
    assert!(error.contains("last sync did not finish"), "{error}");
    assert!(error.contains("semgraph sync"), "{error}");
    // Design S4: nor does a child re-anchor on it, and the refusal leaves the
    // child as it was, not mid-sync.
    let before = epoch(&master, ticket_layer);
    let error = refused(&["sync", "--reanchor", s(&ticket)]);
    assert!(error.contains("last sync did not finish"), "{error}");
    assert_eq!(epoch(&master, ticket_layer), before);
    assert_same(&pinned, &view(&master, ticket_layer), "the ticket");

    ok(&["sync", s(&buffer)]);
    assert_eq!(epoch(&master, buffer_layer).1, None);
    assert_same(&pinned, &view(&master, ticket_layer), "the ticket");
    let control = repo.worktree("control");
    buffer_change(&control);
    write(&control, "tools/late.py", "def late():\n    return 2\n");
    let expected = independent(&control);
    assert_same(&expected, &view(&master, buffer_layer), "the buffer");
    buffer_change(&second);
    write(&second, "tools/late.py", "def late():\n    return 2\n");
    init_parent(&second, &buffer);
    assert_same(
        &expected,
        &view(&master, layer_of(&master, &second)),
        "a ticket made after the buffer finished",
    );
    // The ticket has no change of its own: re-anchored, it is the buffer.
    commit(&buffer, "buffer");
    git(&ticket, &["merge", "-q", "--ff-only", "buffer"]);
    ok(&["sync", "--reanchor", s(&ticket)]);
    let root_view = view(&master, buffer_layer);
    assert_same(
        &root_view,
        &view(&master, ticket_layer),
        "the re-anchored ticket",
    );
    invariants(&master);
}

/// Design S4, G4: a buffer re-anchors on `main` while a ticket pins it. The
/// ticket's graph does not move; the buffer matches an independent index of
/// its rebased tree; the ticket, rebased on the buffer and re-anchored, sees
/// the new buffer and holds only its own files.
#[test]
fn a_buffer_reanchors_under_its_ticket() {
    let repo = Repo::new("buffer-reanchor");
    let master = repo.path("master");
    let buffer = repo.worktree("buffer");
    ok(&["init", s(&master)]);
    init_parent(&buffer, &master);
    buffer_change(&buffer);
    commit(&buffer, "buffer");
    ok(&["sync", s(&buffer)]);
    let ticket = repo.worktree_on("ticket", "ticket", "buffer");
    init_parent(&ticket, &buffer);
    ticket_change(&ticket);
    commit(&ticket, "ticket");
    ok(&["sync", s(&ticket)]);
    let (buffer_layer, ticket_layer) = (layer_of(&master, &buffer), layer_of(&master, &ticket));
    let pinned = view(&master, ticket_layer);

    write(&master, "src/late.ts", LATE);
    commit(&master, "main moves");
    ok(&["sync", s(&master)]);
    git(&buffer, &["rebase", "-q", "main"]);
    ok(&["sync", "--reanchor", s(&buffer)]);
    invariants(&master);
    assert_same(
        &pinned,
        &view(&master, ticket_layer),
        "the ticket under the buffer",
    );
    let buffer_control = repo.worktree_on("buffer-control", "buffer-control", "buffer");
    assert_same(
        &independent(&buffer_control),
        &view(&master, buffer_layer),
        "the buffer",
    );
    assert_eq!(own_files(&master, buffer_layer), ["src/util.ts"]);
    assert_eq!(layers_json(&ticket, "ticket")["reanchorDue"], false);

    git(&ticket, &["rebase", "-q", "buffer"]);
    assert_eq!(layers_json(&ticket, "ticket")["reanchorDue"], true);
    ok(&["sync", "--reanchor", s(&ticket)]);
    invariants(&master);
    let ticket_control = repo.worktree_on("ticket-control", "ticket-control", "ticket");
    assert_same(
        &independent(&ticket_control),
        &view(&master, ticket_layer),
        "the ticket",
    );
    assert_eq!(
        own_files(&master, ticket_layer),
        ["src/extra.ts", "src/math.ts", "src/util.ts"]
    );
    assert_eq!(
        dead_rows(&master, buffer_layer),
        0,
        "no pin sees the buffer's old rows"
    );
}

/// Design S4, 3.2: with `[layers] reanchor = "auto"`, a child's sync
/// re-anchors exactly when the signal is on. Ten commits in the ticket while
/// `main` moved do not; after a rebase onto `main`, the next sync does, a
/// watcher's path sync included (it escalates to a full one).
#[test]
fn auto_reanchoring_follows_the_signal_only() {
    let repo = Repo::new("auto");
    let master = repo.path("master");
    let ticket = repo.worktree("ticket");
    ok(&["init", s(&master)]);
    fs::write(
        master.join(".semgraph/config.toml"),
        "[layers]\nreanchor = \"auto\"\n",
    )
    .unwrap();
    init_parent(&ticket, &master);
    let layer = layer_of(&master, &ticket);
    ticket_change(&ticket);
    commit(&ticket, "ticket");
    ok(&["sync", s(&ticket)]);
    other_change(&master);
    write(&master, "src/late.ts", LATE);
    commit(&master, "main moves");
    ok(&["sync", s(&master)]);

    let pin = || status(&ticket)["pins"][0]["pin"].as_i64().unwrap();
    for step in 0..10 {
        write(
            &ticket,
            "src/extra.ts",
            &format!("export function step{step}(): number {{\n  return {step};\n}}\n"),
        );
        commit(&ticket, &format!("step {step}"));
        ok(&["sync", s(&ticket)]);
        assert_eq!(pin(), 1, "commit {step} re-anchored");
    }

    git(&ticket, &["rebase", "-q", "main"]);
    let control = repo.worktree_on("control", "control", "ticket");
    let expected = independent(&control);
    let path_sync = || {
        semgraph_watch::sync_changed_paths(
            &ticket,
            master.join(".semgraph/semgraph.db"),
            ["src/app.ts"],
        )
        .unwrap()
    };
    // While `main` has an unfinished sync, re-anchoring would be refused, so
    // it is not due: the ticket syncs as usual instead of failing.
    let mark_root = |working: Option<i64>| {
        rusqlite::Connection::open(master.join(".semgraph/semgraph.db"))
            .unwrap()
            .execute(
                "UPDATE layers SET working_epoch = ?1 WHERE id = 1",
                [working],
            )
            .unwrap();
    };
    mark_root(Some(3));
    assert_eq!(status(&ticket)["reanchorDue"], false);
    assert_eq!(layers_json(&ticket, "ticket")["reanchorDue"], false);
    path_sync();
    ok(&["sync", s(&ticket)]);
    assert_eq!(pin(), 1);
    mark_root(None);
    path_sync();
    assert_eq!(pin(), 2);
    assert_eq!(
        own_files(&master, layer),
        ["src/extra.ts", "src/math.ts", "src/util.ts"]
    );
    assert_same(
        &expected,
        &view(&master, layer),
        "the ticket re-anchored by its watcher",
    );
    invariants(&master);
}

/// The entry of `branch` in `semgraph layers --json`, run in `dir`.
fn layers_json(dir: &Path, branch: &str) -> serde_json::Value {
    let all: serde_json::Value =
        serde_json::from_str(&ok(&["layers", s(dir), "--json"]).stdout).unwrap();
    all.as_array()
        .unwrap()
        .iter()
        .find(|layer| layer["branch"] == branch)
        .cloned()
        .unwrap_or(serde_json::Value::Null)
}

/// How many rows, hide records, stats and pins of `layer` the store in
/// `root` still has.
fn rows_of(root: &Path, layer: i64) -> i64 {
    let conn = rusqlite::Connection::open_with_flags(
        format!(
            "file:{}?immutable=1",
            root.join(".semgraph/semgraph.db").display()
        ),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
    .unwrap();
    let tables: Vec<String> = conn
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE 'l\\_%' ESCAPE '\\'",
        )
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    tables
        .iter()
        .map(String::as_str)
        .chain(["hidden", "file_stats", "layer_lens", "layers"])
        .map(|table| {
            let column = if table == "layers" { "id" } else { "layer" };
            conn.query_row(
                &format!("SELECT count(*) FROM {table} WHERE {column} = ?1"),
                [layer],
                |r| r.get::<_, i64>(0),
            )
            .unwrap()
        })
        .sum()
}

/// Design S4, G6 and 3.5: a layer is removed from its worktree (`uninit`) or
/// from anywhere (`layers rm`), refused while others build on it; leaves of
/// deleted or renamed branches go at the root's next sync; a removal that
/// stopped is refused by every reader and finished by `layers prune`, which
/// with `--merged` also removes merged leaves no worktree has checked out.
/// No other layer's graph moves.
#[test]
fn layers_are_removed_without_touching_the_others() {
    let repo = Repo::new("remove");
    let master = repo.path("master");
    let buffer = repo.worktree("buffer");
    let ticket = repo.worktree("ticket");
    let sibling = repo.worktree("sibling");
    ok(&["init", s(&master)]);
    init_parent(&buffer, &master);
    init_parent(&ticket, &buffer);
    init_parent(&sibling, &master);
    buffer_change(&buffer);
    ok(&["sync", s(&buffer)]);
    ticket_change(&ticket);
    ok(&["sync", s(&ticket)]);
    other_change(&sibling);
    ok(&["sync", s(&sibling)]);
    let (buffer_layer, ticket_layer, sibling_layer) = (
        layer_of(&master, &buffer),
        layer_of(&master, &ticket),
        layer_of(&master, &sibling),
    );
    let graphs = |layers: &[i64]| layers.iter().map(|l| view(&master, *l)).collect::<Vec<_>>();
    let before = graphs(&[1, buffer_layer, sibling_layer]);
    let same = |what: &str| {
        for (expected, actual) in before.iter().zip(graphs(&[1, buffer_layer, sibling_layer])) {
            assert_same(expected, &actual, what);
        }
    };

    let error = refused(&["uninit", "--force", s(&buffer)]);
    assert!(error.contains("ticket"), "{error}");
    let error = refused(&["layers", "rm", "buffer", "-p", s(&master)]);
    assert!(error.contains("ticket"), "{error}");
    let error = refused(&["uninit", "--force", s(&master)]);
    assert!(error.contains("child layer"), "{error}");

    ok(&["uninit", "--force", s(&ticket)]);
    assert_eq!(rows_of(&master, ticket_layer), 0);
    assert!(!ticket.join(".semgraph/layer.json").exists());
    invariants(&master);
    same("after the ticket's uninit");
    // Moving the ticket onto main is uninit and `init --parent` again.
    init_parent(&ticket, &master);
    let control = repo.worktree("control");
    ticket_change(&control);
    assert_same(
        &independent(&control),
        &view(&master, layer_of(&master, &ticket)),
        "the ticket on main",
    );

    ok(&["layers", "rm", "buffer", "-p", s(&sibling)]);
    assert_eq!(rows_of(&master, buffer_layer), 0);
    let error = refused(&["status", s(&buffer)]);
    assert!(error.contains("init --parent"), "{error}");
    invariants(&master);

    // A deleted branch and a renamed one: their leaves go when the root syncs.
    git(&master, &["worktree", "remove", "--force", s(&sibling)]);
    git(&master, &["branch", "-D", "sibling"]);
    // Its last sync died: with the branch gone no sync can finish it, so the
    // mark does not keep the layer.
    rusqlite::Connection::open(master.join(".semgraph/semgraph.db"))
        .unwrap()
        .execute(
            "UPDATE layers SET working_epoch = epoch + 1 WHERE id = ?1",
            [sibling_layer],
        )
        .unwrap();
    let renamed = layer_of(&master, &ticket);
    git(&ticket, &["branch", "-m", "ticket-renamed"]);
    write(&master, "src/late.ts", LATE);
    commit(&master, "late");
    ok(&["sync", s(&master)]);
    assert_eq!(rows_of(&master, sibling_layer), 0);
    assert_eq!(rows_of(&master, renamed), 0);
    assert!(layers_json(&master, "ticket").is_null());
    init_parent(&ticket, &master);
    invariants(&master);

    // A removal that stopped: no reader opens the layer; prune finishes it.
    let stopped = layer_of(&master, &ticket);
    rusqlite::Connection::open(master.join(".semgraph/semgraph.db"))
        .unwrap()
        .execute(
            "UPDATE layers SET status = 'removing' WHERE id = ?1",
            [stopped],
        )
        .unwrap();
    let error = refused(&["status", s(&ticket)]);
    assert!(error.contains("removing"), "{error}");
    let dry = ok(&["layers", "prune", "--dry-run", "-p", s(&master)]).stdout;
    assert!(dry.contains("ticket-renamed"), "{dry}");
    assert!(rows_of(&master, stopped) > 0, "a dry run changes nothing");
    ok(&["layers", "prune", "-p", s(&master)]);
    assert_eq!(rows_of(&master, stopped), 0);
    init_parent(&ticket, &master);
    invariants(&master);

    // A merged leaf no worktree has checked out goes with --merged only.
    let merged = repo.worktree("merged");
    init_parent(&merged, &master);
    write(&merged, "src/merged.ts", LATE);
    commit(&merged, "merged");
    ok(&["sync", s(&merged)]);
    let merged_layer = layer_of(&master, &merged);
    git(&master, &["worktree", "remove", "--force", s(&merged)]);
    git(&master, &["merge", "-q", "--ff-only", "merged"]);
    assert_eq!(layers_json(&master, "merged")["branchState"], "contained");
    ok(&["layers", "prune", "-p", s(&master)]);
    assert!(rows_of(&master, merged_layer) > 0);
    ok(&["layers", "prune", "--merged", "-p", s(&master)]);
    assert_eq!(rows_of(&master, merged_layer), 0);
    assert!(
        !layers_json(&master, "ticket-renamed").is_null(),
        "a checked-out leaf stays"
    );
    invariants(&master);
}

/// The files layer `layer` of the store in `root` holds itself (live rows).
fn own_files(root: &Path, layer: i64) -> Vec<String> {
    let conn = rusqlite::Connection::open_with_flags(
        format!(
            "file:{}?immutable=1",
            root.join(".semgraph/semgraph.db").display()
        ),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
    .unwrap();
    conn.prepare("SELECT path FROM l_files WHERE layer = ?1 AND died IS NULL ORDER BY path")
        .unwrap()
        .query_map([layer], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

/// How many dead rows layer `layer` of the store in `root` keeps.
fn dead_rows(root: &Path, layer: i64) -> i64 {
    let conn = rusqlite::Connection::open_with_flags(
        format!(
            "file:{}?immutable=1",
            root.join(".semgraph/semgraph.db").display()
        ),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
    .unwrap();
    [
        "l_nodes",
        "l_edges",
        "l_files",
        "l_unresolved_refs",
        "l_resolved_refs",
    ]
    .iter()
    .map(|table| {
        conn.query_row(
            &format!("SELECT count(*) FROM {table} WHERE layer = ?1 AND died IS NOT NULL"),
            [layer],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    })
    .sum()
}

/// Design S4, G4: `main` moves on and the ticket rebases onto it. A plain
/// sync keeps the ticket right but makes it hold `main`'s changes too; a
/// re-anchoring sync brings it back to exactly the files it changes against
/// `main` as it now is, its graph the same at every step, and drops the dead
/// rows of `main` nobody sees any more. Re-anchoring the root is refused.
#[test]
fn a_rebased_ticket_reanchors_on_its_parent() {
    let repo = Repo::new("reanchor");
    let master = repo.path("master");
    let ticket = repo.worktree("ticket");
    ok(&["init", s(&master)]);
    init_parent(&ticket, &master);
    let layer = layer_of(&master, &ticket);
    ticket_change(&ticket);
    commit(&ticket, "ticket");
    ok(&["sync", s(&ticket)]);
    let mine = vec!["src/extra.ts", "src/math.ts", "src/util.ts"];
    assert_eq!(own_files(&master, layer), mine);

    // `main` moves on, apart from what the ticket touches.
    other_change(&master);
    write(&master, "src/late.ts", LATE);
    commit(&master, "main moves");
    ok(&["sync", s(&master)]);
    assert_eq!(head(&master, 1), Some(rev(&master)));
    assert!(
        dead_rows(&master, 1) > 0,
        "the ticket's pin keeps main's old rows"
    );

    // `main` moved, but the ticket does not hold it yet: nothing to gain.
    assert_eq!(layers_json(&ticket, "ticket")["reanchorDue"], false);
    assert_eq!(status(&ticket)["reanchorDue"], false);
    git(&ticket, &["rebase", "-q", "main"]);
    assert_eq!(layers_json(&ticket, "ticket")["reanchorDue"], true);
    assert_eq!(status(&ticket)["reanchorDue"], true);
    let control = repo.worktree_on("control", "control", "ticket");
    let expected = independent(&control);
    ok(&["sync", s(&ticket)]);
    invariants(&master);
    assert_same(&expected, &view(&master, layer), "the rebased ticket");
    assert_eq!(
        own_files(&master, layer),
        [
            "src/app.ts",
            "src/extra.ts",
            "src/late.ts",
            "src/math.ts",
            "src/util.ts"
        ],
        "a plain sync holds main's changes as the ticket's"
    );

    let refused_root = refused(&["sync", "--reanchor", s(&master)]);
    assert!(refused_root.contains("no parent"), "{refused_root}");

    let (before, _) = epoch(&master, layer);
    ok(&["sync", "--reanchor", s(&ticket)]);
    invariants(&master);
    assert_same(&expected, &view(&master, layer), "the re-anchored ticket");
    assert_eq!(own_files(&master, layer), mine);
    assert_eq!(epoch(&master, layer), (before + 1, None));
    assert_eq!(
        status(&ticket)["pins"],
        serde_json::json!([{"branch": null, "pin": 2, "epoch": 2}])
    );
    assert_eq!(dead_rows(&master, 1), 0, "no pin sees main's old rows");
    assert_eq!(layers_json(&ticket, "ticket")["reanchorDue"], false);
    assert_eq!(status(&ticket)["reanchorDue"], false);
    assert_eq!(dead_rows(&master, layer), 0);
    assert_same(
        &independent(&repo.worktree("control-main")),
        &view(&master, 1),
        "main",
    );

    // Again, with nothing new: the same graph, the same files.
    ok(&["sync", "--reanchor", s(&ticket)]);
    assert_same(
        &expected,
        &view(&master, layer),
        "the ticket re-anchored twice",
    );
    assert_eq!(own_files(&master, layer), mine);
    invariants(&master);

    // A re-anchoring sync that fails after the reset publishes what it wrote
    // and leaves the layer mid-sync; the next sync, even a watcher's sync of
    // one unrelated path, hashes the whole tree and puts the ticket back.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let tools = ticket.join("tools");
        fs::set_permissions(&tools, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_dir(&tools).is_err() {
            refused(&["sync", "--reanchor", s(&ticket)]);
            fs::set_permissions(&tools, fs::Permissions::from_mode(0o755)).unwrap();
            assert!(epoch(&master, layer).1.is_some(), "the ticket is mid-sync");
            assert_eq!(status(&ticket)["layerDirty"], true);
            invariants(&master);
            semgraph_watch::sync_changed_paths(
                &ticket,
                master.join(".semgraph/semgraph.db"),
                ["src/app.ts"],
            )
            .unwrap();
            assert_eq!(epoch(&master, layer).1, None);
            assert_same(
                &expected,
                &view(&master, layer),
                "the ticket after the failed re-anchor",
            );
            assert_eq!(own_files(&master, layer), mine);
            invariants(&master);
        } else {
            // Running as root: permissions do not stop the scan.
            fs::set_permissions(&tools, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
}

/// The three checks a child layer makes when it opens the store: a link the
/// rebuilt store does not have, a link copied to another worktree, and a
/// store that is gone all stop with an error that points at `init --parent`.
#[test]
fn a_child_layer_opens_only_a_store_that_vouches_for_it() {
    let repo = Repo::new("open");
    let master = repo.path("master");
    let ticket = repo.worktree("ticket");
    let copy = repo.worktree("copy");
    ok(&["init", s(&master)]);
    init_parent(&ticket, &master);
    ticket_change(&ticket);
    ok(&["sync", s(&ticket)]);

    // A link copied into another worktree reaches the store, but the branch
    // that worktree has checked out has no layer.
    fs::create_dir_all(copy.join(".semgraph")).unwrap();
    fs::copy(
        ticket.join(".semgraph/layer.json"),
        copy.join(".semgraph/layer.json"),
    )
    .unwrap();
    for args in [
        vec!["search", "add", "-p", s(&copy)],
        vec!["sync", s(&copy)],
    ] {
        let error = refused(&args);
        assert!(error.contains("no layer for branch"), "{error}");
        assert!(error.contains("init --parent"), "{error}");
    }

    // The root refuses to drop its layers unless told to.
    for args in [
        vec!["index", s(&master)],
        vec!["uninit", "--force", s(&master)],
    ] {
        let error = refused(&args);
        assert!(error.contains("child layer"), "{error}");
        assert!(
            error.contains(s(&ticket)),
            "names the layer's worktree: {error}"
        );
        assert!(error.contains("--drop-layers"), "{error}");
    }
    assert!(finds(&ticket, "quad"));

    // After `init --drop-layers`, the old link names a layer the store lacks.
    ok(&["init", "--drop-layers", s(&master)]);
    for args in [
        vec!["search", "add", "-p", s(&ticket)],
        vec!["sync", s(&ticket)],
    ] {
        let error = refused(&args);
        assert!(error.contains("no layer for branch"), "{error}");
        assert!(error.contains("init --parent"), "{error}");
    }
    // Linking again is the way back, and the layer sees its tree.
    init_parent(&ticket, &master);
    assert!(finds(&ticket, "quad"));
    // So is it for the copy, which gets a layer of its own.
    init_parent(&copy, &master);
    assert_ne!(layer_of(&master, &copy), layer_of(&master, &ticket));
    assert!(!finds(&copy, "quad"));

    // A store that is gone stops the child.
    fs::rename(master.join(".semgraph"), repo.path("gone")).unwrap();
    for args in [
        vec!["search", "add", "-p", s(&ticket)],
        vec!["sync", s(&ticket)],
    ] {
        let error = refused(&args);
        assert!(error.contains("is missing"), "{error}");
        assert!(error.contains("init --parent"), "{error}");
    }
}

/// Design G1, the table of preconditions: each refusal exits non-zero and
/// changes no byte of the store or of the worktree's index root.
#[test]
fn init_parent_refuses_what_it_cannot_link() {
    let repo = Repo::new("preconditions");
    let master = repo.path("master");
    let ticket = repo.worktree("ticket");
    let standalone = repo.worktree("standalone");
    let unrelated = Repo::new("unrelated");
    let foreign = unrelated.path("master");

    // The parent has no index yet.
    let error = refused(&["init", "--parent", s(&master), s(&ticket)]);
    assert!(error.contains("semgraph init"), "{error}");
    assert!(!ticket.join(".semgraph").exists());

    ok(&["init", s(&master)]);
    ok(&["init", s(&standalone)]);
    ok(&["init", s(&foreign)]);
    let unchanged = |run: &dyn Fn() -> String, dirs: &[&Path]| -> String {
        let before: Vec<_> = dirs
            .iter()
            .map(|d| snapshot(&d.join(".semgraph")))
            .collect();
        let error = run();
        let after: Vec<_> = dirs
            .iter()
            .map(|d| snapshot(&d.join(".semgraph")))
            .collect();
        let diff: Vec<_> = before
            .iter()
            .zip(&after)
            .flat_map(|(b, a)| changed(b, a))
            .collect();
        assert!(
            diff.is_empty(),
            "a refused command changed {diff:?}: {error}"
        );
        error
    };

    // A worktree with an independent index of its own.
    let error = unchanged(
        &|| refused(&["init", "--parent", s(&master), s(&standalone)]),
        &[&master, &standalone],
    );
    assert!(error.contains("uninit"), "{error}");

    // A parent from another repository.
    let error = unchanged(
        &|| refused(&["init", "--parent", s(&foreign), s(&ticket)]),
        &[&foreign, &ticket],
    );
    assert!(error.contains("same git repository"), "{error}");

    // A worktree as a layer of itself.
    let error = unchanged(
        &|| refused(&["init", "--parent", s(&master), s(&master)]),
        &[&master],
    );
    assert!(!error.is_empty());

    init_parent(&ticket, &master);
    let layer = layer_of(&master, &ticket);

    // `init` without `--parent` in a child layer, and `init --parent` of a
    // worktree that already is a layer.
    for args in [
        vec!["init", s(&ticket)],
        vec!["init", "--parent", s(&master), s(&ticket)],
    ] {
        let error = unchanged(&|| refused(&args), &[&master, &ticket]);
        assert!(error.contains("semgraph sync"), "{error}");
    }

    // A child layer never rebuilds the shared store (its `uninit` removes
    // only its own layer: `layers_are_removed_without_touching_the_others`).
    let error = unchanged(&|| refused(&["index", s(&ticket)]), &[&master, &ticket]);
    assert!(error.contains("root worktree"), "{error}");

    // An ancestor whose last sync did not finish cannot be pinned.
    let mark = |id: i64, epoch: Option<i64>| {
        let conn = rusqlite::Connection::open(master.join(".semgraph/semgraph.db")).unwrap();
        conn.execute(
            "UPDATE layers SET working_epoch = ?2 WHERE id = ?1",
            rusqlite::params![id, epoch],
        )
        .unwrap();
    };
    mark(1, Some(2));
    let other = repo.worktree("other");
    let error = unchanged(
        &|| refused(&["init", "--parent", s(&master), s(&other)]),
        &[&master, &other],
    );
    assert!(error.contains("semgraph sync"), "{error}");
    mark(1, None);

    // An unfinished ancestor whose worktree is gone cannot be synced, so the
    // way out is another parent.
    let sub = repo.worktree("sub");
    init_parent(&sub, &ticket);
    mark(layer, Some(2));
    let away = repo.path("ticket-away");
    fs::rename(&ticket, &away).unwrap();
    let orphan = repo.worktree("orphan");
    let error = unchanged(
        &|| refused(&["init", "--parent", s(&sub), s(&orphan)]),
        &[&master, &orphan],
    );
    assert!(error.contains("is gone"), "{error}");
    assert!(error.contains("init --parent"), "{error}");
    fs::rename(&away, &ticket).unwrap();
    mark(layer, None);

    // A damaged link is repaired by linking again: the worktree gets its own
    // layer back.
    fs::write(ticket.join(".semgraph/layer.json"), "{").unwrap();
    assert!(refused(&["sync", s(&ticket)]).contains("init --parent"));
    init_parent(&ticket, &master);
    assert_eq!(layer_of(&master, &ticket), layer);
    init_parent(&other, &master);
}

/// Design G1: a first sync that fails after the layer and its link are written
/// exits non-zero and keeps the layer; `semgraph sync` then finishes it.
#[cfg(unix)]
#[test]
fn a_failed_first_sync_keeps_the_layer() {
    use std::os::unix::fs::PermissionsExt;

    let repo = Repo::new("first-sync");
    let master = repo.path("master");
    let ticket = repo.worktree("ticket");
    ok(&["init", s(&master)]);
    ticket_change(&ticket);
    // An unreadable directory stops the scan of the ticket's tree.
    let src = ticket.join("src");
    fs::set_permissions(&src, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(&src).is_ok() {
        // Running as root: permissions do not stop the scan.
        fs::set_permissions(&src, fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    let error = refused(&["init", "--parent", s(&master), s(&ticket)]);
    fs::set_permissions(&src, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(error.contains("first sync did not finish"), "{error}");
    assert!(error.contains("semgraph sync"), "{error}");

    let layer = layer_of(&master, &ticket);
    ok(&["sync", s(&ticket)]);
    assert_eq!(layer_of(&master, &ticket), layer);
    let control = repo.worktree("control");
    ticket_change(&control);
    assert_same(&independent(&control), &view(&master, layer), "ticket");
    assert_same(
        &independent(&repo.worktree("control-master")),
        &view(&master, 1),
        "master",
    );
}

/// A layer is its branch (design "Sửa đổi sau S2"): the worktree only
/// checks it out. Switching branch switches layer, a worktree made again on
/// the branch finds the layer again, and the parent follows the naming
/// convention unless named.
#[test]
fn a_layer_is_its_branch() {
    let repo = Repo::new("branch");
    let master = repo.path("master");
    ok(&["init", s(&master)]);

    // The root is the main branch at a commit: a dirty root takes no child.
    let ticket = repo.worktree_on("ticket", "hotfix", "main");
    write(&master, "src/draft.ts", "export const draft = 1;\n");
    let error = refused(&["init", "--parent", s(&master), s(&ticket)]);
    assert!(error.contains("uncommitted"), "{error}");
    fs::remove_file(master.join("src/draft.ts")).unwrap();

    // A detached HEAD is no branch, so no layer.
    let detached = repo.path("detached");
    git(
        &master,
        &["worktree", "add", "-q", "--detach", s(&detached)],
    );
    let error = refused(&["init", "--parent", s(&master), s(&detached)]);
    assert!(error.contains("detached"), "{error}");

    // The ticket's layer follows its branch through `git switch`.
    init_parent(&ticket, &master);
    let layer = layer_of(&master, &ticket);
    ticket_change(&ticket);
    commit(&ticket, "hotfix");
    ok(&["sync", s(&ticket)]);
    assert!(finds(&ticket, "quad"));
    git(&ticket, &["switch", "-q", "-c", "elsewhere"]);
    let error = refused(&["search", "quad", "-p", s(&ticket)]);
    assert!(error.contains("no layer for branch"), "{error}");
    git(&ticket, &["switch", "-q", "hotfix"]);
    assert!(finds(&ticket, "quad"));

    // While git merges or rebases the branch, its sync waits and writes
    // nothing.
    let git_dir = master.join(".git/worktrees/ticket");
    fs::write(
        git_dir.join("MERGE_HEAD"),
        "0000000000000000000000000000000000000000\n",
    )
    .unwrap();
    write(
        &ticket,
        "src/late.ts",
        "export function late(): number {\n  return 2;\n}\n",
    );
    let before = view(&master, layer);
    let error = refused(&["sync", s(&ticket)]);
    assert!(error.contains("middle of a merge"), "{error}");
    assert_same(&before, &view(&master, layer), "the layer during a merge");
    fs::remove_file(git_dir.join("MERGE_HEAD")).unwrap();
    fs::remove_file(ticket.join("src/late.ts")).unwrap();

    // The worktree removed and made again on its branch finds its layer.
    git(&master, &["worktree", "remove", "--force", s(&ticket)]);
    git(&master, &["worktree", "add", "-q", s(&ticket), "hotfix"]);
    init_parent(&ticket, &master);
    assert_eq!(layer_of(&master, &ticket), layer);
    let control = repo.worktree("control");
    ticket_change(&control);
    assert_same(
        &independent(&control),
        &view(&master, layer),
        "the layer of a worktree made again",
    );

    // The naming convention: `ticket/<f>/<id>` stands on `buffer/<f>`, which
    // must be in its past; any other branch stands on the main branch.
    let buffer = repo.worktree_on("buffer", "buffer/feat", "main");
    write(&buffer, "src/shared.ts", "export const shared = 1;\n");
    commit(&buffer, "buffer");
    ok(&["init", s(&buffer), "--parent"]);
    assert_eq!(layer_row(&master, &buffer).1, 1);
    let stray = repo.worktree_on("stray", "ticket/feat/stray", "main");
    let error = refused(&["init", s(&stray), "--parent"]);
    assert!(
        error.contains("does not branch from buffer/feat"),
        "{error}"
    );
    let one = repo.worktree_on("one", "ticket/feat/1", "buffer/feat");
    ok(&["init", s(&one), "--parent"]);
    assert_eq!(layer_row(&master, &one).1, layer_of(&master, &buffer));
    assert!(finds(&one, "shared"));
    assert!(!finds(&master, "shared"));
}
