//! One explore call locates a natural-language question with semantic search
//! and traces it through the graph (design R-AUTO): no second tool call, no
//! agent orchestration. Semantic seeds apply only to the project a server was
//! started for; another `projectPath` gets the graph-only answer.
//!
//! The model is the synthetic one (every token embeds alike), so the semantic
//! channel cannot tell chunks apart and BM25 does the locating. That is enough
//! to prove the wiring; ranking quality is the parity tests' and G0's job.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

#[path = "support/semantic_project.rs"]
mod semantic_project;
#[path = "support/synthetic_model.rs"]
mod synthetic_model;
use semantic_project::{QUESTION, write_project};

/// Tests run in parallel and the clock may tick in microseconds, so a counter
/// keeps every test directory distinct.
static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct TestDir(PathBuf);

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn test_dir() -> TestDir {
    let dir = TestDir(std::env::temp_dir().join(format!(
        "rem-graph-semantic-explore-{}-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )));
    synthetic_model::write_model(&dir.0.join("model"));
    dir
}

fn cli(dir: &TestDir, args: &[&str], semantic: bool) -> String {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_rem-graph"));
    cmd.args(args)
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_NO_WATCH", "1")
        .env("REM_GRAPH_MODEL_PATH", dir.0.join("model"))
        .env_remove("REM_GRAPH_SEMANTIC");
    if !semantic {
        cmd.env("REM_GRAPH_SEMANTIC", "0");
    }
    let output = cmd.output().expect("run rem-graph binary");
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).expect("utf8 stdout")
}

fn routing_log(root: &Path) -> Vec<Value> {
    fs::read_to_string(root.join(".rem-graph/routing.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn routing_log_rotates_without_persisting_prompts() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);

    let log_path = root.join(".rem-graph/routing.jsonl");
    let old_marker = "legacy-prompt-marker";
    let new_symbol_marker = "pruneLru";
    let new_nl_marker = "new-nl-prompt-marker";
    fs::write(
        &log_path,
        format!("{{\"query\":\"{old_marker}\"}}\n").repeat(40_000),
    )
    .unwrap();

    for query in [
        new_symbol_marker,
        &format!("what expires soon {new_nl_marker}"),
    ] {
        let response = cli(&dir, &["semantic", query, "-p", root_str], true);
        assert_eq!(
            serde_json::from_str::<Value>(&response).unwrap()["query"],
            query
        );
        cli(&dir, &["explore", query, "-p", root_str], true);
    }

    let rotated = fs::read_to_string(root.join(".rem-graph/routing.jsonl.1")).unwrap();
    assert!(rotated.contains(old_marker));
    let current = fs::read_to_string(&log_path).unwrap();
    assert!(!rotated.contains(new_symbol_marker));
    assert!(!rotated.contains(new_nl_marker));
    assert!(!current.contains(new_symbol_marker));
    assert!(!current.contains(new_nl_marker));

    let mut lines = current.lines();
    for route in ["symbol", "nl"] {
        let record: Value = serde_json::from_str(lines.next().unwrap()).unwrap();
        assert_eq!(record["route"], route);
        assert!(record["ts"].as_u64().is_some(), "{record}");
        assert!(record["tokens"].as_u64().is_some(), "{record}");
        assert!(record["seeds"].as_u64().is_some(), "{record}");
        assert!(record["nameRatio"].as_f64().is_some(), "{record}");
        assert_eq!(record.as_object().unwrap().len(), 5, "{record}");
    }
    assert!(lines.next().is_none());
}

#[test]
fn one_explore_call_locates_a_question_and_traces_its_callers() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);

    let on = cli(&dir, &["explore", QUESTION, "-p", root_str], true);
    let first_file = on.lines().find(|l| l.starts_with("#### ")).unwrap_or("");
    assert!(
        first_file.starts_with("#### src/cache.ts"),
        "the located file leads:\n{on}"
    );
    assert!(
        on.contains("#### src/tick.ts"),
        "its caller is traced in the same call:\n{on}"
    );

    let off = cli(&dir, &["explore", QUESTION, "-p", root_str], false);
    assert!(
        !off.contains("#### src/cache.ts"),
        "the graph-only path cannot locate it, or this test proves nothing:\n{off}"
    );

    let log = routing_log(&root);
    assert_eq!(log.len(), 1, "{log:?}");
    assert_eq!(log[0]["route"], "nl");
    assert!(log[0].get("query").is_none());
    assert!(log[0]["seeds"].as_u64().unwrap() >= 1);
}

fn probe(dir: &TestDir, root: &str, query: &str, semantic: bool) -> Value {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_rem-graph"));
    cmd.args(["probe", "-p", root])
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_NO_WATCH", "1")
        .env("REM_GRAPH_MODEL_PATH", dir.0.join("model"))
        .env_remove("REM_GRAPH_SEMANTIC")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    if !semantic {
        cmd.env("REM_GRAPH_SEMANTIC", "0");
    }
    let mut child = cmd.spawn().expect("run rem-graph probe");
    writeln!(child.stdin.take().unwrap(), "{query}").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).expect("one JSON line")
}

/// The G0 benchmark (T6) scores the probe's roots as `explore`'s roots, so
/// they must be the ones `explore` renders.
#[test]
fn the_probe_reports_the_roots_explore_starts_from() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);

    let on = probe(&dir, root_str, QUESTION, true);
    assert_eq!(on["route"], "nl");
    assert_eq!(on["roots"][0]["path"], "src/cache.ts", "{on}");
    assert!(on["roots"][0]["start"].as_i64().unwrap() >= 1, "{on}");
    assert!(!on["chunks"].as_array().unwrap().is_empty(), "{on}");

    let off = probe(&dir, root_str, QUESTION, false);
    assert_eq!(off["chunks"], json!([]), "{off}");
    assert!(
        off["roots"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["path"] != "src/cache.ts"),
        "semantic off roots on the name search, as explore does:\n{off}"
    );
}

