//! The shared vector segment of a layered store (design
//! `ARCHITECT-layered-daemons-and-vector-segments.md`, AD-2, gate S6): a
//! daemon of each layer of a three-layer chain answers a natural-language
//! `explore` byte for byte as an independent index of its tree does, reading
//! the root's chunk vectors from the one segment every daemon maps; a broken
//! or missing segment is built again with the same answers, and daemons that
//! need it at once build it once.
//!
//! The model is the synthetic one (every token embeds alike): the dense
//! channel ties every chunk, so the answer depends on the exact order and
//! corpus the segment path reads.
//!
//! Since region daemons (S5) the root worktree is served by the root
//! region's daemon and the buffer and its ticket by the buffer's: two
//! processes map the segment.
//!
//! A daemon's answer must equal, byte for byte, the in-process answer of the
//! same layer, which reads the chunks through the layer's lens. Against the
//! independent index, the located part (the source blocks the seeds pick)
//! must be equal: the blast-radius line lists caller files in the order the
//! store holds their edges, which an incremental sync changes in any store,
//! layered or not.

#[path = "support/git_worktree.rs"]
mod git_worktree;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

#[path = "support/semantic_project.rs"]
mod semantic_project;
#[path = "support/synthetic_model.rs"]
mod synthetic_model;
use semantic_project::{QUESTION, write_project};

struct Repo {
    base: tempfile::TempDir,
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.email=t@example.com", "-c", "user.name=t"])
        .args(args)
        .status()
        .expect("run git");
    assert!(status.success(), "git {args:?} failed in {}", dir.display());
}

impl Repo {
    /// A repository whose `master` worktree holds the semantic test project,
    /// committed, and a synthetic model beside it.
    fn new(label: &str) -> Self {
        let repo = Self {
            base: tempfile::Builder::new()
                .prefix(&format!("rem-graph-vectors-{label}-"))
                .tempdir_in(std::env::temp_dir().canonicalize().unwrap())
                .unwrap(),
        };
        let master = repo.path("master");
        write_project(&master);
        synthetic_model::write_model(&repo.path("model"));
        git(&master, &["init", "-q", "-b", "main"]);
        // The control worktrees must contain the same source bytes as master.
        git(&master, &["config", "core.autocrlf", "false"]);
        git(&master, &["add", "."]);
        git(&master, &["commit", "-qm", "base"]);
        repo
    }

    fn path(&self, name: &str) -> PathBuf {
        self.base.path().join(name)
    }

    fn worktree(&self, name: &str) -> PathBuf {
        let path = self.path(name);
        git(
            &self.path("master"),
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                name,
                s(&git_worktree::from_master(self.base.path(), &path)),
                "main",
            ],
        );
        path.canonicalize().unwrap()
    }

    /// Run the binary with the synthetic model, no watcher, and daemons
    /// allowed unless `in_process`.
    fn run(&self, args: &[&str], in_process: bool) -> String {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_rem-graph"));
        cmd.args(args)
            .env("REM_GRAPH_NO_WATCH", "1")
            .env("REM_GRAPH_MODEL_PATH", self.path("model"))
            .env_remove("REM_GRAPH_SEMANTIC")
            .env_remove("REM_GRAPH_DIR")
            .env_remove("REM_GRAPH_NO_DAEMON");
        if in_process {
            cmd.env("REM_GRAPH_NO_DAEMON", "1");
        }
        // Wait for the CLI, not for EOF on pipes a detached daemon could inherit.
        // Concurrent callers need independent capture files.
        let capture = assert_fs::TempDir::new().unwrap();
        let stdout = capture.path().join("cli.stdout");
        let stderr = capture.path().join("cli.stderr");
        let status = cmd
            .stdin(std::process::Stdio::null())
            .stdout(fs::File::create(&stdout).unwrap())
            .stderr(fs::File::create(&stderr).unwrap())
            .status()
            .expect("run rem-graph");
        assert!(
            status.success(),
            "{args:?}: {}",
            fs::read_to_string(stderr).unwrap()
        );
        fs::read_to_string(stdout).unwrap()
    }

    /// `explore` of the question in `tree`, its own path written `<root>`.
    fn explore(&self, tree: &Path, in_process: bool) -> String {
        self.run(&["explore", "--full", QUESTION, "-p", s(tree)], in_process)
            .replace(s(tree), "<root>")
    }

    fn vectors(&self) -> PathBuf {
        self.path("master").join(".rem-graph/vectors")
    }

    fn segments(&self) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = fs::read_dir(self.vectors())
            .map(|entries| {
                entries
                    .map(|e| e.unwrap().path())
                    .filter(|p| p.extension().is_some_and(|x| x == "seg"))
                    .collect()
            })
            .unwrap_or_default();
        found.sort();
        found
    }
}

