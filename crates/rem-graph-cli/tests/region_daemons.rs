//! Region daemons (design `ARCHITECT-layered-daemons-and-vector-segments.md`,
//! AD-1, gate S5): a layered store runs one daemon for its root region and
//! one for each `buffer/<f>` region, not one per worktree.
//!
//! The store: `main`, two buffers with two tickets each, and a hotfix branched
//! straight from `main`. Every ticket adds a function only it has, so an
//! answer from the wrong layer shows. The daemons start the way a session
//! starts them: the first `explore` of a worktree with none answers itself and
//! spawns its region's daemon.

#[path = "support/git_worktree.rs"]
mod git_worktree;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

#[path = "support/semantic_project.rs"]
mod semantic_project;
#[path = "support/synthetic_model.rs"]
mod synthetic_model;
use semantic_project::{QUESTION, write_project};

const WAIT: Duration = Duration::from_secs(30);

struct Repo {
    base: PathBuf,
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
        .args(["-c", "user.email=t@example.com", "-c", "user.name=t"])
        .args(args)
        .status()
        .expect("run git");
    assert!(status.success(), "git {args:?} failed in {}", dir.display());
}

fn s(path: &Path) -> &str {
    path.to_str().unwrap()
}

impl Repo {
    fn new(label: &str) -> Self {
        let base = std::env::temp_dir().join(format!(
            "rem-graph-regions-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let master = base.join("master");
        write_project(&master);
        synthetic_model::write_model(&base.join("model"));
        let repo = Self {
            base: base.canonicalize().unwrap(),
        };
        git(&master, &["init", "-q", "-b", "main"]);
        git(&master, &["add", "."]);
        git(&master, &["commit", "-qm", "base"]);
        repo
    }

    fn path(&self, name: &str) -> PathBuf {
        self.base.join(name)
    }

    /// A worktree on a new branch `name` from `from`.
    fn worktree(&self, name: &str, from: &str) -> PathBuf {
        let path = self.path(name);
        git(
            &self.path("master"),
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                name,
                s(&git_worktree::from_master(&self.base, &path)),
                from,
            ],
        );
        path.canonicalize().unwrap()
    }

    fn command(&self, args: &[&str], in_process: bool) -> Command {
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
        cmd
    }

    fn run(&self, args: &[&str], in_process: bool) -> String {
        // Wait for the CLI, not for EOF on pipes inherited by its daemon.
        let stdout = self.path("cli.stdout");
        let stderr = self.path("cli.stderr");
        let status = self
            .command(args, in_process)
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

    /// Add `name()` to a ticket's tree, commit it and sync its layer.
    fn own_function(&self, tree: &Path, name: &str) {
        fs::write(
            tree.join(format!("src/{name}.ts")),
            format!("export function {name}() {{\n  return 1;\n}}\n"),
        )
        .unwrap();
        git(tree, &["add", "."]);
        git(tree, &["commit", "-qm", name]);
        self.run(&["sync", s(tree)], true);
    }
}

/// The live daemon serving `tree`'s region once its socket accepts.
fn running_daemon(tree: &Path) -> u32 {
    let deadline = Instant::now() + WAIT;
    loop {
        let pid = fs::read_to_string(rem_graph_daemon::daemon_pid_path(tree).unwrap())
            .ok()
            .and_then(|raw| rem_graph_daemon::decode_lock_info(&raw))
            .map(|info| info.pid)
            .filter(|&pid| pid > 0 && rem_graph_daemon::is_process_alive(pid));
        let socket = rem_graph_daemon::recorded_socket_path(tree).ok();
        if let (Some(pid), Some(socket)) = (pid, socket)
            && rem_graph_daemon::rendezvous_accepts(&socket)
        {
            return pid;
        }
        assert!(
            Instant::now() < deadline,
            "no daemon for {}",
            tree.display()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Kills every daemon it holds when the test ends, passing or not.
#[derive(Default)]
struct Daemons(Vec<u32>);

impl Daemons {
    fn hold(&mut self, pid: u32) -> u32 {
        if !self.0.contains(&pid) {
            self.0.push(pid);
        }
        pid
    }
}

impl Drop for Daemons {
    fn drop(&mut self) {
        for pid in &self.0 {
            rem_graph_daemon::terminate_pid(*pid);
        }
    }
}

fn kill(pid: u32) {
    rem_graph_daemon::terminate_pid(pid);
    let deadline = Instant::now() + WAIT;
    while rem_graph_daemon::is_process_alive(pid) {
        assert!(Instant::now() < deadline, "daemon {pid} stops");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Start (or reach) the daemon of `tree`'s region the way a session does.
fn daemon_of(repo: &Repo, tree: &Path, daemons: &mut Daemons) -> u32 {
    repo.run(&["explore", QUESTION, "-p", s(tree)], false);
    daemons.hold(running_daemon(tree))
}

/// One tool call on the daemon serving `tree`'s region, as `tree`.
fn call(tree: &Path, tool: &str, arguments: Value) -> anyhow::Result<String> {
    call_as(tree, tree, tool, arguments)
}

/// One tool call on the daemon serving `daemon_tree`'s region, naming
/// `worktree` in the client hello.
fn call_as(
    daemon_tree: &Path,
    worktree: &Path,
    tool: &str,
    arguments: Value,
) -> anyhow::Result<String> {
    let socket = rem_graph_daemon::recorded_socket_path(daemon_tree)?;
    let reply = rem_graph_daemon::call_tool(&socket, worktree, tool, arguments, WAIT)?;
    Ok(reply["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string())
}

fn search(tree: &Path, name: &str) -> String {
    call(tree, "rem_graph_search", json!({ "query": name })).expect("the daemon answers")
}

#[test]
fn a_store_runs_one_daemon_per_region_and_answers_each_worktree_from_its_layer() {
    let repo = Repo::new("gate");
    let master = repo.path("master");
    repo.run(&["init", s(&master)], true);
    let mut trees: Vec<(PathBuf, &str)> = Vec::new();
    for feature in ["qr", "pay"] {
        let buffer = repo.worktree(&format!("buffer/{feature}"), "main");
        repo.run(&["init", "--parent", s(&master), s(&buffer)], true);
        for n in 1..=2 {
            let name = format!("ticket/{feature}/{n}");
            let ticket = repo.worktree(&name, &format!("buffer/{feature}"));
            repo.run(&["init", s(&ticket), "--parent"], true);
            trees.push((ticket, ""));
        }
        trees.push((buffer, ""));
    }
    let hotfix = repo.worktree("hotfix", "main");
    repo.run(&["init", s(&hotfix), "--parent"], true);
    trees.push((hotfix.clone(), ""));
    trees.push((master.clone(), ""));
    let marks = [
        "qrOne",
        "qrTwo",
        "qrBuffer",
        "payOne",
        "payTwo",
        "payBuffer",
        "hotOne",
        "",
    ];
    for ((tree, mark), name) in trees.iter_mut().zip(marks) {
        *mark = name;
        if !name.is_empty() {
            repo.own_function(tree, name);
        }
    }

    // Exactly three daemons: the root region's (main, hotfix) and one per
    // buffer region.
    let mut daemons = Daemons::default();
    let pids: Vec<u32> = trees
        .iter()
        .map(|(tree, _)| daemon_of(&repo, tree, &mut daemons))
        .collect();
    let distinct: std::collections::BTreeSet<_> = pids.iter().collect();
    assert_eq!(distinct.len(), 3, "one daemon per region: {pids:?}");
    assert_eq!(pids[0], pids[2], "ticket/qr/1 and buffer/qr share a daemon");
    assert_eq!(pids[6], pids[7], "hotfix and main share the root's");

    // Isolation per request, the worktrees of one region interleaved: each
    // finds its own function and none of another layer's (the buffers added
    // theirs after their tickets were made, so no ticket sees them).
    for _ in 0..2 {
        for (tree, mark) in &trees {
            for (_, other) in &trees {
                if other.is_empty() {
                    continue;
                }
                let found = search(tree, other).contains(&format!("src/{other}.ts"));
                assert_eq!(
                    found,
                    mark == other,
                    "{} looking for {other}",
                    tree.display()
                );
            }
        }
    }
    // A natural-language explore from each worktree is its layer's, as the
    // in-process answer through its lens.
    for (tree, _) in &trees {
        let by_daemon = call(tree, "rem_graph_explore", json!({ "query": QUESTION })).unwrap();
        let mut in_process = repo.run(&["explore", QUESTION, "-p", s(tree)], true);
        in_process.truncate(in_process.trim_end().len());
        assert_eq!(
            by_daemon.trim_end(),
            in_process,
            "explore of {}",
            tree.display()
        );
    }

    // A path that is not a worktree of this store's repository is refused,
    // and so is one of another region.
    let stranger = repo.path("stranger");
    write_project(&stranger);
    git(&stranger, &["init", "-q", "-b", "ticket/qr/1"]);
    repo.run(&["init", s(&stranger)], true);
    let refused = call_as(
        &trees[0].0,
        &stranger,
        "rem_graph_search",
        json!({"query": "qrOne"}),
    );
    assert!(
        refused
            .as_ref()
            .is_err_and(|e| format!("{e:#}").contains("notServed")),
        "{refused:?}"
    );
    fs::write(
        stranger.join(".rem-graph/layer.json"),
        json!({ "root_project": master }).to_string(),
    )
    .unwrap();
    let forged = call_as(
        &trees[0].0,
        &stranger,
        "rem_graph_search",
        json!({"query": "qrOne"}),
    );
    assert!(
        forged
            .as_ref()
            .is_err_and(|e| format!("{e:#}").contains("not a worktree of the repository")),
        "a worktree of another repository naming this store: {forged:?}"
    );
    let crossed = call_as(
        &trees[0].0,
        &trees[3].0,
        "rem_graph_search",
        json!({"query": "payOne"}),
    );
    assert!(
        crossed
            .as_ref()
            .is_err_and(|e| e.is::<rem_graph_daemon::WrongRegion>()),
        "a pay ticket asking the qr daemon: {crossed:?}"
    );

    // `git switch` to a branch of another region mid-session: the forwarder
    // finds the new region's daemon.
    let moved = repo.worktree("ticket/pay/3", "buffer/pay");
    repo.run(&["init", s(&moved), "--parent"], true);
    repo.own_function(&moved, "payThree");
    git(
        &master,
        &[
            "worktree",
            "remove",
            "--force",
            s(&git_worktree::from_master(&repo.base, &moved)),
        ],
    );
    let qr2 = &trees[1].0;
    let forward = rem_graph_daemon::session_tool_forwarder();
    assert!(forward(qr2, "rem_graph_search", &json!({"query": "qrTwo"}), false).is_some());
    git(qr2, &["switch", "-q", "ticket/pay/3"]);
    let answered = forward(
        qr2,
        "rem_graph_search",
        &json!({"query": "payThree"}),
        false,
    )
    .expect("the pay region's daemon answers after the switch");
    assert!(
        answered.content[0].text.contains("src/payThree.ts"),
        "{}",
        answered.content[0].text
    );
    git(qr2, &["switch", "-q", "ticket/qr/2"]);

    // The QR daemon dies: the other regions keep answering; the next session
    // of a QR worktree (the buffer's here) starts a new one.
    let (qr_pid, pay_pid, root_pid) = (pids[0], pids[3], pids[7]);
    kill(qr_pid);
    assert!(search(&trees[3].0, "payOne").contains("src/payOne.ts"));
    assert!(search(&master, "loadUser").contains("src/user.ts"));
    let again = daemon_of(&repo, &trees[2].0, &mut daemons);
    assert_ne!(again, qr_pid);
    assert!(
        rem_graph_daemon::is_process_alive(pay_pid) && rem_graph_daemon::is_process_alive(root_pid)
    );

    // The buffer's worktree, which started the QR daemon, goes; the daemon
    // still serves the region's tickets.
    git(
        &master,
        &[
            "worktree",
            "remove",
            "--force",
            s(&git_worktree::from_master(&repo.base, &trees[2].0)),
        ],
    );
    assert!(search(&trees[0].0, "qrOne").contains("src/qrOne.ts"));
    assert!(rem_graph_daemon::is_process_alive(again));

    // `status --json` names the region and what its daemon keeps live.
    let status: Value =
        serde_json::from_str(&repo.run(&["status", s(&trees[0].0), "--json"], true)).unwrap();
    assert_eq!(status["daemonRegion"], "buffer/qr", "{status}");
    assert!(
        status["daemonLayers"]["worktrees"].as_u64() >= Some(1),
        "{status}"
    );
    assert_eq!(status["syncQueue"]["waiting"], 0, "{status}");
    let status: Value =
        serde_json::from_str(&repo.run(&["status", s(&hotfix), "--json"], true)).unwrap();
    assert_eq!(status["daemonRegion"], "root", "{status}");
}

/// The process holding `tree`'s writer slot, once it is `pid`.
fn wait_for_writer(tree: &Path, pid: u32) {
    let deadline = Instant::now() + WAIT;
    while rem_graph_daemon::read_writer_lock(tree).map(|info| info.pid) != Some(pid) {
        assert!(
            Instant::now() < deadline,
            "{} is synced by {:?}, not by daemon {pid}",
            tree.display(),
            rem_graph_daemon::read_writer_lock(tree).map(|info| info.pid)
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A worktree's region daemon is reached from the worktree itself: a ticket
/// stops its buffer region's daemon (the frame carries the region's
/// identity, not the ticket's). And a `git switch` into a region with no
/// daemon yet starts that region's daemon at once: the daemon it left gives
/// the worktree's writer slot up as soon as it sees the branch moved, and
/// starting a region's daemon never needs that slot.
#[test]
fn a_worktree_reaches_and_moves_between_region_daemons() {
    let repo = Repo::new("move");
    let master = repo.path("master");
    repo.run(&["init", s(&master)], true);
    let layer = |name: &str, from: &str, parent: &Path| {
        let tree = repo.worktree(name, from);
        repo.run(&["init", "--parent", s(parent), s(&tree)], true);
        tree
    };
    let qr = layer("buffer/qr", "main", &master);
    let ticket = layer("ticket/qr/1", "buffer/qr", &qr);
    let pay = layer("buffer/pay", "main", &master);
    let target = layer("ticket/pay/1", "buffer/pay", &pay);
    repo.own_function(&target, "payOne");
    git(
        &master,
        &[
            "worktree",
            "remove",
            "--force",
            s(&git_worktree::from_master(&repo.base, &target)),
        ],
    );

    let mut daemons = Daemons::default();
    let qr_pid = daemon_of(&repo, &ticket, &mut daemons);
    wait_for_writer(&ticket, qr_pid);
    match rem_graph_daemon::request_daemon_shutdown(&ticket).expect("ask the region's daemon") {
        rem_graph_daemon::ShutdownOutcome::Drained { pid } => assert_eq!(pid, qr_pid),
        other => panic!("the ticket's region daemon drains: {other:?}"),
    }
    let deadline = Instant::now() + WAIT;
    while rem_graph_daemon::is_process_alive(qr_pid) {
        assert!(Instant::now() < deadline, "the drained daemon exits");
        std::thread::sleep(Duration::from_millis(50));
    }

    let qr_pid = daemon_of(&repo, &ticket, &mut daemons);
    wait_for_writer(&ticket, qr_pid);
    git(&ticket, &["switch", "-q", "ticket/pay/1"]);
    let pay_pid = daemon_of(&repo, &ticket, &mut daemons);
    assert_ne!(pay_pid, qr_pid, "the pay region gets its own daemon");
    assert!(rem_graph_daemon::is_process_alive(qr_pid));
    wait_for_writer(&ticket, pay_pid);
    assert!(search(&ticket, "payOne").contains("src/payOne.ts"));
}

/// The branches whose worktrees have a client at some daemon of the store.
#[cfg(unix)]
fn client_branches(tree: &Path) -> std::collections::BTreeSet<String> {
    rem_graph_daemon::store_client_branches(tree).expect("every daemon answers")
}

/// A layer a session uses is not removed under it (ARCHITECT 4.4): `layers
/// rm` refuses it and `layers prune` keeps it, until the session ends.
#[cfg(unix)]
#[test]
fn a_layer_with_a_session_is_not_removed() {
    use std::io::{BufRead, BufReader, Write};
    let repo = Repo::new("inuse");
    let master = repo.path("master");
    repo.run(&["init", s(&master)], true);
    let qr = repo.worktree("buffer/qr", "main");
    repo.run(&["init", "--parent", s(&master), s(&qr)], true);
    let ticket = repo.worktree("ticket/qr/1", "buffer/qr");
    repo.run(&["init", "--parent", s(&qr), s(&ticket)], true);
    let mut daemons = Daemons::default();
    daemon_of(&repo, &ticket, &mut daemons);

    // A session naming the ticket, held open.
    let socket = rem_graph_daemon::recorded_socket_path(&ticket).unwrap();
    let session = std::os::unix::net::UnixStream::connect(&socket).unwrap();
    BufReader::new(&session)
        .read_line(&mut String::new())
        .unwrap();
    (&session)
        .write_all(
            format!(
                "{}\n",
                json!({ "hostPid": std::process::id(), "worktree": ticket })
            )
            .as_bytes(),
        )
        .unwrap();
    let branch = "refs/heads/ticket/qr/1".to_string();
    let deadline = Instant::now() + WAIT;
    while !client_branches(&ticket).contains(&branch) {
        assert!(
            Instant::now() < deadline,
            "the daemon reports the session's branch"
        );
        std::thread::sleep(Duration::from_millis(50));
    }

    let refused = repo
        .command(&["layers", "rm", "ticket/qr/1", "-p", s(&master)], true)
        .output()
        .unwrap();
    assert!(!refused.status.success(), "rm refuses a layer in use");
    let why = String::from_utf8_lossy(&refused.stderr);
    assert!(why.contains("a session is using"), "{why}");
    // Its branch deleted, the ticket's layer is a prune candidate; it stays.
    // (git refuses `branch -D` of a checked-out branch; drop the ref itself.)
    git(&master, &["update-ref", "-d", "refs/heads/ticket/qr/1"]);
    let kept = repo.run(&["layers", "prune", "-p", s(&master)], true);
    assert!(kept.contains("Kept the layer of ticket/qr/1"), "{kept}");
    assert!(
        repo.run(&["layers", s(&master)], true)
            .contains("ticket/qr/1")
    );

    drop(session);
    let deadline = Instant::now() + WAIT;
    while client_branches(&ticket).contains(&branch) {
        assert!(Instant::now() < deadline, "the ended session leaves");
        std::thread::sleep(Duration::from_millis(50));
    }
    let pruned = repo.run(&["layers", "prune", "-p", s(&master)], true);
    assert!(
        pruned.contains("Removed the layer of ticket/qr/1"),
        "{pruned}"
    );
}
