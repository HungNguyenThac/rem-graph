//! Looking up a declared flow's steps in the index, and showing the result.
//!
//! A step is matched by exact name, never by search: a step whose symbol is
//! gone must read as missing, not as whatever looks closest.

use std::collections::BTreeSet;
use std::path::Path;

use semgraph_core::file_class::is_test_file;
use semgraph_core::flows::{Flow, Step};
use semgraph_core::types::Node;
use semgraph_store::Store;
use serde::Serialize;
use serde_json::{Value, json};

use crate::engine::{is_ambient_bookkeeping_kind, project_regular_file_exists};

/// Candidates listed for an ambiguous step.
const SHOWN_CANDIDATES: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Ok,
    /// Not where it was declared, and defined in exactly one other place.
    Moved,
    /// More than one definition fits.
    Ambiguous,
    Missing,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Moved => "moved",
            Self::Ambiguous => "ambiguous",
            Self::Missing => "missing",
        }
    }

    /// Whether `flows check` fails on it.
    pub fn is_broken(self) -> bool {
        matches!(self, Self::Ambiguous | Self::Missing)
    }
}

/// What a step stands for today.
#[derive(Debug, Clone)]
pub struct Resolution {
    pub status: Status,
    /// The definitions: one place when `ok` or `moved`, every candidate when
    /// `ambiguous`. Empty for a step that is a whole file.
    pub nodes: Vec<Node>,
}

/// A declared path as the index spells it.
pub(crate) fn index_path(declared: &str) -> String {
    let path = declared.replace('\\', "/");
    path.strip_prefix("./").unwrap_or(&path).to_string()
}

/// Whether `node` is what `symbol` writes: its name, or a qualified name that
/// ends the node's own, whole segment by whole segment.
pub(crate) fn names(symbol: &str, node: &Node) -> bool {
    if node.name == symbol {
        return true;
    }
    let segments = |name: &'_ str| -> Vec<String> {
        name.split(['.', ':'])
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let wanted = segments(symbol);
    wanted.len() > 1 && segments(&node.qualified_name).ends_with(&wanted)
}

fn definitions(store: &Store, step: &Step, symbol: &str) -> anyhow::Result<Vec<Node>> {
    let mut found = store.nodes_by_name(symbol)?;
    let last = symbol.rsplit(['.', ':']).find(|part| !part.is_empty());
    if let Some(last) = last.filter(|last| *last != symbol) {
        found.extend(
            store
                .nodes_by_name(last)?
                .into_iter()
                .filter(|node| names(symbol, node)),
        );
    }
    found.retain(|node| match step.kind {
        Some(kind) => node.kind == kind,
        None => !is_ambient_bookkeeping_kind(node.kind),
    });
    found.sort_by(|a, b| {
        (&a.file_path, a.start_line, &a.id).cmp(&(&b.file_path, b.start_line, &b.id))
    });
    Ok(found)
}

/// How many places `nodes` are: overloads share one.
fn places(nodes: &[Node]) -> usize {
    nodes
        .iter()
        .map(|n| (&n.file_path, &n.qualified_name, n.kind.as_str()))
        .collect::<BTreeSet<_>>()
        .len()
}

pub fn resolve_step(store: &Store, project_root: &Path, step: &Step) -> anyhow::Result<Resolution> {
    let file = step.file.as_deref().map(index_path);
    let Some(symbol) = step.symbol.as_deref() else {
        let there = file.is_some_and(|file| project_regular_file_exists(project_root, &file));
        return Ok(Resolution {
            status: if there { Status::Ok } else { Status::Missing },
            nodes: Vec::new(),
        });
    };
    let mut found = definitions(store, step, symbol)?;
    if let Some(file) = &file {
        let here: Vec<Node> = found
            .iter()
            .filter(|n| &n.file_path == file)
            .cloned()
            .collect();
        if !here.is_empty() {
            let status = if places(&here) == 1 {
                Status::Ok
            } else {
                Status::Ambiguous
            };
            return Ok(Resolution {
                status,
                nodes: here,
            });
        }
    }
    // A test's stand-in does not compete with the code it imitates.
    if step.role != "test" && found.iter().any(|n| !is_test_file(&n.file_path)) {
        found.retain(|n| !is_test_file(&n.file_path));
    }
    let status = match places(&found) {
        0 => Status::Missing,
        1 if file.is_some() => Status::Moved,
        1 => Status::Ok,
        _ => Status::Ambiguous,
    };
    Ok(Resolution {
        status,
        nodes: found,
    })
}

