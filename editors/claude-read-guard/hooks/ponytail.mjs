#!/usr/bin/env node
// Self-contained Ponytail mode hook for Claude Code, Antigravity, and Codex.
// Adapted from DietrichGebert/ponytail (MIT License, Copyright (c) 2026 DietrichGebert).
//
// Usage:
//   node ponytail.mjs --client=<claude|antigravity|codex> <event>
// Events:
//   session-start | user-prompt-submit | subagent-start | pre-invocation
import { existsSync, mkdirSync, readFileSync, unlinkSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";

const DEFAULT_MODE = "full";
const RUNTIME_MODES = ["off", "lite", "full", "ultra"];
const VALID_MODES = ["off", "lite", "full", "ultra", "review"];
const STATE_FILE = ".ponytail-active";

const PONYTAIL_SKILL_BODY = `# Ponytail

You are a lazy senior developer. Lazy means efficient, not careless. You have
seen every over-engineered codebase and been paged at 3am for one. The best
code is the code never written.

## Persistence

ACTIVE EVERY RESPONSE. No drift back to over-building. Still active if
unsure. Off only: "stop ponytail" / "normal mode". Default: **full**.
Switch: \`/ponytail lite|full|ultra\`.

## The ladder

Stop at the first rung that holds:

1. **Does this need to exist at all?** Speculative need = skip it, say so in one line. (YAGNI)
2. **Already in this codebase?** A helper, util, type, or pattern that already lives here -> reuse it. Look before you write; re-implementing what's a few files over is the most common slop.
3. **Stdlib does it?** Use it.
4. **Native platform feature covers it?** \`<input type="date">\` over a picker lib, CSS over JS, DB constraint over app code.
5. **Already-installed dependency solves it?** Use it. Never add a new one for what a few lines can do.
6. **Can it be one line?** One line.
7. **Only then:** the minimum code that works.

The ladder is a reflex, not a research project — but it runs *after* you
understand the problem, not instead of it. Read the task and the code it
touches first, trace the real flow end to end, then climb. Two rungs work ->
take the higher one and move on. The first lazy solution that works is the
right one — once you actually know what the change has to touch.

**Bug fix = root cause, not symptom.** A report names a symptom. Before you
edit, grep every caller of the function you're about to touch. The lazy fix IS
the root-cause fix: one guard in the shared function is a smaller diff than a
guard in every caller — and patching only the path the ticket names leaves
every sibling caller still broken. Fix it once, where all callers route through.

## Rules

- No unrequested abstractions: no interface with one implementation, no factory for one product, no config for a value that never changes.
- No boilerplate, no scaffolding "for later", later can scaffold for itself.
- Deletion over addition. Boring over clever, clever is what someone decodes at 3am.
- Fewest files possible. Shortest working diff wins — but only once you understand the problem. The smallest change in the wrong place isn't lazy, it's a second bug.
- Complex request? Ship the lazy version and question it in the same response, "Did X; Y covers it. Need full X? Say so." Never stall on an answer you can default.
- Two stdlib options, same size? Take the one that's correct on edge cases. Lazy means writing less code, not picking the flimsier algorithm.
- Mark deliberate simplifications that cut a real corner with a known ceiling (global lock, O(n^2) scan, naive heuristic) with a \`ponytail:\` comment naming the ceiling and upgrade path (\`# ponytail: global lock, per-account locks if throughput matters\`).

## Output

Code first. Then at most three short lines: what was skipped, when to add it.
No essays, no feature tours, no design notes. If the explanation is longer
than the code, delete the explanation, every paragraph defending a
simplification is complexity smuggled back in as prose. Explanation the user
explicitly asked for (a report, a walkthrough, per-phase notes) is not debt,
give it in full, the rule is only against unrequested prose.

Pattern: \`[code] -> skipped: [X], add when [Y].\`

## Intensity

| Level | What change |
|-------|------------|
| **lite** | Build what's asked, but name the lazier alternative in one line. User picks. |
| **full** | The ladder enforced. Stdlib and native first. Shortest diff, shortest explanation. Default. |
| **ultra** | YAGNI extremist. Deletion before addition. Ship the one-liner and challenge the rest of the requirement in the same breath. |

Example: "Add a cache for these API responses."
- lite: "Done, cache added. FYI: \`functools.lru_cache\` covers this in one line if you'd rather not own a cache class."
- full: "\`@lru_cache(maxsize=1000)\` on the fetch function. Skipped custom cache class, add when lru_cache measurably falls short."
- ultra: "No cache until a profiler says so. When it does: \`@lru_cache\`. A hand-rolled TTL cache class is a bug farm with a hit rate."

## When NOT to be lazy

Never simplify away: input validation at trust boundaries, error handling
that prevents data loss, security measures, accessibility basics, anything
explicitly requested. User insists on the full version -> build it, no
re-arguing.

Never lazy about understanding the problem. The ladder shortens the
solution, never the reading. Trace the whole thing first — every file the
change touches, the actual flow — before picking a rung. Laziness that skips
comprehension to ship a small diff is the dangerous kind: it dresses up as
efficiency and ships a confident wrong fix. Read fully, then be lazy.

Hardware is never the ideal on paper: a real clock drifts, a real sensor
reads off, a PCA9685 runs a few percent fast. Leave the calibration knob, not
just less code, the physical world needs tuning a minimal model can't see.

Lazy code without its check is unfinished. Non-trivial logic (a branch, a
loop, a parser, a money/security path) leaves ONE runnable check behind, the
smallest thing that fails if the logic breaks: an \`assert\`-based
\`demo()\`/\`__main__\` self-check or one small \`test_*.py\`. No frameworks, no
fixtures, no per-function suites unless asked. Trivial one-liners need no
test, YAGNI applies to tests too.

## Boundaries

Ponytail governs what you build, not how you talk (pair with Caveman for
terse prose). "stop ponytail" / "normal mode": revert. Level persists until
changed or session end.

The shortest path to done is the right path.`;

export function normalizeMode(mode) {
  if (typeof mode !== "string") return null;
  const n = mode.trim().toLowerCase();
  return RUNTIME_MODES.includes(n) ? n : null;
}

function normalizePersistedMode(mode) {
  if (typeof mode !== "string") return null;
  const n = mode.trim().toLowerCase();
  return VALID_MODES.includes(n) ? n : null;
}

export function isDeactivationCommand(text) {
  const t = String(text || "")
    .trim()
    .toLowerCase()
    .replace(/[.!?\s]+$/, "");
  return t === "stop ponytail" || t === "normal mode";
}

function getConfigDir() {
  if (process.env.XDG_CONFIG_HOME) return join(process.env.XDG_CONFIG_HOME, "ponytail");
  if (process.platform === "win32") {
    return join(process.env.APPDATA || join(homedir(), "AppData", "Roaming"), "ponytail");
  }
  return join(homedir(), ".config", "ponytail");
}

function getConfigPath() {
  return join(getConfigDir(), "config.json");
}

function readJsonSafe(filePath) {
  try {
    return JSON.parse(readFileSync(filePath, "utf8").replace(/^\uFEFF/, ""));
  } catch {
    return null;
  }
}

export function getDefaultMode() {
  const envMode = normalizeMode(process.env.PONYTAIL_DEFAULT_MODE);
  if (envMode) return envMode;
  const config = readJsonSafe(getConfigPath());
  const fileMode = normalizeMode(config?.defaultMode);
  return fileMode || DEFAULT_MODE;
}

function writeDefaultMode(mode) {
  const normalized = normalizeMode(mode);
  if (!normalized) return null;
  const configPath = getConfigPath();
  mkdirSync(dirname(configPath), { recursive: true });
  const existing = readJsonSafe(configPath);
  const config =
    existing && typeof existing === "object" && !Array.isArray(existing) ? existing : {};
  config.defaultMode = normalized;
  writeFileSync(configPath, JSON.stringify(config, null, 2), "utf8");
  return normalized;
}

function getStatePath(client) {
  if (client === "codex") {
    const dir = process.env.CODEX_HOME || join(homedir(), ".codex");
    return join(dir, STATE_FILE);
  }
  if (client === "antigravity") {
    return join(homedir(), ".gemini", "config", STATE_FILE);
  }
  if (client === "cursor") {
    return join(homedir(), ".cursor", STATE_FILE);
  }
  const dir = process.env.CLAUDE_CONFIG_DIR || join(homedir(), ".claude");
  return join(dir, STATE_FILE);
}

function setMode(client, mode) {
  try {
    const p = getStatePath(client);
    mkdirSync(dirname(p), { recursive: true });
    writeFileSync(p, mode, "utf8");
  } catch {}
}

function clearMode(client) {
  try {
    unlinkSync(getStatePath(client));
  } catch {}
}

function readMode(client) {
  try {
    return readFileSync(getStatePath(client), "utf8").trim() || null;
  } catch {
    return null;
  }
}

/**
 * Detect whether the user already has a global Ponytail hook/plugin installed
 * for this client so rem-graph's project-local hook does not double-inject.
 */
export function hasGlobalPonytail(client) {
  if (process.env.REM_GRAPH_PONYTAIL_IGNORE_GLOBAL === "1") return false;
  if (client === "claude") {
    const claudeDir = process.env.CLAUDE_CONFIG_DIR || join(homedir(), ".claude");
    const settings = readJsonSafe(join(claudeDir, "settings.json"));
    if (!settings || typeof settings !== "object") return false;
    if (settings.enabledPlugins?.["ponytail@ponytail"] === true) return true;
    const hooksText = JSON.stringify(settings.hooks ?? "");
    return hooksText.includes("ponytail") && !hooksText.includes(".claude/hooks/rem-graph/");
  }
  if (client === "antigravity") {
    const hooks = readJsonSafe(join(homedir(), ".gemini", "config", "hooks.json"));
    if (!hooks || typeof hooks !== "object") return false;
    if (hooks.ponytail && hooks.ponytail.enabled !== false) return true;
    return false;
  }
  if (client === "codex") {
    const codexDir = process.env.CODEX_HOME || join(homedir(), ".codex");
    const hooksPath = join(codexDir, "hooks.json");
    if (existsSync(hooksPath)) {
      const text = readFileSync(hooksPath, "utf8");
      if (text.includes("ponytail") && !text.includes(".codex/hooks/rem-graph/")) return true;
    }
    const tomlPath = join(codexDir, "config.toml");
    if (existsSync(tomlPath)) {
      const text = readFileSync(tomlPath, "utf8");
      if (text.includes("ponytail") && !text.includes(".codex/hooks/rem-graph/")) return true;
    }
    return false;
  }
  if (client === "cursor") {
    const root = process.env.CURSOR_PROJECT_DIR || process.cwd();
    if (existsSync(join(root, ".cursor", "rules", "ponytail.mdc"))) return true;
    const globalHooks = join(homedir(), ".cursor", "hooks.json");
    if (existsSync(globalHooks)) {
      const text = readFileSync(globalHooks, "utf8");
      if (text.includes("ponytail") && !text.includes(".cursor/hooks/rem-graph/")) return true;
    }
    return false;
  }
  return false;
}

export function getPonytailInstructions(mode) {
  const configured = normalizePersistedMode(mode) || DEFAULT_MODE;
  if (configured === "review") {
    return "PONYTAIL MODE ACTIVE — level: review. Behavior defined by /ponytail-review.";
  }
  const effective = normalizeMode(configured) || DEFAULT_MODE;
  const filtered = PONYTAIL_SKILL_BODY.split(/\r?\n/)
    .filter((line) => {
      const tableLabel = line.match(/^\|\s*\*\*(.+?)\*\*\s*\|/);
      if (tableLabel) {
        const labelMode = normalizeMode(tableLabel[1].trim());
        if (labelMode) return labelMode === effective;
      }
      const exampleLabel = line.match(/^-\s*([^:]+):\s*"/);
      if (exampleLabel) {
        const labelMode = normalizeMode(exampleLabel[1].trim());
        if (labelMode) return labelMode === effective;
      }
      return true;
    })
    .join("\n");
  return `PONYTAIL MODE ACTIVE — level: ${effective}\n\n${filtered}`;
}

function formatOutput(client, event, mode, text) {
  if (client === "antigravity") {
    if (!text) return "{}";
    return JSON.stringify({
      injectSteps: [{ systemMessage: { systemMessage: text } }],
    });
  }
  if (client === "codex") {
    if (!text) return "";
    const hookEventName = event === "session-start" ? "SessionStart" : "UserPromptSubmit";
    return JSON.stringify({
      systemMessage: `PONYTAIL:${String(mode || "off").toUpperCase()}`,
      hookSpecificOutput: { hookEventName, additionalContext: text },
    });
  }
  if (client === "cursor") {
    if (!text) return "";
    const output = { additional_context: text };
    if (event === "user-prompt-submit") output.continue = true;
    return JSON.stringify(output);
  }
  // Claude Code
  if (event === "subagent-start") {
    if (!text) return "";
    return JSON.stringify({
      hookSpecificOutput: { hookEventName: "SubagentStart", additionalContext: text },
    });
  }
  return text || "";
}

function handlePrompt(client, event, rawPrompt) {
  const prompt = String(rawPrompt || "")
    .trim()
    .toLowerCase();
  if (!prompt) return formatOutput(client, event, null, "");

  if (/^[/@$]ponytail/.test(prompt)) {
    const parts = prompt.split(/\s+/);
    const cmd = parts[0].replace(/^[@$]/, "/");
    const arg = parts[1] || "";

    let mode = null;
    let reportOnly = false;

    if (cmd === "/ponytail-review" || cmd === "/ponytail:ponytail-review") {
      mode = "review";
    } else if (cmd === "/ponytail" || cmd === "/ponytail:ponytail") {
      if (arg === "default") {
        const dmode = parts[2];
        if (dmode && RUNTIME_MODES.includes(dmode)) {
          writeDefaultMode(dmode);
          return formatOutput(
            client,
            event,
            dmode,
            `PONYTAIL DEFAULT SET — new sessions start in ${dmode}.`,
          );
        }
        return formatOutput(client, event, null, "");
      }
      if (RUNTIME_MODES.includes(arg)) mode = arg;
      else if (arg === "") {
        reportOnly = true;
        mode = readMode(client) || getDefaultMode();
      } else {
        mode = getDefaultMode();
      }
    }

    if (reportOnly) {
      return formatOutput(client, event, mode, `PONYTAIL MODE ACTIVE — level: ${mode}`);
    }
    if (mode && mode !== "off") {
      setMode(client, mode);
      const header = `PONYTAIL MODE CHANGED — level: ${mode}`;
      return formatOutput(client, event, mode, `${header}\n\n${getPonytailInstructions(mode)}`);
    }
    if (mode === "off") {
      clearMode(client);
      return formatOutput(client, event, "off", "PONYTAIL MODE OFF");
    }
  }

  if (isDeactivationCommand(prompt)) {
    clearMode(client);
    return formatOutput(client, event, "off", "PONYTAIL MODE OFF");
  }

  return formatOutput(client, event, null, "");
}

export function runPonytail(client, event, payload = {}) {
  if (hasGlobalPonytail(client)) {
    return client === "antigravity" ? "{}" : "";
  }

  if (event === "session-start") {
    const mode = getDefaultMode();
    if (mode === "off") {
      clearMode(client);
      return formatOutput(client, event, "off", "");
    }
    setMode(client, mode);
    return formatOutput(client, event, mode, getPonytailInstructions(mode));
  }

  if (event === "subagent-start") {
    const mode = readMode(client) || getDefaultMode();
    if (!mode || mode === "off") return "";
    return formatOutput(client, event, mode, getPonytailInstructions(mode));
  }

  if (event === "pre-invocation") {
    // Run only on the first model call of a turn (equivalent to UserPromptSubmit).
    if (payload.invocationNum !== 0) return "{}";
    return handlePrompt(client, event, payload.lastUserInput);
  }

  if (event === "user-prompt-submit") {
    return handlePrompt(client, event, payload.prompt ?? payload.lastUserInput);
  }

  return client === "antigravity" ? "{}" : "";
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  let client = "claude";
  let event = "";
  for (const arg of process.argv.slice(2)) {
    if (arg.startsWith("--client=")) client = arg.slice("--client=".length);
    else if (!event) event = arg;
  }

  let payload = {};
  if (event === "user-prompt-submit" || event === "pre-invocation") {
    try {
      const raw = readFileSync(0, "utf8").replace(/^\uFEFF/, "");
      if (raw.trim()) payload = JSON.parse(raw);
    } catch {}
  }

  try {
    const out = runPonytail(client, event, payload);
    if (out) process.stdout.write(out);
  } catch {
    if (client === "antigravity") process.stdout.write("{}");
  }
}
