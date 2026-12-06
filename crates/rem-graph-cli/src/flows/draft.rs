//! `flows draft`: a declaration to start from, read off the call graph.

use std::collections::HashSet;

use anyhow::{Result, bail};
use rem_graph_core::file_class::is_test_file;
use rem_graph_core::flows::{Flow, Step};
use rem_graph_core::types::{EdgeKind, Node, NodeKind};
use rem_graph_graph::graph::GraphTraverser;
use rem_graph_mcp::flows::{Status, resolve_step};
use rem_graph_store::Store;

use super::super::{open_store, print_json_pretty, resolve_required_project};
use super::FlowsAt;

/// Steps a draft proposes at most: a longer one is not reviewed.
const MAX_STEPS: usize = 20;

/// Words of a path or a name that suggest a role, first match wins.
// ponytail: naming conventions only, untried on real architectures. The draft
// is reviewed by a person; refine from what they keep correcting.
const ROLE_WORDS: [(&str, &[&str]); 6] = [
    (
        "guard",
        &[
            "guard",
            "guards",
            "policy",
            "policies",
            "permission",
            "permissions",
            "auth",
            "validator",
            "validate",
        ],
    ),
    (
        "storage",
        &[
            "repository",
            "repositories",
            "repo",
            "dao",
            "store",
            "storage",
            "entity",
            "entities",
            "prisma",
            "db",
            "database",
        ],
    ),
    (
        "event",
        &[
            "event",
            "events",
            "listener",
            "listeners",
            "subscriber",
            "publisher",
            "emit",
            "publish",
        ],
    ),
    (
        "job",
        &[
            "job",
            "jobs",
            "queue",
            "worker",
            "processor",
            "cron",
            "scheduler",
            "task",
            "tasks",
        ],
    ),
    ("config", &["config", "settings", "env"]),
    ("ui", &["ui", "components", "component", "pages", "views"]),
];

/// The words of `text`, split on punctuation and camelCase humps.
fn words(text: &str) -> HashSet<String> {
    let mut words = HashSet::new();
    let mut word = String::new();
    let mut lower = false;
    for c in text.chars() {
        let hump = c.is_uppercase() && lower;
        if hump || !c.is_alphanumeric() {
            words.insert(std::mem::take(&mut word));
        }
        lower = c.is_lowercase();
        if c.is_alphanumeric() {
            word.extend(c.to_lowercase());
        }
    }
    words.insert(word);
    words.remove("");
    words
}

fn role(node: &Node) -> &'static str {
    let words = words(&format!("{} {}", node.file_path, node.qualified_name));
    let by_words = ROLE_WORDS
        .iter()
        .find(|(_, marks)| marks.iter().any(|mark| words.contains(*mark)));
    match by_words {
        Some((role, _)) => role,
        None if node.kind == NodeKind::Component => "ui",
        None => "logic",
    }
}

fn step(role: &str, node: &Node) -> Step {
    // `Class.method` where there is a class, which reads better than `method`.
    let parts: Vec<&str> = node.qualified_name.rsplit("::").take(2).collect();
    let symbol = match parts[..] {
        [name, owner] if node.kind == NodeKind::Method => format!("{owner}.{name}"),
        _ => node.name.clone(),
    };
    Step {
        role: role.to_string(),
        symbol: Some(symbol),
        file: Some(node.file_path.clone()),
        kind: None,
        via: None,
        note: None,
    }
}

fn is_callable(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Function | NodeKind::Method | NodeKind::Component | NodeKind::Route
    )
}

/// What `node` calls, in the order its source does.
fn callees(store: &Store, node: &Node) -> Result<Vec<Node>> {
    let mut found = GraphTraverser::new(store).get_callees(&node.id, 1)?;
    found.retain(|c| {
        let called = c.edge.kind == EdgeKind::Calls
            || (c.edge.kind == EdgeKind::References && c.node.kind == NodeKind::Component);
        called && is_callable(c.node.kind) && !is_test_file(&c.node.file_path)
    });
    found.sort_by_key(|c| (c.edge.line, c.edge.col, c.node.id.clone()));
    Ok(found.into_iter().map(|c| c.node).collect())
}

