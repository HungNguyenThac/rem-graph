//! The module-surface rows of a project's JavaScript-family files
//! ([`semgraph_resolve::module_surface`], W4a-F3).
//!
//! Other files' resolution reads a JS-family module's own text (its
//! re-exports, export aliases and lists, CommonJS default, sealed-ness,
//! component scripts, and what its importable declarations say), which no row
//! of the graph records and which is gone once the file changes on disk. Every full index and migration writes a row for each file
//! whose surface is not the default one, holding its digest, the specifiers it
//! forwards and what they resolved to, and the version marker, once the file
//! rows are stored and before resolution.
//!
//! A sync compares each changed file's row with its new surface. A file whose
//! digest moved, and every file added or removed, seeds an upward closure
//! over the barrels that forward it (by the targets their rows recorded, or by
//! what their sources resolve to now); every direct dependent of the closure
//! re-resolves whole, and the names the moved files declare are touched for
//! the name matcher. A module whose declarations only use a moved one joins
//! the closure when what it reaches can move, not when the other's
//! declaration facts alone did.
//!
//! When declaration facts alone moved, only the names they are reached by
//! did: those names, carried through renaming barrels and into the values
//! made from them, pick the dependents that re-resolve (those whose text
//! holds one) and are the names touched. An index without the marker was built before the rows
//! existed and may hold edges an older sync left stale: the sync reconciles
//! every JS-family file once and writes the marker last.

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::path::Path;

use anyhow::Result;
use semgraph_core::source_file::SourceText;
use semgraph_core::types::{Language, Node};
use semgraph_resolve::module_surface::{
    self, ModuleSurface, ROW_KEY_PREFIX, SurfaceRow, VERSION, VERSION_KEY, has_module_surface,
};
use semgraph_resolve::{ResolutionContext, StoreResolutionContext};
use semgraph_store::Store;

/// `source`'s surface, as an index computes it from the text it extracts and
/// the `nodes` that gave. An MPEG transport stream named `.ts` is no source
/// and has none.
pub fn surface_of(
    relative: &str,
    language: Language,
    source: &SourceText,
    nodes: &[Node],
) -> Option<ModuleSurface> {
    match source {
        SourceText::Text(text) => {
            module_surface::module_surface(relative, language, Some(text), nodes)
        }
        SourceText::Oversize(_) => module_surface::module_surface(relative, language, None, nodes),
        SourceText::MpegTransportStream => None,
    }
}

/// Write the rows of a full index's `surfaces` (by path) and the version
/// marker, resolving each surface's sources in the store as it stands. Call
/// once every file row is stored and before resolution starts.
pub fn write_index_rows(
    store: &Store,
    project_root: &Path,
    max_file_size: u64,
    surfaces: &[(String, ModuleSurface)],
) -> Result<()> {
    let context = StoreResolutionContext::new(store, project_root.to_string_lossy())
        .with_max_file_size(max_file_size);
    for (path, surface) in surfaces {
        let row = SurfaceRow::resolved(path, surface, &context);
        store.set_project_metadata(&module_surface::row_key(path), &row.encode())?;
    }
    store.set_project_metadata(VERSION_KEY, VERSION)?;
    Ok(())
}

/// Whether the index holds no trustworthy rows: it was built before them, or
/// by a build that wrote another row format.
pub(crate) fn needs_bootstrap(store: &Store) -> Result<bool> {
    Ok(store.get_project_metadata(VERSION_KEY)?.as_deref() != Some(VERSION))
}

/// Record that bootstrap finished: every row is current. Called last, once
/// the sync's resolution is persisted.
pub(crate) fn finish_bootstrap(store: &Store) -> Result<()> {
    store.set_project_metadata(VERSION_KEY, VERSION)?;
    Ok(())
}

/// What a file's row said before a change.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) enum OldRow {
    /// No row: the default surface.
    #[default]
    Default,
    Row(SurfaceRow),
    /// A row this build cannot read, which says nothing to trust.
    Unreadable,
}

impl OldRow {
    fn digest(&self) -> Option<&str> {
        match self {
            Self::Row(row) => Some(&row.digest),
            Self::Default | Self::Unreadable => None,
        }
    }

    fn targets(&self) -> &[String] {
        match self {
            Self::Row(row) => &row.targets,
            Self::Default | Self::Unreadable => &[],
        }
    }

    /// The per-name digests; `None` when they cannot tell who reads what.
    fn names(&self) -> Option<BTreeMap<String, String>> {
        match self {
            Self::Default => Some(BTreeMap::new()),
            Self::Row(row) => row.names.clone(),
            Self::Unreadable => None,
        }
    }

