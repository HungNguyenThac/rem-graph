# Frequently asked questions

This page answers the questions people ask most often when they start using RemGraph.

## Does RemGraph use AI, or send my code anywhere?

No. The `rem-graph` executable runs no LLM and no inference, and indexing and queries run entirely on your computer. Its
only model is a static embedding table (potion-code-16M-v2, or the Blink add-on if you ask for it) that `explore` uses to find code from a plain-language
question. Only the install scripts go online: they download the release from GitHub and that model from Hugging Face.
[Data and network](../privacy.md) lists everything RemGraph reads, writes and opens.

## Should I commit `.rem-graph/`?

No. It is a local cache that can be rebuilt from the source at any time, and its contents depend on the machine. A
new index directory contains a nested `.gitignore`, so it stays out of `git status` without changing the project's
root `.gitignore`. RemGraph leaves an index directory that already existed untouched; add that directory to the
project's `.gitignore` yourself if it is still visible.

## A call I can see in the code is missing. Why?

Usually one of these:

- the call goes through something only known at run time: a callback, reflection, a name built from a string;
- the name matches several definitions and the context does not decide between them;
- the file is in a language RemGraph does not parse, is excluded by `.gitignore` or `config.toml`, or is larger than
  `indexing.max_file_size`;
- the file changed and has not been re-indexed yet: `rem-graph status` shows pending changes.

`rem-graph node <name>` shows what the index knows about a symbol, which narrows down which case it is.

## It says the index belongs to a different filesystem location.

The project was moved or copied together with its `.rem-graph/` directory. An index is tied to the location it was
built in, so RemGraph refuses to use it elsewhere rather than answer about the wrong files. Run
`rem-graph init <project>` in the new location to replace it.

## It says the index was built by a newer RemGraph version.

A newer release built this index, and the copy of RemGraph reading it is older. RemGraph will not guess at a format
it does not know. Update every copy, including the one your agent or editor starts, with the install script. After an update, restart the agents and editors that were already running.

## My agent asks for `projectPath` on every call.

The MCP server did not find a project to default to. Index the project with `rem-graph init`, start the agent from
inside the project, or pin the project in the agent's config with `-p <project>`.
[Connect a coding agent](../guide/agents.md#which-project-the-server-answers-for)

## A command reports a lock, or seems stuck.

Another RemGraph process may be writing to the same index; wait for it to finish. If a process crashed and left its
lock behind, `rem-graph unlock <project>` removes it and leaves the lock of a live process alone. For a slow index,
`rem-graph index --debug-log index.jsonl` records what each file took; [Troubleshooting](../../../troubleshooting.md)
explains the log.

## Does it work on Windows and WSL?

Yes. Windows has its own builds for x86_64 and ARM64. Under WSL, a new index for a project on a Windows drive
(`/mnt/c/…`) goes into its own directory, `.rem-graph-wsl/`, because SQLite's locking does not work across the Windows
and WSL boundary; an index already in `.rem-graph/` there is kept. File watching under `/mnt/` is off.

## Why does `rem-graph status` print only `OK`?

`rem-graph status` uses a compact one-line summary by default to save tokens for coding agents, while still surfacing
pending changes, errors, or an oversized WAL warning. Pass `-v` (`--verbose`) for full statistics and breakdowns, or
`--json` for scripts.

## What do the hooks installed by `rem-graph install` do, and how can I skip them?

By default, `rem-graph install` installs three project-local hooks (requiring Node.js): `search-method-guard`
(points structural shell searches to RemGraph: Claude Code and Codex run them with a note, Cursor and Antigravity deny them), `large-read-guard` (bounds oversized file reads and attaches Markdown
outlines), and `ponytail` (concise coding discipline, auto-deduped if already installed globally). Pass `--no-hooks` to
skip them, or remove them with `rem-graph uninstall`.

## How do I report a problem?

Open an issue on [GitHub](https://github.com/HungNguyenThac/rem-graph/issues) with the version (`rem-graph --version`),
your platform, the command and its output. For indexing problems, attach the diagnostic log described in
[Troubleshooting](../../../troubleshooting.md). It records project-relative paths and timings, not source text, file
contents or environment variables.
