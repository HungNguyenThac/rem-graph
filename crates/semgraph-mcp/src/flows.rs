//! Looking up a declared flow's steps in the index, and showing the result.
//!
//! A step is matched by exact name, never by search: a step whose symbol is
//! gone must read as missing, not as whatever looks closest.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use semgraph_core::file_class::is_test_file;
use semgraph_core::flows::{Flow, Flows, Step};
use semgraph_core::types::{Node, NodeKind};
use semgraph_store::Store;
use serde::Serialize;
use serde_json::{Value, json};

use crate::engine::{is_ambient_bookkeeping_kind, project_regular_file_exists};

/// Candidates listed for an ambiguous step.
const SHOWN_CANDIDATES: usize = 5;
/// Flows one answer names, so that they never crowd it (design D5).
const SHOWN_FLOWS: usize = 3;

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
pub fn index_path(declared: &str) -> String {
    let path = declared.replace('\\', "/");
    path.strip_prefix("./").unwrap_or(&path).to_string()
}

pub(crate) fn segments_from_end(name: &str) -> impl Iterator<Item = &str> {
    name.rsplit(['.', ':']).filter(|part| !part.is_empty())
}

/// Whether `node` is what `symbol` writes: its name, or a qualified name that
/// ends the node's own, whole segment by whole segment.
pub(crate) fn names(symbol: &str, node: &Node) -> bool {
    if node.name == symbol {
        return true;
    }
    // Compared from the end without allocating: this runs on every candidate of
    // every declared name, and a common one has hundreds.
    let mut held = segments_from_end(&node.qualified_name);
    let mut wanted = 0;
    for part in segments_from_end(symbol) {
        if held.next() != Some(part) {
            return false;
        }
        wanted += 1;
    }
    wanted > 1
}

/// What every declared name may stand for, read from the index in one pass:
/// declarations repeat the same names, and a common one has hundreds of rows.
pub struct Names(HashMap<String, Vec<Node>>);

/// The name `symbol` ends in, when it is a qualified one.
fn last_segment(symbol: &str) -> Option<&str> {
    symbol
        .rsplit(['.', ':'])
        .find(|part| !part.is_empty())
        .filter(|last| *last != symbol)
}

impl Names {
    pub fn read<'a>(
        store: &Store,
        symbols: impl IntoIterator<Item = &'a str>,
    ) -> anyhow::Result<Self> {
        let wanted = symbols
            .into_iter()
            .flat_map(|symbol| std::iter::once(symbol).chain(last_segment(symbol)));
        Ok(Self(store.nodes_by_names(wanted)?))
    }

    fn definitions(&self, symbol: &str, kind: Option<NodeKind>) -> Vec<Node> {
        let called = |name: &str| self.0.get(name).into_iter().flatten();
        let mut found: Vec<Node> = called(symbol)
            .chain(
                last_segment(symbol)
                    .into_iter()
                    .flat_map(called)
                    .filter(|node| names(symbol, node)),
            )
            .filter(|node| match kind {
                Some(kind) => node.kind == kind,
                None => !is_ambient_bookkeeping_kind(node.kind),
            })
            .cloned()
            .collect();
        found.sort_by(|a, b| {
            (&a.file_path, a.start_line, &a.id).cmp(&(&b.file_path, b.start_line, &b.id))
        });
        found
    }
}

/// How many places `nodes` are: overloads share one.
fn places(nodes: &[Node]) -> usize {
    nodes
        .iter()
        .map(|n| (&n.file_path, &n.qualified_name, n.kind.as_str()))
        .collect::<BTreeSet<_>>()
        .len()
}

