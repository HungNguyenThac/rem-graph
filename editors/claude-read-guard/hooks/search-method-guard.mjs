#!/usr/bin/env node
// PreToolUse(Bash, Grep, rem-graph explore/semantic): applies the strategy of the MCP server's
// `initialize` instructions in initialized projects. Finding and tracing indexed code goes to
// RemGraph first, and the note names the ONE call to make. Claude Code and Codex run the call with
// that note; the Cursor and Antigravity adapters deny it. Literal text, unsupported files, and
// stale or missing results belong to shell.
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, statSync } from "node:fs";
import { isAbsolute, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { canonicalPath, declaresFlows, holdsCode, initializedRoot, isIndexed } from "./project.mjs";
import {
  LARGE_READ_LINES,
  checkDisplay,
  displayCall,
  loadGuarded,
  mcpCall,
  outlineDeadline,
} from "./read.mjs";
import {
  CODE_EXTENSIONS,
  CODE_FILE,
  expandBraces,
  expandHome,
  program,
  quoteGlobs,
  resolveCd,
  segments,
  stripRedirections,
} from "./shell-parse.mjs";

export { expandHome, program, resolveCd, segments, stripRedirections };

const CODE_EXTENSION = new RegExp(`^(?:${CODE_EXTENSIONS})$`, "i");
const DISPLAY = new Set(["cat", "head", "tail", "less", "more", "nl", "bat"]);
const SHELLS = new Set(["bash", "sh", "zsh"]);
// `rg --type` names of files RemGraph does not index as code.
const UNINDEXED_TYPES = new Set(
  "md markdown json yaml toml txt log csv html css sass sql config lock".split(" "),
);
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
const SEARCHERS = new Set(["rg", "grep", "egrep", "fgrep"]);
const BOUNDED_OUTPUT = new Set([
  "--files-with-matches",
  "--files-without-match",
  "--count",
  "--count-matches",
  "--quiet",
]);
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
  if (rel && !isIndexed(rel, root)) return true;
  return isDirectory(target) && !holdsCode(rel, root);
}

// A file name or glob whose extension no RemGraph parser reads.
function globIsUnindexed(glob) {
  const extensions = /\.\{?([\w,]+)\}?$/.exec(glob)?.[1].split(",");
  return Boolean(extensions) && !extensions.some((ext) => CODE_EXTENSION.test(ext));
}

// The same for a glob matched against whole names: `Makefile` or `migrations` spelled in full, and
// dotfiles (`.env*`), are no source file either.
function nameIsUnindexed(glob) {
  const base = glob.split("/").pop();
  return (
    globIsUnindexed(glob) || /^[\w-]+$/.test(base) || (/^\.\w/.test(base) && !CODE_FILE.test(base))
  );
}

// Free text or an upper-case code (`MAP-REG-01`): never a symbol, field or file name.
const LITERAL_TEXT = /\s|^[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)+$/;

