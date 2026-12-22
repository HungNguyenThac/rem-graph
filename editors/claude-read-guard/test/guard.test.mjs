import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { checkRead } from "../hooks/read.mjs";

const hook = fileURLToPath(new URL("../hooks/read.mjs", import.meta.url));

function parseSuggestedRead(reason) {
  const match = /`Read\(\{ file_path: ("[^"]+"), offset: (\d+), limit: (\d+) \}\)`/.exec(reason);
  assert.ok(match, `expected Read retry suggestion in denial reason:\n${reason}`);
  return {
    file_path: JSON.parse(match[1]),
    offset: Number(match[2]),
    limit: Number(match[3]),
  };
}

test("Read hook enforces bounds only in initialized projects and linked worktrees", (t) => {
  const cwd = mkdtempSync(join(tmpdir(), "read-guard-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  function read(file_path, options = {}) {
    const result = spawnSync(process.execPath, [hook], {
      env: { ...process.env, CLAUDE_PROJECT_DIR: cwd },
      encoding: "utf8",
      input: JSON.stringify({ cwd, tool_name: "Read", tool_input: { file_path, ...options } }),
    });
    assert.equal(result.status, 0, result.stderr);
    if (!result.stdout) return "";
    const output = JSON.parse(result.stdout).hookSpecificOutput;
    assert.equal(output.permissionDecision, "deny");
    return output.permissionDecisionReason;
  }
  writeFileSync(join(cwd, "guide.md"), "# Guide\n" + "line\n".repeat(250));
  assert.equal(read("guide.md"), "");
  const index = join(cwd, ".rem-graph");
  mkdirSync(index);
  assert.equal(read("guide.md"), "");
  for (const marker of ["rem-graph.db", "layer.json"]) {
    writeFileSync(join(index, marker), "");
    assert.match(read("guide.md"), /200/);
    rmSync(join(index, marker));
    assert.equal(read("guide.md"), "");
  }
  writeFileSync(join(index, "rem-graph.db"), "");
  // Large Markdown head probe (offset=1, limit>=80) is denied and suggests limit<=79,
  // while narrow head slices (<80), mid-file slices, and 200-line code slices stay allowed.
  const guideHead200 = read("guide.md", { offset: 1, limit: 200 });
  assert.match(guideHead200, /exploratory browsing; inspect headings first/);
  assert.doesNotMatch(guideHead200, /> 25000/);
  assert.equal(checkRead(parseSuggestedRead(guideHead200), cwd, cwd), null);
  assert.equal(read("guide.md", { offset: 1, limit: 79 }), "");
  assert.equal(read("guide.md", { offset: 2, limit: 200 }), "");
  assert.equal(read("guide.md", { offset: 250 }), "");
  writeFileSync(join(cwd, "app.ts"), "export const x = 1;\n".repeat(251));
  const app = read("app.ts");
  assert.match(app, /rem_graph_node\(\{"symbols":\["app\.ts#<symbol>"\]\}\)`, one batch/);
  assert.match(app, /rem_graph_node\(\{"file":"app\.ts","symbolsOnly":true\}\)/);
  // Required pre-reads are read whole; only the character bound holds them back.
  writeFileSync(join(cwd, "AGENTS.md"), "# Rules\n" + "rule\n".repeat(300));
  assert.equal(read("AGENTS.md"), "");
  writeFileSync(join(cwd, "CLAUDE.md"), "# Rules\n" + "rule ".repeat(5200));
  assert.match(read("CLAUDE.md"), /25000/);
  assert.equal(read("app.ts", { offset: 1, limit: 200 }), "");
  // Fractional bounds in (0, 1) must normalize to null (unbounded/offset 1), never 0 or lines[-1] crash.
  assert.match(read("guide.md", { offset: 0.5, limit: 100 }), /exploratory browsing/);
  assert.match(read("guide.md", { offset: 1, limit: 0.5 }), /200/);
  // Direct unbounded Read on in-repo Markdown (<250 lines too) is denied and
  // guides toward `rem-graph node <doc.md> --symbols-only -p .`.
  for (const name of ["SKILL.md", "notes.mdx", "spec.markdown"]) {
    writeFileSync(join(cwd, name), "# Rules\n\n## Section\n" + "line\n".repeat(40));
    const reason = read(name);
    assert.match(reason, /--symbols-only -p \./, name);
    assert.match(reason, /ONLY right before an `Edit`/, name);
    assert.equal(read(name, { offset: 1, limit: 30 }), "", `${name} bounded slice`);
  }
  // Tail read without limit is denied when remaining lines exceed MAX_READ_SLICE_LINES (200),
  // even when total <= LARGE_READ_LINES (250).
  writeFileSync(join(cwd, "medium.md"), "# Title\n" + "line\n".repeat(220));
  assert.match(read("medium.md", { offset: 2 }), /--symbols-only -p \./);
  assert.equal(read("medium.md", { offset: 25 }), "");
  // Empty Markdown and unindexed `.prisma`/`.sql` files remain allowed.
  writeFileSync(join(cwd, "empty.md"), "");
  assert.equal(read("empty.md"), "");
  writeFileSync(join(cwd, "schema.prisma"), "model User {\n  id Int @id\n}\n".repeat(100));
  assert.equal(read("schema.prisma"), "");
  writeFileSync(join(cwd, "migration.sql"), "SELECT 1;\n".repeat(300));
  assert.equal(read("migration.sql"), "");
  writeFileSync(join(cwd, "dense.ts"), "x".repeat(25001));
  assert.match(read("dense.ts", { limit: 1 }), /25000/);
  assert.equal(read("absent.ts"), "");
  assert.equal(read(hook), "");
});

test(
  "Read hook honors rem-graph headingless, refused, and outline probe outcomes",
  { skip: process.platform === "win32" },
  (t) => {
    const cwd = mkdtempSync(join(tmpdir(), "read-guard-probe-"));
    const binDir = mkdtempSync(join(tmpdir(), "read-guard-bin-"));
    t.after(() => {
      rmSync(cwd, { recursive: true, force: true });
      rmSync(binDir, { recursive: true, force: true });
    });
    mkdirSync(join(cwd, ".rem-graph"));
    writeFileSync(join(cwd, ".rem-graph", "rem-graph.db"), "");

    const stub = join(binDir, "rem-graph");
    writeFileSync(
      stub,
      `#!/bin/sh
case "$2" in
  headingless-*.md)
    printf '_No headings in this file._\\n'
    exit 0
    ;;
  refused-*.md)
    printf 'Markdown file refused. Use \`Read\` for this file.\\n' >&2
    exit 1
    ;;
  outlined.md)
    printf '**outlined.md** — Markdown, 45 lines, 2 headings (read from disk; not indexed)\\n# Intro\\n## Details\\n'
    exit 0
    ;;
esac
exit 1
`,
    );
    chmodSync(stub, 0o755);

    const read = (file_path, options = {}) => {
      const result = spawnSync(process.execPath, [hook], {
        env: {
          ...process.env,
          CLAUDE_PROJECT_DIR: cwd,
          PATH: `${binDir}:${process.env.PATH ?? ""}`,
        },
        encoding: "utf8",
        input: JSON.stringify({ cwd, tool_name: "Read", tool_input: { file_path, ...options } }),
      });
      assert.equal(result.status, 0, result.stderr);
      if (!result.stdout) return "";
      const output = JSON.parse(result.stdout).hookSpecificOutput;
      assert.equal(output.permissionDecision, "deny");
      return output.permissionDecisionReason;
    };

    // Small headingless and rem-graph-refused Markdown files are allowed directly (no ping-pong).
    writeFileSync(join(cwd, "headingless-small.md"), "plain line\n".repeat(40));
    writeFileSync(join(cwd, "refused-small.md"), "# Vendor\n" + "line\n".repeat(40));
    assert.equal(read("headingless-small.md"), "");
    assert.equal(read("refused-small.md"), "");

    // Oversized headingless or refused Markdown is still bounded by slice size,
    // WITHOUT looping back to `rem-graph node --symbols-only`.
    writeFileSync(join(cwd, "headingless-big.md"), "plain line\n".repeat(260));
    writeFileSync(join(cwd, "refused-big.md"), "# Vendor\n" + "line\n".repeat(260));
    const headinglessBig = read("headingless-big.md");
    assert.match(headinglessBig, /Read in bounded slices:/);
    assert.doesNotMatch(headinglessBig, /--symbols-only/);
    const refusedBig = read("refused-big.md");
    assert.match(refusedBig, /rem-graph cannot serve this Markdown file directly/);
    assert.doesNotMatch(refusedBig, /--symbols-only/);

    // Normal Markdown with headings attaches the outline and redirects to `rem-graph node`.
    writeFileSync(join(cwd, "outlined.md"), "# Intro\n## Details\n" + "line\n".repeat(43));
    const outlined = read("outlined.md");
    // The outline is attached, so the next call is the sections, not the outline again.
    assert.match(outlined, /rem_graph_node\(\{"file":"outlined\.md","symbols":/);
    assert.doesNotMatch(outlined, /--symbols-only|symbolsOnly/);
    assert.match(outlined, /Outline:\n\*\*outlined\.md\*\*/);

    // Large Markdown head probe (offset=1, limit>=80) denies with exploratory-browsing cause,
    // attaches Outline, and caps retry suggestion at <=79 so checkRead(suggested) === null.
    writeFileSync(join(cwd, "outlined-big.md"), "# Intro\n## Details\n" + "line\n".repeat(260));
    writeFileSync(
      stub,
      `#!/bin/sh
case "$2" in
  headingless-*.md)
    printf '_No headings in this file._\\n'
    exit 0
    ;;
  refused-*.md)
    printf 'Markdown file refused. Use \`Read\` for this file.\\n' >&2
    exit 1
    ;;
  outlined*.md)
    printf '**%s** — Markdown, 262 lines, 2 headings (read from disk; not indexed)\\n# Intro\\n## Details\\n' "$2"
    exit 0
    ;;
