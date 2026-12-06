// The layered store. Every fact table is a physical `l_*` table whose rows
// carry `rid` (the physical key, never reused), `layer` (the layer that owns
// the row) and `born`/`died` (that layer's epochs). No query names these
// tables: each connection puts a TEMP view with the plain name (`nodes`,
// `edges`, ...) over every one, and a writer gets INSTEAD OF triggers on the
// views (`lens.rs`). The view is what gives `nodes.id`, `files.path` and the
// other logical keys their uniqueness; the partial unique indexes here hold
// it within one layer.
//
// A parent row may belong to another layer, so no table declares a foreign
// key: the triggers check parents on insert and cascade deletes.
//
// The chunk tables are part of this schema rather than created by the first
// semantic pass: a connection's views exist from the moment it opens.
pub const BASE_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS schema_versions (
    version INTEGER PRIMARY KEY,
    applied_at INTEGER NOT NULL,
    description TEXT
);

INSERT INTO schema_versions (version, applied_at, description)
VALUES (1, strftime('%s', 'now') * 1000, 'Initial schema');

-- Layers --------------------------------------------------------------------
-- One row per branch that reads this store. Layer 1 is the root (the main
-- branch) and owns the base rows; a child layer is keyed by its `branch`
-- (`refs/heads/...`), and `worktree` is the path of the worktree last seen
-- with it checked out (NULL for the root), which messages name. `head` is the
-- commit a pinned layer's last finished sync indexed from a clean worktree
-- (NULL otherwise): it tells a child whether its branch already holds what
-- the parent indexed, so re-anchoring would shrink the child. `status` is
-- `active`, or `removing` while a layer's rows are dropped. `layer_lens`
-- is a layer's resolved ancestor chain with the epoch it sees each ancestor
-- at; `hidden` records an ancestor's row a layer replaced or deleted for
-- itself; `file_stats` is each layer's own view of its working tree (size and
-- mtime are facts about a checkout, not content).
CREATE TABLE IF NOT EXISTS layers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    branch TEXT UNIQUE,
    parent_id INTEGER REFERENCES layers(id),
    epoch INTEGER NOT NULL,
    working_epoch INTEGER,
    status TEXT NOT NULL,
    worktree TEXT,
    head TEXT
);
INSERT INTO layers (id, branch, parent_id, epoch, status)
VALUES (1, NULL, NULL, 1, 'active');