function parseSearch(name, args) {
  const rg = name === "rg";
  const shortValue = rg ? RG_SHORT_VALUE : GREP_SHORT_VALUE;
  const longValue = rg ? RG_LONG_VALUE : GREP_LONG_VALUE;
  const search = {
    patterns: [],
    paths: [],
    globs: [],
    types: [],
    fixed: name === "fgrep",
    listing: false,
    bounded: false,
    recursive: rg,
    inverted: false,
    help: false,
  };
  let hasPattern = false;
  let literal = false;

  const take = (flag, value = "") => {
    if (["-g", "--glob", "--iglob", "--include"].includes(flag)) {
      if (!value.startsWith("!")) search.globs.push(value);
    } else if (rg && (flag === "-t" || flag === "--type")) {
      search.types.push(value);
    } else if (flag === "-e" || flag === "--regexp") {
      hasPattern = true;
      search.patterns.push(value);
    } else if (flag === "-f" || flag === "--file") {
      hasPattern = true;
    } else if ((flag === "-d" || flag === "--directories") && value === "recurse") {
      search.recursive = true;
    }
  };

  for (let i = 0; i < args.length; i += 1) {
    const a = args[i];
    if (!literal && a === "--") {
      literal = true;
    } else if (!literal && a.startsWith("--")) {
      const [flag, inline] = a.split(/=(.*)/s);
      if (["--help", "--version", "--type-list"].includes(flag)) search.help = true;
      else if (flag === "--files") search.listing = true;
      else if (flag === "--fixed-strings") search.fixed = true;
      else if (flag === "--invert-match") search.inverted = true;
      else if (/^--(?:dereference-)?recursive$/.test(flag)) search.recursive = true;
      else if (BOUNDED_OUTPUT.has(flag)) search.bounded = true;
      else if (longValue.has(flag)) take(flag, inline ?? args[++i]);
    } else if (!literal && /^-./.test(a)) {
      for (let j = 1; j < a.length; j += 1) {
        if (a[j] === "F") search.fixed = true;
        else if (a[j] === "v") search.inverted = true;
        else if (!rg && /[rR]/.test(a[j])) search.recursive = true;
        else if (/[lcq]/.test(a[j])) search.bounded = true;
        if (!shortValue.has(a[j])) continue;
        take(`-${a[j]}`, a.slice(j + 1) || args[++i]);
        break;
      }
    } else if (!hasPattern && !search.listing) {
      hasPattern = true;
      search.patterns.push(a);
    } else if (a !== "-") {
      search.paths.push(...expandBraces(a));
    }
  }
  return search;
}

const MAX_LITERAL_LINES = 80;

// Whether the next command in the pipeline keeps the output to a few lines.
function keepsFewLines(next) {
  if (!next?.piped) return false;
  const { name, args } = program(next);
  if (name === "wc") return true;
  if (name !== "head" && name !== "tail") return false;
  let count = "10";
  for (let i = 0; i < args.length; i += 1) {
    // Bytes do not bound lines, and `+N` prints everything from line N.
    if (/^(?:--bytes|-[a-z]*c|\+)/.test(args[i])) return false;
    const lines = /^(?:--lines(?:=|$)|-[qvz]*n|-(?=\d))(.*)$/.exec(args[i]);
    if (lines) count = lines[1] || (args[++i] ?? "");
  }
  // `head -n -5` prints all but five lines; `tail -n -5` prints five.
  const shown = name === "tail" ? count.replace(/^-/, "") : count;
  return /^\d+$/.test(shown) && Number(shown) <= MAX_LITERAL_LINES;
}

