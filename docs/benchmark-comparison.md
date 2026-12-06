# Benchmark comparison with two other Rust code-graph tools

This page records one comparison run: method, commands, run counts and dispersion.
It is evidence for the figures on the landing page, not a promise about other
repositories or machines. The committed harness and its result status are in
[`benchmark.md`](benchmark.md) and [`benchmark-results.md`](benchmark-results.md).

## Subjects

| Tool                     | Version            | How it was obtained                                                                                       |
| ------------------------ | ------------------ | --------------------------------------------------------------------------------------------------------- |
| RemGraph                 | `c0b5432` (0.55.2) | `cargo build --release -p rem-graph-rs --bin rem-graph -j 8` with the pinned toolchain, about two minutes |
| sunerpy/codegraph-rust   | v0.57.0            | release archive, SHA-256 verified against `SHA256SUMS`                                                    |
| Jakedismo/codegraph-rust | `75439a1` (1.0.0)  | `cargo build --release -p codegraph-mcp-server --bin codegraph`, about seven minutes                      |

The sunerpy `main` branch was six commits ahead of v0.57.0 when the run was made.

## Corpus and environment

- A private monorepo (TypeScript, Ruby, Python, Vue, Markdown) at one pinned commit,
  copied with `git archive` so that every tool indexes the same tracked files:
  39,451 files, of which 20,039 are source files the tools index.
- Apple Silicon, 12 cores, 48 GB, macOS, an APFS volume. Other applications were
  running, so absolute times carry that noise; only one build or benchmark ran at a time.
- Each tool indexed its own APFS clone of the copy (`cp -cR`). RemGraph used the model
  from the Hugging Face cache; the no-model row sets `REM_GRAPH_SEMANTIC=0`.

The corpus is not public, so the run cannot be repeated byte for byte. The method below
can be repeated on any repository that has a commit history and a few declared terms.

## Commands

All tools were driven through their shell CLI, one process per call, with `-j`:

```bash
rem-graph init                       # codegraph init for sunerpy; codegraph index . --index-tier fast for Jakedismo
rem-graph search NAME -p . -j -l 10
rem-graph callers NAME -p . -j --file FILE
rem-graph callees NAME -p . -j --file FILE
rem-graph impact  NAME -p . -j --file FILE
rem-graph node    NAME -p . -j -f FILE
rem-graph explore "QUESTION" -p . -j
rem-graph semantic "QUESTION" -p .
REM_GRAPH_NO_DAEMON=1 REM_GRAPH_NO_WATCH=1 rem-graph sync .
```

Time and peak RSS come from `/usr/bin/time -l` (wall, user plus system CPU, `maximum
resident set size`). Query latency is the wall time of the whole process.

## What was measured

| Measure           | Definition                                                                                                                 | Runs                                                |
| ----------------- | -------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------- |
| Cold index        | `init` on an empty state directory                                                                                         | RemGraph twice (223 s, 248 s); each other tool once |
| `sync`            | nothing changed; one `.ts` file appended; 50 `.ts` files appended; the new symbol must then be found in every touched file | once per tool                                       |
| Query latency     | 60 symbols (definitions that 60 real commits added), one call each; median and 95th percentile                             | 60 per command                                      |
| Exact-name search | `search NAME`; hit if a result has the right name and file                                                                 | 60                                                  |
| Locate            | the commit subject as `explore` query; recall of the commit's anchor names and files in the answer                         | 60 tasks                                            |
| Trace             | `explore ANCHOR` (and callers + callees + explore); recall of anchors the commit added in other files                      | 21 tasks                                            |
| Callers agreement | Jaccard of caller sets per symbol between RemGraph and sunerpy                                                             | 57 symbols with a non-empty set                     |

Ground truth is the repository's own history: each of 60 `feat`/`fix` commits is a task,
its subject is the query, and its anchors are definitions it added that still exist
(821 in all). Names are matched as whole words in the answer text.

## Terms

84 declared phrases and 55 declared flows from the project were used. Two query sets,
each phrase asked twice (the bare phrase, and "where is PHRASE handled"):

- **Declared phrases** (84 phrases, 168 queries). Truth: the names the term maps to. The
  author of the mapping also wrote the truth, so this shows the mechanism and its lift,
  not generalisation.
- **Held-out phrases** (80 phrases, 160 queries). Phrases of declared flows that are not a
  term; truth: the flow's entry steps. Terms apply only where a term phrase occurs.

| Query set                              | RemGraph with terms | without terms | sunerpy |
| -------------------------------------- | ------------------- | ------------- | ------- |
| Declared phrases: `explore` hit        | 0.964               | 0.173         | 0.101   |
| Declared phrases: `semantic` top 5 hit | 0.714               | 0.042         | –       |
| Held-out phrases: `explore` hit        | 0.237               | 0.237         | 0.069   |
| Held-out phrases: `semantic` top 5 hit | 0.081               | 0.081         | –       |

Held-out phrases are flow phrases without a term: a flow's `phrases` do not change the
search, so their row is flat. Of the 60 commit subjects, one holds a declared phrase
(`course stage`, checked against the current table). Terms were also applied to the 60
commit tasks with the five phrases whose targets share
a name with an anchor removed: name recall 0.577 without, 0.574 with all terms, 0.577
with the filtered set.

## Layers

One ticket worktree of the reference repository, 20 files changed and committed on a
branch `ticket/feat/1`, created with `rem-graph init <worktree> --parent <root>`:

|                                    | Result                                                     |
| ---------------------------------- | ---------------------------------------------------------- |
| Root `init` (full index)           | 261 s, 1.4 GiB peak RSS, 2,949 MiB on disk                 |
| Child `init --parent`              | 8.1 s, 391 MiB peak RSS, 3.0 MiB added to the shared store |
| `callers` p50, child and root      | 10 ms each (five runs)                                     |
| `sync` with nothing changed, child | 1.5 s                                                      |
| Marker symbol added in the ticket  | found in the ticket, not found in the root                 |
| A symbol from the root             | found in the ticket                                        |

One ticket, one run. Several concurrent tickets were not measured.

## Not measured

- Jakedismo/codegraph-rust query accuracy: its CLI and MCP expose four LLM-driven tools
  and no deterministic search, callers or impact, and it needs an embedding and a language
  model provider. Its full index did not finish within 70 minutes (killed at about 2.6 GB
  written); on a 544-file subset it took 31.3 s.
- Daemon effect: CLI latency was the same with and without the daemon, so the effect on
  long sessions was not isolated.
- Other languages, other machines, Linux, Windows, and repositories under or over this size.
