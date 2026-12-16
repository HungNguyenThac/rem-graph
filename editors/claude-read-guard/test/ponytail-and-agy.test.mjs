import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const ponytailHook = fileURLToPath(new URL("../hooks/ponytail.mjs", import.meta.url));
const agyAdapter = fileURLToPath(new URL("../hooks/antigravity-adapter.mjs", import.meta.url));
const cursorAdapter = fileURLToPath(new URL("../hooks/cursor-adapter.mjs", import.meta.url));

test("ponytail hook supports claude, antigravity, codex and deduplicates global installs", (t) => {
  const home = mkdtempSync(join(tmpdir(), "rem-graph-ponytail-"));
  t.after(() => rmSync(home, { recursive: true, force: true }));
  const baseEnv = {
    ...process.env,
    HOME: home,
    USERPROFILE: home,
    XDG_CONFIG_HOME: join(home, ".config"),
    CLAUDE_CONFIG_DIR: join(home, ".claude"),
    CODEX_HOME: join(home, ".codex"),
    PONYTAIL_DEFAULT_MODE: "",
    REM_GRAPH_PONYTAIL_IGNORE_GLOBAL: "",
  };

  const run = (args, input = "", extraEnv = {}) => {
    const res = spawnSync(process.execPath, [ponytailHook, ...args], {
      env: { ...baseEnv, ...extraEnv },
      encoding: "utf8",
      input,
    });
    assert.equal(res.status, 0, res.stderr);
    return res.stdout;
  };

  // Claude SessionStart emits raw ruleset text
  const claudeOut = run(["--client=claude", "session-start"]);
  assert.match(claudeOut, /PONYTAIL MODE ACTIVE — level: full/);

  // Claude SubagentStart emits hookSpecificOutput JSON
  const subOut = JSON.parse(run(["--client=claude", "subagent-start"]));
  assert.equal(subOut.hookSpecificOutput.hookEventName, "SubagentStart");
  assert.match(subOut.hookSpecificOutput.additionalContext, /PONYTAIL MODE ACTIVE/);

  // Antigravity SessionStart emits injectSteps JSON
  const agyStart = JSON.parse(run(["--client=antigravity", "session-start"]));
  assert.match(
    agyStart.injectSteps[0].systemMessage.systemMessage,
    /PONYTAIL MODE ACTIVE — level: full/,
  );

  // Antigravity PreInvocation switches mode on invocationNum=0 and skips invocationNum>0
  const agySwitch = JSON.parse(
    run(
      ["--client=antigravity", "pre-invocation"],
      JSON.stringify({ invocationNum: 0, lastUserInput: "/ponytail ultra" }),
    ),
  );
  assert.match(
    agySwitch.injectSteps[0].systemMessage.systemMessage,
    /PONYTAIL MODE CHANGED — level: ultra/,
  );
  assert.equal(
    run(
      ["--client=antigravity", "pre-invocation"],
      JSON.stringify({ invocationNum: 1, lastUserInput: "/ponytail lite" }),
    ),
    "{}",
  );

  // Codex SessionStart emits systemMessage + hookSpecificOutput
  const codexStart = JSON.parse(run(["--client=codex", "session-start"]));
  assert.equal(codexStart.systemMessage, "PONYTAIL:FULL");
  assert.equal(codexStart.hookSpecificOutput.hookEventName, "SessionStart");

  // Cursor / Grok Build sessionStart + beforeSubmitPrompt
  const cursorStart = JSON.parse(run(["--client=cursor", "session-start"]));
  assert.match(cursorStart.additional_context, /PONYTAIL MODE ACTIVE — level: full/);
  const cursorSwitch = JSON.parse(
    run(["--client=cursor", "user-prompt-submit"], JSON.stringify({ prompt: "/ponytail lite" })),
  );
  assert.equal(cursorSwitch.continue, true);
  assert.match(cursorSwitch.additional_context, /PONYTAIL MODE CHANGED — level: lite/);

  // Global dedupe: Cursor ~/.cursor/hooks.json mentioning ponytail suppresses injection
  mkdirSync(join(home, ".cursor"), { recursive: true });
  writeFileSync(
    join(home, ".cursor", "hooks.json"),
    JSON.stringify({ version: 1, hooks: { sessionStart: [{ command: "node /x/ponytail.js" }] } }),
  );
  assert.equal(run(["--client=cursor", "session-start"]), "");

  // Global dedupe: Claude enabledPlugins["ponytail@ponytail"] suppresses injection
  mkdirSync(join(home, ".claude"), { recursive: true });
  writeFileSync(
    join(home, ".claude", "settings.json"),
    JSON.stringify({ enabledPlugins: { "ponytail@ponytail": true } }),
  );
  assert.equal(run(["--client=claude", "session-start"]), "");

  // Global dedupe: Antigravity ~/.gemini/config/hooks.json with ponytail suppresses injection
  mkdirSync(join(home, ".gemini", "config"), { recursive: true });
  writeFileSync(
    join(home, ".gemini", "config", "hooks.json"),
    JSON.stringify({
      ponytail: { SessionStart: [{ type: "command", command: "node /x/ponytail.js" }] },
    }),
  );
  assert.equal(run(["--client=antigravity", "session-start"]), "{}");

  // Global dedupe: Codex ~/.codex/hooks.json mentioning ponytail suppresses injection
  mkdirSync(join(home, ".codex"), { recursive: true });
  writeFileSync(
    join(home, ".codex", "hooks.json"),
    JSON.stringify({ hooks: { SessionStart: [{ hooks: [{ command: "node /x/ponytail.js" }] }] } }),
  );
  assert.equal(run(["--client=codex", "session-start"]), "");
});

