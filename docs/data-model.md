# SQLite and FTS5 data model

This is the AS-BUILT storage contract owned by `rem-graph-store`.

- Current schema version: **13**
- Base DDL: `crates/rem-graph-store/src/schema.rs`
- Per-connection views and write triggers: `crates/rem-graph-store/src/lens.rs`
- Schema setup and version check: `crates/rem-graph-store/src/migrations.rs`
- Connection and lease policy: `crates/rem-graph-store/src/connection.rs`
- Canonical schema oracle: `reference/golden/*/schema.sql` and
  `crates/rem-graph-store/tests/schema_parity.rs`

`scripts/docs-check.py` derives the version from source and checks this document,
so version prose cannot silently drift.

## Initialization and migration

A new database is configured before its first page is written, then receives the
complete base schema. The base DDL inserts schema row `1`; initialization also
records the current version with description `Initial schema includes all
migrations`. A full rebuild starts a new database at the current schema, and a
read-only open never changes one. The in-place steps run by a write-capable
open, in order: schema 11 to 12 rebuilds `layers` keyed by branch around the
root row (a schema 11 store has no child) and keeps every other table; schema
12 to 13 adds the retry keys of `unresolved_refs`, computes them for the rows
already stored with the function a write uses, and creates their indexes, and
records each `chunk_files` row's chunk width from the chunks written with it,
in one transaction. A reader opens the database read-only and never migrates,
so after an upgrade a store answers readers once its first sync (a daemon's
catch-up included) has opened it for writing.

Schema 11 is the layered store (below) and has no in-place path from an earlier
schema: the tables changed name and shape. It moved the extraction version with
it, so an index an earlier version built classifies as `Outdated` and the next
`rem-graph sync` or `rem-graph index` rebuilds it. A write-capable open that still
meets a schema below 11 stops with an error naming `rem-graph index`.

| Version | Change                                                                       |
| ------: | ---------------------------------------------------------------------------- |
|       1 | Core nodes, edges, files, unresolved references, FTS5, triggers, and indexes |
|       2 | `project_metadata`; unresolved-ref file/language context; edge provenance    |
|       3 | `idx_nodes_lower_name` expression index                                      |
|       4 | Drop redundant single-column edge source/target indexes                      |
|       5 | `nodes.return_type` for receiver-type inference                              |
|       6 | `unresolved_refs.reference_subkind` for structural/framework evidence        |
|       7 | Deduplicate edges and add their unique semantic identity index               |
|       8 | `files.generated` plus the partial generated-file index                      |
|       9 | `synthesis_inputs` plus the partial synthesized-edge site index              |
|      10 | `resolved_refs`, the references resolution took out of `unresolved_refs`     |
|      11 | Layered store: physical `l_*` tables, layer tables, chunk tables in the base |
|      12 | `layers` keyed by `branch`, with the `worktree` that has it checked out      |
|      13 | `unresolved_refs.retry_*` retry keys; `chunk_files.vec_bytes` chunk width    |

The table records what each schema version changed. Schema version and extraction
version are independent. A DDL change needs a new schema version; a change in graph meaning may need an extraction-version move
even when DDL is unchanged.

## Layered storage

Every table in the sections below is stored as a physical table with the prefix
`l_` (`l_nodes`, `l_edges`, `l_files`, `l_unresolved_refs`, `l_resolved_refs`,
`l_synthesis_inputs`, `l_project_metadata`, `l_chunk_files`, `l_chunks`). Each
physical row carries four more columns:

| Column  | Type                              | Contract                                          |
| ------- | --------------------------------- | ------------------------------------------------- |
| `rid`   | INTEGER primary key autoincrement | the physical key, never reused                    |
| `layer` | INTEGER not null, default `1`     | the layer that owns the row; `1` is the root      |
| `born`  | INTEGER not null, default `1`     | the owning layer's epoch when the row was written |
| `died`  | INTEGER nullable                  | the epoch that ended the row; `NULL` while live   |

No query names a physical table. When a connection opens, the store builds its
lens: for each table a `TEMP` table of the `rid`s the connection's layer must
not see, and a `TEMP` view with the plain name (`nodes`, `edges`, ...) that
selects the documented columns of every other row. The sections below describe
those views; they are what every query, the CLI, MCP and the viewer read. In a
view, `edges.id`, `unresolved_refs.id` and `chunks.id` are the row's `rid`, and
`nodes` also exposes it as `rowid`, which is the FTS5 rowid. `files.size` and
`files.modified_at` come from `file_stats`. A program that opens the database
file without the store (the `sqlite3` shell, for one) sees only the physical
tables.

The exclusion tables are built once, when the connection opens. A reader reads
at one snapshot, a read transaction it holds while it is open, and a writer
outside a sync holds the store's exclusive lease, so the rows they read cannot
change afterwards. A sync of a child layer reads the WAL, where another layer's
sync may commit rows after its lens was built. Its views therefore also keep
every row with a `rid` above the table's highest `rid` at that moment (`rid` is
never reused) to the layer and its ancestors, and the triggers that pick rows by
key keep to the same layers. Rows up to that mark never read their `layer`
column.

A write-capable connection also gets `INSTEAD OF` triggers on the views. They
write rows of the connection's layer, replace the row with the same key on an
insert into `files`, `project_metadata` and `chunk_files`, keep one visible row
per edge identity and per `resolved_refs.id`, refuse an inserted or updated row
whose parent row (below) is not visible with `FOREIGN KEY constraint failed`,
and cascade deletes; a deleted `files` row takes its `file_stats` row. SQLite reports zero changed rows for a statement a trigger answers, so
the triggers count per table and `Store::changed_rows` reports the number.

The physical tables declare no foreign keys, because a parent row can belong
to another layer. The relationships the triggers keep are:

| Child                          | Parent             | On parent delete |
| ------------------------------ | ------------------ | ---------------- |
| `edges.source`, `edges.target` | `nodes.id`         | delete           |
| `unresolved_refs.from_node_id` | `nodes.id`         | delete           |
| `resolved_refs.from_node_id`   | `nodes.id`         | delete           |
| `synthesis_inputs.file_path`   | `files.path`       | delete           |
| `chunk_files.path`             | `files.path`       | delete           |
| `chunks.file_path`             | `chunk_files.path` | delete           |
| `chunk_terms.chunk_id`         | `chunks.id`        | delete           |