/// One resolution per step, in order.
pub fn resolve_flow(
    store: &Store,
    project_root: &Path,
    flow: &Flow,
) -> anyhow::Result<Vec<Resolution>> {
    flow.steps
        .iter()
        .map(|step| resolve_step(store, project_root, step))
        .collect()
}

/// What a step declares, as one phrase.
pub fn step_name(step: &Step) -> &str {
    step.symbol
        .as_deref()
        .or(step.file.as_deref())
        .unwrap_or("")
}

fn place(node: &Node) -> String {
    format!("{}:{}", node.file_path, node.start_line)
}

/// Where a step is today, or why that cannot be said.
fn whereabouts(step: &Step, resolution: &Resolution) -> String {
    let declared = step.file.as_deref().unwrap_or_default();
    match (resolution.status, resolution.nodes.first()) {
        (Status::Ok, Some(node)) => place(node),
        (Status::Ok, None) => "file".to_string(),
        (Status::Moved, Some(node)) => {
            format!("{} (moved; declared in {declared})", place(node))
        }
        (Status::Ambiguous, _) => {
            let mut places: Vec<String> = resolution
                .nodes
                .iter()
                .take(SHOWN_CANDIDATES)
                .map(place)
                .collect();
            let more = resolution.nodes.len().saturating_sub(SHOWN_CANDIDATES);
            if more > 0 {
                places.push(format!("+{more} more"));
            }
            format!("ambiguous: {}", places.join(", "))
        }
        _ => "missing".to_string(),
    }
}

/// The same as [`render`], as data.
pub fn report(flow: &Flow, resolutions: &[Resolution]) -> Value {
    let steps: Vec<Value> = flow
        .steps
        .iter()
        .zip(resolutions)
        .map(|(step, resolution)| {
            let mut out = json!(step);
            out["status"] = json!(resolution.status);
            out["locations"] = resolution
                .nodes
                .iter()
                .map(|n| json!({ "file": n.file_path, "line": n.start_line, "signature": n.signature }))
                .collect();
            out
        })
        .collect();
    json!({
        "id": flow.id,
        "title": flow.title,
        "description": flow.description,
        "related": flow.related,
        "steps": steps,
    })
}