    fn use_targets(&self) -> &[String] {
        match self {
            Self::Row(row) => &row.use_targets,
            Self::Default | Self::Unreadable => &[],
        }
    }
}

/// `relative`'s row as the store holds it.
pub(crate) fn old_row(store: &Store, relative: &str) -> Result<OldRow> {
    Ok(
        match store.get_project_metadata(&module_surface::row_key(relative))? {
            None => OldRow::Default,
            Some(value) => SurfaceRow::decode(&value).map_or(OldRow::Unreadable, OldRow::Row),
        },
    )
}

/// What a sync recorded of one changed JS-family file.
#[derive(Debug, Default)]
pub(crate) struct SurfaceChange {
    pub(crate) old: OldRow,
    /// Its surface after the change; `None` for the default one, or when the
    /// file was removed.
    pub(crate) new: Option<ModuleSurface>,
    pub(crate) added: bool,
    pub(crate) removed: bool,
    /// The files with an edge into it before the change (gone with its nodes
    /// by the time the closure is read).
    pub(crate) importers: BTreeSet<String>,
    /// The names of its nodes before and after the change.
    pub(crate) names: BTreeSet<String>,
}

impl SurfaceChange {
    /// Note the nodes it held before or holds after the change.
    pub(crate) fn note_nodes<'a>(&mut self, nodes: impl IntoIterator<Item = &'a Node>) {
        self.names
            .extend(nodes.into_iter().map(|node| node.name.clone()));
    }

    /// Whether its surface moved, or it came or went.
    fn seeds(&self) -> bool {
        self.added
            || self.removed
            || self.old == OldRow::Unreadable
            || self.old.digest() != self.new.as_ref().map(|surface| surface.digest.as_str())
    }

    /// Whether nothing but its declaration facts moved: it still reaches the
    /// same modules, under the same names.
    fn declarations_only(&self) -> bool {
        let before = match &self.old {
            OldRow::Default => module_surface::default_module_digest(),
            OldRow::Row(row) => row.module.clone(),
            OldRow::Unreadable => return false,
        };
        let after = self
            .new
            .as_ref()
            .map_or_else(module_surface::default_module_digest, |surface| {
                surface.module.clone()
            });
        !self.added && !self.removed && before == after
    }

    /// The names whose declaration facts differ; `None` when the files that
    /// read them cannot be told by name.
    fn moved_names(&self) -> Option<BTreeSet<String>> {
        let before = self.old.names()?;
        let after = match &self.new {
            None => BTreeMap::new(),
            Some(surface) => surface.names.clone()?,
        };
        Some(
            before
                .keys()
                .chain(after.keys())
                .filter(|name| before.get(*name) != after.get(*name))
                .cloned()
                .collect(),
        )
    }
}

/// What the surfaces of a sync's changed files call for.
#[derive(Debug, Default)]
pub(crate) struct SurfaceRefresh {
    /// Unchanged files to re-resolve whole.
    pub(crate) files: BTreeSet<String>,
    /// Names to touch: the nodes of each file whose surface moved.
    pub(crate) names: BTreeSet<String>,
    /// Rows to write once the sync's resolution is persisted (`None` deletes).
    rows: BTreeMap<String, Option<SurfaceRow>>,
    /// Whether every row was rebuilt, so the prefix is cleared first.
    rebuilt: bool,
}

impl SurfaceRefresh {
    /// Write the rows. Called after the sync's resolution is persisted.
    pub(crate) fn write_rows(&self, store: &Store) -> Result<()> {
        if self.rebuilt {
            store.delete_project_metadata_with_prefix(ROW_KEY_PREFIX)?;
        }
        for (path, row) in &self.rows {
            let key = module_surface::row_key(path);
            match row {
                Some(row) => {
                    store.set_project_metadata(&key, &row.encode())?;
                }
                None if !self.rebuilt => {
                    store.delete_project_metadata(&key)?;
                }
                None => {}
            }
        }
        Ok(())
    }
}

/// A file that forwards or uses other modules, for the closure.
struct Barrel {
    path: String,
    /// What its sources resolve to: when its row was written, and now.
    forwards: Vec<String>,
    /// The same of its uses.
    uses: Vec<String>,
}

impl Barrel {
    fn new(path: String, rows: [Option<&SurfaceRow>; 2]) -> Self {
        let rows = rows.into_iter().flatten();
        Self {
            path,
            forwards: rows.clone().flat_map(|row| row.targets.clone()).collect(),
            uses: rows.flat_map(|row| row.use_targets.clone()).collect(),
        }
    }
}