/// `semantic` only locates: Semble's JSON for the chunk that answers the
/// question, snippet trimmed by `--max-snippet-lines`, no graph. With semantic
/// search off it fails and points to explore.
#[test]
fn semantic_locates_the_question_as_semble_json() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);

    let run = |extra: &[&str]| -> Value {
        let mut args = vec!["semantic", QUESTION, "-p", root_str];
        args.extend_from_slice(extra);
        serde_json::from_str(cli(&dir, &args, true).trim()).expect("Semble JSON")
    };
    // Default `maxSnippetLines` is 0 (locations + symbols + matched only, no snippet body).
    let out = run(&[]);
    assert_eq!(out["query"], QUESTION, "{out}");
    let first = &out["results"][0];
    assert_eq!(first["file_path"], "src/cache.ts", "{out}");
    assert_eq!(first["start_line"], 1, "{out}");
    assert!(first["score"].as_f64().unwrap() > 0.0, "{out}");
    assert!(
        first.get("content").is_none(),
        "default semantic omits snippet content: {out}"
    );
    assert_eq!(first["symbols"], serde_json::json!(["pruneLru"]), "{out}");
    // Explicit `--max-snippet-lines 10` returns source snippets.
    let with_snippet = run(&["--max-snippet-lines", "10"]);
    assert!(
        with_snippet["results"][0]["content"]
            .as_str()
            .unwrap()
            .contains("pruneLru"),
        "{with_snippet}"
    );
    let located = run(&["--max-snippet-lines", "0", "--top-k", "1"]);
    assert_eq!(located["results"].as_array().unwrap().len(), 1, "{located}");
    assert!(located["results"][0].get("content").is_none(), "{located}");
    assert!(
        located.get("batchRead").is_none(),
        "single-symbol semantic answer must omit batchRead: {located}"
    );
    // Locations only still name the symbol to pass on to explore.
    assert_eq!(
        located["results"][0]["symbols"],
        serde_json::json!(["pruneLru"]),
        "{located}"
    );
    // When >= 2 valid symbols are located across results, additive `batchRead` is attached.
    let batch_read = out["batchRead"]
        .as_array()
        .expect("multi-symbol semantic answer must attach additive batchRead");
    assert!(
        batch_read.len() >= 2,
        "expected >= 2 batchRead hints, got {batch_read:?}"
    );
    assert!(
        batch_read
            .iter()
            .any(|v| v.as_str().is_some_and(|s| s.ends_with("pruneLru"))),
        "expected pruneLru in batchRead, got {batch_read:?}"
    );

    // No model anywhere: BM25 and Semble's ranking still locate it.
    let empty = dir.0.join("no-model");
    fs::create_dir_all(&empty).unwrap();
    let bare = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["semantic", QUESTION, "-p", root_str])
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_NO_WATCH", "1")
        .env("REM_GRAPH_MODEL_PATH", &empty)
        .env("HF_HOME", &empty)
        .env_remove("HF_HUB_CACHE")
        .env_remove("REM_GRAPH_SEMANTIC")
        .output()
        .unwrap();
    assert!(bare.status.success(), "{bare:?}");
    let bare: Value = serde_json::from_slice(&bare.stdout).expect("Semble JSON");
    assert_eq!(bare["results"][0]["file_path"], "src/cache.ts", "{bare}");

    let off = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["semantic", QUESTION, "-p", root_str])
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_NO_WATCH", "1")
        .env("REM_GRAPH_MODEL_PATH", dir.0.join("model"))
        .env("REM_GRAPH_SEMANTIC", "0")
        .output()
        .unwrap();
    assert!(!off.status.success(), "{off:?}");
    assert!(
        String::from_utf8_lossy(&off.stdout).contains("rem_graph_explore"),
        "{off:?}"
    );
}

#[test]
fn drifted_text_cannot_move_semantic_hits_or_explore_seeds() {
    let dir = test_dir();
    let root = dir.0.join("p");
    fs::create_dir(&root).unwrap();
    let indexed = "export function pruneCache() { return 1; }\n";
    let path = root.join("a.ts");
    fs::write(&path, indexed).unwrap();
    fs::write(root.join("b.ts"), indexed).unwrap();
    let modified = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let set_stamp = || {
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap()
    };
    set_stamp();
    let project = root.to_str().unwrap();
    cli(&dir, &["init", project], true);
    let revision = || {
        rem_graph_store::Store::open(&root.join(".rem-graph/rem-graph.db"))
            .unwrap()
            .chunk_view(256)
            .unwrap()
            .unwrap()
            .revision()
            .unwrap()
    };
    let before = revision();
    let ask = || {
        let engine = rem_graph_mcp::RemGraphEngine::open(&root).unwrap();
        let query = "how does pruneCache discard entries";
        let result = engine.execute(
            "rem_graph_semantic",
            &json!({"query": query, "maxSnippetLines": 10}),
        );
        let answer: Value = serde_json::from_str(&result.content[0].text).unwrap();
        let probe = engine.probe(query, 2).unwrap();
        assert_eq!(probe["route"], "nl");
        (answer["results"].clone(), probe["roots"].clone())
    };

    // No disk text for a.ts: its callback returns None while b.ts stays live.
    fs::remove_file(&path).unwrap();
    let control = ask();
    assert_eq!(control.0.as_array().unwrap().len(), 2);
    assert_eq!(control.0[0]["file_path"], "b.ts");
    assert!(
        control.0[0]["content"]
            .as_str()
            .unwrap()
            .contains("return 1")
    );
    assert_eq!(control.0[1]["file_path"], "a.ts");
    assert!(control.0[1].get("content").is_none());
    assert!(control.0[1].get("matched").is_none());
    assert_eq!(control.1[0]["path"], "b.ts");
    for body in ["return 2", "return 3"] {
        fs::write(&path, indexed.replace("return 1", body)).unwrap();
        set_stamp();
        let stat = fs::metadata(&path).unwrap();
        assert_eq!(stat.len(), indexed.len() as u64);
        assert_eq!(stat.modified().unwrap(), modified);
        let actual = ask();
        assert_eq!(revision(), before);
        assert_eq!(actual, control, "unverified definition affected ranking");
    }

    // Make the edit visible to incremental sync's metadata scan.
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(modified + Duration::from_secs(1))
        .unwrap();
    cli(&dir, &["sync", project], true);
    assert_ne!(revision(), before);
    let synced = ask();
    assert_eq!(synced.0[0]["file_path"], "a.ts");
    assert!(
        synced.0[0]["content"]
            .as_str()
            .unwrap()
            .contains("return 3")
    );
    assert_eq!(synced.1[0]["path"], "a.ts");
}

