#!/usr/bin/env node
// PreToolUse(Read): bounds reads of large in-repo markdown and code.
// search-method-guard.mjs applies the same rule to markdown displayed through Bash.
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { isAbsolute, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { canonicalPath, initializedRoot, isIndexed } from "./project.mjs";
import { CODE_FILE, expandHome } from "./shell-parse.mjs";

export const LARGE_READ_LINES = 250;
export const MAX_READ_SLICE_LINES = 200;
export const HEAD_PROBE_MARKDOWN_LIMIT = 80;
// Lines alone do not bound the cost: tables and minified files carry thousands of characters each.
export const MAX_READ_CHARS = 25_000;
export const MARKDOWN_FILE = /\.(?:md|mdx|markdown)$/i;
// Required pre-reads: read whole, in one call, up to MAX_READ_CHARS.
const GUIDANCE_FILE = /(?:^|\/)(?:AGENTS|CLAUDE|GEMINI)\.md$/;

/** One RemGraph MCP call, with arguments the agent can copy. */
export const mcpCall = (tool, args) => `\`rem_graph_${tool}(${JSON.stringify(args)})\``;

function splitLines(content) {
  const lines = content.split(/\r?\n/);
  if (lines[lines.length - 1] === "") lines.pop();
  return lines;
}

function parsePositiveInt(value) {
  if (typeof value !== "number" || !Number.isFinite(value) || value < 1) return null;
  return Math.floor(value);
}

const REM_GRAPH_READ_FALLBACK = "Use `Read` for this file.";

// Classify a Markdown file via `rem-graph node --symbols-only --strict`:
// - { kind: "outline", text }  -> headings available; attach outline to denial
// - { kind: "headingless" }    -> confirmed 0 headings; no section view exists
// - { kind: "refused" }        -> rem-graph itself told the caller to use Read
// - { kind: "unavailable" }    -> rem-graph missing, timed out, or unexpected output
function markdownOutline(relPath, root, deadline) {
  const timeout = Math.floor(deadline - performance.now());
  if (timeout <= 0) return { kind: "unavailable" };
  const { error, status, stdout, stderr } = spawnSync(
    "rem-graph",
    ["node", relPath, "--symbols-only", "--strict", "-p", root],
    {
      encoding: "utf8",
      timeout,
      killSignal: "SIGKILL",
      maxBuffer: 64 * 1024,
      stdio: ["ignore", "pipe", "pipe"],
    },
  );
  if (error) return { kind: "unavailable" };
  const out = (stdout ?? "").trim();
  const err = (stderr ?? "").trim();
  if (out.includes(REM_GRAPH_READ_FALLBACK) || err.includes(REM_GRAPH_READ_FALLBACK)) {
    return { kind: "refused" };
  }
  if (status !== 0) return { kind: "unavailable" };
  if (out === "_No headings in this file._") return { kind: "headingless" };
  const prefix = `**${relPath}** — Markdown, `;
  if (!out.startsWith(prefix)) return { kind: "unavailable" };
  const header = /^\d+ lines?, (\d+) headings? \(read from disk; not indexed\)(?:\r?\n|$)/.exec(
    out.slice(prefix.length),
  );
  if (!header) return { kind: "unavailable" };
  return header[1] === "0" ? { kind: "headingless" } : { kind: "outline", text: out };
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

  const isMarkdown = MARKDOWN_FILE.test(target);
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
  const requestedLines = limit ?? Math.max(0, total - offset + 1);
  const guidance = GUIDANCE_FILE.test(relPath);
  const browsable = isMarkdown && !guidance;
  const unboundedMarkdown =
    browsable &&
    total > 0 &&
    limit === null &&
    (offset === 1 || requestedLines > MAX_READ_SLICE_LINES);
  const largeMarkdownHeadProbe =
    browsable &&
    total > LARGE_READ_LINES &&
    offset === 1 &&
    limit !== null &&
    limit >= HEAD_PROBE_MARKDOWN_LIMIT;
  const tooManyLines =
    !guidance && total > LARGE_READ_LINES && requestedLines > MAX_READ_SLICE_LINES;
  let chars = 0;
  const end = limit === null ? total : Math.min(total, offset - 1 + limit);
  for (let i = offset - 1; i < end; i += 1) chars += lines[i].length + 1;
  const oversized = tooManyLines || chars > MAX_READ_CHARS;
  if (!unboundedMarkdown && !largeMarkdownHeadProbe && !oversized) return null;

  const probe = isMarkdown ? markdownOutline(relPath, root, deadline) : null;
  const markdownBypass = probe && (probe.kind === "headingless" || probe.kind === "refused");
  if (markdownBypass && !oversized) return null;

  let cause = `the requested lines hold ${chars} characters (> ${MAX_READ_CHARS})`;
  if (tooManyLines) {
    cause =
      limit === null
        ? `has ${total} lines (> ${LARGE_READ_LINES}; max slice ${MAX_READ_SLICE_LINES})`
        : `has ${total} lines and requested limit ${limit} exceeds ${MAX_READ_SLICE_LINES}`;
  } else if (unboundedMarkdown && chars <= MAX_READ_CHARS) {
    cause = `is a Markdown file (${total} lines) — direct unbounded \`Read\` is disabled`;
  } else if (largeMarkdownHeadProbe && chars <= MAX_READ_CHARS) {
    cause = `is a large Markdown file (${total} lines) — reading ${limit} lines from line 1 looks like exploratory browsing; inspect headings first`;
  }

  const start = Math.min(offset, total);
  const maxSuggestedLimit =
    isMarkdown && !markdownBypass && total > LARGE_READ_LINES && start === 1
      ? HEAD_PROBE_MARKDOWN_LIMIT - 1
      : MAX_READ_SLICE_LINES;
  const size = Math.min(fittingLimit(lines, start), maxSuggestedLimit);
  const next =
    size > 0
      ? `\`Read({ file_path: ${JSON.stringify(target)}, offset: ${start}, limit: ${size} })\``
      : `\`rg -n -o ".{0,80}<literal>.{0,80}" "${relPath}"\` (line ${start} alone exceeds the character bound)`;

  const head = `Read denied: \`${relPath}\` ${cause}.`;
  if (isMarkdown) {
    if (markdownBypass) {
      const note =
        probe.kind === "refused"
          ? "rem-graph cannot serve this Markdown file directly."
          : "This Markdown file has no headings.";
      return `${head} ${note} Read in bounded slices: ${next}.`;
    }
    const section = mcpCall("node", { file: relPath, symbols: ["<heading or its number>"] });
    const retry = `Use bounded ${next} ONLY right before an \`Edit\`.`;
    if (probe?.kind === "outline") {
      return `${head} Read only the sections you need, in one call: ${section}. ${retry}\n\nOutline:\n${probe.text}`;
    }
    const map = mcpCall("node", { file: relPath, symbolsOnly: true });
    return `${head} List its headings with ${map} (CLI: \`rem-graph node ${JSON.stringify(relPath)} --symbols-only -p .\`), then read only the sections you need: ${section}. ${retry}`;
  }
  const graph = isIndexed(relPath, root)
    ? ` Known symbols: ${mcpCall("node", { symbols: [`${relPath}#<symbol>`] })}, one batch. Otherwise map the file first: ${mcpCall("node", { file: relPath, symbolsOnly: true })}.`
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

// Number of lines from `offset` (1-based) touched by reading `byteCount` bytes.
function linesForBytes(lines, offset, byteCount) {
  let bytes = 0;
  let count = 0;
  for (let i = offset - 1; i < lines.length; i += 1) {
    count += 1;
    bytes += Buffer.byteLength(lines[i], "utf8") + 1;
    if (bytes >= byteCount) break;
  }
  return count;
}

// The [offset, limit] a display command prints from a file of `total` lines, or null when it
// cannot be proven too large.
function shownRange(name, args, lines) {
  const total = lines.length;
  if (name === "head" || name === "tail") {
    let mode = "lines";
    let count = "10";
    for (let i = 0; i < args.length; i += 1) {
      const arg = args[i];
      if (arg === "--") break;
      if (name === "tail" && /^\+\d+$/.test(arg)) {
        mode = "lines";
        count = arg;
        continue;
      }
      const longLine = /^--lines=(.+)$/.exec(arg);
      if (longLine) {
        mode = "lines";
        count = longLine[1];
        continue;
      }
      if (arg === "--lines") {
        mode = "lines";
        count = args[++i] ?? "";
        continue;
      }
      const longByte = /^--bytes=(.+)$/.exec(arg);
      if (longByte) {
        mode = "bytes";
        count = longByte[1];
        continue;
      }
      if (arg === "--bytes") {
        mode = "bytes";
        count = args[++i] ?? "";
        continue;
      }
      const shortFlag = /^-[A-Za-z]*([nc])(.*)$/.exec(arg);
      if (shortFlag) {
        mode = shortFlag[1] === "c" ? "bytes" : "lines";
        count = shortFlag[2] || (args[++i] ?? "");
        continue;
      }
      const obsoleteNum = /^-([+-]?\d+)$/.exec(arg);
      if (obsoleteNum) {
        mode = "lines";
        count = obsoleteNum[1];
      }
    }
    const trimmedCount = String(count).trim();
    const numeric = /^[+-]?\d+$/.test(trimmedCount);
    const n = numeric ? Math.abs(Number(trimmedCount)) : NaN;
    if (!Number.isFinite(n)) return [1, null];
    if (mode === "bytes") {
      if (name === "head") {
        if (trimmedCount.startsWith("-") || n > MAX_READ_CHARS) return [1, null];
        return [1, linesForBytes(lines, 1, n)];
      }
      if (trimmedCount.startsWith("+") || n > MAX_READ_CHARS) return [1, null];
      let bytes = 0;
      let start = total;
      for (let i = total - 1; i >= 0; i -= 1) {
        start = i + 1;
        bytes += Buffer.byteLength(lines[i], "utf8") + 1;
        if (bytes >= n) break;
      }
      return [Math.max(1, start), Math.max(1, total - start + 1)];
    }
    if (name === "head") return [1, trimmedCount.startsWith("-") ? Math.max(0, total - n) : n];
    if (trimmedCount.startsWith("+")) return [Math.max(1, n), null];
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
    // ponytail: several ranges are measured as one block at the lowest start; sum each if that misjudges.
    const first = Math.min(...ranges.map(([start]) => start));
    const last = Math.max(...ranges.map(([start, length]) => start + length - 1));
    return [first, ranges.reduce((sum, [, length]) => sum + length, 0), last];
  }
  return [1, null];
}

/** The `rem_graph_node` call that returns what a display command would print from `file`. */
export function displayCall(name, args, { relPath, lines }) {
  const [start, limit, last] = shownRange(name, args, lines) ?? [1, null];
  // Lines past the end do not exist: the symbol map says where the code is.
  if (start > lines.length && lines.length) {
    return mcpCall("node", { file: relPath, symbolsOnly: true });
  }
  const wanted = last ?? (limit === null ? Infinity : start + limit - 1);
  const end = Math.max(start, Math.min(lines.length, wanted));
  const whole = start === 1 && end >= lines.length;
  return mcpCall("node", { file: whole ? relPath : `${relPath}:${start}-${end}` });
}

// Bash twin of the Read rule, for markdown only: code is already refused by search-method-guard.
export function checkDisplay(name, args, inputFiles, cwd, root, deadline) {
  for (const operand of [...args, ...inputFiles]) {
    if (!MARKDOWN_FILE.test(operand)) continue;
    const file = loadGuarded(operand, cwd, root);
    if (!file) continue;
    const range = shownRange(name, args, file.lines);
    const reason = range && rangeReason(file, range[0], range[1], deadline);
    if (reason) return reason;
  }
  return null;
}

// Claude Code and Codex: the Read runs, cut to a bounded slice, with the reason beside it.
export function buildGuardOutput(input, fallbackRoot = process.cwd()) {
  if (!input || typeof input !== "object") return null;
  if (input.tool_name && input.tool_name !== "Read") return null;
  const root = process.env.CLAUDE_PROJECT_DIR || input.cwd || fallbackRoot;
  const toolInput = input.tool_input ?? {};
  const file = loadGuarded(toolInput.file_path, input.cwd || root, root);
  if (!file) return null;
  const offset = parsePositiveInt(toolInput.offset) ?? 1;
  const requested = parsePositiveInt(toolInput.limit);
  const reason = rangeReason(file, offset, requested);
  if (!reason) return null;

  const total = file.lines.length;
  const start = Math.max(1, Math.min(offset, total));
  // At least one line, so a line longer than the character bound still comes through.
  const limit = Math.max(1, Math.min(requested ?? Infinity, fittingLimit(file.lines, start)));
  const end = Math.min(total, start + limit - 1);
  const cut = end < Math.min(total, start - 1 + (requested ?? total));
  const shown = cut
    ? `This Read returns only lines ${start}-${end} of ${total}`
    : "This Read runs unchanged";
  return {
    hookSpecificOutput: {
      hookEventName: "PreToolUse",
      ...(cut && {
        permissionDecision: "allow",
        updatedInput: { ...toolInput, offset: start, limit },
      }),
      additionalContext: `RemGraph note, not an error. ${shown}. ${reason.replace(/^Read denied: /, "")}`,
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
