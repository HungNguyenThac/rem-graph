//! Upstream `ce983a0` (#1314) — `rem-graph node <symbol> -f <file>` must return
//! the symbol's SOURCE BODY, not just its location.
//!
//! `rem-graph node setState` prints every overload's body. `-f <file>` is the
//! tool's own suggestion for picking ONE of them, so it must print that one's
//! body — the whole point of the disambiguation. These tests drive the REAL
//! binary against a temp project with two same-named definitions and assert on
//! the process's stdout.

use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_rem-graph"))
}

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "rem-graph-node-file-pin-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&path).unwrap();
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

struct Run {
    stdout: String,
    stderr: String,
    ok: bool,
}

fn run_in(cwd: &Path, args: &[&str]) -> Run {
    let output = Command::new(bin())
        .args(args)
        .current_dir(cwd)
        .env("REM_GRAPH_NO_DAEMON", "1")
        .output()
        .expect("run rem-graph binary");
    Run {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        ok: output.status.success(),
    }
}

/// Two `setState` definitions, each carrying a marker only its own body holds.
fn indexed_project(dir: &TestDir) -> PathBuf {
    let project = dir.path().join("proj");
    let src = project.join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        src.join("alpha.ts"),
        "export function setState(next: number): number {\n  \
         const ALPHA_MARKER = next + 1;\n  return ALPHA_MARKER;\n}\n",
    )
    .unwrap();
    std::fs::write(
        src.join("beta.ts"),
        "export function setState(next: string): string {\n  \
         const BETA_MARKER = next + \"!\";\n  return BETA_MARKER;\n}\n",
    )
    .unwrap();
    let run = run_in(dir.path(), &["init", project.to_str().unwrap()]);
    assert!(run.ok, "init failed: {} {}", run.stdout, run.stderr);
    project
}

#[test]
fn node_symbol_pinned_to_a_file_prints_that_definitions_body_only() {
    let dir = TestDir::new("pin");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();

    let run = run_in(
        project.as_path(),
        &["node", "setState", "-f", "src/beta.ts", "-p", p],
    );
    assert!(
        run.ok,
        "node <symbol> -f <file> must succeed: {} {}",
        run.stdout, run.stderr
    );
    assert!(
        run.stdout.contains("BETA_MARKER"),
        "the pinned definition's SOURCE BODY must be printed: {}",
        run.stdout
    );
    assert!(
        !run.stdout.contains("ALPHA_MARKER"),
        "the other overload's body must NOT be printed: {}",
        run.stdout
    );
    assert!(
        run.stdout.contains("src/beta.ts"),
        "the pinned location must be named: {}",
        run.stdout
    );
}

/// A basename pins as well as a repo-relative path.
#[test]
fn node_symbol_pinned_by_basename_prints_that_definitions_body() {
    let dir = TestDir::new("basename");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();

    let run = run_in(
        project.as_path(),
        &["node", "setState", "-f", "alpha.ts", "-p", p],
    );
    assert!(run.ok, "basename pin must succeed: {}", run.stderr);
    assert!(
        run.stdout.contains("ALPHA_MARKER"),
        "the basename-pinned body must be printed: {}",
        run.stdout
    );
    assert!(
        !run.stdout.contains("BETA_MARKER"),
        "the other overload's body must NOT be printed: {}",
        run.stdout
    );
}

/// A `--file` that matches no definition of the symbol must say so rather than
/// silently falling back to an arbitrary overload.
#[test]
fn node_symbol_pinned_to_a_non_matching_file_reports_not_found() {
    let dir = TestDir::new("nomatch");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();

    let run = run_in(
        project.as_path(),
        &["node", "setState", "-f", "src/nowhere.ts", "-p", p],
    );
    assert!(
        !run.stdout.contains("ALPHA_MARKER") && !run.stdout.contains("BETA_MARKER"),
        "a non-matching pin must not fall back to an arbitrary overload: {}",
        run.stdout
    );
    assert!(
        run.stdout.contains("not found") || run.stdout.contains("No "),
        "a non-matching pin must report not-found: {}",
        run.stdout
    );
}

/// The bare (unpinned) form is unchanged: every overload's body, as before.
#[test]
fn bare_node_symbol_still_returns_every_overload_body() {
    let dir = TestDir::new("bare");
    let project = indexed_project(&dir);
    let p = project.to_str().unwrap();

    let run = run_in(project.as_path(), &["node", "setState", "-p", p]);
    assert!(run.ok, "bare node <symbol> must succeed: {}", run.stderr);
    assert!(
        run.stdout.contains("ALPHA_MARKER") && run.stdout.contains("BETA_MARKER"),
        "the unpinned form must still return every overload in full: {}",
        run.stdout
    );
}