#[test]
fn a_name_bag_keeps_the_graph_path_and_is_logged_as_such() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);
    let on = cli(
        &dir,
        &["explore", "pruneLru loadUser", "-p", root_str],
        true,
    );
    let off = cli(
        &dir,
        &["explore", "pruneLru loadUser", "-p", root_str],
        false,
    );
    assert_eq!(on, off);
    let log = routing_log(&root);
    assert_eq!(log[0]["route"], "symbol");
    assert_eq!(log[0]["nameRatio"], 1.0);
    assert_eq!(log[0]["seeds"], 0);
}

/// Agents send long bags of names and descriptive words expecting the call
/// path between the names. Such a query is seeded by meaning instead, so the
/// answer says so; a sentence, a name bag and a sentence about one symbol do not.
#[test]
fn a_long_mix_of_names_and_prose_is_told_it_was_seeded_by_meaning() {
    const NOTE: &str = "Seeded by meaning: this query mixes symbol names (pruneLru, loadUser)";
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);
    let explore =
        |query: &str, semantic: bool| cli(&dir, &["explore", query, "-p", root_str], semantic);

    let mixed = "pruneLru loadUser entries deadline expired cache eviction policy";
    assert!(
        explore(mixed, true).contains(NOTE),
        "{}",
        explore(mixed, true)
    );
    assert!(!explore(mixed, false).contains("Seeded by meaning"));
    for query in [
        QUESTION,
        "pruneLru loadUser",
        "pruneLru entries deadline expired cache eviction policy",
    ] {
        let out = explore(query, true);
        assert!(!out.contains("Seeded by meaning"), "{query}:\n{out}");
    }
}

/// Six files that say "quá hạn", so they outrank the small project's own for
/// that question.
fn write_overdue_files(root: &Path) {
    for n in 1..=6 {
        fs::write(
            root.join(format!("src/overdue{n}.ts")),
            format!(
                "// quá hạn quá hạn\nexport function overdue{n}(id: string) {{\n  return id;\n}}\n"
            ),
        )
        .unwrap();
    }
}

fn write_terms(root: &Path, table: Value) {
    let text = json!({ "terms": table }).to_string();
    fs::write(root.join(".rem-graph/terms.json"), text).unwrap();
}

fn result_files(answer: &Value) -> Vec<&str> {
    let results = answer["results"].as_array().unwrap();
    results
        .iter()
        .map(|r| r["file_path"].as_str().unwrap())
        .collect()
}

/// The terms table maps words the code never spells to its names. `semantic`
/// searches the question as asked and gives its last result to the first name's
/// definition; `explore` searches for the names. Either way it stays a prose
/// question, even when the names outnumber its own words.
#[test]
fn a_term_locates_what_the_question_does_not_spell() {
    const ASKED: &str = "quá hạn";
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    write_overdue_files(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);
    let semantic = |extra: &[&str]| -> Value {
        let mut args = vec!["semantic", ASKED, "-p", root_str];
        args.extend_from_slice(extra);
        serde_json::from_str(cli(&dir, &args, true).trim()).expect("Semble JSON")
    };
    let plain = semantic(&[]);
    assert!(plain.get("terms").is_none());
    assert_eq!(plain["results"].as_array().unwrap().len(), 5, "{plain}");
    assert!(!result_files(&plain).contains(&"src/cache.ts"), "{plain}");
    let plain_one = semantic(&["--top-k", "1"]);

    write_terms(&root, json!({ "quá hạn": ["pruneLru", "loadUser"] }));
    let out = semantic(&[]);
    assert_eq!(out["query"], ASKED, "{out}");
    assert_eq!(
        out["terms"],
        json!([{"phrase": "quá hạn", "names": ["pruneLru", "loadUser"]}]),
        "{out}"
    );
    let results = out["results"].as_array().unwrap();
    assert_eq!(results.len(), 5, "{out}");
    assert_eq!(results[..4], plain["results"].as_array().unwrap()[..4]);
    assert_eq!(results[4]["file_path"], "src/cache.ts", "{out}");
    assert_eq!(results[4]["score"], 0.0, "{out}");
    assert_eq!(results[4]["symbols"], json!(["pruneLru"]), "{out}");
    // Three names of the question's results, then the definition.
    let batch = out["batchRead"].as_array().unwrap();
    assert_eq!(batch.len(), 4, "{out}");
    assert_eq!(batch[3], "pruneLru", "{out}");

    let one = semantic(&["--top-k", "1"]);
    assert_eq!(one["results"], plain_one["results"]);

    // A definition edited since its sync keeps its place without its text.
    let cache = root.join("src/cache.ts");
    let source = fs::read_to_string(&cache).unwrap();
    fs::write(&cache, format!("// moved\n{source}")).unwrap();
    let drifted = semantic(&["--max-snippet-lines", "10"]);
    let last = &drifted["results"][4];
    assert_eq!(last["file_path"], "src/cache.ts", "{drifted}");
    assert!(last.get("content").is_none(), "{drifted}");
    fs::write(&cache, source).unwrap();

    let explored = cli(&dir, &["explore", ASKED, "-p", root_str], true);
    assert!(explored.contains("#### src/cache.ts"), "{explored}");
    let log = routing_log(&root);
    assert_eq!(log.len(), 1, "{log:?}");
    assert_eq!(log[0]["route"], "nl", "{log:?}");
    assert!(log[0].get("query").is_none());
}

