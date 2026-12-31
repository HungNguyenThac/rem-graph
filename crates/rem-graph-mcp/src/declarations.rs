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
    Names, PlaceNames, Resolution, Status, resolve_name, resolve_status_with_cache,
    resolve_term_check, resolve_term_status, segments_from_end,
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

/// Every name of every phrase, in order. Uses the lightweight 5-column
/// [`PlaceNames`] projection so `terms check` never hydrates full `Node` rows
/// or parses JSON metadata arrays.
pub fn check_terms<'t>(
    store: &Store,
    phrases: impl IntoIterator<Item = (&'t str, &'t [String])>,
) -> anyhow::Result<Vec<TermName<'t>>> {
    let pairs: Vec<(&str, &str)> = phrases
        .into_iter()
        .flat_map(|(phrase, names)| names.iter().map(move |name| (phrase, name.as_str())))
        .collect();
    let names = PlaceNames::read(store, pairs.iter().map(|(_, name)| *name))?;
    let mut by_name = HashMap::new();
    Ok(pairs
        .into_iter()
        .map(|(phrase, name)| {
            let (status, candidates) = by_name
                .entry(name)
                .or_insert_with(|| resolve_term_check(&names, name));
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
    terms: anyhow::Result<Arc<Terms>>,
    flows: anyhow::Result<Flows>,
}

/// Index name lookups captured under a short read lease for [`LoadedDeclarations`],
/// using lightweight [`PlaceNames`] projections (zero full `Node` hydration).
pub struct DeclarationNames(PlaceNames);

impl LoadedDeclarations {
    /// Load declaration files from disk (zero DB / lease access).
    pub fn load(project_root: &Path, config: &Config, index_dir: &Path) -> Self {
        let terms = Terms::load_cached(config.terms.as_ref(), project_root, index_dir);
        let flows = Flows::load(config.flows.as_ref(), project_root, index_dir, None);
        Self { terms, flows }
    }

    /// Look up every declared symbol name in `store` (runs 0 queries when
    /// neither terms nor flows declare any symbol).
    pub fn read_names(&self, store: &Store) -> anyhow::Result<DeclarationNames> {
        let term_names = self
            .terms
            .iter()
            .flat_map(|terms| terms.entries())
            .flat_map(|(_, names)| names.iter().map(String::as_str));
        let step_names = self
            .flows
            .iter()
            .flat_map(|flows| &flows.flows)
            .flat_map(|flow| &flow.steps)
            .filter_map(|step| step.symbol.as_deref());
        Ok(DeclarationNames(PlaceNames::read(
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
                let mut seen: HashSet<&str> = HashSet::new();
                let missing = terms
                    .entries()
                    .flat_map(|(_, names)| names.iter().map(String::as_str))
                    .filter(|name| seen.insert(*name))
                    .filter(|name| resolve_term_status(names, name) == Status::Missing)
                    .count();
                (phrases > 0 || terms.clashes > 0).then_some(TermsHealth {
                    phrases,
                    clashes: terms.clashes,
                    missing,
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
                let mut existing_files = HashMap::new();
                for step in flows.flows.iter().flat_map(|flow| &flow.steps) {
                    match resolve_status_with_cache(
                        names,
                        project_root,
                        step,
                        Some(&mut existing_files),
                    ) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use rem_graph_core::types::{Language, NodeKind};

    fn make_node(name: &str, qualified: &str, file: &str, line: i64, kind: NodeKind) -> Node {
        Node {
            id: format!("{kind:?}:{file}:{name}:{line}"),
            kind,
            name: name.into(),
            qualified_name: qualified.into(),
            file_path: file.into(),
            language: Language::TypeScript,
            start_line: line,
            end_line: line + 5,
            start_column: 0,
            end_column: 0,
            signature: Some("fn()".into()),
            docstring: Some("doc".into()),
            is_exported: true,
            is_async: false,
            is_static: false,
            is_abstract: false,
            visibility: None,
            decorators: vec!["@Route".into()],
            type_parameters: vec!["T".into()],
            return_type: None,
            updated_at: 0,
        }
    }

    #[test]
    fn check_terms_and_health_match_place_semantics_for_overloads_ambiguity_and_tests() {
        let dir = std::env::temp_dir().join(format!(
            "cg-decl-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let index_dir = dir.join(".rem-graph");
        std::fs::create_dir_all(&index_dir).unwrap();
        let mut store = Store::open(&index_dir.join("rem-graph.db")).unwrap();

        // Overloads in one file share (file_path, qualified_name, kind) -> Ok.
        store
            .upsert_nodes(&[
                make_node(
                    "resolvePreview",
                    "AuthoringScriptService.resolvePreview",
                    "src/script.ts",
                    10,
                    NodeKind::Method,
                ),
                make_node(
                    "resolvePreview",
                    "AuthoringScriptService.resolvePreview",
                    "src/script.ts",
                    12,
                    NodeKind::Method,
                ),
                // Ambiguous across two production files (inserted out of order to verify sorting).
                make_node(
                    "log",
                    "AuditService.log",
                    "apps/b/audit.ts",
                    40,
                    NodeKind::Method,
                ),
                make_node(
                    "log",
                    "AuditService.log",
                    "apps/a/audit.ts",
                    20,
                    NodeKind::Method,
                ),
                // Test shadow must not make a unique production definition ambiguous.
                make_node(
                    "log",
                    "AuditService.log",
                    "apps/a/audit.spec.ts",
                    99,
                    NodeKind::Method,
                ),
                make_node(
                    "onlyInTest",
                    "TestHelper.onlyInTest",
                    "tests/helper.spec.ts",
                    5,
                    NodeKind::Function,
                ),
            ])
            .unwrap();

        let table = r#"{
          "terms": {
            "lesson script": "AuthoringScriptService.resolvePreview",
            "audit log": "AuditService.log",
            "audit logging": "AuditService.log",
            "test helper": "TestHelper.onlyInTest",
            "gone a": "MissingSymbol",
            "gone b": "MissingSymbol"
          }
        }"#;
        std::fs::write(index_dir.join("terms.json"), table).unwrap();

        let terms = Terms::load(None, &dir, &index_dir).unwrap();
        let checked = check_terms(&store, terms.entries()).unwrap();
        let by_phrase: HashMap<&str, &TermName<'_>> =
            checked.iter().map(|t| (t.phrase, t)).collect();

        assert_eq!(by_phrase["lesson script"].status, Status::Ok);
        assert!(by_phrase["lesson script"].candidates.is_empty());

        assert_eq!(by_phrase["audit log"].status, Status::Ambiguous);
        assert_eq!(
            by_phrase["audit log"].candidates.as_ref(),
            &[
                ("apps/a/audit.ts".to_string(), 20),
                ("apps/b/audit.ts".to_string(), 40),
            ],
            "test file excluded and production candidates sorted by (file_path, start_line)"
        );

        assert_eq!(by_phrase["test helper"].status, Status::Ok);
        assert_eq!(by_phrase["gone a"].status, Status::Missing);

        let health = Health::read(&store, &dir, &Config::default(), &index_dir).unwrap();
        let th = health.terms.expect("terms health present");
        assert_eq!(th.phrases, 6);
        assert_eq!(
            th.missing, 1,
            "duplicate missing symbol across two phrases counted once"
        );
        assert_eq!(th.clashes, 0);
        assert!(!th.unreadable);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
