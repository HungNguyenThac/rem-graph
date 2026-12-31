# Benchmark comparison and methodology

This page documents the repeatable methodology, subjects, corpora, and verified figures
behind the [RemGraph Benchmarks](../src/benchmarks.md) page and landing-page metrics. The committed
harness and baseline status live in [`benchmark.md`](benchmark.md) and
[`benchmark-results.md`](benchmark-results.md).

## Harbor 0.28.0 4-pillar competitive benchmark (current)

### Subjects and environment

- **Harness:** Harbor `0.28.0` across **6 arms** (`RemGraph`, `no-mcp` 0% baseline, `codebase-memory-mcp`, `Serena`, `CodeGraph`, `GitNexus`) and **2 models** (`gemini/gemini-4-hydrogen-high` and `gemini/gemini-4-neon-medium`).
- **Corpora (12 tasks total, 6 per repo):**
  - `sculta` — 300 files, **95.7K LOC Rust** workspace (public).
  - `enterprise-private` — 15,178 files, **2.49M LOC** TS/NestJS/React monorepo (unseen private codebase).
- **Headline takeaway:** RemGraph is the **only MCP server beating `no-mcp` on both models** with **12/12 pass rate** on each: **−61.2%** tokens on Gemini 4 Neon Medium (`0.92M` vs `2.37M`) and **−52.6%** tokens on Gemini 4 Hydrogen High (`4.05M` vs `8.55M`).

### Consolidated Harbor 0.28.0 results (6 arms)

| Dimension                                                        | RemGraph                             | `no-mcp` (0% baseline)      | `codebase-memory-mcp`         | Serena                        | CodeGraph                     | GitNexus                      |
| ---------------------------------------------------------------- | ------------------------------------ | --------------------------- | ----------------------------- | ----------------------------- | ----------------------------- | ----------------------------- |
| **Neon Medium · 12 Tasks (Pass · % vs `no-mcp`)**                | **12/12 · −61.2% (0.92M)**           | 12/12 · 0.0% (2.37M)        | 12/12 · +30.9% (3.11M)        | 11/12 · +29.4% (3.07M)        | 11/12 · +13.4% (2.69M)        | 12/12 · +66.4% (3.95M)        |
| **Neon Medium · `sculta` (6 Rust tasks)**                        | **6/6 · −63.1% · 6.5T · 310.0s**     | 6/6 · 0.0% · 6.2T · 237.3s  | 6/6 · +27.8% · 9.5T · 385.9s  | 6/6 · +10.3% · 9.2T · 387.6s  | 6/6 · +0.6% · 7.8T · 318.7s   | 6/6 · +76.9% · 10.0T · 461.4s |
| **Neon Medium · `enterprise-private` (6 TS tasks, 2.49M LOC)**   | **6/6 · −59.2% · 5.7T · 237.7s**     | 6/6 · 0.0% · 7.7T · 290.5s  | 6/6 · +34.3% · 8.2T · 341.5s  | 5/6 · +49.8% · 9.2T · 422.5s  | 5/6 · +27.1% · 7.5T · 290.8s  | 6/6 · +55.2% · 8.8T · 337.1s  |
| **Hydrogen High · 12 Tasks (Pass · % vs `no-mcp`)**              | **12/12 · −52.6% (4.05M)**           | 12/12 · 0.0% (8.55M)        | 12/12 · −14.9% (7.27M)        | 12/12 · −6.0% (8.03M)         | 12/12 · +7.0% (9.15M)         | 12/12 · +20.5% (10.30M)       |
| **Hydrogen High · `sculta` (6 Rust tasks)**                      | **6/6 · −40.6% · 9.8T · 226.8s**     | 6/6 · 0.0% · 10.8T · 265.6s | 6/6 · +10.8% · 12.7T · 379.5s | 6/6 · +23.3% · 12.8T · 492.8s | 6/6 · +40.6% · 13.0T · 449.1s | 6/6 · +48.1% · 14.3T · 393.9s |
| **Hydrogen High · `enterprise-private` (6 TS tasks, 2.49M LOC)** | **6/6 · −58.9% · 11.2T · 248.1s**    | 6/6 · 0.0% · 17.7T · 470.0s | 6/6 · −28.5% · 14.0T · 418.2s | 6/6 · −21.5% · 14.0T · 520.7s | 6/6 · −10.8% · 13.8T · 360.9s | 6/6 · +5.8% · 15.2T · 401.8s  |
| **Pillar 2 · `sculta` Edge F1 (Precision / Recall)**             | **0.97 (1.00 / 0.95)**               | —                           | **0.97 (1.00 / 0.95)**        | 0.92 (0.94 / 0.89)            | **0.97 (0.95 / 1.00)**        | 0.67 (0.95 / 0.51)            |
| **Pillar 2 · `enterprise-private` Edge F1 (P / R)**              | **0.89 (0.85 / 0.94)**               | —                           | 0.69 (0.74 / 0.65)            | 0.65 (0.81 / 0.55)            | **0.89 (0.85 / 0.94)**        | 0.80 (0.69 / 0.94)            |
| **Pillar 2 · Retrieval Recall@10 (`sculta` / `enterprise`)**     | **1.00 / 1.00** _(R@5: 0.95 / 0.85)_ | 0.83 / 0.47                 | 0.48 / 0.00                   | 0.75 / 0.23                   | 0.80 / 0.77                   | 0.75 / 0.00                   |
| **Pillar 2 · Post-Edit Drift % (`sculta` / `enterprise`)**       | **0.00% / 0.00%**                    | —                           | **0.00% / 0.00%**             | 33.3% / 0.00%                 | 33.3% / 33.3%                 | 33.3% / 0.00%                 |
| **Pillar 1 · Cold Index (`sculta` / `enterprise`)**              | 3.88 s / 149.6 s                     | N/A                         | **3.59 s / 48.15 s**          | 14.58 s / 202.8 s             | 4.46 s / 115.6 s              | 253.3 s / 295.3 s             |
| **Pillar 1 · Incremental Sync (`sculta` / `enterprise`)**        | **371 ms / 2.15 s**                  | N/A                         | 3.26 s / 53.16 s              | 1.88 s / 45.65 s              | 890 ms / 28.97 s              | 53.23 s / 243.76 s            |
| **Pillar 1 · Peak RAM (`sculta` / `enterprise`)**                | **301.6 MB / 1.31 GB**               | N/A                         | 235.1 MB / 2.81 GB            | 271.4 MB / 6.10 GB            | 807.3 MB / 5.05 GB            | 1.74 GB / 6.25 GB             |
| **Pillar 1 · MCP Schema Overhead**                               | **1,556 tok (6 tools)**              | 0 tok (no MCP)              | 6,380 tok (17 tools)          | 8,007 tok (22 LSP)            | 2,999 tok (8 tools)           | 2,946 tok (7 tools)           |