const GLOB = /[*?[{]/;

// `src/pay` for `src/pay/*.ts`: the part of a glob that names a directory.
const globDirectory = (glob) =>
  glob
    .slice(0, glob.search(GLOB))
    .replace(/[^/]*$/, "")
    .replace(/\/$/, "");

const isDirectory = (path) =>
  Boolean(path && statSync(path, { throwIfNoEntry: false })?.isDirectory());

// A directory or a glob inside an indexed project means the file to search is not located yet.
function searchesSourceTree(rawPath, cwd, root) {
  const expanded = expandHome(rawPath);
  if (!cwd && !isAbsolute(expanded)) return false;
  const target = resolveFrom(expanded, cwd);
  if (!target) return false;
  const rel = relative(root, target).replaceAll("\\", "/");
  if (rel.startsWith("..") || isAbsolute(rel)) return false;
  if (rel && !isIndexed(rel, root)) return false;
  if (existsSync(target)) return isDirectory(target) && holdsCode(rel, root);
  if (!GLOB.test(expanded) || globIsUnindexed(expanded)) return false;
  return holdsCode(globDirectory(rel), root);
}

const DEFINITION =
  /^(?:class|interface|enum|struct|trait|function|fn|def|func|type|impl|module|const|let|var)$/;
const NOISE =
  /^(?:export|default|async|await|public|private|protected|static|readonly|abstract|return|import|from|new|this|void|get|set|test|tests|spec|src)$/i;
const SYMBOL_SHAPE = /[a-z\d][A-Z]|\w_\w|^[A-Z]{2,}[a-z]/;

// The names and plain words a search pattern looks for, without its regex syntax. `apart`: some
// alternative (`a|b`) holds only plain words, so a name in another one does not cover it.
function searchTerms(patterns) {
  const names = new Set();
  const words = new Map();
  let defines = false;
  let apart = false;
  for (const pattern of patterns.flatMap((p) => p.normalize("NFC").split(/\\?\|/))) {
    let named = false;
    let worded = false;
    const text = pattern
      .replace(/\[(\w)(\w)\]/g, (_, x, y) =>
        x.toLowerCase() === y.toLowerCase() ? y.toLowerCase() : " ",
      )
      .replace(/\[[^\]]*\]|\{\d+(?:,\d*)?\}|\\[bBsSdDwW]/g, " ")
      .replace(/\\(.)/g, "$1");
    // Vietnamese words are syllables, often of two letters ("an toàn").
    const minLength = /[^\0-\x7f]/.test(text) ? 2 : 3;
    for (const token of text.split(/[^\p{L}\p{M}\p{N}_$]+/u)) {
      if (DEFINITION.test(token)) defines = true;
      else if (token.length < minLength || /^\d/.test(token) || NOISE.test(token)) continue;
      else if (SYMBOL_SHAPE.test(token)) {
        names.add(token);
        named = true;
      } else {
        if (!words.has(token.toLowerCase())) words.set(token.toLowerCase(), token);
        worded = true;
      }
    }
    apart ||= worded && !named;
  }
  return { names: [...names], words: [...words.values()], defines, apart };
}

// `initialize` → "Tool selection by intent", applied to what a blocked command was looking for.
function route({ patterns = [], target, listing = false }, root) {
  const { names, words, defines, apart } = searchTerms(patterns);
  const terms = [...names, ...words];
  if (!terms.length) {
    const dir = target && relative(root, target).replaceAll("\\", "/");
    return dir
      ? mcpCall("explore", { query: `${dir}/` })
      : "`rem_graph_search` with a name, or `rem_graph_explore` with a directory";
  }
  // Words around one known name (`await createPayment(order`) only describe its use.
  if (terms.length === 1 || (names.length === 1 && !apart)) {
    const search = mcpCall("search", { query: terms[0] });
    if (!names.length || defines || listing) return search;
    return `${mcpCall("callers", { symbol: names[0] })} for who uses it, or ${search} for where it is`;
  }
  if (names.length === 1) return mcpCall("explore", { query: terms.slice(0, 4).join(" ") });
  if (names.length) {
    const longest = [...names].sort((x, y) => y.length - x.length).slice(0, 4);
    return mcpCall("explore", { query: names.filter((n) => longest.includes(n)).join(" ") });
  }
  const query = terms.slice(0, 6).join(" ");
  const semantic = mcpCall("semantic", { query });
  return declaresFlows(root)
    ? `${mcpCall("flow", { query, detail: "outline" })}; no clear match: ${semantic}`
    : semantic;
}

const blocked = (what, call) =>
  `${what} indexed code: use RemGraph before shell, with this ONE call: ${call}. ${
    what === "Listing"
      ? "File names only: `rem-graph files -p . --filter <dir>`."
      : 'Literal text, or RemGraph missed it: `rg -F -l -- "<text>" <dir>`. A located file: `rg` on that file.'
  }`;

function searchReason(name, args, { piped, inputFiles, next }, dir, root) {
  const search = parseSearch(name, args);
  if (search.help) return null;
  const { globs, types } = search;
  if (
    (globs.length || types.length) &&
    globs.every(nameIsUnindexed) &&
    types.every((type) => UNINDEXED_TYPES.has(type))
  ) {
    return null;
  }
  const { listing } = search;
  let { patterns, paths } = search;
  if (!paths.length) {
    if (!listing && (piped || inputFiles.length || !search.recursive)) return null;
    paths = ["."];
  }
  const tree = paths.find((p) => searchesSourceTree(p, dir, root));
  if (tree === undefined) return null;
  if (listing) {
    const filter = next?.piped ? program(next) : null;
    if (filter && SEARCHERS.has(filter.name)) {
      const { patterns: wanted, inverted } = parseSearch(filter.name, filter.args);
      const files = inverted
        ? []
        : wanted
            .flatMap((p) => p.split("|"))
            .filter((p) => !globIsUnindexed(p.replace(/\\/g, "").replace(/[$)]+$/, "")));
      // Only guidance, config or data files are wanted: RemGraph does not list those.
      if (!inverted && wanted.length && !files.length) return null;
      patterns = files.map((p) => p.replace(/\\?\.\w+\$?\)*$/, ""));
    } else {
      patterns = globs;
    }
  } else if (
    search.fixed &&
    patterns.length &&
    (patterns.every((p) => LITERAL_TEXT.test(p)) || search.bounded || keepsFewLines(next))
  ) {
    return null;
  }
  const target = resolveFrom(tree, dir);
  const call = route({ patterns, target: isDirectory(target) ? target : null, listing }, root);
  return blocked(listing ? "Listing" : "Searching", call);
}