/// The flow's skeleton: its steps with role, place, signature and what the
/// declaration says about them.
pub fn render(flow: &Flow, resolutions: &[Resolution]) -> String {
    let mut lines = vec![
        format!("## Flow: {} — {}", flow.id, flow.title),
        String::new(),
        flow.description.clone(),
        String::new(),
    ];
    for (number, (step, resolution)) in (1..).zip(flow.steps.iter().zip(resolutions)) {
        lines.push(format!(
            "{number}. [{}] {} — {}",
            step.role,
            step_name(step),
            whereabouts(step, resolution)
        ));
        let one_place = matches!(resolution.status, Status::Ok | Status::Moved);
        let signature = resolution
            .nodes
            .first()
            .and_then(|n| n.signature.as_deref());
        if let Some(signature) = signature.filter(|_| one_place) {
            lines.push(format!("   `{}`", signature.replace('\n', " ")));
        }
        if let Some(via) = &step.via {
            lines.push(format!("   via: {via}"));
        }
        if let Some(note) = &step.note {
            lines.push(format!("   note: {note}"));
        }
    }
    if !flow.related.is_empty() {
        lines.push(String::new());
        lines.push(format!("Related flows: {}", flow.related.join(", ")));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use semgraph_core::types::{Language, NodeKind};

    fn node(qualified: &str, file: &str, line: i64, kind: NodeKind) -> Node {
        let name = qualified.rsplit(':').next().unwrap().to_string();
        Node {
            id: format!("{file}:{qualified}:{line}"),
            kind,
            name,
            qualified_name: qualified.to_string(),
            file_path: file.to_string(),
            language: Language::TypeScript,
            start_line: line,
            end_line: line + 1,
            start_column: 0,
            end_column: 0,
            docstring: None,
            signature: None,
            visibility: None,
            is_exported: false,
            is_async: false,
            is_static: false,
            is_abstract: false,
            decorators: Vec::new(),
            type_parameters: Vec::new(),
            return_type: None,
            updated_at: 0,
        }
    }

    fn step(role: &str, symbol: Option<&str>, file: Option<&str>) -> Step {
        Step {
            role: role.to_string(),
            symbol: symbol.map(str::to_owned),
            file: file.map(str::to_owned),
            kind: None,
            via: None,
            note: None,
        }
    }

    #[test]
    fn a_step_is_found_by_whole_names_only() {
        let root = std::env::temp_dir().join(format!("cg-flow-steps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/mail.yaml"), "to: x\n").unwrap();
        let mut store = Store::open(&root.join("index.db")).unwrap();
        let method = NodeKind::Method;
        store
            .upsert_nodes(&[
                node("GroupEnrollService::enroll", "src/group.ts", 1, method),
                node("Repo::save", "src/repo.ts", 1, method),
                // Overloads: one place.
                node("Repo::save", "src/repo.ts", 9, method),
                node("Draft::save", "src/draft.ts", 1, method),
                node("Repo::save", "src/repo.spec.ts", 1, method),
                node("Button", "src/ui/button.tsx", 3, NodeKind::Component),
                node("Button", "src/page.tsx", 1, NodeKind::Import),
            ])
            .unwrap();
        let status = |symbol: Option<&str>, file: Option<&str>| {
            resolve_step(&store, &root, &step("logic", symbol, file))
                .unwrap()
                .status
        };

        // A class whose name only ends the declared one is not it.
        assert_eq!(status(Some("EnrollService.enroll"), None), Status::Missing);
        assert_eq!(status(Some("GroupEnrollService.enroll"), None), Status::Ok);
        assert_eq!(status(Some("GroupEnrollService::enroll"), None), Status::Ok);
        assert_eq!(status(Some("Enrol"), None), Status::Missing);
        // Two classes define `save`; the spec's stand-in does not count.
        assert_eq!(status(Some("save"), None), Status::Ambiguous);
        assert_eq!(status(Some("Repo.save"), None), Status::Ok);
        assert_eq!(status(Some("save"), Some("./src/repo.ts")), Status::Ok);
        assert_eq!(status(Some("save"), Some("src/gone.ts")), Status::Ambiguous);
        // An import of the name is not a definition of it.
        assert_eq!(status(Some("Button"), None), Status::Ok);
        assert_eq!(status(Some("Button"), Some("src/old.tsx")), Status::Moved);
        // A step that is a file need not be indexed.
        assert_eq!(status(None, Some("src/mail.yaml")), Status::Ok);
        assert_eq!(status(None, Some("src/other.yaml")), Status::Missing);
        assert_eq!(status(None, Some("../mail.yaml")), Status::Missing);

        let mut classed = step("ui", Some("Button"), None);
        classed.kind = Some(NodeKind::Class);
        let found = resolve_step(&store, &root, &classed).unwrap();
        assert_eq!(found.status, Status::Missing);

        let flow = Flow {
            id: "save".to_string(),
            title: "Save".to_string(),
            description: "Saves.".to_string(),
            phrases: Vec::new(),
            related: Vec::new(),
            steps: vec![
                step("storage", Some("save"), None),
                step("ui", Some("Button"), Some("src/old.tsx")),
            ],
        };
        let text = render(&flow, &resolve_flow(&store, &root, &flow).unwrap());
        assert!(
            text.contains("1. [storage] save — ambiguous: src/draft.ts:1"),
            "{text}"
        );
        assert!(
            text.contains("2. [ui] Button — src/ui/button.tsx:3 (moved; declared in src/old.tsx)"),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
