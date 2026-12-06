# Declaring query terms

A term maps a phrase people type to names in the code, for words the code does
not use: domain language, another language, an internal nickname. A query that
holds the phrase is then also searched for those names, in `explore` and
`semantic`.

## A term or a flow?

- A term says "these words mean that code". It changes what is searched.
- A flow says "these parts make up one behavior". It is shown in answers, steps
  first when a question uses one of its phrases of two or more words; its
  `phrases` do not change the search (`rem-graph flows guide`).

A behavior people ask for in words the code does not use may need both.

## Format

`terms.json` in the index directory (`.rem-graph/`), or the file `[terms] file`
in its `config.toml` names:

    {
      "terms": {
        "ghi danh": ["EnrollmentService.enroll"],
        "học viên": ["StudentService", "enrollStudent"],
        "phiếu thu": "ReceiptService"
      }
    }

One mistake turns the whole table off: invalid JSON, another top-level key, a
phrase with no word, a name that is empty or has a space. Queries still answer,
so always check after editing. Two phrases that read the same apply neither.

## Choosing names

- Spell them as the code does, and confirm each exists.
- Prefer `Class.method`: for a method, function or component with at most three
  definitions outside tests, `explore` takes those definitions as asked for.
- Avoid names many places share (`create`, `save`, `handle`): they point
  everywhere.
- Give a few entry points per phrase, not every symbol of an area.

## Choosing phrases

- Take them from what users, tickets and docs actually say. Do not invent
  translations or business behavior.
- A phrase matches whole, adjacent words, ignoring case. `enroll` does not match
  `enrollment`: list each form people use.
- Prefer two or more words. A common single word ("data", "danh sách") applies
  to unrelated queries and pushes noise into them.
- Where two phrases overlap the longer one wins, so `huỷ ghi danh` can point
  elsewhere than `ghi danh`.
- No term for a word that already is the code name.
- `[terms] ignore_diacritics = true` also matches `hoc vien` to `học viên`.
- Words are separated by spaces and punctuation, so text written without spaces
  (Chinese, Japanese, Thai) does not match a phrase inside it.

## Check what you declared

1. `rem-graph search <name> -p .` for every name, and read that the result is that
   symbol. A term is reported as applied even when its name does not exist.
2. `rem-graph sync . && rem-graph terms check -p .`: every name resolves, and no
   two phrases read the same.
3. `rem-graph semantic "<a real question>" -p .`: the `terms` field lists what
   applied. A `terms` warning on stderr (`daemon.log` when a daemon answers) says
   what was left out. Without semantic search, set `[terms] explore_note = true`
   and run `rem-graph explore`, which then prints `Terms applied`.
4. Ask the same question without the term. If the right code already came first,
   drop the term.

## When to add or fix one

- A question in the user's words missed, and the code turned out to use other
  names: add it.
- A symbol was renamed or deleted: `rem-graph terms check` lists the names that
  are gone. `sync`, `status` and a query that uses the term say so too.

Edits need no `sync`. Tell the developer what you changed. To review the table
like code, keep it in the repository and name it in `[terms] file`.
