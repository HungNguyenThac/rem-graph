#!/usr/bin/env node
// Antigravity PreToolUse adapter for rem-graph search-method-guard and large-read-guard.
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

export function runGuard(guardName, input) {
  const toolName = String(input?.toolCall?.name ?? "");
  const args = input?.toolCall?.args ?? {};
  const root = input?.workspacePaths?.[0] || input?.cwd || process.cwd();
  const cwd = input?.cwd || root;

  if (guardName === "search-method-guard") {
    if (toolName === "run_command") {
      const command = String(args.CommandLine ?? "");
      return command ? checkSearch(command, cwd, root) : null;
    }
    if (toolName === "grep_search") {
      return checkGrepTool(args, cwd, root);
    }
    if (toolName.endsWith("rem_graph_explore")) {
      return exploreReason(args.query, root);
    }
    if (toolName.endsWith("rem_graph_semantic")) {
      return semanticReason(args.maxSnippetLines);
    }
    return null;
  }

  if (guardName === "large-read-guard") {
    if (toolName !== "read_file" && toolName !== "view_file") return null;
    const filePath = args.Path ?? args.AbsolutePath;
    const startLine = toPositiveInt(args.StartLine);
    const endLine = toPositiveInt(args.EndLine);
    const offset = startLine ?? 1;
    const limit = endLine !== undefined ? Math.max(1, endLine - offset + 1) : undefined;
    return checkRead({ file_path: filePath, offset, limit }, cwd, root);
  }

  return null;
}

export function formatReasonForAgy(reason) {
  return String(reason)
    .replace(
      /`Read\(\{ file_path: ("(?:\\.|[^"\\])*"), offset: (\d+), limit: (\d+) \}\)`/g,
      (_, filePath, offset, limit) => {
        const start = Number(offset);
        const end = start + Number(limit) - 1;
        return `\`read_file({ Path: ${filePath}, StartLine: ${start}, EndLine: ${end} })\``;
      },
    )
    .replace(/`Read`/g, "`read_file`")
    .replace(/`Edit`/g, "`edit_file`")
    .replace(/the Read tool/g, "the `read_file` tool");
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  let input = {};
  try {
    input = JSON.parse(readFileSync(0, "utf8") || "{}");
  } catch {
    process.stdout.write(JSON.stringify({ decision: "allow" }));
    process.exit(0);
  }

  const guardName = process.argv[2] ?? "";
  const reason = runGuard(guardName, input);

  if (reason) {
    process.stdout.write(
      JSON.stringify({
        decision: "deny",
        reason: formatReasonForAgy(reason),
      }),
    );
  } else {
    process.stdout.write(JSON.stringify({ decision: "allow" }));
  }
}