// `find` for names RemGraph does not index, or outside indexed paths, has no RemGraph equivalent.
function findReason(args, dir, root) {
  const firstTest = args.findIndex((a) => /^[-(!]/.test(a));
  const starts = firstTest < 0 ? args : args.slice(0, firstTest);
  // What `find` leaves out (`-not -path x`, `-path x -prune`) is not what it looks for.
  const wanted = args.filter(
    (_, i) =>
      /^-i?(?:name|path|wholename)$/.test(args[i - 1] ?? "") &&
      !/^(?:!|-not)$/.test(args[i - 2] ?? "") &&
      args[i + 1] !== "-prune",
  );
  const unindexed = (value) =>
    /^-i?name$/.test(args[args.indexOf(value) - 1])
      ? nameIsUnindexed(value)
      : globIsUnindexed(value);
  if (wanted.length && wanted.every(unindexed)) return null;
  const tree = (starts.length ? starts : ["."]).find((p) => !allowedListing(p, dir, root));
  if (tree === undefined) return null;
  const patterns = wanted.map((p) => p.replace(/\.\w+$/, ""));
  return blocked(
    "Listing",
    route({ patterns, target: resolveFrom(tree, dir), listing: true }, root),
  );
}

function listReason(args, dir, root) {
  const flags = args.filter((a) => a.startsWith("-"));
  if (flags.some((a) => a === "--directory" || /^-[A-Za-z]*d/.test(a))) return null;
  const recursive = flags.some((a) => a === "--recursive" || /^-[A-Za-z]*R/.test(a));
  const paths = args.filter((a) => !a.startsWith("-")).flatMap(expandBraces);
  const tree = (paths.length ? paths : ["."]).find((p) => {
    const target = resolveFrom(p, dir);
    // A named file is metadata, and no listed tool covers the top level of the project.
    if (!isDirectory(target) || (target === root && !recursive)) return false;
    return !allowedListing(p, dir, root);
  });
  return tree === undefined
    ? null
    : blocked("Listing", route({ target: resolveFrom(tree, dir) }, root));
}

// Flags that may share a cluster with the in-place one (`sed -Ei`, `perl -0pi`).
const IN_PLACE = {
  sed: /^(?:-[Enrsuz]*[iI]|--in-place(?:=|$))/,
  perl: /^-[acFlnpsuwW\d]*i/,
  ruby: /^-[alnpswW\d]*i/,
};

function editsInPlace({ name, args }) {
  if (name === "awk" || name === "gawk")
    return args.some((a, i) => a === "-i" && args[i + 1] === "inplace");
  return Object.hasOwn(IN_PLACE, name) && args.some((a) => IN_PLACE[name].test(a));
}

// A command that may change indexed source: the index is stale for whatever runs after it.
function editsSource(segment, piped, dir, root) {
  const { name, args, outputFiles } = segment;
  if (name === "apply_patch" || name === "patch") return true;
  if (name === "git") {
    const { sub, subArgs } = parseGitCommand(args, dir, root);
    return sub === "apply" && !subArgs.some((a) => /^--(?:check|stat|numstat|summary)$/.test(a));
  }
  const inPlace = editsInPlace(segment);
  // The files come from `xargs` or a variable, so they are not known here.
  if (inPlace && (piped || args.some((a) => a.startsWith("$")))) return true;
  return [...outputFiles, ...(inPlace || name === "tee" ? args : [])].some((file) => {
    if (!CODE_FILE.test(file)) return false;
    const target = resolveFrom(file, dir);
    const rel = target && relative(root, target).replaceAll("\\", "/");
    return Boolean(rel) && !rel.startsWith("..") && !isAbsolute(rel) && isIndexed(rel, root);
  });
}

const REM_GRAPH_VALUE_FLAGS = new Set(["-p", "--path", "--max-files", "--max-chars"]);
const LINE_SELECTOR = /(?::\d+(?:-\d+)?|#L\d+(?:-L?\d+)?)$/i;
const NODE_ID_PREFIX = /^[a-z_]+:/i;
const EXTRA_SINGLE_FILE_EXT =
  /\.(?:md|mdx|mdc|markdown|jsonc?|ya?ml|toml|txt|log|csv|html|s?css|sh|bash|zsh|graphql|gql|proto|xml|env|lock|sql|prisma)$/i;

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
  return !CODE_FILE.test(clean) && !EXTRA_SINGLE_FILE_EXT.test(clean);
}

export function exploreReason(query, root) {
  const words = String(query ?? "")
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (words.length === 1 && !isExploreDirToken(words[0], root)) {
    const [name] = words;
    const body = CODE_FILE.test(name) ? { file: name } : { symbols: [name] };
    return `explore maps an area or a path; "${name}" alone is a known target. Use ONE call: ${mcpCall("node", body)} to read it, or ${mcpCall("callers", { symbol: name })} for who uses it.`;
  }
  const names = words.filter((w) => SYMBOL_SHAPE.test(w) || CODE_FILE.test(w));
  if (words.length > 4 && names.length === words.length) {
    return `explore takes a directory, 2–4 names alone, or one question. Read these ${words.length} names in one batch: ${mcpCall("node", { symbols: words.slice(0, 10) })}.`;
  }
  return null;
}

export function semanticReason(maxSnippetLines) {
  if (maxSnippetLines === undefined || Number(maxSnippetLines ?? NaN) === 0) return null;
  return `semantic locates code: omit maxSnippetLines (CLI: --max-snippet-lines), then follow the names it returns with one ${mcpCall("node", { symbols: ["<file>#<symbol>"] })} batch.`;
}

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
  if (toolInput.glob && nameIsUnindexed(String(toolInput.glob))) return null;
  if (toolInput.type && UNINDEXED_TYPES.has(String(toolInput.type))) return null;
  const pattern = String(toolInput.pattern ?? toolInput.Query ?? "");
  if (!pattern || LITERAL_TEXT.test(pattern)) return null;
  const searchPath = String(toolInput.path ?? toolInput.SearchPath ?? ".");
  const dir = cwd ? canonicalPath(cwd) : resolvedRoot;
  if (!searchesSourceTree(searchPath, dir, resolvedRoot)) return null;
  return blocked("Searching", route({ patterns: [pattern] }, resolvedRoot));
}

