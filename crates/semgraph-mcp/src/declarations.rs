//! Whether what a project declares, its terms table and its flows, still names
//! code the index defines. Both are read on every call, so they are checked
//! when read and nothing is stored in the index.

use std::collections::BTreeSet;
use std::path::Path;

use semgraph_core::config::Config;
use semgraph_core::flows::Flows;
use semgraph_core::terms::Terms;
use semgraph_store::Store;
use serde_json::{Value, json};

use crate::flows::{Names, Status, resolve_name, resolve_read};

/// A name of a phrase, looked up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermName<'t> {
    pub phrase: &'t str,
    pub name: &'t str,
    pub status: Status,
}

/// A term's name carries no file, kind or role: the real definition wins over a
/// test's stand-in.
fn term_status(names: &Names, name: &str) -> Status {
    resolve_name(names, name, None, None, true).status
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
    Ok(pairs
        .into_iter()
        .map(|(phrase, name)| TermName {
            phrase,
            name,
            status: term_status(&names, name),
        })
        .collect())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TermsHealth {
    pub phrases: usize,
    pub clashes: usize,
    /// Distinct names the index does not define. An ambiguous name is fine: a
    /// term only adds words to a search.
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

impl Health {
    /// Fails only when the index cannot be asked; a declaration that cannot be
    /// read is part of the answer.
    pub fn read(
        store: &Store,
        project_root: &Path,
        config: &Config,
        index_dir: &Path,
    ) -> anyhow::Result<Self> {
        let terms = Terms::load(config.terms.as_ref(), project_root, index_dir);
        let flows = Flows::load(config.flows.as_ref(), project_root, index_dir, None);

        // One read of the index for every declared name.
        let term_names: Vec<&str> = terms
            .iter()
            .flat_map(Terms::entries)
            .flat_map(|(_, names)| names.iter().map(String::as_str))
            .collect();
        let step_names = flows
            .iter()
            .flat_map(|flows| &flows.flows)
            .flat_map(|flow| &flow.steps)
            .filter_map(|step| step.symbol.as_deref());
        let names = Names::read(store, term_names.iter().copied().chain(step_names))?;

        let terms = match &terms {
            Ok(terms) => {
                let phrases = terms.entries().count();
                let missing: BTreeSet<&str> = term_names
                    .iter()
                    .copied()
                    .filter(|name| term_status(&names, name) == Status::Missing)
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
        let flows = match &flows {
            Ok(flows) => {
                let mut health = FlowsHealth {
                    count: flows.flows.len(),
                    unreadable: flows.problems.len(),
                    ..FlowsHealth::default()
                };
                for step in flows.flows.iter().flat_map(|flow| &flow.steps) {
                    match resolve_read(&names, project_root, step).status {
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
        Ok(Self { terms, flows })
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
