// Shared POSIX/bash command splitter and operand helpers for PreToolUse hooks.
// Pure functions, zero top-level side effects so multiple hooks import it safely.
import { homedir } from "node:os";
import { isAbsolute, resolve } from "node:path";

// Code a rem-graph index can parse (`builtin_language_for_ext`, minus data formats); the hooks must
// agree on what counts as source.
export const CODE_EXTENSIONS =
  "[cm]?[jt]sx?|xsjs|xsjslib|ets|pyw?|go|rs|java|c|h|cc|cpp|cxx|hpp|hxx|metal|cuh?|cs|php|module|install|theme|inc|rb|rake|swift|kts?|dart|vue|svelte|liquid|pas|dpr|dpk|lpr|scala|sc|luau?|gd|mm?|r|sol|nix|tf|tfvars|tofu|erl|hrl|cfc|cfm|cfs|twig";
export const CODE_FILE = new RegExp(`\\.(?:${CODE_EXTENSIONS})$`, "i");

// Inside double quotes a backslash escapes only these; before anything else (`\b`, `\.`) it stays.
const escapes = (command, i, quote) =>
  quote === '"' &&
  command[i] === "\\" &&
  i + 1 < command.length &&
  '$`"\\\n'.includes(command[i + 1]);

const WRAPPERS = new Set(["sudo", "time", "nice", "command", "nohup", "xargs", "exec"]);
const SHELL_PREFIX_KEYWORDS = new Set([
  "do",
  "then",
  "else",
  "elif",
  "if",
  "until",
  "while",
  "!",
  "{",
]);
const TIMEOUT_VALUE_FLAGS = new Set(["-k", "--kill-after", "-s", "--signal"]);
const XARGS_VALUE_FLAGS = new Set([
  "-I",
  "-J",
  "-L",
  "-n",
  "-P",
  "-s",
  "-d",
  "-E",
  "--replace",
  "--max-lines",
  "--max-args",
  "--max-procs",
  "--max-chars",
  "--delimiter",
  "--eof",
]);
const NODE_VALUE_FLAGS = new Set([
  "-r",
  "--require",
  "--import",
  "--loader",
  "--experimental-loader",
  "--env-file",
  "--env-file-if-exists",
  "-C",
  "--conditions",
  "--inspect-port",
  "--max-old-space-size",
  "--title",
  "--redirect-warnings",
]);

/**
 * Expand `~`, `~/...`, `$HOME`, `${HOME}` at the start of a path token.
 * Unknown variables (e.g. `$SCRATCH`) are left untouched.
 */
export function expandHome(value, home = process.env.HOME || homedir()) {
  if (!value || !home) return value;
  if (value === "~" || value === "$HOME" || value === "${HOME}") return home;
  if (value.startsWith("~/")) return `${home}${value.slice(1)}`;
  if (value.startsWith("$HOME/")) return `${home}${value.slice(5)}`;
  if (value.startsWith("${HOME}/")) return `${home}${value.slice(7)}`;
  return value;
}

/**
 * Resolve a `cd` target relative to `dir`/`root`.
 * Returns `null` when the destination depends on an unknown shell variable or `-`.
 */
export function resolveCd(args, dir, root) {
  let to = null;
  let literal = false;
  for (const a of args) {
    if (!literal && a === "--") {
      literal = true;
      continue;
    }
    if (!literal && a !== "-" && a.startsWith("-")) continue;
    to = a;
    break;
  }
  if (!to) return expandHome("~");
  const expanded = expandHome(to);
  if (/\$|^-$/.test(expanded) || (!dir && !isAbsolute(expanded))) return null;
  return resolve(dir ?? root, expanded);
}

/**
 * Extract the target script path and trailing arguments from a `node` invocation.
 * Returns `null` for inline eval/print (`-e`/`--eval`/`-p`/`--print`) or REPL calls.
 */
export function extractNodeScript(args) {
  let i = 0;
  while (i < args.length) {
    const a = args[i];
    if (a === "--") {
      i += 1;
      break;
    }
    if (!a.startsWith("-") || a === "-") break;
    const [flag, inline] = a.split(/=(.*)/s);
    if (flag === "-e" || flag === "--eval" || flag === "-p" || flag === "--print") {
      return null;
    }
    if (NODE_VALUE_FLAGS.has(flag)) {
      i += inline === undefined ? 2 : 1;
      continue;
    }
    i += 1;
  }
  const script = args[i];
  if (!script || script === "-") return null;
  return { script, rest: args.slice(i + 1) };
}