Uniqueness of `nodes.id`, `files.path`, `project_metadata.key`,
`chunk_files.path`, `synthesis_inputs.file_path`, `resolved_refs.id` and the
edge identity is held by partial unique indexes over `(layer, key)` for live
rows, and across layers by the triggers.

Four tables describe the layers themselves:

| Table        | Columns                                                                             | Contract                                                                                                                                                                                                                                                                                                                                                                                                                |
| ------------ | ----------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `layers`     | `id`, `branch`, `parent_id`, `epoch`, `working_epoch`, `status`, `worktree`, `head` | one row per layer; the base schema inserts the root layer, `id = 1`; a child is keyed by `branch` (`refs/heads/...`, unique) and `worktree` is the path of the worktree last seen with it checked out; both `NULL` for the root. `status` is `active`, or `removing` while the layer is removed. `head` is the commit the last finished sync of a layer that others pin indexed from a clean worktree, `NULL` otherwise |
| `layer_lens` | `layer`, `ancestor`, `pin`, `depth`                                                 | a layer's ancestors and the epoch it sees each one at                                                                                                                                                                                                                                                                                                                                                                   |
| `hidden`     | `tbl`, `rid`, `layer`, `born`, `died`                                               | an ancestor's row that a layer replaced or deleted for itself                                                                                                                                                                                                                                                                                                                                                           |
| `file_stats` | `layer`, `path`, `size`, `modified_at`                                              | each layer's observation of its working tree; written with the `files` row, and by a sync whose content hash matched                                                                                                                                                                                                                                                                                                    |