/// The MCP `rem_graph_node` contract: `symbol` + `file` must pin to that file's
/// definition and return its body, over real stdio.
#[cfg(unix)]
#[test]
fn mcp_node_symbol_plus_file_pins_and_returns_the_body() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let dir = TestDir::new("mcp");
    let project = indexed_project(&dir);

    let mut child = Command::new(bin())
        .args(["serve", "--mcp", "--path", project.to_str().unwrap()])
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_NO_WATCH", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn serve --mcp");
    let mut stdin = child.stdin.take().expect("child stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("child stdout"));
    let deadline = Instant::now() + Duration::from_secs(30);

    let send = |stdin: &mut std::process::ChildStdin, v: serde_json::Value| {
        writeln!(stdin, "{v}").unwrap();
        stdin.flush().unwrap();
    };
    let mut recv = |want_id: i64| -> serde_json::Value {
        loop {
            assert!(Instant::now() < deadline, "timed out awaiting id {want_id}");
            let mut line = String::new();
            match stdout.read_line(&mut line) {
                Ok(0) => panic!("serve --mcp closed stdout before id {want_id}"),
                Ok(_) => {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(line.trim())
                        && v.get("id").and_then(serde_json::Value::as_i64) == Some(want_id)
                    {
                        return v;
                    }
                }
                Err(e) => panic!("reading serve --mcp stdout: {e}"),
            }
        }
    };

    send(
        &mut stdin,
        serde_json::json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "node-file-pin-test", "version": "0" }
            }
        }),
    );
    let _ = recv(1);
    send(
        &mut stdin,
        serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    );
    send(
        &mut stdin,
        serde_json::json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {
                "name": "rem_graph_node",
                "arguments": { "symbol": "setState", "file": "src/beta.ts", "includeCode": true }
            }
        }),
    );
    let resp = recv(2);
    let text = resp["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    drop(stdin);
    let _ = child.kill();
    let _ = child.wait();

    assert_ne!(
        resp["result"]["isError"],
        serde_json::json!(true),
        "MCP node with symbol+file must not error: {text}"
    );
    assert!(
        text.contains("BETA_MARKER"),
        "MCP node symbol+file must return the pinned body: {text}"
    );
    assert!(
        !text.contains("ALPHA_MARKER"),
        "MCP node symbol+file must not return the other overload: {text}"
    );
}

#[test]
fn node_cli_supports_multi_symbol_offset_limit_no_trail_and_preserves_guards() {
    let dir = TestDir::new("batch-and-range");
    let project = dir.path().join("proj");
    let src = project.join("src");
    std::fs::create_dir_all(&src).unwrap();
    // Create a top-level `config/` directory in the project to verify bare
    // symbol names matching a CWD directory are not falsely rejected under `-p`.
    std::fs::create_dir_all(project.join("config")).unwrap();
    std::fs::write(
        src.join("svc.ts"),
        "export function firstFn(): number {\n  return 111;\n}\n\n\
         export function secondFn(): number {\n  return firstFn() + 222;\n}\n\n\
         export function config(): number {\n  return 333;\n}\n",
    )
    .unwrap();
    let lines_20: String = (1..=20)
        .map(|i| format!("export const line_{i} = {i};\n"))
        .collect();
    std::fs::write(src.join("lines.ts"), lines_20).unwrap();

    let init = run_in(dir.path(), &["init", project.to_str().unwrap()]);
    assert!(init.ok, "init failed: {} {}", init.stdout, init.stderr);
    let p = project.to_str().unwrap();

    // Multi-symbol batch with file pin returns both bodies and omits internal edge trail.
    let batch = run_in(
        project.as_path(),
        &["node", "firstFn", "secondFn", "-f", "src/svc.ts", "-p", p],
    );
    assert!(batch.ok, "multi-symbol node must succeed: {}", batch.stderr);
    assert!(
        batch.stdout.contains("111") && batch.stdout.contains("222"),
        "both symbol bodies must be returned: {}",
        batch.stdout
    );
    assert!(
        !batch.stdout.contains("### Trail"),
        "internal-only trail must be omitted in batch mode: {}",
        batch.stdout
    );

    // `--no-trail` suppresses trail on a single symbol.
    let no_trail = run_in(
        project.as_path(),
        &["node", "secondFn", "--no-trail", "-p", p],
    );
    assert!(no_trail.ok, "--no-trail must succeed: {}", no_trail.stderr);
    assert!(
        !no_trail.stdout.contains("### Trail"),
        "{}",
        no_trail.stdout
    );

    // `--offset` / `--limit` in file mode prints exact lines 10..=14.
    let slice = run_in(
        project.as_path(),
        &[
            "node",
            "src/lines.ts",
            "--offset",
            "10",
            "--limit",
            "5",
            "-p",
            p,
        ],
    );
    assert!(slice.ok, "offset/limit must succeed: {}", slice.stderr);
    assert!(
        slice.stdout.contains("10\texport const line_10 = 10;")
            && slice.stdout.contains("14\texport const line_14 = 14;")
            && !slice.stdout.contains("9\t")
            && !slice.stdout.contains("15\t"),
        "slice must contain exact lines 10-14: {}",
        slice.stdout
    );

    // Positional project-path guardrail: `node firstFn .` must fail closed.
    let forgot_p = run_in(project.as_path(), &["node", "firstFn", "."]);
    assert!(!forgot_p.ok, "node <sym> . must be rejected");
    assert!(
        forgot_p.stderr.contains("-p/--path"),
        "error must direct caller to -p/--path: {}",
        forgot_p.stderr
    );

    // Without `-p`, a positional matching a local directory is still rejected.
    let forgot_p_dir = run_in(project.as_path(), &["node", "firstFn", "config"]);
    assert!(
        !forgot_p_dir.ok && forgot_p_dir.stderr.contains("-p/--path"),
        "without -p, directory target must still be rejected: {}",
        forgot_p_dir.stderr
    );

    // With `-p` explicitly provided, a bare symbol name matching a CWD directory
    // (`config`) must NOT be falsely rejected, while a path-like directory (`./config`) still is.
    let bare_sym_with_p = run_in(project.as_path(), &["node", "config", "firstFn", "-p", p]);
    assert!(
        bare_sym_with_p.ok
            && bare_sym_with_p.stdout.contains("333")
            && bare_sym_with_p.stdout.contains("111"),
        "bare symbol matching CWD dir must work when -p is provided: {} {}",
        bare_sym_with_p.stdout,
        bare_sym_with_p.stderr
    );
    let path_dir_with_p = run_in(project.as_path(), &["node", "firstFn", "./config", "-p", p]);
    assert!(
        !path_dir_with_p.ok && path_dir_with_p.stderr.contains("-p/--path"),
        "path-like directory arg must still fail closed even with -p: {}",
        path_dir_with_p.stderr
    );

    // Multiple file targets must fail closed.
    let two_files = run_in(
        project.as_path(),
        &["node", "src/svc.ts", "src/lines.ts", "-p", p],
    );
    assert!(!two_files.ok, "multiple files must fail closed");

    // File flags in symbol mode and `--no-trail` in file mode must fail closed.
    let bad_sym_flag = run_in(
        project.as_path(),
        &["node", "firstFn", "--limit", "5", "-p", p],
    );
    assert!(!bad_sym_flag.ok, "--limit on symbol must fail closed");

    let bad_file_flag = run_in(
        project.as_path(),
        &["node", "src/lines.ts", "--no-trail", "-p", p],
    );
    assert!(!bad_file_flag.ok, "--no-trail on file must fail closed");
}

