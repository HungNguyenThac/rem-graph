# Project terms (Terms Gate)

Bridge the vocabulary your team uses in tickets, chats, and product specs to the exact symbol names in your codebase—without changing a single line of application code.

<FlowDiagram kind="terms-hybrid" locale="en" aria-label="How RemGraph's Terms Gate maps a domain phrase from a query to declared code symbols for explore hybrid search, while semantic reserves its last slot for a mapped definition." caption="Terms Gate maps team domain phrases deterministically to exact code symbols (expanding explore queries and reserving semantic's last slot for a mapped definition)—zero LLM calls." />

## When to use a term vs. a business flow

A **term** maps a phrase people type to symbol names that the code itself does not use: domain jargon, non-English phrases, or internal nicknames. When a query contains that phrase, `explore` (CLI and MCP) appends the mapped symbol names and searches for them as if the caller had spelled them out, while `semantic` searches the question as asked and gives its last result to a mapped definition.

- **Use a term** when people ask in words that do not appear in the code (_"these words mean that code"_). Terms change **what `explore` searches for** and **the last result of `semantic`**.
- **Use a business flow** when a reader has already found the code and needs to know every landmark belonging to the same behavior (_"these parts make up one behavior"_). Flow phrases do not change what is searched.

When a feature is known by a domain phrase not present in source identifiers, declare **both**: the term finds the entry symbol, and the flow explains the rest of the behavior.

