// Shared project root and index-membership checks for rem-graph hooks.
import { readdirSync, readFileSync, realpathSync, statSync } from "node:fs";
import { join, resolve } from "node:path";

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

export function isIndexed(relPath, root) {
  const norm = String(relPath ?? "")
    .replaceAll("\\", "/")
    .replace(/^\.\//, "");
  if (norm && ALWAYS_UNINDEXED.test(norm)) return false;
  const block = /^exclude\s*=\s*\[([\s\S]*?)^\]/m.exec(projectConfig(root))?.[1] ?? "";
  return ![...block.matchAll(/^\s*"([^"]+)"/gm)].some(([, pattern]) => {
    const clean = pattern.replace(/^\.\//, "");
    if (clean.endsWith("*")) return norm.startsWith(clean.slice(0, -1));
    if (clean.endsWith("/")) return norm === clean.slice(0, -1) || norm.startsWith(clean);
    return norm === clean || norm.startsWith(`${clean}/`);
  });
}
