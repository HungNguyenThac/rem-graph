//! Looking up a declared flow's steps in the index, and showing the result.
//!
//! A step is matched by exact name, never by search: a step whose symbol is
//! gone must read as missing, not as whatever looks closest.

mod list;
mod opening;
pub(crate) use list::{
    FLOW_INLINE_OTHER_CAP, flow_inline_body_budget, render_flow_inline_tail,
    render_flow_inline_with_tail, render_flow_list, render_no_flow_matches, render_no_flows,
    render_unknown_flow, render_unreadable_flows,
};
pub use list::{normalize_ws_truncated, normalize_ws_truncated_bounded};
pub(crate) use opening::{Opening, explore_opening};

use std::collections::HashMap;
use std::path::Path;

use rem_graph_core::file_class::is_test_file;
use rem_graph_core::flows::{Asked, Flow, Flows, MULTI_WORD_PHRASE_MIN_WORDS, ScoredFlow, Step};
use rem_graph_core::types::{Node, NodeKind};
use rem_graph_store::{NodePlace, Store};
use serde::Serialize;
use serde_json::{Value, json};

use crate::engine::{is_ambient_bookkeeping_kind, project_regular_file_exists};

/// Candidates listed for an ambiguous step.
const SHOWN_CANDIDATES: usize = 5;
/// Flows one answer names, so that they never crowd it (design D5).
pub(crate) const SHOWN_FLOWS: usize = 3;
/// Heads the steps an Explore answer opens with, whatever room they get.
const NAMED_HEADING: &str = "### Flows this question names (declared order, not calls)";
/// Flows an answer opens with, step by step.
const HEADED_FLOWS: usize = 2;
/// Words a phrase needs for its flow to open an answer: a single word ("login",
/// "refund") is too often said about something else.
const HEADED_MIN_WORDS: usize = MULTI_WORD_PHRASE_MIN_WORDS;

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

/// Whether `qualified_name` ends with `symbol` whole segment by whole segment
/// (requiring at least two segments so a bare name never matches via suffix).
fn qualified_matches(symbol: &str, qualified_name: &str) -> bool {
    // Compared from the end without allocating: this runs on every candidate of
    // every declared name, and a common one has hundreds.
    let mut held = segments_from_end(qualified_name);
    let mut wanted = 0;
    for part in segments_from_end(symbol) {
        if held.next() != Some(part) {
            return false;
        }
        wanted += 1;
    }
    wanted > 1
}

/// Whether `node` is what `symbol` writes: its name, or a qualified name that
/// ends the node's own, whole segment by whole segment.
pub(crate) fn names(symbol: &str, node: &Node) -> bool {
    node.name == symbol || qualified_matches(symbol, &node.qualified_name)
}

/// What every declared name may stand for, read from the index in one pass:
/// declarations repeat the same names, and a common one has hundreds of rows.
pub struct Names(HashMap<String, Vec<Node>>);

/// Lightweight 4-column projection of [`Names`] for status-only resolution:
/// reads only `(name, kind, qualified_name, file_path)` without hydrating
/// full [`Node`] rows or parsing JSON metadata arrays.
pub(crate) struct PlaceNames(HashMap<String, Vec<NodePlace>>);

/// The name `symbol` ends in, when it is a qualified one.
fn last_segment(symbol: &str) -> Option<&str> {
    symbol
        .rsplit(['.', ':'])
        .find(|part| !part.is_empty())
        .filter(|last| *last != symbol)
}

fn wanted_names<'a>(symbols: impl IntoIterator<Item = &'a str>) -> impl Iterator<Item = &'a str> {
    symbols
        .into_iter()
        .flat_map(|symbol| std::iter::once(symbol).chain(last_segment(symbol)))
}

fn kind_matches(node_kind: NodeKind, kind: Option<NodeKind>) -> bool {
    match kind {
        Some(kind) => node_kind == kind,
        None => !is_ambient_bookkeeping_kind(node_kind),
    }
}

