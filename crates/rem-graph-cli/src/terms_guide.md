# Declaring query terms

A term maps a phrase people type to names in the code, for words the code does
not use: domain language, another language, an internal nickname. A query that
holds the phrase then leads to those names: `search` puts their definitions
first, `explore` also searches for them, and `semantic` searches the question as
asked and gives its last result to one of their definitions.

## A term or a flow?

- A term says "these words mean that code". It changes what `search` and
  `explore` look for, and the last result of `semantic`.
- A flow says "these parts make up one behavior". It is shown in answers, steps
  first when a question uses one of its phrases of two or more words; its
  `phrases` do not change the search (`rem-graph flows guide`).

A behavior people ask for in words the code does not use needs both: the term
finds the code, the flow tells the next developer what else belongs to it.

## What a term is worth

In the comparison run (`docs/benchmark-comparison.md`), questions asked in the
project's own words found the right code almost always when the phrase had a
term, and rarely when it had none. A flow's `phrases` without a term gained
nothing. Only a declared phrase is bridged: neither the index nor the model
guesses your vocabulary, and the model reads English, so a phrase in another
language needs a term too. That run used phrases the same author had mapped, so
it shows what a term does, not how many phrases a team will think to declare. In
that run `semantic` also searched for the names, which it no longer does.

## Format

`terms.json` in the index directory (`.rem-graph/`), or the file `[terms] file`
in its `config.toml` names:

    {
      "terms": {
        "sign up": ["EnrollmentService.enroll"],
        "pupil": ["StudentService", "enrollStudent"],
        "payment slip": "ReceiptService"
      }
    }

One mistake turns the whole table off: invalid JSON, another top-level key, a
phrase with no word, a name that is empty or has a space. Queries still answer,
so always check after editing. Two phrases that read the same apply neither.

## Choosing names

- Spell them as the code does, and confirm each exists.
- Prefer `Class.method`: for a method, function or component with at most three
  definitions outside tests, `explore` takes those definitions as asked for.
  `semantic` shows a definition only for a name defined in one place, so a bare
  method name that several classes share gets nothing there.
- Put the most important name first: `semantic` shows one, the first that is
  defined in one place and not already in its results.
- Avoid names many places share (`create`, `save`, `handle`): they point
  everywhere.
- Give a few entry points per phrase, not every symbol of an area. Point at
  where the behavior starts (the controller action, command handler, job): that
  is also the `entry` step of its flow. `explore` follows calls from there.

## Choosing phrases

- Take them from what users, tickets and docs actually say. Do not invent
  translations or business behavior.
- A phrase matches whole words in its own order, ignoring case. English plurals
  and `-ing`/`-ed` forms match too (`refund order` takes `refunded orders`), and
  `the`, `a`, `an` and "to be" (three at most) may stand between its words
  (`refund the order`). A one-word phrase takes plurals only.
- Leave `a`, `an` and `the` out of a phrase: declared, they are required.
  `suspend teacher` matches `suspend a teacher`, not the other way round.
  (With `[terms] ignore_diacritics = true`, `an` is not skipped as a filler, so
  keep `an` if the phrase needs it.)
- Other forms are other words: `enroll` does not match `enrollment`, `build` does
  not match `built`, `index` does not match `indices`. The order of the words
  counts too: `order is refunded` is not `refund order`. List each one people use.
- `approved lesson` is read as `approve lesson`. If the two mean different code,
  declare both: the closer spelling wins.
- Aim for a focused table of roughly 10–30 core domain phrases pointing to
  `Class.method` entry points rather than mirroring every identifier in the
  repository.
- Prefer two or three words people really say. A longer phrase matches fewer of
  the ways they ask. A common single word ("data", "list") applies
  to unrelated queries and pushes noise into them. Every applied term also
  adds work to that query, so keep the table to phrases people really use.
- Add no word only to tell modules apart: `approve request payroll service`
  misses every question that leaves the module out. One phrase can name entry
  points in several modules, the main one first.
- List a phrase once. Words around it ("where is sign up handled") do not stop
  it from applying.
- Where two phrases overlap the longer one wins, so `cancel sign up` can point
  elsewhere than `sign up`.
- No term for a word that already is the code name.
- `[terms] ignore_diacritics = true` also matches `cafe` to `café`.
- Words are separated by spaces and punctuation, so text written without spaces
  (Chinese, Japanese, Thai) does not match a phrase inside it.

## Check what you declared

1. `rem-graph search <name> -p .` for every name, and read that the result is that
   symbol. A term is reported as applied even when its name does not exist.
2. `rem-graph sync . && rem-graph terms check -p .`: every name resolves, and no
   two phrases read the same.
3. `rem-graph search "<a phrase>" -p .` or `rem-graph semantic "<a real question>" -p .`:
   `search` prints `Terms applied` when a phrase hits, and `semantic`'s `terms`
   field lists what applied. A `terms` warning on stderr (`daemon.log` when a
   daemon answers) says what was left out. Without semantic search, set
   `[terms] explore_note = true` and run `rem-graph explore`, which then prints
   `Terms applied`.
   In a semantic answer, the result with `score` 0 is the definition a term
   gave. The others come from the question alone, and each one's `matched` says
   which of its words the text or path contains. Open the symbol to confirm it
   implements the behavior.
4. Ask the same question without the term. If the right code already came first,
   drop the term.

## When to add or fix one

- A question in the user's words missed, and the code turned out to use other
  names: add it.
- A symbol was renamed or deleted: `rem-graph terms check` lists the names that
  are gone. `sync`, `status` and a query that uses the term say so too.

Edits need no `sync`. Tell the developer what you changed. To review the table
like code, keep it in the repository and name it in `[terms] file`.