function parseHeredocHeader(command, start) {
  let i = start;
  let stripTabs = false;
  if (command[i] === "-") {
    stripTabs = true;
    i += 1;
  }
  while (i < command.length && (command[i] === " " || command[i] === "\t")) i += 1;
  let delim = "";
  let quote = null;
  while (i < command.length) {
    const ch = command[i];
    if (quote) {
      if (ch === quote) quote = null;
      else if (escapes(command, i, quote)) delim += command[++i];
      else delim += ch;
      i += 1;
      continue;
    }
    if (ch === "\\" && i + 1 < command.length) {
      delim += command[++i];
      i += 1;
    } else if (ch === "'" || ch === '"') {
      quote = ch;
      i += 1;
    } else if (/[\s|;&<>()]/.test(ch)) {
      break;
    } else {
      delim += ch;
      i += 1;
    }
  }
  if (!delim) return null;
  return { delim, stripTabs, nextIndex: i };
}

/**
 * Split a shell command string into executable segments.
 */
export function segments(command) {
  const out = [];
  const pendingHeredocs = [];
  let tokens = [];
  let inputFiles = [];
  let outputFiles = [];
  const sinks = new Map();
  const sink = (fd) => sinks.get(fd) ?? fd;
  let redirectFd = 1;
  let token = "";
  let quote = null;
  let started = false;
  let tokenQuoted = false;
  let tokenStart = 0;
  let bare = new Map();
  let pendingRedir = null;
  let piped = false;

  const endToken = () => {
    if (started) {
      if (pendingRedir === "input") {
        inputFiles.push(token);
        pendingRedir = null;
      } else if (pendingRedir === "dup" && /^(?:\d+-?|-)$/.test(token)) {
        sinks.set(redirectFd, token === "-" ? "file" : sink(parseInt(token, 10)));
        if (/^\d+-$/.test(token)) sinks.set(parseInt(token, 10), "file");
        pendingRedir = null;
      } else if (pendingRedir === "output" || pendingRedir === "dup") {
        outputFiles.push(token);
        const fdPath = /^\/(?:dev\/fd|proc\/self\/fd)\/(\d+)$/.exec(token);
        const destination = fdPath
          ? sink(Number(fdPath[1]))
          : token === "/dev/stdout"
            ? sink(1)
            : token === "/dev/stderr"
              ? sink(2)
              : token === "/dev/tty"
                ? 2
                : "file";
        sinks.set(redirectFd === "both" ? 1 : redirectFd, destination);
        if (redirectFd === "both" || (pendingRedir === "dup" && redirectFd === 1))
          sinks.set(2, destination);
        pendingRedir = null;
      } else if (pendingRedir === "herestring" || pendingRedir === "fd") {
        pendingRedir = null;
      } else {
        // Where the word sits, when it is spelled in the command exactly as read.
        if (!tokenQuoted && command.startsWith(token, tokenStart)) {
          bare.set(tokens.length, tokenStart);
        }
        tokens.push(token);
      }
    }
    token = "";
    started = false;
    tokenQuoted = false;
  };

  const flushFdOrToken = () => {
    if (started && !tokenQuoted && /^\d+$/.test(token)) {
      const fd = Number(token);
      token = "";
      started = false;
      tokenQuoted = false;
      return fd;
    }
    endToken();
  };

  const endSegment = (backgrounded = false) => {
    endToken();
    pendingRedir = null;
    if (tokens.length) {
      tokens.piped = piped;
      tokens.backgrounded = backgrounded;
      tokens.inputFiles = inputFiles;
      tokens.outputFiles = outputFiles;
      tokens.stdoutSink = sink(1);
      tokens.bare = bare;
      piped = false;
      out.push(tokens);
    }
    tokens = [];
    bare = new Map();
    inputFiles = [];
    outputFiles = [];
    sinks.clear();
  };

  const consumeHeredocBodies = (pos) => {
    let i = pos;
    while (pendingHeredocs.length > 0 && i < command.length) {
      const { delim, stripTabs } = pendingHeredocs.shift();
      while (i < command.length) {
        const nl = command.indexOf("\n", i);
        const lineEnd = nl === -1 ? command.length : nl;
        const rawLine = command.slice(i, lineEnd).replace(/\r$/, "");
        const candidate = stripTabs ? rawLine.replace(/^\t+/, "") : rawLine;
        i = nl === -1 ? command.length : nl + 1;
        if (candidate === delim) break;
      }
    }
    return i;
  };

  for (let i = 0; i < command.length; i += 1) {
    const ch = command[i];
    if (quote) {
      if (ch === quote) quote = null;
      else if (escapes(command, i, quote)) {
        if (command[++i] !== "\n") token += command[i];
      } else token += ch;
      continue;
    }

    if (ch === "\\" && i + 1 < command.length) {
      if (command[i + 1] === "\n") {
        i += 1;
      } else {
        token += command[++i];
        started = true;
        tokenQuoted = true;
      }
      continue;
    }

    if (ch === "'" || ch === '"') {
      quote = ch;
      started = true;
      tokenQuoted = true;
      continue;
    }

    if (ch === "#" && !started) {
      const nl = command.indexOf("\n", i);
      if (nl === -1) break;
      i = nl - 1;
      continue;
    }

    if (ch === "$" && command[i + 1] === "(" && command[i + 2] === "(") {
      let depth = 2;
      token += "$((";
      started = true;
      tokenQuoted = true;
      i += 3;
      while (i < command.length && depth > 0) {
        const c = command[i];
        if (c === "(") depth += 1;
        else if (c === ")") depth -= 1;
        token += c;
        i += 1;
      }
      i -= 1;
      continue;
    }

    if (ch === "<" && command[i + 1] === "<") {
      if (command[i + 2] === "<") {
        flushFdOrToken();
        pendingRedir = "herestring";
        i += 2;
        continue;
      }
      const hd = parseHeredocHeader(command, i + 2);
      if (hd) {
        flushFdOrToken();
        pendingHeredocs.push({ delim: hd.delim, stripTabs: hd.stripTabs });
        i = hd.nextIndex - 1;
        continue;
      }
    }

    if (ch === "&" && command[i + 1] === ">") {
      endToken();
      i += command[i + 2] === ">" ? 2 : 1;
      redirectFd = "both";
      pendingRedir = "output";
      continue;
    }

    if (ch === ">" || ch === "<") {
      redirectFd = flushFdOrToken() ?? (ch === ">" ? 1 : 0);
      if (command[i + 1] === "&") {
        i += 1;
        pendingRedir = ch === ">" ? "dup" : "fd";
        continue;
      }
      if (ch === ">") {
        if (command[i + 1] === ">" || command[i + 1] === "|") i += 1;
        pendingRedir = "output";
      } else {
        if (command[i + 1] === ">") i += 1;
        pendingRedir = "input";
      }
      continue;
    }

    if (ch === "\n") {
      endSegment(false);
      if (pendingHeredocs.length > 0) {
        i = consumeHeredocBodies(i + 1) - 1;
      }
      continue;
    }

    if (/\s/.test(ch)) {
      endToken();
      continue;
    }

    if (ch === "|") {
      if (command[i + 1] === "|") {
        endSegment(false);
        piped = false;
        i += 1;
      } else if (command[i + 1] === "&") {
        endSegment(false);
        piped = true;
        i += 1;
      } else {
        endSegment(false);
        piped = true;
      }
      continue;
    }

    if (ch === "&") {
      if (command[i + 1] === "&") {
        endSegment(false);
        piped = false;
        i += 1;
      } else {
        const beforeCount = out.length;
        endSegment(true);
        if (out.length === beforeCount && out.length > 0) {
          out[out.length - 1].backgrounded = true;
        }
        piped = false;
      }
      continue;
    }

    if (";()".includes(ch)) {
      endSegment(false);
      piped = false;
      continue;
    }

    if (ch === "$" && command[i + 1] === "(") {
      endSegment(false);
      piped = false;
      i += 1;
      continue;
    }

    if (ch === "`") {
      endSegment(false);
      piped = false;
      continue;
    }

    if (!token) tokenStart = i;
    token += ch;
    started = true;
  }

  endSegment(false);
  return out;
}

