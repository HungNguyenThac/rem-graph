# AGENTS.md — rem-graph-rs contributor contract

Read [`CONSTRAINTS.md`](CONSTRAINTS.md) before writing code. Do not weaken it
to make a change pass.

RemGraph is a deterministic tree-sitter + SQLite/FTS5 code knowledge graph. The
single `rem-graph` binary indexes source, resolves relationships, answers graph
queries through the CLI and MCP, and can keep an index current through a local
daemon. It contains no AI service, LLM, inference runtime, or vector database;
the only model path is a static embedding encoder (`rem-graph-embed`; index and
sync store its chunks, natural-language `explore` queries search them) over an
optional model the install scripts fetch on request.

This file is the canonical instruction source for coding agents. `CLAUDE.md`
imports it; do not create a second agent guide. Detailed, changeable behavior
belongs in [`docs/`](docs/README.md), not here.

## Navigate with RemGraph first

Before researching source in an indexed checkout, verify the index:

```bash
rem-graph status .
```

Lifecycle commands take an optional positional project path (`status` defaults to
compact health + pending output; pass `-v` or `--json` only when full stats or
machine-readable fields are needed). Research commands take their query/target(s)
plus `-p/--path` (`node` accepts up to 10 symbol targets with optional `-f/--file`,
or one file path with `--offset`/`--limit`):

```bash
rem-graph status .
rem-graph sync .
rem-graph explore "index and resolve flow" -p .
rem-graph search "ReferenceResolver" -p .
rem-graph node "ReferenceResolver" "resolve_file" -p .
```

Use `explore` for an area or call flow, `search` for a known name, `node` for
one or more symbols (bodies by default plus compact trail, `--no-trail` to omit)
or a file slice, and `impact` before a refactor. When reading 2–10 known
symbols, always combine them into **one** `rem_graph_node(symbols: ["fileA#SymA", "fileB#SymB"])`
call (omit top-level `file` across files; CLI: `rem-graph node "fileA#SymA" "fileB#SymB" -p .`)
instead of issuing parallel or looped single-symbol calls. Do not append `.` as a
positional argument to a research command. If the index is unavailable,
follow `status` recovery guidance; do not initialize or rebuild unless requested
or required by that guidance.

The committed viewer bundle in `crates/rem-graph-ui/viewer/` is minified
`make ui` output. Indexed, it adds about 3,300 symbols, nine in ten of them with
one- or two-letter names, that crowd the most-depended-on and entry-point lists,
and every name it shares with real code lowers that name's exact-match
confidence. Keep it out of a local index with `.rem-graph/config.toml`, which is
local and never committed; `rem-graph sync .` (or a running daemon) applies it:

```toml
[app]
name = "rem-graph"

[indexing]
exclude = ["crates/rem-graph-ui/viewer/"]
```

## Hard invariants

1. **Deterministic graph output.** Identical source and configuration must produce
   identical canonical nodes, edges, references, files, and query ordering.
   Incremental `sync` must converge with a clean full index.
2. **Golden compatibility.** Extraction goldens under `reference/golden/` are
   byte-stable canonical artifacts. Update them only for an intentional graph
   behavior change, with the matching corpus and regeneration evidence documented
   in [`docs/equivalence.md`](docs/equivalence.md).
