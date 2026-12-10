import { realpathSync, statSync } from "node:fs";
import { join } from "node:path";

export function initializedRoot(cwd) {
  const root = realpathSync(process.env.CLAUDE_PROJECT_DIR || cwd);
  return ["rem-graph.db", "layer.json"].some((name) =>
    statSync(join(root, ".rem-graph", name), { throwIfNoEntry: false })?.isFile(),
  )
    ? root
    : null;
}
