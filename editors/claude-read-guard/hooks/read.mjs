import { createReadStream, readFileSync, realpathSync, statSync } from "node:fs";
import { isAbsolute, relative, resolve, sep } from "node:path";
import { initializedRoot } from "./project.mjs";

const supported =
  /\.(?:md|[cm]?[jt]sx?|py|vue|rb|go|java|kts?|rs|swift|php|cs|c|cc|cpp|h|hpp|lua|scala|dart)$/i;

async function guard({ cwd, tool_name, tool_input }) {
  if (tool_name !== "Read" || !supported.test(tool_input?.file_path)) return;
  const root = initializedRoot(cwd);
  if (!root) return;
  const file = realpathSync(resolve(cwd || root, tool_input.file_path));
  const rel = relative(root, file);
  if (rel === ".." || rel.startsWith(`..${sep}`) || isAbsolute(rel) || !statSync(file).isFile())
    return;

  const start = Math.max(1, tool_input.offset ?? 1);
  const end = start + (tool_input.limit ?? Infinity);
  let line = 1,
    chars = 0,
    lastLine = 0;
  for await (const chunk of createReadStream(file, { encoding: "utf8" })) {
    for (let i = 0; i < chunk.length; i++) {
      lastLine = line;
      if (line >= start && line < end) chars++;
      if (chars > 25000 || (line > 250 && Math.min(line + 1, end) - start > 200)) {
        const cause =
          chars > 25000
            ? "more than 25,000 characters"
            : "more than 200 lines from a file over 250 lines";
        return `Read denied: ${cause}. Request a smaller range with offset and limit, or use rem_graph_node for an outline or symbol map.`;
      }
      if (chunk.charCodeAt(i) === 10) line++;
      if (line >= end && (end - start <= 200 || lastLine > 250)) return;
    }
  }
}

try {
  const reason = await guard(JSON.parse(readFileSync(0, "utf8")));
  if (reason)
    process.stdout.write(
      JSON.stringify({
        hookSpecificOutput: {
          hookEventName: "PreToolUse",
          permissionDecision: "deny",
          permissionDecisionReason: reason,
        },
      }),
    );
} catch {
  // Missing or unreadable files are handled by Read itself.
}
