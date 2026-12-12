# Layer-Lens (Multi-Worktree Isolation)

Give every Git worktree and parallel coding agent its own branch-isolated view of the code graph in seconds—without duplicating gigabytes of index data.

<FlowDiagram kind="layer-lens-overview" locale="en" aria-label="How RemGraph Layer-Lens shares one root index on main while each feature or ticket worktree stores only its own small branch delta." caption="One shared root SQLite/FTS5 index on main powers branch-isolated child worktree layers (8.1 s · 3.0 MiB delta)." />

## Why Layer-Lens?

When multiple engineers or AI agents work concurrently on different `git worktree` checkouts of a large monorepo, building a separate full index per worktree wastes minutes of CPU and gigabytes of disk and RAM.

**Layer-Lens** treats each Git branch as a **child layer** stacked on top of a single shared index stored in the root worktree (`main` or `master`):

- **Zero full rebuilds for branches**: A child layer starts with everything its parent sees and records only the files changed in its own worktree.
- **Strict branch isolation**: Symbols added or modified in a ticket worktree are visible to queries in that worktree and invisible to the root or sibling worktrees.
- **Multi-level chains**: Stacks such as `main` → `buffer/<feature>` → `ticket/<feature>/<id>` work natively.
- **Shared chunk vector segment**: Daemons serving child worktrees read the root's shared semantic vector segment (`vectorSource: "segment"`) instead of duplicating embeddings in heap memory.

### Measured cost on a monorepo

