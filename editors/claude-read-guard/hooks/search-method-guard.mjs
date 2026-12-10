import { readFileSync, realpathSync, statSync } from "node:fs";
import { isAbsolute, relative, resolve, sep } from "node:path";
import { initializedRoot } from "./project.mjs";

// Only classify simple invocations, never evaluate a shell expression or infer
// the destination of a pipe, redirection, substitution or compound command.
function bashSearch(command) {
  if (typeof command !== "string" || /[\n\r;&|<>$`()\\#]/.test(command)) return;
  const tokens = command.trim().match(/"[^"\n]*"|'[^'\n]*'|[^\s"']+/g);
  if (!tokens || tokens.join(" ") !== command.trim().replace(/\s+/g, " ")) return;
  const [name, ...args] = tokens.map((t) => (/^["']/.test(t) ? t.slice(1, -1) : t));
  const git = name === "git" && args.shift() === "grep";
  if (!git && !["rg", "grep", "egrep"].includes(name)) return;
  let recursive = git || name === "rg";
  const operands = [];
  for (const arg of args) {
    if (/^-[nirRHlw]+$/.test(arg)) recursive ||= /[rR]/.test(arg);
    else if (arg.startsWith("-"))
      return; // Includes fixed strings, filters and unknown options.
    else operands.push(arg);
  }
  if (!recursive || operands.length > 2) return;
  return { pattern: operands[0], path: operands[1] };
}

function reason({ cwd, tool_name, tool_input }) {
  const search =
    tool_name === "Bash"
      ? bashSearch(tool_input?.command)
      : tool_name === "Grep" && !tool_input?.glob && !tool_input?.type
        ? tool_input
        : null;
  if (
    !search ||
    typeof search.pattern !== "string" ||
    !/^[A-Za-z_][A-Za-z0-9_]*$/.test(search.pattern)
  )
    return;
  const root = initializedRoot(cwd);
  if (!root) return;
  const dir = realpathSync(resolve(cwd || root, search.path || "."));
  const rel = relative(root, dir);
  if (rel === ".." || rel.startsWith(`..${sep}`) || isAbsolute(rel) || !statSync(dir).isDirectory())
    return;
  return `For the symbol ${search.pattern}, use rem-graph search ${search.pattern}. To find every textual occurrence instead, use rg -F or search a named file.`;
}

try {
  const message = reason(JSON.parse(readFileSync(0, "utf8")));
  if (message)
    process.stdout.write(
      JSON.stringify({
        hookSpecificOutput: {
          hookEventName: "PreToolUse",
          permissionDecision: "deny",
          permissionDecisionReason: message,
        },
      }),
    );
} catch {
  // If the input or project cannot be resolved, leave the search alone.
}