/// The one rule that says where a declared name is. `file` tells apart
/// same-named definitions; with `skip_tests` a test's stand-in does not
/// compete with the code it imitates. `names` must have read `symbol`.
pub fn resolve_name(
    names: &Names,
    symbol: &str,
    file: Option<&str>,
    kind: Option<NodeKind>,
    skip_tests: bool,
) -> Resolution {
    let file = file.map(index_path);
    let mut found = names.definitions(symbol, kind);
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
            return Resolution {
                status,
                nodes: here,
            };
        }
    }
    if skip_tests && found.iter().any(|n| !is_test_file(&n.file_path)) {
        found.retain(|n| !is_test_file(&n.file_path));
    }
    let status = match places(&found) {
        0 => Status::Missing,
        1 if file.is_some() => Status::Moved,
        1 => Status::Ok,
        _ => Status::Ambiguous,
    };
    Resolution {
        status,
        nodes: found,
    }
}

/// [`resolve_step`] against names already read.
pub(crate) fn resolve_read(names: &Names, project_root: &Path, step: &Step) -> Resolution {
    let Some(symbol) = step.symbol.as_deref() else {
        let there = step
            .file
            .as_deref()
            .is_some_and(|file| project_regular_file_exists(project_root, &index_path(file)));
        return Resolution {
            status: if there { Status::Ok } else { Status::Missing },
            nodes: Vec::new(),
        };
    };
    resolve_name(
        names,
        symbol,
        step.file.as_deref(),
        step.kind,
        step.role != "test",
    )
}

pub fn resolve_step(store: &Store, project_root: &Path, step: &Step) -> anyhow::Result<Resolution> {
    let names = Names::read(store, step.symbol.as_deref())?;
    Ok(resolve_read(&names, project_root, step))
}

/// One resolution per step, in order.
pub fn resolve_flow(
    store: &Store,
    project_root: &Path,
    flow: &Flow,
) -> anyhow::Result<Vec<Resolution>> {
    let names = Names::read(
        store,
        flow.steps.iter().filter_map(|step| step.symbol.as_deref()),
    )?;
    Ok(flow
        .steps
        .iter()
        .map(|step| resolve_read(&names, project_root, step))
        .collect())
}

/// A flow an answer holds steps of, or the question named.
pub struct Mention<'a> {
    pub flow: &'a Flow,
    /// 1-based numbers of the steps held, the most relevant first.
    pub steps: Vec<usize>,
    /// The flow's phrase the question used.
    pub phrase: Option<&'a str>,
}

/// Whether `node` could be what `step` declares, judged without the index: the
/// cheap test that decides which steps are worth looking up.
fn may_be(step: &Step, node: &Node) -> bool {
    match &step.symbol {
        Some(symbol) => {
            symbol.ends_with(node.name.as_str())
                && step.kind.is_none_or(|kind| kind == node.kind)
                && names(symbol, node)
        }
        None => step
            .file
            .as_deref()
            .is_some_and(|file| index_path(file) == node.file_path),
    }
}

/// The flows `asked` names (see [`Flows::asked_about`]), then those holding
/// any of `nodes`, which come most relevant first. A step that is ambiguous or
/// missing holds nothing.
pub fn mentions<'a>(
    store: &Store,
    project_root: &Path,
    flows: &'a Flows,
    nodes: &[&Node],
    asked: &[(&'a Flow, &'a str)],
) -> anyhow::Result<Vec<Mention<'a>>> {
    // Rank: the question's flows in their order, then by the first node held.
    let mut found: Vec<((bool, usize), Mention<'a>)> = Vec::new();
    let mut existing_files = HashMap::new();
    // Keep the first candidate's position for file-only steps. Symbol steps still
    // need their own resolution: a shared name does not imply a shared definition.
    let candidates: Vec<_> = flows
        .flows
        .iter()
        .map(|flow| {
            let steps: Vec<_> = (1..)
                .zip(&flow.steps)
                .filter_map(|(number, step)| {
                    nodes
                        .iter()
                        .position(|node| may_be(step, node))
                        .map(|first| (number, step, first))
                })
                .collect();
            (flow, steps)
        })
        .collect();
    let names = Names::read(
        store,
        candidates.iter().flat_map(|(_, steps)| {
            steps
                .iter()
                .filter_map(|(_, step, _)| step.symbol.as_deref())
        }),
    )?;
    for (flow, steps) in candidates {
        let mut held: Vec<(usize, usize)> = Vec::new();
        for (number, step, first) in steps {
            let at = if step.symbol.is_some() {
                let resolution = resolve_read(&names, project_root, step);
                if resolution.status.is_broken() {
                    continue;
                }
                nodes
                    .iter()
                    .position(|node| resolution.nodes.iter().any(|n| n.id == node.id))
            } else {
                let path = nodes[first].file_path.as_str();
                existing_files
                    .entry(path)
                    .or_insert_with(|| project_regular_file_exists(project_root, path))
                    .then_some(first)
            };
            if let Some(at) = at {
                held.push((at, number));
            }
        }
        held.sort_unstable();
        let named = asked.iter().position(|(named, _)| named.id == flow.id);
        let rank = match (named, held.first()) {
            (Some(order), _) => (false, order),
            (None, Some(&(first, _))) => (true, first),
            (None, None) => continue,
        };
        let mention = Mention {
            flow,
            steps: held.into_iter().map(|(_, number)| number).collect(),
            phrase: named.map(|order| asked[order].1),
        };
        found.push((rank, mention));
    }
    found.sort_by(|a, b| (a.0, &a.1.flow.id).cmp(&(b.0, &b.1.flow.id)));
    Ok(found.into_iter().map(|(_, mention)| mention).collect())
}

