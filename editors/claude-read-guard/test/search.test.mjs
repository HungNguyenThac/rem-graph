import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const hook = fileURLToPath(new URL("../hooks/search-method-guard.mjs", import.meta.url));

test("search guard redirects directory lookups only in marked projects", (t) => {
  const cwd = mkdtempSync(join(tmpdir(), "rem-graph-search-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  mkdirSync(join(cwd, "src"));
  writeFileSync(join(cwd, "src/file.ts"), "");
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
    for (const cmd of ["rg -n Service src", "grep -rn Service src", "git grep Service"])
      assert.equal(bash(cmd), "deny", cmd);
    for (const cmd of [
      "rg -F Service src",
      "rg Service src/file.ts",
      "rg Service ..",
      'rg -g "*.json" Service',
      "printf Service | grep Service",
      'rg "not found" src',
      "git diff",
      'echo "rg Service src"',
    ])
      assert.equal(bash(cmd), "", cmd);
    assert.equal(check("Grep", { pattern: "Service", path: "src" }), "deny");
    assert.equal(check("Grep", { pattern: "Service", glob: "*.md" }), "");
    rmSync(join(cwd, ".rem-graph", marker));
  }
});
