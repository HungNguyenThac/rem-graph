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
            "semgraph-flows-{}-{}",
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
        let mut command = Command::new(env!("CARGO_BIN_EXE_semgraph"));
        command.args(args);
        if ["init", "sync", "index"].contains(&args[0]) {
            command.arg(&self.0);
        } else {
            command.arg("-p").arg(&self.0);
        }
        let model = self.0.join(".model");
        if model.is_dir() {
            command
                .env("SEMGRAPH_MODEL_PATH", &model)
                .env_remove("SEMGRAPH_SEMANTIC");
        } else {
            command.env("SEMGRAPH_SEMANTIC", "0");
        }
        let output = command
            .env("SEMGRAPH_NO_DAEMON", "1")
            .env("SEMGRAPH_NO_WATCH", "1")
            .current_dir(Path::new(&self.0))
            .output()
            .expect("run semgraph binary");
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

    project.write(".semgraph/flows/enrollment.json", FLOW);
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
    project.write(".semgraph/config.toml", "[flows]\ndir = \"docs/flows\"\n");
    let (ok, text) = project.run(&["flows", "list", "--json"]);
    assert!(ok && text.contains("\"status\": \"ok\""), "{text}");
}

#[test]
fn node_and_impact_name_the_flows_they_touch() {
    let project = Project::new();
    let (ok, before) = project.run(&["node", "save"]);
    assert!(ok && !before.contains("Business flows"), "{before}");

    project.write(".semgraph/flows/enrollment.json", FLOW);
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
fn explore_and_semantic_suggest_the_flow_a_question_names() {
    let project = Project::new();
    project.write(".semgraph/flows/enrollment.json", FLOW);

    // A name in a flow brings its label.
    let (ok, text) = project.run(&["explore", "EnrollmentService.enroll"]);
    assert!(
        ok && text.contains("- `enrollment` Student enrollment — step 1/2 [logic]"),
        "{text}"
    );
    // The wording alone does, when nothing else is found.
    let (ok, text) = project.run(&["explore", "ghi danh khoá mới"]);
    assert!(
        ok && text.contains("No relevant code found") && text.contains("matches \"ghi danh\""),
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
    project.write(".semgraph/flows/enrollment.json", FLOW);

    let (ok, text) = project.run(&["semantic", "save student"]);
    assert!(ok, "{text}");
    let answer: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(answer["flows"][0]["id"], "enrollment", "{text}");
    assert!(answer["flows"][0]["steps"][0]["step"].is_number(), "{text}");
    assert!(answer["flows"][0].get("phrase").is_none(), "{text}");
}

#[test]
fn touched_names_the_steps_the_changes_reach() {
    let project = Project::new();
    project.write(".semgraph/flows/enrollment.json", FLOW);
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .current_dir(&project.0)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .expect("run git");
        assert!(output.status.success(), "{args:?}: {output:?}");
    };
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
