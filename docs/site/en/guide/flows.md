# Business flows

Declare once which symbols, events, jobs, UI screens, configs, and tests make up a real business behavior—so every `explore`, `node`, `impact`, and `semantic` answer surfaces the full workflow automatically.

<FlowDiagram kind="business-flows" locale="en" aria-label="How RemGraph links declared business flow JSON files to indexed symbols and verifies flow steps in CI." caption="Declared business flows link entry points, events, UI, and tests to real symbols—verified automatically by rem-graph flows check." />

## Business flows vs. project terms

A static call graph follows direct imports and function calls, but real features cross boundaries the graph cannot see statically: message buses, background queues, injected interfaces, UI views, config files, and end-to-end specs. A **business flow** records those landmarks once so the next developer or agent extends the existing flow instead of building a parallel copy.

- **A flow** answers _"what else belongs to this behavior?"_ after the reader has found a symbol or used a flow phrase.
- **A term** answers _"which symbol do these domain words mean?"_ and changes what `explore` searches for and which definition `semantic` shows last.

Flow `phrases` **never** change what is searched. For any phrase written in domain words that do not appear in the codebase, pair the flow with a [Project term](terms.md) pointing to the flow's `entry` symbol.

## Prerequisites

- **Indexed project**: Run `rem-graph init .` (see [Quick start](quick-start.md)).
- **Real behavior boundaries**: Identify one concrete behavior someone would ask to change (for example `"student-enrollment"`), not an entire layer (`"services"`) or module.
- **Built-in agent guide** _(optional)_: Run `rem-graph flows guide` to print the concise authoring rules that coding agents read before drafting or importing a flow.

## Core steps

### Step 1: Draft a starting skeleton from the entry point

Use `flows draft` on the behavior's entry symbol to trace resolved static calls (default `--depth 3`, up to 20 steps) and guess roles from file paths and names. `draft` prints JSON to stdout and saves nothing.

```bash
rem-graph flows draft EnrollmentController.create -p . --depth 3
```

If multiple symbols share the same name, pass `--file <path>` to disambiguate. Review the draft carefully: remove unrelated helpers and add the handoffs the static call graph cannot see (events, queues, jobs, UI, config, and tests).

### Step 2: Refine the `<id>.json` declaration

Each flow is one JSON file named `<id>.json` inside `.rem-graph/flows/` (or the directory configured by `[flows] dir` in `config.toml`).

```json
{
  "id": "student-enrollment",
  "title": "Student enrollment",
  "description": "A student picks a course; the seat is checked, saved, announced.",
  "phrases": ["enroll a student", "sign up"],
  "related": ["group-enrollment"],
  "steps": [
    { "role": "entry", "symbol": "EnrollmentController.create" },
    {
      "role": "logic",
      "symbol": "EnrollmentService.enroll",
      "note": "New enrollment kinds go here, not in a new service."
    },
    {
      "role": "event",
      "symbol": "EnrollmentCreatedHandler.handle",
      "via": "event enrollment.created"
    },
    { "role": "test", "file": "test/enrollment.e2e-spec.ts" }
  ]
}
```

**Schema rules:**

- **Required top-level keys**: `id` (must match the filename; letters, digits, `-`, `_`, `.` only, and must not start with `.`), `title`, `description`, `steps`. Optional: `phrases`, `related`. Unknown keys are refused (that flow is skipped while other flows still load).
- **Step fields**: `role` plus `symbol`, `file`, or both. Optional: `kind` (`method`, `class`, `component`, ...), `via` (how control crosses a non-static boundary), and `note` (a short warning where someone extending the feature could go wrong).
- **Standard roles**: `entry`, `guard`, `logic`, `storage`, `event`, `job`, `ui`, `config`, `test`. Other roles are accepted with a warning.
- **Avoid shared utilities**: Never list generic loggers, base repositories, or config loaders as steps—every answer containing that helper would claim your flow, and answers display at most three flows.
- **File-only steps**: A step with only `file` labels every symbol in that file; reserve it for tests, config, or templates rather than large source files.