/// A term that points at the wrong code costs the answer its last result, never
/// the flows of the others.
#[test]
fn a_wrong_term_keeps_the_flows_of_the_other_results() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    write_overdue_files(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);
    let flow = |id: &str, symbol: &str| {
        let text = json!({
            "id": id, "title": id, "description": id,
            "steps": [{ "role": "logic", "symbol": symbol }],
        });
        let path = root.join(format!(".rem-graph/flows/{id}.json"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text.to_string()).unwrap();
    };
    let ask = || -> Value {
        let args = ["semantic", "quá hạn", "-p", root_str];
        serde_json::from_str(cli(&dir, &args, true).trim()).expect("Semble JSON")
    };
    let plain = ask();
    // Named so that the wrong one comes first by id.
    flow("a-wrong", "loadUser");
    for (rank, id) in [(1, "z-second"), (3, "y-fourth")] {
        let symbol = plain["results"][rank]["symbols"][0].as_str().unwrap();
        flow(id, symbol);
    }
    let ids = |answer: &Value| -> Vec<String> {
        let flows = answer["flows"].as_array().unwrap();
        flows
            .iter()
            .map(|f| f["id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(ids(&ask()), ["z-second", "y-fourth"]);
    write_terms(&root, json!({ "quá hạn": "loadUser" }));
    assert_eq!(ids(&ask()), ["z-second", "y-fourth", "a-wrong"]);
}

/// The result shown for a term names the term's symbol first, though its chunk
/// maps to the class around it or to the symbols before it.
#[test]
fn a_definition_is_named_first_by_the_result_that_shows_it() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    write_overdue_files(&root);
    let small = |name: &str| format!("export function {name}() {{\n  return 1;\n}}\n");
    fs::write(
        root.join("src/many.ts"),
        ["one", "two", "three", "four"].map(small).concat(),
    )
    .unwrap();
    let body = "    total += Math.round(total / 3) + 7;\n".repeat(40);
    fs::write(
        root.join("src/vault.ts"),
        format!(
            "export class Vault {{\n  open() {{\n    return 1;\n  }}\n\n  settle(total: number) {{\n{body}    return total;\n  }}\n}}\n"
        ),
    )
    .unwrap();
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);
    let last = |name: &str| -> Value {
        write_terms(&root, json!({ "quá hạn": name }));
        let args = ["semantic", "quá hạn", "-p", root_str];
        let out: Value = serde_json::from_str(cli(&dir, &args, true).trim()).unwrap();
        out["results"][4].clone()
    };
    let four = last("four");
    assert_eq!(four["file_path"], "src/many.ts", "{four}");
    assert_eq!(four["symbols"], json!(["four", "one", "two", "three"]));
    let settle = last("Vault.settle");
    assert_eq!(settle["file_path"], "src/vault.ts", "{settle}");
    assert_eq!(settle["symbols"][0], "settle", "{settle}");
    // The method starts on line 6; most of what is shown is its body.
    assert!(settle["end_line"].as_u64().unwrap() > 12, "{settle}");
}

/// Without the model a question whose words are nowhere finds nothing. The
/// definitions answer it, or the terms say which name is gone.
#[test]
fn terms_answer_a_question_that_finds_nothing() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);
    fs::remove_dir_all(dir.0.join("model")).unwrap();
    let ask = |top_k: &str| -> Value {
        let output = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
            .args(["semantic", "quá hạn", "-p", root_str, "--top-k", top_k])
            .env("REM_GRAPH_NO_DAEMON", "1")
            .env("REM_GRAPH_NO_WATCH", "1")
            .env("REM_GRAPH_MODEL_PATH", dir.0.join("model"))
            .env("HF_HOME", dir.0.join("model"))
            .env_remove("HF_HUB_CACHE")
            .env_remove("REM_GRAPH_SEMANTIC")
            .output()
            .unwrap();
        serde_json::from_slice(&output.stdout).unwrap_or_else(|_| panic!("{output:?}"))
    };
    write_terms(&root, json!({ "quá hạn": "Vanished" }));
    let nothing = ask("5");
    assert_eq!(nothing["error"], "No results found.", "{nothing}");
    assert_eq!(nothing["terms"][0]["missing"], json!(["Vanished"]));

    write_terms(
        &root,
        json!({ "quá hạn": ["loadUser", "Vanished", "pruneLru", "route"] }),
    );
    let two = ask("2");
    assert_eq!(result_files(&two), ["src/user.ts", "src/cache.ts"], "{two}");
    assert_eq!(result_files(&ask("1")), ["src/user.ts"]);
}

/// `Ghost.tick` is not in the index, only some other `tick` is: a table that
/// names it must not bring that one's neighbors. Someone who types it is asking
/// for the closest thing there is.
#[test]
fn a_term_the_index_lost_brings_no_neighbors() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);
    write_terms(&root, json!({ "quá hạn": "Ghost.tick" }));
    let ask = |query: &str| -> Value {
        let args = ["semantic", query, "-p", root_str, "--top-k", "1"];
        serde_json::from_str(cli(&dir, &args, true).trim()).expect("Semble JSON")
    };
    let out = ask("find id in db quá hạn");
    assert_eq!(out["terms"][0]["missing"], json!(["Ghost.tick"]), "{out}");
    assert!(out.get("related").is_none(), "{out}");
    let typed = ask("find id in db quá hạn Ghost.tick");
    assert_eq!(typed["related"][0]["symbol"], "pruneLru", "{typed}");

    // A valid declared term that the user did not type still brings its graph
    // neighbors with `of` naming the declared symbol.
    write_terms(&root, json!({ "quá hạn": "tick" }));
    let valid = ask("find id in db quá hạn");
    assert!(valid["terms"][0].get("missing").is_none(), "{valid}");
    assert_eq!(valid["related"][0]["symbol"], "pruneLru", "{valid}");
    assert_eq!(valid["related"][0]["of"], "tick", "{valid}");
}

/// Serve `root` over stdio, ask the question of it and of `other` by
/// `projectPath`, and return both answers.
fn serve_and_ask(dir: &TestDir, root: &Path, other: &Path) -> (String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["serve", "--mcp", "--path"])
        .arg(root)
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_NO_WATCH", "1")
        .env("REM_GRAPH_MODEL_PATH", dir.0.join("model"))
        .env_remove("REM_GRAPH_SEMANTIC")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn serve --mcp");
    let call = |id: u64, args: Value| {
        json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
               "params": {"name": "rem_graph_explore", "arguments": args}})
    };
    let frames = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
               "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                          "clientInfo": {"name": "t", "version": "0"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        call(2, json!({"query": QUESTION})),
        call(3, json!({"query": QUESTION, "projectPath": other})),
    ];
    let mut stdin = child.stdin.take().unwrap();
    for frame in frames {
        writeln!(stdin, "{frame}").unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    let mut answers = std::collections::HashMap::new();
    for line in String::from_utf8(output.stdout).unwrap().lines() {
        let v: Value = serde_json::from_str(line).unwrap();
        if let Some(text) = v["result"]["content"][0]["text"].as_str() {
            answers.insert(v["id"].as_u64().unwrap(), text.to_string());
        }
    }
    (
        answers.remove(&2).expect("root answer"),
        answers.remove(&3).expect("other answer"),
    )
}