/// `node`, then what it reaches, depth first so the list reads as it runs.
fn walk(
    store: &Store,
    node: Node,
    depth: usize,
    seen: &mut HashSet<String>,
    out: &mut Vec<Node>,
) -> Result<()> {
    if out.len() >= MAX_STEPS || !seen.insert(node.id.clone()) {
        return Ok(());
    }
    let next = if depth > 0 {
        callees(store, &node)?
    } else {
        Vec::new()
    };
    out.push(node);
    for callee in next {
        walk(store, callee, depth - 1, seen, out)?;
    }
    Ok(())
}

/// `EnrollmentService.enroll` as `enrollment-service-enroll`.
fn slug(symbol: &str) -> String {
    let mut slug = String::new();
    let mut lower = false;
    for c in symbol.chars() {
        let hump = c.is_uppercase() && lower;
        if (hump || !c.is_alphanumeric()) && !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
        lower = c.is_lowercase();
        if c.is_alphanumeric() {
            slug.extend(c.to_lowercase());
        }
    }
    slug.trim_end_matches('-').to_string()
}

pub(super) fn run(symbol: &str, file: Option<String>, depth: usize, at: &FlowsAt) -> Result<()> {
    let root = resolve_required_project(at.path.clone())?;
    let store = open_store(&root)?;
    let asked = Step {
        role: "entry".to_string(),
        symbol: Some(symbol.to_string()),
        file,
        kind: None,
        via: None,
        note: None,
    };
    let found = resolve_step(&store, &root, &asked)?;
    let entry = match (found.status, found.nodes.first()) {
        (Status::Ok | Status::Moved, Some(node)) => node.clone(),
        (Status::Ambiguous, _) => {
            let places: Vec<String> = found
                .nodes
                .iter()
                .map(|n| format!("{}:{}", n.file_path, n.start_line))
                .collect();
            bail!(
                "\"{symbol}\" is ambiguous; qualify it or pass --file: {}",
                places.join(", ")
            );
        }
        _ => bail!("\"{symbol}\" is not defined in the index"),
    };

    let mut reached = Vec::new();
    walk(
        &store,
        entry.clone(),
        depth.min(10),
        &mut HashSet::new(),
        &mut reached,
    )?;
    let mut steps = vec![step("entry", &entry)];
    steps.extend(reached.iter().skip(1).map(|node| step(role(node), node)));
    // The tests that call the entry point, as files.
    let tests: std::collections::BTreeSet<String> = GraphTraverser::new(&store)
        .get_callers(&entry.id, 1)?
        .into_iter()
        .map(|c| c.node.file_path)
        .filter(|path| is_test_file(path))
        .collect();
    steps.extend(tests.into_iter().map(|file| Step {
        role: "test".to_string(),
        symbol: None,
        file: Some(file),
        kind: None,
        via: None,
        note: None,
    }));

    let flow = Flow {
        id: slug(symbol),
        title: symbol.to_string(),
        description: format!("Draft from {symbol}: say what the flow does."),
        phrases: Vec::new(),
        related: Vec::new(),
        steps,
    };
    print_json_pretty(&flow)?;
    eprintln!(
        "Draft only, nothing saved. Review the roles and order, add what the call graph \
         cannot see (events, jobs, UI, config; say how in `via`), then `rem-graph flows import`."
    );
    if reached.len() >= MAX_STEPS {
        eprintln!("Cut at {MAX_STEPS} steps: lower --depth or split the flow.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_split_into_words_and_slugs() {
        let split = words("src/enrollmentRepo.ts AuthorService::save_all");
        assert!(split.contains("repo") && split.contains("author") && split.contains("all"));
        assert!(!split.contains("auth"));
        assert_eq!(
            slug("EnrollmentService.enroll"),
            "enrollment-service-enroll"
        );
        assert_eq!(slug("Repo::save_all"), "repo-save-all");
    }
}
