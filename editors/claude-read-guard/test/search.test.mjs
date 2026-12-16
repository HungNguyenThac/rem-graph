import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const hook = fileURLToPath(new URL("../hooks/search-method-guard.mjs", import.meta.url));

test("search guard enforces structural search, display, diff, and rem-graph rules in initialized projects", (t) => {
  const cwd = mkdtempSync(join(tmpdir(), "rem-graph-search-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  mkdirSync(join(cwd, "src"));
  writeFileSync(join(cwd, "src/file.ts"), "export const x = 1;\n");
  writeFileSync(join(cwd, "guide.md"), "# Title\n" + "line\n".repeat(260));
  writeFileSync(join(cwd, "notes.mdx"), "# Notes\n" + "line\n".repeat(40));
  writeFileSync(join(cwd, "spec.markdown"), "# Spec\n" + "line\n".repeat(40));
  const check = (tool_name, tool_input) => {
    const p = spawnSync(process.execPath, [hook], {
      cwd,
      encoding: "utf8",
      env: { ...process.env, CLAUDE_PROJECT_DIR: cwd },
      input: JSON.stringify({ cwd, tool_name, tool_input }),
    });
    assert.equal(p.status, 0, p.stderr);
    return p.stdout && JSON.parse(p.stdout).hookSpecificOutput.permissionDecision;
  };
  const bash = (command) => check("Bash", { command });
  mkdirSync(join(cwd, ".rem-graph"));
  assert.equal(bash("rg Service src"), "");
  for (const marker of ["layer.json", "rem-graph.db"]) {
    writeFileSync(join(cwd, ".rem-graph", marker), "");
    for (const cmd of [
      "rg -n Service src",
      "grep -rn Service src",
      "git grep Service",
      "find src -name '*.ts'",
      "ls src",
      "git ls-files src",
      "cat src/file.ts",
      "head -n 20 src/file.ts",
      "cat guide.md",
      "head -n 80 guide.md",
      "head -n 120 guide.md",
      "head -c -10 guide.md",
      "tail -c +1 guide.md",
      "head -c 25000 guide.md",
      "head --bytes=100000 guide.md",
      "head -c 100 -n 200 guide.md",
      "head -n 300 -- -1 guide.md",
      "head -c50K guide.md",
      "head --bytes=50K guide.md",
      "head -n 10 -c50K guide.md",
      "tail -qn +1 guide.md",
      "tail +1 guide.md",
      "cat notes.mdx",
      "cat spec.markdown",
      "git diff",
      "git diff -U10 -- src/file.ts",
      "rem-graph explore AuthService",
      "rem-graph explore --max-chars 4000 AuthService",
      "rem-graph semantic 'auth flow' --max-snippet-lines 10",
      "rem-graph semantic 'auth flow' --max-snippet-lines=5",
    ]) {
      assert.equal(bash(cmd), "deny", cmd);
    }
    for (const cmd of [
      'rg -F "exact phrase" src',
      "rg -F MAP-REG-01 src",
      "rg Service src/file.ts",
      "rg Service ..",
      'rg -g "*.json" Service',
      "printf Service | grep Service",
      "git diff --stat",
      "git diff -- src/file.ts",
      "git diff | head -n 40",
      "head -n 20 guide.md",
      "head -n 79 guide.md",
      "head -c 100 guide.md",
      "sed -n '100,220p' guide.md",
      "rem-graph explore apps/api/src/modules/analytics",
      "ls .claude",
      'echo "rg Service src"',
      "rem-graph semantic 'auth flow'",
      "rem-graph semantic 'auth flow' --max-snippet-lines 0",
      "rem-graph explore 'how does login reach token'",
      'rem-graph explore --max-chars 4000 "a b"',
    ]) {
      assert.equal(bash(cmd), "", cmd);
    }
    assert.equal(check("Grep", { pattern: "Service", path: "src" }), "deny");
    assert.equal(check("Grep", { pattern: "Service", glob: "*.md" }), "");
    assert.equal(check("mcp__rem-graph__rem_graph_explore", { query: "AuthService" }), "deny");
    assert.equal(check("mcp__rem-graph__rem_graph_explore", { query: "src/file.ts" }), "deny");
    assert.equal(check("mcp__rem-graph__rem_graph_explore", { query: "../etc" }), "deny");
    assert.equal(check("mcp__rem-graph__rem_graph_explore", { query: "apps/./api" }), "deny");
    assert.equal(check("mcp__rem-graph__rem_graph_explore", { query: "/" }), "deny");
    assert.equal(check("mcp__rem-graph__rem_graph_explore", { query: "/etc/passwd" }), "deny");
    assert.equal(check("mcp__rem-graph__rem_graph_explore", { query: "~/outside/dir" }), "deny");
    assert.equal(check("mcp__rem-graph__rem_graph_explore", { query: join(cwd, "src") }), "");
    assert.equal(
      check("mcp__rem-graph__rem_graph_explore", { query: `${cwd}/src/../src` }),
      "deny",
    );
    if (process.platform !== "win32") {
      const aliasDir = mkdtempSync(join(tmpdir(), "rem-graph-search-alias-"));
      t.after(() => rmSync(aliasDir, { recursive: true, force: true }));
      const aliasRoot = join(aliasDir, "repo");
      symlinkSync(realpathSync(cwd), aliasRoot);
      assert.equal(
        check("mcp__rem-graph__rem_graph_explore", { query: `${aliasRoot}/src/../src` }),
        "deny",
      );
    }
    assert.equal(check("mcp__rem-graph__rem_graph_explore", { query: "file:src/api" }), "deny");
    assert.equal(
      check("mcp__rem-graph__rem_graph_explore", { query: "apps/web/package.json" }),
      "deny",
    );
    assert.equal(
      check("mcp__rem-graph__rem_graph_explore", { query: "apps/api/src/modules/analytics" }),
      "",
    );
    assert.equal(check("mcp__rem-graph__rem_graph_semantic", { query: "auth" }), "");
    assert.equal(
      check("mcp__rem-graph__rem_graph_semantic", { query: "auth", maxSnippetLines: 0 }),
      "",
    );
    assert.equal(
      check("mcp__rem-graph__rem_graph_semantic", { query: "auth", maxSnippetLines: 10 }),
      "deny",
    );
    assert.equal(
      check("mcp__rem-graph__rem_graph_semantic", { query: "auth", maxSnippetLines: null }),
      "deny",
    );
    rmSync(join(cwd, ".rem-graph", marker));
  }
});