CREATE TABLE IF NOT EXISTS layer_lens (
    layer INTEGER NOT NULL REFERENCES layers(id),
    ancestor INTEGER NOT NULL REFERENCES layers(id),
    pin INTEGER NOT NULL,
    depth INTEGER NOT NULL,
    PRIMARY KEY (layer, ancestor)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS hidden (
    tbl INTEGER NOT NULL,
    rid INTEGER NOT NULL,
    layer INTEGER NOT NULL,
    born INTEGER NOT NULL,
    died INTEGER,
    PRIMARY KEY (tbl, rid, layer, born)
) WITHOUT ROWID;
-- A layer's own hide records: what removing a layer or collecting its dead
-- records walks, instead of every layer's.
CREATE INDEX IF NOT EXISTS idx_hidden_layer ON hidden(layer, died);

CREATE TABLE IF NOT EXISTS file_stats (
    layer INTEGER NOT NULL,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    modified_at INTEGER NOT NULL,
    PRIMARY KEY (layer, path)
) WITHOUT ROWID;

-- nodes (code 1) ------------------------------------------------------------
CREATE TABLE IF NOT EXISTS l_nodes (
    rid INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    qualified_name TEXT NOT NULL,
    file_path TEXT NOT NULL,
    language TEXT NOT NULL,
    start_line INTEGER NOT NULL,
    end_line INTEGER NOT NULL,
    start_column INTEGER NOT NULL,
    end_column INTEGER NOT NULL,
    docstring TEXT,
    signature TEXT,
    visibility TEXT,
    is_exported INTEGER DEFAULT 0,
    is_async INTEGER DEFAULT 0,
    is_static INTEGER DEFAULT 0,
    is_abstract INTEGER DEFAULT 0,
    decorators TEXT, -- JSON array
    type_parameters TEXT, -- JSON array
    return_type TEXT, -- normalized return/result type name (e.g. C++ method return, for receiver-type inference)
    updated_at INTEGER NOT NULL,
    layer INTEGER NOT NULL DEFAULT 1,
    born INTEGER NOT NULL DEFAULT 1,
    died INTEGER
);
CREATE UNIQUE INDEX IF NOT EXISTS u_l_nodes ON l_nodes(layer, id) WHERE died IS NULL;
CREATE INDEX IF NOT EXISTS idx_l_nodes_id ON l_nodes(id);
CREATE INDEX IF NOT EXISTS idx_nodes_kind ON l_nodes(kind);
CREATE INDEX IF NOT EXISTS idx_nodes_name ON l_nodes(name);
CREATE INDEX IF NOT EXISTS idx_nodes_qualified_name ON l_nodes(qualified_name);
CREATE INDEX IF NOT EXISTS idx_nodes_file_path ON l_nodes(file_path);
CREATE INDEX IF NOT EXISTS idx_nodes_language ON l_nodes(language);
CREATE INDEX IF NOT EXISTS idx_nodes_file_line ON l_nodes(file_path, start_line);
CREATE INDEX IF NOT EXISTS idx_nodes_lower_name ON l_nodes(lower(name));
CREATE INDEX IF NOT EXISTS idx_nodes_nonbase ON l_nodes(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_nodes_root_born ON l_nodes(born) WHERE layer = 1 AND born > 1;

CREATE VIRTUAL TABLE IF NOT EXISTS nodes_fts USING fts5(
    id,
    name,
    qualified_name,
    docstring,
    signature,
    content='l_nodes',
    content_rowid='rid'
);
CREATE TRIGGER IF NOT EXISTS nodes_ai AFTER INSERT ON l_nodes BEGIN
    INSERT INTO nodes_fts(rowid, id, name, qualified_name, docstring, signature)
    VALUES (NEW.rid, NEW.id, NEW.name, NEW.qualified_name, NEW.docstring, NEW.signature);
END;
CREATE TRIGGER IF NOT EXISTS nodes_ad AFTER DELETE ON l_nodes BEGIN
    INSERT INTO nodes_fts(nodes_fts, rowid, id, name, qualified_name, docstring, signature)
    VALUES ('delete', OLD.rid, OLD.id, OLD.name, OLD.qualified_name, OLD.docstring, OLD.signature);
END;
CREATE TRIGGER IF NOT EXISTS nodes_au AFTER UPDATE ON l_nodes BEGIN
    INSERT INTO nodes_fts(nodes_fts, rowid, id, name, qualified_name, docstring, signature)
    VALUES ('delete', OLD.rid, OLD.id, OLD.name, OLD.qualified_name, OLD.docstring, OLD.signature);
    INSERT INTO nodes_fts(rowid, id, name, qualified_name, docstring, signature)
    VALUES (NEW.rid, NEW.id, NEW.name, NEW.qualified_name, NEW.docstring, NEW.signature);
END;

-- edges (code 2); the logical id of an edge is its rid ------------------------
CREATE TABLE IF NOT EXISTS l_edges (
    rid INTEGER PRIMARY KEY AUTOINCREMENT,
    source TEXT NOT NULL,
    target TEXT NOT NULL,
    kind TEXT NOT NULL,
    metadata TEXT, -- JSON object
    line INTEGER,
    col INTEGER,
    provenance TEXT DEFAULT NULL,
    layer INTEGER NOT NULL DEFAULT 1,
    born INTEGER NOT NULL DEFAULT 1,
    died INTEGER
);
-- idx_edges_source / idx_edges_target are intentionally omitted: the
-- (source, kind, target) and (target, kind) composites cover the source-only
-- and target-only lookups by left prefix.
CREATE INDEX IF NOT EXISTS idx_edges_kind ON l_edges(kind);
-- `target` after (source, kind): a lens checks an edge identity across layers
-- through its view, which the per-layer partial unique index cannot serve.
-- With it the check reads the edges between two nodes, not every edge of one.
CREATE INDEX IF NOT EXISTS idx_edges_source_kind_target ON l_edges(source, kind, target);
CREATE INDEX IF NOT EXISTS idx_edges_target_kind ON l_edges(target, kind);
-- Edge identity (#1034): an edge IS (source, target, kind, line, col), and
-- IFNULL folds the nullable coordinates so coordinate-less edges dedup too.
-- Unique within a layer; across layers the insert trigger keeps one visible.
CREATE UNIQUE INDEX IF NOT EXISTS idx_edges_identity
  ON l_edges(layer, source, target, kind, IFNULL(line, -1), IFNULL(col, -1)) WHERE died IS NULL;
CREATE INDEX IF NOT EXISTS idx_edges_provenance ON l_edges(provenance);
-- Synthesized-edge registration sites, so a sync finds the synthesized edges
-- a changed file wired without scanning every edge. The CASE guards skip
-- malformed metadata; synthesis queries must use the same expressions for
-- SQLite to pick the partial index.
CREATE INDEX IF NOT EXISTS idx_edges_synthesis_site ON l_edges(CASE WHEN json_valid(metadata) THEN json_extract(metadata, '$.registeredAt') END)
    WHERE CASE WHEN json_valid(metadata) THEN json_extract(metadata, '$.synthesizedBy') END IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_edges_nonbase ON l_edges(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_edges_root_born ON l_edges(born) WHERE layer = 1 AND born > 1;

-- files (code 3); size and modified_at live in file_stats ---------------------
CREATE TABLE IF NOT EXISTS l_files (
    rid INTEGER PRIMARY KEY AUTOINCREMENT,
    path TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    language TEXT NOT NULL,
    indexed_at INTEGER NOT NULL,
    node_count INTEGER DEFAULT 0,
    errors TEXT, -- JSON array
    generated INTEGER NOT NULL DEFAULT 0,
    layer INTEGER NOT NULL DEFAULT 1,
    born INTEGER NOT NULL DEFAULT 1,
    died INTEGER
);
CREATE UNIQUE INDEX IF NOT EXISTS u_l_files ON l_files(layer, path) WHERE died IS NULL;
CREATE INDEX IF NOT EXISTS idx_l_files_path ON l_files(path);
CREATE INDEX IF NOT EXISTS idx_files_language ON l_files(language);
-- Partial: the generated set is a small minority of any repo.
CREATE INDEX IF NOT EXISTS idx_files_generated ON l_files(path) WHERE generated = 1;
CREATE INDEX IF NOT EXISTS idx_files_nonbase ON l_files(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_files_root_born ON l_files(born) WHERE layer = 1 AND born > 1;

-- unresolved_refs (code 4); the logical id is the rid -----------------------
CREATE TABLE IF NOT EXISTS l_unresolved_refs (
    rid INTEGER PRIMARY KEY AUTOINCREMENT,
    from_node_id TEXT NOT NULL,
    reference_name TEXT NOT NULL,
    reference_kind TEXT NOT NULL,
    line INTEGER NOT NULL,
    col INTEGER NOT NULL,
    candidates TEXT, -- JSON array
    file_path TEXT NOT NULL DEFAULT '',
    language TEXT NOT NULL DEFAULT 'unknown',
    reference_subkind TEXT,
    layer INTEGER NOT NULL DEFAULT 1,
    born INTEGER NOT NULL DEFAULT 1,
    died INTEGER,
    -- Retry keys (schema 13): what a sync looks a parked reference up by when
    -- a name changes, computed from the name, kind and language on write
    -- (`retry_keys` in `queries.rs`), NULL where the lookup never applies.
    retry_tail TEXT,
    retry_lower TEXT,
    retry_class TEXT,
    retry_member TEXT
);
CREATE INDEX IF NOT EXISTS idx_unresolved_from_node ON l_unresolved_refs(from_node_id);
CREATE INDEX IF NOT EXISTS idx_unresolved_name ON l_unresolved_refs(reference_name);
CREATE INDEX IF NOT EXISTS idx_unresolved_file_path ON l_unresolved_refs(file_path);
CREATE INDEX IF NOT EXISTS idx_unresolved_from_name ON l_unresolved_refs(from_node_id, reference_name);
CREATE INDEX IF NOT EXISTS idx_unresolved_nonbase ON l_unresolved_refs(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_unresolved_root_born ON l_unresolved_refs(born) WHERE layer = 1 AND born > 1;
CREATE INDEX IF NOT EXISTS idx_unresolved_retry_tail ON l_unresolved_refs(retry_tail) WHERE retry_tail IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_unresolved_retry_lower ON l_unresolved_refs(retry_lower) WHERE retry_lower IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_unresolved_retry_class ON l_unresolved_refs(retry_class) WHERE retry_class IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_unresolved_retry_member ON l_unresolved_refs(retry_member) WHERE retry_member IS NOT NULL;

-- resolved_refs (code 5): `id` is the id the row had in unresolved_refs ------
-- The references a resolution pass took out of unresolved_refs, each whole
-- row. With the rows still unresolved they are every reference of a file's
-- last extraction, so a sync re-resolves an unchanged dependent's sites from
-- them instead of re-extracting the file.
CREATE TABLE IF NOT EXISTS l_resolved_refs (
    rid INTEGER PRIMARY KEY AUTOINCREMENT,
    id INTEGER NOT NULL,
    from_node_id TEXT NOT NULL,
    reference_name TEXT NOT NULL,
    reference_kind TEXT NOT NULL,
    line INTEGER NOT NULL,
    col INTEGER NOT NULL,
    candidates TEXT, -- JSON array
    file_path TEXT NOT NULL DEFAULT '',
    language TEXT NOT NULL DEFAULT 'unknown',
    reference_subkind TEXT,
    layer INTEGER NOT NULL DEFAULT 1,
    born INTEGER NOT NULL DEFAULT 1,
    died INTEGER
);
CREATE UNIQUE INDEX IF NOT EXISTS u_l_resolved_refs ON l_resolved_refs(layer, id) WHERE died IS NULL;
CREATE INDEX IF NOT EXISTS idx_l_resolved_refs_id ON l_resolved_refs(id);
CREATE INDEX IF NOT EXISTS idx_resolved_refs_site ON l_resolved_refs(from_node_id, line, col);
CREATE INDEX IF NOT EXISTS idx_resolved_refs_file_path ON l_resolved_refs(file_path);
CREATE INDEX IF NOT EXISTS idx_resolved_nonbase ON l_resolved_refs(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_resolved_root_born ON l_resolved_refs(born) WHERE layer = 1 AND born > 1;

-- synthesis_inputs (code 6) ---------------------------------------------------
-- Files that fed the synthesis passes, kept so a later sync that deletes or
-- edits one knows the synthesized edges must be recomputed.
CREATE TABLE IF NOT EXISTS l_synthesis_inputs (
    rid INTEGER PRIMARY KEY AUTOINCREMENT,
    file_path TEXT NOT NULL,
    layer INTEGER NOT NULL DEFAULT 1,
    born INTEGER NOT NULL DEFAULT 1,
    died INTEGER
);
CREATE UNIQUE INDEX IF NOT EXISTS u_l_synthesis_inputs ON l_synthesis_inputs(layer, file_path) WHERE died IS NULL;
CREATE INDEX IF NOT EXISTS idx_l_synthesis_inputs_path ON l_synthesis_inputs(file_path);
CREATE INDEX IF NOT EXISTS idx_synthesis_nonbase ON l_synthesis_inputs(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_synthesis_root_born ON l_synthesis_inputs(born) WHERE layer = 1 AND born > 1;

-- project_metadata (code 7) ---------------------------------------------------
CREATE TABLE IF NOT EXISTS l_project_metadata (
    rid INTEGER PRIMARY KEY AUTOINCREMENT,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    layer INTEGER NOT NULL DEFAULT 1,
    born INTEGER NOT NULL DEFAULT 1,
    died INTEGER
);
CREATE UNIQUE INDEX IF NOT EXISTS u_l_project_metadata ON l_project_metadata(layer, key) WHERE died IS NULL;
CREATE INDEX IF NOT EXISTS idx_l_project_metadata_key ON l_project_metadata(key);
CREATE INDEX IF NOT EXISTS idx_metadata_nonbase ON l_project_metadata(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_metadata_root_born ON l_project_metadata(born) WHERE layer = 1 AND born > 1;

-- chunk_files (code 8), chunks (code 9), chunk_terms (no versioning) ----------
-- chunk_terms follows its chunk: visible exactly when the chunk is.
-- ponytail: f32 vectors and one text row per (chunk, term) cost +47% DB on
-- rem-graph's own source (135 -> 198 MB); f16 vectors and interned term ids
-- are the upgrade if size matters. idx_chunk_terms_term (covering, so a query
-- reads one term's postings without touching the table) roughly doubles the
-- postings' share again (VS Code: ~400 MB on a 4.2 GB index).
-- idx_chunks_file_vec carries each chunk's embedding width beside its path,
-- for reading one file's chunks of a width; the width every sync checks is
-- chunk_files.vec_bytes, written with them.
CREATE TABLE IF NOT EXISTS l_chunk_files (
    rid INTEGER PRIMARY KEY AUTOINCREMENT,
    path TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    layer INTEGER NOT NULL DEFAULT 1,
    born INTEGER NOT NULL DEFAULT 1,
    died INTEGER,
    -- The byte width of every vec its chunks were written with (schema 13),
    -- NULL for a file with no chunk, -1 when its chunks differ in width.
    vec_bytes INTEGER
);
CREATE UNIQUE INDEX IF NOT EXISTS u_l_chunk_files ON l_chunk_files(layer, path) WHERE died IS NULL;
CREATE INDEX IF NOT EXISTS idx_l_chunk_files_path ON l_chunk_files(path);
CREATE INDEX IF NOT EXISTS idx_chunk_files_nonbase ON l_chunk_files(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_chunk_files_root_born ON l_chunk_files(born) WHERE layer = 1 AND born > 1;

CREATE TABLE IF NOT EXISTS l_chunks (
    rid INTEGER PRIMARY KEY AUTOINCREMENT,
    file_path TEXT NOT NULL,
    start_line INTEGER NOT NULL,
    end_line INTEGER NOT NULL,
    token_count INTEGER NOT NULL,
    vec BLOB NOT NULL,
    layer INTEGER NOT NULL DEFAULT 1,
    born INTEGER NOT NULL DEFAULT 1,
    died INTEGER
);
CREATE INDEX IF NOT EXISTS idx_chunks_file_vec ON l_chunks(file_path, length(vec));
CREATE INDEX IF NOT EXISTS idx_chunks_nonbase ON l_chunks(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_chunks_root_born ON l_chunks(born) WHERE layer = 1 AND born > 1;
CREATE TABLE IF NOT EXISTS chunk_terms (
    chunk_id INTEGER NOT NULL,
    term TEXT NOT NULL,
    tf INTEGER NOT NULL,
    PRIMARY KEY (chunk_id, term)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS idx_chunk_terms_term ON chunk_terms(term, chunk_id, tf);
"#;
