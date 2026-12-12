#!/usr/bin/env node
// PreToolUse(Read): bounds reads of large in-repo markdown and code.
// search-method-guard.mjs applies the same rule to markdown displayed through Bash.
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { extname, isAbsolute, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { canonicalPath, initializedRoot, isIndexed } from "./project.mjs";
import { CODE_FILE, expandHome } from "./shell-parse.mjs";

export const LARGE_READ_LINES = 250;
export const MAX_READ_SLICE_LINES = 200;
// Lines alone do not bound the cost: tables and minified files carry thousands of characters each.
export const MAX_READ_CHARS = 25_000;

function splitLines(content) {
  const lines = content.split(/\r?\n/);
  if (lines[lines.length - 1] === "") lines.pop();
  return lines;
}

function parsePositiveInt(value) {
  if (typeof value !== "number" || !Number.isFinite(value) || value <= 0) return null;
  return Math.floor(value);
}

// null means confirmed headingless; empty output means no usable outline.
function markdownOutline(relPath, root, deadline) {
  const timeout = Math.floor(deadline - performance.now());
  if (timeout <= 0) return "";
  const { error, status, stdout } = spawnSync(
    "rem-graph",
    ["node", relPath, "--symbols-only", "--strict", "-p", root],
    {
      encoding: "utf8",
      timeout,
      killSignal: "SIGKILL",
      maxBuffer: 64 * 1024,
      stdio: ["ignore", "pipe", "ignore"],
    },
  );
  if (error || status !== 0) return "";
  const outline = stdout.trim();
  if (outline === "_No headings in this file._") return null;
  const prefix = `**${relPath}** — Markdown, `;
  if (!outline.startsWith(prefix)) return "";
  const header = /^\d+ lines?, (\d+) headings? \(read from disk; not indexed\)(?:\r?\n|$)/.exec(
    outline.slice(prefix.length),
  );
  if (!header) return "";
  return header[1] === "0" ? null : outline;
}

// The largest limit from `offset` that passes both bounds. 0: that line alone is too long.
function fittingLimit(lines, offset) {
  let chars = 0;
  let count = 0;
  for (let i = offset - 1; i < lines.length && count < MAX_READ_SLICE_LINES; i += 1) {
    chars += lines[i].length + 1;
    if (chars > MAX_READ_CHARS) break;
    count += 1;
  }
  return count;
}

// An in-repo markdown or code file in an initialized rem-graph project, or null.
export function loadGuarded(rawPath, cwd, root) {
  if (typeof rawPath !== "string" || !rawPath.trim()) return null;
  const resolvedRoot = initializedRoot(cwd, root);
  if (!resolvedRoot) return null;
  const resolvedCwd = cwd ? canonicalPath(cwd) : resolvedRoot;
  const expanded = expandHome(rawPath.trim());
  const rawTarget = isAbsolute(expanded) ? resolve(expanded) : resolve(resolvedCwd, expanded);
  const target = canonicalPath(rawTarget);
  const rel = relative(resolvedRoot, target);
  if (!rel || rel.startsWith("..") || isAbsolute(rel)) return null;

  const isMarkdown = extname(target).toLowerCase() === ".md";
  if (!isMarkdown && !CODE_FILE.test(target)) return null;

  try {
    const lines = splitLines(readFileSync(target, "utf8"));
    return { target, relPath: rel.replaceAll("\\", "/"), root: resolvedRoot, isMarkdown, lines };
  } catch {
    return null;
  }
}

export const outlineDeadline = () => performance.now() + 1500;

// Why reading `limit` lines from `offset` (limit null: to the end) is too much, or null.
export function rangeReason(
  { target, relPath, root, isMarkdown, lines },
  offset,
  limit,
  deadline = outlineDeadline(),
) {
  const total = lines.length;
  const tooManyLines =
    total > LARGE_READ_LINES && (limit ?? total - offset + 1) > MAX_READ_SLICE_LINES;
  let chars = 0;
  const end = limit === null ? total : Math.min(total, offset - 1 + limit);
  for (let i = offset - 1; i < end; i += 1) chars += lines[i].length + 1;
  if (!tooManyLines && chars <= MAX_READ_CHARS) return null;

  const outline = isMarkdown ? markdownOutline(relPath, root, deadline) : "";
  if (outline === null) return null;

  let cause = `the requested lines hold ${chars} characters (> ${MAX_READ_CHARS})`;
  if (tooManyLines) {
    cause =
      limit === null
        ? `has ${total} lines (> ${LARGE_READ_LINES}; max slice ${MAX_READ_SLICE_LINES})`
        : `has ${total} lines and requested limit ${limit} exceeds ${MAX_READ_SLICE_LINES}`;
  }

  const start = Math.min(offset, total);
  const size = fittingLimit(lines, start);
  const next =
    size > 0
      ? `\`Read({ file_path: ${JSON.stringify(target)}, offset: ${start}, limit: ${size} })\``
      : `\`rg -n -o ".{0,80}<literal>.{0,80}" "${relPath}"\` (line ${start} alone exceeds the character bound)`;

  const head = `Read denied: \`${relPath}\` ${cause}.`;
  if (isMarkdown) {
    const guide = `Use \`rem_graph_node({ file: ${JSON.stringify(relPath)}, symbols: ["<heading or section number>"] })\`. Before an \`Edit\`: ${next}.`;
    return `${head} ${guide}${outline ? `\n\nOutline:\n${outline}` : ""}`;
  }
  const graph = isIndexed(relPath, root)
    ? ` Use \`rem_graph_node({ file: "${relPath}" })\` (symbol map) or \`rem_graph_node({ symbols: [...], file: "${relPath}" })\`.`
    : " rem-graph does not index this path.";
  return `${head}${graph} Before an \`Edit\`: ${next}.`;
}

export function checkRead(toolInput, cwd, root) {
  const file = loadGuarded(toolInput?.file_path, cwd, root);
  if (!file) return null;
  return rangeReason(
    file,
    parsePositiveInt(toolInput.offset) ?? 1,
    parsePositiveInt(toolInput.limit),
  );
}

// The [offset, limit] a display command prints from a file of `total` lines, or null when it
// cannot be proven too large.
function shownRange(name, args, total) {
  if (name === "head" || name === "tail") {
    let count = "10";
    for (let i = 0; i < args.length; i += 1) {
      const match = /^(?:-n|--lines=|-)([+-]?\d+)$/.exec(args[i]);
      if (match) count = match[1];
      else if (args[i] === "-n" || args[i] === "--lines") count = args[++i] ?? count;
      else if (args[i].startsWith("-c")) {
        return Number(args[i].slice(2) || args[i + 1]) <= MAX_READ_CHARS ? null : [1, null];
      }
    }
    const n = Math.abs(Number(count));
    if (name === "head") return [1, count.startsWith("-") ? Math.max(0, total - n) : n];
    if (count.startsWith("+")) return [Math.max(1, n), null];
    return [Math.max(1, total - n + 1), n];
  }
  if (
    name === "sed" &&
    args.some((a) => a === "--quiet" || a === "--silent" || /^-[A-Za-z]*n/.test(a))
  ) {
    const script = args.find((a) => /^(?:\s*\d+(?:,(?:\d+|\$))?p\s*(?:;|$))+$/.test(a));
    if (!script) return null;
    const ranges = [...script.matchAll(/(\d+)(?:,(\d+|\$))?p/g)].map(([, from, to = from]) => {
      const start = Math.max(1, Number(from));
      return [
        start,
        to === "$" ? Math.max(1, total - start + 1) : Math.max(1, Number(to) - start + 1),
      ];
    });
    // ponytail: several ranges are measured as one block at the first start; sum each if that misjudges.
    return [ranges[0][0], ranges.reduce((sum, [, length]) => sum + length, 0)];
  }
  return [1, null];
}

// Bash twin of the Read rule, for markdown only: code is already refused by search-method-guard.
export function checkDisplay(name, args, inputFiles, cwd, root, deadline) {
  for (const operand of [...args, ...inputFiles]) {
    if (!/\.md$/i.test(operand)) continue;
    const file = loadGuarded(operand, cwd, root);
    if (!file) continue;
    const range = shownRange(name, args, file.lines.length);
    const reason = range && rangeReason(file, ...range, deadline);
    if (reason) return reason;
  }
  return null;
}

export function buildGuardOutput(input, fallbackRoot = process.cwd()) {
  if (!input || typeof input !== "object") return null;
  if (input.tool_name && input.tool_name !== "Read") return null;
  const root = process.env.CLAUDE_PROJECT_DIR || input.cwd || fallbackRoot;
  const reason = checkRead(input.tool_input ?? {}, input.cwd || root, root);
  if (!reason) return null;
  return {
    hookSpecificOutput: {
      hookEventName: "PreToolUse",
      permissionDecision: "deny",
      permissionDecisionReason: reason,
    },
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  let input = {};
  try {
    input = JSON.parse(readFileSync(0, "utf8") || "{}");
  } catch {
    process.exit(0);
  }
  const out = buildGuardOutput(input);
  if (out) process.stdout.write(JSON.stringify(out));
}