export function program(tokens) {
  let i = 0;
  const envVars = {};

  const recordEnv = (t) => {
    const eq = t.indexOf("=");
    envVars[t.slice(0, eq)] = t.slice(eq + 1);
  };

  while (i < tokens.length) {
    const t = tokens[i];
    if (SHELL_PREFIX_KEYWORDS.has(t)) {
      i += 1;
      continue;
    }
    if (/^[A-Za-z_][A-Za-z0-9_]*=/.test(t)) {
      recordEnv(t);
      i += 1;
      continue;
    }
    const base = t.split("/").pop();
    if (base === "env") {
      i += 1;
      while (i < tokens.length) {
        const a = tokens[i];
        if (a === "--") {
          i += 1;
          break;
        }
        if (/^[A-Za-z_][A-Za-z0-9_]*=/.test(a)) {
          recordEnv(a);
          i += 1;
        } else if (a === "-u" || a === "--unset" || a === "-C" || a === "--chdir") {
          i += 2;
        } else if (a.startsWith("-")) {
          i += 1;
        } else {
          break;
        }
      }
      continue;
    }
    if (base === "timeout") {
      i += 1;
      while (i < tokens.length && tokens[i].startsWith("-")) {
        const flag = tokens[i];
        if (flag === "--") {
          i += 1;
          break;
        }
        if (TIMEOUT_VALUE_FLAGS.has(flag)) i += 2;
        else i += 1;
      }
      if (i < tokens.length && /^\d+(?:\.\d+)?[smhd]?$/.test(tokens[i])) i += 1;
      continue;
    }
    if (WRAPPERS.has(base)) {
      i += 1;
      while (i < tokens.length && tokens[i].startsWith("-")) {
        const flag = tokens[i];
        if (flag === "--") {
          i += 1;
          break;
        }
        if (base === "xargs" && XARGS_VALUE_FLAGS.has(flag)) {
          i += 2;
        } else if (base === "nice" && flag === "-n") {
          i += 2;
        } else if (base === "sudo" && ["-u", "-g", "-C", "-p"].includes(flag)) {
          i += 2;
        } else {
          i += 1;
        }
      }
      continue;
    }
    break;
  }

  const rawName = tokens[i] ?? "";
  return {
    name: rawName.split("/").pop(),
    rawName,
    args: tokens.slice(i + 1),
    envVars,
    inputFiles: tokens.inputFiles ?? [],
    outputFiles: tokens.outputFiles ?? [],
  };
}

