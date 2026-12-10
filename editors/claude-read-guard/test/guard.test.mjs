import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const hook = fileURLToPath(new URL('../hooks/read.mjs', import.meta.url));

test('Read hook enforces range and character bounds without an index', t => {
  const cwd = mkdtempSync(join(tmpdir(), 'read-guard-'));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  function read(file_path, options = {}) {
    const result = spawnSync(process.execPath, [hook], {
      env: { ...process.env, CLAUDE_PROJECT_DIR: cwd }, encoding: 'utf8',
      input: JSON.stringify({ cwd, tool_name: 'Read', tool_input: { file_path, ...options } }),
    });
    assert.equal(result.status, 0, result.stderr);
    if (!result.stdout) return '';
    const output = JSON.parse(result.stdout).hookSpecificOutput;
    assert.equal(output.permissionDecision, 'deny');
    return output.permissionDecisionReason;
  }
  writeFileSync(join(cwd, 'guide.md'), '# Guide\n' + 'line\n'.repeat(250));
  assert.match(read('guide.md'), /200/);
  assert.doesNotMatch(read('guide.md'), /rem_graph_node/);
  assert.equal(read('guide.md', { offset: 1, limit: 200 }), '');
  assert.equal(read('guide.md', { offset: 250 }), '');
  writeFileSync(join(cwd, 'dense.ts'), 'x'.repeat(25001));
  assert.match(read('dense.ts', { limit: 1 }), /25,000/);
  assert.equal(read('absent.ts'), '');
  assert.equal(read(hook), '');
});