fn s(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn write(tree: &Path, path: &str, body: &str) {
    let path = tree.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

/// The buffer adds a file that also speaks of deadlines and edits another.
fn buffer_change(tree: &Path) {
    write(
        tree,
        "src/expire.ts",
        "export function expireAll(items: Item[]) {\n  // drop what passed its deadline\n  return items.filter((e) => e.deadline > 0);\n}\n",
    );
    write(
        tree,
        "src/user.ts",
        "export function loadUser(id: string) {\n  return db.find(id) ?? null;\n}\n",
    );
}

/// The ticket rewrites the cache, deletes the router and adds a sweeper.
fn ticket_change(tree: &Path) {
    write(
        tree,
        "src/cache.ts",
        "export function pruneLru(list: Item[], now: number) {\n  // entries past their deadline go\n  return list.filter((e) => e.deadline >= now);\n}\n",
    );
    fs::remove_file(tree.join("src/router.ts")).unwrap();
    write(
        tree,
        "src/sweep.ts",
        "import { pruneLru } from './cache';\nexport function sweep(items: Item[]) {\n  return pruneLru(items, 0);\n}\n",
    );
}

/// The live daemon of `project` once its socket accepts, waiting up to 20 s.
fn running_daemon(project: &Path) -> u32 {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let pid = fs::read_to_string(rem_graph_daemon::daemon_pid_path(project).unwrap())
            .ok()
            .and_then(|raw| rem_graph_daemon::decode_lock_info(&raw))
            .map(|info| info.pid)
            .filter(|&pid| pid > 0 && rem_graph_daemon::is_process_alive(pid));
        let socket = rem_graph_daemon::recorded_socket_path(project).ok();
        if let (Some(pid), Some(socket)) = (pid, socket)
            && rem_graph_daemon::rendezvous_accepts(&socket)
        {
            return pid;
        }
        assert!(
            Instant::now() < deadline,
            "no daemon for {}: {}",
            project.display(),
            logs(&[project])
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn stop(pid: u32) {
    rem_graph_daemon::terminate_pid(pid);
    let deadline = Instant::now() + Duration::from_secs(20);
    while rem_graph_daemon::is_process_alive(pid) {
        assert!(Instant::now() < deadline, "daemon {pid} stops");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Stops every daemon it was handed when the test ends, passing or not.
#[derive(Default)]
struct Daemons(Vec<u32>);

impl Daemons {
    /// Hand over `pid` (a region's daemon may already be held).
    fn push(&mut self, pid: u32) {
        if !self.0.contains(&pid) {
            self.0.push(pid);
        }
    }

    fn stop_all(&mut self) {
        for pid in self.0.drain(..) {
            stop(pid);
        }
    }
}

impl Drop for Daemons {
    fn drop(&mut self) {
        for pid in &self.0 {
            rem_graph_daemon::terminate_pid(*pid);
        }
    }
}

fn log_count(tree: &Path, line: &str) -> usize {
    fs::read_to_string(rem_graph_daemon::daemon_log_path(tree).unwrap())
        .unwrap_or_default()
        .matches(line)
        .count()
}

/// Start the daemon of `tree` (the call that starts it answers itself) and
/// wait until its catch-up sync is over, which it marks by loading the model:
/// while a layer syncs, its queries read the lens, not the segment.
fn start_daemon(repo: &Repo, tree: &Path) -> u32 {
    let warmed = log_count(tree, "semantic model loaded");
    repo.explore(tree, false);
    let pid = running_daemon(tree);
    let deadline = Instant::now() + Duration::from_secs(20);
    while log_count(tree, "semantic model loaded") == warmed {
        assert!(
            Instant::now() < deadline,
            "the daemon of {} warms up",
            tree.display()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    pid
}

/// `explore` answered by the daemon of `tree`, started for it.
fn explore_by_daemon(repo: &Repo, tree: &Path, daemons: &mut Daemons) -> String {
    let pid = start_daemon(repo, tree);
    daemons.push(pid);
    repo.explore(tree, false)
}

/// The logs of the daemons serving `trees`, each once: trees of one region
/// share their daemon's.
fn region_logs(trees: &[&Path]) -> std::collections::BTreeSet<PathBuf> {
    trees
        .iter()
        .map(|tree| rem_graph_daemon::daemon_log_path(tree).unwrap())
        .collect()
}

/// How many segments the daemons of `trees` have built, per their logs.
fn builds(trees: &[&Path]) -> usize {
    region_logs(trees)
        .iter()
        .map(|log| {
            fs::read_to_string(log)
                .unwrap_or_default()
                .matches("built the shared vector segment")
                .count()
        })
        .sum()
}

fn logs(trees: &[&Path]) -> String {
    region_logs(trees)
        .iter()
        .map(|log| fs::read_to_string(log).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n----\n")
}

/// The part of an answer the semantic seeds decide: the source blocks.
fn located(answer: &str) -> &str {
    let at = answer
        .find("### Source Code")
        .expect("an answer with source");
    &answer[at..]
}

fn status(repo: &Repo, tree: &Path) -> serde_json::Value {
    serde_json::from_str(&repo.run(&["status", s(tree), "--json"], true)).unwrap()
}

const CACHE: &str = "src/cache.ts";
const PRIVATE_A: &str = "private_ticket_a_37f9";
const CACHE_QUERY: &str = "how does pruneLru discard entries past their deadline";

fn recovering_explore_after_edit(file: &str) -> String {
    let repo = Repo::new("graph-control");
    let tree = repo.path("master");
    write(
        &tree,
        "src/job.ts",
        "import { tick } from './tick';\nexport function job() { return tick([]); }\n",
    );
    write(
        &tree,
        "src/job.test.ts",
        "import { job } from './job';\nexport function covers() { return job(); }\n",
    );
    write(
        &tree,
        "src/other.ts",
        "import { tick } from './tick';\nexport function other() { return tick([]); }\n",
    );
    repo.run(&["init", s(&tree)], true);
    let engine = rem_graph_mcp::RemGraphEngine::open(&tree).unwrap();
    let _guard = rem_graph_watch::register_watch_health_for_tests(
        &tree,
        rem_graph_watch::WatchHealth::Recovering {
            reason: "writer contention".into(),
        },
    );
    let ask = || {
        let answer = engine.execute(
            "rem_graph_explore",
            &serde_json::json!({"query":"src/cache.ts pruneLru", "maxFiles":1}),
        );
        assert_ne!(answer.is_error, Some(true), "{answer:?}");
        let text = answer.content.into_iter().next().unwrap().text;
        assert!(text.contains("auto-sync is RECOVERING"), "{text}");
        text
    };
    let before = ask();
    assert!(
        before.contains("tested via callers: `src/job.test.ts`"),
        "{before}"
    );
    assert!(
        before
            .lines()
            .any(|line| line.contains("in `src/tick.ts`") && line.contains("`pruneLru`")),
        "{before}"
    );
    assert!(
        before.contains("#### src/cache.ts") && !before.contains("#### src/tick.ts"),
        "{before}"
    );
    assert!(!before.contains("src/user.ts"), "{before}");
    write(&tree, file, "export function replacement() {}\n");
    ask()
}

#[test]
fn recovering_explore_refuses_drifted_caller_without_rendered_source() {
    assert_refuses_caller_edit("src/tick.ts");
}

#[test]
fn recovering_explore_checks_indirect_test_and_intermediate_caller() {
    for file in ["src/job.test.ts", "src/job.ts"] {
        assert_refuses_caller_edit(file);
    }
}

fn assert_refuses_caller_edit(file: &str) {
    let answer = recovering_explore_after_edit(file);
    assert!(
        answer.lines().any(|line| line == format!("- {file}")),
        "{answer}"
    );
    for expected in [
        "cannot answer from this index",
        "Retry after a successful rem-graph sync",
    ] {
        assert!(answer.contains(expected), "{answer}");
    }
    assert!(!answer.contains("### Blast radius"), "{answer}");
}

#[test]
fn recovering_explore_answers_despite_unrelated_drift() {
    let answer = recovering_explore_after_edit("src/other.ts");
    assert!(
        !answer.contains("cannot answer from this index"),
        "{answer}"
    );
    assert!(
        answer.contains("tested via callers: `src/job.test.ts`")
            && answer.contains("#### src/cache.ts"),
        "{answer}"
    );
}

fn check_dirty_ticket(tree: &Path) {
    use rem_graph_watch::{WatchHealth, register_watch_health_for_tests};

    let engine = rem_graph_mcp::RemGraphEngine::open(tree).unwrap();
    let ask = |tool| {
        let args = if tool == "rem_graph_explore" {
            serde_json::json!({"query": CACHE_QUERY, "mode": "full"})
        } else {
            serde_json::json!({"query": CACHE_QUERY, "maxSnippetLines": 10})
        };
        let answer = engine.execute(tool, &args);
        assert_ne!(answer.is_error, Some(true), "{answer:?}");
        answer.content.into_iter().next().unwrap().text
    };
    {
        let _healthy = register_watch_health_for_tests(tree, WatchHealth::Healthy);
        let semantic: serde_json::Value = serde_json::from_str(&ask("rem_graph_semantic")).unwrap();
        let hit = semantic["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|hit| hit["file_path"] == CACHE)
            .unwrap();
        assert_eq!(hit["start_line"], 1);
        assert!(
            hit.get("content").is_none() && hit.get("matched").is_none(),
            "{hit}"
        );
        let graph = ask("rem_graph_explore");
        assert!(
            graph.contains("edited since the last index sync") && graph.contains(PRIVATE_A),
            "{graph}"
        );
    }
    let _paused = register_watch_health_for_tests(
        tree,
        WatchHealth::Recovering {
            reason: "writer contention".into(),
        },
    );
    for tool in ["rem_graph_semantic", "rem_graph_explore"] {
        let refused = ask(tool);
        for expected in [
            "auto-sync is RECOVERING",
            "cannot answer from this index",
            "- src/cache.ts",
            "Retry after a successful rem-graph sync",
        ] {
            assert!(refused.contains(expected), "{refused}");
        }
        assert!(!refused.contains(PRIVATE_A));
        assert!(
            !refused.contains("edited since the last index sync"),
            "{refused}"
        );
    }
}

#[test]
fn mcp_files_lists_only_paths_visible_to_the_ticket() {
    let repo = Repo::new("files");
    let main = repo.path("master");
    let buffer = repo.worktree("buffer/v");
    let a = repo.worktree("ticket/v/a");
    let b = repo.worktree("ticket/v/b");
    repo.run(&["init", s(&main)], true);
    for tree in [&buffer, &a, &b] {
        write(tree, "src/inherited.ts", "export const inherited = 1;");
    }
    repo.run(&["init", "--parent", s(&main), s(&buffer)], true);
    for tree in [&a, &b] {
        repo.run(&["init", "--parent", s(&buffer), s(tree)], true);
    }
    fs::remove_file(a.join(CACHE)).unwrap();
    write(&b, "src/private_b.ts", "export const privateB = 1;");
    for tree in [&a, &b] {
        repo.run(&["sync", s(tree)], true);
    }
    for (tree, is_b) in [(&a, false), (&b, true)] {
        let engine = rem_graph_mcp::RemGraphEngine::open(tree).unwrap();
        for prefix in ["", "src/"] {
            let answer = engine.execute(
                "rem_graph_files",
                &serde_json::json!({"format":"flat", "path":prefix}),
            );
            let text = &answer.content[0].text;
            assert!(text.contains("src/inherited.ts"), "{text}");
            assert_eq!(text.contains(CACHE), is_b, "{text}");
            assert_eq!(text.contains("src/private_b.ts"), is_b, "{text}");
        }
    }
}

#[test]
fn sibling_tickets_keep_their_own_cache_source_and_ranking() {
    let repo = Repo::new("siblings");
    let main = repo.path("master");
    let buffer = repo.worktree("buffer/v");
    let a = repo.worktree("ticket/v/a");
    let b = repo.worktree("ticket/v/b");
    let control = repo.worktree("control-b");
    repo.run(&["init", s(&main)], true);
    repo.run(&["init", "--parent", s(&main), s(&buffer)], true);
    let cache = fs::read_to_string(main.join(CACHE)).unwrap();
    for tree in [&buffer, &a, &b, &control] {
        write(tree, CACHE, &cache.replace("not expired yet", "in buffer"));
    }
    repo.run(&["sync", s(&buffer)], true);
    for tree in [&a, &b] {
        repo.run(&["init", "--parent", s(&buffer), s(tree)], true);
    }
    for tree in [&b, &control] {
        write(
            tree,
            CACHE,
            &cache.replace("not expired yet", "in ticket B"),
        );
    }
    repo.run(&["sync", s(&b)], true);
    repo.run(&["init", s(&control)], true);
    let ask = |tree: &Path| {
        let raw = repo.run(
            &[
                "semantic",
                CACHE_QUERY,
                "--max-snippet-lines",
                "10",
                "-p",
                s(tree),
            ],
            true,
        );
        let graph = repo.run(&["explore", "--full", CACHE_QUERY, "-p", s(tree)], true);
        assert!(!raw.contains(PRIVATE_A) && !graph.contains(PRIVATE_A));
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        (
            json["results"].clone(),
            located(&graph).replace(s(tree), "<root>"),
        )
    };
    let expected = ask(&control);
    assert!(expected.0.to_string().contains("in ticket B"));
    assert!(expected.1.contains("in ticket B"));
    write(&a, CACHE, &cache.replace("not expired yet", PRIVATE_A));
    check_dirty_ticket(&a);
    assert_eq!(ask(&b), expected, "while A is dirty");
    repo.run(&["sync", s(&a)], true);
    assert!(
        repo.run(
            &[
                "semantic",
                CACHE_QUERY,
                "--max-snippet-lines",
                "10",
                "-p",
                s(&a),
            ],
            true
        )
        .contains(PRIVATE_A)
    );
    assert!(
        repo.run(&["explore", "--full", CACHE_QUERY, "-p", s(&a)], true)
            .contains(PRIVATE_A)
    );
    assert_eq!(ask(&b), expected, "after A syncs");
}

#[test]
fn every_layer_explores_through_the_shared_segment_as_an_independent_index() {
    let repo = Repo::new("chain");
    let master = repo.path("master");
    let buffer = repo.worktree("buffer/v");
    let ticket = repo.worktree("ticket/v/1");
    repo.run(&["init", s(&master)], true);
    repo.run(&["init", "--parent", s(&master), s(&buffer)], true);
    buffer_change(&buffer);
    repo.run(&["sync", s(&buffer)], true);
    buffer_change(&ticket);
    repo.run(&["init", "--parent", s(&buffer), s(&ticket)], true);
    ticket_change(&ticket);
    repo.run(&["sync", s(&ticket)], true);

    // Independent indexes of the same three trees.
    let control_master = repo.worktree("control-master");
    let control_buffer = repo.worktree("control-buffer");
    buffer_change(&control_buffer);
    let control_ticket = repo.worktree("control-ticket");
    buffer_change(&control_ticket);
    ticket_change(&control_ticket);
    let layers = [
        (&master, &control_master),
        (&buffer, &control_buffer),
        (&ticket, &control_ticket),
    ];
    let mut expected = Vec::new();
    for (tree, control) in layers {
        repo.run(&["init", s(control)], true);
        let independent = repo.explore(control, true);
        let lens = repo.explore(tree, true);
        assert_eq!(
            located(&lens),
            located(&independent),
            "{} located as its independent index",
            tree.display()
        );
        expected.push(lens);
    }
    assert!(expected[2].contains("src/sweep.ts"), "{}", expected[2]);
    assert_ne!(expected[0], expected[2], "the layers differ");

    let mut daemons = Daemons::default();
    for ((tree, _), want) in layers.iter().zip(&expected) {
        assert_eq!(
            &explore_by_daemon(&repo, tree, &mut daemons),
            want,
            "{} by its daemon, through the segment",
            tree.display()
        );
    }
    let built = repo.segments();
    assert_eq!(
        built.len(),
        1,
        "one segment for every daemon: {built:?}\n{}",
        logs(&[&master, &buffer, &ticket])
    );
    assert_eq!(builds(&[&master, &buffer, &ticket]), 1, "built once");
    let seen = status(&repo, &ticket);
    assert_eq!(seen["vectorSource"], "segment", "{seen}");
    assert_eq!(
        seen["vectorSegment"]["file"],
        built[0].file_name().unwrap().to_str().unwrap()
    );
    assert_eq!(seen["vectorFallbackReason"], serde_json::Value::Null);

    // A segment cut short, then one deleted: a new daemon builds it again and
    // answers the same.
    let original = fs::read(&built[0]).unwrap();
    for broken in ["cut short", "deleted"] {
        daemons.stop_all();
        if broken == "deleted" {
            fs::remove_file(&built[0]).unwrap();
        } else {
            fs::write(&built[0], &original[..original.len() - 7]).unwrap();
            assert_eq!(
                status(&repo, &ticket)["vectorFallbackReason"],
                "invalid:size"
            );
        }
        let before = builds(&[&ticket]);
        assert_eq!(
            explore_by_daemon(&repo, &ticket, &mut daemons),
            expected[2],
            "segment {broken}"
        );
        assert_eq!(
            builds(&[&ticket]),
            before + 1,
            "segment {broken}: built again"
        );
        assert_eq!(fs::read(&built[0]).unwrap(), original, "segment {broken}");
    }

    // Two daemons (the root region's, the buffer region's) that need a
    // missing segment at once build it once.
    daemons.stop_all();
    fs::remove_file(&built[0]).unwrap();
    let before = builds(&[&master, &ticket]);
    let answers: Vec<(String, u32)> = std::thread::scope(|scope| {
        let handles: Vec<_> = [&master, &ticket]
            .map(|tree| {
                let repo = &repo;
                scope.spawn(move || {
                    let pid = start_daemon(repo, tree);
                    (repo.explore(tree, false), pid)
                })
            })
            .into_iter()
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    answers.iter().for_each(|(_, pid)| daemons.push(*pid));
    assert_ne!(answers[0].1, answers[1].1, "two region daemons");
    assert_eq!(answers[0].0, expected[0]);
    assert_eq!(answers[1].0, expected[2]);
    assert_eq!(builds(&[&master, &ticket]), before + 1, "built once");
    assert_eq!(repo.segments(), built);
    daemons.stop_all();
}