3. **Stable node IDs.** Symbol IDs are
   `{kind}:{sha256("{filePath}:{kind}:{name}:{line}").hex[..32]}`; file nodes are
   `file:{relative/path}`. Paths use `/`; lines are 1-based. Within one file's
   extraction, a later declaration that collides with an earlier one at a
   different column appends `:{column}` (zero-based UTF-16 code units, upstream
   #1349), so it no longer overwrites the first. Never change this formula
   incidentally.
4. **No AI service, LLM, or inference runtime; static embeddings only.** Do not
   add AI, LLM, inference, ML-framework, tokenizer, or vector-database
   dependencies; `scripts/guardrail.sh` enforces the dependency boundary. The one
   embedding path is `rem-graph-embed`: a hand-written static encoder (token
   lookup and mean, no neural network) for two pinned, optional models: potion
   (the default) and the Blink add-on a user asks for. The binary never
   downloads a model (the install scripts do, unless `REM_GRAPH_NO_MODEL=1`),
   and one index never mixes two models' vectors. Without a usable model, semantic search runs on BM25
   and Semble's ranking alone; `REM_GRAPH_SEMANTIC=0` turns it off, and output is
   then identical to graph-only output. Graph artifacts (nodes, edges, IDs,
   goldens) never depend on the model.
5. **Project containment.** Managed state stays under the selected project index
   root. Filesystem fallbacks must prove lexical containment before probing or
   reading a path. Do not broaden project authority through ancestor discovery,
   symlink guessing, environment-global state, or another project's configuration.
   Two exceptions, both explicit: a child-layer worktree
   (`rem-graph init --parent`) reads and writes the shared index of its
   repository's root worktree, which its own `layer.json` names and which must belong to the same
   repository; and a daemon socket whose path is too long for the platform
   binds in the temporary directory, recorded in its pid record.
6. **Fail closed.** Ambiguous resolution stays unresolved. Unsafe stale source is
   served whole or omitted, never sliced using stale line ranges. Lock, checksum,
   migration, and release validation failures must stop rather than silently skip.
7. **Protocol and stdout purity.** MCP/JSON-RPC output owns stdout. Logs and
   diagnostics go to stderr. Additive fields are preferred; existing JSON, text,
   installer, and protocol contracts require explicit compatibility tests.
8. **No manual releases or version edits.** Release Please owns versions and tags.
   Distribution is GitHub Releases plus `cargo install --git`; no crate is
   published to crates.io.

## Workspace ownership

The workspace members are declared in root `Cargo.toml`; that manifest is the
authority when the list changes.

| Crate                            | Owns                                                                  |
| -------------------------------- | --------------------------------------------------------------------- |
| `rem-graph-core`                 | shared types, config, IDs, file classification, logging               |
| `rem-graph-extract`              | language detection, tree-sitter/custom extraction, scan policy        |
| `rem-graph-store`                | SQLite schema/migrations, FTS5, persistence and queries               |
| `rem-graph-resolve`              | import/name resolution and framework resolvers                        |
| `rem-graph-graph`                | traversal, impact, search scoring and query parsing                   |
| `rem-graph-mcp`                  | MCP schemas, rmcp transports, project resolution, tool rendering      |
| `rem-graph-watch`                | incremental synchronization and filesystem watching                   |
| `rem-graph-daemon`               | shared process lifecycle, IPC, registries and detach behavior         |
| `rem-graph-ui`                   | browser viewer: loopback JSON API, live channel, embedded `ui/` build |
| `rem-graph-cli` (`rem-graph-rs`) | CLI, installer, orchestration and shipped binary                      |
| `rem-graph-bench`                | equivalence oracle and reproducible benchmark harness; not shipped    |
| `rem-graph-embed`                | static encoder, Semble chunker, BM25 and hybrid ranking               |

Keep dependency direction acyclic and lower layers independent of presentation.
Extraction must not depend on store/graph. Query rendering must not leak into core
semantics. See [`docs/architecture.md`](docs/architecture.md) for the current graph.

## Change-to-proof matrix

Run the narrowest relevant tests while iterating, then the complete gate before
handoff. Do not use a narrow test to claim a workspace-wide property.

| Change                         | Minimum focused proof                                                                                        | Required documentation                                                       |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------- |
| extraction/language rules      | extractor tests; affected golden corpus; incremental/full equivalence                                        | `languages.md`, `grammar-manifest.md`, and golden recipe when behavior moves |
| resolution/framework rules     | resolver unit/integration tests; ambiguity negatives; affected golden                                        | `equivalence.md` or framework reference when public behavior moves           |
| schema/migrations/store        | schema parity; migration replay; state/lease tests; golden equivalence                                       | `data-model.md`                                                              |
| graph/search                   | graph/query tests; deterministic ordering and limit cases                                                    | CLI/MCP docs for public output changes                                       |
| MCP/protocol                   | engine tests; structural MCP goldens; rmcp stdio/HTTP/version tests                                          | `mcp.md`                                                                     |
| CLI/installer                  | command tests; installer round trips; script contract fixtures                                               | `cli.md`, README only for landing-page behavior                              |
| daemon/watch/concurrency       | lifecycle, lock, recovery, watcher and platform-focused tests                                                | architecture/CLI/MCP lifecycle sections                                      |
| release/install/checksum       | shell/PowerShell fixtures, asset-name checks, archive smoke                                                  | README install section and release workflow contract                         |
| viewer (`rem-graph-ui`, `ui/`) | crate tests over indexed fixtures; `cli_ui`; `make ui-check` (rebuilds and byte-checks the committed bundle) | `ui.md`; `cli.md` for the command                                            |
| docs/community files           | `python3 scripts/docs-check.py`; formatter; link/anchor checks                                               | update the canonical page, not a duplicate summary                           |
| website pages (`docs/site/`)   | `docs-check.py`; formatter; firlab's sync + build + `check-dist.sh` (`docs-site.yml`)                        | `docs/site/README.md`; both languages; link canonical references, never copy |

If a change alters nodes, edges, reference resolution, file classification, or
stored graph meaning, decide explicitly whether the extraction version must move.
Group related graph-semantic changes so users do not rebuild repeatedly. Schema
version and extraction version are independent.

## Documentation rules

- Public technical docs are canonical in English. The Chinese README is a
  maintained landing-page mirror, not a promise to translate every deep reference.
- Docs describe **AS-BUILT** behavior. Update the relevant page in the same change
  as code. Avoid fixed counts and point-in-time versions unless a source-contract
  test derives and checks them.
- Keep the English and Chinese README structure, commands, security claims, and
  links in sync. Move volatile CLI/IDE/protocol details into canonical docs.
- Historical entries in `docs/upstream-sync/UPSTREAM.md` and dated audit files are
  evidence: append a new entry; never rewrite an old observation to look current.
- Do not publish unmeasured performance claims. Benchmark method and results must
  identify the commit, corpus, environment, command, run count, and dispersion.
- `CLAUDE.md` must remain a regular file containing exactly `@AGENTS.md` plus a
  trailing newline.

Directory-specific rules live in [`docs/AGENTS.md`](docs/AGENTS.md).

## Validation

The authoritative local/CI entry point is:

```bash
make check
```

`make ci` is a compatibility alias for the same complete gate. `make pre-ci` adds the
viewer frontend gate (`make ui-check`: `npm ci`, svelte-check, vitest, a production
build, and a byte check of the committed bundle under `crates/rem-graph-ui/viewer`)
and a package/unpack/execute smoke over the built release bytes.
It validates workspace-version consistency before any Cargo subprocess, required
tool versions, Rust and repository-text formatting, workflow/shell linting,
Clippy with warnings denied, locked tests, a locked release build, guardrails,
and script fixtures. The version-controlled pre-push hook calls this same path.

Useful focused commands:

```bash
cargo test -p <crate> --locked <test-filter>
cargo test -p rem-graph-bench --test equivalence --locked
cargo test -p rem-graph-mcp --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
python3 scripts/docs-check.py
actionlint .github/workflows/*.yml
bash scripts/guardrail.sh
```

Coverage is tracked against an aspirational 95% target but remains informational
until it is sustainably above that target. Do not weaken tests to raise coverage,
and do not quote a cached percentage as current without re-measuring it.

## Upstream synchronization

The TypeScript reference is `colbymchenry/codegraph`; the Rust product remains
independent. Read [`docs/upstream-sync/UPSTREAM.md`](docs/upstream-sync/UPSTREAM.md)
first. Port behavior and intent, not TypeScript mechanisms. For each upstream
family record one of `PORT`, `ALREADY-HAVE`, `N/A`, or `DEFER`, with source proof,
Rust target, graph/schema/API impact, and acceptance tests. Update the ledger only
after current source and runtime evidence agree.

## Git, PR, and release discipline

- Preserve dirty work and owner-uncertain worktrees. Use an isolated worktree for
  implementation; never reset, clean, overwrite, apply/drop stashes, or delete
  another worker's state.
- Commits and PR titles use English Conventional Commits. `feat` is a minor bump,
  `fix` is a patch bump, and `feat!`/`BREAKING CHANGE` is major. Never add AI or
  co-author trailers.
- Stage specific files. Do not commit, push, merge, or mutate GitHub settings
  unless explicitly requested.
- The required check is `CI Success`. Coverage is separately informational.
- Release runs are same-run, draft-until-verified: the exact tag SHA, six platform
  archives, archive smoke, checksums, attestations, asset inventory, and source CI
  gate must pass before publication. Never describe a draft or partial run as a
  release.
- A release claim binds implementation PR head → merge → tag SHA → workflow run →
  downloaded public bytes. “Latest” is not evidence.

Canonical details: [`CONTRIBUTING.md`](CONTRIBUTING.md),
[`docs/equivalence.md`](docs/equivalence.md),
[`docs/mcp.md`](docs/mcp.md), and [`docs/upstream-sync/`](docs/upstream-sync/).