---

## Earlier 3-round competitive benchmark (archived · v0.63.0 · Rounds 1–3)

### Subjects and environment

| Tool                                          | Version                      | Runtime & notes                                                                           |
| --------------------------------------------- | ---------------------------- | ----------------------------------------------------------------------------------------- |
| **RemGraph**                                  | `v0.63.0` / `1a13f2e`        | Native Rust (`61.3 MiB`), tree-sitter AST + SQLite/FTS5 + offline 32 MB static embeddings |
| **`no-mcp`**                                  | local `glob` + `rg` + `read` | Built-in shell baseline, 0 MCP schema tokens                                              |
| **CodeGraph TS** (`colbymchenry/codegraph`)   | `v1.6.7`                     | Node 22 + WASM tree-sitter (`233.4 MiB`), AST-only                                        |
| **CodeGraph Rust** (`sunerpy/codegraph-rust`) | `v0.57.1`                    | Native Rust (`63.0 MiB`), AST-only                                                        |
| **`Jakedismo`** (`Jakedismo/codegraph-rust`)  | `1.0.0`                      | Native Rust + SurrealKV (`62.6 MiB`), LLM-bound query tools                               |

- **Hardware:** Apple M4 Pro (12 cores, 48 GB RAM, macOS 15.7, APFS volume).
- **Public corpora (4 pinned repos):** `fd`, `express`, `tokio` (93K LOC), and `microsoft/TypeScript` (424K LOC).
- **Private enterprise monorepo:** 2.49M LOC (11,842 indexed code files, 273K nodes, 842K edges, zero pretraining exposure).
- **Live agent harness:** `gemini-4-hydrogen-low` tokenized with `tiktoken` (`o200k_base`) inside isolated git sandboxes with a `PreToolUse` deny-all hook (`built_in_tool_attempts = 0` across 100% of runs).
- **Static timing & memory:** `/usr/bin/time -l` (`maximum resident set size` + wall time), isolated APFS clones (`cp -cR`), `REM_GRAPH_NO_DAEMON=1 REM_GRAPH_NO_WATCH=1`.