#[test]
fn node_and_callers_cli_resolve_class_hash_method_with_file_pin() {
    let dir = TestDir::new("class-hash");
    let project = dir.path().join("proj");
    let src = project.join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        src.join("analytics-api.service.ts"),
        "export class AnalyticsApiService {\n  \
         getAssessmentFunnel(): string {\n    \
         return 'FUNNEL_CLI_MARKER';\n  \
         }\n}\n",
    )
    .unwrap();
    std::fs::write(
        src.join("consumer.ts"),
        "import { AnalyticsApiService } from './analytics-api.service';\n\
         export function loadDashboard(api: AnalyticsApiService): string {\n  \
         return api.getAssessmentFunnel();\n\
         }\n",
    )
    .unwrap();

    let init = run_in(dir.path(), &["init", project.to_str().unwrap()]);
    assert!(init.ok, "init failed: {} {}", init.stdout, init.stderr);
    let p = project.to_str().unwrap();

    // `rem-graph node "Class#method" -f <file>` resolves pin-first and prints the method body.
    let pinned = run_in(
        project.as_path(),
        &[
            "node",
            "AnalyticsApiService#getAssessmentFunnel",
            "-f",
            "src/analytics-api.service.ts",
            "-p",
            p,
        ],
    );
    assert!(
        pinned.ok && pinned.stdout.contains("FUNNEL_CLI_MARKER"),
        "Class#method with -f must return body: {} {}",
        pinned.stdout,
        pinned.stderr
    );

    // `rem-graph callers "Class#method"` and `impact "Class#method"` match MCP parity.
    let callers = run_in(
        project.as_path(),
        &[
            "callers",
            "AnalyticsApiService#getAssessmentFunnel",
            "-p",
            p,
        ],
    );
    assert!(
        callers.ok && callers.stdout.contains("loadDashboard"),
        "CLI callers must support Class#method: {} {}",
        callers.stdout,
        callers.stderr
    );

    let impact = run_in(
        project.as_path(),
        &["impact", "AnalyticsApiService#getAssessmentFunnel", "-p", p],
    );
    assert!(
        impact.ok && impact.stdout.contains("loadDashboard"),
        "CLI impact must support Class#method: {} {}",
        impact.stdout,
        impact.stderr
    );
}
