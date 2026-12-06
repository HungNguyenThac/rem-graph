# Which branch does this answer describe?

A **layer** belongs to a Git branch; a worktree selects it by checking out the
branch. The worktree on `main` (or `master`) owns the shared index. A **lens**
is the set of SQLite views a connection uses to see one layer. It includes its
own live rows and the rows visible at its pinned ancestor epochs, minus rows
hidden by changes on that chain. A ticket can therefore replace or delete a
symbol inherited through a buffer without changing a sibling's graph. Query
the worktree, not the shared database file or the physical `l_*` tables.

## Diagnose before changing state

```bash
rem-graph status /work/ticket --json
rem-graph layers /work/ticket --json
rem-graph node EnrollmentService -p /work/ticket
```

For MCP pass the same worktree as `projectPath`. A daemon may serve several
worktrees in a region (the nearest `buffer/<feature>` or the root region);
sharing a process does not share their answers. After `git switch`, check the
new branch and status. A branch without a layer in a linked worktree is not a
request to fall back to main. If this CLI lacks `layers`, check its version and
help rather than inferring the running binary's capabilities from this guide.

`pins` lists ancestors nearest first. An ancestor's `epoch` ahead of `pin` is
normal: a parent sync does not advance the child's view. A reader sees one
committed snapshot, not a partial sync. Single-layer indexes omit layer status
fields. To compare branches, run the same query against each worktree.

## Create or refresh

- A child layer is cheap: in the comparison run attaching one took seconds and
  a few MiB, where the root's full index took minutes and gigabytes. Use
  `init --parent` rather than a second full index of a worktree.
- For a requested shared-index setup, `rem-graph init /work/ticket --parent
/work/buffer` attaches the checked-out branch and runs its first sync. The
  parent can also be a branch name. With `--parent` but no value, a
  `ticket/<feature>/<id>` needs its ancestral `buffer/<feature>` layer;
  other branches default to the main branch. A detached HEAD or existing
  independent index is not silently converted.
- For ordinary edits use `rem-graph sync /work/ticket` or let its watcher sync.
  During a child merge or rebase sync refuses to write. Wait for Git to finish;
  do not complete someone else's operation to make indexing succeed.
- With children, a dirty root (including untracked files) cannot sync; reads
  still describe the last clean sync. Check `rootNotClean` and read edited
  files directly. Do not clean or stash the user's work. A standalone root does
  not have this clean-worktree requirement.
- `reanchorDue` means the parent advanced and the child's history includes the
  commit the parent indexed cleanly. Plain sync remains correct. To adopt the
  newer baseline, `rem-graph sync --reanchor /work/ticket` repins and reconciles
  atomically; failure keeps the old anchor and descendants keep their view.
  It does not rebase Git. The default is manual; `[layers] reanchor = "auto"`
  lets a due child re-anchor during sync.

## Removal is not recovery

Use `rem-graph layers prune --dry-run -p /work/main` to inspect candidates.
`layers rm` refuses a layer with descendants or one being served to a session.
Child `uninit` removes that layer; root `init --drop-layers` discards child
layers. Neither is an ordinary fix for stale results. Get explicit permission
before removing layers or replacing an index.