An index is the root layer of its worktree; once it has child layers, its
worktree is the one on the main branch, and it is indexed clean.
`rem-graph init --parent`
([CLI](cli.md#rem-graph-init---parent--child-layers-of-one-index)) adds a child
layer for another branch of the same repository: a `layers` row keyed by the
branch, whose `worktree` is the path of the worktree that has it checked out
(messages name a child by both), and `layer_lens` rows for its parent and
every ancestor of the parent. The child worktree keeps only
`<index root>/layer.json` (`{"root_project"}`) and a `.gitignore`; the
database, locks, state slots and `config.toml` are the root worktree's, while
its watcher writer lock stays in its own index root. Every worktree is served
by its region's daemon ([CLI](cli.md#region-daemons)), whose pid record,
socket and log are in the store's `daemons/`: `root.{pid,sock,log}` for the
root region, `<k>.{pid,sock,log}` for a `buffer/<f>` region, `k` the first 16
hex characters of `sha256` of the full branch, which the pid record names
(`region`). A child layer stores only the rows its tree changes, and the bookkeeping
records `hidden` for the parent rows it replaced or deleted.

Each open of a child worktree reads the branch it has checked out (the branch
being rebased, during a rebase; a detached HEAD has none) and opens the layer
of that branch, which `layers` must list as `active`; otherwise the command
stops and asks for `init --parent` (the branch has no layer, or the store was
rebuilt). A write-capable open records the worktree in `layers.worktree`.
A layer moves by epoch. A sync of a layer first sets its `working_epoch` to
`epoch + 1`, writes every row and `hidden` record born at that working epoch,
and at its end clears `working_epoch` and moves `epoch` to it when it changed
content (a layer's worktree state and file stats are not content). All of it
is the sync's one transaction, so no other connection ever sees a
`working_epoch`, and every pin names a finished epoch. A sync refuses a layer
whose `working_epoch` another connection committed (left by a version that
committed file by file); migrating such a schema 11 store is refused too, and
the index is rebuilt with `rem-graph index`. A child pins each ancestor at that ancestor's `epoch` when it is
created, and sees an ancestor row born at or before the pin that had not died
by it.

While a descendant pins a layer, the layer's sync does not delete a row the
highest pin sees (born at or before it): it sets `died` to the working epoch,
and the row leaves the layer's own view while every pin still reads it. Its
`chunk_terms` and `nodes_fts` entries stay with it. An update of such a row is
a new row born at the working epoch beside the dead one, so a dead and a live
row may share an `id`. A row nobody pins is deleted and updated in place, as
is a row written by the same sync. A `hidden` record ends the same way, and a
layer holds at most one live record per row. Layer-local metadata is never
versioned. Writes outside a sync (a rebuild, `init --parent`) are born at the
layer's epoch and refused on a layer with active children.

Re-anchoring (`rem-graph sync --reanchor`) is one sync of a child that first, in
the sync's one transaction, ends every live row and `hidden` record of the layer
as a sync would end them (dying where a descendant's pin sees them), deletes its
`file_stats` and pins it on its parent's current epoch exactly as `init
--parent` pins a new layer; the full sync that follows writes only what the
branch changes against that parent.

A dead row is kept while some pin on its layer sees it (`born <= pin < died`).
After a re-anchor, a removal and in `rem-graph layers prune`, the dead rows and
dead `hidden` records no pin sees are deleted in batches walked forward by
`born` over the `*_nonbase` index (each kept row is read once, not once per
batch), with the
`chunk_terms` of a deleted chunk and every `hidden` record on a deleted row;
no layer's view changes, so no epoch moves. Removing a layer marks it
`removing` (no lens opens it from then on), deletes its rows, `hidden`
records, `file_stats` and `layer_lens` rows in batches, and its `layers` row
last; a layer another layer pins is never removed.

`project_metadata` keys fall in three kinds for layers. Store-wide keys
(`indexed_with_extraction_version`, `indexed_with_version`) are the root's:
only a rebuild writes them, and a child's triggers refuse them. Layer-local
keys (`git_pending_state`, `followed_links`) describe a worktree, so a layer
never sees an ancestor's. Every other key is derived from files and inherited
like any row; a child that writes one back with its parent's value un-hides the
parent's row instead of copying it.

A root layer with nothing to exclude gets the reduced lens: each view is the
table's documented columns with no filter, and each trigger writes the root's
own row directly, leaving the identity guards to the per-layer unique indexes
(`INSERT OR IGNORE`). Its cost over the plain tables is the trigger dispatch
and the parent check.

### Shared vector segment

Both single-layer and layered stores build and share one immutable base segment
file per root epoch in `<index root>/vectors/`: `root-<epoch>-<rev>.seg`, every
physical `l_chunks` row of the root layer whose embedding has the model's width
or none, dead rows still in the store included, with the epochs each was born
and died at. `<rev>` is the first 16 hex digits of the SHA-256 of the format
version, the width, the rebuild stamp (`indexed_with_extraction_version`'s
`updated_at`) and the epoch, so a reader knows the file it needs before it
exists. One segment of epoch `E` serves the root layer and every child layer
pinned on the root at or below `E` and at or above the lowest pin when it was
built: a layer masks the rows born after its pin, the rows dead at it, and the
root rows its lens excludes, layering small root sync deltas on top until
compaction rewrites the segment.

The file is little-endian, every array 64-byte aligned: a 256-byte header
(magic `SGVSEG01`, format version, width, row and embedding counts, epoch,
lowest pin, rebuild stamp, path count, each array's offset and length, and a
SHA-256 over the header and the SHA-256 of the body), then the embeddings
(`f32`), their norms (`f64`), and per row the id (`i64`, ascending), born,
died (0 while live), token count, path index and embedding row (`u32`, none
`u32::MAX`), then the paths. A sharing server (daemon or HTTP server) builds it
on demand under the exclusive `flock` of `vectors/build.lock`, streaming the
rows into `.<name>.<pid>.tmp`, syncing it, renaming it into place and syncing
the directory; after a build it deletes every other segment and temporary file.
A segment is never changed in place: one truncated while a daemon maps it
faults that daemon, so `vectors/` must not be edited by hand while a daemon
runs. A server opening a segment checks magic, version, width, epoch, rebuild
stamp, sizes, alignment and digest, and builds it again on any failure.
Non-sharing processes (in-process or sandboxed CLI) map an existing valid
segment read-only without creating `vectors/` or lockfiles, and `uninit`
removes `vectors/` after every other file.

## Application tables

### `schema_versions`

| Column        | Type                | Contract               |
| ------------- | ------------------- | ---------------------- |
| `version`     | INTEGER primary key | applied schema version |
| `applied_at`  | INTEGER not null    | epoch milliseconds     |
| `description` | TEXT nullable       | migration description  |

### `nodes`

| Column                                                | Type              | Contract                                     |
| ----------------------------------------------------- | ----------------- | -------------------------------------------- |
| `id`                                                  | TEXT primary key  | stable node ID                               |
| `kind`                                                | TEXT not null     | serialized `NodeKind`                        |
| `name`                                                | TEXT not null     | display/local name                           |
| `qualified_name`                                      | TEXT not null     | language/container-qualified name            |
| `file_path`                                           | TEXT not null     | project-relative `/` path                    |
| `language`                                            | TEXT not null     | serialized `Language`                        |
| `start_line`, `end_line`                              | INTEGER not null  | 1-based source lines                         |
| `start_column`, `end_column`                          | INTEGER not null  | extractor columns                            |
| `docstring`                                           | TEXT nullable     | documentation text                           |
| `signature`                                           | TEXT nullable     | callable/declaration signature               |
| `visibility`                                          | TEXT nullable     | language visibility                          |
| `is_exported`, `is_async`, `is_static`, `is_abstract` | INTEGER default 0 | boolean flags                                |
| `decorators`, `type_parameters`                       | TEXT nullable     | JSON arrays                                  |
| `return_type`                                         | TEXT nullable     | normalized result type (migration 5)         |
| `updated_at`                                          | INTEGER not null  | epoch milliseconds; canonicalizer removes it |

The ordinary symbol ID formula is documented in
[`equivalence.md`](equivalence.md). Framework-created nodes with an explicitly
documented compatibility ID are the exception, not a second general formula.

### `edges`

| Column             | Type                              | Contract                                    |
| ------------------ | --------------------------------- | ------------------------------------------- |
| `id`               | INTEGER primary key autoincrement | row identity; not semantic                  |
| `source`, `target` | TEXT not null                     | reference `nodes.id`; deleted with the node |
| `kind`             | TEXT not null                     | serialized `EdgeKind`                       |
| `metadata`         | TEXT nullable                     | JSON object                                 |
| `line`, `col`      | INTEGER nullable                  | source location when known                  |
| `provenance`       | TEXT nullable default NULL        | resolution/synthesis provenance             |

A synthesized edge, one the resolver infers rather than reads from a call site
(dynamic dispatch, callbacks, cross-tier channels), carries
`provenance = 'heuristic'` and a `metadata` object with `synthesizedBy` (the pass
that made it) and, when the wiring happens elsewhere, `registeredAt`
(`path:line` of the registration). Consumers such as the type hierarchy and the
named-symbol flow recognize synthesized edges by that provenance value.

A value reference is a `references` edge the extractor emits from a symbol to a
constant or variable of the same file that the symbol reads (upstream #895,
#897), so `impact` on a shared value reaches its readers. It carries `metadata`
`{"valueRef": true}` and no location. Only a constant or variable declared at
file, class, module, struct or enum scope with a distinctive name (three or more
characters, one of them an uppercase letter or `_`) is a target, and none whose
name the file binds again in an inner scope. Generated files have none. The
languages are TypeScript, JavaScript, TSX, ArkTS, Go, Python, PHP, Scala, Rust,
Ruby, C, Pascal (whose targets are its `const`s only), Java, C#, Kotlin, Swift
and Dart, and the scripts of Vue, Svelte and Astro components through the
extractor they delegate to.

An edge's semantic identity is:

```text
(source, target, kind, IFNULL(line, -1), IFNULL(col, -1))
```

`idx_edges_identity` is unique on that tuple. `INSERT OR IGNORE` therefore
removes repeat-pass duplicates, including coordinate-less edges.

### `files`

| Column                      | Type                       | Contract                                        |
| --------------------------- | -------------------------- | ----------------------------------------------- |
| `path`                      | TEXT primary key           | project-relative path                           |
| `content_hash`              | TEXT not null              | full SHA-256 content digest                     |
| `language`                  | TEXT not null              | serialized language ID                          |
| `size`                      | INTEGER not null           | bytes                                           |
| `modified_at`, `indexed_at` | INTEGER not null           | epoch milliseconds                              |
| `node_count`                | INTEGER default 0          | extracted nodes for the file                    |
| `errors`                    | TEXT nullable              | JSON array of extraction errors                 |
| `generated`                 | INTEGER not null default 0 | path/header generated-file signal (migration 8) |

Readers combine the stored flag with compatible
path classification where required.

### `unresolved_refs`

| Column                             | Type                              | Contract                                 |
| ---------------------------------- | --------------------------------- | ---------------------------------------- |
| `id`                               | INTEGER primary key autoincrement | row identity                             |
| `from_node_id`                     | TEXT not null                     | source node; deleted with it             |
| `reference_name`, `reference_kind` | TEXT not null                     | unresolved target evidence               |
| `line`, `col`                      | INTEGER not null                  | reference location                       |
| `candidates`                       | TEXT nullable                     | JSON array                               |
| `file_path`                        | TEXT not null default `''`        | source file context (migration 2)        |
| `language`                         | TEXT not null default `unknown`   | source language (migration 2)            |
| `reference_subkind`                | TEXT nullable                     | structural/framework label (migration 6) |
| `retry_tail`                       | TEXT nullable                     | retry key (schema 13), see below         |
| `retry_lower`                      | TEXT nullable                     | retry key (schema 13), see below         |
| `retry_class`, `retry_member`      | TEXT nullable                     | retry keys (schema 13), see below        |

When a sync changes the names a file declares, it retries the parked
references those names may now satisfy that the whole-name lookup never
matches. Each kind of match has a key, written with the row from its name, kind
and language (`retry_keys`), and a partial index over the rows that have it, so
each lookup is an index seek and costs what it matches rather than a scan of
every parked reference:

- `retry_tail`: a qualified name's tail (`User.create` → `create`), when it is
  not the name itself. A tail more rows share than the sync's ceiling is
  skipped.
- `retry_lower`: the name in ASCII lower case, in a language whose names ignore
  case (PHP, Pascal, CFML); a PHP `\helper()` is retried by `helper`.
- `retry_class`, `retry_member`: a PHP call through a class written with a
  namespace (`F\FirstName.make`): the class's last segment and the member.

The keys are a pure function of the row, so they never disagree with it: no
write path sets them apart from that function, and `resolved_refs` does not
carry them.

### `resolved_refs`

The columns of `unresolved_refs` but the retry keys, with `id` the row's id there (an INTEGER
primary key, not autoincrement), `from_node_id` cascading with its node.

Resolution moves each reference it takes out of `unresolved_refs` (the ones it
resolves and the C++ internal-constructor references it accounts for) into this
table, the whole row in the same transaction; an id listed twice moves once.
Re-extracting a file deletes its rows from both tables, replacing a dependent's
resolution state deletes them at the replaced sites or for the whole file, and
a deleted source node cascades. So a file's rows in the two tables are every
reference of its last extraction, the multiset at each site unchanged, which
the `resolved_refs_version` marker below vouches for.

### `synthesis_inputs`

| Column      | Type             | Contract                                                      |
| ----------- | ---------------- | ------------------------------------------------------------- |
| `file_path` | TEXT primary key | a file that fed a synthesis pass; cascades with `files(path)` |

A sync reads it to tell whether a deleted or edited file changes synthesized
edges, so it can recompute them without re-reading every file (migration 9).

### Semantic chunk tables (`chunk_files`, `chunks`, `chunk_terms`)

These belong to semantic search. The base schema creates all three, because a
connection's views exist from the moment it opens; an index no semantic pass
touched holds them empty, and so do the golden databases. `chunk_terms` is not
layered: a posting is visible exactly when its chunk is.

| Table         | Columns                                                                                          | Contract                                                                                                                                                       |
| ------------- | ------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `chunk_files` | `path` TEXT primary key, `content_hash` TEXT, `vec_bytes` INTEGER (schema 13)                    | the file's chunks were cut from content with this hash, with vectors this many bytes wide; cascades with `files(path)`                                         |
| `chunks`      | `id` INTEGER autoincrement key, `file_path`, `start_line`, `end_line`, `token_count`, `vec` BLOB | one chunk, 1-based inclusive lines; `vec` is the chunk's embedding as Semble computes it (`max_length=None`), little-endian `f32`; cascades with `chunk_files` |
| `chunk_terms` | `chunk_id`, `term`, `tf`; primary key `(chunk_id, term)`; covering index `(term, chunk_id, tf)`  | BM25 postings of the chunk's text; `token_count` is that text's length; cascades with `chunks`                                                                 |

A file's rows are replaced in one transaction. A file whose `files.content_hash`
differs from its `chunk_files.content_hash` has stale chunks until the next
pass replaces them.

`chunk_files.vec_bytes` is the byte width of every `vec` written with the file's
chunks (one pass cuts them with one encoder): NULL for a file with no chunk,
-1 when its chunks differ in width (only a schema 13 migration can find that).
With a model installed, the pass also replaces a file whose recorded width is
not the model's, so it finds the files cut without that model from the two
file tables alone, reading no chunk. `idx_chunks_file_vec` on
`chunks(file_path, length(vec))` serves reading one file's chunks of a width.

### `project_metadata`

| Column       | Type             | Contract           |
| ------------ | ---------------- | ------------------ |
| `key`        | TEXT primary key | metadata name      |
| `value`      | TEXT not null    | serialized value   |
| `updated_at` | INTEGER not null | epoch milliseconds |

`embedding_model` names the model that made the index's chunk embeddings
(`potion-code-16M-v2` or `blink-code-16M`), written by the first pass that
embeds into an index holding none; with no row, potion made them. A pass or a
query under another model leaves `vec` alone and uses BM25
([embedding models](cli.md#embedding-models)).

Module-surface rows record what other files' resolution reads from a
JavaScript-family module: its re-exports and export aliases, the CommonJS
default, whether it has an `export default` statement, the names its export
lists give, whether it is a sealed module, a Vue or Svelte component's
`<script>` blocks, and what resolution reads of the declarations an import can
reach (a value's constructed or annotated types, its object literal's keys and
the imports they bind, the name a bare alias forwards to, and the return type
awaiting a function yields). Which declarations an import can reach is answered
by import resolution's own same-file lookup; a file that is no ES module, or
assigns CommonJS exports, counts them all. Bodies and line numbers are not part
of it. `js_module_surface:<path>` holds the JSON `{"digest", "module",
"sources", "targets", "uses", "use_targets", "names"}`: the sha256 of the canonical
encoding of those facts; the sha256 of all of them but the declarations'; the
specifiers the module forwards, and every project file they resolved to when the
row was written, in each language an import following them can be written in
(TypeScript, TSX, JavaScript, JSX, Vue, Svelte, Astro, ArkTS order extensions
differently), sorted; and the same two of the imports its importable
declarations resolve through. `names` maps each name a declaration is reached
by (its own, and each it is exported under) to the sha256 of those
declarations' facts, and is null when names cannot tell who reads them (a file
not read, no ES module, or assigning CommonJS exports). A file whose surface is
the default one (an ES module with none of these facts) has no row.
`js_module_surface_version` records the row format (5).

A full index and a migration write every row and the marker once the file rows
are stored, before resolution. A sync withdraws the marker before its first
mutation and writes the rows it changed, then the marker, only after resolution
is persisted. A sync that finds the marker missing, or another format,
reconciles every JavaScript-family file before writing it. These rows are no
canonical surface; the sync matrix checks that a sync leaves them as a fresh
index writes them.

Namespace rows record what a qualified C or C++ name reads from a file's own
text: its namespace aliases (`namespace py = pybind11;`, in `.h`, `.hh`,
`.hpp`, `.hxx`, `.inl`, `.c`, `.cc`, `.cpp`, `.cxx` files), the namespace
macros a header defines (`.h`, `.hh`, `.hpp`, `.hxx`, `.h++`, `.inl`, `.ipp`,
`.tcc`: openers with their body as written, single-parameter openers, closers
with the scopes they close, identifier macro aliases), and, for a C or C++ file,
the lines that use an opener or closer the project defines (line, macro, its
argument). `cpp_namespace_surface:<path>` holds the JSON `{"facts": {"aliases",
"macros"}, "usage"}`; a file with none of these has no row. A full index and a
migration write them with the module-surface rows; a sync writes the rows it
changed last, with the module-surface rows. When an alias or a macro is defined
in several files, the first by path wins, and within a file its first
definition.

`cpp_type_surface_version` (2) records that no sync left a C or C++ reference
unrefreshed whose resolution reads another file's text (a same-stem header's
declarations, the aliases and class heads an alias lookup walks, the namespace
aliases and macros a qualified name reads) and that the namespace rows are
current. A full index and a migration write it with the module-surface marker;
a sync withdraws it before its first mutation and writes it back last, after
resolution is persisted, and a sync that finds it missing or at another version
re-resolves every C and C++ file and rebuilds the namespace rows before writing
it. Neither is a canonical surface.

Head rows record what Java resolution reads of a Java file's type declarations:
for each class, interface and enum, the names the scope walk of a bare call
reads from the lines of its head and the names its ancestor walk reads, by the
same readers. `java_type_heads:<path>` holds the JSON `{"entries": [{"name",
"qualified_name", "supertypes", "ancestors"}]}`, the entries in the order of the
declarations in the file (the walk reads same-named declarations in that order,
across files by path); a declaration whose head names nothing has no entry, and
a file with no entry has no row. A full index and a migration write them with
the namespace rows; a sync writes the rows it changed last, with the other rows.
`java_type_heads_version` (1) records that no sync left a Java reference
unrefreshed whose resolution reads another file's heads or the project's
packages, and that the head rows are current; it is written, withdrawn and
checked as `cpp_type_surface_version` is, and a sync that finds it missing or at
another version re-resolves every Java file and rebuilds the head rows. Neither
is a canonical surface.

Kotlin surface rows record what Kotlin resolution reads of a Kotlin file (`.kt`,
`.kts`) by the readers it uses: `kotlin_surface:<path>` holds the JSON
`{"heads", "function_types", "extensions", "lambdas", "aliases", "starts",
"lambda_calls"}`: each class, struct, interface and enum head's name, qualified
name and supertypes, the receivers its function types and extension functions
name, each function's name and last parameter type as written, each typealias's
name and right side (each list in file order), and, sorted, the names a
hierarchy walk in the file can start from (type names, member owners, brace
heads, a Gradle script's `Project` or `Settings`) and the calls its lambdas are
passed to. A file with none of these has no row. They are written, withdrawn and
checked like the head rows under `kotlin_surface_version` (1); a sync that finds
it missing or at another version re-resolves every Kotlin file and rebuilds the
rows. Neither is a canonical surface.

Scala surface rows record what Scala resolution reads of a Scala file by the
readers it uses: `scala_surface:<path>` holds the JSON `{"heads",
"package_objects", "starts", "extension_functions", "block_locals",
"object_package", "holder"}`: each type head's name and the supertypes that
declaration names (in node order), each `package object X extends …`'s name and
supertypes (in text order, `.scala` files only), sorted, the names the file's
own walks start from (its type names, every type a `new … with …` names, the
objects it imports whole, its package segments), the functions an `extension`
line marks and the `val`s a block of a class body scopes (by node id and name),
the package its package object opens and the last segment of its last package
clause. A file with none of these has no row. They are written, withdrawn and
checked like the head rows under `scala_surface_version` (1); a sync that finds
it missing or at another version re-resolves every Scala file and rebuilds the
rows. Neither is a canonical surface.

C# surface rows record what C# resolution reads of a C# file by the readers it
uses: `csharp_surface:<path>` holds the JSON `{"globals", "global_statics",
"heads"}`: sorted, the namespaces its `global using`s import and the types its
`global using static`s name, and each class, interface, struct and enum head's
name, qualified name and the bases each of the two readers reads from it
(`bases`, seven lines; `supers`, nine lines with `<…>` and `(…)` dropped; in
node order; a head listing no base to either has no entry). A file with none of
these has no row. They are written, withdrawn and checked like the head rows
under `csharp_surface_version` (2); a sync that finds it missing or at another
version re-resolves every C# file and rebuilds the rows. Neither is a canonical
surface.

Member surface rows record what a C#, Java, Kotlin or Swift call through a declared
member, or a Dart member read, reads of a file's classes: `member_surface:<path>`
holds the JSON `{"classes": [{"name", "qualified_name", "supers", "digest"}]}`,
one entry per class, struct, interface and enum in node order, with the
supertypes its head names and a digest of its member-level lines, its head (nine
lines, cut at the first `{`) and the type parameters it declares. A Dart entry
also holds `head`, the digest of its head and type parameters alone,
`lines`, its member-level lines as `<depth>\t<text>`, so a sync can read the
type a member had before and the members its ancestry declared, and
`statements`, its member declarations as a chain's typing reads them
(whitespace collapsed, a block shown as `{}`, an argument or parameter list as
`()`, a function's arrow body as `=> ;`); a Dart file's row also holds `top`,
its top-level declarations the same way, a type's body shown as `{}`. A file with no such declaration has no row. They are
written, withdrawn and checked like the head rows under `member_surface_version`
(4); a sync that finds it missing or at another version re-resolves every C#,
Java, Kotlin, Swift and Dart file and rebuilds the rows.
Neither is a canonical surface.

Ruby head rows record what a bare Ruby call reads of a file's classes and
modules: `ruby_heads:<path>` holds the JSON `{"entries": [{"qualified_name",
"kind", "superclass", "mixins"}]}`, one entry per class and module in file
order, with the superclass its first line writes (`::` kept when it roots the
name) and every `include`, `extend` and `prepend` constant a line of its body
writes, as written. A file with no class or module has no row. They are
written, withdrawn and checked like the head rows under `ruby_heads_version`
(1); a sync that finds it missing or at another version re-resolves every Ruby
file and rebuilds the rows. Neither is a canonical surface.

CFML component rows record what a bare call in a component reads of a `.cfc`
file: `cfml_heads:<path>` holds the JSON `{"components", "extends"}`, the
lowercased names of the classes the file declares and the `extends` path its
text writes before its first function, as written. A `.cfc` file with neither
has no row. They are written, withdrawn and checked like the head rows under
`cfml_heads_version` (1); a sync that finds it missing or at another version
re-resolves every CFML file and rebuilds the rows. Neither is a canonical
surface.

Solidity head rows record what a bare Solidity call reads of a file's type
declarations: `solidity_heads:<path>` holds the JSON `{"types": [{"name",
"supers"}]}`, one entry per contract, interface, library and struct, sorted,
with the bases its `is` clause names as resolution reads them. A file with no
type has no row. They are written, withdrawn and checked like the head rows
under `solidity_heads_version` (1); a sync that finds it missing or at another
version re-resolves every Solidity file and rebuilds the rows. Neither is a
canonical surface.

The Shopify theme row records which directories hold a Shopify theme whose
files the index holds: `shopify_themes` holds the sorted JSON array of the theme
roots the indexed Liquid files sit in (project-relative, `""` for the project
root), read from the theme markers on disk. Every full index, migration and sync
writes it, last, under the `shopify_themes_version` marker (1), withdrawn and
restored like the head rows; a sync that finds the marker missing or at another
version hands every indexed JSON template to its per-path pass, re-resolves
every Liquid file and rebuilds the row. A sync records the roots it found moved
under `shopify_themes_pending` before its per-path pass and deletes the key once
it finishes; the next sync takes up any roots a stopped one left there. None of
them is a canonical surface.

Swift head rows record what Swift type resolution reads of a file's type
declarations: `swift_heads:<path>` holds the JSON `{"entries":
[{"qualified_name", "kind", "extension", "supertypes", "inherits", "written",
"reducer"}]}`, one entry per class, struct, enum, protocol and type alias,
sorted, with whether the declaration is an `extension`, the last segments of
the supertypes its head names by the two readers resolution uses, the nested
path an extension writes (`API::PackageController` for `extension
API.PackageController`) and whether an enum is a TCA `@Reducer`. A file with no
type declaration has no row. They are written, withdrawn and checked like the
head rows under `swift_heads_version` (2); a sync that finds it
missing or at another version re-resolves every Swift file and rebuilds the
rows. Neither is a canonical surface.

Objective-C head rows record what a message reached by name reads of a file's
classes and properties: `objc_heads:<path>` holds the JSON `{"entries":
[{"kind", "name", "written"}]}`, one entry per class (`@interface`,
`@implementation` and category alike) and property, sorted, with the
superclass a class's first line names after `@interface Name :` and the class
a property's `@property` line declares it as, or `null`. A file with neither
has no row. They are written, withdrawn and checked like the head rows under
`objc_heads_version` (1); a sync that finds it missing or at another version
re-resolves every Objective-C file and rebuilds the rows. Neither is a
canonical surface.

Go head rows record what a Go call reads of a file's type declarations:
`go_heads:<path>` holds the JSON `{"entries": [{"name", "embeds", "mentions",
"digest", "imports"}]}`, one entry per struct, interface and type alias (a defined type `type A B` or an
alias `type A = B`), sorted, with the names of the types its declaration embeds, every name its
declaration's text mentions, a 64-bit FNV-1a digest of that text (comments
stripped), and the import path each package qualifier the declaration writes
binds in its file (`dep=example.com/app/store1`). A file
with no type declaration has no row. They are written, withdrawn and checked
like the head rows under `go_heads_version` (1); a sync that finds it missing
or at another version re-resolves every Go file and rebuilds the rows. Neither
is a canonical surface.

PHP head rows record what a PHP call reads of a file's types: `php_heads:<path>`
holds the JSON `{"entries": [{"qualified_name", "kind", "supers"}]}`, one entry
per class, trait, interface and enum, sorted, with the qualified names
(`App\\Models::Entity`) its `extends` clause and its body's trait `use`s name,
each read through the file's `namespace` and `use` imports. A file with no type
has no row. They are written, withdrawn and checked like the head rows under
`php_heads_version` (1); a sync that finds it missing or at another version
re-resolves every PHP file and rebuilds the rows. Neither is a canonical
surface.

Dart head rows record what a bare Dart call reads of a file's types:
`dart_heads:<path>` holds the JSON `{"entries": [{"name", "extension", "supers",
"on"}]}`, one entry per class, mixin, enum and extension in source order, with
whether it is an extension, the names its head extends, mixes in, implements or
sits `on` (comments and type arguments dropped), and the type the first line of
its name's first declaration puts an extension `on`, type arguments kept. A file
with no type declaration has no row. They are written, withdrawn and checked
like the head rows under `dart_heads_version` (1); a sync that finds it missing
or at another version, or a row it cannot read, withdraws the marker before
changing anything, re-resolves every Dart file and rebuilds the rows. Neither is
a canonical surface.

Dart library rows record what a Dart name or import reads of a file's
directives: `dart_library:<path>` holds the JSON `{"library", "part_of_uri",
"part_of_name", "parts", "imports", "exports"}`, each key only when the file has
it: the `library` name, the URI or library name its `part of` gives, its `part`
URIs, and each `import` and `export` in source order as `{"uris", "prefix",
"show", "hide"}` (the URI and its conditional alternatives, the `as` prefix, and
the names its combinators let through or hide, sorted). A file with no
directive has no row. They are written, withdrawn and checked like the head
rows under `dart_libraries_version` (1); a sync that finds it missing or at
another version, or a row it cannot read, withdraws the marker before changing
anything, re-resolves every Dart file and rebuilds the rows. Neither is a
canonical surface.

Lua module rows record what a Lua call in another file reads of a Lua file:
`lua_module:<path>` holds the JSON `{"locals", "reads", "globals", "surface"}`:
every `local` declaration in source order as `[name, kind, line]`, the modules
its aliases `require` (read from each variable's initializer, as resolution
reads it, and from every `local … = …` line), the last member of every dotted
chain written after an `=` (each shorter chain's too, read in the code and with
its comments removed), and a digest of its functions and its variables with
their locality, both in source order, and of the first export of each name with
the declaration of the local its right side starts from. Every Lua file has a
row. They are written, withdrawn and checked like the head rows under
`lua_modules_version` (1); a sync that finds it missing or at another version,
or a row it cannot read, withdraws the marker before changing anything,
re-resolves every Lua file and rebuilds the rows, even with nothing changed.
Neither is a canonical surface.

The case-folded lane stores no rows, only its marker:
`case_folded_names_version` (1) is written by a full index, a migration and
every sync whose resolution is persisted, and withdrawn with the others before
a sync's first change. A sync that finds it missing or at another version
re-resolves every PHP, Pascal and CFML file. It is not a canonical surface.

The R base-binding lane stores no rows, only its marker:
`r_base_bindings_version` (1) is written by a full index, a migration and every
sync whose resolution is persisted, and withdrawn with the others before a
sync's first change. A sync that finds it missing or at another version
re-resolves every R file. It is not a canonical surface.

The Rust receiver lane stores no rows, only its marker: `rust_receivers_version`
(1) is written by a full index, a migration and every sync whose resolution is
persisted, and withdrawn with the others before a sync's first change. A sync
that finds it missing or at another version re-resolves every Rust file. It is
not a canonical surface.

`resolved_refs_version` vouches that every file's rows in `unresolved_refs` and
`resolved_refs` are what extracting it again gives. Its value is `1:` and the
sha256 of the inputs that decide what an unchanged file's extraction yields:
the extension overrides, `max_file_size`, the Godot DSL configuration, the
extraction version and the `frameworks_detected` row. Only a full index (`init`,
`index`, the rebuild of an outdated index) writes it, once resolution and
framework finalization are persisted. A sync reads it before its first change,
withdraws it with the other markers at that change, and writes it back once the
sync is persisted only when it held at the start and the digest is the same at
the end; a sync never creates it. While it holds, a sync re-resolves an
unchanged dependent from the stored rows instead of extracting it, except
`project.godot`, whose extraction reads other files. A sync that failed partway
and an index whose inputs moved keep
extracting dependents until the next full index. It is not a canonical surface.

## FTS5

`nodes_fts` is an external-content FTS5 table backed by `l_nodes` (keyed on
`rid`):

```sql
CREATE VIRTUAL TABLE IF NOT EXISTS nodes_fts USING fts5(
  id,
  name,
  qualified_name,
  docstring,
  signature,
  content='l_nodes',
  content_rowid='rid'
);
```

Triggers `nodes_ai`, `nodes_ad`, and `nodes_au` (`AFTER INSERT` / `DELETE` /
`UPDATE ON l_nodes`, referencing `NEW.rid` and `OLD.rid`) maintain FTS rows as
physical node rows change. No tokenizer is specified, so the bundled SQLite
FTS5 default applies. The bundled build must support FTS5; schema creation fails
instead of silently switching to a weaker search backend.

FTS5 shadow tables and SQLite-owned `sqlite_sequence`/`sqlite_stat1` can appear in
`.schema`. The canonicalizer accounts for the expected internal objects while
preserving application DDL.

## Application indexes

The base schema creates:

- node indexes on kind, name, qualified name, file path, language,
  `(file_path, start_line)`, and `lower(name)`;
- edge indexes on kind, `(source, kind, target)`, `(target, kind)`, provenance, the
  unique semantic identity tuple, and the partial `idx_edges_synthesis_site`
  over synthesized edges' `metadata.registeredAt` (only rows whose metadata
  names `synthesizedBy`; `json_valid` guards keep malformed metadata out);
- file indexes on language and the partial `generated = 1` set;
- unresolved-reference indexes on source node, name, file path, and
  `(from_node_id, reference_name)`;
- resolved-reference indexes on `(from_node_id, line, col)` and file path;
- on every layered table, the partial unique index of its key within a layer
  (above), an index on the key alone where the key is not the edge identity,
  `idx_*_nonbase` on `(layer, born, died)` over rows that are not live root
  rows, and `idx_*_root_born` on `born` over root rows written after epoch 1.
  The last two are what a lens reads to find the rows it must hide, and both
  are empty in a single-layer index;
- `idx_hidden_layer` on `hidden(layer, died)`: a layer's own hide records,
  which removing a layer and dropping dead records walk.

The former `idx_edges_source` and `idx_edges_target` are intentionally absent:
the composite indexes cover their left-prefix lookups.

## Connection policy

Normal write-capable connections are configured in this order:

```sql
busy_timeout = 5000 ms
foreign_keys = ON
journal_mode = WAL
journal_size_limit = REM_GRAPH_WAL_VALVE_MB (default 256 MiB)
synchronous = NORMAL
cache_size = -64000
temp_store = MEMORY
mmap_size = 268435456
```

Every explicit transaction on such a connection begins `IMMEDIATE`, holding
SQLite's write lock from `BEGIN`, so a second writer waits for it within
`busy_timeout`. A `DEFERRED` transaction that read before writing would instead
fail its first write at once (`SQLITE_BUSY`, or `SQLITE_BUSY_SNAPSHOT` after the
other writer committed), since SQLite does not retry such an upgrade. The
chunk snapshot reads that only read open `DEFERRED` transactions and take no
write lock.

A rebuild validates its exclusive `IndexLease` between file-touching PRAGMAs.
Bulk indexing temporarily uses `synchronous=OFF` and a larger page cache, turns
memory mapping off (`mmap_size=0`, so database pages are not held twice), and
normally disables WAL autocheckpoint. Each of its write loops (file and node
rows, edges, references, resolution, and the semantic chunk pass) then folds
the log back into the database once it passes `REM_GRAPH_WAL_VALVE_MB`, so the
`-wal` sidecar stays near that size however large the project is. A fallible
finalizer restores defaults, compacts, and publishes the completed namespace.
Early failure leaves the building namespace unreadable rather than publishing a
partial database.

An incremental sync and readers never wait for each other. A sync of a `Current`
store at the current schema takes `sync.lock` (one sync at a time, waiting at
most 30 seconds for a running one) and a shared `index.lock` lease, like a
reader. It begins one SQLite transaction (`BEGIN IMMEDIATE`) that holds every
write of the sync, from the mark its lens leaves on the layer to its end; the
store's own transactions become savepoints of it. A reader reads the database at
one snapshot under its own shared lease, so it answers at once and sees none of
the sync's writes, graph or chunks.

The sync ends by committing its transaction, which is when its writes become
visible to a reader that opens after it, all of them at once; a reader already
open keeps its snapshot. It then folds the log into the database file without
waiting for any reader, and closes: with no reader open the log is folded whole
and emptied, and an open snapshot stops the checkpoint at the frames it still
needs, which the log keeps for a later checkpoint while readers read them
through. A sync that fails, or whose process dies, before it commits leaves none
of its writes: the index stays as it was before it, and the watcher keeps the
failed batch of paths to sync again. That holds when SQLite itself rolls the
transaction back after an error (a full disk, an I/O error): while the
transaction is open a commit hook refuses every commit but the sync's final
one, so no later write commits on its own, and the sync fails with the lost
transaction instead of reporting success. A store that is not `Current` or whose
schema a migration must move is synced under the exclusive lease instead, as
every other writer writes.

Readers and writers are state-gated. The permanent lock file is a capability
tied to the resolved database parent; a path string or stale PID alone is not
write authority. A reader reads SQLite's write-ahead log as any WAL reader does:
the log of a running sync or of a dead writer is read through, and a checkpoint
a writer died in is never seen through a snapshot, so no sidecar makes a
`Current` database unreadable. A reader may create `-wal` and `-shm`, and marks
in `-shm` the snapshot it reads. A writer's connection never folds or deletes
the log when it closes (every writer folds it with an explicit checkpoint
instead), so both sidecars outlive it: a reader without write access to the
index directory, in a read-only sandbox or mount, opens the database through
them, and SQLite reads the log through a private copy of its index. Every
exclusive `index.lock` acquisition waits for `sync.lock` to be free as well as
for every shared lease, so no rebuild, migration, `uninit` or layer removal
starts while a sync runs. `sync.lock` is created by the first incremental sync
and never deleted.

An exclusive acquisition is not starved by readers whose leases overlap
without a break. A waiting writer holds `gate.lock` exclusively, and a reader
holds it shared only around its one attempt at `index.lock`; so once a writer
waits, no new reader starts, and the writer waits only for the requests already
running. A thread that already holds a shared lease takes another without
queueing (the first may wait on it), and `status` does not queue. A writer that
has kept the gate for 2 seconds (a reader that does not finish) lets readers in
for 200 ms and queues again, so no reader stalls for longer. A sync takes
`sync.lock` as a reader takes its lease, holding the gate shared around its
one attempt, so once a writer queues no new sync starts either; a writer that
waits while `sync.lock` is held leaves the gate to that running sync. The gate orders arrivals and is no lock authority: a version that does
not know it is still correct, without the priority. It is created with the
namespace, or by the first writer that holds `index.lock` in a namespace
without one, and never deleted.

## Canonical schema proof

Run the store tests and full oracle rather than comparing prose:

```bash
cargo test --locked -p rem-graph-store schema_parity
cargo test --locked -p rem-graph-bench --test equivalence
```

The oracle normalizes schema syntax consistently, but it does not make SQLite
file bytes reproducible. Database page counters, WAL state, and row IDs are not
canonical graph output; committed `schema.sql` and canonical JSON are.
