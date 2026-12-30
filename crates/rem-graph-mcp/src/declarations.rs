//! Whether what a project declares, its terms table and its flows, still names
//! code the index defines. Both are read on every call, so they are checked
//! when read and nothing is stored in the index.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use rem_graph_core::config::Config;
use rem_graph_core::flows::Flows;
use rem_graph_core::terms::Terms;
use rem_graph_core::types::Node;
use rem_graph_store::Store;
use serde_json::{Value, json};

use crate::flows::{
    Names, PlaceNames, Resolution, Status, resolve_name, resolve_read, resolve_term_status,
    segments_from_end,
};

/// A name of a phrase, looked up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermName<'t> {
    pub phrase: &'t str,
    pub name: &'t str,
    pub status: Status,
    pub candidates: Arc<[(String, i64)]>,
}

/// A term's name carries no file, kind or role: the real definition wins over a
/// test's stand-in.
fn resolve_term(names: &Names, name: &str) -> Resolution {
    resolve_name(names, name, None, None, true)
}

/// Each distinct name, in order, with what it stands for in the index, along
/// with the batched [`Names`] lookup so downstream callers (`related`) reuse
/// the same rows without issuing redundant SQL queries.
pub(crate) fn resolve_terms<'t>(
    store: &Store,
    names: impl IntoIterator<Item = &'t str>,
) -> anyhow::Result<(Names, Vec<(&'t str, Resolution)>)> {
    let mut seen = HashSet::new();
    let wanted: Vec<&str> = names
        .into_iter()
        .filter(|name| seen.insert(*name))
        .collect();
    if wanted.is_empty() {
        return Ok((Names::read(store, std::iter::empty())?, Vec::new()));
    }
    let read = Names::read(store, wanted.iter().copied())?;
    let resolved = wanted
        .into_iter()
        .map(|name| (name, resolve_term(&read, name)))
        .collect();
    Ok((read, resolved))
}

/// `(phrase, name)` for applied names the index does not define, using the
/// lightweight 4-column [`PlaceNames`] projection (no `Node` hydration or JSON
/// metadata parsing).
pub(crate) fn missing_terms<'t>(
    store: &Store,
    phrases: impl IntoIterator<Item = (&'t str, &'t [String])>,
) -> anyhow::Result<Vec<(&'t str, &'t str)>> {
    let pairs: Vec<(&str, &str)> = phrases
        .into_iter()
        .flat_map(|(phrase, names)| names.iter().map(move |name| (phrase, name.as_str())))
        .collect();
    if pairs.is_empty() {
        return Ok(Vec::new());
    }
    let places = PlaceNames::read(store, pairs.iter().map(|(_, name)| *name))?;
    let mut cache: HashMap<&str, bool> = HashMap::new();
    Ok(pairs
        .into_iter()
        .filter(|&(_, name)| {
            *cache
                .entry(name)
                .or_insert_with(|| resolve_term_status(&places, name) == Status::Missing)
        })
        .collect())
}

/// Resolve each relevant declared name once, then attach its phrases only to
/// returned node IDs. Other definitions still participate in disambiguation.
pub fn node_term_labels(
    store: &Store,
    terms: &Terms,
    nodes: &[Node],
) -> anyhow::Result<HashMap<String, BTreeSet<String>>> {
    if terms.entries().next().is_none() {
        return Ok(HashMap::new());
    }
    let short: HashSet<_> = nodes.iter().map(|n| n.name.as_str()).collect();
    // In reverse segment order, all nodes matching a qualified suffix form one
    // contiguous prefix range. Store each path once, not every possible suffix.
    let mut paths: Vec<Vec<_>> = nodes
        .iter()
        .map(|n| segments_from_end(&n.qualified_name).collect())
        .collect();
    paths.sort_unstable();
    let relevant = |name: &str| {
        if short.contains(name) {
            return true;
        }
        if !name.contains(['.', ':']) {
            return false;
        }
        let suffix: Vec<_> = segments_from_end(name).collect();
        let i = paths.partition_point(|path| path < &suffix);
        suffix.len() > 1 && paths.get(i).is_some_and(|path| path.starts_with(&suffix))
    };
    let mut phrases_by_name = BTreeMap::<&str, Vec<&str>>::new();
    for (phrase, names) in terms.entries() {
        for name in names {
            if relevant(name) {
                phrases_by_name.entry(name).or_default().push(phrase);
            }
        }
    }
    let mut labels = HashMap::<_, BTreeSet<_>>::new();
    if phrases_by_name.is_empty() {
        return Ok(labels);
    }
    let names = Names::read(store, phrases_by_name.keys().copied())?;
    let wanted: HashSet<_> = nodes.iter().map(|n| n.id.as_str()).collect();
    for (name, phrases) in phrases_by_name {
        let found = resolve_term(&names, name);
        if found.status == Status::Ok {
            for n in found
                .nodes
                .into_iter()
                .filter(|n| wanted.contains(n.id.as_str()))
            {
                labels
                    .entry(n.id)
                    .or_default()
                    .extend(phrases.iter().map(|s| (*s).to_owned()));
            }
        }
    }
    Ok(labels)
}

