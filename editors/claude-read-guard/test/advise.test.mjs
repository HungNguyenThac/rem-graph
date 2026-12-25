import assert from "node:assert/strict";
import { chmodSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import test from "node:test";
import { buildGuardOutput } from "../hooks/read.mjs";
import { advise } from "../hooks/search-method-guard.mjs";

// Claude Code and Codex: nothing is denied; a call runs, whole or bounded, with the route beside it.
test("guards advise and bound instead of denying", { skip: process.platform === "win32" }, (t) => {
  const cwd = realpathSync(mkdtempSync(join(tmpdir(), "guard-advise-")));
  const origPath = process.env.PATH;
  const origRoot = process.env.CLAUDE_PROJECT_DIR;
  delete process.env.CLAUDE_PROJECT_DIR;
  t.after(() => {
    process.env.PATH = origPath;
    if (origRoot !== undefined) process.env.CLAUDE_PROJECT_DIR = origRoot;
    rmSync(cwd, { recursive: true, force: true });
  });
  mkdirSync(join(cwd, ".rem-graph"));
  writeFileSync(join(cwd, ".rem-graph", "rem-graph.db"), "");
  mkdirSync(join(cwd, "src"));
  mkdirSync(join(cwd, "bin"));
  writeFileSync(join(cwd, "bin", "rem-graph"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(cwd, "bin", "rem-graph"), 0o755);
  writeFileSync(join(cwd, "src", "big's.ts"), "export const x = 1;\n".repeat(600));
  writeFileSync(join(cwd, "src", "small.ts"), "export const y = 1;\n".repeat(20));
  process.env.PATH = `${join(cwd, "bin")}${delimiter}${origPath}`;
  const bash = (command) => advise("Bash", { command, timeout: 5 }, cwd, cwd)?.hookSpecificOutput;

  // A search runs as written: no decision, no rewrite, just the route.
  const search = bash("rg -n createPayment src && echo done");
  assert.equal(search.permissionDecision, undefined);
  assert.equal(search.updatedInput, undefined);
  assert.match(search.additionalContext, /runs unchanged.*rem_graph_callers/);
  assert.doesNotMatch(search.additionalContext, /Nothing in this command ran/);

  // Printing a whole large file becomes its symbol map, the path quoted for the shell.
  const cat = bash('cat "src/big\'s.ts"');
  assert.equal(cat.permissionDecision, "allow");
  assert.deepEqual(cat.updatedInput, {
    command: `rem-graph node 'src/big'\\''s.ts' --symbols-only -p '${cwd}'`,
    timeout: 5,
  });
  // A small file, a slice, a pipeline or a bundle keeps its own command.
  for (const command of [
    "cat src/small.ts",
    "sed -n '1,300p' \"src/big's.ts\"",
    'cat "src/big\'s.ts" && echo done',
  ]) {
    assert.equal(bash(command).updatedInput, undefined, command);
  }
  process.env.PATH = join(cwd, "src");
  assert.equal(bash('cat "src/big\'s.ts"').updatedInput, undefined, "no binary, no rewrite");
  process.env.PATH = origPath;

  const semantic = advise(
    "mcp__rem-graph__rem_graph_semantic",
    { query: "refunds", maxSnippetLines: 5 },
    cwd,
    cwd,
  ).hookSpecificOutput;
  assert.deepEqual(semantic.updatedInput, { query: "refunds" });

  // A large Read is cut to a slice; one already within bounds is left alone.
  const read = buildGuardOutput({
    cwd,
    tool_name: "Read",
    tool_input: { file_path: "src/big's.ts" },
  }).hookSpecificOutput;
  assert.equal(read.permissionDecision, "allow");
  assert.deepEqual(read.updatedInput, { file_path: "src/big's.ts", offset: 1, limit: 200 });
  assert.match(read.additionalContext, /only lines 1-200 of 600/);

  // zsh rejects an unmatched glob, so it is quoted; no decision, permissions still apply.
  const glob = bash("grep -rn createPayment --include=*.ts src; rm -rf build");
  assert.equal(glob.permissionDecision, undefined);
  assert.equal(
    glob.updatedInput.command,
    "grep -rn createPayment --include='*.ts' src; rm -rf build",
  );
  assert.match(glob.additionalContext, /Quoted '\*\.ts'/);
  // Repaired even where the guard has nothing to say.
  assert.equal(bash("find docs -name *.md").updatedInput.command, "find docs -name '*.md'");
  // Braces become one quoted flag per choice, as bash would expand them.
  assert.equal(
    bash("grep -rn x --include=*.{ts,tsx} docs").updatedInput.command,
    "grep -rn x --include='*.ts' --include='*.tsx' docs",
  );
  for (const command of [
    "grep -rn x --include='*.ts' docs",
    'echo "--include=*.ts"',
    "ls *.ts",
    "find docs -name *.{ts,js}",
    "cat <<EOF\n--include=*.ts\nEOF",
  ]) {
    assert.equal(bash(command)?.updatedInput, undefined, command);
  }
});
