//! Declared business flows through the shipped binary, over a project it
//! indexed itself.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "support/synthetic_model.rs"]
mod synthetic_model;

struct Project(PathBuf);

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

const SERVICE: &str = "import { save } from './repo';

export class EnrollmentService {
  enroll(student: string): boolean {
    return save(student);
  }
}
";

const REPO: &str = "export function save(student: string): boolean {
  return student.length > 0;
}
";

const FLOW: &str = r#"{
  "id": "enrollment",
  "title": "Student enrollment",
  "description": "A student joins a course.",
  "phrases": ["ghi danh"],
  "steps": [
    {"role": "logic", "symbol": "EnrollmentService.enroll", "note": "Extend here."},
    {"role": "storage", "symbol": "save", "file": "src/repo.ts"}
  ]
}"#;

impl Project {
    /// An indexed project with no flows.
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "rem-graph-flows-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        let project = Self(root);
        project.write("src/service.ts", SERVICE);
        project.write("src/repo.ts", REPO);
        let (ok, text) = project.run(&["init"]);
        assert!(ok, "{text}");
        project
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// Run in the project: whether it succeeded, and everything it printed.
    /// Semantic search is off unless [`Project::with_model`] set it up.
    fn run(&self, args: &[&str]) -> (bool, String) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rem-graph"));
        command.args(args);
        if ["init", "sync", "index", "status"].contains(&args[0]) {
            command.arg(&self.0);
        } else {
            command.arg("-p").arg(&self.0);
        }
        let model = self.0.join(".model");
        if model.is_dir() {
            command
                .env("REM_GRAPH_MODEL_PATH", &model)
                .env_remove("REM_GRAPH_SEMANTIC");
        } else {
            command.env("REM_GRAPH_SEMANTIC", "0");
        }
        let output = command
            .env("REM_GRAPH_NO_DAEMON", "1")
            .env("REM_GRAPH_NO_WATCH", "1")
            .current_dir(Path::new(&self.0))
            .output()
            .expect("run rem-graph binary");
        let text = [output.stdout, output.stderr].concat();
        (
            output.status.success(),
            String::from_utf8_lossy(&text).into_owned(),
        )
    }
}

#[test]
fn check_follows_the_code_a_flow_names() {
    let project = Project::new();
    let (ok, text) = project.run(&["flows", "check"]);
    assert!(!ok && text.contains("no flows declared"), "{text}");

    project.write(".rem-graph/flows/enrollment.json", FLOW);
    let (ok, text) = project.run(&["flows", "check"]);
    assert!(ok && text.contains("enrollment: 2 steps, ok"), "{text}");
    let (ok, text) = project.run(&["flows", "list"]);
    assert!(
        ok && text.contains("Student enrollment  (2 steps, ok)"),
        "{text}"
    );
    let (ok, text) = project.run(&["flows", "show", "enrollment"]);
    assert!(
        ok && text.contains("1. [logic] EnrollmentService.enroll — src/service.ts:4")
            && text.contains("note: Extend here."),
        "{text}"
    );
    let (ok, text) = project.run(&["flows", "show", "nothing"]);
    assert!(!ok && text.contains("declared: enrollment"), "{text}");

    // The class is renamed: its name still ends in the declared one.
    project.write(
        "src/service.ts",
        &SERVICE.replace("class EnrollmentService", "class GroupEnrollmentService"),
    );
    let (ok, text) = project.run(&["sync"]);
    assert!(ok, "{text}");
    let (ok, text) = project.run(&["flows", "check"]);
    assert!(
        !ok && text.contains("step 1 [logic] EnrollmentService.enroll: missing"),
        "{text}"
    );
}

#[test]
fn show_outline_keeps_the_shape_only() {
    let p = Project::new();
    p.write(".rem-graph/flows/enrollment.json", FLOW);
    let (ok, text) = p.run(&["flows", "show", "enrollment", "--outline"]);
    assert!(
        ok && text.contains("1. [logic] EnrollmentService.enroll — src/service.ts:4")
            && text.contains("Observed calls (index): 1 -> 2")
            && text.ends_with("`rem-graph flows show enrollment`.\n"),
        "{text}"
    );
    assert!(
        !text.contains("note:") && !text.contains("   `") && !text.contains("declared file:"),
        "{text}"
    );
    let (ok, text) = p.run(&["flows", "show", "enrollment", "--outline", "--json"]);
    assert!(!ok && text.contains("cannot be used with"), "{text}");
    let (ok, text) = p.run(&["flows", "show", "--help"]);
    assert!(ok && text.contains("--outline"), "{text}");
}

