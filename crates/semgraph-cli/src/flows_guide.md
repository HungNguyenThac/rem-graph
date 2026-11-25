# Declaring business flows

A flow names, once, what takes part in a piece of business behavior. semgraph
then shows it on its own in `explore`, `semantic`, `node` and `impact`, so work
next to it joins it instead of running beside it.

## Format

One JSON file per flow, `<id>.json`:

    {
      "id": "student-enrollment",
      "title": "Student enrollment",
      "description": "A student picks a course; the seat is checked, saved, announced.",
      "phrases": ["enroll", "ghi danh"],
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
  (`method`, `class`, `component`...), `via`, `note`. Unknown keys are refused.
- Roles: `entry`, `guard`, `logic`, `storage`, `event`, `job`, `ui`, `config`,
  `test`.

## What makes a flow work

- Declare the landmarks, in the order they run. The graph already knows the
  calls and branches between them; a variant is its own flow, in `related`.
- List what the graph cannot connect (events, queues, UI, config, tests) and say
  how it is reached in `via`.
- Write `note` where someone adding a feature would go wrong.
- `phrases` are what people actually type for this behavior, in every language
  the team asks in. A phrase too general suggests the flow everywhere.
- Spell symbols as the code does; add `file` when two share a name.
- A few core flows beat many shallow ones.

## Steps for an agent

1. Read this guide and `semgraph flows list`.
2. Take the flows from real sources (the request, the docs, tickets). Do not
   invent business behavior.
3. `semgraph flows draft <entry point>` for a starting point; check every step
   with `semgraph node`, fix roles and order, add the missing parts.
4. `semgraph flows import <file>` (or `-` for stdin).
5. `semgraph flows check` and report to the developer what is still open.

Files are read from `flows/` in the index directory, or from the directory
`[flows] dir` names in its `config.toml`; keep them in the repository to review
them like code. Every command takes `--dir` for a machine with no local config.