/// The names whose readers of a member re-resolve; `None` for all of them.
type Names = Option<BTreeSet<String>>;

/// Add `names` to what `member` is searched for; whether that grew it.
fn widen(declared: &mut BTreeMap<String, Names>, member: &str, names: Names) -> bool {
    let Some(known) = declared.get_mut(member) else {
        declared.insert(member.to_string(), names);
        return true;
    };
    match (known.as_mut(), names) {
        (None, _) => false,
        (Some(_), None) => {
            *known = None;
            true
        }
        (Some(known), Some(names)) => {
            let before = known.len();
            known.extend(names);
            known.len() != before
        }
    }
}

/// Read what the surfaces of a sync's changed files call for, after every
/// changed file is re-extracted (the store holds the new file set) and
/// before the dependents are refreshed. `file_set_changed` says the sync
/// added or removed a file, which can move what any barrel's sources resolve
/// to. With `bootstrap`, every indexed JS-family file is reconciled instead.
pub(crate) fn note_surface_changes(
    store: &Store,
    project_root: &Path,
    max_file_size: u64,
    changes: &BTreeMap<String, SurfaceChange>,
    reindexed: &HashSet<String>,
    file_set_changed: bool,
    bootstrap: bool,
) -> Result<SurfaceRefresh> {
    let context = StoreResolutionContext::new(store, project_root.to_string_lossy())
        .with_max_file_size(max_file_size);
    let mut refresh = SurfaceRefresh::default();
    if bootstrap {
        refresh.rebuilt = true;
        for file in store.all_files()? {
            if !has_module_surface(&file.path, file.language) {
                continue;
            }
            let surface = match changes.get(&file.path) {
                Some(change) => change.new.clone(),
                None => {
                    let full = project_root.join(&file.path);
                    match semgraph_core::source_file::read_source_file(
                        &full,
                        &file.path,
                        max_file_size,
                    ) {
                        Ok((_, source)) => surface_of(
                            &file.path,
                            file.language,
                            &source,
                            &store.nodes_by_file_path(&file.path)?,
                        ),
                        // Gone or unreadable since it was indexed: its own
                        // sync removes it, and its row with it.
                        Err(_) => None,
                    }
                }
            };
            if !reindexed.contains(&file.path) {
                refresh.files.insert(file.path.clone());
            }
            let row = surface.map(|surface| SurfaceRow::resolved(&file.path, &surface, &context));
            refresh.rows.insert(file.path, row);
        }
        return Ok(refresh);
    }

    // Seeds: the changed files whose surface moved, and the files that came
    // or went. A sync that moved no surface and kept the file set (a body
    // edit) rewrites nothing: every row still says what it said. `moved`
    // holds those whose reach can differ, `declared` those whose declaration
    // facts alone moved.
    let mut closure: BTreeSet<String> = BTreeSet::new();
    let mut declared: BTreeMap<String, Names> = BTreeMap::new();
    for (path, change) in changes {
        if change.seeds() {
            let moved_names = change.moved_names();
            if change.declarations_only() {
                declared.insert(path.clone(), moved_names.clone());
            } else {
                closure.insert(path.clone());
            }
            if !change.added && !change.removed {
                match moved_names.filter(|_| change.declarations_only()) {
                    Some(names) => refresh
                        .names
                        .extend(names.into_iter().filter(|name| name != "default")),
                    None => refresh.names.extend(change.names.iter().cloned()),
                }
            }
        }
    }
    if closure.is_empty() && declared.is_empty() && !file_set_changed {
        return Ok(refresh);
    }
    let mut barrels: Vec<Barrel> = Vec::new();
    for (path, change) in changes {
        let row = change
            .new
            .as_ref()
            .map(|surface| SurfaceRow::resolved(path, surface, &context));
        let mut barrel = Barrel::new(path.clone(), [row.as_ref(), None]);
        barrel.forwards.extend_from_slice(change.old.targets());
        barrel.uses.extend_from_slice(change.old.use_targets());
        if !barrel.forwards.is_empty() || !barrel.uses.is_empty() {
            barrels.push(barrel);
        }
        refresh.rows.insert(path.clone(), row);
    }
    // The unchanged barrels: what their rows recorded, and, when the file set
    // moved, what their sources resolve to now. A barrel whose targets moved
    // seeds the closure too and has its row rewritten; one whose row cannot
    // be read is reconciled from disk.
    for (key, value) in store.project_metadata_with_prefix(ROW_KEY_PREFIX)? {
        let path = key[ROW_KEY_PREFIX.len()..].to_string();
        if changes.contains_key(&path) {
            continue;
        }
        let Some(row) = SurfaceRow::decode(&value) else {
            closure.insert(path.clone());
            let file = store.file_by_path(&path)?;
            let nodes = store.nodes_by_file_path(&path)?;
            let surface = file.and_then(|file| {
                let full = project_root.join(&path);
                semgraph_core::source_file::read_source_file(&full, &path, max_file_size)
                    .ok()
                    .and_then(|(_, source)| surface_of(&path, file.language, &source, &nodes))
            });
            refresh.rows.insert(
                path.clone(),
                surface.map(|surface| SurfaceRow::resolved(&path, &surface, &context)),
            );
            continue;
        };
        if row.sources.is_empty() && row.uses.is_empty() {
            continue;
        }
        let mut now = row.clone();
        if file_set_changed {
            now.targets = module_surface::resolve_targets(&path, &row.sources, &context);
            now.use_targets = module_surface::resolve_targets(&path, &row.uses, &context);
        }
        if now != row {
            closure.insert(path.clone());
            refresh.rows.insert(path.clone(), Some(now.clone()));
        }
        barrels.push(Barrel::new(path, [Some(&row), Some(&now)]));
    }
    // Up the barrels that forward a member, by what they recorded or resolve
    // to now: a deleted or renamed member is only found the first way. A
    // module that uses a moved one reaches elsewhere with it.
    loop {
        let before = closure.len();
        for barrel in &barrels {
            if !closure.contains(&barrel.path)
                && barrel
                    .forwards
                    .iter()
                    .chain(&barrel.uses)
                    .any(|target| closure.contains(target))
            {
                closure.insert(barrel.path.clone());
            }
        }
        if closure.len() == before {
            break;
        }
    }
    let dependents_of = |member: &str| -> Result<BTreeSet<String>> {
        Ok(match changes.get(member) {
            Some(change) => change.importers.clone(),
            None => store
                .reference_sites_dependent_on_file(member)?
                .into_iter()
                .map(|site| site.file_path)
                .collect(),
        })
    };
    // Every direct dependent of the closure re-resolves whole.
    let mut files: BTreeSet<String> = BTreeSet::new();
    for member in &closure {
        files.extend(dependents_of(member)?);
    }
    // Where declaration facts alone moved: the barrels forwarding a member
    // carry its names on, and a dependent that writes one re-resolves and
    // hands on the names of the values it makes from them, until nothing is
    // added.
    let mut texts: BTreeMap<String, Option<(Language, String)>> = BTreeMap::new();
    let mut queue: VecDeque<String> = declared.keys().cloned().collect();
    while let Some(member) = queue.pop_front() {
        let names = declared[&member].clone();
        for barrel in &barrels {
            if closure.contains(&barrel.path) || !barrel.forwards.contains(&member) {
                continue;
            }
            let carried = match (&names, store.file_by_path(&barrel.path)?) {
                (Some(names), Some(file)) => Some(module_surface::renamed(
                    &context.get_re_exports(&barrel.path, file.language),
                    names,
                )),
                _ => None,
            };
            if widen(&mut declared, &barrel.path, carried) {
                queue.push_back(barrel.path.clone());
            }
        }
        for dependent in dependents_of(&member)? {
            let Some(names) = &names else {
                files.insert(dependent);
                continue;
            };
            if !texts.contains_key(&dependent) {
                let text = match store.file_by_path(&dependent)? {
                    Some(file) => match semgraph_core::source_file::read_source_file(
                        &project_root.join(&dependent),
                        &dependent,
                        max_file_size,
                    ) {
                        Ok((_, SourceText::Text(text))) => Some((file.language, text)),
                        _ => None,
                    },
                    None => None,
                };
                texts.insert(dependent.clone(), text);
            }
            // A dependent that cannot be read cannot be ruled out.
            let Some((language, text)) = &texts[&dependent] else {
                files.insert(dependent);
                continue;
            };
            let writes = module_surface::mentions(text, names);
            if writes
                || (names.contains("default") && module_surface::may_take_default(text, *language))
            {
                files.insert(dependent.clone());
            }
            if writes && !closure.contains(&dependent) {
                let derived = module_surface::derived_names(
                    &dependent,
                    text,
                    &store.nodes_by_file_path(&dependent)?,
                    names,
                );
                if !derived.is_empty() && widen(&mut declared, &dependent, Some(derived)) {
                    queue.push_back(dependent);
                }
            }
        }
    }
    refresh.files.extend(
        files
            .into_iter()
            .filter(|dependent| !reindexed.contains(dependent)),
    );
    Ok(refresh)
}
