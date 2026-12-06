# Project words and declared behavior

A **term** expands a user's phrase into code identifiers for `explore` and
`semantic`. A **flow** names the steps of one behavior, including handoffs such
as an event or queue. Its phrases suggest the flow without changing search.

Only a declared term bridges a phrase the code does not use: the model does not
guess it, and a flow's phrases do not change what is searched. So when a question
misses but the code is found under another name, verify the name with `search`. Propose the phrase/name pair in read-only work. For an
authorized vocabulary edit, consult `rem-graph terms guide`, edit the table
(`.rem-graph/terms.json` by default, or `[terms] file`) and repeat the original
question. `terms` reports what expanded, not whether a result is correct.

Use `rem_graph_flow` without an ID to list declared behaviors and with an ID to
read the steps, roles and handoffs. Check whether a suggested flow actually
answers the request. Extend an existing flow before proposing a parallel one.
For a new one use `rem-graph flows guide` and give each of its phrases a term
on the entry step; a `flows draft` follows resolved
calls, so verify its order and add real non-call handoffs before import.
Declarations live under `.rem-graph/flows/` unless `[flows] dir` overrides it.

After a relevant **code** change, sync the intended worktree, then run:

```bash
rem-graph flows touched -p .
rem-graph flows check -p .
rem-graph terms check -p .
```

`touched` identifies declarations to review by changed file, not transitive
impact. Qualify ambiguous steps, update moved paths and replace missing term
names. Check for new guards, jobs or tests yourself: validation cannot detect
a step never declared. Edits to declarations alone need no sync. A body-only
edit need not change either declaration.
