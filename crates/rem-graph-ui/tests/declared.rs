//! `GET /api/flows`, `/api/terms` and `/api/layers` against a real index.

mod support;

use serde_json::{Value, json};
use support::{Project, encode};

fn fixture() -> Project {
    let project = Project::indexed(&[
        (
            "src/enroll.ts",
            "export class EnrollmentController {\n  create(): string {\n    return new EnrollmentService().enroll();\n  }\n}\n\nexport class EnrollmentService {\n  enroll(): string {\n    return 'seat';\n  }\n}\n",
        ),
        (
            "src/a.ts",
            "export function dup(): number {\n  return 1;\n}\n",
        ),
        (
            "src/b.ts",
            "export function dup(): number {\n  return 2;\n}\n",
        ),
    ]);
    project.write(
        ".rem-graph/flows/enrollment.json",
        &json!({
            "id": "enrollment",
            "title": "Enrollment",
            "description": "A student picks a course.",
            "steps": [
                { "role": "entry", "symbol": "EnrollmentController.create" },
                { "role": "logic", "symbol": "EnrollmentService.enroll" },
                { "role": "event", "symbol": "NoSuchHandler.handle", "via": "event enrolled" }
            ]
        })
        .to_string(),
    );
    project.write(".rem-graph/flows/broken.json", "{ not json");
    project.write(
        ".rem-graph/terms.json",
        &json!({ "terms": { "ghi danh": ["EnrollmentService"], "ghost": ["Nope"], "twice": ["dup"] } })
            .to_string(),
    );
    project
}