### Consolidated 3-round results

| Dimension                                                | RemGraph (`v0.63` / `1a13f2e`)                                       | `no-mcp` (`rg`+`read`)              | CodeGraph TS (`v1.6.7`)          | CodeGraph Rust (`v0.57.1`)      | `Jakedismo` (`1.0.0`)         |
| -------------------------------------------------------- | -------------------------------------------------------------------- | ----------------------------------- | -------------------------------- | ------------------------------- | ----------------------------- |
| **Private 2.49M LOC · Pass & API tokens (9 tasks)**      | **9/9 · 78,281 (−61.2%)** _(OOTB: 8/9 · 167,373)_                    | 8/9 · 201,603                       | 6/9 · 267,352                    | 9/9 · 444,907                   | N/A (LLM-bound)               |
| **Private 2.49M LOC · Actual content tokens**            | **34,624 (−80.9%)**                                                  | 181,449                             | 238,621                          | 372,504                         | —                             |
| **Private 2.49M LOC · 3 Business-flow tasks**            | **23,349 tok (−57.8% vs v0.63)**                                     | 131,957 tok                         | 198,776 tok                      | 273,563 tok                     | —                             |
| **Private 2.49M LOC · Raw context chars**                | **87.1K chars (−62.9%)**                                             | 235.0K chars                        | 440.1K chars                     | 584.6K chars                    | —                             |
| **Public `tokio` 93K LOC · Pass & API tokens (9 tasks)** | **9/9 · 63,017** _(27.7K content)_                                   | 9/9 · **52,158**¹ _(46.5K content)_ | 9/9 · 80,275                     | 9/9 · 119,669                   | —                             |
| **Multi-file research audit (2.49M LOC)**                | **9.5/10 · 198,937**² _(100% paths)_                                 | 7.5/10 · 232,881 _(88%)_            | 9.5/10 · 319,437 _(100%)_        | 6.5/10 · 206,747                | —                             |
| **`callers` / `impact` p50 (`TypeScript` 424K LOC)**     | **13.7 ms / 15.9 ms** _(11–12 MiB; p95 20.5 ms)_                     | —                                   | 94.8 ms / 94.7 ms _(65–67 MiB)_  | 125.9 ms / 128.4 ms _(173 MiB)_ | Non-deterministic             |
| **`explore --skeleton` p50 (`TypeScript` 424K LOC)**     | **136.0 ms** _(42.6 MiB)_                                            | —                                   | 510.8 ms _(338.1 MiB)_           | 203.8 ms _(176.6 MiB)_          | —                             |
| **Cold index · `TypeScript` 424K LOC**                   | **17.9 s** AST / **22.0 s** +sem _(624 MiB)_                         | N/A                                 | 86.0 s _(1.84 GiB)_              | **14.8 s** AST-only _(507 MiB)_ | Timeout (>180 s)              |
| **Cold index · 2.49M LOC (Peak RAM · Wall)**             | **1.09 GiB** *(+sem · 157–195 s)*³                                   | N/A                                 | 5.62 GiB _(AST-only · 60.1 s)_   | 1.53 GiB _(AST-only · 115.5 s)_ | Did not finish                |
| **Incremental `sync` · `TypeScript` (1 / 10 files)**     | **60–68 ms / 6.2 s** _(522 MiB)_                                     | N/A                                 | 173.7 s / Timeout (>180 s)       | 185 ms / 19.4 s _(1.0 GiB)_     | —                             |
| **MCP `tools/list` schema (`o200k`) & Worktrees**        | **1,025 tok** (5 tools) / **1,197** (6 w/ flows) · Layer-Lens +3 MiB | 0 tok                               | **465 tok** (1 tool) · No layers | 1,378 tok (4 tools) · No layers | 940 tok (4 tools) · No layers |
| **`callers` parity (Jaccard vs CodeGraph Rust)**         | **1.000** _(all 4 public repos)_                                     | —                                   | 0.498–0.942                      | 1.000 _(reference)_             | —                             |