From the [benchmark comparison](../../../benchmark-comparison.md#layers) on one ticket worktree with 20 changed files (`ticket/feat/1`):

| Metric                | Root `init` (full index) | Child `init --parent` |
| --------------------- | ------------------------ | --------------------- |
| Build time            | 261 s                    | **8.1 s**             |
| Peak RSS              | 1.4 GiB                  | **391 MiB**           |
| Disk added to store   | 2,949 MiB                | **3.0 MiB**           |
| `callers` p50 latency | 10 ms                    | **10 ms**             |
| No-op `sync` (child)  | —                        | **1.5 s**             |

## Prerequisites

- **Git worktrees**: Your repository must use Git branches (detached `HEAD` is refused; create a branch with `git switch -c <branch>`).
- **Clean root worktree**: The root worktree on `main` (or `master`) must be indexed with `rem-graph init` and have a clean `git status` (no uncommitted or untracked files) when creating child layers or syncing the root while children exist.

## Core steps

### Step 1: Index the root worktree on `main`

Create the shared root index once in the worktree that has `main` (or `master`) checked out:

```bash
rem-graph init ~/src/app
```

**Verification:** Confirm `git -C ~/src/app status --short` is empty and `rem-graph status ~/src/app` prints `OK (details: status -v | commands: --help)` (`status -v` prints `Index is up to date`; `--json` reports `"extractionStatus": "current"`).

### Step 2: Create a Git worktree and attach a child layer

Create a feature or ticket worktree, then attach its branch to the parent layer with `init --parent`:

```bash
# 1. Create a new worktree on a branch
git -C ~/src/app worktree add ~/src/app-ticket-1 -b ticket/feat/1

# 2. Attach it as a child layer of the root index
rem-graph init ~/src/app-ticket-1 --parent ~/src/app
```

`<parent>` accepts either a worktree path or a branch name. If you omit `<parent>` (`rem-graph init ~/src/app-t2 --parent`), RemGraph automatically attaches a `ticket/<feature>/<id>` branch to `buffer/<feature>` (when that buffer layer exists and is in the ticket's Git history), and attaches any other branch to `main` (or `master`).

The child layer's first sync runs immediately. From that point on, `rem-graph sync`, `rem-graph explore`, `rem-graph callers`, the daemon, and MCP tools invoked in `~/src/app-ticket-1` automatically query and update that branch's isolated layer.

### Step 3: Inspect layers and daemon state

Use `rem-graph layers` for a repository-wide view and `rem-graph status --json` (or `-v` for a concise summary) for one worktree:

```bash
# List every layer, its parent, worktree status, held files, pins, and reanchorDue
rem-graph layers ~/src/app

# Detailed layer metadata for a child worktree (layerEpoch, pins, reanchorDue, vectorSource)
rem-graph status --json ~/src/app-ticket-1
```

In `status --json` on a layered index:

- `layerEpoch` shows the layer's epoch; `pins` shows `{branch, pin, epoch}` for each ancestor (`epoch - pin` is how far the ancestor has moved).
- `reanchorDue` indicates whether the child branch already contains the parent's latest clean-indexed commit and is ready to re-anchor.
- `vectorSource` reports `segment` (shared root segment), `heap`, or `none`.
- `daemonRegion` identifies the worktree's region daemon (`root` or `buffer/<f>`), along with `daemonLayers` and `syncQueue`.

### Step 4: Re-anchor after rebasing or merging the parent

A child layer continues reading its parent at the snapshot pinned when the child was created. After you rebase your branch onto `main` (or merge `main` into it), files changed on `main` appear as diffs inside the child layer until you **re-anchor**:

```bash
rem-graph sync --reanchor ~/src/app-ticket-1
```

`sync --reanchor` atomically updates the child's pin to the parent's current state, syncs the worktree once so the child stores only its own changes, and drops dead parent rows that no remaining layer sees. Readers see either the before or after state—never an intermediate state.

To re-anchor automatically whenever `reanchorDue` becomes true (including during background watcher syncs), configure `[layers]` in the shared index's `.rem-graph/config.toml`:

```toml
[app]
name = "my-project"

[layers]
# "manual" (default): only re-anchor on `rem-graph sync --reanchor`
# "auto": re-anchor automatically on sync when the parent moves ahead on a commit the child already contains
reanchor = "auto"
```

### Step 5: Remove or prune finished layers

When a ticket finishes or its worktree is removed, clean up its layer without affecting any other branch:

```bash
# Remove the layer from inside an existing child worktree
rem-graph uninit --force ~/src/app-ticket-1

# Remove a layer whose worktree is already gone
rem-graph layers rm ticket/feat/1 -p ~/src/app

# Preview and prune deleted branches + leaf branches already merged into their parent
rem-graph layers prune --merged --dry-run -p ~/src/app
rem-graph layers prune --merged -p ~/src/app
```

Moving a layer to a different parent is simply `rem-graph uninit --force <worktree>` followed by `rem-graph init <worktree> --parent <new-parent>`.

## Operational rules & shared daemon notes

- **Root cleanliness**: While child layers exist, the root worktree syncs only when checked out on `main`/`master` with a clean `git status` (including untracked files). If the root is dirty, `rem-graph sync` exits non-zero listing up to 10 uncommitted paths, while reads continue serving the last clean sync and a running watcher retries every 30 seconds.
- **Switching branches in a child worktree**: `git switch` changes which layer the worktree reads; switching to a branch that has no layer yet prompts you to run `rem-graph init --parent`.
- **Rebase / merge in progress**: Sync pauses without writing while Git is mid-merge or mid-rebase; the watcher retries every 30 seconds until Git completes.
- **Rebuilding the root**: `rem-graph index`, rebuilding `init`, and `uninit` refuse on the root while children exist. Use `rem-graph init --drop-layers ~/src/app` to rebuild the root anyway, then re-attach each child with `init --parent`.

## Troubleshooting

| Symptom                                                                | Cause                                                                                                   | Fix                                                                                                                                                    |
| ---------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `init --parent` refuses with detached HEAD error                       | The target worktree is not on a named branch.                                                           | Run `git switch -c <branch>` inside the worktree, then re-run `rem-graph init <worktree> --parent <root>`.                                             |
| `init --parent` refuses because the worktree already has its own index | A standalone `.rem-graph/` index already exists in the child worktree.                                  | Run `rem-graph uninit --force <worktree>` first, then attach it with `init --parent`.                                                                  |
| `rem-graph sync` on the root exits non-zero while child layers exist   | The root worktree has uncommitted or untracked files, or is not on `main`/`master`.                     | Commit, stash, or clean the listed paths (and ensure root is on `main`/`master`), then run `rem-graph sync <root>`.                                    |
| `layers rm` refuses to remove a layer                                  | Either another child layer builds on it, or an active region daemon session is still using that branch. | Remove descendant layers first or close the active session; if a removal was interrupted and shows `removing`, run `rem-graph layers prune -p <root>`. |
| Tool answers append a re-anchor reminder after rebasing                | `reanchorDue` is true and `[layers] reanchor` is `"manual"` (default).                                  | Run `rem-graph sync --reanchor <worktree>`, or set `reanchor = "auto"` under `[layers]` in `config.toml`.                                              |

## Cheatsheet

| Task                                                      | Command                                                |
| --------------------------------------------------------- | ------------------------------------------------------ |
| Initialize shared root index                              | `rem-graph init ~/src/app`                             |
| Attach child worktree to parent                           | `rem-graph init ~/src/app-ticket-1 --parent ~/src/app` |
| Auto-attach `ticket/<f>/<id>` to `buffer/<f>` (or `main`) | `rem-graph init ~/src/app-t2 --parent`                 |
| Inspect all layers, pins & kept dead rows                 | `rem-graph layers ~/src/app`                           |
| Check detailed worktree layer status                      | `rem-graph status --json ~/src/app-ticket-1`           |
| Re-anchor child after rebase / merge                      | `rem-graph sync --reanchor ~/src/app-ticket-1`         |
| Remove a single child worktree layer                      | `rem-graph uninit --force ~/src/app-ticket-1`          |
| Remove a layer whose worktree was deleted                 | `rem-graph layers rm <branch> -p ~/src/app`            |
| Prune deleted & merged leaf layers                        | `rem-graph layers prune --merged -p ~/src/app`         |
| Rebuild root and drop all child layers                    | `rem-graph init --drop-layers ~/src/app`               |

## Further reading

- [CLI reference: `rem-graph init --parent`](../../../cli.md#rem-graph-init---parent--child-layers-of-one-index)
- [CLI reference: `rem-graph status` — layers](../../../cli.md#rem-graph-status--layers)
- [Data model: Layered storage](../../../data-model.md#layered-storage)
- [Benchmark comparison: Layers](../../../benchmark-comparison.md#layers)
