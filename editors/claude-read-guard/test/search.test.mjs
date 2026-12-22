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

// A project whose index marker, config and files exist, so `check` runs in-process.
function project(t, { flows = false } = {}) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "rem-graph-route-")));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  for (const dir of [".rem-graph", "src/pay", "docs/flows"]) {
    mkdirSync(join(root, dir), { recursive: true });
  }
  writeFileSync(join(root, ".rem-graph/rem-graph.db"), "");
  writeFileSync(join(root, "src/pay/a.ts"), "export const a = 1;\n".repeat(300));
  writeFileSync(join(root, "src/pay/b.ts"), "export const b = 1;\n");
  writeFileSync(join(root, "AGENTS.md"), "# Rules\n" + "rule\n".repeat(300));
  if (flows) {
    writeFileSync(join(root, ".rem-graph/config.toml"), '[flows]\ndir = "docs/flows"\n');
    writeFileSync(join(root, "docs/flows/pay.json"), "{}");
  }
  return root;
}

test("a blocked lookup names the one call its intent maps to", async (t) => {
  const { check, checkGrepTool } = await import("../hooks/search-method-guard.mjs");
  const plain = project(t);
  const flows = project(t, { flows: true });
  const firstCall = (reason) => /`(rem_graph_\w+)\((\{.*?\})\)`/.exec(reason ?? "")?.slice(1, 3);
  const route = (command, root = plain) => {
    const [tool, args] = firstCall(check(command, root, root)) ?? [];
    return [tool, args && JSON.parse(args)];
  };
  for (const [command, tool, args] of [
    // A known symbol skips search; a declaration or a plain word is a name to locate.
    ["rg -n createPayment src", "rem_graph_callers", { symbol: "createPayment" }],
    ["rg -n 'class PaymentService' src", "rem_graph_search", { query: "PaymentService" }],
    ["grep -rn checkout src", "rem_graph_search", { query: "checkout" }],
    ["git grep checkout", "rem_graph_search", { query: "checkout" }],
    ["find src -name '*payment*.ts'", "rem_graph_search", { query: "payment" }],
    // Several names, or a directory, is an area.
    [
      "rg 'createPayment|settlePayment' src",
      "rem_graph_explore",
      { query: "createPayment settlePayment" },
    ],
    ["ls src/pay", "rem_graph_explore", { query: "src/pay/" }],
    ["rg --files src/pay | sort", "rem_graph_explore", { query: "src/pay/" }],
    // Behavior without a name.
    ["rg -i 'refund|settle' src", "rem_graph_semantic", { query: "refund settle" }],
    // A slice is a slice, spanning every range asked for.
    ["head -n 20 src/pay/a.ts", "rem_graph_node", { file: "src/pay/a.ts:1-20" }],
    ["sed -n '18,36p;94,133p' src/pay/a.ts", "rem_graph_node", { file: "src/pay/a.ts:18-133" }],
    ["cat src/pay/b.ts", "rem_graph_node", { file: "src/pay/b.ts" }],
    [
      "cat src/pay/{a,b}.ts",
      "rem_graph_node",
      { symbols: ["src/pay/a.ts#<symbol>", "src/pay/b.ts#<symbol>"] },
    ],
  ]) {
    assert.deepEqual(route(command), [tool, args], command);
  }
  // A process goes to flow first, only where the project declares flows.
  const process_ = check("rg -i 'refund|settle' src", flows, flows);
  assert.match(
    process_,
    /rem_graph_flow\(\{"query":"refund settle","detail":"outline"\}\)`; no clear match: `rem_graph_semantic/,
  );
  assert.doesNotMatch(check("rg -i 'refund|settle' src", plain, plain), /rem_graph_flow/);
  assert.equal(route("rg -n createPayment src", flows)[0], "rem_graph_callers");
  // Without `[flows] dir`, declarations live in the index directory.
  writeFileSync(join(flows, ".rem-graph/config.toml"), "");
  assert.equal(route("rg -i 'refund|settle' src", flows)[0], "rem_graph_semantic");
  mkdirSync(join(flows, ".rem-graph/flows"));
  writeFileSync(join(flows, ".rem-graph/flows/pay.json"), "{}");
  assert.equal(route("rg -i 'refund|settle' src", flows)[0], "rem_graph_flow");
  assert.equal(
    firstCall(checkGrepTool({ pattern: "createPayment", path: "src" }, plain, plain))[0],
    "rem_graph_callers",
  );
});

test("shell stays open where RemGraph has no answer or a bounded one is cheaper", async (t) => {
  const { check } = await import("../hooks/search-method-guard.mjs");
  const root = project(t);
  for (const command of [
    // The fallback every denial offers after a RemGraph miss.
    "rg -F -l -- createPayment src",
    "rg -F createPayment src | head -n 40",
    // Files already located.
    "rg -n 'a|b' src/pay/{a,b}.ts",
    "grep -n const src/pay/a.ts",
    "sed -n '1,200p' src/pay/a.ts | rg const",
    // Metadata, and names RemGraph does not index.
    "ls -la",
    "ls -l src/pay/a.ts",
    "ls -ld src",
    "find . -name AGENTS.md",
    "rg --files | rg '^answer.json$'",
    "rg --files -g '*.json'",
    // Required pre-reads.
    "cat AGENTS.md",
    // The index is stale right after an edit.
    "sed -i '' 's/a/b/' src/pay/a.ts && rg -n createPayment src",
    "cat > src/pay/c.ts <<'EOF'\nx\nEOF\ncat src/pay/c.ts",
  ]) {
    assert.equal(check(command, root, root), null, command);
  }
  for (const command of [
    "rg -F createPayment src",
    "rg -F createPayment src | head -n 400",
    "rg -n createPayment src | head -n 40",
    "rg createPayment src > hits.txt",
    "echo x > answer.json; rg createPayment src",
    "bash -lc 'rg createPayment src'",
    "ls -R",
    "rg --files | rg 'pay|^answer.json$'",
  ]) {
    assert.ok(check(command, root, root), command);
  }
  const bundled = /Nothing in this command ran/;
  assert.match(check("rg foo src; echo x > answer.json", root, root), bundled);
  assert.doesNotMatch(check("cd src && rg foo . | sort", root, root), bundled);
});

test("explore denials keep questions and send known names to node", async () => {
  const { exploreReason } = await import("../hooks/search-method-guard.mjs");
  assert.equal(exploreReason("luồng thanh toán được ghi nhận ở đâu", "/r"), null);
  assert.equal(exploreReason("createPayment settlePayment", "/r"), null);
  assert.match(exploreReason("aB cD eF gH iJ", "/r"), /rem_graph_node\(\{"symbols":\["aB","cD"/);
  assert.match(exploreReason("src/a.ts", "/r"), /rem_graph_node\(\{"file":"src\/a\.ts"\}\)/);
});