/// The flows an answer names, and how many more there are.
pub fn shown<'a, 'm>(mentions: &'m [Mention<'a>]) -> (&'m [Mention<'a>], usize) {
    let count = mentions.len().min(SHOWN_FLOWS);
    (&mentions[..count], mentions.len() - count)
}

/// The section an answer ends with: a line per flow, at most three. `None`
/// when it names no flow.
pub fn section(mentions: &[Mention<'_>]) -> Option<String> {
    if mentions.is_empty() {
        return None;
    }
    let mut lines = vec!["### Business flows".to_string()];
    let (named, more) = shown(mentions);
    for mention in named {
        let flow = mention.flow;
        let mut line = format!("- `{}` {}", flow.id, flow.title);
        if let Some((&first, rest)) = mention.steps.split_first() {
            let step = &flow.steps[first - 1];
            line.push_str(&format!(
                " — step {first}/{} [{}] {}",
                flow.steps.len(),
                step.role,
                step_name(step)
            ));
            if !rest.is_empty() {
                let rest: Vec<String> = rest.iter().map(usize::to_string).collect();
                line.push_str(&format!(" (also steps {})", rest.join(", ")));
            }
        } else {
            line.push_str(&format!(" — {} steps", flow.steps.len()));
        }
        if let Some(phrase) = mention.phrase {
            line.push_str(&format!("; matches \"{phrase}\""));
        }
        lines.push(line);
    }
    if more > 0 {
        lines.push(format!("(+{more} more flows)"));
    }
    lines.push(
        "Whole flow: `semgraph_flow` with `id` (CLI: `semgraph flows show <id>`).".to_string(),
    );
    Some(lines.join("\n"))
}

/// A [`Mention`] as data, for answers that are JSON.
pub fn mention_json(mention: &Mention<'_>) -> Value {
    let flow = mention.flow;
    let steps: Vec<Value> = mention
        .steps
        .iter()
        .map(|&number| {
            let step = &flow.steps[number - 1];
            json!({
                "step": number,
                "of": flow.steps.len(),
                "role": step.role,
                "symbol": step_name(step),
            })
        })
        .collect();
    let mut out = json!({ "id": flow.id, "title": flow.title, "steps": steps });
    if let Some(phrase) = mention.phrase {
        out["phrase"] = json!(phrase);
    }
    out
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

/// `3 steps, ok`, or what is wrong with them.
pub fn summary(resolutions: &[Resolution]) -> String {
    let mut parts = vec![format!("{} steps", resolutions.len())];
    for status in [Status::Missing, Status::Ambiguous, Status::Moved] {
        let count = resolutions.iter().filter(|r| r.status == status).count();
        if count > 0 {
            parts.push(format!("{count} {}", status.as_str()));
        }
    }
    if parts.len() == 1 {
        parts.push("ok".to_string());
    }
    parts.join(", ")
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
    render_steps(flow, resolutions, false)
}

pub fn render_steps(flow: &Flow, resolutions: &[Resolution], sources: bool) -> String {
    let mut lines = vec![
        format!("## Flow: {} — {}", flow.id, flow.title),
        String::new(),
        flow.description.clone(),
        String::new(),
    ];
    if sources {
        lines.push("Declared: step order, role, symbol, file, via and note. Symbol locations and signatures: index.".into());
    }
    for (number, (step, resolution)) in (1..).zip(flow.steps.iter().zip(resolutions)) {
        lines.push(format!(
            "{number}. [{}] {} — {}",
            step.role,
            step_name(step),
            whereabouts(step, resolution)
        ));
        let one_place = matches!(resolution.status, Status::Ok | Status::Moved);
        if sources && let Some(file) = &step.file {
            lines.push(format!("   declared file: {file}"));
            if step.symbol.is_none() {
                lines.push(format!("   filesystem: {}", resolution.status.as_str()));
            }
        }
        let signature = resolution
            .nodes
            .first()
            .and_then(|n| n.signature.as_deref());
        if let Some(signature) = signature.filter(|_| one_place) {
            // A signature written over several lines keeps its indentation.
            let signature: Vec<&str> = signature.split_whitespace().collect();
            lines.push(format!("   `{}`", signature.join(" ")));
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

    #[test]
    fn an_answer_names_at_most_three_flows_most_relevant_first() {
        let root = std::env::temp_dir().join(format!("cg-flow-mention-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/mail.ts"), "").unwrap();
        let mut store = Store::open(&root.join("index.db")).unwrap();
        let save = node("Repo::save", "src/repo.ts", 1, NodeKind::Method);
        let send = node("send", "src/mail.ts", 1, NodeKind::Function);
        let draft = node("Draft::save", "src/draft.ts", 1, NodeKind::Method);
        store
            .upsert_nodes(&[save.clone(), send.clone(), draft.clone()])
            .unwrap();
        let flow = |id: &str, steps: Vec<Step>| Flow {
            id: id.to_string(),
            title: id.to_uppercase(),
            description: String::new(),
            phrases: Vec::new(),
            related: Vec::new(),
            steps,
        };
        let flows = Flows {
            flows: vec![
                // Ambiguous: `save` alone claims nothing.
                flow("a", vec![step("storage", Some("save"), None)]),
                flow("b", vec![step("event", Some("send"), None)]),
                flow(
                    "c",
                    vec![
                        step("event", Some("send"), None),
                        step("storage", Some("Repo.save"), None),
                    ],
                ),
                flow("d", vec![step("job", None, Some("src/mail.ts"))]),
                flow("e", vec![step("event", Some("send"), None)]),
            ],
            ..Flows::default()
        };
        let held = mentions(&store, &root, &flows, &[&save, &send], &[]).unwrap();
        let ids: Vec<&str> = held.iter().map(|m| m.flow.id.as_str()).collect();
        assert_eq!(ids, ["c", "b", "d", "e"]);
        assert_eq!(held[0].steps, [2, 1]);
        let text = section(&held).unwrap();
        assert!(
            text.contains("- `c` C — step 2/2 [storage] Repo.save (also steps 1)"),
            "{text}"
        );
        assert!(
            !text.contains("`e`") && text.contains("(+1 more flows)"),
            "{text}"
        );
        assert!(section(&mentions(&store, &root, &flows, &[&draft], &[]).unwrap()).is_none());

        // A flow the question names leads, and needs no symbol at all.
        let asked = [(&flows.flows[0], "lưu")];
        let named = mentions(&store, &root, &flows, &[&send], &asked).unwrap();
        assert_eq!(named[0].flow.id, "a");
        let text = section(&named).unwrap();
        assert!(
            text.contains("- `a` A — 1 steps; matches \"lưu\""),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