/// Every name of every phrase, in order.
pub fn check_terms<'t>(
    store: &Store,
    phrases: impl IntoIterator<Item = (&'t str, &'t [String])>,
) -> anyhow::Result<Vec<TermName<'t>>> {
    let pairs: Vec<(&str, &str)> = phrases
        .into_iter()
        .flat_map(|(phrase, names)| names.iter().map(move |name| (phrase, name.as_str())))
        .collect();
    let names = Names::read(store, pairs.iter().map(|(_, name)| *name))?;
    let mut by_name = HashMap::new();
    Ok(pairs
        .into_iter()
        .map(|(phrase, name)| {
            let (status, candidates) = by_name.entry(name).or_insert_with(|| {
                let found = resolve_term(&names, name);
                let candidates = if found.status == Status::Ambiguous {
                    found
                        .nodes
                        .into_iter()
                        .map(|n| (n.file_path, n.start_line))
                        .collect()
                } else {
                    Arc::default()
                };
                (found.status, candidates)
            });
            TermName {
                phrase,
                name,
                status: *status,
                candidates: Arc::clone(candidates),
            }
        })
        .collect())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TermsHealth {
    pub phrases: usize,
    pub clashes: usize,
    /// Distinct names the index does not define. An ambiguous name is fine:
    /// `search` and `explore` use every definition, `semantic` passes it over.
    pub missing: usize,
    pub unreadable: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FlowsHealth {
    pub count: usize,
    pub missing_steps: usize,
    pub ambiguous_steps: usize,
    /// Declarations, or the directory, that cannot be read.
    pub unreadable: usize,
}

/// The summary `status` and `sync` give; `None` for what a project does not
/// declare.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Health {
    pub terms: Option<TermsHealth>,
    pub flows: Option<FlowsHealth>,
}

fn counted(count: usize, one: &str) -> String {
    format!("{count} {one}{}", if count == 1 { "" } else { "s" })
}

/// Terms and flows loaded from disk before opening a read lease.
pub struct LoadedDeclarations {
    terms: anyhow::Result<Terms>,
    flows: anyhow::Result<Flows>,
}

/// Index name lookups captured under a short read lease for [`LoadedDeclarations`].
pub struct DeclarationNames(Names);

impl LoadedDeclarations {
    /// Load declaration YAML files from disk (zero DB / lease access).
    pub fn load(project_root: &Path, config: &Config, index_dir: &Path) -> Self {
        let terms = Terms::load(config.terms.as_ref(), project_root, index_dir);
        let flows = Flows::load(config.flows.as_ref(), project_root, index_dir, None);
        Self { terms, flows }
    }

    /// Look up every declared symbol name in `store` (runs 0 queries when
    /// neither terms nor flows declare any symbol).
    pub fn read_names(&self, store: &Store) -> anyhow::Result<DeclarationNames> {
        let term_names = self
            .terms
            .iter()
            .flat_map(Terms::entries)
            .flat_map(|(_, names)| names.iter().map(String::as_str));
        let step_names = self
            .flows
            .iter()
            .flat_map(|flows| &flows.flows)
            .flat_map(|flow| &flow.steps)
            .filter_map(|step| step.symbol.as_deref());
        Ok(DeclarationNames(Names::read(
            store,
            term_names.chain(step_names),
        )?))
    }