impl Names {
    pub fn read<'a>(
        store: &Store,
        symbols: impl IntoIterator<Item = &'a str>,
    ) -> anyhow::Result<Self> {
        Ok(Self(store.nodes_by_names(wanted_names(symbols))?))
    }

    fn matching_nodes<'a>(
        &'a self,
        symbol: &'a str,
        kind: Option<NodeKind>,
    ) -> impl Iterator<Item = &'a Node> + 'a {
        let exact = self.0.get(symbol).into_iter().flatten();
        let qualified = last_segment(symbol)
            .into_iter()
            .flat_map(|last| self.0.get(last).into_iter().flatten())
            .filter(move |node| qualified_matches(symbol, &node.qualified_name));
        exact
            .chain(qualified)
            .filter(move |node| kind_matches(node.kind, kind))
    }

    pub(crate) fn nodes_for_short_name(&self, short: &str) -> &[Node] {
        self.0.get(short).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn definitions(&self, symbol: &str, kind: Option<NodeKind>) -> Vec<Node> {
        let mut found: Vec<Node> = self.matching_nodes(symbol, kind).cloned().collect();
        found.sort_by(|a, b| {
            (&a.file_path, a.start_line, &a.id).cmp(&(&b.file_path, b.start_line, &b.id))
        });
        found
    }
}

impl PlaceNames {
    pub(crate) fn read<'a>(
        store: &Store,
        symbols: impl IntoIterator<Item = &'a str>,
    ) -> anyhow::Result<Self> {
        Ok(Self(store.node_places_by_names(wanted_names(symbols))?))
    }

    fn matching_places<'a>(
        &'a self,
        symbol: &'a str,
        kind: Option<NodeKind>,
    ) -> impl Iterator<Item = &'a NodePlace> + 'a {
        let exact = self.0.get(symbol).into_iter().flatten();
        let qualified = last_segment(symbol)
            .into_iter()
            .flat_map(|last| self.0.get(last).into_iter().flatten())
            .filter(move |place| qualified_matches(symbol, &place.qualified_name));
        exact
            .chain(qualified)
            .filter(move |place| kind_matches(place.kind, kind))
    }
}

/// Stack-only distinct `(file_path, qualified_name, kind)` counter capped at 2
/// (resolution only distinguishes 0, 1, or >1 distinct places). Zero allocations.
#[derive(Default)]
struct PlaceCounter<'a> {
    first: Option<(&'a str, &'a str, NodeKind)>,
    multiple: bool,
}

impl<'a> PlaceCounter<'a> {
    fn observe_parts(&mut self, file_path: &'a str, qualified_name: &'a str, kind: NodeKind) {
        if self.multiple {
            return;
        }
        let place = (file_path, qualified_name, kind);
        match self.first {
            None => self.first = Some(place),
            Some(prev) if prev != place => self.multiple = true,
            Some(_) => {}
        }
    }

    fn count(&self) -> usize {
        if self.multiple {
            2
        } else {
            usize::from(self.first.is_some())
        }
    }
}

/// How many places `nodes` are (capped at 2): overloads share one.
fn places(nodes: &[Node]) -> usize {
    let mut counter = PlaceCounter::default();
    for node in nodes {
        counter.observe_parts(&node.file_path, &node.qualified_name, node.kind);
        if counter.multiple {
            break;
        }
    }
    counter.count()
}

pub(crate) fn resolve_term_status(names: &PlaceNames, symbol: &str) -> Status {
    resolve_name_status(names, symbol, None, None, true)
}

/// Zero-hydration term validation for `check_terms`: classifies `symbol` with
/// the exact same rules as `resolve_name(..., None, None, true)`, allocating
/// sorted `(file_path, start_line)` candidates only when the status is
/// [`Status::Ambiguous`].
pub(crate) fn resolve_term_check(
    names: &PlaceNames,
    symbol: &str,
) -> (Status, std::sync::Arc<[(String, i64)]>) {
    let status = resolve_term_status(names, symbol);
    if status != Status::Ambiguous {
        return (status, std::sync::Arc::default());
    }
    let has_non_test = names
        .matching_places(symbol, None)
        .any(|p| !is_test_file(&p.file_path));
    let mut candidates: Vec<(String, i64)> = names
        .matching_places(symbol, None)
        .filter(|p| !has_non_test || !is_test_file(&p.file_path))
        .map(|p| (p.file_path.clone(), p.start_line))
        .collect();
    candidates.sort_unstable();
    (Status::Ambiguous, candidates.into())
}