#[test]
fn only_the_served_root_gets_semantic_seeds() {
    let dir = test_dir();
    let (root, other) = (dir.0.join("p"), dir.0.join("q"));
    write_project(&root);
    write_project(&other);
    cli(&dir, &["init", root.to_str().unwrap()], true);
    cli(&dir, &["init", other.to_str().unwrap()], true);

    let (root_answer, other_answer) = serve_and_ask(&dir, &root, &other);
    assert!(root_answer.contains("#### src/cache.ts"), "{root_answer}");
    let graph_only = cli(
        &dir,
        &["explore", QUESTION, "-p", other.to_str().unwrap()],
        false,
    );
    assert_eq!(
        other_answer.trim_end(),
        graph_only.trim_end(),
        "another projectPath answers as the graph-only path"
    );
    assert_eq!(routing_log(&root).len(), 1);
    assert!(
        routing_log(&other).is_empty(),
        "nothing routed for the other project"
    );
}

/// A process that answers in-process with this model directory finds a model
/// file but cannot load it, so it searches with BM25 alone; the daemon,
/// started with the good model, answers with it.
fn broken_model(dir: &TestDir) -> PathBuf {
    let broken = dir.0.join("broken-model");
    fs::create_dir_all(&broken).unwrap();
    fs::write(broken.join("model.safetensors"), b"not a model").unwrap();
    broken
}

/// Wait for the CLI itself, not EOF on pipes inherited by a detached daemon.
fn daemon_cli_output(cmd: &mut Command) -> (String, String) {
    let capture = assert_fs::TempDir::new().unwrap();
    let stdout = capture.path().join("stdout");
    let stderr = capture.path().join("stderr");
    let status = cmd
        .stdin(std::process::Stdio::null())
        .stdout(fs::File::create(&stdout).unwrap())
        .stderr(fs::File::create(&stderr).unwrap())
        .status()
        .expect("run rem-graph binary");
    let err = fs::read_to_string(stderr).unwrap();
    assert!(status.success(), "{cmd:?}: {err}");
    (fs::read_to_string(stdout).unwrap(), err)
}

fn daemon_cli_stdout(cmd: &mut Command) -> String {
    daemon_cli_output(cmd).0
}

/// Run the binary with daemons allowed and `model` as its model directory.
fn cli_daemon(args: &[&str], model: &Path, no_daemon: bool) -> String {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_rem-graph"));
    cmd.args(args)
        .env("REM_GRAPH_NO_WATCH", "1")
        .env("REM_GRAPH_MODEL_PATH", model)
        .env_remove("REM_GRAPH_SEMANTIC")
        .env_remove("REM_GRAPH_NO_DAEMON");
    if no_daemon {
        cmd.env("REM_GRAPH_NO_DAEMON", "1");
    }
    daemon_cli_stdout(&mut cmd)
}

/// The live daemon's pid once its socket accepts, waiting up to 20 s.
fn running_daemon(project: &Path) -> Option<u32> {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        let pid = fs::read_to_string(rem_graph_daemon::daemon_pid_path(project).ok()?)
            .ok()
            .and_then(|raw| rem_graph_daemon::decode_lock_info(&raw))
            .map(|info| info.pid)
            .filter(|&pid| pid > 0 && rem_graph_daemon::is_process_alive(pid));
        let socket = rem_graph_daemon::recorded_socket_path(project).ok();
        if let (Some(pid), Some(socket)) = (pid, socket)
            && rem_graph_daemon::rendezvous_accepts(&socket)
        {
            return Some(pid);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

struct KillOnDrop(u32);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        rem_graph_daemon::terminate_pid(self.0);
    }
}

/// The first short-lived call starts the shared daemon and answers itself;
/// later `explore` and prompt-hook calls are answered by that daemon, which
/// keeps the model loaded (chunks are read on demand by each query).
/// `REM_GRAPH_SEMANTIC=0` still reaches the caller, and `REM_GRAPH_NO_DAEMON=1`
/// answers in-process.
#[test]
fn explore_and_the_prompt_hook_ask_the_running_daemon() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    let good = dir.0.join("model");
    cli(&dir, &["init", root_str], true);

    let first = cli_daemon(&["explore", QUESTION, "-p", root_str], &good, false);
    assert!(first.contains("#### src/cache.ts"), "{first}");
    let pid = running_daemon(&root).expect("the first call starts a daemon");
    let _kill = KillOnDrop(pid);
    let log = rem_graph_daemon::daemon_log_path(&root).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while !fs::read_to_string(&log).is_ok_and(|l| l.contains("semantic model loaded")) {
        assert!(
            Instant::now() < deadline,
            "the daemon loads the model before any query:\n{}",
            fs::read_to_string(&log).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(50));
    }

    let broken = broken_model(&dir);
    let via_daemon = cli_daemon(&["explore", QUESTION, "-p", root_str], &broken, false);
    assert_eq!(
        via_daemon, first,
        "the daemon answers with its loaded model"
    );

    let hook = cli_daemon(
        &[
            "prompt-hook",
            "--path",
            root_str,
            "--query",
            &format!("what calls the code that will {QUESTION}"),
        ],
        &broken,
        false,
    );
    assert!(hook.contains("#### src/cache.ts"), "{hook}");

    let mut off = Command::new(env!("CARGO_BIN_EXE_rem-graph"));
    off.args(["explore", QUESTION, "-p", root_str])
        .env("REM_GRAPH_SEMANTIC", "0")
        .env("REM_GRAPH_MODEL_PATH", &good)
        .env_remove("REM_GRAPH_NO_DAEMON");
    let off = daemon_cli_stdout(&mut off);
    assert!(
        !off.contains("#### src/cache.ts"),
        "the switch reaches a caller even while a semantic daemon runs:\n{off}"
    );

    // With the daemon gone, `REM_GRAPH_NO_DAEMON=1` answers in-process and
    // starts none; its broken model leaves BM25 alone, which still locates
    // the question.
    drop(_kill);
    let gone = Instant::now() + Duration::from_secs(20);
    while rem_graph_daemon::is_process_alive(pid) {
        assert!(Instant::now() < gone, "the daemon stops");
        std::thread::sleep(Duration::from_millis(50));
    }
    let in_process = cli_daemon(&["explore", QUESTION, "-p", root_str], &broken, true);
    assert!(
        in_process.contains("#### src/cache.ts"),
        "a broken model falls back to BM25:\n{in_process}"
    );
    std::thread::sleep(Duration::from_millis(500));
    let restarted = fs::read_to_string(rem_graph_daemon::daemon_pid_path(&root).unwrap())
        .ok()
        .and_then(|raw| rem_graph_daemon::decode_lock_info(&raw))
        .is_some_and(|info| info.pid != pid && rem_graph_daemon::is_process_alive(info.pid));
    assert!(!restarted, "REM_GRAPH_NO_DAEMON=1 starts no daemon");
}