    /// Evaluate declaration health after releasing the read lease.
    pub fn health(&self, names: &DeclarationNames, project_root: &Path) -> Health {
        let names = &names.0;
        let terms = match &self.terms {
            Ok(terms) => {
                let phrases = terms.entries().count();
                let missing: BTreeSet<&str> = terms
                    .entries()
                    .flat_map(|(_, names)| names.iter().map(String::as_str))
                    .filter(|name| resolve_term(names, name).status == Status::Missing)
                    .collect();
                (phrases > 0 || terms.clashes > 0).then_some(TermsHealth {
                    phrases,
                    clashes: terms.clashes,
                    missing: missing.len(),
                    unreadable: false,
                })
            }
            Err(error) => {
                tracing::warn!("terms ignored: {error:#}");
                Some(TermsHealth {
                    unreadable: true,
                    ..TermsHealth::default()
                })
            }
        };
        let flows = match &self.flows {
            Ok(flows) => {
                let mut health = FlowsHealth {
                    count: flows.flows.len(),
                    unreadable: flows.problems.len(),
                    ..FlowsHealth::default()
                };
                for step in flows.flows.iter().flat_map(|flow| &flow.steps) {
                    match resolve_read(names, project_root, step).status {
                        Status::Missing => health.missing_steps += 1,
                        Status::Ambiguous => health.ambiguous_steps += 1,
                        Status::Ok | Status::Moved => {}
                    }
                }
                (health.count > 0 || health.unreadable > 0).then_some(health)
            }
            Err(error) => {
                tracing::warn!("flows ignored: {error:#}");
                Some(FlowsHealth {
                    unreadable: 1,
                    ..FlowsHealth::default()
                })
            }
        };
        Health { terms, flows }
    }
}

impl Health {
    /// Fails only when the index cannot be asked; a declaration that cannot be
    /// read is part of the answer.
    pub fn read(
        store: &Store,
        project_root: &Path,
        config: &Config,
        index_dir: &Path,
    ) -> anyhow::Result<Self> {
        let loaded = LoadedDeclarations::load(project_root, config, index_dir);
        let names = loaded.read_names(store)?;
        Ok(loaded.health(&names, project_root))
    }

    /// Whether something declared no longer works.
    pub fn is_broken(&self) -> bool {
        self.terms
            .is_some_and(|t| t.unreadable || t.missing > 0 || t.clashes > 0)
            || self
                .flows
                .is_some_and(|f| f.unreadable + f.missing_steps + f.ambiguous_steps > 0)
    }

    /// `(label, summary)`, one line for each thing declared.
    pub fn lines(&self) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        if let Some(terms) = self.terms {
            let mut text = if terms.unreadable {
                "the table cannot be read".to_string()
            } else {
                counted(terms.phrases, "phrase")
            };
            if terms.missing > 0 {
                text.push_str(&format!(", {} missing", counted(terms.missing, "name")));
            }
            if terms.clashes > 0 {
                text.push_str(&format!(
                    ", {}",
                    counted(terms.clashes, "conflicting group")
                ));
            }
            out.push(("Terms", text));
        }
        if let Some(flows) = self.flows {
            let mut text = flows.count.to_string();
            for (count, what, state) in [
                (flows.missing_steps, "step", "missing"),
                (flows.ambiguous_steps, "step", "ambiguous"),
                (flows.unreadable, "declaration", "unreadable"),
            ] {
                if count > 0 {
                    text.push_str(&format!(", {} {state}", counted(count, what)));
                }
            }
            out.push(("Flows", text));
        }
        out
    }

    /// The `terms` and `flows` fields of a JSON status.
    pub fn add_to(&self, status: &mut Value) {
        if let Some(terms) = self.terms {
            status["terms"] = json!({ "phrases": terms.phrases, "missing": terms.missing });
            if terms.clashes > 0 {
                status["terms"]["clashing_phrases"] = json!(terms.clashes);
            }
            if terms.unreadable {
                status["terms"]["unreadable"] = json!(true);
            }
        }
        if let Some(flows) = self.flows {
            status["flows"] = json!({
                "count": flows.count,
                "broken_steps": flows.missing_steps + flows.ambiguous_steps,
                "unreadable": flows.unreadable,
            });
        }
    }
}