#[test]
fn show_distinguishes_declarations_from_evidence() {
    let p = Project::new();
    p.write("fresh.yml", "");
    let mut flow: serde_json::Value = serde_json::from_str(FLOW).unwrap();
    flow["steps"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"role":"event","file":"fresh.yml","via":"enrollment.created"}));
    p.write(".rem-graph/flows/enrollment.json", &flow.to_string());
    let (ok, text) = p.run(&["flows", "show", "enrollment"]);
    assert!(
        ok && text.contains("Observed calls (index): 1 -> 2")
            && !text.contains("2 -> 3")
            && text.contains("filesystem: ok")
            && text.contains("via: enrollment.created"),
        "{text}"
    );
    let (ok, text) = p.run(&["flows", "show", "enrollment", "--json"]);
    assert!(ok, "{text}");
    let data: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        data["observedCalls"],
        serde_json::json!([{"fromStep":1,"toStep":2}])
    );
    let file = &data["steps"][2];
    assert_eq!(file["status"], "ok");
    assert_eq!(file["statusSource"], "filesystem");
    assert_eq!(file["locations"], serde_json::json!([]));
    assert_eq!(data["steps"][1]["statusSource"], "index");
}

#[test]
fn show_requires_a_resolved_caller_before_claiming_a_call() {
    let p = Project::new();
    p.write("src/other.ts", "export function enroll() { return false; }");
    assert!(p.run(&["sync"]).0);
    for (file, status, calls) in [
        (None, "ambiguous", false),
        (Some("src/service.ts"), "ok", true),
        (Some("src/other.ts"), "ok", false),
    ] {
        let mut flow: serde_json::Value = serde_json::from_str(FLOW).unwrap();
        flow["steps"][0]["symbol"] = "enroll".into();
        if let Some(file) = file {
            flow["steps"][0]["file"] = file.into();
        }
        p.write(".rem-graph/flows/enrollment.json", &flow.to_string());
        let (ok, text) = p.run(&["flows", "show", "enrollment"]);
        assert!(ok, "{text}");
        assert_eq!(
            text.contains("Observed calls (index): 1 -> 2"),
            calls,
            "{text}"
        );
        let (ok, text) = p.run(&["flows", "show", "enrollment", "--json"]);
        assert!(ok, "{text}");
        let data: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(data["steps"][0]["status"], status);
        let expected = if calls {
            serde_json::json!([{"fromStep":1,"toStep":2}])
        } else {
            serde_json::json!([])
        };
        assert_eq!(data["observedCalls"], expected);
    }
}

#[test]
fn show_preserves_each_repeated_call_in_step_order() {
    let p = Project::new();
    let mut flow: serde_json::Value = serde_json::from_str(FLOW).unwrap();
    let steps = flow["steps"].as_array().unwrap().clone();
    flow["steps"] = steps.into_iter().cycle().take(100).collect();
    p.write(".rem-graph/flows/enrollment.json", &flow.to_string());
    let (ok, text) = p.run(&["flows", "show", "enrollment", "--json"]);
    assert!(ok, "{text}");
    let data: serde_json::Value = serde_json::from_str(&text).unwrap();
    let expected: Vec<_> = (1..100)
        .step_by(2)
        .map(|i| serde_json::json!({"fromStep":i,"toStep":i+1}))
        .collect();
    assert_eq!(data["observedCalls"], serde_json::json!(expected));
}

#[test]
fn a_named_directory_serves_a_checkout_without_local_config() {
    let project = Project::new();
    project.write("docs/flows/enrollment.json", FLOW);
    project.write("docs/flows/broken.json", "{");
    let (ok, text) = project.run(&["flows", "check", "--dir", "docs/flows"]);
    assert!(
        !ok && text.contains("broken.json:") && text.contains("enrollment: 2 steps, ok"),
        "{text}"
    );
    let (ok, text) = project.run(&["flows", "list", "--dir", "docs/absent"]);
    assert!(!ok, "{text}");

    // The same directory, named by the local config instead.
    project.write(".rem-graph/config.toml", "[flows]\ndir = \"docs/flows\"\n");
    let (ok, text) = project.run(&["flows", "list", "--json"]);
    assert!(ok && text.contains("\"status\": \"ok\""), "{text}");
}