/// Ask the question through `serve --mcp`, daemons allowed: with one running
/// for `root`, the session is a proxy and the daemon answers.
fn proxy_ask(dir: &TestDir, root: &Path, switch_off: bool) -> String {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_rem-graph"));
    cmd.args(["serve", "--mcp", "--path"])
        .arg(root)
        .env("REM_GRAPH_NO_WATCH", "1")
        .env("REM_GRAPH_MODEL_PATH", dir.0.join("model"))
        .env_remove("REM_GRAPH_NO_DAEMON")
        .env_remove("REM_GRAPH_SEMANTIC")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if switch_off {
        cmd.env("REM_GRAPH_SEMANTIC", "0");
    }
    let mut child = cmd.spawn().expect("spawn serve --mcp");
    let frames = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
               "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                          "clientInfo": {"name": "t", "version": "0"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
               "params": {"name": "rem_graph_explore", "arguments": {"query": QUESTION}}}),
    ];
    let mut stdin = child.stdin.take().unwrap();
    for frame in frames {
        writeln!(stdin, "{frame}").unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|v| v["id"] == 2)
        .and_then(|v| v["result"]["content"][0]["text"].as_str().map(String::from))
        .expect("an answer to the explore call")
}

/// The switch belongs to the caller, not to the daemon it shares: a session
/// started with `REM_GRAPH_SEMANTIC=0` gets the graph-only answer from a daemon
/// that has semantic search on, and one without it gets the semantic answer.
#[test]
fn the_switch_reaches_a_session_served_by_a_semantic_daemon() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);

    let model = dir.0.join("model");
    cli_daemon(&["explore", QUESTION, "-p", root_str], &model, false);
    let pid = running_daemon(&root).expect("the first call starts a daemon");
    let _kill = KillOnDrop(pid);

    let on = proxy_ask(&dir, &root, false);
    assert!(on.contains("#### src/cache.ts"), "daemon seeds:\n{on}");
    let off = proxy_ask(&dir, &root, true);
    assert!(
        !off.contains("#### src/cache.ts"),
        "the caller's switch is honored by the daemon:\n{off}"
    );
}

/// A file the watcher syncs is found by the very next question the daemon
/// answers: chunks are read on demand, so there is no index to go stale.
#[test]
fn a_watcher_sync_is_seen_by_the_next_question_to_the_daemon() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);
    let ask = |question: &str| -> String {
        daemon_cli_stdout(
            Command::new(env!("CARGO_BIN_EXE_rem-graph"))
                .args(["explore", question, "-p", root_str])
                .env("REM_GRAPH_MODEL_PATH", dir.0.join("model"))
                .env_remove("REM_GRAPH_NO_WATCH")
                .env_remove("REM_GRAPH_NO_DAEMON")
                .env_remove("REM_GRAPH_SEMANTIC"),
        )
    };
    let question = "where are stale entries swept away";
    assert!(!ask(question).contains("#### src/extra.ts"));
    let pid = running_daemon(&root).expect("the first call starts a daemon");
    let _kill = KillOnDrop(pid);

    fs::write(
        root.join("src/extra.ts"),
        "export function sweepStale(list: Item[]) {\n  // sweep away stale entries\n  return list.filter((e) => e.deadline > 0);\n}\n",
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let answer = ask(question);
        if answer.contains("#### src/extra.ts") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the synced file never reached an answer:\n{answer}\n{}",
            fs::read_to_string(rem_graph_daemon::daemon_log_path(&root).unwrap())
                .unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Run `cmd`, a cold `explore` of `root`, reading its output pipes to the end as
/// an agent does. The daemon it starts must not hold them, or the call lasts
/// until the daemon's idle exit (300 s by default, reported on Windows).
fn assert_cold_explore_releases_pipes(dir: &TestDir, root: &Path, cmd: &mut Command) {
    let started = Instant::now();
    let output = cmd
        .env("REM_GRAPH_NO_WATCH", "1")
        .env("REM_GRAPH_MODEL_PATH", dir.0.join("model"))
        .env("REM_GRAPH_DAEMON_IDLE_TIMEOUT_MS", "120000")
        .env_remove("REM_GRAPH_SEMANTIC")
        .env_remove("REM_GRAPH_NO_DAEMON")
        .output()
        .expect("run the explore command");
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(60),
        "the output pipes stayed open for {elapsed:?}"
    );
    let pid = running_daemon(root).expect("the call starts a daemon that outlives it");
    let _kill = KillOnDrop(pid);
    assert!(output.status.success(), "{output:?}");
    assert!(!output.stdout.is_empty(), "{output:?}");
}

#[test]
fn a_cold_explore_releases_its_output_pipes_while_the_daemon_runs() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    cli(&dir, &["init", root_str], true);

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_rem-graph"));
    cmd.args(["explore", QUESTION, "-p", root_str]);
    assert_cold_explore_releases_pipes(&dir, &root, &mut cmd);
}

