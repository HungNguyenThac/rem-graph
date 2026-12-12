import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const hook = fileURLToPath(new URL("../hooks/read.mjs", import.meta.url));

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
  assert.equal(read("guide.md", { offset: 1, limit: 200 }), "");
  assert.equal(read("guide.md", { offset: 250 }), "");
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
    assert.match(outlined, /rem-graph node "outlined\.md" --symbols-only -p \./);
    assert.match(outlined, /Outline:\n\*\*outlined\.md\*\*/);
  },
);