#[test]
fn node_and_impact_name_the_flows_they_touch() {
    let project = Project::new();
    let (ok, before) = project.run(&["node", "save"]);
    assert!(ok && !before.contains("Business flows"), "{before}");

    project.write(".rem-graph/flows/enrollment.json", FLOW);
    let label = "- `enrollment` Student enrollment — step 2/2 [storage] save";
    let (ok, text) = project.run(&["node", "save"]);
    assert!(ok && text.contains(label), "{text}");
    // The same answer, with the flows added at its end.
    assert!(text.starts_with(before.trim_end()), "{text}");
    let (ok, text) = project.run(&["node", "src/repo.ts"]);
    assert!(ok && text.contains(label), "{text}");

    // Changing `save` reaches the caller, which is step 1.
    let (ok, text) = project.run(&["impact", "save"]);
    assert!(
        ok && text.contains(&format!("{label} (also steps 1)")),
        "{text}"
    );
    let (ok, text) = project.run(&["impact", "save", "--json"]);
    assert!(ok, "{text}");
    let answer: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(answer["flows"][0]["id"], "enrollment", "{text}");
    assert_eq!(answer["flows"][0]["steps"][0]["step"], 2, "{text}");
}

#[test]
fn file_mentions_follow_the_filesystem_without_sync() {
    let p = Project::new();
    let mut flow: serde_json::Value = serde_json::from_str(FLOW).unwrap();
    flow["steps"] = serde_json::json!([{"role":"storage","file":"src/repo.ts"}]);
    p.write(".rem-graph/flows/enrollment.json", &flow.to_string());
    fs::remove_file(p.0.join("src/repo.ts")).unwrap();
    let (ok, text) = p.run(&["flows", "show", "enrollment"]);
    assert!(ok && text.contains("missing"), "{text}");
    for exists in [false, true] {
        if exists {
            p.write("src/repo.ts", REPO);
        }
        let (ok, text) = p.run(&["node", "save"]);
        assert!(ok && text.contains("save"), "{text}");
        assert_eq!(text.contains("`enrollment`"), exists, "{text}");
    }
}

#[test]
fn explore_and_semantic_suggest_the_flow_a_question_names() {
    let project = Project::new();
    project.write(".rem-graph/flows/enrollment.json", FLOW);

    // A name in a flow brings its label.
    let (ok, text) = project.run(&["explore", "EnrollmentService.enroll"]);
    assert!(
        ok && text.contains("- `enrollment` Student enrollment — step 1/2 [logic]"),
        "{text}"
    );
    // The wording alone opens the flow, when nothing else is found.
    let (ok, text) = project.run(&["explore", "ghi danh khoá mới"]);
    assert!(
        ok && text.contains("No relevant code found")
            && text.contains("`enrollment` Student enrollment (matched \"ghi danh\")")
            && text.contains("2. [storage] save — src/repo.ts:1"),
        "{text}"
    );
    // Semantic search is off in this run: the flow is still suggested.
    let (ok, text) = project.run(&["semantic", "ghi danh"]);
    assert!(
        !ok && text.contains("`enrollment` Student enrollment"),
        "{text}"
    );
}

#[test]
fn semantic_results_carry_the_flows_they_hold() {
    let project = Project::new();
    synthetic_model::write_model(&project.0.join(".model"));
    let (ok, text) = project.run(&["index"]);
    assert!(ok, "{text}");
    project.write(".rem-graph/flows/enrollment.json", FLOW);

    let (ok, text) = project.run(&["semantic", "save student"]);
    assert!(ok, "{text}");
    let answer: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(answer["flows"][0]["id"], "enrollment", "{text}");
    assert!(answer["flows"][0]["steps"][0]["step"].is_number(), "{text}");
    assert!(answer["flows"][0].get("phrase").is_none(), "{text}");
}

impl Project {
    fn git(&self, args: &[&str]) {
        let output = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .current_dir(&self.0)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .expect("run git");
        assert!(output.status.success(), "{args:?}: {output:?}");
    }
}

#[test]
fn touched_names_the_steps_the_changes_reach() {
    let project = Project::new();
    project.write(".rem-graph/flows/enrollment.json", FLOW);
    let git = |args: &[&str]| project.git(args);
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "src"]);
    git(&["commit", "-q", "-m", "base"]);

    let (ok, text) = project.run(&["flows", "touched"]);
    assert!(ok && text.contains("No flow touched by"), "{text}");

    project.write("src/repo.ts", &REPO.replace("> 0", "> 1"));
    let step = "step 2/2 [storage] save: src/repo.ts";
    let (ok, text) = project.run(&["flows", "touched"]);
    assert!(
        ok && text.contains(step) && !text.contains("step 1/2"),
        "{text}"
    );

    // Committed on a branch: only a base shows it.
    git(&["checkout", "-q", "-b", "work"]);
    git(&["commit", "-q", "-am", "change"]);
    let (ok, text) = project.run(&["flows", "touched"]);
    assert!(ok && !text.contains(step), "{text}");
    let (ok, text) = project.run(&["flows", "touched", "--base", "main"]);
    assert!(ok && text.contains(step), "{text}");
    let (ok, text) = project.run(&["flows", "touched", "--base", "nowhere"]);
    assert!(!ok && text.contains("git diff"), "{text}");
}