/// PowerShell gives the CLI a pipe of its own, and the CLI also inherits the
/// pipes PowerShell writes to, which are not the CLI's stdio.
#[test]
#[cfg_attr(not(windows), ignore = "needs Windows PowerShell")]
fn a_cold_explore_in_powershell_releases_every_pipe_while_the_daemon_runs() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    cli(&dir, &["init", root.to_str().unwrap()], true);

    let mut cmd = Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "& $env:TEST_EXE explore $env:TEST_QUESTION -p $env:TEST_ROOT | Out-String; exit $LASTEXITCODE",
    ])
    .env("TEST_EXE", env!("CARGO_BIN_EXE_rem-graph"))
    .env("TEST_QUESTION", QUESTION)
    .env("TEST_ROOT", &root);
    assert_cold_explore_releases_pipes(&dir, &root, &mut cmd);
}

/// The background HTTP server has no idle exit, so a pipe it held would never
/// close: the read is bounded here, and the server is stopped either way.
#[test]
fn a_detached_http_server_releases_its_starters_output_pipes() {
    let dir = test_dir();
    let registry = dir.0.join("http");
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let addr = format!("127.0.0.1:{port}");
    let child = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["serve", "--http", "--detach", "--http-addr", &addr])
        .env("REM_GRAPH_HTTP_REGISTRY_DIR", &registry)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run rem-graph binary");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || sender.send(child.wait_with_output()));
    let output = receiver.recv_timeout(Duration::from_secs(60));

    let entry = rem_graph_daemon::http_registry::registry_file(&registry, &addr);
    let entry: Value = serde_json::from_str(
        &fs::read_to_string(entry).unwrap_or_else(|e| panic!("no registry entry: {e}; {output:?}")),
    )
    .unwrap();
    let pid = u32::try_from(entry["pid"].as_u64().unwrap()).unwrap();
    let _kill = KillOnDrop(pid);
    let output = output
        .expect("the output pipes stayed open for 60 s")
        .expect("read the output");
    assert!(output.status.success(), "{output:?}");

    let deadline = Instant::now() + Duration::from_secs(20);
    while std::net::TcpStream::connect(&addr).is_err() {
        assert!(Instant::now() < deadline, "the server never listened");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(rem_graph_daemon::is_process_alive(pid));
}

/// Parallel cold-start `rem-graph semantic` CLI commands with no daemon yet
/// must coalesce onto the one daemon they spawn instead of each running a cold
/// in-process scan.
#[test]
fn parallel_cold_start_semantic_cli_coalesces_onto_one_daemon() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap().to_string();
    let model = dir.0.join("model");
    cli(&dir, &["init", &root_str], true);

    let handles: Vec<_> = (0..5)
        .map(|_| {
            let root_str = root_str.clone();
            let model = model.clone();
            std::thread::spawn(move || {
                cli_daemon(&["semantic", QUESTION, "-p", &root_str], &model, false)
            })
        })
        .collect();
    for handle in handles {
        let out = handle.join().expect("parallel semantic CLI thread");
        assert!(out.contains("src/cache.ts"), "expected cache hit:\n{out}");
    }

    let pid = running_daemon(&root).expect("parallel semantic calls start one daemon");
    let _kill = KillOnDrop(pid);
    let log =
        fs::read_to_string(rem_graph_daemon::daemon_log_path(&root).unwrap()).unwrap_or_default();
    let cli_sessions = log.matches("name: \"rem-graph-cli\"").count();
    assert!(
        cli_sessions >= 5,
        "all 5 parallel cold-start semantic CLI calls should route through the shared daemon, \
         got {cli_sessions} daemon CLI sessions:\n{log}"
    );
}

/// When an older-release daemon is running, `rem-graph semantic` replaces it
/// with this build's daemon and answers through the new daemon instead of
/// silently falling back to in-process on every call.
#[test]
fn semantic_cli_replaces_older_release_daemon() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    let model = dir.0.join("model");
    cli(&dir, &["init", root_str], true);

    // Stand up an older-release daemon for this project.
    let mut old = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["serve", "--mcp", "--path", root_str])
        .env("REM_GRAPH_DAEMON_INTERNAL", "1")
        .env("REM_GRAPH_TEST_DAEMON_HELLO_VERSION", "0.1.0")
        .env("REM_GRAPH_NO_WATCH", "1")
        .env("REM_GRAPH_MODEL_PATH", &model)
        .env("REM_GRAPH_DAEMON_IDLE_TIMEOUT_MS", "120000")
        .env("REM_GRAPH_STARTUP_HANDSHAKE_TIMEOUT_MS", "120000")
        .env_remove("REM_GRAPH_NO_DAEMON")
        .env_remove("REM_GRAPH_SEMANTIC")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn older stand-in daemon");
    let old_pid = running_daemon(&root).expect("older stand-in daemon comes up");
    assert_eq!(old_pid, old.id());

    let out = cli_daemon(&["semantic", QUESTION, "-p", root_str], &model, false);
    assert!(out.contains("src/cache.ts"), "expected cache hit:\n{out}");

    // The older daemon must have drained and exited, replaced by a current one.
    let deadline = Instant::now() + Duration::from_secs(10);
    while old.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            let _ = old.kill();
            let _ = old.wait();
            panic!("older daemon (pid {old_pid}) was not replaced by semantic CLI");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let new_pid = running_daemon(&root).expect("replacement daemon is running");
    let _kill = KillOnDrop(new_pid);
    assert_ne!(new_pid, old_pid, "a fresh daemon must replace the old one");
    let log =
        fs::read_to_string(rem_graph_daemon::daemon_log_path(&root).unwrap()).unwrap_or_default();
    assert!(
        log.contains("name: \"rem-graph-cli\""),
        "semantic CLI should have answered via the replacement daemon:\n{log}"
    );
}