esac
exit 1
`,
    );
    chmodSync(stub, 0o755);

    const probe120 = read("outlined-big.md", { offset: 1, limit: 120 });
    assert.match(probe120, /exploratory browsing; inspect headings first/);
    assert.match(probe120, /Outline:\n\*\*outlined-big\.md\*\*/);
    assert.doesNotMatch(probe120, /> 25000/);
    const retry120 = parseSuggestedRead(probe120);
    assert.ok(retry120.limit <= 79, `expected limit <= 79, got ${retry120.limit}`);
    assert.equal(checkRead(retry120, cwd, cwd), null);

    // Unbounded read and >200-line read at line 1 also cap suggested retry at <=79.
    for (const opts of [{}, { offset: 1, limit: 80 }, { offset: 1, limit: 250 }]) {
      const denied = read("outlined-big.md", opts);
      assert.ok(denied, `expected denial for ${JSON.stringify(opts)}`);
      const suggested = parseSuggestedRead(denied);
      assert.ok(suggested.limit <= 79, `expected limit <= 79 for ${JSON.stringify(opts)}`);
      assert.equal(checkRead(suggested, cwd, cwd), null);
    }

    // Narrow head slice (<80) and mid-file slices (offset > 1, limit <= 200) pass without denial.
    assert.equal(read("outlined-big.md", { offset: 1, limit: 60 }), "");
    assert.equal(read("outlined-big.md", { offset: 100, limit: 120 }), "");

    // Headingless/refused large Markdown suggested retries also pass (with stubbed rem-graph on PATH).
    const origPath = process.env.PATH;
    process.env.PATH = `${binDir}:${origPath ?? ""}`;
    try {
      for (const name of ["headingless-big.md", "refused-big.md"]) {
        const denied = read(name);
        const suggested = parseSuggestedRead(denied);
        assert.equal(checkRead(suggested, cwd, cwd), null, `${name} suggested retry must pass`);
      }
    } finally {
      process.env.PATH = origPath;
    }
  },
);