#[test]
fn touched_distinguishes_changed_candidates_from_declared_paths() {
    let p = Project::new();
    p.write("src/other.ts", REPO);
    p.write("a.rs", "");
    p.write("b.rs", "");
    assert!(p.run(&["sync"]).0);
    p.git(&["init", "-q"]);
    p.git(&["add", "src", "a.rs", "b.rs"]);
    p.git(&["commit", "-qm", "base"]);
    for (declared, candidate, path) in [
        (false, true, false),
        (true, true, false),
        (true, false, true),
        (true, true, true),
        (true, false, false),
    ] {
        let mut flow: serde_json::Value = serde_json::from_str(FLOW).unwrap();
        flow["steps"] = serde_json::json!([{"role":"storage","symbol":"save"}]);
        if declared {
            flow["steps"][0]["file"] = "a.rs".into();
        }
        p.write(".rem-graph/flows/enrollment.json", &flow.to_string());
        p.write(
            "src/repo.ts",
            &format!("{REPO}{}", if candidate { "// edit" } else { "" }),
        );
        p.write("a.rs", if path { "// edit" } else { "" });
        p.write("b.rs", "// unrelated");
        let (ok, text) = p.run(&["flows", "touched"]);
        assert!(ok, "{text}");
        let (ok, data) = p.run(&["flows", "touched", "--json"]);
        assert!(ok, "{data}");
        let data: serde_json::Value = serde_json::from_str(&data).unwrap();
        assert_eq!(data.get("possibleSteps").is_some(), candidate, "{data}");
        assert_eq!(
            text.contains("possibly touched (ambiguous): src/repo.ts"),
            candidate,
            "{text}"
        );
        if candidate {
            assert_eq!(
                data["possibleSteps"][0]["candidateFiles"],
                serde_json::json!(["src/repo.ts"])
            );
        }
        assert_eq!(data["flows"].as_array().unwrap().len(), usize::from(path));
        if path {
            assert_eq!(
                data["flows"][0]["steps"][0]["files"],
                serde_json::json!(["a.rs"])
            );
        }
        assert_eq!(text.contains("(declared path): a.rs"), path, "{text}");
        assert_eq!(
            text.contains("No flow touched"),
            !candidate && !path,
            "{text}"
        );
    }
}

#[test]
fn touched_separates_unknown_impact_from_hits() {
    let project = Project::new();
    project.write(".rem-graph/flows/enrollment.json", FLOW);
    project.write("b.rs", "");
    project.git(&["init", "-q"]);
    project.git(&["add", "src", "b.rs"]);
    project.git(&["add", "-f", ".rem-graph/flows/enrollment.json"]);
    project.git(&["commit", "-qm", "base"]);
    let touched = || {
        let args = ["flows", "touched", "--base", "HEAD"];
        let (ok, text) = project.run(&args);
        assert!(ok, "{text}");
        let (ok, data) = project.run(&[&args[..], &["--json"]].concat());
        assert!(ok, "{data}");
        (
            text,
            serde_json::from_str::<serde_json::Value>(&data).unwrap(),
        )
    };
    let clean = |files: &[&str]| {
        let (text, data) = touched();
        assert!(text.contains("No flow touched"), "{text}");
        assert_eq!(data, serde_json::json!({"changedFiles":files,"flows":[]}));
    };
    clean(&[]);
    project.write("b.rs", "// unrelated\n");
    clean(&["b.rs"]);
    fs::remove_file(project.0.join("src/service.ts")).unwrap();
    assert!(project.run(&["sync"]).0);
    let (text, data) = touched();
    assert!(
        text.contains("Unresolved steps")
            && text.contains("enrollment step 1/2: EnrollmentService.enroll (missing)")
            && !text.contains("No flow touched"),
        "{text}"
    );
    assert_eq!(data["flows"], serde_json::json!([]));
    let unresolved = serde_json::json!([{"flow":"enrollment","step":1,"of":2,"symbol":"EnrollmentService.enroll","status":"missing"}]);
    assert_eq!(data["unresolvedSteps"], unresolved);
    fs::remove_file(project.0.join("src/repo.ts")).unwrap();
    assert!(project.run(&["sync"]).0);
    let (text, data) = touched();
    assert!(
        text.contains("save (missing): src/repo.ts") && text.contains("Unresolved steps"),
        "{text}"
    );
    assert_eq!(data["unresolvedSteps"], unresolved);
    assert_eq!(data["flows"][0]["steps"].as_array().unwrap().len(), 1);
    assert_eq!(data["flows"][0]["steps"][0]["step"], 2);

    project.git(&["commit", "-qam", "missing symbols at base"]);
    assert!(project.run(&["sync"]).0);
    clean(&[]);

    // A missing file-only step still has a known path to compare.
    let mut flow: serde_json::Value = serde_json::from_str(FLOW).unwrap();
    flow["steps"] = serde_json::json!([{"role":"logic","file":"a.rs"}]);
    project.write(".rem-graph/flows/enrollment.json", &flow.to_string());
    project.git(&["commit", "-qam", "missing file at base"]);
    project.write("b.rs", "// changed again\n");
    clean(&["b.rs"]);
}