function remGraphReason([command, ...args], root) {
  if (args.includes("--help") || args.includes("-h")) return null;
  if (command === "semantic") {
    const flag = "--max-snippet-lines";
    const at = args.findLastIndex((a) => a === flag || a.startsWith(`${flag}=`));
    return at < 0 ? null : semanticReason(args[at].split("=")[1] ?? args[at + 1]);
  }
  if (command !== "explore") return null;
  for (let i = 0; i < args.length; i += 1) {
    if (REM_GRAPH_VALUE_FLAGS.has(args[i])) i += 1;
    else if (!/^-|^\$/.test(args[i])) return exploreReason(args[i], root);
  }
  return null;
}

// Reading indexed source through a display command; Markdown follows the Read rule.
function displayReason({ name, args, inputFiles, outputFiles }, next, dir, root, deadline) {
  if (outputFiles.some((f) => f !== "/dev/null")) return null;
  const consumer = next?.piped ? program(next).name : null;
  // `sed … file | rg x` prints what `rg x file` would.
  if (SEARCHERS.has(consumer) || consumer === "wc") return null;
  const operands = [...args, ...inputFiles].flatMap(expandBraces);
  const sources = operands
    .filter((a) => CODE_FILE.test(a))
    .map((a) => loadGuarded(a, dir, root))
    .filter((file) => file && isIndexed(file.relPath, root));
  // The shell expands `src/*.ts` after this check, to any number of files.
  // A `sed` or `awk` script can look like a glob, so those need a source extension.
  const glob = operands.find(
    (a) =>
      /[*?[]/.test(a) &&
      (CODE_FILE.test(a) || (DISPLAY.has(name) && a.includes("/"))) &&
      searchesSourceTree(a, dir, root),
  );
  if (!sources.length && !glob) {
    if (consumer || name === "awk") return null;
    return checkDisplay(name, args, inputFiles, dir, root, deadline);
  }
  let call;
  if (glob) {
    const target = resolveFrom(globDirectory(expandHome(glob)) || ".", dir);
    call = route({ target }, root);
  } else if (sources.length === 1) {
    call = displayCall(name, args, sources[0]);
  } else {
    call = mcpCall("node", { symbols: sources.slice(0, 10).map((f) => `${f.relPath}#<symbol>`) });
  }
  return `${name} on indexed source: read it through RemGraph, with this ONE call: ${call}. Files edited since the last sync: the Read tool, or \`rg\` on that file.`;
}

function segmentReason(tokens, next, { dir, root, edited, deadline }) {
  const segment = program(tokens);
  const { name, args, inputFiles } = segment;
  const base = dir ?? root;
  if (SHELLS.has(name)) {
    const c = args.findIndex((a) => /^-[a-z]*c$/.test(a));
    return c >= 0 && args[c + 1] ? check(args[c + 1], base, root, deadline) : null;
  }
  if (name === "rem-graph") return remGraphReason(args, root);
  const git = name === "git" ? parseGitCommand(args, dir, root) : null;
  if (git?.sub === "diff") {
    if (tokens.stdoutSink === "file") return null;
    const consumer = tokens.stdoutSink === 1 && next?.piped ? program(next).name : null;
    return diffReason(git.subArgs, git.gitDir ?? base, consumer);
  }
  // Right after an edit the index is stale, so shell is the way to check the result.
  if (edited) return null;
  const context = { piped: tokens.piped, inputFiles, next };
  if (git?.sub === "grep") {
    return searchReason("grep", ["-r", ...git.subArgs], context, git.gitDir ?? dir, root);
  }
  if (git?.sub === "ls-files") return listReason(["-R", ...git.subArgs], git.gitDir ?? dir, root);
  if (SEARCHERS.has(name)) return searchReason(name, args, context, dir, root);
  if (name === "find") return findReason(args, dir, root);
  if (name === "ls") return listReason(args, base, root);
  if (DISPLAY.has(name) || name === "sed" || name === "awk") {
    return displayReason(segment, next, base, root, deadline);
  }
  return null;
}

// True only where the call is denied; an advised call runs whole.
const NOTHING_RAN = " Nothing in this command ran: resend the rest without it.";

export function check(command, cwd, root, deadline = outlineDeadline()) {
  const resolvedRoot = initializedRoot(cwd, root);
  if (!resolvedRoot) return null;
  let dir = cwd ? canonicalPath(cwd) : resolvedRoot;
  let edited = false;
  const all = segments(command);
  for (const [index, tokens] of all.entries()) {
    const segment = program(tokens);
    if (segment.name === "cd") {
      dir = resolveCd(segment.args, dir, resolvedRoot);
      continue;
    }
    if (editsSource(segment, tokens.piped, dir, resolvedRoot)) {
      edited = true;
      continue;
    }
    if (editsInPlace(segment)) continue;
    const reason = segmentReason(tokens, all[index + 1], {
      dir,
      root: resolvedRoot,
      edited,
      deadline,
    });
    if (!reason) continue;
    const bundled = all.some((t, i) => i !== index && !t.piped && program(t).name !== "cd");
    return bundled ? `${reason}${NOTHING_RAN}` : reason;
  }
  return null;
}

const PAGERS = new Set(["cat", "less", "more", "nl", "bat"]);
const quote = (text) => `'${text.replaceAll("'", `'\\''`)}'`;

// Printing a whole large file floods the context; its symbol map answers the same question and
// every body stays one call away. The only shell command rewritten: a search or a slice returns
// something RemGraph would not reproduce, so it runs as written.
export function mapDisplay(command, cwd, root) {
  const resolvedRoot = initializedRoot(cwd, root);
  const all = segments(command);
  if (!resolvedRoot || all.length !== 1) return null;
  const { name, args, inputFiles, outputFiles } = program(all[0]);
  const operands = args.filter((a) => !a.startsWith("-"));
  if (!PAGERS.has(name) || inputFiles.length || outputFiles.length || operands.length !== 1) {
    return null;
  }
  const file = loadGuarded(operands[0], cwd ?? resolvedRoot, root);
  if (!file || file.lines.length <= LARGE_READ_LINES || !isIndexed(file.relPath, resolvedRoot)) {
    return null;
  }
  // Without the binary on PATH the rewrite would replace output with "command not found".
  if (spawnSync("rem-graph", ["--version"], { stdio: "ignore", timeout: 1000 }).status !== 0) {
    return null;
  }
  return {
    file: file.relPath,
    command: `rem-graph node ${quote(file.relPath)} --symbols-only -p ${quote(file.root)}`,
  };
}

// Codex accepts a new input only with an "allow" decision, which would approve any command.
const CODEX = import.meta.url.includes("/.codex/");

// Claude Code and Codex: the call runs, with the RemGraph route beside its result.
export function advise(toolName, toolInput, cwd, root) {
  let reason = null;
  if (toolName === "Grep") reason = checkGrepTool(toolInput, cwd, root);
  else if (toolInput.command) reason = check(String(toolInput.command), cwd, root);
  else reason = checkTool(toolName, toolInput, root);
  const globs =
    !CODEX && toolInput.command && initializedRoot(cwd, root)
      ? quoteGlobs(String(toolInput.command))
      : null;
  if (!reason && !globs) return null;

  let updatedInput;
  // Set only for an input rewritten into a read through RemGraph.
  let permissionDecision;
  const notes = [];
  let next = reason && `For the next lookup: ${reason.replace(NOTHING_RAN, "")}`;
  if (toolName.endsWith("rem_graph_semantic")) {
    const { maxSnippetLines: _, ...rest } = toolInput;
    updatedInput = rest;
    permissionDecision = "allow";
    notes.push("This call runs without maxSnippetLines");
  } else if (toolInput.command) {
    const mapped = reason && mapDisplay(String(toolInput.command), cwd, root);
    if (mapped) {
      updatedInput = { ...toolInput, command: mapped.command };
      permissionDecision = "allow";
      notes.push(`The file is large, so this runs instead: \`${mapped.command}\``);
      const bodies = mcpCall("node", { symbols: [`${mapped.file}#<symbol>`] });
      next = `Read the bodies you need in one batch: ${bodies}.`;
    } else if (globs) {
      // No decision: the repaired command goes through the usual permission check.
      updatedInput = { ...toolInput, command: globs.command };
      const words = globs.words.map((w) => `'${w}'`).join(", ");
      notes.push(`Quoted ${words} so zsh passes it on instead of expanding it`);
    }
  }
  if (!notes.length) notes.push("This call runs unchanged");
  return {
    hookSpecificOutput: {
      hookEventName: "PreToolUse",
      ...(permissionDecision && { permissionDecision }),
      ...(updatedInput && { updatedInput }),
      additionalContext: `RemGraph note, not an error. ${notes.join(". ")}.${next ? ` ${next}` : ""}`,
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
  const root = process.env.CLAUDE_PROJECT_DIR || input.cwd || process.cwd();
  const out = advise(
    String(input.tool_name ?? ""),
    input.tool_input ?? {},
    input.cwd || root,
    root,
  );
  if (out) process.stdout.write(JSON.stringify(out));
}