test("antigravity adapter translates read_file, run_command, and rem_graph tools to protojson", (t) => {
  const cwd = mkdtempSync(join(tmpdir(), "rem-graph-agy-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  mkdirSync(join(cwd, ".rem-graph"), { recursive: true });
  writeFileSync(join(cwd, ".rem-graph", "rem-graph.db"), "");
  mkdirSync(join(cwd, "src"), { recursive: true });
  writeFileSync(join(cwd, "src", "big.ts"), "export const a = 1;\n".repeat(260));

  const call = (guard, toolName, args) => {
    const res = spawnSync(process.execPath, [agyAdapter, guard], {
      cwd,
      encoding: "utf8",
      input: JSON.stringify({
        cwd,
        workspacePaths: [cwd],
        toolCall: { name: toolName, args },
      }),
    });
    assert.equal(res.status, 0, res.stderr);
    return JSON.parse(res.stdout);
  };

  // large-read-guard blocks unbounded read_file and rewrites hint to read_file(...)
  const deniedRead = call("large-read-guard", "read_file", { Path: join(cwd, "src", "big.ts") });
  assert.equal(deniedRead.decision, "deny");
  assert.match(deniedRead.reason, /read_file\(\{ Path:/);

  // bounded read_file is allowed
  const okRead = call("large-read-guard", "read_file", {
    Path: join(cwd, "src", "big.ts"),
    StartLine: 1,
    EndLine: 100,
  });
  assert.equal(okRead.decision, "allow");

  // direct unbounded read_file on in-repo Markdown (<250 lines too) is denied
  // with native read_file/edit_file wording and rem-graph node --symbols-only hint
  writeFileSync(join(cwd, "AI-AGENT-RULES.md"), "# Rules\n\n## Core\n" + "rule\n".repeat(60));
  const deniedMd = call("large-read-guard", "read_file", { Path: join(cwd, "AI-AGENT-RULES.md") });
  assert.equal(deniedMd.decision, "deny");
  assert.match(deniedMd.reason, /rem-graph node "AI-AGENT-RULES\.md" --symbols-only -p \./);
  assert.match(deniedMd.reason, /`read_file`/);
  assert.match(deniedMd.reason, /`edit_file`/);
  assert.equal(
    call("large-read-guard", "read_file", {
      Path: join(cwd, "AI-AGENT-RULES.md"),
      StartLine: 1,
      EndLine: 40,
    }).decision,
    "allow",
  );
  writeFileSync(join(cwd, "schema.prisma"), "model User {\n  id Int @id\n}\n".repeat(100));
  writeFileSync(join(cwd, "init.sql"), "SELECT 1;\n".repeat(300));
  assert.equal(
    call("large-read-guard", "read_file", { Path: join(cwd, "schema.prisma") }).decision,
    "allow",
  );
  assert.equal(
    call("large-read-guard", "read_file", { Path: join(cwd, "init.sql") }).decision,
    "allow",
  );

  // search-method-guard blocks rg on src, cat on source, and single-word explore
  assert.equal(
    call("search-method-guard", "run_command", { CommandLine: "rg foo src" }).decision,
    "deny",
  );
  assert.equal(
    call("search-method-guard", "run_command", { CommandLine: "cat src/big.ts" }).decision,
    "deny",
  );
  assert.equal(
    call("search-method-guard", "rem_graph_explore", { query: "BigSymbol" }).decision,
    "deny",
  );
  assert.equal(
    call("search-method-guard", "rem_graph_explore", { query: "apps/api/src/modules/analytics" })
      .decision,
    "allow",
  );
  assert.equal(
    call("search-method-guard", "rem_graph_explore", { query: "../etc" }).decision,
    "deny",
  );
  assert.equal(
    call("large-read-guard", "read_file", { Path: join(cwd, "AI-AGENT-RULES.md"), EndLine: 0.5 })
      .decision,
    "deny",
  );
  assert.equal(
    call("search-method-guard", "rem_graph_semantic", { query: "foo" }).decision,
    "allow",
  );
  assert.equal(
    call("search-method-guard", "rem_graph_semantic", { query: "foo", maxSnippetLines: 0 })
      .decision,
    "allow",
  );
  assert.equal(
    call("search-method-guard", "rem_graph_semantic", { query: "foo", maxSnippetLines: 10 })
      .decision,
    "deny",
  );
  assert.equal(
    call("search-method-guard", "run_command", {
      CommandLine: 'rem-graph explore --max-chars 4000 "a b"',
    }).decision,
    "allow",
  );
  assert.equal(
    call("search-method-guard", "run_command", { CommandLine: "git diff --stat" }).decision,
    "allow",
  );
});

test("cursor/grok-build adapter enforces Read, Shell, Grep, and rem-graph tools", (t) => {
  const cwd = mkdtempSync(join(tmpdir(), "rem-graph-cursor-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  mkdirSync(join(cwd, ".rem-graph"), { recursive: true });
  writeFileSync(join(cwd, ".rem-graph", "rem-graph.db"), "");
  mkdirSync(join(cwd, "src"), { recursive: true });
  writeFileSync(join(cwd, "src", "big.ts"), "export const a = 1;\n".repeat(260));

  const call = (guard, payload) => {
    const res = spawnSync(process.execPath, [cursorAdapter, guard], {
      cwd,
      env: { ...process.env, CURSOR_PROJECT_DIR: cwd },
      encoding: "utf8",
      input: JSON.stringify({ cwd, workspace_roots: [cwd], ...payload }),
    });
    assert.equal(res.status, 0, res.stderr);
    return JSON.parse(res.stdout);
  };

  // large-read-guard blocks unbounded Read and allows bounded slice
  const deniedRead = call("large-read-guard", {
    tool_name: "Read",
    tool_input: { file_path: join(cwd, "src", "big.ts") },
  });
  assert.equal(deniedRead.permission, "deny");
  assert.match(deniedRead.agent_message, /200/);

  const okRead = call("large-read-guard", {
    tool_name: "Read",
    tool_input: { file_path: join(cwd, "src", "big.ts"), offset: 1, limit: 100 },
  });
  assert.equal(okRead.permission, "allow");

  writeFileSync(join(cwd, "SKILL.md"), "# Skill\n\n## Steps\n" + "step\n".repeat(60));
  const deniedMd = call("large-read-guard", {
    tool_name: "Read",
    tool_input: { file_path: join(cwd, "SKILL.md") },
  });
  assert.equal(deniedMd.permission, "deny");
  assert.match(deniedMd.agent_message, /rem-graph node "SKILL\.md" --symbols-only -p \./);
  assert.equal(
    call("large-read-guard", {
      tool_name: "Read",
      tool_input: { file_path: join(cwd, "SKILL.md"), offset: 1, limit: 40 },
    }).permission,
    "allow",
  );
  assert.equal(
    call("large-read-guard", {
      tool_name: "Read",
      tool_input: { file_path: join(cwd, "SKILL.md"), end_line: 0.5 },
    }).permission,
    "deny",
  );
  assert.equal(
    call("large-read-guard", {
      tool_name: "Read",
      tool_input: { file_path: join(cwd, "SKILL.md"), offset: 1, limit: 0.5 },
    }).permission,
    "deny",
  );

  // search-method-guard blocks Shell rg, cat on source, Grep on dir, and bad rem_graph calls
  assert.equal(
    call("search-method-guard", { tool_name: "Shell", tool_input: { command: "rg foo src" } })
      .permission,
    "deny",
  );
  assert.equal(
    call("search-method-guard", { tool_name: "Shell", tool_input: { command: "cat src/big.ts" } })
      .permission,
    "deny",
  );
  assert.equal(
    call("search-method-guard", { tool_name: "Grep", tool_input: { pattern: "Big", path: "src" } })
      .permission,
    "deny",
  );
  assert.equal(
    call("search-method-guard", {
      tool_name: "MCP:rem-graph:rem_graph_explore",
      tool_input: { query: "BigSymbol" },
    }).permission,
    "deny",
  );
  assert.equal(
    call("search-method-guard", {
      tool_name: "MCP:rem-graph:rem_graph_explore",
      tool_input: { query: "apps/api/src/modules/analytics" },
    }).permission,
    "allow",
  );
  assert.equal(
    call("search-method-guard", {
      tool_name: "MCP:rem-graph:rem_graph_explore",
      tool_input: { query: join(cwd, "src") },
    }).permission,
    "allow",
  );
  assert.equal(
    call("search-method-guard", {
      tool_name: "MCP:rem-graph:rem_graph_explore",
      tool_input: { query: "../etc" },
    }).permission,
    "deny",
  );
  assert.equal(
    call("search-method-guard", {
      tool_name: "MCP:rem-graph:rem_graph_semantic",
      tool_input: { query: "foo" },
    }).permission,
    "allow",
  );
  assert.equal(
    call("search-method-guard", {
      tool_name: "MCP:rem-graph:rem_graph_semantic",
      tool_input: { query: "foo", maxSnippetLines: 0 },
    }).permission,
    "allow",
  );
  assert.equal(
    call("search-method-guard", {
      tool_name: "MCP:rem-graph:rem_graph_semantic",
      tool_input: { query: "foo", maxSnippetLines: 10 },
    }).permission,
    "deny",
  );
  assert.equal(
    call("search-method-guard", {
      tool_name: "Shell",
      tool_input: { command: 'rem-graph explore --max-chars 4000 "a b"' },
    }).permission,
    "allow",
  );
  assert.equal(
    call("search-method-guard", { tool_name: "Shell", tool_input: { command: "git diff --stat" } })
      .permission,
    "allow",
  );
});