/// When a newer/foreign daemon is running, `rem-graph semantic` must fail fast
/// to in-process on the first attempt without retrying or stopping the foreign
/// daemon.
#[test]
fn semantic_cli_does_not_replace_or_retry_foreign_daemon() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    let model = dir.0.join("model");
    cli(&dir, &["init", root_str], true);

    let mut foreign = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["serve", "--mcp", "--path", root_str])
        .env("REM_GRAPH_DAEMON_INTERNAL", "1")
        .env("REM_GRAPH_TEST_DAEMON_HELLO_VERSION", "99.0.0")
        .env("REM_GRAPH_NO_WATCH", "1")
        .env("REM_GRAPH_MODEL_PATH", &model)
        .env("REM_GRAPH_DAEMON_IDLE_TIMEOUT_MS", "120000")
        .env("REM_GRAPH_STARTUP_HANDSHAKE_TIMEOUT_MS", "120000")
        .env_remove("REM_GRAPH_NO_DAEMON")
        .env_remove("REM_GRAPH_SEMANTIC")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn foreign stand-in daemon");
    let foreign_pid = running_daemon(&root).expect("foreign stand-in daemon comes up");
    let _kill = KillOnDrop(foreign_pid);
    assert_eq!(foreign_pid, foreign.id());

    let started = Instant::now();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_rem-graph"));
    cmd.args(["semantic", QUESTION, "-p", root_str])
        .env("REM_GRAPH_NO_WATCH", "1")
        .env("REM_GRAPH_MODEL_PATH", &model)
        .env("RUST_LOG", "rem_graph=debug")
        .env_remove("REM_GRAPH_SEMANTIC")
        .env_remove("REM_GRAPH_NO_DAEMON");
    let (out, err) = daemon_cli_output(&mut cmd);
    let elapsed = started.elapsed();
    assert!(out.contains("src/cache.ts"), "expected cache hit:\n{out}");
    assert_eq!(
        err.matches("foreign_daemon").count(),
        1,
        "CLI must fail fast once on ForeignDaemon with reason=foreign_daemon:\n{err}"
    );
    assert!(
        err.contains("foreign daemon running"),
        "expected foreign daemon fallback log:\n{err}"
    );
    assert!(
        !err.contains("daemon tool call failed"),
        "ForeignDaemon must not fall through to generic retry arm:\n{err}"
    );

    assert!(
        foreign.try_wait().unwrap().is_none(),
        "foreign daemon (pid {foreign_pid}) must never be stopped or replaced"
    );
    assert_eq!(
        running_daemon(&root),
        Some(foreign_pid),
        "foreign daemon must remain the running daemon"
    );
    assert!(
        elapsed < Duration::from_secs(10),
        "foreign daemon fallback should fail fast without sleeping/retrying, took {elapsed:?}"
    );
    let log =
        fs::read_to_string(rem_graph_daemon::daemon_log_path(&root).unwrap()).unwrap_or_default();
    assert!(
        !log.contains("name: \"rem-graph-cli\""),
        "CLI must not send a tool call to a foreign daemon:\n{log}"
    );
}

/// A single-layer store builds `vectors/root-*.seg` through the daemon and
/// reports `vectorSource: "segment"` in `status --json`; afterwards, an
/// in-process CLI (`REM_GRAPH_NO_DAEMON=1`) with `vectors/` made read-only
/// mmaps that segment read-only (writing no files or lockfiles) and returns
/// bit-identical results.
#[test]
fn no_daemon_cli_uses_existing_segment_on_readonly_vectors_dir() {
    let dir = test_dir();
    let root = dir.0.join("p");
    write_project(&root);
    let root_str = root.to_str().unwrap();
    let model = dir.0.join("model");
    cli(&dir, &["init", root_str], true);

    let status_json = || -> Value {
        serde_json::from_str(cli(&dir, &["status", root_str, "--json"], true).trim())
            .expect("status --json")
    };
    let before = status_json();
    assert_eq!(before["vectorSource"], "heap", "{before}");
    assert_eq!(before["vectorFallbackReason"], "not-built", "{before}");
    assert_eq!(before["vectorSegment"], Value::Null, "{before}");

    // First daemon query builds the shared single-layer segment on disk.
    let daemon_semantic = cli_daemon(&["semantic", QUESTION, "-p", root_str], &model, false);
    let kill_daemon = running_daemon(&root).map(KillOnDrop);
    let daemon_explore = cli_daemon(&["explore", QUESTION, "-p", root_str], &model, false);
    // Stop the daemon explicitly before making `vectors/` read-only so no
    // background activity races with permission changes.
    drop(kill_daemon);

    let vectors_dir = root.join(".rem-graph/vectors");
    let seg_files: Vec<String> = fs::read_dir(&vectors_dir)
        .expect("vectors dir exists after daemon query")
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with("root-") && n.ends_with(".seg"))
        .collect();
    assert_eq!(seg_files.len(), 1, "expected 1 base segment: {seg_files:?}");
    let _ = fs::remove_file(vectors_dir.join("build.lock"));

    let after = status_json();
    assert_eq!(after["vectorSource"], "segment", "{after}");
    assert_eq!(after["vectorFallbackReason"], Value::Null, "{after}");
    assert_eq!(after["vectorSegment"]["file"], seg_files[0], "{after}");
    assert_eq!(after["vectorSegment"]["epoch"], 1, "{after}");

    // Make `vectors/` read-only so any write or `build.lock` creation fails.
    #[cfg(unix)]
    struct RestorePerms(PathBuf);
    #[cfg(unix)]
    impl Drop for RestorePerms {
        fn drop(&mut self) {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }
    #[cfg(unix)]
    let _restore = {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&vectors_dir, fs::Permissions::from_mode(0o555)).unwrap();
        RestorePerms(vectors_dir.clone())
    };

    let entries_before: Vec<_> = fs::read_dir(&vectors_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();

    let in_process_semantic = cli(&dir, &["semantic", QUESTION, "-p", root_str], true);
    let in_process_explore = cli(&dir, &["explore", QUESTION, "-p", root_str], true);

    assert_eq!(
        in_process_semantic, daemon_semantic,
        "read-only mmap CLI semantic output must match daemon bit-for-bit"
    );
    assert_eq!(
        in_process_explore, daemon_explore,
        "read-only mmap CLI explore output must match daemon bit-for-bit"
    );

    let entries_after: Vec<_> = fs::read_dir(&vectors_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(
        entries_after, entries_before,
        "read-only CLI must not write files or recreate build.lock"
    );
}
