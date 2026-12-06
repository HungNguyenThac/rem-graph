# Declaring business flows

A flow names, once, what takes part in a piece of business behavior. rem-graph
then shows it on its own in `explore`, `semantic`, `node` and `impact`, so work
next to it joins it instead of running beside it.

A flow helps a reader who has already found the code; it does not help a
question find the code. The words people use for a behavior only reach it
through a term (`rem-graph terms guide`).

## Format

One JSON file per flow, `<id>.json`:

    {
      "id": "student-enrollment",
      "title": "Student enrollment",
      "description": "A student picks a course; the seat is checked, saved, announced.",
      "phrases": ["sign up", "join a course"],
      "related": ["group-enrollment"],
      "steps": [
        { "role": "entry", "symbol": "EnrollmentController.create" },
        { "role": "logic", "symbol": "EnrollmentService.enroll",
          "note": "New enrollment kinds go here, not in a new service." },
        { "role": "event", "symbol": "EnrollmentCreatedHandler.handle",
          "via": "event enrollment.created" },
        { "role": "test", "file": "test/enrollment.e2e-spec.ts" }
      ]
    }

- Required: `id` (letters, digits, `-`, `_`, `.`), `title`, `description`, `steps`.
- A step has a `role` and a `symbol`, a `file`, or both. Optional: `kind`
  (`method`, `class`, `component`...), `via`, `note`. Unknown keys are refused:
  that flow is left out, the others still load.
- Roles: `entry`, `guard`, `logic`, `storage`, `event`, `job`, `ui`, `config`,
  `test`.

## What makes a flow work

- One flow is one behavior someone would ask to change ("student enrollment"),
  not a layer ("services") or a module. A variant is its own flow, in `related`.
- Declare the landmarks, in the order they run. The graph already knows the
  calls and branches between them. A flow too long to review should be split.
- Spend steps on what the graph does not reach. In the comparison run
  (`docs/benchmark-comparison.md`), `callers` and `callees` from a change's
  first symbol added nothing to what `explore` showed of the other files the
  change touched, and most of them stayed unseen. Handoffs, specs, exports and
  config are the steps no query finds from the entry point.
- List what the graph cannot connect (events, queues, injected interfaces, UI,
  config, tests) and say how it is reached in `via`.
- Write `note` where someone adding a feature would go wrong, and keep it short.
  `note` and `via` are read in `flows show`, `rem_graph_flow` and the block that
  opens an `explore` answer, not in the one-line labels. A long flow loses them
  from that block first.
- A few core flows beat many shallow ones.

## Choosing steps

- Spell `Class.method` as the code does, and add `file` when two share a name. A
  bare `create` turns ambiguous when a second one appears, and an ambiguous or
  missing step labels nothing. Name the `entry` step with care: terms and
  `rem-graph node <entry>` both lead people to the flow from there.
- Leave out shared helpers (logger, base repository, config loader). Every
  answer holding one names your flow, and an answer names at most three flows.
- A step with only a `file` labels every symbol in that file. Use it for specs,
  config and templates, not for a large source file.

## Choosing phrases

- Use what people actually type for this behavior, in every language the team
  asks in. A phrase matches whole, adjacent words.
- A phrase too general suggests the flow everywhere.
- Two or more words: an `explore` question that uses the phrase opens with the
  flow's steps and where each is (at most two flows, longest phrase first), so
  the reader reuses them. Pick wording that is about this behavior and nothing
  else.
- One word ("login", "refund") only names the flow at the end of an answer.
- A phrase never changes what is searched: in the comparison run, flow phrases
  without a term found the flow's entry no more often than no phrase at all.
  For every phrase in words the code does not use, add a term that maps it to
  the flow's `entry` symbol (`rem-graph terms guide`).

## Check what you declared

1. `rem-graph flows check`: no step may be `missing` or `ambiguous`.
2. `rem-graph flows show <id>`: every step is the place you meant, in run order.
   `ok` only says one definition fits, not that it is the right one.
3. `rem-graph node <the entry symbol>` ends with the flow.
4. `rem-graph explore "<a phrase>"` opens with its steps (a phrase of two or more
   words), or names it at the end (one word).

## When to update

rem-graph never rewrites a declaration. After changing code, run `rem-graph sync`,
then `rem-graph flows touched` and `rem-graph flows check`.

`touched` starts from changed files: it points to declarations worth reviewing,
not every behavior a change could affect. Use `impact` for graph dependents.

- `missing` or `ambiguous`: fix `symbol`, or add the class name or `file`.
- `moved`: point `file` at the new place.
- A new part of a flow (guard, handler, job, screen, test): add its step. No
  command detects this.
- An edit inside a function body: nothing to do.

## Steps for an agent

1. Read this guide and `rem-graph flows list`: extend a flow before adding one.
2. Take the flows from real sources (the request, the docs, tickets). Do not
   invent business behavior; ask the developer when it is unclear.
3. `rem-graph flows draft <entry point>` for a starting point. It follows only
   calls the graph resolved (depth 3, at most 20 steps) and guesses roles from
   paths and names: delete what is not the behavior, check each step with
   `rem-graph node`, fix roles and order, add the missing parts.
4. `rem-graph flows import <file>` (or `-` for stdin).
5. For each phrase in words the code does not use, add a term to the entry
   step, then ask the question in those words to see the flow open the answer.
6. Check as above and report to the developer what is still open.

Files are read from `flows/` in the index directory, or from the directory
`[flows] dir` names in its `config.toml`; keep them in the repository to review
them like code. Every command takes `--dir` for a machine with no local config.