In the [benchmark comparison](../../../benchmark-comparison.md#terms) across 84 declared phrases (168 queries), declared terms lifted `explore` hit rate from **0.173** to **0.964** while held-out flow phrases without a term stayed flat (**0.237**). In a later run, the `semantic` top 5 held the declared definition for **0.851** of those queries, against **0.012** without the term. The declared names are the expected answers, so these figures show the mechanism, not accuracy on arbitrary questions. Neither the graph index nor the English embedding model guesses your private vocabulary automatically—only declared phrases are bridged.

## Prerequisites

- **Indexed project**: Run `rem-graph init .` (see [Quick start](quick-start.md)) so symbol names can be verified against a current index.
- **Real domain phrases**: Collect phrases from actual issues, PRs, support tickets, or docs rather than inventing synonyms.
- **Built-in agent guide** _(optional)_: Run `rem-graph terms guide` any time to print the concise authoring rules that coding agents read before editing the table.

## Core steps

### Step 1: Create `.rem-graph/terms.json`

By default, RemGraph reads `terms.json` inside the index directory (`.rem-graph/terms.json`). Each key under `"terms"` is a phrase; its value is a single symbol name or an array of symbol names.

```json
{
  "terms": {
    "sign up": ["EnrollmentService.enroll"],
    "pupil": ["StudentService", "enrollStudent"],
    "payment slip": "ReceiptService"
  }
}
```

**Guidelines for choosing names and phrases:**

- **Prefer `Class.method` entry points**: Point to where the behavior starts (controller action, command handler, job)—typically the `entry` step of its business flow. `explore` traverses callers and callees from there. `semantic` shows a definition only for a name defined in exactly one place, so a bare `method` that several classes share gets nothing there.
- **Put the main name first**: `semantic` shows one definition, the first that qualifies and is not already in its results.
- **Avoid generic names**: Bare names shared by dozens of files (`create`, `save`, `handle`) scatter results across unrelated modules.
- **Prefer two or three words people really say**: A longer phrase matches fewer of the ways they ask, and a common single word (`data`, `list`) fires on unrelated queries and adds both noise and extra search work. Leave `a`, `an`, and `the` out of a phrase: a question may add them, but a declared one is required (exception: with `ignore_diacritics = true`, `an` is not skipped as a connector word).
- **Do not declare words already in the code**: If the code already uses `ReceiptService`, you do not need a term for `ReceiptService`.

**Verification:** Confirm the file is valid JSON and under 1 MiB (larger files or symlinks are refused).

### Step 2: Optionally track the table in Git via `config.toml`

To review and version your project's vocabulary alongside code, move the file into your repository (for example `docs/rem-graph-terms.json`) and point `[terms]` in `.rem-graph/config.toml` at it.

```toml
[app]
name = "my-project"

[terms]
# Relative to the project root. Absolute paths, `..`, and symlinks are refused.
file = "docs/rem-graph-terms.json"
# Match "cafe" against a term spelled "café" (useful for Vietnamese or accented Latin).
ignore_diacritics = false
# Have `explore` print which terms applied to the query.
explore_note = false
```

Edits to `terms.json` take effect immediately on the next query—no `rem-graph sync` is needed. See [Configuration](configuration.md) for all `config.toml` keys.

### Step 3: Verify every declared symbol exists

A term is reported as applied even if its target symbol does not exist, so always confirm every symbol in two stages:

1. Check each symbol directly in the index to confirm it points to the intended definition:

```bash
rem-graph search EnrollmentService.enroll -p .
```

2. Sync the index and validate the entire table at once:

```bash
rem-graph sync . && rem-graph terms check -p .
```

`terms check` prints one line per mapped name:

- `ok`: resolves to one definition (test definitions count only when no production definition exists).
- `ambiguous`: multiple definitions match; their `file:line` locations are listed (ambiguity alone does not fail the exit code).
- `missing`: no definition matches; exits non-zero.

It also exits non-zero if the table is unreadable, if two phrases normalize to the same key, or if no phrases are declared.

### Step 4: Test the term on a real question

Run a real domain question through `semantic` or `explore` to confirm the right phrase fires and lands on the expected code:

```bash
rem-graph semantic "where is sign up handled" -p .
```

In `semantic` output:

- `terms` lists `[{"phrase", "names"}]` showing which terms applied (and `missing` if an applied target does not exist in the index).
- The result with `score` 0 is the definition a term gave; it comes last.
- The other results come from the question alone. Their `matched` field shows which of its words the text or path contains.

If you do not use semantic search, set `explore_note = true` under `[terms]` and run:

```bash
rem-graph explore "where is sign up handled" -p .
```

Finally, ask the same question **without** the term. If the right code already ranks first without it, drop the term to keep the table lean.

## Phrase matching rules

Understanding how RemGraph matches phrases prevents subtle misses and collisions:

| Rule                                  | Behavior                                                                                                                                                                                        | Example                                                                |
| ------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| Whole-word, ordered, case-insensitive | Words must appear in order; surrounding words do not block matching.                                                                                                                            | `"where is sign up handled"` matches `"sign up"`.                      |
| English inflection                    | Multi-word phrases match plurals (`-s`, `-es`, `-ies`) and `-ing`/`-ed`. Single-word phrases match plurals only.                                                                                | `"refund order"` matches `"refunded orders"`.                          |
| Connector words                       | Up to 3 consecutive articles / "to be" verbs (`the`, `a`, `an`, `is`, `are`, `was`, `were`, `be`, `been`, `being`) may appear between words. With `ignore_diacritics = true`, `an` is excluded. | `"refund order"` matches `"refund the order"`.                         |
| Irregular forms & word order          | Irregular forms and reversed order do **not** match automatically; declare each variant people use.                                                                                             | `"enroll"` ≠ `"enrollment"`; `"order is refunded"` ≠ `"refund order"`. |
| Identifiers are atomic                | Code identifiers (`load_user`, `UserService.save`, `Store::put`) count as one word, so phrases never match inside them.                                                                         | `"user"` does not match inside `load_user`.                            |
| Overlap precedence                    | Longest phrase (most words) wins, then closer spelling (exact → plural → `-ing`/`-ed`), then earlier position.                                                                                  | `"cancel sign up"` overrides `"sign up"`.                              |
| Diacritics                            | Set `[terms] ignore_diacritics = true` to fold accents (e.g., Vietnamese or French).                                                                                                            | `"cafe"` matches `"café"`.                                             |
| Word boundaries                       | Words are split by whitespace and punctuation; unspaced scripts (Chinese, Japanese, Thai) do not match sub-phrases inside continuous text.                                                      | Use space-delimited terms or English/code keywords.                    |

## Troubleshooting

| Symptom                                                                           | Cause                                                                                                                                                                                                      | Fix                                                                                                                                                                   |
| --------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| No terms apply at all, yet queries still return results                           | A single error (invalid JSON, unknown top-level key, empty phrase, or a symbol name containing a space) disables the whole table silently on query paths; a warning is logged to `stderr` or `daemon.log`. | Run `rem-graph terms check -p .` to see the exact parse/validation error, fix `terms.json`, and re-run `terms check`.                                                 |
| Two phrases in `terms.json` neither apply                                         | Both phrases normalize to the same word sequence (e.g., `"Sign-Up"` and `"sign up"`, `"café"` and `"cafe"` with `ignore_diacritics = true`, or duplicate JSON keys).                                       | Remove the duplicate or disambiguate the phrases, then verify with `rem-graph terms check -p .`.                                                                      |
| `explore` prints `Term "<phrase>" names <name>, which the index does not define.` | A mapped symbol was renamed, deleted, or misspelled.                                                                                                                                                       | Run `rem-graph search <new-name> -p .` to find the updated symbol, update `terms.json`, and run `rem-graph terms check -p .`.                                         |
| `[terms] file` is ignored with a warning                                          | The path is absolute, contains `..`, is a symlink, is not a regular file, or exceeds 1 MiB.                                                                                                                | Use a project-relative path to a regular file under 1 MiB (e.g., `file = "docs/rem-graph-terms.json"`).                                                               |
| `rem-graph node` does not display the declared term label on a symbol             | The phrase maps to an ambiguous name that resolves to multiple definitions.                                                                                                                                | Narrow the name to `Class.method` so it resolves uniquely; `explore` uses the name either way, while `node` labels and `semantic` shows only unambiguous definitions. |

## Best practices

- **Keep the table in Git** using `[terms] file = "docs/rem-graph-terms.json"` so teammates review vocabulary changes alongside code refactors.
- **Gate drift in CI**: Add `rem-graph sync . && rem-graph terms check -p .` to CI so renamed or deleted symbols fail fast instead of silently skewing queries.
- **Pair with `rem-graph status`**: `rem-graph status` and `rem_graph_status` automatically report term health (for example `Terms: 82 phrases, 2 names missing`), and `rem-graph sync` prints warnings whenever a declaration breaks.

## Cheatsheet

| Task                                     | Command / Path                                   |
| ---------------------------------------- | ------------------------------------------------ |
| Default terms file                       | `.rem-graph/terms.json`                          |
| Print authoring rules for agents         | `rem-graph terms guide`                          |
| Sync & validate all declared terms       | `rem-graph sync . && rem-graph terms check -p .` |
| Verify a single symbol name              | `rem-graph search Class.method -p .`             |
| Inspect applied terms in semantic search | `rem-graph semantic "YOUR_DOMAIN_QUESTION" -p .` |
| Check project-wide term health           | `rem-graph status -p .`                          |

## Further reading

- [CLI reference: `rem-graph terms`](../../../cli.md#rem-graph-terms--query-terms)
- [MCP reference: Query terms](../../../mcp.md#query-terms)
- [Configuration](configuration.md)
- [Benchmark comparison: Terms](../../../benchmark-comparison.md#terms)