export function stripRedirections(rawArgs) {
  const args = [];
  const inputFiles = [];
  const outputFiles = [];

  for (let i = 0; i < rawArgs.length; i += 1) {
    const a = rawArgs[i];
    if (/^\d*[<>]&(?:\d+|-)$/.test(a)) continue;
    if (a === "<<<") {
      i += 1;
      continue;
    }
    if (a.startsWith("<<<")) continue;
    const outMatch = /^(?:&|\d*)(?:>>?|>\||&>>?)(.*)$/s.exec(a);
    if (outMatch) {
      const target = outMatch[1] || rawArgs[++i];
      if (target) outputFiles.push(target);
      continue;
    }
    const inMatch = /^\d*<>?(.*)$/s.exec(a);
    if (inMatch) {
      const target = inMatch[1] || rawArgs[++i];
      if (target) inputFiles.push(target);
      continue;
    }
    args.push(a);
  }

  return { args, inputFiles, outputFiles };
}

// `a/{b,c}.ts` names two files.
export function expandBraces(path) {
  const match = /^(.*?)\{([^{}]*,[^{}]*)\}(.*)$/s.exec(path);
  if (!match) return [path];
  const [, before, choices, after] = match;
  return choices.split(",").flatMap((choice) => expandBraces(before + choice + after));
}

// Flags whose separate value is a pattern, by program.
const PATTERN_FLAGS = {
  find: /^-i?(?:name|path|wholename)$/,
  grep: /^--(?:include|exclude|exclude-dir)$/,
  rg: /^(?:-g|--i?glob)$/,
};

// zsh aborts a command when an unquoted glob matches no file, as `--include=*.ts` never does;
// bash passes it through. Quoting such a pattern gives the command what was meant in either shell.
// Returns the repaired command and the quoted words, or null when there is nothing to repair.
export function quoteGlobs(command) {
  const spans = [];
  for (const tokens of segments(command)) {
    const { name } = program(tokens);
    for (const [index, start] of tokens.bare) {
      const word = tokens[index];
      const end = start + word.length;
      // An expansion means something unquoted, and a word that runs on is not whole.
      if (/[$`]/.test(word) || !/^(?:$|[\s;|&<>()])/.test(command.slice(end))) continue;
      const skip = /^--[A-Za-z][\w-]*=/.exec(word)?.[0].length ?? 0;
      if (!skip && !PATTERN_FLAGS[name]?.test(tokens[index - 1])) continue;
      const patterns = expandBraces(word.slice(skip));
      // Only a `--flag=` word can repeat for each brace choice; other braces stay as written.
      if ((!skip && patterns.length > 1) || patterns.some((x) => /[{}]/.test(x))) continue;
      if (!/[*?[]/.test(word.slice(skip))) continue;
      const flag = word.slice(0, skip);
      const quoted = patterns.map((x) => `${flag}'${x}'`).join(" ");
      spans.push({ start, end, quoted, word: word.slice(skip) });
    }
  }
  if (!spans.length) return null;
  let repaired = command;
  const words = [];
  // Right to left, so the earlier offsets stay valid.
  for (const { start, end, quoted, word } of spans.sort((x, y) => y.start - x.start)) {
    words.unshift(word);
    repaired = `${repaired.slice(0, start)}${quoted}${repaired.slice(end)}`;
  }
  return { command: repaired, words };
}
