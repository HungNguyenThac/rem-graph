#!/usr/bin/env node
// PreToolUse(Bash, Grep, rem-graph explore/semantic): steers structural search and
// large command dumps toward rem-graph in initialized projects.
import { existsSync, readFileSync, statSync } from "node:fs";
import { isAbsolute, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { canonicalPath, initializedRoot, isIndexed } from "./project.mjs";
import { checkDisplay, outlineDeadline } from "./read.mjs";
import {
  CODE_EXTENSIONS,
  expandHome,
  program,
  resolveCd,
  segments,
  stripRedirections,
} from "./shell-parse.mjs";

export { expandHome, program, resolveCd, segments, stripRedirections };

const SOURCE = new RegExp(`\\.(?:${CODE_EXTENSIONS}|sql|prisma)$`, "i");
const DISPLAY = new Set(["cat", "head", "tail", "less", "more", "nl", "bat"]);
const SHELLS = new Set(["bash", "sh", "zsh"]);
const UNINDEXED_EXT = new Set([
  "md",
  "mdx",
  "mdc",
  "markdown",
  "json",
  "jsonc",
  "yaml",
  "yml",
  "toml",
  "txt",
  "log",
  "csv",
  "html",
  "css",
  "scss",
]);
const RG_SHORT_VALUE = new Set("ABCEMTdefgjmrt");
const RG_LONG_VALUE = new Set([
  "--after-context",
  "--before-context",
  "--context",
  "--color",
  "--colors",
  "--context-separator",
  "--dfa-size-limit",
  "--encoding",
  "--engine",
  "--field-context-separator",
  "--field-match-separator",
  "--file",
  "--glob",
  "--hyperlink-format",
  "--iglob",
  "--ignore-file",
  "--max-columns",
  "--max-count",
  "--max-depth",
  "--max-filesize",
  "--path-separator",
  "--pre",
  "--pre-glob",
  "--regex-size-limit",
  "--regexp",
  "--replace",
  "--sort",
  "--sortr",
  "--threads",
  "--type",
  "--type-add",
  "--type-not",
]);
const GREP_SHORT_VALUE = new Set("ABCDdefm");
const GREP_LONG_VALUE = new Set([
  "--after-context",
  "--before-context",
  "--context",
  "--devices",
  "--directories",
  "--regexp",
  "--file",
  "--max-count",
  "--label",
  "--binary-files",
  "--exclude",
  "--exclude-dir",
  "--exclude-from",
  "--include",
]);
const GIT_VALUE_FLAGS = new Set([
  "-C",
  "-c",
  "--git-dir",
  "--work-tree",
  "--namespace",
  "--config-env",
]);

function parseGitCommand(args, dir, root) {
  let i = 0;
  let gitDir = dir;
  while (i < args.length && args[i].startsWith("-")) {
    const a = args[i];
    if (a === "--") {
      i += 1;
      break;
    }
    const [flag, inline] = a.split(/=(.*)/s);
    if (flag === "-C") {
      const val = inline ?? args[++i];
      if (val) gitDir = resolveCd([val], gitDir, root);
    } else if (GIT_VALUE_FLAGS.has(flag)) {
      if (inline === undefined) i += 1;
    }
    i += 1;
  }
  return { sub: args[i] ?? "", subArgs: args.slice(i + 1), gitDir };
}

// Bash output discipline: a diff is read per file, never as one repo-wide dump.
const DIFF_MAX_CONTEXT = 5;
const DIFF_LIMITERS = new Set(["head", "tail", "wc"]);
const DIFF_FILTERS = new Set(["grep", "egrep", "fgrep", "rg"]);
const DIFF_SUMMARY = new Set([
  "--stat",
  "--shortstat",
  "--numstat",
  "--summary",
  "--dirstat",
  "--raw",
]);
const DIFF_NO_PATCH_FORMATS = new Set(["--name-only", "--name-status", "--check", "--quiet"]);
const DIFF_PATCH = new Set([
  "-p",
  "-u",
  "--patch",
  "--patch-with-stat",
  "--patch-with-raw",
  "--binary",
]);
const DIFF_VALUE_FLAGS = new Set([
  "-S",
  "-G",
  "-O",
  "--unified",
  "--output",
  "--inter-hunk-context",
]);

function diffContext(flag, inline, next) {
  if (flag === "-W" || flag === "--function-context") return Infinity;
  const value =
    flag === "--unified" ? (inline ?? next) : flag.startsWith("-U") ? flag.slice(2) || next : null;
  return /^\d+$/.test(value ?? "") ? Number(value) : 0;
}

function diffReason(args, cwd, consumer) {
  if (DIFF_LIMITERS.has(consumer)) return null;
  let context = 0;
  let summary = false;
  let patch = false;
  let scoped = false;
  let output;
  let afterDashes = false;
  for (let i = 0; i < args.length; i += 1) {
    const a = args[i];
    if (afterDashes) {
      scoped = true;
    } else if (a === "--") {
      afterDashes = true;
    } else if (a.startsWith("-")) {
      const [flag, inline] = a.split(/=(.*)/s);
      if (flag === "--no-index" || DIFF_NO_PATCH_FORMATS.has(flag)) return null;
      if (flag === "--output") output = inline ?? args[i + 1];
      context = Math.max(context, diffContext(flag, inline, args[i + 1]));
      if (DIFF_SUMMARY.has(flag)) summary = true;
      if (DIFF_PATCH.has(flag) || flag.startsWith("-U") || flag === "--unified") patch = true;
      if (flag === "--no-patch" || flag === "-s") {
        summary = true;
        patch = false;
      }
      if (DIFF_VALUE_FLAGS.has(flag) && inline === undefined) i += 1;
    } else if (cwd && existsSync(resolve(cwd, a))) {
      scoped = true;
    }
  }
  if (output && (output === "/dev/null" || !/^\/(dev|proc)\//.test(output))) return null;
  if (summary && !patch) return null;
  if (context > DIFF_MAX_CONTEXT) {
    return `git diff with more than ${DIFF_MAX_CONTEXT} lines of context prints whole files. Keep default context: \`git diff --stat\`, then \`git diff -- <file>\` per file; or pipe to \`| head -n 80\`.`;
  }
  return scoped || DIFF_FILTERS.has(consumer)
    ? null
    : "A repo-wide git diff prints every changed file. Run `git diff --stat` first, then `git diff -- <file>` per file; or pipe to `| head -n 80`.";
}

function resolveFrom(rawPath, cwd) {
  const expanded = expandHome(rawPath);
  if (isAbsolute(expanded)) return canonicalPath(expanded);
  return cwd ? canonicalPath(resolve(cwd, expanded)) : null;
}

function isOutsideRepo(rawPath, cwd, root) {
  const target = resolveFrom(rawPath, cwd);
  if (!target) return false;
  const rel = relative(root, target);
  return rel.startsWith("..") || isAbsolute(rel);
}

function allowedListing(rawPath, cwd, root) {
  const target = resolveFrom(rawPath, cwd ?? root);
  if (!target) return true;
  const rel = relative(root, target).replaceAll("\\", "/");
  if (rel.startsWith("..") || isAbsolute(rel)) return true;
  if (
    /^(?:\.planning|\.claude|\.agents|\.codex)(?:\/|$)|(?:^|\/)prisma\/migrations(?:-[a-z-]+)?(?:\/|$)/.test(
      rel,
    )
  ) {
    return true;
  }
  return Boolean(rel) && !isIndexed(rel, root);
}

const unindexed = (ext) => UNINDEXED_EXT.has(ext);
const globIsUnindexed = (glob) =>
  /\.\{?([\w,]+)\}?$/.exec(glob)?.[1].split(",").every(unindexed) ?? false;

// Free text or an upper-case code (`MAP-REG-01`): never a symbol, field or file name.
const LITERAL_TEXT = /\s|^[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)+$/;

function rgTargets(args, piped, inputFiles = []) {
  const paths = [];
  const globs = [];
  const types = [];
  const patterns = [];
  let hasPattern = false;
  let listing = false;
  let stdin = piped || inputFiles.length > 0;
  let literal = false;
  let fixed = false;
  let patternFile = false;

  const take = (flag, value = "") => {
    if (flag === "-g" || flag === "--glob" || flag === "--iglob") {
      if (!value.startsWith("!")) globs.push(value);
    } else if (flag === "-t" || flag === "--type") {
      types.push(value);
    } else if (flag === "-e" || flag === "--regexp") {
      hasPattern = true;
      patterns.push(value);
    } else if (flag === "-f" || flag === "--file") {
      hasPattern = true;
      patternFile = true;
    }
  };

  for (let i = 0; i < args.length; i += 1) {
    const a = args[i];
    if (!literal && a === "--") {
      literal = true;
    } else if (!literal && a.startsWith("--")) {
      const [flag, inline] = a.split(/=(.*)/s);
      if (["--help", "--version", "--type-list"].includes(flag))
        return { targets: [], text: false };
      if (flag === "--files") listing = true;
      else if (flag === "--fixed-strings") fixed = true;
      else if (RG_LONG_VALUE.has(flag)) take(flag, inline ?? args[++i]);
    } else if (!literal && /^-./.test(a)) {
      for (let j = 1; j < a.length; j += 1) {
        if (a[j] === "F") fixed = true;
        if (!RG_SHORT_VALUE.has(a[j])) continue;
        take(`-${a[j]}`, a.slice(j + 1) || args[++i]);
        break;
      }
    } else if (!hasPattern && !listing) {
      hasPattern = true;
      patterns.push(a);
    } else if (a !== "-") {
      paths.push(a);
    }
  }

  const text =
    fixed &&
    !patternFile &&
    !listing &&
    patterns.length > 0 &&
    patterns.every((p) => LITERAL_TEXT.test(p));
  if ((globs.length || types.length) && globs.every(globIsUnindexed) && types.every(unindexed)) {
    return { targets: [], text };
  }
  if (paths.length) return { targets: paths, text };
  return { targets: stdin && !listing ? [] : ["."], text };
}

function grepAllowedOnPipe(args, piped, inputFiles = []) {
  if (!piped) return false;
  if (inputFiles.length > 0) return false;

  let hasPattern = false;
  let literal = false;
  const files = [];

  for (let i = 0; i < args.length; i += 1) {
    const a = args[i];
    if (!literal && a === "--") {
      literal = true;
      continue;
    }
    if (!literal && a.startsWith("--")) {
      const [flag, inline] = a.split(/=(.*)/s);
      if (flag === "--recursive" || flag === "--dereference-recursive") return false;
      if (flag === "--directories") {
        const val = inline ?? args[++i] ?? "";
        if (val === "recurse") return false;
        continue;
      }
      if (flag === "--regexp") {
        hasPattern = true;
        if (inline === undefined) i += 1;
        continue;
      }
      if (flag === "--file") {
        hasPattern = true;
        const val = inline ?? args[++i] ?? "";
        if (SOURCE.test(val)) return false;
        continue;
      }
      if (GREP_LONG_VALUE.has(flag)) {
        if (inline === undefined) i += 1;
      }
      continue;
    }
    if (!literal && /^-./.test(a)) {
      for (let j = 1; j < a.length; j += 1) {
        const c = a[j];
        if (c === "r" || c === "R") return false;
        if (!GREP_SHORT_VALUE.has(c)) continue;
        const val = a.slice(j + 1) || args[++i] || "";
        if (c === "d" && val === "recurse") return false;
        if (c === "e") hasPattern = true;
        if (c === "f") {
          hasPattern = true;
          if (SOURCE.test(val)) return false;
        }
        break;
      }
      continue;
    }
    if (!hasPattern) {
      hasPattern = true;
    } else if (a !== "-") {
      files.push(a);
    }
  }

  return files.length === 0;
}

// A directory or a glob inside an indexed project means the file to search is not located yet.
function searchesSourceTree(rawPath, cwd, root) {
  const expanded = expandHome(rawPath);
  if (!cwd && !isAbsolute(expanded)) return false;
  const target = resolveFrom(expanded, cwd);
  if (!target) return false;
  const rel = relative(root, target).replaceAll("\\", "/");
  if (rel.startsWith("..") || isAbsolute(rel)) return false;
  if (rel && !isIndexed(rel, root)) return false;
  try {
    return statSync(target).isDirectory();
  } catch {
    return /[*?{]/.test(expanded) && !globIsUnindexed(expanded);
  }
}

const QUESTION = /^(?:how|what|why|when|where|which|who|does|is|can)\b/i;
const REM_GRAPH_VALUE_FLAGS = new Set(["-p", "--path", "--max-files", "--max-chars"]);
const LINE_SELECTOR = /(?::\d+(?:-\d+)?|#L\d+(?:-L?\d+)?)$/i;
const NODE_ID_PREFIX = /^[a-z_]+:/i;
const EXTRA_SINGLE_FILE_EXT = /\.(?:svelte|astro|sh|bash|zsh|graphql|gql|proto|xml|env|lock)$/i;

function normAbsolutePrefix(p) {
  const s = p.replaceAll("\\", "/").replace(/\/+$/, "");
  return /^[A-Za-z]:/.test(s) ? `${s[0].toLowerCase()}${s.slice(1)}` : s;
}

function isExploreDirToken(token, root) {
  let raw = token;
  while (
    raw.length >= 2 &&
    ((raw.startsWith('"') && raw.endsWith('"')) ||
      (raw.startsWith("'") && raw.endsWith("'")) ||
      (raw.startsWith("`") && raw.endsWith("`")))
  ) {
    raw = raw.slice(1, -1);
  }
  if (
    !raw ||
    raw.includes("\0") ||
    raw.startsWith("~") ||
    !/[/\\]/.test(raw) ||
    LINE_SELECTOR.test(raw)
  ) {
    return false;
  }
  const isWinDrive = /^[A-Za-z]:/.test(raw);
  if (!isWinDrive && NODE_ID_PREFIX.test(raw)) return false;

  let rel;
  if (isWinDrive || raw.startsWith("/") || raw.startsWith("\\")) {
    if (!root || raw.split(/[/\\]/).some((seg) => seg === "." || seg === "..")) return false;
    const roots = [normAbsolutePrefix(root), normAbsolutePrefix(canonicalPath(root))];
    const candidates = [normAbsolutePrefix(raw), normAbsolutePrefix(canonicalPath(raw))];
    let matched = null;
    for (const r of roots) {
      for (const c of candidates) {
        if (c.startsWith(`${r}/`)) {
          matched = c.slice(r.length + 1);
          break;
        }
      }
      if (matched !== null) break;
    }
    if (matched === null) return false;
    rel = matched;
  } else {
    rel = raw.replaceAll("\\", "/");
    while (rel.startsWith("./")) rel = rel.slice(2);
    if (rel.startsWith("/")) return false;
  }

  const segs = [];
  for (const seg of rel.split("/")) {
    if (!seg) continue;
    if (seg === "." || seg === "..") return false;
    segs.push(seg);
  }
  if (segs.length === 0) return false;

  const clean = segs.join("/");
  const extMatch = /\.([A-Za-z0-9]+)$/.exec(segs[segs.length - 1]);
  if (
    SOURCE.test(clean) ||
    EXTRA_SINGLE_FILE_EXT.test(clean) ||
    (extMatch && UNINDEXED_EXT.has(extMatch[1].toLowerCase()))
  ) {
    return false;
  }
  return true;
}

export function exploreReason(query, root) {
  const words = String(query ?? "")
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (words.length === 1 && !isExploreDirToken(words[0], root)) {
    return "explore with one name is a lookup. Source and trail: rem_graph_node. Who calls it: rem_graph_callers. What a change breaks: rem_graph_impact.";
  }
  if (words.length > 4 && !QUESTION.test(words[0])) {
    return 'explore answers a flow across files, not a list of symbols. Known names: rem_graph_node (pass `symbols: [...]` for up to 10 in one call), rem_graph_callers, rem_graph_impact. Unknown names: rem_graph_semantic (locations-only by default) then batch rem_graph_node(symbols: [...]). A flow: one question ("how does A reach B") or 2-4 related names.';
  }
  return null;
}

export const semanticReason = (maxSnippetLines) =>
  maxSnippetLines === undefined || String(maxSnippetLines) === "0"
    ? null
    : "semantic locates: omit maxSnippetLines (defaults to 0) or pass maxSnippetLines: 0 (CLI: omit --max-snippet-lines or pass 0), then batch-read bodies with rem_graph_node(symbols: [...]).";

export function checkTool(tool, toolInput, root) {
  if (tool === "mcp__rem-graph__rem_graph_explore" || tool.endsWith("rem_graph_explore")) {
    return exploreReason(toolInput?.query, root);
  }
  if (tool === "mcp__rem-graph__rem_graph_semantic" || tool.endsWith("rem_graph_semantic")) {
    return semanticReason(toolInput?.maxSnippetLines);
  }
  return null;
}

export function checkGrepTool(toolInput, cwd, root) {
  const resolvedRoot = initializedRoot(cwd, root);
  if (!resolvedRoot) return null;
  if (!toolInput || typeof toolInput !== "object") return null;
  if (toolInput.glob && globIsUnindexed(String(toolInput.glob))) return null;
  if (toolInput.type && unindexed(String(toolInput.type))) return null;
  const pattern = String(toolInput.pattern ?? toolInput.Query ?? "");
  if (!pattern || LITERAL_TEXT.test(pattern)) return null;
  const searchPath = String(toolInput.path ?? toolInput.SearchPath ?? ".");
  if (!searchesSourceTree(searchPath, cwd ? canonicalPath(cwd) : resolvedRoot, resolvedRoot)) {
    return null;
  }
  return `Searching an indexed directory for "${pattern}" is structural search. Turn 1: rem_graph_search (name, Type::method, or terms.json phrase), rem_graph_semantic (unknown name, default locations-only), or rem_graph_explore (flow); Turn 2: batch rem_graph_node(symbols: [...]) (or rem_graph_callers). To search literal text in one located file, name that file.`;
}

function remGraphReason([command, ...args], root) {
  if (args.includes("--help") || args.includes("-h")) return null;
  if (command === "semantic") {
    const at = args.findLastIndex(
      (a) => a === "--max-snippet-lines" || a.startsWith("--max-snippet-lines="),
    );
    return semanticReason(at < 0 ? undefined : (args[at].split("=")[1] ?? args[at + 1] ?? ""));
  }
  if (command !== "explore") return null;
  for (let i = 0; i < args.length; i += 1) {
    if (REM_GRAPH_VALUE_FLAGS.has(args[i])) i += 1;
    else if (!/^-|^\$/.test(args[i])) return exploreReason(args[i], root);
  }
  return null;
}

export function check(command, cwd, root, deadline = outlineDeadline()) {
  const resolvedRoot = initializedRoot(cwd, root);
  if (!resolvedRoot) return null;
  let dir = cwd ? canonicalPath(cwd) : resolvedRoot;
  const all = segments(command);
  for (const [index, tokens] of all.entries()) {
    const { name, args, inputFiles, outputFiles } = program(tokens);
    if (!name) continue;
    if (name === "cd") {
      dir = resolveCd(args, dir, resolvedRoot);
      continue;
    }
    if (SHELLS.has(name)) {
      const c = args.indexOf("-c");
      const reason =
        c >= 0 && args[c + 1]
          ? check(args[c + 1], dir ?? resolvedRoot, resolvedRoot, deadline)
          : null;
      if (reason) return reason;
      continue;
    }
    if (name === "rem-graph") {
      const reason = remGraphReason(args, resolvedRoot);
      if (reason) return reason;
      continue;
    }
    if (name === "git") {
      const { sub, subArgs, gitDir } = parseGitCommand(args, dir, resolvedRoot);
      if (sub === "grep") {
        return "git grep is forbidden in indexed projects. Turn 1: rem-graph search|callers|impact or rem_graph_semantic (locations-only by default); Turn 2: batch rem_graph_node(symbols: [...]). Literal text in a file already located by rem-graph: rg.";
      }
      if (sub === "diff") {
        const next = all[index + 1];
        if (tokens.stdoutSink === "file") continue;
        const consumer = tokens.stdoutSink === 1 && next?.piped ? program(next).name : null;
        const reason = diffReason(subArgs, gitDir ?? dir ?? resolvedRoot, consumer);
        if (reason) return reason;
      }
      if (sub === "ls-files") {
        const paths = subArgs.filter((a) => !a.startsWith("-"));
        if (
          !(paths.length ? paths : ["."]).every((p) =>
            allowedListing(p, gitDir ?? dir, resolvedRoot),
          )
        ) {
          return "Listing indexed directories (ls, git ls-files) is structural search. Use `rem-graph files -p .` or rem_graph_search. ls is allowed for .planning, .claude, .agents, .codex, unindexed paths, and paths outside the repo.";
        }
      }
      continue;
    }
    if (["grep", "egrep", "fgrep"].includes(name)) {
      if (grepAllowedOnPipe(args, tokens.piped, inputFiles)) continue;
      return "grep is forbidden in indexed projects. Turn 1: rem-graph search|callers|impact or rem_graph_semantic (locations-only by default); Turn 2: batch rem_graph_node(symbols: [...]). Literal text in a file already located by rem-graph: rg. (Piped grep on stdin with no file operand or -r is allowed.)";
    }
    if (name === "find") {
      return "find is forbidden in indexed projects. List indexed files with `rem-graph files -p .`; locate code with rem-graph.";
    }
    if (name === "rg") {
      const { targets, text } = rgTargets(args, tokens.piped, inputFiles);
      if (!text && targets.some((p) => searchesSourceTree(p, dir, resolvedRoot))) {
        return "rg over an indexed directory, glob, or the whole repo is structural search. Turn 1: rem-graph search|callers|impact or rem_graph_semantic (locations-only by default); Turn 2: batch rem-graph node <sym1> <sym2> -p . / rem_graph_node(symbols: [...]). File lists: `rem-graph files -p . --filter <dir>`. rg may sweep source only with -F and a literal phrase or upper-case code like MAP-REG-01; otherwise name each file.";
      }
      continue;
    }
    if (name === "ls") {
      const paths = args.filter((a) => !a.startsWith("-"));
      if (
        !(paths.length ? paths : ["."]).every((p) =>
          allowedListing(p, dir ?? resolvedRoot, resolvedRoot),
        )
      ) {
        return "Listing indexed directories (ls, git ls-files) is structural search. Use `rem-graph files -p .` or rem_graph_search. ls is allowed for .planning, .claude, .agents, .codex, unindexed paths, and paths outside the repo.";
      }
      continue;
    }
    const inPlace = args.some((a) => /^-i/.test(a) || a === "--in-place");
    if (DISPLAY.has(name) || ((name === "sed" || name === "awk") && !inPlace)) {
      const readOperands = [...args, ...inputFiles];
      const touchesRepoSource = readOperands.some(
        (a) => SOURCE.test(a) && !isOutsideRepo(a, dir ?? resolvedRoot, resolvedRoot),
      );
      if (touchesRepoSource) {
        return `${name} on a source file is forbidden in indexed projects. Read source with the Read tool (bounded slice) or rem_graph_node.`;
      }
      const consumed = all[index + 1]?.piped || outputFiles.some((f) => f !== "/dev/null");
      if (!consumed && name !== "awk") {
        const reason = checkDisplay(
          name,
          args,
          inputFiles,
          dir ?? resolvedRoot,
          resolvedRoot,
          deadline,
        );
        if (reason) return reason;
      }
    }
  }
  return null;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  let input = {};
  try {
    input = JSON.parse(readFileSync(0, "utf8") || "{}");
  } catch {
    process.exit(0);
  }
  const toolName = String(input.tool_name ?? "");
  const toolInput = input.tool_input ?? {};
  const root = process.env.CLAUDE_PROJECT_DIR || input.cwd || process.cwd();
  const cwd = input.cwd || root;

  let reason = null;
  if (toolName === "Grep") {
    reason = checkGrepTool(toolInput, cwd, root);
  } else if (toolInput.command) {
    reason = check(String(toolInput.command), cwd, root);
  } else {
    reason = checkTool(toolName, toolInput, root);
  }

  if (reason) {
    process.stdout.write(
      JSON.stringify({
        hookSpecificOutput: {
          hookEventName: "PreToolUse",
          permissionDecision: "deny",
          permissionDecisionReason: reason,
        },
      }),
    );
  }
}