#[test]
fn a_draft_is_reviewed_then_imported() {
    let project = Project::new();
    project.write(
        "test/enroll.spec.ts",
        "import { EnrollmentService } from '../src/service';\n\
         export function checks(): boolean {\n  return new EnrollmentService().enroll('a');\n}\n",
    );
    let (ok, text) = project.run(&["sync"]);
    assert!(ok, "{text}");

    let output = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["flows", "draft", "EnrollmentService.enroll", "-p"])
        .arg(&project.0)
        .env("REM_GRAPH_NO_DAEMON", "1")
        .env("REM_GRAPH_SEMANTIC", "0")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let draft: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(draft["id"], "enrollment-service-enroll", "{draft}");
    let steps = draft["steps"].as_array().unwrap();
    assert_eq!(steps[0]["symbol"], "EnrollmentService.enroll", "{draft}");
    assert_eq!(steps[0]["role"], "entry", "{draft}");
    assert_eq!(steps[1]["symbol"], "save", "{draft}");
    assert_eq!(steps[1]["file"], "src/repo.ts", "{draft}");
    assert_eq!(steps[1]["role"], "storage", "{draft}");
    // Nothing is saved by drafting.
    let (_, listed) = project.run(&["flows", "list"]);
    assert!(listed.contains("No flows declared"), "{listed}");

    project.write("draft.json", &String::from_utf8(output.stdout).unwrap());
    let source = project.0.join("draft.json");
    let source = source.to_str().unwrap();
    let (ok, text) = project.run(&["flows", "import", source]);
    assert!(
        ok && text.contains("Saved") && text.contains("steps, ok"),
        "{text}"
    );
    let (ok, text) = project.run(&["flows", "check"]);
    assert!(ok, "{text}");
    let (ok, text) = project.run(&["flows", "import", source]);
    assert!(!ok && text.contains("--force"), "{text}");
    let (ok, text) = project.run(&["flows", "import", source, "--force", "--dir", "docs/flows"]);
    assert!(
        ok && text.contains(&project.0.join("docs").join("flows").display().to_string()),
        "{text}"
    );

    project.write(
        "draft.json",
        &FLOW.replace("\"enrollment\"", "\"../escape\""),
    );
    let (ok, text) = project.run(&["flows", "import", source]);
    assert!(
        !ok && !project.0.join(".rem-graph/escape.json").exists(),
        "{text}"
    );

    let (ok, text) = project.run(&["flows", "draft", "nothing"]);
    assert!(!ok && text.contains("not defined"), "{text}");
}

#[test]
fn the_guide_needs_no_project() {
    let output = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["flows", "guide"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && text.contains("## Format"),
        "{text}"
    );
    // The example it teaches is one `import` accepts.
    let example: String = text
        .lines()
        .skip_while(|line| *line != "    {")
        .take_while(|line| line.starts_with("    "))
        .collect::<Vec<_>>()
        .join("\n");
    rem_graph_core::flows::declaration(&example).unwrap();
}