/// Zero-hydration status-only equivalent of [`resolve_name`]: evaluates
/// distinct definition places in a single pass over lightweight [`NodePlace`]
/// projections without reading signatures/docstrings, parsing JSON arrays, or
/// cloning/sorting candidate nodes, short-circuiting as soon as ambiguity is
/// established.
fn resolve_name_status(
    names: &PlaceNames,
    symbol: &str,
    file: Option<&str>,
    kind: Option<NodeKind>,
    skip_tests: bool,
) -> Status {
    let file = file.map(index_path);
    let mut here = PlaceCounter::default();
    let mut non_test = PlaceCounter::default();
    let mut all = PlaceCounter::default();
    for place in names.matching_places(symbol, kind) {
        if let Some(target_file) = file.as_deref() {
            if place.file_path == target_file {
                here.observe_parts(&place.file_path, &place.qualified_name, place.kind);
                if here.multiple {
                    return Status::Ambiguous;
                }
            }
            // Once a definition exists in the declared file, other files can
            // never affect the outcome (`Ok` vs `Ambiguous`).
            if here.first.is_some() {
                continue;
            }
        }
        if skip_tests {
            if !non_test.multiple && !is_test_file(&place.file_path) {
                non_test.observe_parts(&place.file_path, &place.qualified_name, place.kind);
                if file.is_none() && non_test.multiple {
                    return Status::Ambiguous;
                }
            }
            if non_test.first.is_none() {
                all.observe_parts(&place.file_path, &place.qualified_name, place.kind);
            }
        } else {
            all.observe_parts(&place.file_path, &place.qualified_name, place.kind);
            if file.is_none() && all.multiple {
                return Status::Ambiguous;
            }
        }
    }
    if here.first.is_some() {
        return Status::Ok;
    }
    let effective = if skip_tests && non_test.first.is_some() {
        non_test.count()
    } else {
        all.count()
    };
    match effective {
        0 => Status::Missing,
        1 if file.is_some() => Status::Moved,
        1 => Status::Ok,
        _ => Status::Ambiguous,
    }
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

fn resolve_file_status(
    project_root: &Path,
    file: Option<&str>,
    existing_files: Option<&mut HashMap<String, bool>>,
) -> Status {
    let there = file.is_some_and(|declared| {
        let normalized = index_path(declared);
        match existing_files {
            Some(cache) => *cache
                .entry(normalized)
                .or_insert_with_key(|path| project_regular_file_exists(project_root, path)),
            None => project_regular_file_exists(project_root, &normalized),
        }
    });
    if there { Status::Ok } else { Status::Missing }
}

fn resolve_read_with_cache(
    names: &Names,
    project_root: &Path,
    step: &Step,
    existing_files: Option<&mut HashMap<String, bool>>,
) -> Resolution {
    let Some(symbol) = step.symbol.as_deref() else {
        return Resolution {
            status: resolve_file_status(project_root, step.file.as_deref(), existing_files),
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

pub(crate) fn resolve_status_with_cache(
    names: &PlaceNames,
    project_root: &Path,
    step: &Step,
    existing_files: Option<&mut HashMap<String, bool>>,
) -> Status {
    let Some(symbol) = step.symbol.as_deref() else {
        return resolve_file_status(project_root, step.file.as_deref(), existing_files);
    };
    resolve_name_status(
        names,
        symbol,
        step.file.as_deref(),
        step.kind,
        step.role != "test",
    )
}

/// [`resolve_step`] against names already read.
pub(crate) fn resolve_read(names: &Names, project_root: &Path, step: &Step) -> Resolution {
    resolve_read_with_cache(names, project_root, step, None)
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

/// Resolve every step of every flow in `flows` using a single batched
/// [`Names::read`] call (chunked by `SQLITE_PARAM_CHUNK_SIZE`) instead of one
/// SQL round-trip per flow. Returns resolutions in the same order as `flows`.
pub fn resolve_flows_batch(
    store: &Store,
    project_root: &Path,
    flows: &[&Flow],
) -> anyhow::Result<Vec<Vec<Resolution>>> {
    if flows.is_empty() {
        return Ok(Vec::new());
    }
    let names = Names::read(
        store,
        flows
            .iter()
            .flat_map(|flow| flow.steps.iter())
            .filter_map(|step| step.symbol.as_deref()),
    )?;
    let mut existing_files = HashMap::new();
    Ok(flows
        .iter()
        .map(|flow| {
            flow.steps
                .iter()
                .map(|step| {
                    resolve_read_with_cache(&names, project_root, step, Some(&mut existing_files))
                })
                .collect()
        })
        .collect())
}

/// Status-only batch resolution for callers that only need step [`Status`]
/// summaries (list/check text views). Uses one 4-column projection query
/// ([`Store::node_places_by_names`]) and zero `Node` hydration/clones.
pub fn resolve_flows_status_batch(
    store: &Store,
    project_root: &Path,
    flows: &[&Flow],
) -> anyhow::Result<Vec<Vec<Status>>> {
    if flows.is_empty() {
        return Ok(Vec::new());
    }
    let names = PlaceNames::read(
        store,
        flows
            .iter()
            .flat_map(|flow| flow.steps.iter())
            .filter_map(|step| step.symbol.as_deref()),
    )?;
    let mut existing_files = HashMap::new();
    Ok(flows
        .iter()
        .map(|flow| {
            flow.steps
                .iter()
                .map(|step| {
                    resolve_status_with_cache(&names, project_root, step, Some(&mut existing_files))
                })
                .collect()
        })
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

/// Zero-SQL pre-check: whether any step in `flows` could match any node in
/// `nodes`. Lets batch renderers skip reserving `### Business flows` headroom
/// when none of the target nodes can belong to a declared flow.
pub(crate) fn any_step_may_match(flows: &Flows, nodes: &[Node]) -> bool {
    !nodes.is_empty()
        && flows.flows.iter().any(|flow| {
            flow.steps
                .iter()
                .any(|step| nodes.iter().any(|node| may_be(step, node)))
        })
}

/// The flows `asked` names (see [`Flows::asked_about`]), then those holding
/// any of `nodes`, which come most relevant first. A step that is ambiguous or
/// missing holds nothing.
pub fn mentions<'a>(
    store: &Store,
    project_root: &Path,
    flows: &'a Flows,
    nodes: &[&Node],
    asked: &[Asked<'a>],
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
        let named = asked.iter().position(|named| named.flow.id == flow.id);
        let rank = match (named, held.first()) {
            (Some(order), _) => (false, order),
            (None, Some(&(first, _))) => (true, first),
            (None, None) => continue,
        };
        let mention = Mention {
            flow,
            steps: held.into_iter().map(|(_, number)| number).collect(),
            phrase: named.map(|order| asked[order].phrase),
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

/// How to open a flow. A daemon renders answers for sessions whose tool lists it
/// cannot see, so the hint holds whether or not `rem_graph_flow` is listed.
const OPEN_FLOW: &str =
    "`rem_graph_flow` with `id` if that tool is listed, else CLI `rem-graph flows show <id>`.";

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
    lines.push(format!("Whole flow: {OPEN_FLOW}"));
    Some(lines.join("\n"))
}

/// Which of the flows a question names are worth opening the answer with.
pub fn headed<'q, 'a>(asked: &'q [Asked<'a>]) -> impl Iterator<Item = &'q Asked<'a>> {
    asked
        .iter()
        .filter(|asked| asked.words >= HEADED_MIN_WORDS)
        .take(HEADED_FLOWS)
}

/// The block an answer opens with when its question names a flow: what is
/// already there, step by step, so that it is reused rather than written again.
/// It takes about `room` characters, the flows sharing them; a flow over its
/// share loses its `via` and `note` first, then its last steps. A `stale` file
/// is named without the line it may no longer be on.
pub fn head_block(
    named: &[(Asked<'_>, Vec<Resolution>)],
    room: usize,
    stale: &dyn Fn(&str) -> bool,
) -> Option<String> {
    if named.is_empty() {
        return None;
    }
    let mut lines = vec![
        NAMED_HEADING.to_string(),
        "Declared as part of this project. Check what their steps already do and extend them \
         before writing something new."
            .to_string(),
    ];
    let foot = format!("Signatures: {OPEN_FLOW}");
    // Prefer actual steps to boilerplate in a small Explore opening.
    let compact = room.saturating_sub(cost(&lines) + foot.len()) < 200 * named.len();
    if compact {
        lines.truncate(1);
    }
    let mut left = room.saturating_sub(cost(&lines) + if compact { 0 } else { foot.len() });
    for (left_to_show, (asked, resolutions)) in (1..=named.len()).rev().zip(named) {
        let block = flow_lines(
            asked.flow,
            Some(asked.phrase),
            resolutions,
            left / left_to_show,
            stale,
        );
        left = left.saturating_sub(cost(&block));
        lines.extend(block);
    }
    if !compact {
        lines.push(foot);
    }
    (cost(&lines) <= room + 1).then(|| lines.join("\n"))
}

/// What lines add to a joined answer.
fn cost(lines: &[String]) -> usize {
    lines.iter().map(|line| line.len() + 1).sum()
}

/// A declared text on one line.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn ranked_outline(
    flow: &Flow,
    resolutions: &[Resolution],
    room: usize,
    stale: &dyn Fn(&str) -> bool,
) -> Option<String> {
    let lines = flow_lines(
        flow,
        None,
        resolutions,
        room.saturating_sub(NAMED_HEADING.len() + 1),
        stale,
    );
    (NAMED_HEADING.len() + cost(&lines) <= room)
        .then(|| format!("{NAMED_HEADING}\n{}", lines.join("\n")))
}

pub(crate) fn ranked_candidates(
    scored: &[ScoredFlow<'_>],
    room: usize,
    shown: &mut Vec<String>,
) -> Option<String> {
    let mut text = String::from("### Possible business flows");
    for hit in scored.iter().take(SHOWN_FLOWS) {
        let flow = hit.flow;
        let line = format!(
            "\n- `{}` {}: {} steps",
            flow.id,
            normalize_ws_truncated_bounded(&flow.title, 64, 80),
            flow.steps.len()
        );
        if text.len() + line.len() > room {
            break;
        }
        text.push_str(&line);
        shown.push(flow.id.clone());
    }
    (!shown.is_empty()).then_some(text)
}

fn flow_lines(
    flow: &Flow,
    phrase: Option<&str>,
    resolutions: &[Resolution],
    share: usize,
    stale: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let title = normalize_ws_truncated_bounded(&flow.title, 64, 80.min(share / 4));
    let mut label = format!("`{}` {title}", flow.id);
    if let Some(phrase) = phrase {
        let phrase = normalize_ws_truncated_bounded(phrase, 64, 80.min(share / 4));
        label.push_str(&format!(" (matched \"{phrase}\")"));
    }
    let mut head = vec![String::new(), label];
    let steps = |detail: bool| -> Vec<String> {
        (1..)
            .zip(flow.steps.iter().zip(resolutions))
            .map(|(number, (step, resolution))| {
                let place = match (resolution.status, resolution.nodes.first()) {
                    // No line numbers: more than one could be stale.
                    (Status::Ambiguous, _) => {
                        format!("ambiguous, {} definitions", resolution.nodes.len())
                    }
                    (_, Some(node)) if stale(&node.file_path) => {
                        format!("{} (edited since the last sync)", node.file_path)
                    }
                    _ => whereabouts(step, resolution),
                };
                let mut line = format!("{number}. [{}] {} — {place}", step.role, step_name(step));
                if detail {
                    for (label, text) in [("via", &step.via), ("note", &step.note)] {
                        if let Some(text) = text {
                            line.push_str(&format!("; {label}: {}", one_line(text)));
                        }
                    }
                }
                line
            })
            .collect()
    };
    let room = share.saturating_sub(cost(&head));
    let mut shown = steps(true);
    if cost(&shown) > room {
        shown = steps(false);
    }
    if cost(&shown) > room {
        let tail = |more: usize| format!("… {more} more steps in `{}`", flow.id);
        let mut used = tail(shown.len()).len() + 1;
        let kept = shown
            .iter()
            .take_while(|line| {
                used += line.len() + 1;
                used <= room
            })
            .count();
        let more = shown.len() - kept;
        shown.truncate(kept);
        shown.push(tail(more));
    }
    let spare = room.saturating_sub(cost(&shown) + 1);
    let description = normalize_ws_truncated_bounded(&flow.description, 80, spare.min(96));
    if !description.is_empty() {
        head.push(description);
    }
    head.extend(shown);
    head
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

fn format_status_summary(statuses: impl IntoIterator<Item = Status>) -> String {
    use std::fmt::Write as _;

    let mut total = 0usize;
    let mut missing = 0usize;
    let mut ambiguous = 0usize;
    let mut moved = 0usize;
    for status in statuses {
        total += 1;
        match status {
            Status::Ok => {}
            Status::Missing => missing += 1,
            Status::Ambiguous => ambiguous += 1,
            Status::Moved => moved += 1,
        }
    }
    let mut out = String::with_capacity(24);
    let _ = write!(out, "{total} steps");
    let mut any_issue = false;
    for (count, label) in [
        (missing, Status::Missing.as_str()),
        (ambiguous, Status::Ambiguous.as_str()),
        (moved, Status::Moved.as_str()),
    ] {
        if count > 0 {
            let _ = write!(out, ", {count} {label}");
            any_issue = true;
        }
    }
    if !any_issue {
        out.push_str(", ok");
    }
    out
}

/// `3 steps, ok`, or what is wrong with them.
pub fn summary_statuses(statuses: &[Status]) -> String {
    format_status_summary(statuses.iter().copied())
}

/// `3 steps, ok`, or what is wrong with them.
pub fn summary(resolutions: &[Resolution]) -> String {
    format_status_summary(resolutions.iter().map(|r| r.status))
}

/// What [`render`] shows, as data.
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

/// How much of a flow [`render`] prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// Every step with its place, signature, `via` and `note`.
    Full,
    /// [`View::Full`], saying which parts are declared and which are indexed.
    Sources,
    /// The flow's shape: every step's place and state, and its `via`.
    Outline,
}

/// One flow, step by step. `calls` are pairs of step numbers the index saw
/// calling each other.
pub fn render(
    flow: &Flow,
    resolutions: &[Resolution],
    view: View,
    calls: &[(usize, usize)],
) -> String {
    let mut lines = vec![
        format!("## Flow: {} — {}", flow.id, flow.title),
        String::new(),
        flow.description.clone(),
        String::new(),
    ];
    if view == View::Sources {
        lines.push("Declared: step order, role, symbol, file, via and note. Symbol locations and signatures: index.".into());
    } else if view == View::Outline {
        lines.push("Declared order, not call edges. Symbol locations: index.".into());
    }
    for (number, (step, resolution)) in (1..).zip(flow.steps.iter().zip(resolutions)) {
        lines.push(format!(
            "{number}. [{}] {} — {}",
            step.role,
            step_name(step),
            whereabouts(step, resolution)
        ));
        if view == View::Sources
            && let Some(file) = &step.file
        {
            lines.push(format!("   declared file: {file}"));
            if step.symbol.is_none() {
                lines.push(format!("   filesystem: {}", resolution.status.as_str()));
            }
        }
        let one_place = matches!(resolution.status, Status::Ok | Status::Moved);
        let signature = resolution
            .nodes
            .first()
            .and_then(|n| n.signature.as_deref());
        if let Some(signature) = signature.filter(|_| one_place && view != View::Outline) {
            // A signature written over several lines keeps its indentation.
            let signature: Vec<&str> = signature.split_whitespace().collect();
            lines.push(format!("   `{}`", signature.join(" ")));
        }
        if let Some(via) = &step.via {
            lines.push(format!("   via: {via}"));
        }
        if let Some(note) = step.note.as_ref().filter(|_| view != View::Outline) {
            lines.push(format!("   note: {note}"));
        }
    }
    if !flow.related.is_empty() {
        lines.push(String::new());
        lines.push(format!("Related flows: {}", flow.related.join(", ")));
    }
    for (from, to) in calls {
        lines.push(format!("Observed calls (index): {from} -> {to}"));
    }
    if view == View::Outline {
        lines.push(String::new());
        lines.push(format!(
            "Outline: notes, signatures and source details are left out. Read the whole flow \
             before changing it: `rem_graph_flow` with `id` and no `detail` if that tool is \
             listed, else CLI `rem-graph flows show {}`.",
            flow.id
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rem_graph_core::types::{Language, NodeKind};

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

        let flow = Flow::new(
            "save".to_string(),
            "Save".to_string(),
            "Saves.".to_string(),
            Vec::new(),
            Vec::new(),
            vec![
                step("storage", Some("save"), None),
                step("ui", Some("Button"), Some("src/old.tsx")),
            ],
        );
        let resolutions = resolve_flow(&store, &root, &flow).unwrap();
        let text = render(&flow, &resolutions, View::Full, &[]);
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
        let flow = |id: &str, steps: Vec<Step>| {
            Flow::new(
                id.to_string(),
                id.to_uppercase(),
                String::new(),
                Vec::new(),
                Vec::new(),
                steps,
            )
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
        let asked = [Asked {
            flow: &flows.flows[0],
            phrase: "lưu",
            words: 1,
        }];
        let named = mentions(&store, &root, &flows, &[&send], &asked).unwrap();
        assert_eq!(named[0].flow.id, "a");
        let text = section(&named).unwrap();
        assert!(
            text.contains("- `a` A — 1 steps; matches \"lưu\""),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn each_view_prints_its_own_parts_of_a_flow() {
        let mut first = step("logic", Some("run"), Some("src/old.ts"));
        first.via = Some("run.started".to_string());
        first.note = Some("Extend here.".to_string());
        let flow = Flow::new(
            "run".to_string(),
            "Run".to_string(),
            "Runs.".to_string(),
            Vec::new(),
            vec!["stop".to_string()],
            vec![first, step("job", None, Some("jobs.yml"))],
        );
        let mut found = node("run", "src/a.ts", 7, NodeKind::Function);
        found.signature = Some("(id: string,\n    at: Date): void".to_string());
        let resolutions = [
            Resolution {
                status: Status::Moved,
                nodes: vec![found],
            },
            Resolution {
                status: Status::Missing,
                nodes: Vec::new(),
            },
        ];
        let view = |view| render(&flow, &resolutions, view, &[(1, 2)]);
        let head = "## Flow: run — Run\n\nRuns.\n\n";
        let moved = "1. [logic] run — src/a.ts:7 (moved; declared in src/old.ts)\n";
        let signature = "   `(id: string, at: Date): void`\n";
        let tail = "\n\nRelated flows: stop\nObserved calls (index): 1 -> 2";

        assert_eq!(
            view(View::Full),
            format!(
                "{head}{moved}{signature}   via: run.started\n   note: Extend here.\n\
                 2. [job] jobs.yml — missing{tail}"
            )
        );
        assert_eq!(
            view(View::Sources),
            format!(
                "{head}Declared: step order, role, symbol, file, via and note. Symbol \
                 locations and signatures: index.\n{moved}   declared file: src/old.ts\n\
                 {signature}   via: run.started\n   note: Extend here.\n\
                 2. [job] jobs.yml — missing\n   declared file: jobs.yml\n   \
                 filesystem: missing{tail}"
            )
        );
        assert_eq!(
            view(View::Outline),
            format!(
                "{head}Declared order, not call edges. Symbol locations: index.\n\
                 {moved}   via: run.started\n2. [job] jobs.yml — missing{tail}\n\n\
                 Outline: notes, signatures and source details are left out. Read the whole \
                 flow before changing it: `rem_graph_flow` with `id` and no `detail` if that \
                 tool is listed, else CLI `rem-graph flows show run`."
            )
        );
    }

    #[test]
    fn a_named_flow_opens_the_answer_within_its_room() {
        let flow = |id: &str, steps: usize| {
            Flow::new(
                id.to_string(),
                id.to_uppercase(),
                "Does\n  a thing.".to_string(),
                Vec::new(),
                Vec::new(),
                (1..=steps)
                    .map(|n| {
                        let mut step = step("logic", Some(&format!("run{n}")), None);
                        step.note = Some("Extend here.".to_string());
                        step
                    })
                    .collect(),
            )
        };
        let found = |n: usize, file: &str| Resolution {
            status: Status::Ok,
            nodes: vec![node(&format!("run{n}"), file, 7, NodeKind::Function)],
        };
        let (a, b, c) = (flow("a", 2), flow("b", 40), flow("c", 1));
        let asked = |flow, words| Asked {
            flow,
            phrase: "two words",
            words,
        };

        // One word never opens an answer, and at most two flows do.
        let all = [asked(&a, 2), asked(&b, 2), asked(&c, 2), asked(&c, 1)];
        let ids: Vec<&str> = headed(&all).map(|a| a.flow.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(headed(&[asked(&c, 1)]).count(), 0);
        assert!(head_block(&[], 4000, &|_| false).is_none());

        let resolved = vec![
            found(1, "src/a.ts"),
            Resolution {
                status: Status::Missing,
                nodes: Vec::new(),
            },
        ];
        let text = head_block(&[(asked(&a, 2), resolved.clone())], 4000, &|_| false).unwrap();
        assert!(
            text.contains("`a` A (matched \"two words\")\nDoes a thing.\n"),
            "{text}"
        );
        assert!(
            text.contains("1. [logic] run1 — src/a.ts:7; note: Extend here."),
            "{text}"
        );
        assert!(text.contains("2. [logic] run2 — missing"), "{text}");
        // A file edited since its sync keeps its name and loses its line.
        let text = head_block(&[(asked(&a, 2), resolved)], 4000, &|f| f == "src/a.ts").unwrap();
        assert!(
            text.contains("run1 — src/a.ts (edited since the last sync)"),
            "{text}"
        );
        assert!(!text.contains("src/a.ts:7"), "{text}");

        // Over its room a flow drops notes, then its last steps, and says so.
        let long: Vec<Resolution> = (1..=40).map(|n| found(n, "src/b.ts")).collect();
        let text = head_block(&[(asked(&b, 2), long.clone())], 2100, &|_| false).unwrap();
        assert!(
            !text.contains("note:") && text.contains("40. [logic]"),
            "{text}"
        );
        let text = head_block(&[(asked(&b, 2), long.clone())], 800, &|_| false).unwrap();
        assert!(text.len() <= 800, "{} {text}", text.len());
        assert!(
            text.contains("1. [logic] run1 —") && text.contains("more steps in `b`"),
            "{text}"
        );
        // A short flow leaves what it does not use to the next.
        let two = [
            (
                asked(&a, 2),
                vec![found(1, "src/a.ts"), found(2, "src/a.ts")],
            ),
            (asked(&b, 2), long),
        ];
        let text = head_block(&two, 3000, &|_| false).unwrap();
        assert!(text.len() <= 3000, "{}", text.len());
        assert!(text.contains("run1 — src/a.ts:7; note:"), "{text}");
        assert!(text.contains("40. [logic] run40"), "{text}");
    }

    #[test]
    fn resolve_flows_batch_matches_single_flow_resolution_across_mixed_steps() {
        let root = std::env::temp_dir().join(format!(
            "cg-flow-batch-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/cfg.yaml"), "ok: true\n").unwrap();
        let mut store = Store::open(&root.join("index.db")).unwrap();
        store
            .upsert_nodes(&[
                node("Repo::save", "src/repo.ts", 1, NodeKind::Method),
                // Overload in the same file/qualified_name/kind shares one place.
                node("Repo::save", "src/repo.ts", 9, NodeKind::Method),
                node("Draft::save", "src/draft.ts", 1, NodeKind::Method),
                // Same-file ambiguity: two distinct qualified names with the same short name.
                node("Alpha::dup", "src/dup.ts", 1, NodeKind::Method),
                node("Beta::dup", "src/dup.ts", 5, NodeKind::Method),
                // Non-test + test definitions to verify `skip_tests` parity.
                node("Svc::run", "src/svc.ts", 1, NodeKind::Method),
                node("Svc::run", "src/svc.spec.ts", 1, NodeKind::Method),
                // Test-only definition falls back when no non-test definition exists.
                node("Spec::onlyTest", "src/only.spec.ts", 1, NodeKind::Method),
                node("Mailer::send", "src/mail.ts", 5, NodeKind::Method),
                // Pinned-file disambiguation: >=2 definitions in other files appear
                // BEFORE the declared file; neither `skip_tests=true` nor `skip_tests=false`
                // may early-return Ambiguous before inspecting the pinned file.
                node("OtherA::pinned", "src/a_other.ts", 1, NodeKind::Method),
                node("OtherB::pinned", "src/b_other.ts", 1, NodeKind::Method),
                node("Target::pinned", "src/z_target.ts", 1, NodeKind::Method),
            ])
            .unwrap();

        let f1 = Flow::new(
            "first".to_string(),
            "First".to_string(),
            String::new(),
            Vec::new(),
            Vec::new(),
            vec![
                step("storage", Some("Repo.save"), None),
                step("logic", Some("dup"), Some("src/dup.ts")),
                step("logic", Some("run"), None),
                step("test", Some("run"), None),
                step("logic", Some("onlyTest"), None),
                step("logic", Some("pinned"), Some("src/z_target.ts")),
                step("test", Some("pinned"), Some("src/z_target.ts")),
                step("config", None, Some("src/cfg.yaml")),
                step("config", None, Some("src/missing.yaml")),
            ],
        );
        let f2 = Flow::new(
            "second".to_string(),
            "Second".to_string(),
            String::new(),
            Vec::new(),
            Vec::new(),
            vec![
                step("storage", Some("save"), None),
                step("event", Some("Mailer.send"), Some("src/old.ts")),
                step("config", None, Some("./src/cfg.yaml")),
            ],
        );

        assert!(resolve_flows_batch(&store, &root, &[]).unwrap().is_empty());
        assert!(
            resolve_flows_status_batch(&store, &root, &[])
                .unwrap()
                .is_empty()
        );

        let batched = resolve_flows_batch(&store, &root, &[&f1, &f2]).unwrap();
        let statuses = resolve_flows_status_batch(&store, &root, &[&f1, &f2]).unwrap();
        assert_eq!(batched.len(), 2);
        assert_eq!(statuses.len(), 2);
        assert_eq!(
            statuses[0][5],
            Status::Ok,
            "pinned logic step must not early-return Ambiguous"
        );
        assert_eq!(
            statuses[0][6],
            Status::Ok,
            "pinned test step must not early-return Ambiguous"
        );
        for ((flow, batch_res), status_res) in [&f1, &f2].into_iter().zip(&batched).zip(&statuses) {
            let single = resolve_flow(&store, &root, flow).unwrap();
            assert_eq!(batch_res.len(), single.len());
            assert_eq!(status_res.len(), single.len());
            assert_eq!(summary_statuses(status_res), summary(&single));
            for ((b, s), &st) in batch_res.iter().zip(&single).zip(status_res) {
                assert_eq!(b.status, s.status);
                assert_eq!(st, s.status);
                let b_ids: Vec<&str> = b.nodes.iter().map(|n| n.id.as_str()).collect();
                let s_ids: Vec<&str> = s.nodes.iter().map(|n| n.id.as_str()).collect();
                assert_eq!(b_ids, s_ids);
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
