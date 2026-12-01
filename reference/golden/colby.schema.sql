CREATE TABLE schema_versions (
    version INTEGER PRIMARY KEY,
    applied_at INTEGER NOT NULL,
    description TEXT
);
CREATE TABLE layers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    branch TEXT UNIQUE,
    parent_id INTEGER REFERENCES layers(id),
    epoch INTEGER NOT NULL,
    working_epoch INTEGER,
    status TEXT NOT NULL,
    worktree TEXT,
    head TEXT
);
CREATE TABLE sqlite_sequence(name,seq);
CREATE TABLE layer_lens (
    layer INTEGER NOT NULL REFERENCES layers(id),
    ancestor INTEGER NOT NULL REFERENCES layers(id),
    pin INTEGER NOT NULL,
    depth INTEGER NOT NULL,
    PRIMARY KEY (layer, ancestor)
) WITHOUT ROWID;
CREATE TABLE hidden (
    tbl INTEGER NOT NULL,
    rid INTEGER NOT NULL,
    layer INTEGER NOT NULL,
    born INTEGER NOT NULL,
    died INTEGER,
    PRIMARY KEY (tbl, rid, layer, born)
) WITHOUT ROWID;
CREATE INDEX idx_hidden_layer ON hidden(layer, died);
CREATE TABLE file_stats (
    layer INTEGER NOT NULL,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    modified_at INTEGER NOT NULL,
    PRIMARY KEY (layer, path)
) WITHOUT ROWID;
CREATE TABLE l_nodes (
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
CREATE UNIQUE INDEX u_l_nodes ON l_nodes(layer, id) WHERE died IS NULL;
CREATE INDEX idx_l_nodes_id ON l_nodes(id);
CREATE INDEX idx_nodes_kind ON l_nodes(kind);
CREATE INDEX idx_nodes_name ON l_nodes(name);
CREATE INDEX idx_nodes_qualified_name ON l_nodes(qualified_name);
CREATE INDEX idx_nodes_file_path ON l_nodes(file_path);
CREATE INDEX idx_nodes_language ON l_nodes(language);
CREATE INDEX idx_nodes_file_line ON l_nodes(file_path, start_line);
CREATE INDEX idx_nodes_lower_name ON l_nodes(lower(name));
CREATE INDEX idx_nodes_nonbase ON l_nodes(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX idx_nodes_root_born ON l_nodes(born) WHERE layer = 1 AND born > 1;
CREATE VIRTUAL TABLE nodes_fts USING fts5(
    id,
    name,
    qualified_name,
    docstring,
    signature,
    content='l_nodes',
    content_rowid='rid'
)
/* nodes_fts(id,name,qualified_name,docstring,signature) */;
CREATE TABLE IF NOT EXISTS 'nodes_fts_data'(id INTEGER PRIMARY KEY, block BLOB);
CREATE TABLE IF NOT EXISTS 'nodes_fts_idx'(segid, term, pgno, PRIMARY KEY(segid, term)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS 'nodes_fts_docsize'(id INTEGER PRIMARY KEY, sz BLOB);
CREATE TABLE IF NOT EXISTS 'nodes_fts_config'(k PRIMARY KEY, v) WITHOUT ROWID;
CREATE TRIGGER nodes_ai AFTER INSERT ON l_nodes BEGIN
    INSERT INTO nodes_fts(rowid, id, name, qualified_name, docstring, signature)
    VALUES (NEW.rid, NEW.id, NEW.name, NEW.qualified_name, NEW.docstring, NEW.signature);
END;
CREATE TRIGGER nodes_ad AFTER DELETE ON l_nodes BEGIN
    INSERT INTO nodes_fts(nodes_fts, rowid, id, name, qualified_name, docstring, signature)
    VALUES ('delete', OLD.rid, OLD.id, OLD.name, OLD.qualified_name, OLD.docstring, OLD.signature);
END;
CREATE TRIGGER nodes_au AFTER UPDATE ON l_nodes BEGIN
    INSERT INTO nodes_fts(nodes_fts, rowid, id, name, qualified_name, docstring, signature)
    VALUES ('delete', OLD.rid, OLD.id, OLD.name, OLD.qualified_name, OLD.docstring, OLD.signature);
    INSERT INTO nodes_fts(rowid, id, name, qualified_name, docstring, signature)
    VALUES (NEW.rid, NEW.id, NEW.name, NEW.qualified_name, NEW.docstring, NEW.signature);
END;
CREATE TABLE l_edges (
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
CREATE INDEX idx_edges_kind ON l_edges(kind);
CREATE INDEX idx_edges_source_kind_target ON l_edges(source, kind, target);
CREATE INDEX idx_edges_target_kind ON l_edges(target, kind);
CREATE UNIQUE INDEX idx_edges_identity
  ON l_edges(layer, source, target, kind, IFNULL(line, -1), IFNULL(col, -1)) WHERE died IS NULL;
CREATE INDEX idx_edges_provenance ON l_edges(provenance);
CREATE INDEX idx_edges_synthesis_site ON l_edges(CASE WHEN json_valid(metadata) THEN json_extract(metadata, '$.registeredAt') END)
    WHERE CASE WHEN json_valid(metadata) THEN json_extract(metadata, '$.synthesizedBy') END IS NOT NULL;
CREATE INDEX idx_edges_nonbase ON l_edges(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX idx_edges_root_born ON l_edges(born) WHERE layer = 1 AND born > 1;
CREATE TABLE l_files (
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
CREATE UNIQUE INDEX u_l_files ON l_files(layer, path) WHERE died IS NULL;
CREATE INDEX idx_l_files_path ON l_files(path);
CREATE INDEX idx_files_language ON l_files(language);
CREATE INDEX idx_files_generated ON l_files(path) WHERE generated = 1;
CREATE INDEX idx_files_nonbase ON l_files(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX idx_files_root_born ON l_files(born) WHERE layer = 1 AND born > 1;
CREATE TABLE l_unresolved_refs (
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
CREATE INDEX idx_unresolved_from_node ON l_unresolved_refs(from_node_id);
CREATE INDEX idx_unresolved_name ON l_unresolved_refs(reference_name);
CREATE INDEX idx_unresolved_file_path ON l_unresolved_refs(file_path);
CREATE INDEX idx_unresolved_from_name ON l_unresolved_refs(from_node_id, reference_name);
CREATE INDEX idx_unresolved_nonbase ON l_unresolved_refs(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX idx_unresolved_root_born ON l_unresolved_refs(born) WHERE layer = 1 AND born > 1;
CREATE INDEX idx_unresolved_retry_tail ON l_unresolved_refs(retry_tail) WHERE retry_tail IS NOT NULL;
CREATE INDEX idx_unresolved_retry_lower ON l_unresolved_refs(retry_lower) WHERE retry_lower IS NOT NULL;
CREATE INDEX idx_unresolved_retry_class ON l_unresolved_refs(retry_class) WHERE retry_class IS NOT NULL;
CREATE INDEX idx_unresolved_retry_member ON l_unresolved_refs(retry_member) WHERE retry_member IS NOT NULL;
CREATE TABLE l_resolved_refs (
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
CREATE UNIQUE INDEX u_l_resolved_refs ON l_resolved_refs(layer, id) WHERE died IS NULL;
CREATE INDEX idx_l_resolved_refs_id ON l_resolved_refs(id);
CREATE INDEX idx_resolved_refs_site ON l_resolved_refs(from_node_id, line, col);
CREATE INDEX idx_resolved_refs_file_path ON l_resolved_refs(file_path);
CREATE INDEX idx_resolved_nonbase ON l_resolved_refs(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX idx_resolved_root_born ON l_resolved_refs(born) WHERE layer = 1 AND born > 1;
CREATE TABLE l_synthesis_inputs (
    rid INTEGER PRIMARY KEY AUTOINCREMENT,
    file_path TEXT NOT NULL,
    layer INTEGER NOT NULL DEFAULT 1,
    born INTEGER NOT NULL DEFAULT 1,
    died INTEGER
);
CREATE UNIQUE INDEX u_l_synthesis_inputs ON l_synthesis_inputs(layer, file_path) WHERE died IS NULL;
CREATE INDEX idx_l_synthesis_inputs_path ON l_synthesis_inputs(file_path);
CREATE INDEX idx_synthesis_nonbase ON l_synthesis_inputs(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX idx_synthesis_root_born ON l_synthesis_inputs(born) WHERE layer = 1 AND born > 1;
CREATE TABLE l_project_metadata (
    rid INTEGER PRIMARY KEY AUTOINCREMENT,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    layer INTEGER NOT NULL DEFAULT 1,
    born INTEGER NOT NULL DEFAULT 1,
    died INTEGER
);
CREATE UNIQUE INDEX u_l_project_metadata ON l_project_metadata(layer, key) WHERE died IS NULL;
CREATE INDEX idx_l_project_metadata_key ON l_project_metadata(key);
CREATE INDEX idx_metadata_nonbase ON l_project_metadata(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX idx_metadata_root_born ON l_project_metadata(born) WHERE layer = 1 AND born > 1;
CREATE TABLE l_chunk_files (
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
CREATE UNIQUE INDEX u_l_chunk_files ON l_chunk_files(layer, path) WHERE died IS NULL;
CREATE INDEX idx_l_chunk_files_path ON l_chunk_files(path);
CREATE INDEX idx_chunk_files_nonbase ON l_chunk_files(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX idx_chunk_files_root_born ON l_chunk_files(born) WHERE layer = 1 AND born > 1;
CREATE TABLE l_chunks (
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
CREATE INDEX idx_chunks_file_vec ON l_chunks(file_path, length(vec));
CREATE INDEX idx_chunks_nonbase ON l_chunks(layer, born, died) WHERE layer <> 1 OR died IS NOT NULL;
CREATE INDEX idx_chunks_root_born ON l_chunks(born) WHERE layer = 1 AND born > 1;
CREATE TABLE chunk_terms (
    chunk_id INTEGER NOT NULL,
    term TEXT NOT NULL,
    tf INTEGER NOT NULL,
    PRIMARY KEY (chunk_id, term)
) WITHOUT ROWID;
CREATE INDEX idx_chunk_terms_term ON chunk_terms(term, chunk_id, tf);
CREATE TABLE sqlite_stat1(tbl,idx,stat);