#[tokio::test(flavor = "multi_thread")]
async fn flows_resolve_each_step_and_report_what_cannot_be_read() {
    let project = fixture();
    let viewer = project.viewer();
    let body: Value = viewer.json("/api/flows").await;
    assert_eq!(body["declared"], true);
    let flows = body["flows"].as_array().unwrap();
    assert_eq!(flows.len(), 1, "the unreadable file is not a flow: {body}");
    let flow = &flows[0];
    assert_eq!(flow["broken"], true);
    let status: Vec<_> = flow["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["status"].as_str().unwrap())
        .collect();
    assert_eq!(status, ["ok", "ok", "missing"]);
    // A resolved step carries the node id the screen links to.
    assert!(
        flow["steps"][0]["locations"][0]["id"]
            .as_str()
            .unwrap()
            .starts_with("method:")
    );
    // The index sees the controller call the service; nothing links to a missing step.
    assert_eq!(
        flow["observedCalls"],
        json!([{ "fromStep": 1, "toStep": 2 }])
    );
    assert_eq!(body["problems"][0]["file"], "broken.json");
}

#[tokio::test(flavor = "multi_thread")]
async fn flows_are_absent_when_nothing_is_declared() {
    let project = Project::indexed(&[(
        "src/a.ts",
        "export const a = 1;
",
    )]);
    let viewer = project.viewer();
    let body = viewer.json("/api/flows").await;
    assert_eq!(body["declared"], false);
    assert_eq!(body["flows"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn terms_group_names_under_their_phrase() {
    let project = fixture();
    let viewer = project.viewer();
    let body = viewer.json("/api/terms").await;
    assert_eq!(body["declared"], true);
    let by_phrase = |phrase: &str| {
        body["phrases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["phrase"] == phrase)
            .unwrap_or_else(|| panic!("no phrase {phrase}: {body}"))
            .clone()
    };
    assert_eq!(by_phrase("ghi danh")["names"][0]["status"], "ok");
    assert_eq!(by_phrase("ghost")["names"][0]["status"], "missing");
    let twice = by_phrase("twice");
    assert_eq!(twice["names"][0]["status"], "ambiguous");
    assert_eq!(twice["names"][0]["locations"].as_array().unwrap().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_single_layer_index_reports_only_its_root() {
    let project = Project::indexed(&[(
        "src/a.ts",
        "export const a = 1;
",
    )]);
    let viewer = project.viewer();
    let body = viewer.json("/api/layers").await;
    assert_eq!(body["layered"], false);
    let layers = body["layers"].as_array().unwrap();
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0]["branch"], Value::Null);
    assert_eq!(layers[0]["current"], true);
    assert_eq!(layers[0]["reanchorDue"], false);
    assert_eq!(body["current"], layers[0]["id"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_child_layer_is_listed_under_its_parent_with_its_pin() {
    use rem_graph_store::{LensMode, Store, test_support::add_child_layer};

    let project = Project::indexed(&[("src/a.ts", "export const a = 1;\n")]);
    let viewer = project.viewer();
    {
        let store = Store::open_layer(&viewer.state.paths.current_db(), 1, LensMode::Write)
            .expect("open the root layer");
        add_child_layer(&store, "refs/heads/ticket/x/1", 1).expect("add a child layer");
    }
    let body = viewer.json("/api/layers").await;
    assert_eq!(body["layered"], true);
    let layers = body["layers"].as_array().unwrap();
    assert_eq!(layers.len(), 2);
    let root = layers.iter().find(|l| l["branch"].is_null()).unwrap();
    let child = layers.iter().find(|l| l["branch"] == "ticket/x/1").unwrap();
    assert_eq!(root["children"], 1);
    assert_eq!(root["current"], true, "the viewer reads the root");
    assert_eq!(child["parent"], root["id"]);
    assert_eq!(child["pins"][0]["branch"], "root");
    assert_eq!(child["current"], false);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_layer_lists_the_files_it_adds_modifies_and_deletes() {
    use rem_graph_core::types::{FileRecord, Language};
    use rem_graph_store::{LensMode, Store, test_support::add_child_layer};

    let project = Project::indexed(&[
        ("src/kept.ts", "export const kept = 1;\n"),
        ("src/edited.ts", "export const edited = 1;\n"),
        ("src/gone.ts", "export const gone = 1;\n"),
    ]);
    let viewer = project.viewer();
    let db = viewer.state.paths.current_db();
    let record = |path: &str, hash: &str| FileRecord {
        path: path.to_string(),
        content_hash: hash.to_string(),
        language: Language::TypeScript,
        size: 1,
        modified_at: 1,
        indexed_at: 1,
        node_count: 0,
        errors: Vec::new(),
        generated: false,
    };
    let child = {
        let root = Store::open_layer(&db, 1, LensMode::Write).expect("open the root layer");
        add_child_layer(&root, "refs/heads/ticket/x/1", 1).expect("add a child layer")
    };
    {
        let mut store = Store::open_layer(&db, child, LensMode::Write).expect("open the child");
        store.upsert_file(&record("src/edited.ts", "new")).unwrap();
        store.upsert_file(&record("src/added.ts", "new")).unwrap();
        store.delete_file_record("src/gone.ts").unwrap();
    }

    let body = viewer.json(&format!("/api/layers/{child}")).await;
    assert_eq!(body["added"]["items"], json!(["src/added.ts"]));
    assert_eq!(body["modified"]["items"], json!(["src/edited.ts"]));
    assert_eq!(body["deleted"]["items"], json!(["src/gone.ts"]));
    assert_eq!(body["added"]["total"], 1);

    // The root hides nothing, and an unknown or malformed id is refused.
    let root = viewer.json("/api/layers/1").await;
    assert_eq!(root["added"]["total"], 0);
    assert_eq!(viewer.get("/api/layers/999").await.status, 404);
    assert_eq!(viewer.get("/api/layers/x").await.status, 400);

    // No git here, so the branch state is unknown, not "deleted".
    let layers = viewer.json("/api/layers").await;
    assert!(
        layers["layers"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l["branchState"].is_null())
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_symbol_names_the_flows_it_takes_part_in() {
    let project = fixture();
    let viewer = project.viewer();
    let id = viewer.id_of("enroll", None).await;
    let node = viewer.json(&format!("/api/node/{}", encode(&id))).await;
    assert_eq!(node["flows"][0]["id"], "enrollment");
    assert_eq!(node["flows"][0]["steps"][0]["step"], 2);
    let other = viewer.id_of("dup", None).await;
    let node = viewer.json(&format!("/api/node/{}", encode(&other))).await;
    assert_eq!(node["flows"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_layers_branch_state_comes_from_git() {
    use rem_graph_store::{LensMode, Store, test_support::add_child_layer};
    use std::process::Command;

    let project = Project::indexed(&[("src/a.ts", "export const a = 1;\n")]);
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .current_dir(project.root())
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "src"]);
    git(&["commit", "-q", "-m", "one"]);
    git(&["branch", "ticket/x/1"]); // no commit of its own: contained
    git(&["branch", "ticket/x/2"]);
    git(&["switch", "-q", "ticket/x/2"]);
    git(&["commit", "-q", "--allow-empty", "-m", "two"]); // one of its own: present
    git(&["switch", "-q", "main"]);

    let viewer = project.viewer();
    {
        let root = Store::open_layer(&viewer.state.paths.current_db(), 1, LensMode::Write).unwrap();
        for branch in [
            "refs/heads/ticket/x/1",
            "refs/heads/ticket/x/2",
            "refs/heads/ticket/gone/3",
        ] {
            add_child_layer(&root, branch, 1).unwrap();
        }
    }
    let body = viewer.json("/api/layers").await;
    let state = |branch: Option<&str>| {
        body["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["branch"].as_str() == branch)
            .map(|l| l["branchState"].clone())
            .unwrap_or_else(|| panic!("no layer {branch:?}: {body}"))
    };
    assert_eq!(state(Some("ticket/x/1")), "contained");
    assert_eq!(state(Some("ticket/x/2")), "present");
    assert_eq!(state(Some("ticket/gone/3")), "deleted");
    assert_eq!(state(None), "present", "the root is the main branch");
}

const NEW_FLOW: &str = r#"{
  "flow": {
    "id": "refund", "title": "Refund", "description": "Give the money back.",
    "phrases": ["hoàn tiền"],
    "steps": [ { "role": "logic", "symbol": "EnrollmentService.enroll", "note": "stand-in" } ]
  }
}"#;

fn body(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_flow_is_created_edited_and_deleted_through_the_viewer() {
    let project = fixture();
    let viewer = project.viewer();

    // Created: a file lands in the flows directory and the answer lists it.
    let created = viewer
        .write("POST", "/api/flows", Some(&body(NEW_FLOW)))
        .await;
    assert_eq!(created.status, 200, "{}", created.text());
    assert_eq!(created.json()["saved"], "refund");
    assert!(
        project
            .root()
            .join(".rem-graph/flows/refund.json")
            .is_file()
    );
    // The same id again is a conflict, not an overwrite.
    let again = viewer
        .write("POST", "/api/flows", Some(&body(NEW_FLOW)))
        .await;
    assert_eq!(again.status, 409);

    // Edited at the revision it was read at.
    let listed = viewer.json("/api/flows").await;
    let flow = listed["flows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "refund")
        .unwrap();
    let rev = flow["rev"].as_str().unwrap().to_string();
    let edit = json!({
        "flow": { "id": "refund", "title": "Refund v2", "description": "x",
                  "steps": [ { "role": "logic", "symbol": "EnrollmentService.enroll" } ] },
        "base": rev,
    });
    let edited = viewer.write("POST", "/api/flows", Some(&edit)).await;
    assert_eq!(edited.status, 200, "{}", edited.text());
    // The same base again is stale now: the file moved on.
    assert_eq!(
        viewer.write("POST", "/api/flows", Some(&edit)).await.status,
        409
    );

    // A hand edit is never overwritten blindly.
    let current = edited.json();
    let rev = current["flows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "refund")
        .unwrap()["rev"]
        .as_str()
        .unwrap()
        .to_string();
    project.write(
        ".rem-graph/flows/refund.json",
        &edit["flow"].to_string().replace("Refund v2", "by hand"),
    );
    let gone = viewer
        .write("DELETE", &format!("/api/flows/refund?base={rev}"), None)
        .await;
    assert_eq!(gone.status, 409, "{}", gone.text());
    let rev = viewer.json("/api/flows").await["flows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "refund")
        .unwrap()["rev"]
        .as_str()
        .unwrap()
        .to_string();
    let gone = viewer
        .write("DELETE", &format!("/api/flows/refund?base={rev}"), None)
        .await;
    assert_eq!(gone.status, 200, "{}", gone.text());
    assert!(!project.root().join(".rem-graph/flows/refund.json").exists());
    assert_eq!(
        viewer
            .write("DELETE", "/api/flows/refund", None)
            .await
            .status,
        400,
        "base is required"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_invalid_flow_is_refused_and_writes_nothing() {
    let project = fixture();
    let viewer = project.viewer();
    for flow in [
        json!({ "id": "../evil", "title": "t", "description": "d", "steps": [{ "role": "logic", "symbol": "a" }] }),
        json!({ "id": "empty", "title": "t", "description": "d", "steps": [] }),
        json!({ "id": "blank", "title": " ", "description": "d", "steps": [{ "role": "logic", "symbol": "a" }] }),
        json!({ "id": "noplace", "title": "t", "description": "d", "steps": [{ "role": "logic" }] }),
    ] {
        let reply = viewer
            .write("POST", "/api/flows", Some(&json!({ "flow": flow })))
            .await;
        assert_eq!(reply.status, 400, "{flow}: {}", reply.text());
    }
    // An unknown field is refused, as in a file.
    let reply = viewer
        .write(
            "POST",
            "/api/flows",
            Some(&json!({ "flow": { "id": "x", "typo": 1 } })),
        )
        .await;
    assert_eq!(reply.status, 400);
    let files: Vec<_> = std::fs::read_dir(project.root().join(".rem-graph/flows"))
        .unwrap()
        .collect();
    assert_eq!(files.len(), 2, "only the two fixture files");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_read_only_viewer_refuses_every_declaration_write() {
    let project = fixture();
    let viewer = project.read_only_viewer();
    assert_eq!(viewer.json("/api/flows").await["readOnly"], true);
    assert_eq!(viewer.json("/api/terms").await["readOnly"], true);
    assert_eq!(
        viewer
            .write("POST", "/api/flows", Some(&body(NEW_FLOW)))
            .await
            .status,
        403
    );
    let table = json!({ "phrases": [], "base": "x" });
    assert_eq!(
        viewer
            .write("POST", "/api/terms", Some(&table))
            .await
            .status,
        403
    );
    assert_eq!(
        viewer
            .write("DELETE", "/api/flows/enrollment?base=x", None)
            .await
            .status,
        403
    );
    assert!(!project.root().join(".rem-graph/flows/refund.json").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_terms_table_is_saved_in_order_and_never_over_a_newer_one() {
    let project = fixture();
    let viewer = project.viewer();
    let before = viewer.json("/api/terms").await;
    let rev = before["rev"].as_str().unwrap().to_string();

    let table = json!({
        "base": rev,
        "phrases": [
            { "phrase": "học viên", "names": ["EnrollmentService", "EnrollmentController"] },
            { "phrase": "ghi danh", "names": ["EnrollmentService"] },
        ],
    });
    let saved = viewer.write("POST", "/api/terms", Some(&table)).await;
    assert_eq!(saved.status, 200, "{}", saved.text());
    let written = std::fs::read_to_string(project.root().join(".rem-graph/terms.json")).unwrap();
    assert!(
        written.find("học viên").unwrap() < written.find("ghi danh").unwrap(),
        "order is meaning: {written}"
    );
    assert!(
        written.contains("\"ghi danh\": \"EnrollmentService\""),
        "a lone name is a string: {written}"
    );
    assert_eq!(saved.json()["phrases"].as_array().unwrap().len(), 2);

    // The old revision is stale; the file is untouched by the refused save.
    assert_eq!(
        viewer
            .write("POST", "/api/terms", Some(&table))
            .await
            .status,
        409
    );
    assert_eq!(
        std::fs::read_to_string(project.root().join(".rem-graph/terms.json")).unwrap(),
        written
    );

    // A name with a space is refused, as `terms check` would.
    let rev = saved.json()["rev"].as_str().unwrap().to_string();
    let bad = json!({ "base": rev, "phrases": [{ "phrase": "x", "names": ["two words"] }] });
    assert_eq!(
        viewer.write("POST", "/api/terms", Some(&bad)).await.status,
        400
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phrase_that_clashes_stays_visible_so_it_can_be_fixed() {
    let project = fixture();
    project.write(
        ".rem-graph/terms.json",
        &json!({ "terms": { "Ghi Danh": ["EnrollmentService"], "ghi danh": ["dup"] } }).to_string(),
    );
    let body = project.viewer().json("/api/terms").await;
    assert_eq!(body["clashes"], 1);
    let phrases = body["phrases"].as_array().unwrap();
    assert_eq!(phrases.len(), 2, "both are listed: {body}");
    assert!(phrases.iter().all(|p| p["applies"] == false));
}

#[tokio::test(flavor = "multi_thread")]
async fn terms_flows_and_symbols_link_to_one_another() {
    let project = fixture();
    let viewer = project.viewer();

    let terms = viewer.json("/api/terms").await;
    let phrase = |name: &str| {
        terms["phrases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["phrase"] == name)
            .unwrap()
            .clone()
    };
    // The name resolves to a symbol (an id to link to), and says which flows
    // hold that symbol as a step.
    let ghi_danh = phrase("ghi danh");
    assert!(
        ghi_danh["names"][0]["locations"][0]["id"].is_string(),
        "{ghi_danh}"
    );
    assert_eq!(ghi_danh["names"][0]["flows"][0]["id"], "enrollment");
    assert_eq!(ghi_danh["names"][0]["flows"][0]["step"], 2);
    // A name nothing defines has no place and no flow.
    assert_eq!(phrase("ghost")["names"][0]["locations"], json!([]));
    assert_eq!(phrase("ghost")["names"][0]["flows"], json!([]));

    // The other way: a flow step lists the phrases naming its symbol.
    // (A term labels the very symbol it names, so name the method itself.)
    project.write(
        ".rem-graph/terms.json",
        &json!({ "terms": { "ghi danh": ["EnrollmentService"], "giữ chỗ": ["EnrollmentService.enroll"] } })
            .to_string(),
    );
    let flows = viewer.json("/api/flows").await;
    let step = &flows["flows"][0]["steps"][1]["locations"][0];
    assert_eq!(step["terms"], json!(["giữ chỗ"]));

    // And the symbol itself.
    let id = viewer.id_of("enroll", None).await;
    let node = viewer.json(&format!("/api/node/{}", encode(&id))).await;
    assert_eq!(node["terms"], json!(["giữ chỗ"]));

    // A flow that answers to the phrase itself is linked from it.
    project.write(
        ".rem-graph/flows/enrollment.json",
        &json!({
            "id": "enrollment", "title": "Enrollment", "description": "d", "phrases": ["Ghi Danh"],
            "steps": [{ "role": "logic", "symbol": "EnrollmentService.enroll" }]
        })
        .to_string(),
    );
    let terms = viewer.json("/api/terms").await;
    let linked = terms["phrases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["phrase"] == "ghi danh")
        .unwrap();
    assert_eq!(linked["flows"][0]["id"], "enrollment");
}
