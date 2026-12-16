#!/usr/bin/env node
// Cursor / Grok Build PreToolUse adapter for rem-graph search-method-guard and large-read-guard.
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { checkRead } from "./read.mjs";
import {
  check as checkSearch,
  checkGrepTool,
  exploreReason,
  semanticReason,
} from "./search-method-guard.mjs";

function toPositiveInt(v) {
  return typeof v === "number" && Number.isFinite(v) && v >= 1 ? Math.floor(v) : undefined;
}

export function runCursorGuard(guardName, input) {
  const toolName = String(input?.tool_name ?? "");
  const toolInput =
    input?.tool_input && typeof input.tool_input === "object" ? input.tool_input : (input ?? {});
  const root =
    process.env.CURSOR_PROJECT_DIR ||
    process.env.CLAUDE_PROJECT_DIR ||
    input?.workspace_roots?.[0] ||
    input?.cwd ||
    process.cwd();
  const cwd = input?.cwd || root;

  if (guardName === "large-read-guard") {
    const filePath = toolInput.file_path ?? toolInput.path ?? input?.file_path;
    if (!filePath) return null;
    const startLine = toPositiveInt(toolInput.start_line ?? toolInput.startLine);
    const endLine = toPositiveInt(toolInput.end_line ?? toolInput.endLine);
    const offset = toPositiveInt(toolInput.offset) ?? startLine ?? 1;
    const limit =
      toPositiveInt(toolInput.limit) ??
      (endLine !== undefined ? Math.max(1, endLine - offset + 1) : undefined);
    return checkRead({ file_path: filePath, offset, limit }, cwd, root);
  }

  if (guardName === "search-method-guard") {
    const command = toolInput.command ?? input?.command;
    if (typeof command === "string" && command.trim()) {
      return checkSearch(command, cwd, root);
    }
    if (toolName === "Grep" || toolName === "grep") {
      return checkGrepTool(toolInput, cwd, root);
    }
    if (toolName.endsWith("rem_graph_explore")) {
      return exploreReason(toolInput.query, root);
    }
    if (toolName.endsWith("rem_graph_semantic")) {
      return semanticReason(toolInput.maxSnippetLines);
    }
    return null;
  }

  return null;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  let input = {};
  try {
    input = JSON.parse(readFileSync(0, "utf8") || "{}");
  } catch {
    process.stdout.write(JSON.stringify({ permission: "allow" }));
    process.exit(0);
  }

  const guardName = process.argv[2] ?? "";
  const reason = runCursorGuard(guardName, input);

  if (reason) {
    process.stdout.write(
      JSON.stringify({
        permission: "deny",
        user_message: reason,
        agent_message: reason,
      }),
    );
  } else {
    process.stdout.write(JSON.stringify({ permission: "allow" }));
  }
}
