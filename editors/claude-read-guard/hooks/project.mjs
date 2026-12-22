// Shared project root and index-membership checks for rem-graph hooks.
import { opendirSync, readdirSync, readFileSync, realpathSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { CODE_FILE } from "./shell-parse.mjs";

const ALWAYS_UNINDEXED =
  /(?:^|\/)(?:node_modules|dist|target|build|\.next|\.nuxt|vendor|__pycache__|\.git|\.rem-graph|\.claude|\.agents|\.codex)(?:\/|$)/;

export function canonicalPath(rawPath) {
  const resolved = resolve(rawPath);
  try {
    return realpathSync(resolved);
  } catch {
    return resolved;
  }
}

export function initializedRoot(cwd, root) {
  const base = root || process.env.CLAUDE_PROJECT_DIR || cwd;
  if (!base) return null;
  const dir = canonicalPath(base);
  return ["rem-graph.db", "layer.json"].some((name) =>
    statSync(join(dir, ".rem-graph", name), { throwIfNoEntry: false })?.isFile(),
  )
    ? dir
    : null;
}

function projectConfig(root) {
  try {
    return readFileSync(join(root, ".rem-graph/config.toml"), "utf8");
  } catch {
    return "";
  }
}

// Whether the project declares business flows, the condition for `rem_graph_flow` to be listed.
export function declaresFlows(root) {
  const table = /^\[flows\][^\n]*\n([^[]*)/m.exec(projectConfig(root))?.[1] ?? "";
  const dir = /^\s*dir\s*=\s*["']([^"']+)["']/m.exec(table)?.[1] ?? ".rem-graph/flows";
  try {
    return readdirSync(resolve(root, dir)).some((name) => name.endsWith(".json"));
  } catch {
    return false;
  }
}

/** Compile the project's exclusions once into a test of root-relative paths. */
function indexFilter(root) {
  const block = /^exclude\s*=\s*\[([\s\S]*?)^\]/m.exec(projectConfig(root))?.[1] ?? "";
  const excluded = [...block.matchAll(/^\s*"([^"]+)"/gm)].map(([, p]) => p.replace(/^\.\//, ""));
  return (relPath) => {
    const norm = String(relPath ?? "")
      .replaceAll("\\", "/")
      .replace(/^\.\//, "");
    if (norm && ALWAYS_UNINDEXED.test(norm)) return false;
    return !excluded.some((clean) => {
      if (clean.endsWith("*")) return norm.startsWith(clean.slice(0, -1));
      if (clean.endsWith("/")) return norm === clean.slice(0, -1) || norm.startsWith(clean);
      return norm === clean || norm.startsWith(`${clean}/`);
    });
  };
}

export function isIndexed(relPath, root) {
  return indexFilter(root)(relPath);
}

// Directory entries one `holdsCode` call reads before it assumes there is code.
const MAX_SCANNED_ENTRIES = 2_000;

/**
 * Whether the directory `relPath` holds source RemGraph can index. Breadth-first, and bounded in
 * time and memory by MAX_SCANNED_ENTRIES: a source tree answers within a few entries, and a tree
 * too large to tell counts as source. Links are not followed.
 */
export function holdsCode(relPath, root) {
  const indexed = indexFilter(root);
  const queue = [relPath];
  let scanned = 0;
  for (let i = 0; i < queue.length; i += 1) {
    let dir;
    try {
      dir = opendirSync(join(root, queue[i]));
    } catch {
      continue;
    }
    try {
      for (let entry = dir.readSync(); entry; entry = dir.readSync()) {
        scanned += 1;
        if (scanned > MAX_SCANNED_ENTRIES) return true;
        const path = queue[i] ? `${queue[i]}/${entry.name}` : entry.name;
        const isCode = entry.isFile() && CODE_FILE.test(entry.name);
        if (!(isCode || entry.isDirectory()) || !indexed(path)) continue;
        if (isCode) return true;
        queue.push(path);
      }
    } finally {
      dir.closeSync();
    }
  }
  return false;
}