### Disclosed trade-offs & footnotes

1. **Memorized public repos (`tokio` 93K LOC):** Because `no-mcp` pays zero MCP schema tokens and the model already knows `tokio`'s file layout from pretraining, `no-mcp` uses fewer uncached total tokens (`52.2K` vs `63.0K`). Even there, RemGraph sends **40.5% fewer actual content tokens** (`27.7K` vs `46.5K`) in fewer turns (`3.0` vs `4.0`). On the unseen 2.49M LOC monorepo, `no-mcp` scales **3.87×** (`201.6K`, 8/9) while RemGraph scales **1.24×** (`78.3K`, 9/9).
2. **Research audit single-run variance:** `9.5/10` at `198,937` tokens was measured on `rem-graph-v2-full` (`v0.63` + Terms + Flows + Guard Hooks). In the Round 3 single-shot run (`1a13f2e`), RemGraph cut tool execution time by **−51.9%** (`4.71 s → 2.26 s`) and sent the smallest raw context of all 7 arms (`91.8K` chars, 100% verified paths), while scoring `6.5/10` because the agent skipped an unindexed Grafana JSON file via local `glob`.
3. **Cold-index wall time vs RAM:** CodeGraph TS (`60.1 s`) and CodeGraph Rust (`115.5 s`) finish cold-indexing the 2.49M LOC repo faster in wall time because they skip semantic embeddings; RemGraph indexes AST + offline embeddings in `157–195 s` (across two runs) while keeping peak RAM at `1.09 GiB` (**5.2× less than CodeGraph TS**).
4. **MCP handshake reduction (`−52.2%`):** Measured against `rem-graph v0.62.0` (`3,646` total static `o200k` tokens across 6 tools + 8.5 KB instructions) down to `1,743` static tokens on no-flow repos (`1,025` for 5 tools + `718` for `<3 KB` instructions; `1,948` with `flows` enabled).
5. **Per-task Business Flow replay savings (`55,279 → 23,349`, `−57.8%`):** Replacing unfiltered Turn-1 `rem_graph_flow()` (`26,176` chars) with query-filtered `rem_graph_flow(query=...)` (`258–954` chars) cut the three 3-turn flow tasks from `18,265 → 7,954` (payment webhook, `−56.5%`), `18,786 → 8,807` (credit metering, `−53.1%`), and `18,228 → 6,588` (certification, `−63.9%`).

---

## Earlier baseline study (v0.55.2 · Terms & Layers measurements)

The sections below record the original v0.55.2 single-repository comparison (39,451 files)
that established the **Terms Gate** (`17.3% → 96.4%`) and **Layer-Lens** (`+3.0 MiB`)
measurements referenced by the search and worktree guides.

### Subjects (v0.55.2 study)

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

In this run `semantic` also searched for the mapped names. It now searches the question as
asked and gives its last result to a mapped definition
([query terms](mcp.md#query-terms)), so its two rows above are history. The declared set was
asked again on 2026-12-30: a later snapshot of the same project, 13,528 indexed files, the same
84 phrases, 168 queries, one run, `REM_GRAPH_NO_DAEMON=1`. "Without terms" searches the
question alone; "new" is a build on top of 1.2.1 (`67e2190`), binary SHA-256 `c9a60a7321b8…`.
The build of commit `4c33d00` (`aaa6d03d7d04…`), asked on 2026-12-31, gives the same 168
answers byte for byte.

| Declared phrases, `semantic` top 5                               | without terms | 1.2.1 | new   |
| ---------------------------------------------------------------- | ------------- | ----- | ----- |
| Name hit, scored as above (10 snippet lines)                     | 0.054         | 0.720 | 0.625 |
| Definition hit: a result holds the first line of a mapped symbol | 0.012         | 0.548 | 0.851 |

The two scores disagree. The name hit asks for every word of `Class.method` anywhere in the
five results taken together: the chunk of a method seldom spells its class, which counts
against the new build, and two results that hold one word each count as a hit. The definition
hit asks whether the code is there. Of the 168 queries, the new build wins 55 and loses 4 on it.
Truth is still the declared mapping, so both show the mechanism, not generalisation.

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