### Step 3: Import the flow and optionally version it in Git

Validate and save the file into your flows directory with `flows import` (pass `-` to read from stdin; pass `--force` to overwrite an existing flow):

```bash
rem-graph flows import student-enrollment.json -p .
```

To review flows in pull requests alongside code, store them in a tracked directory (for example `docs/flows`) and configure `[flows]` in `.rem-graph/config.toml`:

```toml
[app]
name = "my-project"

[flows]
# Project-relative path. Absolute paths, `..`, and symlinks are refused.
dir = "docs/flows"
```

Flow inspection, validation, and import subcommands (`list`, `show`, `touched`, `check`, `import`) accept `--dir <path>` to override `[flows] dir` in CI (`flows guide` takes no flags; `flows draft` prints JSON to stdout without reading or writing the flows directory). Because flows are read on every query, edits take effect immediately without running `rem-graph sync`.

### Step 4: Verify resolution and inspect the rendered skeleton

Run a four-part check after importing or editing a flow:

```bash
# 1. Sync the index and check every declared step across all flows
rem-graph sync . && rem-graph flows check -p .

# 2. Inspect the resolved skeleton (full vs. compact outline)
rem-graph flows show student-enrollment -p .
rem-graph flows show student-enrollment --outline -p .

# 3. Confirm the entry symbol links to the flow
rem-graph node EnrollmentController.create -p .

# 4. Confirm a multi-word phrase opens the explore answer with the flow's steps
rem-graph explore "enroll a student" -p .
```

Each step resolves to one of four states:

- `ok`: exactly one matching definition (overloads in one file count once), or the file exists for a file-only step.
- `moved`: no longer in its declared `file`, but uniquely defined in one other file (reported by `flows check`, does not fail exit code).
- `ambiguous`: multiple definitions match (exits non-zero in `flows check` and labels nothing).
- `missing`: no definition or file matches (exits non-zero in `flows check` and labels nothing).

`ok` confirms uniqueness, not intent—always read `flows show <id>` to verify every step points to the right place in execution order.

### Step 5: Track drift and changed flows in Git and CI

RemGraph never rewrites flow declarations automatically. After refactoring code, check which flows were touched by your diff and whether any step broke:

```bash
# List flows whose declared or resolved step files changed since origin/main
rem-graph sync . && rem-graph flows touched -p . --base origin/main

# Gate CI on missing, ambiguous, or unreadable declarations
rem-graph sync . && rem-graph flows check -p . --dir docs/flows
```

`flows touched` compares against `HEAD` by default (or the merge base with `--base <ref>`), includes uncommitted and untracked files, and always exits `0` as a review aid. For full static callers/dependents beyond declared steps, use `rem-graph impact`.

## How business flows appear in CLI and MCP answers

Once declared, flows surface automatically across the tools agents already call:

