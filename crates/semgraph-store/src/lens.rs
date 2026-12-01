//! The per-connection "lens" of the layered store.
//!
//! The fact tables are physical `l_*` tables (`schema.rs`). Each connection
//! builds, for the layer it works as, one TEMP exclusion table per fact table
//! (the rids that layer must not see) and a TEMP view with the plain table
//! name over the physical table, so every query in the workspace reads its
//! layer without naming it. A writer also gets `INSTEAD OF` triggers on the
//! views: they write the layer's own rows, hide an ancestor's row instead of
//! deleting it, check parent rows and cascade deletes in place of foreign
//! keys, and count affected rows (`counted`).
//!
//! A worktree opens the layer its `IndexPaths` names: the root, or the
//! child layer `semgraph init --parent` created (`create_child_layer`).
//!
//! Rows are versioned by epoch. A sync writes as [`LensMode::Sync`]: every row
//! it writes is born at the layer's working epoch `W`, and a row some pin of a
//! descendant still sees (`born <= maxpin`) is not deleted but dies at `W`, so
//! a child keeps the state it pinned while its parent moves on. A hide record
//! is versioned the same way. Rows nobody pins are deleted as before. Any other
//! writer ([`LensMode::Write`]: a rebuild, `init --parent`) writes at the
//! layer's epoch and does not end it, so it refuses changes to a layer with
//! children (`freeze_guard`).

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};

/// Why a lens could not be built.
#[derive(Debug, thiserror::Error)]
pub enum LensError {
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    /// The store does not vouch for this layer id: never read or write as it.
    #[error("layer {layer}: {reason}")]
    Layer { layer: i64, reason: String },
}

fn refused<T>(layer: i64, reason: impl Into<String>) -> Result<T, LensError> {
    Err(LensError::Layer {
        layer,
        reason: reason.into(),
    })
}

/// Layer 1 owns the base rows; the partial `*_nonbase` indexes cover the rest.
pub(crate) const ROOT: i64 = 1;

/// `project_metadata` keys that describe a worktree or a layer's sync, not
/// its content (`semgraph-watch`: `GIT_PENDING_KEY`, `FOLLOWED_LINKS_KEY`;
/// [`SYNC_WROTE_KEY`]). A layer never sees an ancestor's, so they are also the
/// only rows a frozen layer may write: every sync rewrites them, changed files
/// or not. They are not versioned: always written and deleted in place, and
/// not a change of the layer's content (`Store::finish_epoch`).
pub(crate) const LAYER_LOCAL: [&str; 3] = ["git_pending_state", "followed_links", SYNC_WROTE_KEY];
const LAYER_LOCAL_KEYS: &str = "'git_pending_state', 'followed_links', 'sync_wrote'";

/// Set by a sync before its first change of the layer's rows
/// (`Store::note_sync_writes`), deleted when its epoch ends: a layer that is
/// mid-sync with it present lost what the sync that wrote it knew of the rows
/// it replaced (see `Store::unfinished_sync_wrote`).
pub(crate) const SYNC_WROTE_KEY: &str = "sync_wrote";

/// How a connection uses its lens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LensMode {
    /// Views only.
    Read,
    /// Writes outside a sync (a rebuild, `init --parent`, tests): born at the
    /// layer's epoch, which they do not end, so refused on a layer with
    /// children.
    Write,
    /// One sync: marks the layer mid-sync and writes at its working epoch;
    /// `Store::finish_epoch` ends it.
    Sync,
}

/// What the triggers of one writing connection are generated for.
#[derive(Clone, Copy)]
struct Ctx<'a> {
    layer: i64,
    /// The layer's ancestors, as an SQL list (empty for the root). A trigger
    /// that picks rows by key keeps to the layer and these
    /// ([`sel`]): another layer's sync may write rows with the same key
    /// while this connection is open, after its exclusion table was built.
    ancestors: &'a str,
    /// Epoch every row and hide record this connection writes is born at.
    born: i64,
    /// Highest pin any descendant holds on this layer (0: none). Constant for
    /// the connection: pinning takes the store's exclusive lease, which the
    /// writer holds.
    maxpin: i64,
    /// Active children of a [`LensMode::Write`] connection's layer (0 for a
    /// sync, which versions its writes instead of refusing them).
    children: i64,
}

/// `project_metadata` keys that describe the whole store: the build every
/// layer's rows come from (`EXTRACTION_VERSION_KEY`, and the binary version
/// `semgraph status` reports). Only a rebuild writes them, and a rebuild is
/// the root's; a child layer always sees the root's row and never writes one.
///
/// The other keys are facts derived from files (`js_module_surface:<path>`,
/// `class_heads:<path>`, a surface's format version, ...): a layer inherits
/// them and overrides them like any row, as its sync rewrites them.
const STORE_WIDE_KEYS: &str = "'indexed_with_extraction_version', 'indexed_with_version'";

/// The statement that refuses a child layer's write of a store-wide key.
fn store_wide_guard(t: &T, layer: i64, row: &str) -> String {
    if t.view != "project_metadata" {
        return String::new();
    }
    format!(
        "SELECT RAISE(ABORT, 'layer {layer} is a child layer and cannot change the store-wide \
         metadata key ' || {row}.key) WHERE {row}.key IN ({STORE_WIDE_KEYS});\n"
    )
}

/// The statement that opens every trigger of a layer with `children`: abort,
/// except for a layer-local metadata row.
fn freeze_guard(t: &T, c: Ctx, op: &str, row: &str) -> String {
    let (layer, children) = (c.layer, c.children);
    if children == 0 {
        return String::new();
    }
    let local = if t.view == "project_metadata" {
        format!(" WHERE {row}.key NOT IN ({LAYER_LOCAL_KEYS})")
    } else {
        String::new()
    };
    format!(
        "SELECT RAISE(ABORT, 'layer {layer} has {children} child layer(s) pinned on it and \
         cannot change outside a sync ({op} on {view})'){local};\n",
        view = t.view
    )
}

struct T {
    view: &'static str,
    phys: &'static str,
    code: i64,
    /// Columns of the view (excluding a leading/trailing rid alias).
    cols: &'static [&'static str],
    /// Columns written to the physical table, in the same order as `cols`
    /// minus the ones that live elsewhere.
    phys_cols: &'static [&'static str],
    /// View column that carries the physical rid: `rowid` (trailing) for nodes,
    /// `id` (leading) for edges, unresolved_refs and chunks.
    rid_col: Option<&'static str>,
    /// Natural key for tables whose view carries no rid.
    key: &'static [&'static str],
    insert: Insert,
}