#[test]
fn the_terms_guide_teaches_a_table_that_loads() {
    let output = Command::new(env!("CARGO_BIN_EXE_rem-graph"))
        .args(["terms", "guide"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    let example: String = text
        .lines()
        .skip_while(|line| *line != "    {")
        .take_while(|line| line.starts_with("    "))
        .collect::<Vec<_>>()
        .join("\n");
    let project = Project::new();
    project.write(".rem-graph/terms.json", &example);
    project.write(".rem-graph/config.toml", "[terms]\nexplore_note = true\n");
    let (ok, answer) = project.run(&["explore", "sign up"]);
    assert!(
        ok && answer.contains("Terms applied") && !answer.contains("terms ignored"),
        "{answer}"
    );
}

impl Project {
    fn terms(&self, table: &str) {
        self.write(".rem-graph/terms.json", table);
    }

    /// The JSON line of `status`; warnings follow it, from stderr.
    fn status_json(&self) -> serde_json::Value {
        let (ok, text) = self.run(&["status", "--json"]);
        assert!(ok, "{text}");
        serde_json::from_str(text.lines().next().unwrap_or_default()).unwrap()
    }
}

#[test]
fn terms_label_only_the_nodes_their_names_resolve_to() {
    let p = Project::new();
    p.write("src/repo.ts", "export class Repo {\n save() {}\n}\n");
    p.write("src/other.ts", "export class Draft {\n save() {}\n}\n");
    assert!(p.run(&["sync"]).0);
    let answers = || {
        [
            ("enroll", "src/service.ts"),
            ("save", "src/repo.ts"),
            ("save", "src/other.ts"),
        ]
        .map(|(symbol, file)| {
            let (ok, text) = p.run(&["node", symbol, "--file", file]);
            assert!(ok && text.contains(file), "{text}");
            text
        })
    };
    let baseline = answers();
    p.terms(r#"{"terms":{"ghi danh":["EnrollmentService.enroll","save"]}}"#);
    let ambiguous = answers();
    assert!(ambiguous[0].contains("ghi danh"));
    assert_eq!(ambiguous[1..], baseline[1..]);
    let (ok, text) = p.run(&["terms", "check"]);
    assert!(
        ok && text.contains("src/repo.ts:2") && text.contains("src/other.ts:2"),
        "{text}"
    );
    p.terms(r#"{"terms":{"ghi danh":["EnrollmentService.enroll","Repo.save"]}}"#);
    let qualified = answers();
    assert_eq!(qualified[0], ambiguous[0]);
    assert!(qualified[1].contains("ghi danh"));
    assert_eq!(qualified[2], baseline[2]);
    p.terms(r#"{"terms":{"first":"save","second":"save","record":"Repo::save"}}"#);
    let (ok, text) = p.run(&["node", "save"]);
    assert!(
        ok && text.matches("**Declared terms:**").count() == 1,
        "{text}"
    );
    assert!(
        text.split("\n---\n")
            .any(|section| section.contains("src/repo.ts:2")
                && section.contains("**Declared terms:** record")),
        "{text}"
    );
    let (ok, text) = p.run(&["terms", "check"]);
    assert!(ok, "{text}");
    for phrase in ["first", "second"] {
        assert!(
            text.contains(&format!(
                "ambiguous \"{phrase}\" save\n          src/other.ts:2\n          src/repo.ts:2"
            )),
            "{text}"
        );
    }
    fs::remove_file(p.0.join(".rem-graph/terms.json")).unwrap();
    assert_eq!(answers(), baseline);
}

#[test]
fn terms_check_looks_every_name_up() {
    let project = Project::new();
    // Nothing declared must not read as passing.
    let (ok, text) = project.run(&["terms", "check"]);
    assert!(!ok && text.contains("no terms declared"), "{text}");

    project.terms(r#"{"terms": {"ghi danh": ["EnrollmentService.enroll", "save"]}}"#);
    let (ok, text) = project.run(&["terms", "check"]);
    assert!(ok, "{text}");
    assert!(
        text.contains("ok        \"ghi danh\" EnrollmentService.enroll"),
        "{text}"
    );

    // Two definitions of a name are reported, not an error.
    project.write("src/other.ts", "export function save() {}\n");
    let (ok, text) = project.run(&["sync"]);
    assert!(ok, "{text}");
    let (ok, text) = project.run(&["terms", "check"]);
    assert!(ok && text.contains("ambiguous \"ghi danh\" save"), "{text}");

    project.terms(r#"{"terms": {"ghi danh": ["save", "Vanished"]}}"#);
    let (ok, text) = project.run(&["terms", "check"]);
    assert!(
        !ok && text.contains("missing   \"ghi danh\" Vanished") && text.contains("1 missing name"),
        "{text}"
    );

    project.terms("{");
    let (ok, text) = project.run(&["terms", "check"]);
    assert!(!ok && text.contains("terms.json"), "{text}");

    project.terms(r#"{"terms": {"Ghi Danh": "save", "ghi danh": "save"}}"#);
    let (ok, text) = project.run(&["terms", "check"]);
    assert!(!ok && text.contains("neither is applied"), "{text}");

    // An unread setting is warned about and costs nothing.
    project.terms(r#"{"terms": {"ghi danh": "EnrollmentService.enroll"}}"#);
    project.write(".rem-graph/config.toml", "[terms]\nfuzzy = true\n");
    let (ok, text) = project.run(&["terms", "check"]);
    assert!(ok && text.contains("[terms] fuzzy is not read"), "{text}");
}

#[test]
fn terms_clashes_are_reported_until_removed() {
    let project = Project::new();
    for (extra, phrases, summary) in [
        (r#", "keep": "save""#, 1, "1 phrase, 1 conflicting group"),
        ("", 0, "0 phrases, 1 conflicting group"),
    ] {
        project.terms(&format!(
            r#"{{"terms": {{"Ghi Danh": "save", "ghi danh": "save"{extra}}}}}"#
        ));
        let (ok, text) = project.run(&["terms", "check"]);
        assert!(!ok && text.contains("neither is applied"), "{text}");
        assert_eq!(
            project.status_json()["terms"],
            serde_json::json!({"phrases": phrases, "missing": 0, "clashing_phrases": 1})
        );
        for command in ["status", "sync"] {
            let (ok, text) = project.run(&[command]);
            assert!(ok && text.contains(summary), "{text}");
        }
    }
    project.terms(r#"{"terms": {"ghi danh": "save"}}"#);
    assert!(project.run(&["terms", "check"]).0);
    assert_eq!(
        project.status_json()["terms"],
        serde_json::json!({"phrases": 1, "missing": 0})
    );
    let (ok, text) = project.run(&["sync"]);
    assert!(ok && !text.contains("Terms:"), "{text}");
}

#[test]
fn status_and_sync_say_what_no_longer_resolves() {
    let project = Project::new();
    // Nothing declared: no field and no line.
    let status = project.status_json();
    assert!(
        status.get("terms").is_none() && status.get("flows").is_none(),
        "{status}"
    );
    let (ok, text) = project.run(&["status"]);
    assert!(
        ok && !text.contains("Terms:") && !text.contains("Flows:"),
        "{text}"
    );

    project.terms(r#"{"terms": {"ghi danh": "EnrollmentService.enroll"}}"#);
    project.write(".rem-graph/flows/enrollment.json", FLOW);
    let status = project.status_json();
    assert_eq!(
        status["terms"],
        serde_json::json!({ "phrases": 1, "missing": 0 })
    );
    assert_eq!(
        status["flows"],
        serde_json::json!({ "count": 1, "broken_steps": 0, "unreadable": 0 })
    );
    assert_eq!(status["initialized"], true);
    let (ok, text) = project.run(&["sync"]);
    assert!(
        ok && !text.contains("Terms:") && !text.contains("Flows:"),
        "{text}"
    );

    // A renamed method breaks the term and the flow's step.
    project.write("src/service.ts", &SERVICE.replace("enroll(", "join("));
    project.write(".rem-graph/flows/broken.json", "{");
    let (ok, text) = project.run(&["sync"]);
    assert!(ok, "{text}");
    assert!(
        text.contains("Terms:     1 phrase, 1 name missing"),
        "{text}"
    );
    assert!(
        text.contains("Flows:     1, 1 step missing, 1 declaration unreadable"),
        "{text}"
    );
    let status = project.status_json();
    assert_eq!(status["terms"]["missing"], 1, "{status}");
    assert_eq!(status["flows"]["broken_steps"], 1, "{status}");
    assert_eq!(status["flows"]["unreadable"], 1, "{status}");
    let (ok, text) = project.run(&["status"]);
    assert!(
        ok && text.contains("Terms:     1 phrase, 1 name missing"),
        "{text}"
    );

    // A table that cannot be read is said, not hidden.
    project.terms("{");
    let status = project.status_json();
    assert_eq!(status["terms"]["unreadable"], true, "{status}");
}

#[test]
fn semantic_names_the_applied_terms_the_index_lost() {
    let project = Project::new();
    synthetic_model::write_model(&project.0.join(".model"));
    let (ok, text) = project.run(&["index"]);
    assert!(ok, "{text}");
    let terms = |table: &str| -> serde_json::Value {
        project.terms(table);
        let (ok, text) = project.run(&["semantic", "ghi danh student"]);
        assert!(ok, "{text}");
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["terms"].clone()
    };
    let good = terms(r#"{"terms": {"ghi danh": "save"}}"#);
    assert!(good[0].get("missing").is_none(), "{good}");
    let stale = terms(r#"{"terms": {"ghi danh": ["save", "Vanished"]}}"#);
    assert_eq!(
        stale[0]["missing"],
        serde_json::json!(["Vanished"]),
        "{stale}"
    );
    assert_eq!(stale[0]["phrase"], "ghi danh", "{stale}");
}

#[test]
fn a_question_that_names_a_flow_reads_its_steps_before_any_source() {
    let project = Project::new();
    project.write(".rem-graph/flows/enrollment.json", FLOW);
    let explore = |query: &str| {
        let (ok, text) = project.run(&["explore", "--full", query]);
        assert!(ok, "{text}");
        text
    };

    let text = explore("ghi danh EnrollmentService");
    let at = |needle: &str| {
        text.find(needle)
            .unwrap_or_else(|| panic!("{needle}: {text}"))
    };
    assert!(
        at("### Flows this question names") < at("### Source Code"),
        "{text}"
    );
    assert!(
        text.contains("1. [logic] EnrollmentService.enroll — src/service.ts:4; note: Extend here."),
        "{text}"
    );
    // Not named a second time at the end.
    assert!(!text.contains("### Business flows"), "{text}");
    assert_eq!(text, explore("ghi danh EnrollmentService"), "deterministic");

    // A file edited since its sync loses its line, not its place in the flow.
    project.write("src/repo.ts", &format!("// moved down\n{REPO}"));
    let text = explore("ghi danh EnrollmentService");
    assert!(
        text.contains("2. [storage] save — src/repo.ts (edited since the last sync)"),
        "{text}"
    );

    // A flow the answer only touches stays a line at the end.
    let text = explore("EnrollmentService.enroll");
    assert!(!text.contains("### Flows this question names"), "{text}");
    assert!(text.contains("### Business flows"), "{text}");

    // A one-word phrase alone is weak evidence. An exact flow ID is not.
    project.write(
        ".rem-graph/flows/enrollment.json",
        &FLOW.replace("ghi danh", "registration"),
    );
    let text = explore("registration");
    assert!(!text.contains("### Flows this question names"), "{text}");
    assert!(text.contains("matches \"registration\""), "{text}");

    project.write(
        ".rem-graph/flows/enrollment.json",
        &FLOW.replace("ghi danh", "enrollment"),
    );
    let text = explore("enrollment");
    assert!(text.contains("### Flows this question names"), "{text}");
    assert!(
        text.contains("1. [logic] EnrollmentService.enroll"),
        "{text}"
    );
    assert!(!text.contains("### Business flows"), "{text}");
}

#[test]
fn list_query_filters_flows_with_diacritics_and_distinguishes_empty_states() {
    let project = Project::new();
    // 0 declared flows: text mode clearly states no flows are declared even with --query.
    let (ok, text) = project.run(&["flows", "list", "--query", "analytics"]);
    assert!(ok && text.contains("No flows declared in"), "{text}");
    let (ok, json_out) = project.run(&["flows", "list", "-q", "analytics", "--json"]);
    assert!(ok, "{json_out}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&json_out).unwrap(),
        serde_json::json!({ "flows": [] })
    );

    project.write(
        ".rem-graph/config.toml",
        "[terms]\nignore_diacritics = true\n",
    );
    project.write(
        ".rem-graph/flows/clickhouse-analytics-ingestion.json",
        r#"{
  "id": "clickhouse-analytics-ingestion",
  "title": "ClickHouse batch ingestion",
  "description": "Analytics writers buffer events.",
  "phrases": ["clickhouse batch", "analytics batch writer"],
  "steps": [{"role": "logic", "symbol": "EnrollmentService.enroll"}]
}"#,
    );
    project.write(
        ".rem-graph/flows/enrollment.json",
        r#"{
  "id": "enrollment",
  "title": "Đăng ký học viên",
  "description": "Quy trình đăng ký và thu học phí.",
  "phrases": ["đăng ký học", "ghi danh"],
  "steps": [{"role": "storage", "symbol": "save", "file": "src/repo.ts"}]
}"#,
    );

    // Single-word trimmed query matches multi-word-phrase flow and excludes non-matching flows.
    let (ok, text) = project.run(&["flows", "list", "--query", "  analytics  "]);
    assert!(
        ok && text.contains("clickhouse-analytics-ingestion") && !text.contains("enrollment"),
        "{text}"
    );
    let (ok, json_out) = project.run(&["flows", "list", "-q", "analytics", "--json"]);
    assert!(ok, "{json_out}");
    let parsed: serde_json::Value = serde_json::from_str(&json_out).unwrap();
    let arr = parsed["flows"].as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["id"], "clickhouse-analytics-ingestion");

    // Vietnamese diacritic-insensitive query respects `[terms] ignore_diacritics`.
    let (ok, text) = project.run(&["flows", "list", "-q", "dang ky"]);
    assert!(
        ok && text.contains("enrollment") && !text.contains("clickhouse"),
        "{text}"
    );

    // Whitespace-only query returns all declared flows.
    let (ok, text) = project.run(&["flows", "list", "--query", "   "]);
    assert!(
        ok && text.contains("clickhouse-analytics-ingestion") && text.contains("enrollment"),
        "{text}"
    );

    // 0 matches (including punctuation-only) distinguishes from 0 declared flows.
    for q in ["???", "nonexistent"] {
        let (ok, text) = project.run(&["flows", "list", "--query", q]);
        assert!(
            ok && text.contains(&format!("No flows match \"{q}\" (2 declared in")),
            "{text}"
        );
    }

    let (ok, help) = project.run(&["flows", "list", "--help"]);
    assert!(ok && help.contains("--query"), "{help}");
}