| Tool / Command                    | How flows appear                                                                                                                                                                                                                                                                                                                                                                   |
| --------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `rem_graph_explore` / `explore`   | If the query uses a **multi-word** flow phrase, the answer **opens** with a `### Flows this question names` block (up to 2 flows, longest phrase first, capped at ~1/5 of the answer budget) showing steps, `path:line`, `via`, and `note` ahead of any source code. Single-word phrases or matched step symbols appear in a closing `### Business flows` section (up to 3 flows). |
| `rem_graph_flow`                  | Reads flows directly: omit `id` and `query` to list all flows and step health; pass `query` to filter (auto-inlining the top match's skeleton in 1 turn when unambiguous, plus up to 5 other matching flows); pass `id` for the full skeleton (`detail: "full"`, default) or compact structure (`detail: "outline"`, omitting notes and signatures).                               |
| `rem_graph_node` / `node`         | Appends `### Business flows` when the inspected symbol belongs to a resolved flow step.                                                                                                                                                                                                                                                                                            |
| `rem_graph_impact` / `impact`     | Appends `### Business flows` (and adds a `flows` field in `impact --json`).                                                                                                                                                                                                                                                                                                        |
| `rem_graph_semantic` / `semantic` | Adds a `flows` array (`[{"id", "title", "steps", "phrase"}]`) and `moreFlows` when truncated.                                                                                                                                                                                                                                                                                      |
| `rem_graph_status` / `status`     | Prints a summary line (for example `Flows: 55, 1 step missing`).                                                                                                                                                                                                                                                                                                                   |

## Troubleshooting

| Symptom                                                | Cause                                                                                       | Fix                                                                                                                   |
| ------------------------------------------------------ | ------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| `flows check` fails with `ambiguous` on a step         | Bare symbol name (like `create`) matches multiple definitions in the index.                 | Qualify the symbol as `Class.method` (or `Module::fn`) and/or add `"file": "path/to/file"` to the step.               |
| `flows check` reports `moved`                          | The symbol was moved to another file while the step still declares the old `"file"` path.   | Update the step's `"file"` field to the new path and re-run `rem-graph flows check -p .`.                             |
| A flow JSON file is ignored without failing queries    | The file contains invalid JSON, an unknown key, or an `id` that does not match `<id>.json`. | Run `rem-graph flows check -p .` to see the exact validation error and fix the JSON schema.                           |
| Asking a flow's phrase in `explore` finds no code      | Flow `phrases` never alter search queries—they only attach flow blocks to queries.          | Add a matching [Project term](terms.md) mapping that phrase to the flow's `entry` symbol.                             |
| `flows show <id> --outline --json` exits with an error | `--outline` is a human-readable compact view and does not combine with `--json`.            | Use `rem-graph flows show <id> --json` for structured output (or `rem_graph_flow` with `detail: "outline"` over MCP). |
| `flows touched` lists steps under `unresolvedSteps`    | A step's symbol is `missing` and has no declared `file`, so its diff impact is unknown.     | Fix the missing symbol first via `rem-graph flows check -p .`, then re-run `flows touched`.                           |

## Best practices

- **Keep flows focused on landmarks**: Record the key handoffs in run order (especially events, queues, jobs, UI, config, and tests) rather than every internal helper call. If a flow is too long to review, split variants into separate flows linked via `related`.
- **Keep `note` concise**: When an `explore` opening block hits its ~1/5 budget, long flows drop `via` and `note` first before truncating trailing steps.
- **Pair every non-code phrase with a Term**: Whenever a flow declares a domain phrase that does not exist in identifiers, add that phrase to `terms.json` pointing at the `entry` step.

## Cheatsheet

| Task                                 | Command / Path                                                        |
| ------------------------------------ | --------------------------------------------------------------------- |
| Default flows directory              | `.rem-graph/flows/<id>.json`                                          |
| Print authoring rules for agents     | `rem-graph flows guide`                                               |
| Draft a flow from an entry symbol    | `rem-graph flows draft Class.method -p . --depth 3`                   |
| Import / overwrite a flow JSON       | `rem-graph flows import flow.json -p . [--force]`                     |
| List all flows and step health       | `rem-graph flows list -p .`                                           |
| Show full skeleton / compact outline | `rem-graph flows show <id> -p . [--outline]`                          |
| Validate all flows (CI gate)         | `rem-graph sync . && rem-graph flows check -p . --dir docs/flows`     |
| Check flows touched by git diff      | `rem-graph sync . && rem-graph flows touched -p . --base origin/main` |

## Further reading

- [CLI reference: `rem-graph flows`](../../../cli.md#rem-graph-flows--declared-business-flows)
- [MCP reference: Business flows in answers](../../../mcp.md#business-flows-in-answers)
- [Project terms (Terms Gate)](terms.md)
- [Configuration](configuration.md)