enum Insert {
    /// Always write a row.
    Plain,
    /// Write only when no visible row has the same identity.
    Guarded(&'static str),
    /// Replace the visible row with the same key.
    Replace,
}

const NODE_COLS: &[&str] = &[
    "id",
    "kind",
    "name",
    "qualified_name",
    "file_path",
    "language",
    "start_line",
    "end_line",
    "start_column",
    "end_column",
    "docstring",
    "signature",
    "visibility",
    "is_exported",
    "is_async",
    "is_static",
    "is_abstract",
    "decorators",
    "type_parameters",
    "return_type",
    "updated_at",
];
/// The columns of `unresolved_refs`, its retry keys (schema 13) last.
const UNRESOLVED_COLS: &[&str] = &[
    "from_node_id",
    "reference_name",
    "reference_kind",
    "line",
    "col",
    "candidates",
    "file_path",
    "language",
    "reference_subkind",
    "retry_tail",
    "retry_lower",
    "retry_class",
    "retry_member",
];
const RESOLVED_COLS: &[&str] = &[
    "id",
    "from_node_id",
    "reference_name",
    "reference_kind",
    "line",
    "col",
    "candidates",
    "file_path",
    "language",
    "reference_subkind",
];
const FILE_COLS: &[&str] = &[
    "path",
    "content_hash",
    "language",
    "size",
    "modified_at",
    "indexed_at",
    "node_count",
    "errors",
    "generated",
];
const FILE_PHYS_COLS: &[&str] = &[
    "path",
    "content_hash",
    "language",
    "indexed_at",
    "node_count",
    "errors",
    "generated",
];

const TABLES: &[T] = &[
    T {
        view: "nodes",
        phys: "l_nodes",
        code: 1,
        cols: NODE_COLS,
        phys_cols: NODE_COLS,
        rid_col: Some("rowid"),
        key: &[],
        insert: Insert::Plain,
    },
    T {
        view: "edges",
        phys: "l_edges",
        code: 2,
        cols: &[
            "source",
            "target",
            "kind",
            "metadata",
            "line",
            "col",
            "provenance",
        ],
        phys_cols: &[
            "source",
            "target",
            "kind",
            "metadata",
            "line",
            "col",
            "provenance",
        ],
        rid_col: Some("id"),
        key: &[],
        insert: Insert::Guarded(
            "NOT EXISTS (SELECT 1 FROM edges v WHERE v.source = NEW.source AND v.target = NEW.target \
             AND v.kind = NEW.kind AND IFNULL(v.line, -1) = IFNULL(NEW.line, -1) \
             AND IFNULL(v.col, -1) = IFNULL(NEW.col, -1))",
        ),
    },
    T {
        view: "files",
        phys: "l_files",
        code: 3,
        cols: FILE_COLS,
        phys_cols: FILE_PHYS_COLS,
        rid_col: None,
        key: &["path"],
        insert: Insert::Replace,
    },
    T {
        view: "unresolved_refs",
        phys: "l_unresolved_refs",
        code: 4,
        cols: UNRESOLVED_COLS,
        phys_cols: UNRESOLVED_COLS,
        rid_col: Some("id"),
        key: &[],
        insert: Insert::Plain,
    },
    T {
        view: "resolved_refs",
        phys: "l_resolved_refs",
        code: 5,
        cols: RESOLVED_COLS,
        phys_cols: RESOLVED_COLS,
        rid_col: None,
        key: &["id"],
        insert: Insert::Guarded("NOT EXISTS (SELECT 1 FROM resolved_refs v WHERE v.id = NEW.id)"),
    },
    T {
        view: "synthesis_inputs",
        phys: "l_synthesis_inputs",
        code: 6,
        cols: &["file_path"],
        phys_cols: &["file_path"],
        rid_col: None,
        key: &["file_path"],
        insert: Insert::Guarded(
            "NOT EXISTS (SELECT 1 FROM synthesis_inputs v WHERE v.file_path = NEW.file_path)",
        ),
    },
    T {
        view: "project_metadata",
        phys: "l_project_metadata",
        code: 7,
        cols: &["key", "value", "updated_at"],
        phys_cols: &["key", "value", "updated_at"],
        rid_col: None,
        key: &["key"],
        insert: Insert::Replace,
    },
    T {
        view: "chunk_files",
        phys: "l_chunk_files",
        code: 8,
        cols: &["path", "content_hash", "vec_bytes"],
        phys_cols: &["path", "content_hash", "vec_bytes"],
        rid_col: None,
        key: &["path"],
        insert: Insert::Replace,
    },
    T {
        view: "chunks",
        phys: "l_chunks",
        code: 9,
        cols: &["file_path", "start_line", "end_line", "token_count", "vec"],
        phys_cols: &["file_path", "start_line", "end_line", "token_count", "vec"],
        rid_col: Some("id"),
        key: &[],
        insert: Insert::Plain,
    },
];

fn vis(alias: &str, layer: i64, ancestors: &[(i64, i64)]) -> String {
    let mut parts = vec![format!(
        "({alias}.layer = {layer} AND {alias}.died IS NULL)"
    )];
    for (ancestor, pin) in ancestors {
        parts.push(format!(
            "({alias}.layer = {ancestor} AND {alias}.born <= {pin} \
             AND ({alias}.died IS NULL OR {alias}.died > {pin}))"
        ));
    }
    parts.join(" OR ")
}

fn prefixed(prefix: &str, cols: &[&str]) -> String {
    cols.iter()
        .map(|c| format!("{prefix}{c}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The view of one table. The physical table is aliased by the view's own
/// name, so a query plan names `nodes`, not the alias of a view's internals.
///
/// `filtered` is false for a layer that has nothing to exclude (a root with no
/// other layer's rows in the table): its view is the table itself.
///
/// `chain` is set for a connection that may see other layers' writes after
/// its exclusion table was built (see [`install`]): the layer and its
/// ancestors as an SQL list, and the table's highest `rid` before that
/// table was built. `rid` is AUTOINCREMENT, never reused, so a row past that
/// mark is one written since; only those are kept to the chain by layer,
/// and the rows the exclusion table already answers never read `layer`.
///
/// A view must never be a join: SQLite cannot flatten a join on the right of a
/// LEFT JOIN, and builds the whole view for each such statement. `files` reads
/// its stats with subqueries for that reason.
fn view_select(t: &T, layer: i64, filtered: bool, chain: Option<(&str, i64)>) -> String {
    let view = t.view;
    let cols = |cols: &[&str]| prefixed(&format!("{view}."), cols);
    let stat = |col: &str| {
        format!(
            "COALESCE((SELECT s.{col} FROM main.file_stats s \
             WHERE s.layer = {layer} AND s.path = files.path), -1) AS {col}"
        )
    };
    let list = match (view, t.rid_col) {
        ("files", _) => format!(
            "files.path, files.content_hash, files.language, {size}, {modified_at}, \
             files.indexed_at, files.node_count, files.errors, files.generated",
            size = stat("size"),
            modified_at = stat("modified_at"),
        ),
        (_, Some("rowid")) => format!("{}, {view}.rid AS rowid", cols(t.cols)),
        (_, Some(_)) => format!("{view}.rid AS id, {}", cols(t.cols)),
        (_, None) => cols(t.cols),
    };
    let filter = if filtered {
        format!(" WHERE NOT EXISTS (SELECT 1 FROM temp.x_{view} x WHERE x.rid = {view}.rid)")
    } else {
        String::new()
    };
    let filter = match chain {
        Some((chain, mark)) => {
            format!("{filter} AND ({view}.rid <= {mark} OR {view}.layer IN ({chain}))")
        }
        None => filter,
    };
    format!(
        "CREATE TEMP VIEW {view} AS SELECT {list} FROM main.{phys} AS {view}{filter}",
        phys = t.phys
    )
}

/// `p` rows of `phys` that `row` (OLD or NEW) designates.
fn sel(t: &T, row: &str, c: Ctx) -> String {
    match t.rid_col {
        Some(c) => format!("p.rid = {row}.{c}"),
        None => {
            let key = t
                .key
                .iter()
                .map(|k| format!("p.{k} = {row}.{k}"))
                .collect::<Vec<_>>()
                .join(" AND ");
            // `+` keeps the search on the key's index.
            format!(
                "{key} AND +p.layer IN ({layer}, {ancestors}) \
                 AND NOT EXISTS (SELECT 1 FROM x_{view} q WHERE q.rid = p.rid)",
                view = t.view,
                layer = c.layer,
                ancestors = c.ancestors,
            )
        }
    }
}

/// Hide the designated ancestor rows (a hide record born at the working
/// epoch, unless this layer already holds a live one), end the designated own
/// rows, and keep the ancestor rows out of this connection's view.
fn hide_or_delete(t: &T, row: &str, c: Ctx) -> String {
    let layer = c.layer;
    let sel = sel(t, row, c);
    let mut sql = hide_record(t, &sel, c);
    if c.maxpin > 0 {
        sql += &end_own(t, &format!("{sel} AND p.layer = {layer}"), c);
    } else {
        if t.view == "chunks" {
            sql += &format!(
                "DELETE FROM chunk_terms WHERE chunk_id IN \
                 (SELECT p.rid FROM l_chunks p WHERE {sel} AND p.layer = {layer});\n"
            );
        }
        sql += &format!(
            "DELETE FROM {phys} WHERE rid IN (SELECT p.rid FROM {phys} p WHERE {sel} AND p.layer = {layer});\n",
            phys = t.phys
        );
    }
    sql += &format!(
        "INSERT OR IGNORE INTO x_{view} SELECT p.rid FROM {phys} p WHERE {sel} AND p.layer <> {layer};\n",
        phys = t.phys,
        view = t.view
    );
    sql
}

/// Record that this layer hides the ancestor rows `sel` designates, born at
/// the working epoch. A row already hidden by a live record is left alone, so
/// a rid has at most one live hide record per layer.
fn hide_record(t: &T, sel: &str, c: Ctx) -> String {
    format!(
        "INSERT INTO hidden(tbl, rid, layer, born) \
         SELECT {code}, p.rid, {layer}, {born} FROM {phys} p WHERE {sel} AND p.layer <> {layer} \
         AND NOT EXISTS (SELECT 1 FROM hidden h WHERE h.tbl = {code} AND h.rid = p.rid \
           AND h.layer = {layer} AND h.died IS NULL);\n",
        code = t.code,
        phys = t.phys,
        layer = c.layer,
        born = c.born,
    )
}

/// The own rows (`p`) a pin of a descendant still sees, so they must die
/// rather than go: born at or before the highest pin. Layer-local metadata is
/// never versioned. `None` when nothing pins this layer.
fn kept(t: &T, c: Ctx) -> Option<String> {
    if c.maxpin == 0 {
        return None;
    }
    let local = if t.view == "project_metadata" {
        format!(" AND p.key NOT IN ({LAYER_LOCAL_KEYS})")
    } else {
        String::new()
    };
    Some(format!("p.born <= {}{local}", c.maxpin))
}

/// End the own rows `cond` designates (over `p`), on a pinned layer: a row a
/// pin sees dies at the working epoch and leaves this connection's view (its
/// chunk terms and FTS entry stay, as the pin still reads them); any other row
/// is deleted.
fn end_own(t: &T, cond: &str, c: Ctx) -> String {
    let (phys, view) = (t.phys, t.view);
    let mut sql = match kept(t, c) {
        Some(kept) => format!(
            "INSERT INTO lens_killed SELECT p.rid FROM {phys} p WHERE {cond} AND {kept};\n\
             UPDATE {phys} SET died = {born} WHERE rid IN (SELECT rid FROM lens_killed);\n\
             INSERT OR IGNORE INTO x_{view} SELECT rid FROM lens_killed;\n\
             DELETE FROM lens_killed;\n",
            born = c.born
        ),
        None => String::new(),
    };
    let gone = format!("SELECT p.rid FROM {phys} p WHERE {cond} AND p.died IS NULL");
    if view == "chunks" {
        sql += &format!("DELETE FROM chunk_terms WHERE chunk_id IN ({gone});\n");
    }
    sql += &format!("DELETE FROM {phys} WHERE rid IN ({gone});\n");
    sql
}

/// Update the own rows `cond` designates (over `p`): in place, except on a
/// pinned layer a row a pin sees, which dies at the working epoch and is
/// replaced by its new version born then.
fn update_own(t: &T, cond: &str, c: Ctx) -> String {
    let phys = t.phys;
    let set = t
        .phys_cols
        .iter()
        .map(|col| format!("{col} = NEW.{col}"))
        .collect::<Vec<_>>()
        .join(", ");
    let Some(kept) = kept(t, c) else {
        return format!(
            "UPDATE {phys} SET {set} WHERE rid IN (SELECT p.rid FROM {phys} p WHERE {cond});\n"
        );
    };
    format!(
        "UPDATE {phys} SET {set} WHERE rid IN \
           (SELECT p.rid FROM {phys} p WHERE {cond} AND NOT ({kept}));\n\
         INSERT INTO lens_killed SELECT p.rid FROM {phys} p WHERE {cond} AND {kept};\n\
         UPDATE {phys} SET died = {born} WHERE rid IN (SELECT rid FROM lens_killed);\n\
         INSERT INTO {phys}({cols}, layer, born) SELECT {new_cols}, {layer}, {born} \
           WHERE EXISTS (SELECT 1 FROM lens_killed);\n\
         INSERT OR IGNORE INTO x_{view} SELECT rid FROM lens_killed;\n\
         DELETE FROM lens_killed;\n",
        cols = t.phys_cols.join(", "),
        new_cols = prefixed("NEW.", t.phys_cols),
        layer = c.layer,
        born = c.born,
        view = t.view,
    )
}

/// What goes with a deleted row: the rows that reference it, and for a file the
/// layer's stats of it.
fn cascade(t: &T, layer: i64) -> String {
    let referencing = match t.view {
        "nodes" => {
            "DELETE FROM edges WHERE source = OLD.id;\n\
             DELETE FROM edges WHERE target = OLD.id;\n\
             DELETE FROM unresolved_refs WHERE from_node_id = OLD.id;\n\
             DELETE FROM resolved_refs WHERE from_node_id = OLD.id;\n"
        }
        "files" => {
            "DELETE FROM chunk_files WHERE path = OLD.path;\n\
             DELETE FROM synthesis_inputs WHERE file_path = OLD.path;\n"
        }
        "chunk_files" => "DELETE FROM chunks WHERE file_path = OLD.path;\n",
        _ => "",
    };
    let stats = if t.view == "files" {
        format!("DELETE FROM file_stats WHERE layer = {layer} AND path = OLD.path;\n")
    } else {
        String::new()
    };
    format!("{referencing}{stats}")
}

/// The foreign keys the tables had before they were versioned, as (column,
/// parent view, parent column). A physical table cannot declare them: the
/// parent row may live in another layer. The insert and update triggers check
/// them against the rows this lens sees, with SQLite's own message.
fn parents(view: &str) -> &'static [(&'static str, &'static str, &'static str)] {
    match view {
        "edges" => &[("source", "nodes", "id"), ("target", "nodes", "id")],
        "unresolved_refs" | "resolved_refs" => &[("from_node_id", "nodes", "id")],
        "synthesis_inputs" => &[("file_path", "files", "path")],
        "chunk_files" => &[("path", "files", "path")],
        "chunks" => &[("file_path", "chunk_files", "path")],
        _ => &[],
    }
}

/// The parent is almost always a live row of this very layer, which one seek
/// of the layer's unique index proves; only otherwise is the view asked.
fn parent_guard(t: &T, layer: i64) -> String {
    parents(t.view)
        .iter()
        .map(|(col, parent, key)| {
            format!(
                "SELECT RAISE(ABORT, 'FOREIGN KEY constraint failed') \
                 WHERE NOT EXISTS (SELECT 1 FROM l_{parent} p WHERE p.layer = {layer} \
                   AND p.{key} = NEW.{col} AND p.died IS NULL) \
                 AND NOT EXISTS (SELECT 1 FROM {parent} WHERE {key} = NEW.{col});\n"
            )
        })
        .collect()
}

/// Lookup clause (by an index of `phys`) and compared columns for the tables
/// whose re-insert of a row this layer hid may bring that row back instead.
/// Sync deletes then re-inserts every row it re-derives, and most come back
/// byte-identical (measured: 97.5% of edges, 99.95% of resolved_refs): un-hiding
/// keeps the layer from copying them. `resolved_refs.id` is left out (a
/// re-resolved row carries its new unresolved id); `chunks` is left out
/// because `chunk_terms` attach to the rid just inserted.
fn reuse_key(view: &str) -> Option<(&'static str, Vec<&'static str>)> {
    match view {
        "nodes" => Some(("p.id = NEW.id", NODE_COLS.to_vec())),
        "edges" => Some((
            "p.source = NEW.source AND p.kind = NEW.kind AND p.target = NEW.target",
            vec![
                "source",
                "target",
                "kind",
                "metadata",
                "line",
                "col",
                "provenance",
            ],
        )),
        "unresolved_refs" => Some((
            "p.from_node_id = NEW.from_node_id AND p.reference_name = NEW.reference_name",
            UNRESOLVED_COLS.to_vec(),
        )),
        "resolved_refs" => Some((
            "p.from_node_id = NEW.from_node_id AND p.line = NEW.line AND p.col = NEW.col",
            RESOLVED_COLS[1..].to_vec(),
        )),
        // A sync deletes a whole prefix (`delete_project_metadata_with_prefix`)
        // and writes it again, mostly unchanged. `updated_at` is when, not what.
        "project_metadata" => Some(("p.key = NEW.key", vec!["key", "value"])),
        _ => None,
    }
}

/// Statements that bring back ONE own row this sync ended (it died at the
/// working epoch, kept for a pin) and that equals NEW in every compared column,
/// instead of a new copy of it (`temp.lens_reuse` holds its rid until the
/// trigger ends). A sync deletes and re-inserts every row it re-derives and
/// most come back unchanged; without this each one leaves a dead twin that
/// every pin keeps and every child's lens excludes (measured on
/// anhduong-academy: a root sync of 2,000 files left 1.02 million dead rows,
/// 93 to 100% of them twins of a row born the same epoch).
///
/// Only a row that died at this working epoch: one that died earlier is what
/// the pins between its death and now see as gone. One row per insert keeps
/// multiplicity, and `guard` (the identity guard of a [`Insert::Guarded`]
/// table) keeps a visible row's identity from being brought back twice.
///
/// `+p.layer` and `+p.died` keep the search on `lookup`'s index: given the
/// plain terms, SQLite picked the partial `idx_*_nonbase (layer, born, died)`
/// and walked every dead row of the layer for each insert.
fn revive_sql(t: &T, c: Ctx, guard: Option<&str>) -> Option<String> {
    if c.maxpin == 0 {
        return None;
    }
    let (lookup, cols) = reuse_key(t.view)?;
    let eq = cols
        .iter()
        .map(|c| format!("p.{c} IS NEW.{c}"))
        .collect::<Vec<_>>()
        .join(" AND ");
    let guard = guard.map_or(String::new(), |g| format!(" AND {g}"));
    Some(format!(
        "INSERT INTO lens_reuse(rid) SELECT p.rid FROM {phys} p \
           WHERE {lookup} AND {eq} AND +p.layer = {layer} AND +p.died = {born}{guard} \
           ORDER BY p.rid LIMIT 1;\n\
         UPDATE {phys} SET died = NULL WHERE rid IN (SELECT rid FROM lens_reuse);\n\
         DELETE FROM x_{view} WHERE rid IN (SELECT rid FROM lens_reuse);\n",
        phys = t.phys,
        view = t.view,
        layer = c.layer,
        born = c.born,
    ))
}

/// Statements that pick ONE ancestor row this layer hid and that equals NEW in
/// every compared column, and un-hide it (`temp.lens_reuse` holds its rid
/// until the trigger ends). One row per insert keeps multiplicity.
///
/// The live hide record ends like a row: it dies at the working epoch when a
/// pin of a descendant sees it (born at or before the highest pin), and is
/// deleted otherwise.
///
/// `guard` is the identity guard of a [`Insert::Guarded`] table. It applies
/// here too: when a visible row already has NEW's identity, the insert is a
/// no-op, and un-hiding a second row with that identity would show two.
fn reuse_sql(t: &T, c: Ctx, guard: Option<&str>) -> Option<String> {
    let (lookup, cols) = reuse_key(t.view)?;
    let layer = c.layer;
    let eq = cols
        .iter()
        .map(|c| format!("p.{c} IS NEW.{c}"))
        .collect::<Vec<_>>()
        .join(" AND ");
    let guard = guard.map_or(String::new(), |g| format!(" AND {g}"));
    let live = format!(
        "tbl = {code} AND layer = {layer} AND died IS NULL AND rid IN (SELECT rid FROM lens_reuse)",
        code = t.code
    );
    let end = if c.maxpin > 0 {
        format!(
            "UPDATE hidden SET died = {born} WHERE {live} AND born <= {maxpin};\n\
             DELETE FROM hidden WHERE {live};\n",
            born = c.born,
            maxpin = c.maxpin
        )
    } else {
        format!("DELETE FROM hidden WHERE {live};\n")
    };
    Some(format!(
        // The hide is a correlated probe of `hidden`'s key, so the search is
        // driven by `lookup` (an index of `phys`). Written as a join, SQLite
        // walked every hide record of the table for each inserted row.
        "INSERT INTO lens_reuse(rid) SELECT p.rid FROM {phys} p \
           WHERE {lookup} AND {eq} AND +p.layer IN ({ancestors}) \
           AND EXISTS (SELECT 1 FROM hidden h WHERE h.tbl = {code} AND h.rid = p.rid \
             AND h.layer = {layer} AND h.died IS NULL)\
           {guard} AND NOT EXISTS (SELECT 1 FROM lens_reuse) ORDER BY p.rid LIMIT 1;\n\
         {end}\
         DELETE FROM x_{view} WHERE rid IN (SELECT rid FROM lens_reuse);\n",
        phys = t.phys,
        code = t.code,
        view = t.view,
        ancestors = c.ancestors,
    ))
}

/// The triggers of a layer without ancestors (the root). It sees only its own
/// rows, so nothing is hidden or un-hidden, and the layer's unique indexes are
/// the identity guards: a guarded insert is `INSERT OR IGNORE`. This is the
/// path every single-layer index takes, kept close to what the plain tables
/// cost; [`triggers`] is the general form. A root nobody pins runs the same
/// statements as an unversioned table, at its working epoch.
fn root_triggers(t: &T, c: Ctx) -> String {
    let (view, phys, layer) = (t.view, t.phys, c.layer);
    let tick = format!("UPDATE lens_changes SET n = n + 1 WHERE view = '{view}';\n");
    let own = |alias: &str, row: &str| match t.rid_col {
        Some(col) => format!("{alias}rid = {row}.{col}"),
        None => {
            let key = t
                .key
                .iter()
                .map(|k| format!("{alias}{k} = {row}.{k}"))
                .collect::<Vec<_>>()
                .join(" AND ");
            format!("{key} AND {alias}layer = {layer} AND {alias}died IS NULL")
        }
    };
    let end = |row: &str| {
        if c.maxpin > 0 {
            end_own(t, &own("p.", row), c)
        } else {
            let terms = if view == "chunks" {
                format!("DELETE FROM chunk_terms WHERE chunk_id = {row}.id;\n")
            } else {
                String::new()
            };
            format!("{terms}DELETE FROM {phys} WHERE {};\n", own("", row))
        }
    };
    let cols = t.phys_cols.join(", ");
    let new_cols = prefixed("NEW.", t.phys_cols);
    let insert = |or_ignore: &str| {
        format!(
            "INSERT{or_ignore} INTO {phys}({cols}, layer, born) VALUES ({new_cols}, {layer}, {born});\n",
            born = c.born
        )
    };
    // A pinned root brings back an own row this sync ended rather than copy
    // it ([`revive_sql`]); the insert then runs only when none came back.
    let guard = match t.insert {
        Insert::Guarded(g) => Some(g),
        _ => None,
    };
    let body = match (&t.insert, revive_sql(t, c, guard)) {
        (Insert::Plain, None) => insert(""),
        (Insert::Guarded(_), None) => insert(" OR IGNORE"),
        (Insert::Replace, None) => format!("{}{}{tick}", end("NEW"), insert("")),
        (insert_mode, Some(revive)) => {
            let or_ignore = if matches!(insert_mode, Insert::Guarded(_)) {
                " OR IGNORE"
            } else {
                ""
            };
            let write = format!(
                "INSERT{or_ignore} INTO {phys}({cols}, layer, born) SELECT {new_cols}, {layer}, {born} \
                 WHERE NOT EXISTS (SELECT 1 FROM lens_reuse);\n\
                 DELETE FROM lens_reuse;\n",
                born = c.born
            );
            match insert_mode {
                Insert::Replace => format!("{}{revive}{write}{tick}", end("NEW")),
                _ => format!("{revive}{write}"),
            }
        }
    };
    let extra = if view == "files" {
        format!(
            "INSERT OR REPLACE INTO file_stats(layer, path, size, modified_at) \
             VALUES ({layer}, NEW.path, NEW.size, NEW.modified_at);\n"
        )
    } else {
        String::new()
    };
    let update = if c.maxpin > 0 {
        update_own(t, &own("p.", "OLD"), c)
    } else {
        let set = t
            .phys_cols
            .iter()
            .map(|col| format!("{col} = NEW.{col}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("UPDATE {phys} SET {set} WHERE {};\n", own("", "OLD"))
    };
    format!(
        "CREATE TEMP TRIGGER {view}_lens_del INSTEAD OF DELETE ON {view} BEGIN\n\
         {del_guard}{cascade}{del}{tick}END;\n\
         CREATE TEMP TRIGGER {view}_lens_ins INSTEAD OF INSERT ON {view} BEGIN\n\
         {ins_guard}{parents}{body}{extra}END;\n\
         CREATE TEMP TRIGGER {view}_lens_upd INSTEAD OF UPDATE ON {view} BEGIN\n\
         {upd_guard}{parents}{update}{extra}{tick}END;\n",
        del_guard = freeze_guard(t, c, "DELETE", "OLD"),
        ins_guard = freeze_guard(t, c, "INSERT", "NEW"),
        upd_guard = freeze_guard(t, c, "UPDATE", "OLD"),
        cascade = cascade(t, layer),
        parents = parent_guard(t, layer),
        del = end("OLD"),
    )
}

fn triggers(t: &T, c: Ctx) -> String {
    let (view, layer) = (t.view, c.layer);
    // `changes()` is 0 behind an INSTEAD OF trigger; see [`counted`].
    let tick = format!("UPDATE lens_changes SET n = n + 1 WHERE view = '{view}';\n");
    let mut sql = format!(
        "CREATE TEMP TRIGGER {view}_lens_del INSTEAD OF DELETE ON {view} BEGIN\n{}{}{}{}{tick}END;\n",
        freeze_guard(t, c, "DELETE", "OLD"),
        store_wide_guard(t, layer, "OLD"),
        cascade(t, layer),
        hide_or_delete(t, "OLD", c)
    );

    let cols = t.phys_cols.join(", ");
    let new_cols = prefixed("NEW.", t.phys_cols);
    let born = c.born;
    let write = |guard: Option<&str>| match guard {
        None => format!(
            "INSERT INTO {phys}({cols}, layer, born) VALUES ({new_cols}, {layer}, {born});\n",
            phys = t.phys
        ),
        Some(g) => format!(
            "INSERT INTO {phys}({cols}, layer, born) SELECT {new_cols}, {layer}, {born} WHERE {g};\n",
            phys = t.phys
        ),
    };
    let fresh = "NOT EXISTS (SELECT 1 FROM lens_reuse)";
    let guard = match &t.insert {
        Insert::Guarded(g) => Some(*g),
        _ => None,
    };
    let reuse = match (revive_sql(t, c, guard), reuse_sql(t, c, guard)) {
        (Some(revive), Some(reuse)) => Some(format!("{revive}{reuse}")),
        (revive, reuse) => revive.or(reuse),
    };
    let body = match (&t.insert, reuse) {
        (Insert::Plain, None) => write(None),
        (Insert::Plain, Some(reuse)) => {
            format!("{reuse}{}DELETE FROM lens_reuse;\n", write(Some(fresh)))
        }
        (Insert::Guarded(g), None) => write(Some(g)),
        (Insert::Guarded(g), Some(reuse)) => format!(
            "{reuse}{}DELETE FROM lens_reuse;\n",
            write(Some(&format!("{fresh} AND {g}")))
        ),
        (Insert::Replace, None) => {
            format!("{}{}{tick}", hide_or_delete(t, "NEW", c), write(None))
        }
        // Hide the visible row first, so an ancestor row that equals NEW is
        // hidden by this layer and the reuse finds it.
        (Insert::Replace, Some(reuse)) => format!(
            "{}{reuse}{}DELETE FROM lens_reuse;\n{tick}",
            hide_or_delete(t, "NEW", c),
            write(Some(fresh))
        ),
    };
    let extra = if view == "files" {
        format!(
            "INSERT OR REPLACE INTO file_stats(layer, path, size, modified_at) \
             VALUES ({layer}, NEW.path, NEW.size, NEW.modified_at);\n"
        )
    } else {
        String::new()
    };
    sql += &format!(
        "CREATE TEMP TRIGGER {view}_lens_ins INSTEAD OF INSERT ON {view} BEGIN\n{}{}{}{body}{extra}END;\n",
        freeze_guard(t, c, "INSERT", "NEW"),
        store_wide_guard(t, layer, "NEW"),
        parent_guard(t, layer)
    );

    // UPDATE: an own row changes (`update_own`); an ancestor's row is hidden
    // and its new version written in this layer. No cascade: a key that other
    // rows reference does not change (sync deletes and re-inserts instead).
    let old = sel(t, "OLD", c);
    sql += &format!(
        "CREATE TEMP TRIGGER {view}_lens_upd INSTEAD OF UPDATE ON {view} BEGIN\n{guard}{wide}{parents}\
         {own}{hide}\
         INSERT INTO {phys}({cols}, layer, born) \
           SELECT {new_cols}, {layer}, {born} FROM {phys} p WHERE {old} AND p.layer <> {layer};\n\
         INSERT OR IGNORE INTO x_{view} SELECT p.rid FROM {phys} p WHERE {old} AND p.layer <> {layer};\n\
         {extra}{tick}END;\n",
        guard = freeze_guard(t, c, "UPDATE", "OLD"),
        wide = store_wide_guard(t, layer, "OLD"),
        parents = parent_guard(t, layer),
        own = update_own(t, &format!("{old} AND p.layer = {layer}"), c),
        hide = hide_record(t, &old, c),
        phys = t.phys,
    );
    sql
}

/// How many rows of `view` the statements `write` runs delete, update or
/// replace (an upsert into a keyed table). SQLite's `changes()` reports 0 for
/// a statement an INSTEAD OF trigger answers, so each such trigger counts in
/// `temp.lens_changes` instead, per view: a cascade into another view does
/// not count, as a foreign-key cascade did not. Plain bulk inserts are not
/// counted; no caller reads their number.
pub(crate) fn counted<T>(
    conn: &Connection,
    view: &str,
    write: impl FnOnce() -> rusqlite::Result<T>,
) -> rusqlite::Result<usize> {
    let read = || {
        conn.query_row("SELECT n FROM lens_changes WHERE view = ?1", [view], |r| {
            r.get::<_, i64>(0)
        })
    };
    let before = read()?;
    write()?;
    Ok((read()? - before) as usize)
}

/// Root rows a reader pinned at `pin` must not see because they were born
/// later. The `*_nonbase` indexes leave out live root rows, so these come
/// from `idx_*_root_born`; the literal `born > 1` lets SQLite use it.
fn pinned_root_rows(phys: &str, pin: i64) -> String {
    // `born > 1` keeps the partial `idx_*_root_born` usable (SQLite cannot
    // prove `born > pin` implies it); written after `born > {pin}`, so the
    // planner bounds its range by the pin. The other order bounded it by 1
    // and walked every root row a sync ever wrote, measured 7 ms a table.
    format!("SELECT rid FROM main.{phys} WHERE layer = {ROOT} AND born > {pin} AND born > 1")
}

/// The trigger context of a writing `mode`, `None` for [`LensMode::Read`].
/// A sync marks the layer mid-sync here, before any write, so no path of the
/// sync can write ahead of the mark.
///
/// Decided once per connection: pinning this layer (`create_child_layer`)
/// takes the store's exclusive lease, which a writer of it holds.
fn writer_ctx<'a>(
    conn: &Connection,
    layer: i64,
    ancestors: &'a str,
    mode: LensMode,
) -> rusqlite::Result<Option<Ctx<'a>>> {
    let (epoch, working): (i64, Option<i64>) = conn.query_row(
        "SELECT epoch, working_epoch FROM main.layers WHERE id = ?1",
        [layer],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(match mode {
        LensMode::Read => None,
        LensMode::Write => Some(Ctx {
            layer,
            ancestors,
            born: epoch,
            maxpin: 0,
            children: conn.query_row(
                "SELECT count(*) FROM main.layers WHERE parent_id = ?1 AND status = 'active'",
                [layer],
                |r| r.get(0),
            )?,
        }),
        LensMode::Sync => {
            // A sync that did not finish left its working epoch: rows it wrote
            // are born there, and this sync reconciles them at the same one.
            let born = working.unwrap_or(epoch + 1);
            conn.execute(
                "UPDATE main.layers SET working_epoch = ?2 WHERE id = ?1",
                [layer, born],
            )?;
            let maxpin = conn.query_row(
                "SELECT IFNULL(MAX(pin), 0) FROM main.layer_lens WHERE ancestor = ?1",
                [layer],
                |r| r.get(0),
            )?;
            Some(Ctx {
                layer,
                ancestors,
                born,
                maxpin,
                children: 0,
            })
        }
    })
}

/// The id of the layer of `branch` (`refs/heads/...`), `None` when the store
/// has no layer for it (it was never created, or the store was rebuilt).
pub(crate) fn branch_layer(conn: &Connection, branch: &str) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT id FROM main.layers WHERE branch = ?1",
        [branch],
        |r| r.get(0),
    )
    .optional()
}

/// The branch prefix that heads a daemon region: `refs/heads/buffer/<f>`.
pub const REGION_BRANCH_PREFIX: &str = "refs/heads/buffer/";

/// Whether `branch` (`refs/heads/...`) heads a daemon region.
pub fn is_region_head(branch: &str) -> bool {
    branch
        .strip_prefix(REGION_BRANCH_PREFIX)
        .is_some_and(|feature| !feature.is_empty())
}

/// The head of the daemon region of `branch`'s layer: the branch of the
/// nearest layer at or above it that [`is_region_head`], `Some(None)` for the
/// root region, `None` when the store has no layer for `branch`.
pub(crate) fn region_head(
    conn: &Connection,
    branch: &str,
) -> rusqlite::Result<Option<Option<String>>> {
    // Every layer from `branch` up to the root, nearest first.
    let chain: Vec<Option<String>> = conn
        .prepare(
            "WITH RECURSIVE up(id, branch, parent_id, depth) AS ( \
               SELECT id, branch, parent_id, 0 FROM main.layers WHERE branch = ?1 \
               UNION ALL \
               SELECT l.id, l.branch, l.parent_id, up.depth + 1 \
                 FROM main.layers l JOIN up ON l.id = up.parent_id) \
             SELECT branch FROM up ORDER BY depth",
        )?
        .query_map([branch], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok((!chain.is_empty()).then(|| {
        chain
            .into_iter()
            .flatten()
            .find(|branch| is_region_head(branch))
    }))
}

/// Build the lens of `layer` on `conn`; a writing `mode` also installs the
/// triggers. [`LensMode::Sync`] marks the layer mid-sync (`working_epoch`) and
/// returns the working epoch its rows are born at; the sync ends it with
/// `Store::finish_epoch`, and a sync that never does leaves the layer marked,
/// so no child pins it until a later sync, at the same working epoch, ends it.
///
/// Fails closed unless the store has `layer` as an active layer.
pub fn install(conn: &Connection, layer: i64, mode: LensMode) -> Result<Option<i64>, LensError> {
    let status: Option<String> = conn
        .query_row(
            "SELECT status FROM main.layers WHERE id = ?1",
            [layer],
            |r| r.get(0),
        )
        .optional()?;
    match status {
        None => return refused(layer, "the store has no such layer"),
        Some(status) if status != "active" => {
            return refused(layer, format!("the layer is {status}"));
        }
        Some(_) => {}
    }
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    let ancestors: Vec<(i64, i64)> = {
        let mut stmt = conn
            .prepare("SELECT ancestor, pin FROM main.layer_lens WHERE layer = ?1 ORDER BY depth")?;
        stmt.query_map([layer], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    let vis_p = vis("p", layer, &ancestors);
    let vis_h = vis("h", layer, &ancestors);
    let ancestor_list = ancestors
        .iter()
        .map(|(a, _)| a.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let ctx = writer_ctx(conn, layer, &ancestor_list, mode)?;
    // The exclusion tables are built once, here. A reader opens the main
    // database `immutable` and a writer outside a sync holds the store's
    // exclusive lease, so what they read cannot change afterwards. A sync
    // writes beside other layers' syncs and reads the WAL: their rows arrive
    // after this point, so its views and triggers also keep the rows written
    // since to its own chain by layer (an ancestor does not write during it:
    // layer locks).
    let chain = (mode == LensMode::Sync && !ancestors.is_empty())
        .then(|| format!("{layer}, {ancestor_list}"));

    for t in TABLES {
        // Read before the exclusion table is built, so every row up to it is
        // one that build saw.
        let mark = match &chain {
            Some(chain) => Some((
                chain.as_str(),
                conn.query_row(
                    &format!("SELECT IFNULL(MAX(rid), 0) FROM main.{}", t.phys),
                    [],
                    |r| r.get::<_, i64>(0),
                )?,
            )),
            None => None,
        };
        conn.execute_batch(&format!(
            "CREATE TEMP TABLE x_{view}(rid INTEGER PRIMARY KEY);\n\
             INSERT OR IGNORE INTO x_{view} SELECT p.rid FROM main.{phys} p \
               WHERE (p.layer <> {ROOT} OR p.died IS NOT NULL) AND NOT ({vis_p});\n\
             INSERT OR IGNORE INTO x_{view} SELECT h.rid FROM main.hidden h \
               WHERE h.tbl = {code} AND ({vis_h});\n",
            view = t.view,
            phys = t.phys,
            code = t.code,
        ))?;
        if let Some(&(_, pin)) = ancestors.iter().find(|(a, _)| *a == ROOT) {
            // The root starts at epoch 1 (schema), so a child pins it at 1 or
            // later; `born > 1` would keep epoch-1 rows visible to a pin of 0.
            if pin < 1 {
                return refused(layer, format!("it pins the root at epoch {pin}"));
            }
            conn.execute_batch(&format!(
                "INSERT OR IGNORE INTO x_{view} {};",
                pinned_root_rows(t.phys, pin),
                view = t.view
            ))?;
        }
        if t.view == "project_metadata" {
            conn.execute_batch(&format!(
                "INSERT OR IGNORE INTO x_project_metadata SELECT rid FROM main.l_project_metadata \
                 WHERE key IN ({LAYER_LOCAL_KEYS}) AND layer <> {layer};"
            ))?;
        }
        // A pinned layer's writer ends rows by marking them dead, which only
        // the exclusion table takes out of its view.
        let filtered = !ancestors.is_empty()
            || ctx.is_some_and(|c| c.maxpin > 0)
            || conn.query_row(
                &format!("SELECT EXISTS (SELECT 1 FROM x_{})", t.view),
                [],
                |r| r.get(0),
            )?;
        conn.execute_batch(&view_select(t, layer, filtered, mark))?;
    }
    if let Some(c) = ctx {
        conn.execute_batch(
            "CREATE TEMP TABLE lens_reuse(rid INTEGER PRIMARY KEY);
             CREATE TEMP TABLE lens_killed(rid INTEGER PRIMARY KEY);
             CREATE TEMP TABLE lens_changes(view TEXT PRIMARY KEY, n INTEGER NOT NULL) WITHOUT ROWID;",
        )?;
        for t in TABLES {
            conn.execute("INSERT INTO lens_changes VALUES (?1, 0)", [t.view])?;
        }
        for t in TABLES {
            let sql = if ancestors.is_empty() {
                root_triggers(t, c)
            } else {
                triggers(t, c)
            };
            conn.execute_batch(&sql)?;
        }
    }
    Ok((mode == LensMode::Sync)
        .then(|| ctx.map(|c| c.born))
        .flatten())
}

/// The physical fact tables, every one a layer's rows live in.
pub(crate) fn physical_tables() -> Vec<&'static str> {
    TABLES.iter().map(|t| t.phys).collect()
}

/// Rows collected per transaction by [`gc_dead_rows`].
/// ponytail: a fixed batch; derive it from the measured longest hold
/// (design S4, the G5 gate on 30,000 dead chunks) when that runs.
/// The crate's own tests use a tiny batch, so every collection and removal
/// they run crosses batch boundaries, a shared `born` included.
const GC_BATCH: usize = if cfg!(test) { 2 } else { 10_000 };

/// Delete the dead rows and dead hide records of `layer` that no pin on it
/// sees any more (design S4, G5), and what goes with them: the terms of a
/// dead chunk, and the hide records descendants hold on a deleted row. Returns
/// how many rows and records went.
///
/// A dead row `(born, died)` is still needed while some pin `p` on the layer
/// has `born <= p < died`; the layer itself never reads its dead rows. The
/// pins are the distinct `layer_lens.pin` of the layer, usually a handful, so
/// the test is a few integer comparisons on each candidate, which the
/// `*_nonbase` index yields without reading live rows. One transaction per
/// batch: an interrupted run leaves only harmless garbage the next one takes.
pub(crate) fn gc_dead_rows(conn: &Connection, layer: i64) -> rusqlite::Result<usize> {
    let pins: Vec<i64> = conn
        .prepare("SELECT DISTINCT pin FROM main.layer_lens WHERE ancestor = ?1 ORDER BY pin")?
        .query_map([layer], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let unseen = |alias: &str| {
        pins.iter()
            .map(|p| format!(" AND NOT ({alias}.born <= {p} AND {alias}.died > {p})"))
            .collect::<String>()
    };
    let mut gone = 0;
    for t in TABLES {
        let terms = if t.view == "chunks" {
            "DELETE FROM main.chunk_terms WHERE chunk_id IN (SELECT rid FROM temp.gc_rids);
"
        } else {
            ""
        };
        // The `(layer <> 1 OR died IS NOT NULL)` term is the `*_nonbase`
        // index's own condition, which lets SQLite use it for the root too.
        let unseen = unseen("p");
        gone += in_batches(conn, |from| {
            format!(
                "INSERT INTO temp.gc_rids SELECT p.rid, p.born FROM main.{phys} p \
                   WHERE (p.layer <> {ROOT} OR p.died IS NOT NULL) AND p.layer = {layer} \
                   AND p.born >= {from} AND p.died IS NOT NULL{unseen} \
                   ORDER BY p.born LIMIT {GC_BATCH};\n\
                 {terms}\
                 DELETE FROM main.hidden WHERE tbl = {code} \
                   AND rid IN (SELECT rid FROM temp.gc_rids);\n\
                 DELETE FROM main.{phys} WHERE rid IN (SELECT rid FROM temp.gc_rids);",
                phys = t.phys,
                code = t.code,
            )
        })?;
    }
    gone += conn.execute(
        &format!(
            "DELETE FROM main.hidden WHERE hidden.layer = ?1 AND hidden.died IS NOT NULL{}",
            unseen("hidden")
        ),
        [layer],
    )?;
    Ok(gone)
}

/// The child layers that pin `layer` (its descendants), as branch names.
pub(crate) fn descendants(conn: &Connection, layer: i64) -> rusqlite::Result<Vec<String>> {
    conn.prepare(
        "SELECT IFNULL(l.branch, '') FROM main.layer_lens v JOIN main.layers l ON l.id = v.layer \
         WHERE v.ancestor = ?1 ORDER BY l.id",
    )?
    .query_map([layer], |r| r.get(0))?
    .collect()
}

/// Remove `layer` from the store (design S4, G6) and return the ancestors it
/// pinned, whose dead rows only it may have kept: [`gc_dead_rows`] them next.
///
/// The layer is marked `removing` first, so from then on no lens opens it;
/// its rows, hide records, stats and pins then go in batches through the
/// `*_nonbase` indexes, and its `layers` row last. Every step deletes by
/// condition, so a run stopped anywhere is finished by running it again.
/// Refused for the root, and for a layer another layer pins.
pub(crate) fn remove_layer(conn: &Connection, layer: i64) -> Result<Vec<i64>, LensError> {
    if layer == ROOT {
        return refused(
            layer,
            "the root is the store; `semgraph uninit` in its worktree removes it",
        );
    }
    let children = descendants(conn, layer)?;
    if !children.is_empty() {
        let children = children
            .iter()
            .map(|b| b.strip_prefix("refs/heads/").unwrap_or(b))
            .collect::<Vec<_>>()
            .join(", ");
        return refused(
            layer,
            format!(
                "child layer(s) {children} build on it; remove them first, or move each onto \
                 another parent with `semgraph uninit --force` and `semgraph init --parent` in \
                 its worktree"
            ),
        );
    }
    conn.execute(
        "UPDATE main.layers SET status = 'removing' WHERE id = ?1",
        [layer],
    )?;
    let ancestors: Vec<i64> = conn
        .prepare("SELECT ancestor FROM main.layer_lens WHERE layer = ?1 ORDER BY depth")?
        .query_map([layer], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for t in TABLES {
        let terms = if t.view == "chunks" {
            "DELETE FROM main.chunk_terms WHERE chunk_id IN (SELECT rid FROM temp.gc_rids);\n"
        } else {
            ""
        };
        in_batches(conn, |from| {
            format!(
                "INSERT INTO temp.gc_rids SELECT rid, born FROM main.{phys} \
                   WHERE (layer <> {ROOT} OR died IS NOT NULL) AND layer = {layer} \
                   AND born >= {from} ORDER BY born LIMIT {GC_BATCH};\n\
                 {terms}\
                 DELETE FROM main.{phys} WHERE rid IN (SELECT rid FROM temp.gc_rids);",
                phys = t.phys,
            )
        })?;
    }
    let tx = crate::connection::TxScope::write(conn)?;
    tx.execute_batch(&format!(
        "DELETE FROM main.hidden WHERE layer = {layer};\n\
         DELETE FROM main.file_stats WHERE layer = {layer};\n\
         DELETE FROM main.layer_lens WHERE layer = {layer};\n\
         DELETE FROM main.layers WHERE id = {layer};"
    ))?;
    tx.commit()?;
    Ok(ancestors)
}

/// Run the batch `batch(from)` builds, which fills `temp.gc_rids` with at
/// most [`GC_BATCH`] `(rid, born)` of rows born at or after `from`, in `born`
/// order, and deletes what they name: one transaction at a time until a
/// batch comes up short. Returns how many rids it took.
///
/// Each batch starts where the last one ended (the highest `born` it took)
/// instead of at the layer's first row, so the rows a batch keeps (live, or
/// dead and still pinned) are walked once in all, not once per batch: the
/// `*_nonbase` index is `(layer, born, died)`, so the walk is a range seek.
/// Rows sharing the boundary `born` are seen again, at most one group.
fn in_batches(conn: &Connection, batch: impl Fn(i64) -> String) -> rusqlite::Result<usize> {
    conn.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS gc_rids(rid INTEGER PRIMARY KEY, born INTEGER NOT NULL);",
    )?;
    let mut gone = 0;
    // Not `i64::MIN`: SQLite reads that literal as a REAL.
    let mut from = i64::MIN + 1;
    loop {
        let tx = crate::connection::TxScope::write(conn)?;
        tx.execute_batch(&batch(from))?;
        let (n, last): (i64, Option<i64>) =
            tx.query_row("SELECT count(*), max(born) FROM temp.gc_rids", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?;
        tx.execute_batch("DELETE FROM temp.gc_rids;")?;
        tx.commit()?;
        let n = n as usize;
        gone += n;
        match last {
            Some(last) if n == GC_BATCH => from = last,
            _ => return Ok(gone),
        }
    }
}

/// Add a layer of `parent` for `branch`, checked out at `worktree` (design G1
/// step 2): its lens is the parent's, plus the parent pinned at its current
/// epoch.
/// The caller holds the store's exclusive lease, so the check that no layer
/// of the chain is mid-sync and the pin are one step no sync can enter.
///
/// A branch asking again (its link was lost, damaged or refused, or its
/// worktree was made again) gets its layer back, under the worktree path of
/// now. A branch that is a layer of another parent is refused:
/// moving a layer is `uninit` and `init --parent` again.
///
/// A new layer starts at epoch 1 like the root; its first sync writes at 2.
pub(crate) fn create_child_layer(
    conn: &Connection,
    branch: &str,
    worktree: &Path,
    parent: i64,
) -> Result<i64, LensError> {
    let worktree = worktree.to_string_lossy();
    let tx = crate::connection::TxScope::write(conn)?;
    let parent_epoch: Option<i64> = tx
        .query_row(
            "SELECT epoch FROM main.layers WHERE id = ?1 AND status = 'active'",
            [parent],
            |r| r.get(0),
        )
        .optional()?;
    let Some(parent_epoch) = parent_epoch else {
        return refused(parent, "the store has no such active layer to be a parent");
    };
    refuse_unfinished_chain(&tx, parent)?;
    let existing: Option<(i64, Option<i64>, String)> = tx
        .query_row(
            "SELECT id, parent_id, status FROM main.layers WHERE branch = ?1",
            [branch],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    match existing {
        Some((id, _, status)) if status == "removing" => {
            return refused(
                id,
                "this branch's old layer is still being removed; run `semgraph layers prune` \
                 in a worktree of the repository first",
            );
        }
        Some((id, Some(p), status)) if p == parent && status == "active" => {
            tx.execute(
                "UPDATE main.layers SET worktree = ?2 WHERE id = ?1",
                rusqlite::params![id, worktree],
            )?;
            tx.commit()?;
            return Ok(id);
        }
        Some((id, _, _)) => {
            return refused(
                id,
                "this branch is already a layer with another parent; run `semgraph uninit` \
                 there before choosing a new parent",
            );
        }
        None => {}
    }
    tx.execute(
        "INSERT INTO main.layers(branch, parent_id, epoch, status, worktree) \
         VALUES (?1, ?2, 1, 'active', ?3)",
        rusqlite::params![branch, parent, worktree],
    )?;
    let id = tx.last_insert_rowid();
    pin_chain(&tx, id, parent, parent_epoch)?;
    tx.commit()?;
    Ok(id)
}

/// Refuse to pin `parent` while it, or a layer it reads, is mid-sync: a pin
/// must name a finished epoch.
fn refuse_unfinished_chain(conn: &Connection, parent: i64) -> Result<(), LensError> {
    let dirty: Option<(i64, Option<String>)> = conn
        .query_row(
            "SELECT id, worktree FROM main.layers WHERE working_epoch IS NOT NULL AND (id = ?1 \
             OR id IN (SELECT ancestor FROM main.layer_lens WHERE layer = ?1)) \
             ORDER BY id LIMIT 1",
            [parent],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((dirty, path)) = dirty else {
        return Ok(());
    };
    // The root's worktree holds the store, so only a child's can be gone.
    refused(
        dirty,
        match path {
            Some(path) if !Path::new(&path).is_dir() => format!(
                "its last sync did not finish and its worktree {path} is gone, so it \
                 cannot be pinned; choose another parent with `semgraph init --parent`"
            ),
            Some(path) => format!(
                "its last sync did not finish, so it cannot be pinned; run `semgraph sync \
                 {path}` first"
            ),
            None => "its last sync did not finish, so it cannot be pinned; run `semgraph \
                     sync` in the root worktree first"
                .to_string(),
        },
    )
}

/// Give `layer` the lens of `parent` plus `parent` pinned at `parent_epoch`.
fn pin_chain(
    conn: &Connection,
    layer: i64,
    parent: i64,
    parent_epoch: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO main.layer_lens(layer, ancestor, pin, depth) \
         SELECT ?1, ancestor, pin, depth + 1 FROM main.layer_lens WHERE layer = ?2",
        [layer, parent],
    )?;
    conn.execute(
        "INSERT INTO main.layer_lens(layer, ancestor, pin, depth) VALUES (?1, ?2, ?3, 1)",
        [layer, parent, parent_epoch],
    )?;
    Ok(())
}

/// Drop what [`install`] put on `conn`: the views (their triggers go with
/// them), the exclusion tables and the writer's scratch tables. `install`
/// may then build the lens again, as for a connection just opened.
pub(crate) fn uninstall(conn: &Connection) -> rusqlite::Result<()> {
    let mut sql = String::new();
    for t in TABLES {
        sql += &format!(
            "DROP VIEW IF EXISTS temp.{view};\nDROP TABLE IF EXISTS temp.x_{view};\n",
            view = t.view
        );
    }
    sql += "DROP TABLE IF EXISTS temp.lens_reuse;\n\
            DROP TABLE IF EXISTS temp.lens_killed;\n\
            DROP TABLE IF EXISTS temp.lens_changes;\n";
    conn.execute_batch(&sql)
}

/// Reset `layer` to what a layer just created on its parent is, keeping its
/// id: on its parent as it now is when `repin` (re-anchoring, design S4, G4,
/// step T1), on its current pins otherwise (redoing a sync that did not
/// finish, S9.1b). The full sync that follows then writes exactly what the
/// branch changes against what the layer is pinned on.
///
/// In one transaction: when `repin`, the parent's chain must have no
/// unfinished sync (a pin names a finished epoch); the layer's stats go, so
/// the sync hashes the whole tree; every live row and hide record of the
/// layer ends at the working epoch `born` (it dies where a pin of a
/// descendant sees it, born at or before `maxpin`, and goes otherwise, as a
/// sync would end it); and, when `repin`, the chain is pinned again like
/// [`create_child_layer`] pins it.
///
/// The caller is the layer's sync, under the sync lock, with its lens of the
/// old chain still installed (its `lens_killed` scratch table is used); it
/// [`uninstall`]s and installs the lens again afterwards.
pub(crate) fn reset_layer(
    conn: &Connection,
    layer: i64,
    born: i64,
    repin: bool,
) -> Result<(), LensError> {
    let parent: Option<i64> = conn.query_row(
        "SELECT parent_id FROM main.layers WHERE id = ?1",
        [layer],
        |r| r.get(0),
    )?;
    let Some(parent) = parent else {
        return refused(layer, "the root has no parent to be reset on");
    };
    let tx = crate::connection::TxScope::write(conn)?;
    if repin {
        refuse_unfinished_chain(&tx, parent)?;
    }
    let maxpin: i64 = tx.query_row(
        "SELECT IFNULL(MAX(pin), 0) FROM main.layer_lens WHERE ancestor = ?1",
        [layer],
        |r| r.get(0),
    )?;
    let c = Ctx {
        layer,
        ancestors: "",
        born,
        maxpin,
        children: 0,
    };
    let mut sql = format!("DELETE FROM main.file_stats WHERE layer = {layer};\n");
    for t in TABLES {
        sql += &end_own(t, &format!("p.layer = {layer} AND p.died IS NULL"), c);
    }
    if maxpin > 0 {
        sql += &format!(
            "UPDATE main.hidden SET died = {born} \
             WHERE layer = {layer} AND died IS NULL AND born <= {maxpin};\n"
        );
    }
    sql += &format!("DELETE FROM main.hidden WHERE layer = {layer} AND died IS NULL;\n");
    if repin {
        sql += &format!("DELETE FROM main.layer_lens WHERE layer = {layer};\n");
    }
    tx.execute_batch(&sql)?;
    if repin {
        let parent_epoch: i64 = tx.query_row(
            "SELECT epoch FROM main.layers WHERE id = ?1",
            [parent],
            |r| r.get(0),
        )?;
        pin_chain(&tx, layer, parent, parent_epoch)?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::BASE_SCHEMA;

    fn open(path: &std::path::Path, layer: i64) -> Connection {
        let conn = Connection::open(path).unwrap();
        install(&conn, layer, LensMode::Write).unwrap();
        conn
    }

    fn count(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |row| row.get(0)).unwrap()
    }

    fn node(conn: &Connection, id: &str, name: &str) {
        conn.execute(
            "INSERT INTO nodes (id, kind, name, qualified_name, file_path, language, start_line, \
             end_line, start_column, end_column, updated_at) \
             VALUES (?1, 'function', ?2, ?2, 'f.ts', 'typescript', 1, 1, 0, 0, 0)",
            [id, name],
        )
        .unwrap();
    }

    const EDGE: &str = "INSERT OR IGNORE INTO edges(source, target, kind, line, col) \
                        VALUES ('a', 'b', 'calls', 3, 4)";

    /// A child that re-resolves a reference
    /// and produces an edge with the identity of a parent edge sees ONE row.
    #[test]
    fn child_edge_with_the_identity_of_a_parent_edge_is_one_row() {
        let dir = std::env::temp_dir().join(format!("lens-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite");
        {
            let setup = Connection::open(&path).unwrap();
            setup.execute_batch(BASE_SCHEMA).unwrap();
        }
        let root = open(&path, 1);
        node(&root, "a", "alpha");
        node(&root, "b", "beta");
        root.execute(EDGE, []).unwrap();
        root.execute(
            "INSERT INTO layers(id, branch, parent_id, epoch, status) VALUES (2, 't', 1, 0, 'active')",
            [],
        )
        .unwrap();
        root.execute("INSERT INTO layer_lens VALUES (2, 1, 1, 1)", [])
            .unwrap();

        let child = open(&path, 2);
        assert_eq!(count(&child, "SELECT count(*) FROM edges"), 1);

        // The parent's edge is still visible: the guarded insert refuses the twin.
        child.execute(EDGE, []).unwrap();
        assert_eq!(count(&child, "SELECT count(*) FROM edges"), 1);
        assert_eq!(
            count(&child, "SELECT count(*) FROM l_edges WHERE layer = 2"),
            0
        );

        // Re-resolution to the same edge: the child hides the parent's edge,
        // and the identical re-insert brings that row back (no copy).
        child
            .execute("DELETE FROM edges WHERE source = 'a'", [])
            .unwrap();
        assert_eq!(count(&child, "SELECT count(*) FROM edges"), 0);
        child.execute(EDGE, []).unwrap();
        child.execute(EDGE, []).unwrap();
        assert_eq!(
            count(
                &child,
                "SELECT count(*) FROM edges WHERE source = 'a' AND target = 'b'"
            ),
            1
        );
        assert_eq!(
            count(&child, "SELECT count(*) FROM l_edges WHERE layer = 2"),
            0
        );
        assert_eq!(
            count(
                &child,
                "SELECT count(*) FROM hidden WHERE tbl = 2 AND layer = 2"
            ),
            0
        );

        // Re-resolution to the same identity with other metadata: the child
        // writes its own row once, the parent's stays hidden.
        child
            .execute("DELETE FROM edges WHERE source = 'a'", [])
            .unwrap();
        let changed = "INSERT OR IGNORE INTO edges(source, target, kind, metadata, line, col) \
                       VALUES ('a', 'b', 'calls', '{\"confidence\":0.9}', 3, 4)";
        child.execute(changed, []).unwrap();
        child.execute(changed, []).unwrap();
        assert_eq!(
            count(
                &child,
                "SELECT count(*) FROM edges WHERE source = 'a' AND target = 'b'"
            ),
            1
        );
        assert_eq!(
            count(
                &child,
                "SELECT count(*) FROM edges WHERE metadata = '{\"confidence\":0.9}'"
            ),
            1
        );
        assert_eq!(
            count(&child, "SELECT count(*) FROM l_edges WHERE layer = 2"),
            1
        );
        assert_eq!(
            count(
                &child,
                "SELECT count(*) FROM hidden WHERE tbl = 2 AND layer = 2"
            ),
            1
        );

        // The parent is untouched.
        let root_again = open(&path, 1);
        assert_eq!(count(&root_again, "SELECT count(*) FROM edges"), 1);
        assert_eq!(
            count(
                &root_again,
                "SELECT count(*) FROM l_edges WHERE layer = 1 AND died IS NULL"
            ),
            1
        );

        // Renaming a parent's node in the child: FTS joined by rowid finds the
        // new row once and the stale parent row not at all.
        child
            .execute("UPDATE nodes SET name = 'gamma' WHERE id = 'a'", [])
            .unwrap();
        let fts = |conn: &Connection, term: &str| {
            count(
                conn,
                &format!(
                    "SELECT count(*) FROM nodes_fts JOIN nodes ON nodes.rowid = nodes_fts.rowid \
                     WHERE nodes_fts MATCH 'name:{term}'"
                ),
            )
        };
        assert_eq!((fts(&child, "gamma"), fts(&child, "alpha")), (1, 0));
        // A lens is built when the connection opens; a new connection sees the
        // child's rows excluded.
        let root_fresh = open(&path, 1);
        assert_eq!(
            (fts(&root_fresh, "gamma"), fts(&root_fresh, "alpha")),
            (0, 1)
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    const REF: &str = "INSERT INTO unresolved_refs(from_node_id, reference_name, reference_kind, line, col, \
                       file_path, language) VALUES ('a', 'beta', 'calls', 3, 4, 'f.ts', 'typescript')";

    /// A root with nodes `a`, `b`, two identical unresolved refs and one
    /// resolved ref; layers 2 and 3 are its children.
    fn layered(tag: &str) -> (std::path::PathBuf, Connection) {
        let dir = std::env::temp_dir().join(format!("lens-reuse-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite");
        Connection::open(&path)
            .unwrap()
            .execute_batch(BASE_SCHEMA)
            .unwrap();
        let root = open(&path, 1);
        node(&root, "a", "alpha");
        node(&root, "b", "beta");
        root.execute(REF, []).unwrap();
        root.execute(REF, []).unwrap();
        root.execute(
            "INSERT INTO resolved_refs(id, from_node_id, reference_name, reference_kind, line, col, \
             file_path, language) VALUES (7, 'a', 'gamma', 'calls', 5, 6, 'f.ts', 'typescript')",
            [],
        )
        .unwrap();
        for layer in [2, 3] {
            root.execute(
                "INSERT INTO layers(id, branch, parent_id, epoch, status) VALUES (?1, ?2, 1, 0, 'active')",
                rusqlite::params![layer, format!("t{layer}")],
            )
            .unwrap();
            root.execute("INSERT INTO layer_lens VALUES (?1, 1, 1, 1)", [layer])
                .unwrap();
        }
        (dir, root)
    }

    /// A root with no child layers (so not frozen), nodes `a`, `b` and one
    /// unresolved ref: the lens every index is opened with.
    fn unlayered(tag: &str) -> (std::path::PathBuf, Connection) {
        let dir = std::env::temp_dir().join(format!("lens-root-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite");
        Connection::open(&path)
            .unwrap()
            .execute_batch(BASE_SCHEMA)
            .unwrap();
        let root = open(&path, 1);
        node(&root, "a", "alpha");
        node(&root, "b", "beta");
        root.execute(REF, []).unwrap();
        (dir, root)
    }

    /// A sync's connection to `layer`, and the working epoch it writes at.
    fn sync(path: &std::path::Path, layer: i64) -> (Connection, i64) {
        let conn = Connection::open(path).unwrap();
        let w = install(&conn, layer, LensMode::Sync).unwrap().unwrap();
        (conn, w)
    }

    /// What `Store::finish_epoch` does for a sync that changed content.
    fn finish(conn: &Connection, layer: i64, w: i64) {
        conn.execute(
            "UPDATE layers SET epoch = ?2, working_epoch = NULL WHERE id = ?1",
            [layer, w],
        )
        .unwrap();
    }

    fn invariants(path: &std::path::Path) {
        crate::test_support::check_layer_invariants(path).unwrap();
    }

    fn names(conn: &Connection) -> Vec<String> {
        conn.prepare("SELECT name FROM nodes ORDER BY name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    /// The TEMP objects of `conn`'s lens, by type and name.
    fn temp_objects(conn: &Connection) -> Vec<(String, String)> {
        conn.prepare("SELECT type, name FROM sqlite_temp_master ORDER BY type, name")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    /// S9.1b: redoing a child's sync resets it on the pins it has, not on its
    /// parent as it now is: the layer sees its pinned parent state again and
    /// none of its own rows, while a root that moved since stays out of view.
    #[test]
    fn resetting_a_child_to_its_pins_keeps_its_pins() {
        let (dir, _root) = layered("reset-pins");
        let path = dir.join("db.sqlite");
        let (child, w) = sync(&path, 2);
        node(&child, "c", "gamma");
        child
            .execute("DELETE FROM nodes WHERE id = 'b'", [])
            .unwrap();
        finish(&child, 2, w);
        drop(child);
        let (root, w) = sync(&path, 1);
        node(&root, "d", "delta");
        finish(&root, 1, w);
        drop(root);

        let (child, w) = sync(&path, 2);
        assert_eq!(names(&child), ["alpha", "gamma"]);
        reset_layer(&child, 2, w, false).unwrap();
        uninstall(&child).unwrap();
        install(&child, 2, LensMode::Sync).unwrap();
        assert_eq!(
            names(&child),
            ["alpha", "beta"],
            "its pin, not the root's new rows"
        );
        assert_eq!(
            count(
                &child,
                "SELECT pin FROM layer_lens WHERE layer = 2 AND ancestor = 1"
            ),
            1
        );
        finish(&child, 2, w);
        invariants(&path);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Design S4, G4 (T1): a buffer with a ticket re-anchors on a root that
    /// moved. The buffer then sees the root's new state and none of its own
    /// rows; the ticket sees exactly what it pinned. The lens built again on
    /// the same connection has exactly the objects of a fresh one.
    #[test]
    fn reanchoring_a_buffer_leaves_its_ticket_alone() {
        let (dir, _root) = layered("reanchor");
        let path = dir.join("db.sqlite");
        // Layer 3 becomes a ticket of buffer 2.
        let root = open(&path, 1);
        root.execute_batch(
            "UPDATE layers SET parent_id = 2, epoch = 1 WHERE id = 3;
             UPDATE layers SET epoch = 1 WHERE id = 2;
             INSERT INTO layer_lens VALUES (3, 2, 1, 1);
             UPDATE layer_lens SET depth = 2 WHERE layer = 3 AND ancestor = 1;",
        )
        .unwrap();
        // The buffer renames `a` and deletes `b` (a hide record) at epoch 2.
        let (buffer, w) = sync(&path, 2);
        buffer
            .execute("UPDATE nodes SET name = 'alpha2' WHERE id = 'a'", [])
            .unwrap();
        buffer
            .execute("DELETE FROM nodes WHERE id = 'b'", [])
            .unwrap();
        finish(&buffer, 2, w);
        assert_eq!(names(&open(&path, 2)), ["alpha2"]);
        // The ticket pinned the buffer at 1: it still sees the root's rows.
        assert_eq!(names(&open(&path, 3)), ["alpha", "beta"]);
        root.execute(
            "UPDATE layer_lens SET pin = 2 WHERE layer = 3 AND ancestor = 2",
            [],
        )
        .unwrap();
        let ticket_before = open(&path, 3);
        let (ticket_names, ticket_refs) = (
            names(&ticket_before),
            count(&ticket_before, "SELECT count(*) FROM unresolved_refs"),
        );
        assert_eq!(ticket_names, ["alpha2"]);

        // The root moves on: `c` is new.
        let (root_sync, w) = sync(&path, 1);
        node(&root_sync, "c", "gamma");
        finish(&root_sync, 1, w);

        let (buffer, w) = sync(&path, 2);
        let fresh = temp_objects(&buffer);
        reset_layer(&buffer, 2, w, true).unwrap();
        uninstall(&buffer).unwrap();
        assert!(temp_objects(&buffer).is_empty());
        install(&buffer, 2, LensMode::Sync).unwrap();
        assert_eq!(temp_objects(&buffer), fresh);
        assert_eq!(names(&buffer), ["alpha", "beta", "gamma"]);
        assert_eq!(
            count(
                &buffer,
                "SELECT pin FROM layer_lens WHERE layer = 2 AND ancestor = 1"
            ),
            2
        );
        finish(&buffer, 2, w);

        let ticket = open(&path, 3);
        assert_eq!(names(&ticket), ticket_names);
        assert_eq!(
            count(&ticket, "SELECT count(*) FROM unresolved_refs"),
            ticket_refs
        );
        invariants(&path);

        // The buffer's rows the ticket pins stay through a collection.
        gc_dead_rows(&root, 2).unwrap();
        gc_dead_rows(&root, 1).unwrap();
        assert_eq!(names(&open(&path, 3)), ticket_names);

        // The root cannot re-anchor; a refused reset writes nothing.
        assert!(matches!(
            reset_layer(&root, 1, 9, true),
            Err(LensError::Layer { .. })
        ));
        invariants(&path);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Design S4, G5, batched: more dead rows than a batch takes, all born at
    /// the same epoch and behind a dead row a pin still sees, all go, each
    /// batch picking up where the last ended (the tests' batch is 2).
    #[test]
    fn collecting_crosses_batches_of_one_epoch() {
        let (dir, _root) = layered("gc-batches");
        let path = dir.join("db.sqlite");
        let ids = ["c1", "c2", "c3", "c4", "c5"];
        let (root, w) = sync(&path, 1);
        for id in ids {
            node(&root, id, id);
        }
        root.execute("DELETE FROM nodes WHERE id = 'a'", [])
            .unwrap();
        finish(&root, 1, w);
        // Layer 3 sees the new rows; layer 2 still sees `a`, dead since 2.
        root.execute("UPDATE layer_lens SET pin = 2 WHERE layer = 3", [])
            .unwrap();
        let (root, w) = sync(&path, 1);
        for id in ids {
            root.execute("DELETE FROM nodes WHERE id = ?1", [id])
                .unwrap();
        }
        finish(&root, 1, w);
        root.execute("UPDATE layer_lens SET pin = 3 WHERE layer = 3", [])
            .unwrap();
        let dead = |sql: &str| count(&root, sql);
        assert_eq!(
            dead("SELECT count(*) FROM l_nodes WHERE layer = 1 AND died = 3"),
            5
        );
        gc_dead_rows(&root, 1).unwrap();
        assert_eq!(
            dead("SELECT count(*) FROM l_nodes WHERE layer = 1 AND died IS NOT NULL AND born = 2"),
            0
        );
        assert_eq!(names(&open(&path, 2)), ["alpha", "beta"]);
        assert_eq!(names(&open(&path, 3)), ["beta"]);
        invariants(&path);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Design S4, G5: a dead row goes once no pin on its layer sees it, with
    /// the hide records on it and the FTS entry; until then it stays.
    #[test]
    fn collecting_dead_rows_keeps_what_a_pin_sees() {
        let (dir, _root) = layered("gc");
        let path = dir.join("db.sqlite");
        // Layer 2 hides the root's `b` at its pin.
        open(&path, 2)
            .execute("DELETE FROM nodes WHERE id = 'b'", [])
            .unwrap();
        let b = count(&open(&path, 1), "SELECT rowid FROM nodes WHERE id = 'b'");
        let (root, w) = sync(&path, 1);
        root.execute("DELETE FROM nodes WHERE id = 'a'", [])
            .unwrap();
        root.execute("UPDATE nodes SET name = 'beta2' WHERE id = 'b'", [])
            .unwrap();
        finish(&root, 1, w);
        let dead = |conn: &Connection| {
            count(
                conn,
                "SELECT count(*) FROM l_nodes WHERE layer = 1 AND died IS NOT NULL",
            )
        };
        assert_eq!(dead(&root), 2);
        let refs_before = count(&root, "SELECT count(*) FROM l_unresolved_refs");

        // Layer 3 moves to the new epoch; layer 2 still pins 1.
        root.execute("UPDATE layer_lens SET pin = 2 WHERE layer = 3", [])
            .unwrap();
        assert_eq!(gc_dead_rows(&root, 1).unwrap(), 0);
        assert_eq!(names(&open(&path, 2)), ["alpha"]);
        assert_eq!(names(&open(&path, 3)), ["beta2"]);
        assert_eq!(
            count(&root, "SELECT count(*) FROM l_unresolved_refs"),
            refs_before
        );

        // Nobody pins 1 any more: every dead row goes, its FTS entry and the
        // hide record layer 2 held on `b` with it.
        root.execute("UPDATE layer_lens SET pin = 2 WHERE layer = 2", [])
            .unwrap();
        assert!(gc_dead_rows(&root, 1).unwrap() >= 3);
        assert_eq!(dead(&root), 0);
        assert_eq!(
            count(
                &root,
                "SELECT count(*) FROM l_unresolved_refs WHERE died IS NOT NULL"
            ),
            0
        );
        assert_eq!(
            count(
                &root,
                &format!("SELECT count(*) FROM hidden WHERE rid = {b}")
            ),
            0
        );
        assert_eq!(
            count(
                &root,
                "SELECT count(*) FROM nodes_fts WHERE nodes_fts MATCH 'name:alpha'"
            ),
            0
        );
        assert_eq!(names(&open(&path, 3)), ["beta2"]);
        assert_eq!(gc_dead_rows(&root, 1).unwrap(), 0);
        invariants(&path);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Design S3: the root syncs while children pin it. Rows a pin sees die
    /// instead of going, so the child keeps exactly what it pinned; the root
    /// sees its new state, FTS included; a row nobody pins goes for good.
    #[test]
    fn a_pinned_root_syncs_and_its_children_keep_their_pin() {
        let (dir, _root) = layered("epoch");
        let path = dir.join("db.sqlite");
        let (root, w) = sync(&path, 1);
        assert_eq!(w, 2);
        assert_eq!(
            count(&root, "SELECT working_epoch FROM layers WHERE id = 1"),
            2
        );
        root.execute("DELETE FROM nodes WHERE id = 'a'", [])
            .unwrap();
        root.execute("UPDATE nodes SET name = 'beta2' WHERE id = 'b'", [])
            .unwrap();
        node(&root, "c", "gamma");
        assert_eq!(names(&root), ["beta2", "gamma"]);
        finish(&root, 1, w);

        let fts = |conn: &Connection, term: &str| {
            count(
                conn,
                &format!(
                    "SELECT count(*) FROM nodes_fts JOIN nodes ON nodes.rowid = nodes_fts.rowid \
                     WHERE nodes_fts MATCH 'name:{term}'"
                ),
            )
        };
        let root = open(&path, 1);
        assert_eq!(names(&root), ["beta2", "gamma"]);
        assert_eq!((fts(&root, "alpha"), fts(&root, "beta2")), (0, 1));
        assert_eq!(count(&root, "SELECT count(*) FROM unresolved_refs"), 0);
        assert_eq!(count(&root, "SELECT count(*) FROM resolved_refs"), 0);
        for layer in [2, 3] {
            let child = open(&path, layer);
            assert_eq!(names(&child), ["alpha", "beta"], "layer {layer}");
            assert_eq!((fts(&child, "alpha"), fts(&child, "gamma")), (1, 0));
            assert_eq!(count(&child, "SELECT count(*) FROM unresolved_refs"), 2);
            assert_eq!(count(&child, "SELECT count(*) FROM resolved_refs"), 1);
        }
        assert_eq!(
            count(&root, "SELECT count(*) FROM l_nodes WHERE died = 2"),
            2,
            "a and the old b died at 2"
        );
        invariants(&path);

        // A row born after every pin is deleted, and updated in place.
        let (root, w) = sync(&path, 1);
        assert_eq!(w, 3);
        root.execute("DELETE FROM nodes WHERE id = 'c'", [])
            .unwrap();
        root.execute("UPDATE nodes SET name = 'beta3' WHERE id = 'b'", [])
            .unwrap();
        finish(&root, 1, w);
        assert_eq!(
            count(&root, "SELECT count(*) FROM l_nodes WHERE id = 'c'"),
            0
        );
        assert_eq!(
            count(&root, "SELECT count(*) FROM l_nodes WHERE id = 'b'"),
            2
        );
        assert_eq!(names(&open(&path, 1)), ["beta3"]);
        assert_eq!(names(&open(&path, 2)), ["alpha", "beta"]);
        invariants(&path);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A pinned root's sync re-derives rows and most come back unchanged:
    /// the root brings its own row back instead of leaving a dead twin for
    /// every pin to keep (S8, measure 6). One row per insert keeps
    /// multiplicity; a changed row still dies, and the children see what they
    /// pinned throughout.
    #[test]
    fn a_pinned_root_brings_back_the_rows_its_sync_rewrites_unchanged() {
        let (dir, _root) = layered("revive");
        let path = dir.join("db.sqlite");
        let rid_a = "SELECT rid FROM l_nodes WHERE id = 'a'";
        let before = count(&open(&path, 1), rid_a);
        let (root, w) = sync(&path, 1);
        // `a` goes (with its two refs, by cascade) and comes back unchanged,
        // with three refs; `7` comes back unchanged; `b` comes back renamed.
        root.execute("DELETE FROM nodes WHERE id IN ('a', 'b')", [])
            .unwrap();
        root.execute("DELETE FROM resolved_refs WHERE id = 7", [])
            .unwrap();
        node(&root, "a", "alpha");
        node(&root, "b", "beta2");
        for _ in 0..3 {
            root.execute(REF, []).unwrap();
        }
        root.execute(
            "INSERT INTO resolved_refs(id, from_node_id, reference_name, reference_kind, line, col, \
             file_path, language) VALUES (7, 'a', 'gamma', 'calls', 5, 6, 'f.ts', 'typescript')",
            [],
        )
        .unwrap();
        assert_eq!(names(&root), ["alpha", "beta2"]);
        assert_eq!(count(&root, "SELECT count(*) FROM unresolved_refs"), 3);
        assert_eq!(count(&root, "SELECT count(*) FROM resolved_refs"), 1);
        finish(&root, 1, w);

        let dead = |table: &str| {
            count(
                &root,
                &format!("SELECT count(*) FROM {table} WHERE died IS NOT NULL"),
            )
        };
        assert_eq!(dead("l_nodes"), 1, "only the old b died");
        assert_eq!(dead("l_unresolved_refs"), 0);
        assert_eq!(dead("l_resolved_refs"), 0);
        assert_eq!(count(&root, rid_a), before, "a is the same row");
        assert_eq!(
            count(
                &root,
                "SELECT count(*) FROM l_unresolved_refs WHERE layer = 1"
            ),
            3,
            "two brought back, one new"
        );
        let root = open(&path, 1);
        assert_eq!(names(&root), ["alpha", "beta2"]);
        assert_eq!(count(&root, "SELECT count(*) FROM unresolved_refs"), 3);
        let fts = "SELECT count(*) FROM nodes_fts JOIN nodes ON nodes.rowid = nodes_fts.rowid \
                   WHERE nodes_fts MATCH 'name:alpha'";
        assert_eq!(count(&root, fts), 1);
        for layer in [2, 3] {
            let child = open(&path, layer);
            assert_eq!(names(&child), ["alpha", "beta"], "layer {layer}");
            assert_eq!(count(&child, "SELECT count(*) FROM unresolved_refs"), 2);
            assert_eq!(count(&child, "SELECT count(*) FROM resolved_refs"), 1);
            assert_eq!(count(&child, fts), 1);
        }
        invariants(&path);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Only a row that died at THIS sync's epoch comes back. One that died at
    /// an earlier sync is gone for every pin since: a later identical insert
    /// is a new row, born now, which a child pinned in between does not see.
    #[test]
    fn a_row_an_earlier_sync_ended_is_not_brought_back() {
        let (dir, _root) = layered("revive-old");
        let path = dir.join("db.sqlite");
        let (root, w) = sync(&path, 1);
        root.execute("DELETE FROM nodes WHERE id = 'b'", [])
            .unwrap();
        finish(&root, 1, w);
        // Layer 3 moves up to the epoch where `b` is gone; layer 2 stays at 1.
        root.execute("UPDATE layer_lens SET pin = ?1 WHERE layer = 3", [w])
            .unwrap();
        let old_b = "SELECT rid FROM l_nodes WHERE id = 'b'";
        let old_rid = count(&root, old_b);

        let (root, w2) = sync(&path, 1);
        node(&root, "b", "beta");
        finish(&root, 1, w2);

        assert_eq!(
            count(
                &root,
                &format!("SELECT died FROM l_nodes WHERE rid = {old_rid}")
            ),
            w,
            "the row that died earlier stays dead"
        );
        assert_eq!(
            count(
                &root,
                "SELECT born FROM l_nodes WHERE id = 'b' AND died IS NULL"
            ),
            w2,
            "the insert is a new row"
        );
        assert_eq!(names(&open(&path, 1)), ["alpha", "beta"]);
        assert_eq!(
            names(&open(&path, 2)),
            ["alpha", "beta"],
            "pinned before b died"
        );
        assert_eq!(names(&open(&path, 3)), ["alpha"], "pinned while b was gone");
        invariants(&path);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A child's lens finds the root rows born after its pin by that pin, not
    /// by walking every root row a sync wrote since epoch 1 (S8, measure 11:
    /// 7 ms a table on anhduong-academy, every connection). Counted in VM
    /// steps of the bundled SQLite, so the planner's choice is what is tested.
    #[test]
    fn rows_born_after_a_pin_are_found_by_the_pin() {
        let (dir, root) = layered("bornpin");
        root.execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000) \
             INSERT INTO l_edges(source, target, kind, line, col, layer, born) \
             SELECT 'a', 'b', 'calls', i, 0, 1, 2 FROM n;",
        )
        .unwrap();
        let mut stmt = root.prepare(&pinned_root_rows("l_edges", 5)).unwrap();
        assert_eq!(stmt.query_map([], |_| Ok(())).unwrap().count(), 0);
        let steps = stmt.get_status(rusqlite::StatementStatus::VmStep);
        assert!(
            steps < 50,
            "{steps} VM steps: the search walked rows born before the pin"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// R3-5 of the design review: the parent re-resolves a reference while a
    /// child pins the old epoch. The dead row and the live one share the id;
    /// each layer sees exactly one.
    #[test]
    fn parent_reresolves_ref_while_child_pins_old_epoch() {
        let (dir, _root) = layered("reresolve");
        let path = dir.join("db.sqlite");
        let (root, w) = sync(&path, 1);
        root.execute("DELETE FROM resolved_refs WHERE id = 7", [])
            .unwrap();
        root.execute(
            "INSERT INTO resolved_refs(id, from_node_id, reference_name, reference_kind, line, col, \
             file_path, language) VALUES (7, 'a', 'gamma', 'calls', 9, 9, 'f.ts', 'typescript')",
            [],
        )
        .unwrap();
        finish(&root, 1, w);
        assert_eq!(
            count(&root, "SELECT count(*) FROM l_resolved_refs WHERE id = 7"),
            2
        );
        let line = "SELECT line FROM resolved_refs WHERE id = 7";
        assert_eq!(count(&open(&path, 1), line), 9);
        assert_eq!(count(&open(&path, 2), line), 5);
        invariants(&path);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Contract the vector segment relies on (ARCHITECT 3.1): a root chunk
    /// that dies while a child pins it stays, with its terms; the child still
    /// finds it by term, the root does not.
    #[test]
    fn a_dead_root_chunk_keeps_its_terms_for_the_pin() {
        let (dir, root) = layered("chunk");
        let path = dir.join("db.sqlite");
        root.execute(FILE, []).unwrap();
        root.execute(
            "INSERT INTO chunk_files (path, content_hash) VALUES ('f.ts', 'h')",
            [],
        )
        .unwrap();
        root.execute(
            "INSERT INTO chunks(file_path, start_line, end_line, token_count, vec) \
             VALUES ('f.ts', 1, 2, 3, x'')",
            [],
        )
        .unwrap();
        let id = count(&root, "SELECT id FROM chunks");
        root.execute("INSERT INTO chunk_terms VALUES (?1, 'needle', 1)", [id])
            .unwrap();

        let (root, w) = sync(&path, 1);
        root.execute("DELETE FROM chunk_files WHERE path = 'f.ts'", [])
            .unwrap();
        finish(&root, 1, w);
        let found = "SELECT count(*) FROM chunk_terms t JOIN chunks c ON c.id = t.chunk_id \
                     WHERE t.term = 'needle'";
        assert_eq!(count(&open(&path, 1), found), 0);
        assert_eq!(count(&open(&path, 2), found), 1);
        assert_eq!(
            count(&root, "SELECT count(*) FROM l_chunks WHERE died = 2"),
            1
        );
        invariants(&path);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Versioned hides: a buffer hides a root row after a ticket pinned it,
    /// and the ticket still sees the row; un-hiding and hiding again leaves
    /// one live hide record per rid.
    #[test]
    fn a_buffer_hide_after_the_pin_leaves_the_ticket_alone() {
        let (dir, root) = layered("hide");
        let path = dir.join("db.sqlite");
        // Layer 2 is the buffer, at epoch 1; layer 3 a ticket on it.
        root.execute_batch(
            "UPDATE layers SET epoch = 1 WHERE id = 2;
             UPDATE layers SET parent_id = 2 WHERE id = 3;
             DELETE FROM layer_lens WHERE layer = 3;
             INSERT INTO layer_lens VALUES (3, 2, 1, 1), (3, 1, 1, 2);",
        )
        .unwrap();
        let seen = "SELECT count(*) FROM resolved_refs WHERE id = 7";
        let (buffer, w) = sync(&path, 2);
        assert_eq!(w, 2);
        buffer
            .execute("DELETE FROM resolved_refs WHERE id = 7", [])
            .unwrap();
        finish(&buffer, 2, w);
        assert_eq!(count(&open(&path, 2), seen), 0);
        assert_eq!(count(&open(&path, 3), seen), 1);

        // A second ticket pins the buffer at 2, where the row is hidden.
        root.execute_batch(
            "INSERT INTO layers(id, branch, parent_id, epoch, status) VALUES (4, 't4', 2, 1, 'active');
             INSERT INTO layer_lens VALUES (4, 2, 2, 1), (4, 1, 1, 2);",
        )
        .unwrap();
        let (buffer, w) = sync(&path, 2);
        assert_eq!(w, 3);
        // The identical row comes back (un-hide), then goes again.
        buffer
            .execute(
                "INSERT INTO resolved_refs(id, from_node_id, reference_name, reference_kind, line, \
                 col, file_path, language) VALUES (7, 'a', 'gamma', 'calls', 5, 6, 'f.ts', 'typescript')",
                [],
            )
            .unwrap();
        assert_eq!(count(&buffer, seen), 1);
        assert_eq!(
            count(
                &buffer,
                "SELECT count(*) FROM l_resolved_refs WHERE layer = 2"
            ),
            0
        );
        buffer
            .execute("DELETE FROM resolved_refs WHERE id = 7", [])
            .unwrap();
        finish(&buffer, 2, w);
        assert_eq!(
            count(
                &buffer,
                "SELECT count(*) FROM hidden WHERE layer = 2 AND died IS NULL"
            ),
            1
        );
        assert_eq!(count(&open(&path, 2), seen), 0);
        assert_eq!(count(&open(&path, 3), seen), 1);
        assert_eq!(count(&open(&path, 4), seen), 0);
        invariants(&path);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A sync that did not end its epoch left the layer mid-sync; the next
    /// one writes at the same working epoch.
    #[test]
    fn an_unfinished_sync_is_resumed_at_its_working_epoch() {
        let (dir, _root) = unlayered("resume");
        let path = dir.join("db.sqlite");
        let (first, w) = sync(&path, 1);
        node(&first, "c", "gamma");
        drop(first);
        let (second, again) = sync(&path, 1);
        assert_eq!((w, again), (2, 2));
        finish(&second, 1, again);
        invariants(&path);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    const FILE: &str = "INSERT INTO files (path, content_hash, language, size, modified_at, \
                        indexed_at, node_count, generated) \
                        VALUES ('f.ts', 'h', 'typescript', 10, 5, 0, 0, 0)";

    #[test]
    fn deleting_a_file_drops_its_stats() {
        let (dir, root) = unlayered("stats");
        root.execute(FILE, []).unwrap();
        assert_eq!(count(&root, "SELECT count(*) FROM file_stats"), 1);
        root.execute("DELETE FROM files WHERE path = 'f.ts'", [])
            .unwrap();
        assert_eq!(count(&root, "SELECT count(*) FROM file_stats"), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Schema 13: a retry lookup seeks its key's partial index through every
    /// kind of view (a lone root, a child, a child's sync), never scans the
    /// parked references.
    #[test]
    fn retry_lookups_seek_their_key_index_through_every_view() {
        let (lone_dir, lone) = unlayered("retry-plans");
        let (dir, _root) = layered("retry-plans-child");
        let child = open(&dir.join("db.sqlite"), 2);
        let (syncing, _) = sync(&dir.join("db.sqlite"), 3);
        for conn in [&lone, &child, &syncing] {
            for key in ["retry_tail", "retry_lower", "retry_class", "retry_member"] {
                let plan: Vec<String> = conn
                    .prepare(&format!(
                        "EXPLAIN QUERY PLAN SELECT id FROM unresolved_refs \
                         WHERE {key} IN (SELECT value FROM json_each('[\"a\"]'))"
                    ))
                    .unwrap()
                    .query_map([], |r| r.get(3))
                    .unwrap()
                    .collect::<rusqlite::Result<_>>()
                    .unwrap();
                let index = format!("idx_unresolved_{key}");
                assert!(
                    plan.iter().any(|step| step.contains(&index)),
                    "{key}: {plan:?}"
                );
                assert!(
                    !plan
                        .iter()
                        .any(|step| step.starts_with("SCAN unresolved_refs")),
                    "{key}: {plan:?}"
                );
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_dir_all(&lone_dir).unwrap();
    }

    /// A view that is a join cannot be flattened as the right side of a LEFT
    /// JOIN: SQLite then builds the whole table for every statement. Holds for
    /// every view, unfiltered (a lone root) and filtered (a child).
    #[test]
    fn no_view_is_materialized_on_the_right_of_a_left_join() {
        let (lone_dir, lone) = unlayered("plans");
        let (dir, _root) = layered("join-plans");
        let child = open(&dir.join("db.sqlite"), 2);
        // A sync's views keep to its chain by layer: same plans as a reader's.
        let (syncing, _) = sync(&dir.join("db.sqlite"), 3);
        let mut plans = Vec::new();
        for conn in [&lone, &child, &syncing] {
            for t in TABLES {
                let key = match t.view {
                    "nodes" => "id",
                    "edges" => "source",
                    "files" | "chunk_files" => "path",
                    "unresolved_refs" | "resolved_refs" => "from_node_id",
                    "project_metadata" => "key",
                    _ => "file_path",
                };
                let sql = format!(
                    "EXPLAIN QUERY PLAN SELECT v.* FROM nodes n LEFT JOIN {view} v \
                     ON v.{key} = n.id WHERE n.id = 'a'",
                    view = t.view
                );
                let mut stmt = conn.prepare(&sql).unwrap();
                let plan = stmt
                    .query_map([], |row| row.get::<_, String>(3))
                    .unwrap()
                    .map(Result::unwrap)
                    .collect::<Vec<_>>()
                    .join(" | ");
                assert!(
                    !plan.contains("MATERIALIZE") && !plan.contains("CO-ROUTINE"),
                    "{}: {plan}",
                    t.view
                );
                plans.push(plan);
            }
        }
        // The same searches. An index stops being covering: the filter names
        // `layer`, though a row up to the mark never reads it (the `OR`
        // stops at `rid`, and SQLite defers the seek of the table row).
        let n = TABLES.len();
        let searches = |plans: &[String]| -> Vec<String> {
            plans
                .iter()
                .map(|p| p.replace("COVERING INDEX", "INDEX"))
                .collect()
        };
        assert_eq!(searches(&plans[n..2 * n]), searches(&plans[2 * n..]));
        // The stats read as the file's: NULL for no file, -1 for no stat.
        let size = |path: &str| -> Option<i64> {
            lone.query_row(
                "SELECT f.size FROM nodes n LEFT JOIN files f ON f.path = ?1 WHERE n.id = 'a'",
                [path],
                |row| row.get(0),
            )
            .unwrap()
        };
        lone.execute(FILE, []).unwrap();
        assert_eq!((size("f.ts"), size("gone.ts")), (Some(10), None));
        lone.execute("DELETE FROM file_stats", []).unwrap();
        assert_eq!(size("f.ts"), Some(-1));
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_dir_all(&lone_dir).unwrap();
    }

    /// Multiplicity: each identical re-insert un-hides at most one hidden row;
    /// past them, the layer writes its own.
    #[test]
    fn identical_reinserts_unhide_one_row_each() {
        let (dir, _root) = layered("multi");
        let path = dir.join("db.sqlite");
        let child = open(&path, 2);
        child
            .execute("DELETE FROM unresolved_refs WHERE from_node_id = 'a'", [])
            .unwrap();
        assert_eq!(count(&child, "SELECT count(*) FROM unresolved_refs"), 0);
        for _ in 0..3 {
            child.execute(REF, []).unwrap();
        }
        assert_eq!(count(&child, "SELECT count(*) FROM unresolved_refs"), 3);
        assert_eq!(
            count(
                &child,
                "SELECT count(*) FROM l_unresolved_refs WHERE layer = 2"
            ),
            1
        );
        assert_eq!(
            count(
                &child,
                "SELECT count(*) FROM hidden WHERE tbl = 4 AND layer = 2"
            ),
            0
        );
        // A new connection builds the same view from `hidden`.
        let again = open(&path, 2);
        assert_eq!(count(&again, "SELECT count(*) FROM unresolved_refs"), 3);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A re-resolved ref carries its new unresolved id: same content, other
    /// id, still the parent's row (whose id stays visible).
    #[test]
    fn resolved_ref_with_a_new_id_unhides_the_parent_row() {
        let (dir, _root) = layered("resolved");
        let path = dir.join("db.sqlite");
        let child = open(&path, 2);
        child
            .execute("DELETE FROM resolved_refs WHERE from_node_id = 'a'", [])
            .unwrap();
        child
            .execute(
                "INSERT INTO resolved_refs(id, from_node_id, reference_name, reference_kind, line, col, \
                 file_path, language) VALUES (99, 'a', 'gamma', 'calls', 5, 6, 'f.ts', 'typescript')",
                [],
            )
            .unwrap();
        assert_eq!(count(&child, "SELECT id FROM resolved_refs"), 7);
        assert_eq!(
            count(
                &child,
                "SELECT count(*) FROM l_resolved_refs WHERE layer = 2"
            ),
            0
        );
        // Another candidate list is another row.
        child
            .execute("DELETE FROM resolved_refs WHERE from_node_id = 'a'", [])
            .unwrap();
        child
            .execute(
                "INSERT INTO resolved_refs(id, from_node_id, reference_name, reference_kind, line, col, \
                 candidates, file_path, language) \
                 VALUES (100, 'a', 'gamma', 'calls', 5, 6, '[\"x\"]', 'f.ts', 'typescript')",
                [],
            )
            .unwrap();
        assert_eq!(count(&child, "SELECT id FROM resolved_refs"), 100);
        assert_eq!(
            count(
                &child,
                "SELECT count(*) FROM hidden WHERE tbl = 5 AND layer = 2"
            ),
            1
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Design G3 / criterion 6: a root row written after a child's pin (here
    /// a root sync at epoch 2) stays out of the child's lens, and is found
    /// through an index rather than a scan of the root's rows.
    #[test]
    fn root_row_born_after_the_pin_is_hidden_from_the_child() {
        let (dir, root) = layered("pin");
        let path = dir.join("db.sqlite");
        root.execute_batch(
            "UPDATE layers SET epoch = 2 WHERE id = 1;
             INSERT INTO l_nodes (id, kind, name, qualified_name, file_path, language, start_line,
               end_line, start_column, end_column, updated_at, layer, born)
             VALUES ('n', 'function', 'newer', 'newer', 'g.ts', 'typescript', 1, 1, 0, 0, 0, 1, 2);",
        )
        .unwrap();
        assert_eq!(count(&open(&path, 1), "SELECT count(*) FROM nodes"), 3);
        let child = open(&path, 2);
        assert_eq!(count(&child, "SELECT count(*) FROM nodes"), 2);
        let plan: String = child
            .query_row(
                &format!("EXPLAIN QUERY PLAN {}", pinned_root_rows("l_nodes", 1)),
                [],
                |r| r.get(3),
            )
            .unwrap();
        assert!(plan.contains("idx_nodes_root_born"), "{plan}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Design criteria 1b and 5: master → buffer → ticket. The ticket sees the
    /// buffer's changes over master plus its own; the buffer, a sibling ticket
    /// of master and master itself see none of the ticket's rows, and the
    /// sibling sees none of the buffer's.
    /// Design G1: a layer is pinned only on a chain whose every layer finished
    /// its last sync; a worktree gets its own layer back, never a second one.
    /// ARCHITECT 4.1: a layer's region is headed by the nearest `buffer/<f>`
    /// at or above it, by name; a layer under no buffer is in the root region.
    #[test]
    fn a_layers_region_is_its_nearest_buffer() {
        let dir = std::env::temp_dir().join(format!("lens-region-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = Connection::open(dir.join("db.sqlite")).unwrap();
        raw.execute_batch(BASE_SCHEMA).unwrap();
        let buffer = "refs/heads/buffer/qr";
        let b = create_child_layer(&raw, buffer, Path::new("b"), 1).unwrap();
        create_child_layer(&raw, "refs/heads/ticket/qr/1", Path::new("t"), b).unwrap();
        let fix = create_child_layer(&raw, "refs/heads/fix", Path::new("f"), 1).unwrap();
        create_child_layer(&raw, "refs/heads/buffer/", Path::new("e"), fix).unwrap();
        let head = |branch: &str| region_head(&raw, branch).unwrap();
        assert_eq!(head(buffer), Some(Some(buffer.to_string())));
        assert_eq!(
            head("refs/heads/ticket/qr/1"),
            Some(Some(buffer.to_string()))
        );
        assert_eq!(head("refs/heads/fix"), Some(None));
        assert_eq!(
            head("refs/heads/buffer/"),
            Some(None),
            "a buffer has a name"
        );
        assert_eq!(head("refs/heads/gone"), None);
        assert!(!is_region_head("refs/heads/Buffer/qr"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn creating_a_child_layer_checks_the_chain_and_the_worktree() {
        let dir = std::env::temp_dir().join(format!("lens-create-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite");
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch(BASE_SCHEMA).unwrap();
        let refused_layer = |result: Result<i64, LensError>| match result {
            Err(LensError::Layer { layer, .. }) => layer,
            other => panic!("expected a refusal, got {other:?}"),
        };

        let buffer = create_child_layer(&raw, "buffer", Path::new("buffer"), 1).unwrap();
        let ticket = create_child_layer(&raw, "ticket", Path::new("ticket"), buffer).unwrap();
        assert_eq!(
            count(
                &raw,
                &format!("SELECT count(*) FROM layer_lens WHERE layer = {ticket}")
            ),
            2,
            "a ticket of a buffer sees the buffer and the root"
        );
        assert_eq!(
            create_child_layer(&raw, "ticket", Path::new("moved"), buffer).unwrap(),
            ticket,
            "a worktree linking again gets its layer back, under its new path"
        );
        let recorded: String = raw
            .query_row("SELECT worktree FROM layers WHERE id = ?1", [ticket], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(recorded, "moved");
        assert_eq!(
            refused_layer(create_child_layer(&raw, "ticket", Path::new("ticket"), 1)),
            ticket
        );
        assert_eq!(
            refused_layer(create_child_layer(&raw, "x", Path::new("x"), 99)),
            99
        );

        // An unfinished sync anywhere in the chain refuses, and writes nothing.
        let layers = count(&raw, "SELECT count(*) FROM layers");
        raw.execute("UPDATE layers SET working_epoch = 2 WHERE id = 1", [])
            .unwrap();
        assert_eq!(
            refused_layer(create_child_layer(
                &raw,
                "second",
                Path::new("second"),
                buffer
            )),
            1
        );
        raw.execute("UPDATE layers SET working_epoch = NULL WHERE id = 1", [])
            .unwrap();
        raw.execute(
            "UPDATE layers SET working_epoch = 2 WHERE id = ?1",
            [buffer],
        )
        .unwrap();
        assert_eq!(
            refused_layer(create_child_layer(
                &raw,
                "second",
                Path::new("second"),
                buffer
            )),
            buffer
        );
        assert_eq!(count(&raw, "SELECT count(*) FROM layers"), layers);

        // Its worktree still there: sync it. Gone: choose another parent.
        let reason = |result: Result<i64, LensError>| match result {
            Err(LensError::Layer { reason, .. }) => reason,
            other => panic!("expected a refusal, got {other:?}"),
        };
        let worktree = dir.join("buffer");
        std::fs::create_dir_all(&worktree).unwrap();
        raw.execute(
            "UPDATE layers SET worktree = ?2 WHERE id = ?1",
            rusqlite::params![buffer, worktree.to_str().unwrap()],
        )
        .unwrap();
        let there = reason(create_child_layer(
            &raw,
            "second",
            Path::new("second"),
            buffer,
        ));
        assert!(there.contains("semgraph sync"), "{there}");
        std::fs::remove_dir_all(&worktree).unwrap();
        let gone = reason(create_child_layer(
            &raw,
            "second",
            Path::new("second"),
            buffer,
        ));
        assert!(gone.contains("is gone"), "{gone}");
        assert!(gone.contains("init --parent"), "{gone}");
        assert_eq!(count(&raw, "SELECT count(*) FROM layers"), layers);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `project_metadata` has three kinds of key (design "Cấu trúc dữ liệu"
    /// 7): store-wide keys a child never writes; layer-local keys it never
    /// inherits (`a_layer_with_children_refuses_writes`); and derived keys it
    /// inherits, where writing a prefix back unchanged copies nothing.
    #[test]
    fn a_child_inherits_derived_metadata_and_never_writes_store_wide_keys() {
        assert!(STORE_WIDE_KEYS.contains(&format!("'{}'", crate::EXTRACTION_VERSION_KEY)));
        let dir = std::env::temp_dir().join(format!("lens-metadata-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite");
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch(BASE_SCHEMA).unwrap();
        let set = |conn: &Connection, key: &str, value: &str, at: i64| {
            conn.execute(
                "INSERT INTO project_metadata(key, value, updated_at) VALUES (?1, ?2, ?3)",
                rusqlite::params![key, value, at],
            )
        };
        let root = open(&path, 1);
        for (key, value) in [
            ("surface:a", "1"),
            ("surface:b", "2"),
            (crate::EXTRACTION_VERSION_KEY, "23"),
        ] {
            set(&root, key, value, 1).unwrap();
        }
        drop(root);
        let child = open(
            &path,
            create_child_layer(&raw, "child", Path::new("child"), 1).unwrap(),
        );
        let own_rows = |conn: &Connection| {
            count(
                conn,
                "SELECT count(*) FROM main.l_project_metadata WHERE layer <> 1",
            ) + count(conn, "SELECT count(*) FROM main.hidden")
        };
        let value = |conn: &Connection, key: &str| -> String {
            conn.query_row(
                "SELECT value FROM project_metadata WHERE key = ?1",
                [key],
                |r| r.get(0),
            )
            .unwrap()
        };

        // A sync writes the prefix back as it was: nothing is copied.
        child
            .execute(
                "DELETE FROM project_metadata WHERE key LIKE 'surface:%'",
                [],
            )
            .unwrap();
        set(&child, "surface:a", "1", 9).unwrap();
        set(&child, "surface:b", "2", 9).unwrap();
        assert_eq!(own_rows(&child), 0);
        assert_eq!(value(&child, "surface:a"), "1");

        // A changed value overrides the parent's for the child only.
        set(&child, "surface:b", "3", 9).unwrap();
        assert_eq!(value(&child, "surface:b"), "3");
        assert_eq!(
            count(
                &child,
                "SELECT count(*) FROM project_metadata WHERE key LIKE 'surface:%'"
            ),
            2
        );
        // Written back to the parent's value, the override goes away.
        set(&child, "surface:b", "2", 9).unwrap();
        assert_eq!(own_rows(&child), 0);
        assert_eq!(value(&open(&path, 1), "surface:b"), "2");

        // Store-wide keys: the root's row, and no write from a child.
        assert_eq!(value(&child, crate::EXTRACTION_VERSION_KEY), "23");
        assert!(set(&child, crate::EXTRACTION_VERSION_KEY, "23", 9).is_err());
        assert!(
            child
                .execute(
                    "DELETE FROM project_metadata WHERE key = ?1",
                    [crate::EXTRACTION_VERSION_KEY]
                )
                .is_err()
        );
        assert_eq!(own_rows(&child), 0);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_three_layer_chain_isolates_each_layer() {
        let dir = std::env::temp_dir().join(format!("lens-chain-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite");
        Connection::open(&path)
            .unwrap()
            .execute_batch(BASE_SCHEMA)
            .unwrap();
        let root = open(&path, 1);
        node(&root, "a", "alpha");
        node(&root, "b", "beta");
        root.execute(EDGE, []).unwrap();
        let raw = Connection::open(&path).unwrap();
        let buffer = create_child_layer(&raw, "buffer", Path::new("buffer"), 1).unwrap();
        assert_eq!(
            create_child_layer(&raw, "buffer", Path::new("buffer"), 1).unwrap(),
            buffer
        );
        let sibling = create_child_layer(&raw, "sibling", Path::new("sibling"), 1).unwrap();

        // The buffer renames `b` to `b2`, the way a sync does it.
        let buf = open(&path, buffer);
        buf.execute("DELETE FROM nodes WHERE id = 'b'", []).unwrap();
        node(&buf, "b2", "beta2");
        buf.execute(
            "INSERT OR IGNORE INTO edges(source, target, kind, line, col) VALUES ('a', 'b2', 'calls', 3, 4)",
            [],
        )
        .unwrap();
        let ticket = create_child_layer(&raw, "ticket", Path::new("ticket"), buffer).unwrap();

        let names = |conn: &Connection| -> Vec<String> {
            let mut stmt = conn.prepare("SELECT id FROM nodes ORDER BY id").unwrap();
            stmt.query_map([], |r| r.get(0))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap()
        };
        let targets = |conn: &Connection| -> Vec<String> {
            let mut stmt = conn
                .prepare("SELECT target FROM edges ORDER BY target")
                .unwrap();
            stmt.query_map([], |r| r.get(0))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap()
        };

        let t = open(&path, ticket);
        assert_eq!(names(&t), ["a", "b2"]);
        assert_eq!(targets(&t), ["b2"]);
        // The ticket adds `c` and drops the buffer's `b2`.
        node(&t, "c", "gamma");
        t.execute("DELETE FROM nodes WHERE id = 'b2'", []).unwrap();
        let t = open(&path, ticket);
        assert_eq!(names(&t), ["a", "c"]);
        assert_eq!(targets(&t), Vec::<String>::new());

        assert_eq!(names(&open(&path, buffer)), ["a", "b2"]);
        assert_eq!(targets(&open(&path, buffer)), ["b2"]);
        assert_eq!(names(&open(&path, sibling)), ["a", "b"]);
        assert_eq!(targets(&open(&path, sibling)), ["b"]);
        assert_eq!(names(&open(&path, 1)), ["a", "b"]);
        assert_eq!(targets(&open(&path, 1)), ["b"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Only a hide of this layer is undone: a sibling's hide stays, and a node
    /// re-inserted unchanged after its cascade comes back without its edges,
    /// which return (or not) by their own inserts.
    #[test]
    fn unhide_is_scoped_to_the_layer_and_to_the_row() {
        let (dir, _root) = layered("scope");
        let path = dir.join("db.sqlite");
        let sibling = open(&path, 3);
        sibling
            .execute("DELETE FROM unresolved_refs WHERE from_node_id = 'a'", [])
            .unwrap();
        let child = open(&path, 2);
        child.execute(REF, []).unwrap();
        assert_eq!(count(&child, "SELECT count(*) FROM unresolved_refs"), 3);
        assert_eq!(
            count(
                &child,
                "SELECT count(*) FROM hidden WHERE tbl = 4 AND layer = 3"
            ),
            2
        );
        assert_eq!(
            count(&open(&path, 3), "SELECT count(*) FROM unresolved_refs"),
            0
        );

        child.execute(EDGE, []).unwrap();
        let fresh = open(&path, 2);
        fresh
            .execute("DELETE FROM nodes WHERE id = 'b'", [])
            .unwrap();
        assert_eq!(count(&fresh, "SELECT count(*) FROM edges"), 0);
        node(&fresh, "b", "beta");
        assert_eq!(
            count(&fresh, "SELECT count(*) FROM nodes WHERE id = 'b'"),
            1
        );
        assert_eq!(
            count(&fresh, "SELECT count(*) FROM l_nodes WHERE layer = 2"),
            0
        );
        assert_eq!(count(&fresh, "SELECT count(*) FROM edges"), 0);
        node(&fresh, "c", "gamma");
        fresh
            .execute("DELETE FROM nodes WHERE id = 'a'", [])
            .unwrap();
        fresh
            .execute(
                "INSERT INTO nodes (id, kind, name, qualified_name, file_path, language, start_line, \
                 end_line, start_column, end_column, updated_at) \
                 VALUES ('a', 'function', 'alpha', 'alpha', 'f.ts', 'typescript', 2, 2, 0, 0, 0)",
                [],
            )
            .unwrap();
        assert_eq!(
            count(&fresh, "SELECT start_line FROM nodes WHERE id = 'a'"),
            2
        );
        assert_eq!(
            count(
                &fresh,
                "SELECT count(*) FROM hidden WHERE tbl = 1 AND layer = 2"
            ),
            1
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Two emissions of one edge identity in a sync, the first with new
    /// metadata, the second identical to the parent's hidden edge: the second
    /// is ignored as in a flat store, not answered by un-hiding a twin.
    #[test]
    fn an_identical_reinsert_does_not_unhide_a_twin_of_a_visible_edge() {
        let (dir, root) = layered("twin");
        let path = dir.join("db.sqlite");
        root.execute(EDGE, []).unwrap();
        let child = open(&path, 2);
        child
            .execute("DELETE FROM edges WHERE source = 'a'", [])
            .unwrap();
        child
            .execute(
                "INSERT OR IGNORE INTO edges(source, target, kind, metadata, line, col) \
                 VALUES ('a', 'b', 'calls', '{\"confidence\":0.9}', 3, 4)",
                [],
            )
            .unwrap();
        child.execute(EDGE, []).unwrap();
        for conn in [&child, &open(&path, 2)] {
            assert_eq!(
                count(
                    conn,
                    "SELECT count(*) FROM edges WHERE metadata = '{\"confidence\":0.9}'"
                ),
                1
            );
            assert_eq!(count(conn, "SELECT count(*) FROM edges"), 1);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A layer the store does not vouch for is refused, not served: the store
    /// was rebuilt, or the layer is being removed. A branch finds its layer.
    #[test]
    fn a_layer_the_store_does_not_vouch_for_is_refused() {
        let (dir, root) = layered("vouch");
        let path = dir.join("db.sqlite");
        let raw = || Connection::open(&path).unwrap();
        let reason = |layer: i64| match install(&raw(), layer, LensMode::Write) {
            Err(LensError::Layer { reason, .. }) => reason,
            other => panic!("expected a refusal, got {other:?}"),
        };
        assert_eq!(reason(99), "the store has no such layer");
        assert_eq!(branch_layer(&raw(), "t3").unwrap(), Some(3));
        assert_eq!(branch_layer(&raw(), "gone").unwrap(), None);
        install(&raw(), 2, LensMode::Write).unwrap();
        root.execute("UPDATE layers SET status = 'removing' WHERE id = 3", [])
            .unwrap();
        assert_eq!(reason(3), "the layer is removing");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A write to a layer would change what a child pinned on it sees (no
    /// epochs yet), so the layer refuses writes while it has children. Reads,
    /// and the children's own writes, go on.
    #[test]
    fn a_layer_with_children_refuses_writes() {
        let (dir, _root) = layered("frozen");
        let path = dir.join("db.sqlite");
        let parent = open(&path, 1);
        for sql in [
            "DELETE FROM nodes WHERE id = 'a'",
            "UPDATE nodes SET name = 'x' WHERE id = 'a'",
            "INSERT INTO project_metadata(key, value, updated_at) VALUES ('k', 'v', 0)",
            EDGE,
        ] {
            let error = parent.execute(sql, []).unwrap_err().to_string();
            assert!(
                error.contains("layer 1 has 2 child layer(s)"),
                "{sql}: {error}"
            );
        }
        assert_eq!(count(&parent, "SELECT count(*) FROM nodes"), 2);
        // Its own worktree state is not content: it stays writable, and no
        // child sees it.
        for value in ["one", "two"] {
            parent
                .execute(
                    "INSERT INTO project_metadata(key, value, updated_at) VALUES ('git_pending_state', ?1, 0)",
                    [value],
                )
                .unwrap();
        }
        parent
            .execute(
                "DELETE FROM project_metadata WHERE key = 'followed_links'",
                [],
            )
            .unwrap();
        let local = "SELECT count(*) FROM project_metadata WHERE key = 'git_pending_state'";
        assert_eq!(count(&parent, local), 1);
        assert_eq!(count(&open(&path, 2), local), 0);
        let child = open(&path, 2);
        child
            .execute("DELETE FROM nodes WHERE id = 'a'", [])
            .unwrap();
        assert_eq!(count(&child, "SELECT count(*) FROM nodes"), 1);
        assert_eq!(count(&open(&path, 3), "SELECT count(*) FROM nodes"), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The tables sync writes besides nodes, edges and refs: a child replaces
    /// keyed rows and cascades deletes for itself alone, keeps its own file
    /// stats, and a read-only lens shows the same rows without triggers.
    #[test]
    fn a_child_replaces_and_cascades_without_touching_the_parent() {
        let dir = std::env::temp_dir().join(format!("lens-tables-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite");
        Connection::open(&path)
            .unwrap()
            .execute_batch(BASE_SCHEMA)
            .unwrap();
        let file = |conn: &Connection, hash: &str, size: i64| {
            conn.execute(
                "INSERT INTO files (path, content_hash, language, size, modified_at, indexed_at, \
                 node_count, generated) VALUES ('f.ts', ?1, 'typescript', ?2, 5, 0, 2, 0)",
                rusqlite::params![hash, size],
            )
            .unwrap();
        };
        let chunk = |conn: &Connection| {
            conn.execute_batch(
                "INSERT INTO chunk_files (path, content_hash) VALUES ('f.ts', 'h');
                 INSERT INTO chunks (file_path, start_line, end_line, token_count, vec)
                   VALUES ('f.ts', 1, 2, 3, x'00');
                 INSERT INTO chunk_terms (chunk_id, term, tf)
                   SELECT MAX(rid), 'alpha', 1 FROM l_chunks;",
            )
            .unwrap();
        };
        let meta = |conn: &Connection, value: &str| {
            conn.execute(
                "INSERT INTO project_metadata (key, value, updated_at) VALUES ('k', ?1, 0)",
                [value],
            )
            .unwrap();
        };
        let root = open(&path, 1);
        node(&root, "a", "alpha");
        node(&root, "b", "beta");
        file(&root, "h1", 10);
        chunk(&root);
        meta(&root, "v1");
        root.execute(
            "INSERT INTO resolved_refs(id, from_node_id, reference_name, reference_kind, line, col, \
             file_path, language) VALUES (7, 'a', 'gamma', 'calls', 5, 6, 'f.ts', 'typescript')",
            [],
        )
        .unwrap();
        let id = create_child_layer(
            &Connection::open(&path).unwrap(),
            "child",
            Path::new("child"),
            1,
        )
        .unwrap();
        let child = open(&path, id);
        let text = |conn: &Connection, sql: &str| -> String {
            conn.query_row(sql, [], |row| row.get(0)).unwrap()
        };
        let file_row = "SELECT content_hash || ':' || size FROM files";
        let meta_row = "SELECT group_concat(value) FROM project_metadata WHERE key = 'k'";

        // Keyed tables replace; the stat is the child's own.
        file(&child, "h2", 20);
        meta(&child, "v2");
        assert_eq!(text(&child, file_row), "h2:20");
        assert_eq!(text(&child, meta_row), "v2");

        // Deletes cascade through the child's view only. A parent's chunk is
        // hidden, so its terms stay; the child's own chunk takes its terms along.
        child
            .execute("DELETE FROM nodes WHERE id = 'a'", [])
            .unwrap();
        assert_eq!(count(&child, "SELECT count(*) FROM resolved_refs"), 0);
        child
            .execute("DELETE FROM files WHERE path = 'f.ts'", [])
            .unwrap();
        assert_eq!(count(&child, "SELECT count(*) FROM chunk_files"), 0);
        assert_eq!(count(&child, "SELECT count(*) FROM chunks"), 0);
        assert_eq!(count(&child, "SELECT count(*) FROM chunk_terms"), 1);
        let stats = |layer: i64| {
            let sql = format!("SELECT count(*) FROM file_stats WHERE layer = {layer}");
            count(&child, &sql)
        };
        assert_eq!((stats(1), stats(id)), (1, 0));
        file(&child, "h3", 30);
        chunk(&child);
        assert_eq!(count(&child, "SELECT count(*) FROM chunk_terms"), 2);
        child
            .execute("DELETE FROM chunk_files WHERE path = 'f.ts'", [])
            .unwrap();
        assert_eq!(count(&child, "SELECT count(*) FROM chunk_terms"), 1);

        // A read-only lens of the child shows the same rows and has no triggers.
        let reader = Connection::open(&path).unwrap();
        install(&reader, id, LensMode::Read).unwrap();
        assert_eq!(count(&reader, "SELECT count(*) FROM nodes"), 1);
        assert_eq!(text(&reader, meta_row), "v2");
        assert!(reader.execute("DELETE FROM nodes", []).is_err());

        // The parent saw none of it.
        let parent = open(&path, 1);
        assert_eq!(text(&parent, file_row), "h1:10");
        assert_eq!(text(&parent, meta_row), "v1");
        assert_eq!(count(&parent, "SELECT count(*) FROM resolved_refs"), 1);
        assert_eq!(count(&parent, "SELECT count(*) FROM chunks"), 1);
        assert_eq!(count(&parent, "SELECT count(*) FROM nodes"), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The foreign keys of the unversioned tables still hold: a row whose
    /// parent this lens does not see is refused, `OR IGNORE` or not.
    #[test]
    fn an_insert_without_its_parent_row_is_refused() {
        let (dir, _root) = layered("parents");
        let child = open(&dir.join("db.sqlite"), 2);
        let (lone_dir, lone) = unlayered("parents-root");
        for conn in [&child, &lone] {
            conn.execute(EDGE, []).unwrap();
            for sql in [
                "UPDATE edges SET target = 'gone' WHERE source = 'a'",
                "UPDATE edges SET source = 'gone' WHERE source = 'a'",
                "UPDATE unresolved_refs SET from_node_id = 'gone' WHERE from_node_id = 'a'",
            ] {
                let error = conn.execute(sql, []).map(drop).unwrap_err().to_string();
                assert!(
                    error.contains("FOREIGN KEY constraint failed"),
                    "{sql}: {error}"
                );
            }
        }
        std::fs::remove_dir_all(&lone_dir).unwrap();
        for sql in [
            "INSERT OR IGNORE INTO edges(source, target, kind) VALUES ('a', 'gone', 'calls')",
            "INSERT OR IGNORE INTO edges(source, target, kind) VALUES ('gone', 'a', 'calls')",
            "INSERT INTO unresolved_refs(from_node_id, reference_name, reference_kind, line, col, \
             file_path, language) VALUES ('gone', 'x', 'calls', 1, 1, 'f.ts', 'typescript')",
            "INSERT INTO chunk_files(path, content_hash) VALUES ('gone.ts', 'h')",
            "INSERT INTO chunks(file_path, start_line, end_line, token_count, vec) \
             VALUES ('gone.ts', 1, 2, 3, x'00')",
        ] {
            let error = child.execute(sql, []).unwrap_err().to_string();
            assert!(
                error.contains("FOREIGN KEY constraint failed"),
                "{sql}: {error}"
            );
        }
        // A parent the child deleted is gone for the child, though the row is the root's.
        child
            .execute("DELETE FROM nodes WHERE id = 'b'", [])
            .unwrap();
        assert!(child.execute(EDGE, []).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// What a child's edge insert costs: the identity guard and the un-hide
    /// search both seek the edges between the two nodes, and the hide record
    /// by its key. Neither walks a node's edges or the hide records.
    #[test]
    fn a_child_edge_insert_seeks_by_identity() {
        let (dir, _root) = layered("plans");
        let child = open(&dir.join("db.sqlite"), 2);
        let plan = |sql: &str| -> String {
            let mut stmt = child.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
            let steps = stmt.query_map([], |r| r.get::<_, String>(3)).unwrap();
            steps.map(Result::unwrap).collect::<Vec<_>>().join(" | ")
        };
        let guard = plan(
            "SELECT 1 FROM edges v WHERE v.source = 'a' AND v.target = 'b' AND v.kind = 'calls' \
             AND IFNULL(v.line, -1) = 3 AND IFNULL(v.col, -1) = 4",
        );
        assert!(
            guard.contains("idx_edges_source_kind_target (source=? AND kind=? AND target=?)"),
            "{guard}"
        );
        let reuse = plan(
            "SELECT p.rid FROM l_edges p WHERE p.source = 'a' AND p.kind = 'calls' AND p.target = 'b' \
             AND p.layer <> 2 AND EXISTS (SELECT 1 FROM hidden h WHERE h.tbl = 2 AND h.rid = p.rid \
             AND h.layer = 2) ORDER BY p.rid LIMIT 1",
        );
        assert!(
            reuse.contains("idx_edges_source_kind_target (source=? AND kind=? AND target=?)")
                && reuse.contains("USING PRIMARY KEY (tbl=? AND rid=? AND layer=?)"),
            "{reuse}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// What `layer` reads, row ids aside, through a fresh reader's lens.
    fn contents(path: &std::path::Path, layer: i64) -> Vec<String> {
        let conn = Connection::open(path).unwrap();
        install(&conn, layer, LensMode::Read).unwrap();
        [
            "SELECT id || ' ' || name FROM nodes",
            "SELECT source || ' ' || target || ' ' || kind || ' ' || line FROM edges",
            "SELECT path || ' ' || content_hash FROM files",
            "SELECT key || ' ' || value FROM project_metadata",
            "SELECT file_path FROM synthesis_inputs",
            "SELECT path || ' ' || content_hash FROM chunk_files",
            "SELECT reference_name || ' ' || line FROM unresolved_refs",
            "SELECT id || ' ' || reference_name FROM resolved_refs",
        ]
        .iter()
        .flat_map(|sql| {
            let mut rows: Vec<String> = conn
                .prepare(sql)
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            rows.sort();
            std::iter::once(sql.to_string()).chain(rows)
        })
        .collect()
    }

    /// Two sibling layers sync at the same time, interleaving their writes on
    /// two open connections, and write the same keys: the same file path,
    /// metadata key, synthesis input, chunk file, node id and edge. Each must
    /// end as if it had synced alone. A lens that keeps a sibling's rows out
    /// only by the exclusion table built when it opened sees the rows the
    /// other sync writes afterwards: its guarded inserts are skipped, and its
    /// deletes and updates by key reach the sibling's rows.
    #[test]
    fn interleaved_sibling_syncs_never_see_each_other() {
        let step = |conn: &Connection, layer: i64, step: usize| {
            let v = format!("v{layer}");
            let sql = match step {
                0 => format!(
                    "INSERT INTO files (path, content_hash, language, size, modified_at, \
                     indexed_at, node_count, generated) VALUES ('x.ts', '{v}', 'typescript', 1, 1, 0, 0, 0);
                     INSERT INTO nodes (id, kind, name, qualified_name, file_path, language, \
                     start_line, end_line, start_column, end_column, updated_at) \
                     VALUES ('n', 'function', 'shared', 'shared', 'x.ts', 'typescript', 1, 1, 0, 0, 0);"
                ),
                1 => format!(
                    "INSERT INTO project_metadata(key, value, updated_at) VALUES ('surface:x.ts', '{v}', 0);
                     INSERT INTO synthesis_inputs(file_path) VALUES ('x.ts');
                     INSERT INTO chunk_files(path, content_hash) VALUES ('x.ts', '{v}');"
                ),
                2 => format!(
                    "INSERT OR IGNORE INTO edges(source, target, kind, line, col) \
                     VALUES ('a', 'n', 'calls', 1, 1);
                     DELETE FROM nodes WHERE id = 'b';
                     UPDATE project_metadata SET value = '{v}+' WHERE key = 'surface:x.ts';"
                ),
                // Only layer 3 takes this step.
                _ => "DELETE FROM synthesis_inputs WHERE file_path = 'x.ts';
                      DELETE FROM files WHERE path = 'x.ts';"
                    .to_string(),
            };
            conn.execute_batch(&sql).unwrap();
        };
        let steps = |layer: i64| if layer == 3 { 4 } else { 3 };

        // Each layer alone, on a store of its own.
        let alone: Vec<Vec<String>> = [2, 3]
            .iter()
            .map(|&layer| {
                let (dir, _root) = layered(&format!("alone{layer}"));
                let path = dir.join("db.sqlite");
                let (conn, w) = sync(&path, layer);
                for i in 0..steps(layer) {
                    step(&conn, layer, i);
                }
                finish(&conn, layer, w);
                let seen = contents(&path, layer);
                std::fs::remove_dir_all(&dir).unwrap();
                seen
            })
            .collect();

        let (dir, _root) = layered("interleaved");
        let path = dir.join("db.sqlite");
        let (two, w2) = sync(&path, 2);
        let (three, w3) = sync(&path, 3);
        for i in 0..4 {
            for (conn, layer) in [(&two, 2), (&three, 3)] {
                if i < steps(layer) {
                    step(conn, layer, i);
                }
            }
        }
        finish(&two, 2, w2);
        finish(&three, 3, w3);
        assert_eq!(contents(&path, 2), alone[0]);
        assert_eq!(contents(&path, 3), alone[1]);
        invariants(&path);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
