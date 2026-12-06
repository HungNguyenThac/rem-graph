#!/usr/bin/env bash
# Keep the rem-graph and semble CLIs out of an eval arm, so the MCP servers are the
# ONLY way the agent can reach them. Sourced by run-all.sh and ab-new-vs-baseline.sh.
#
#   . "$HARNESS/no-cli-shim.sh"
#   cg_no_cli_setup "$OUT" [bin…]  # -> sets $ARM_PATH and $ARM_SETTINGS
#                                  #    bins default to "rem-graph semble"; one dir per arm
#   cg_contamination run-*.jsonl   # -> "blocked=N leaked=M"; leaked must be 0
#   PATH="$ARM_PATH" claude … --settings "$ARM_SETTINGS"
#
# Why this exists, in both harnesses:
#
#   with/without (run-all.sh)  The without-arm gets an empty MCP config but still
#   has Bash, and the target repo carries the .rem-graph/ index. Agents find that:
#   14 of 15 without-arm runs in one 7-repo pass ran `rem-graph explore` through
#   Bash (one via `ls .rem-graph && rem-graph explore …`), so that arm was
#   measuring rem-graph-over-CLI, not rem-graph-absent.
#
#   new/baseline (ab-new-vs-baseline.sh)  Both arms are rem-graph-on, so a CLI
#   call is not a with/without leak — it is an ATTRIBUTION leak, and it breaks all
#   three feedback metrics at once. Output that arrives through Bash is charged to
#   Bash (understating occupancy), and an explore issued through the CLI is not a
#   tool call at all, so it never reaches the sufficiency classifier or the
#   allocation parse. A run that shells out silently drops calls from the numbers.
#
# Two layers, because one was not enough:
#
#   1. PATH. The binary usually shares a directory with tools the run needs
#      (claude itself lives next to it here), so dropping the whole directory is
#      not an option. Substitute an equivalent directory IN PLACE: symlinks to
#      every entry except rem-graph, keeping PATH order and precedence intact.
#   2. A PreToolUse hook. An agent denied `rem-graph` ran
#      `find / -maxdepth 4 -iname "*rem-graph*"`, found the binary, and invoked it
#      by ABSOLUTE PATH — so block the invocation itself. Written into the output
#      dir as a run artifact rather than a repo file, same as the MCP configs.
#
# Neither layer is a substitute for the counter: parse-run.mjs flags any Bash
# command that named rem-graph, separating attempts it blocked (no output entered
# the window) from calls that RETURNED output. Prevention fails silently the next
# time the binary lands somewhere new; the counter does not.

# ONE definition of "this Bash command uses a blocked CLI", shared by the hook (denies)
# and the counter (counts), so the counter can never be blind where the hook is.
# A command is split into simple commands at ; & | ( ) ` $( and newlines. A segment that
# names a blocked bin as a whole word (`semble`, `/abs/semble`, `"rem-graph"`, `uvx … semble`)
# is a USE unless its first word is a pure looker (grep, ls, cat, which, find without
# -exec, …). So `env /abs/semble q`, `sh -c '/abs/rem-graph q'`, `{ semble q; }` and
# `time semble q` are all caught, while `grep -rn semble src/`, `ls .rem-graph` and
# `which semble` pass. A shell/runner in ANOTHER segment (`echo semble | sh`) also denies.
# ponytail: textual, not a shell parser. Not caught: names built at run time (`s=sem;
# ${s}ble`, base64, `sem""ble`) — a deliberate-evasion ceiling the PATH layer still covers
# for bare names. Over-blocks any non-looker segment that mentions a bin as a word, e.g.
# `cd semble && make` or `uv run pytest semble/tests`; tighten if a target repo is named so.
# No single quotes below: the program is embedded in shell single quotes.
CG_JQ_DEF='
def cg_w: sub("^[[:space:]!]+"; "") | sub("^([A-Za-z_][A-Za-z0-9_]*=[^[:space:]]*[[:space:]]+)+"; "")
  | sub("^[\"\\x27\\\\]+"; "") | sub("[[:space:]].*$"; "") | sub("[\"\\x27]+$"; "") | sub("^.*/"; "");
def blocked($n):
  ("(^|[^A-Za-z0-9_.-]|\\./)(" + $n + ")([^A-Za-z0-9_.-]|$)") as $re
  | (gsub("\\$\\(|`|[;&|()\n]"; "\u0001") | split("\u0001")) as $s
  | [$s[] | select(test($re))] as $hit
  | ($hit | length) > 0 and (
      any($hit[]; (cg_w | IN("grep","egrep","fgrep","rg","ag","ls","cat","head","tail","wc","echo","printf","which","stat","file","tree","cd","pwd","find") | not)
                  or test("[[:space:]]-(exec|execdir|ok|okdir|delete)([[:space:]]|$)"))
      or any($s[]; cg_w | IN("sh","bash","zsh","dash","ksh","eval","source",".","exec","xargs","env","command")));
'

cg_no_cli_setup() {
  local out="${1:?cg_no_cli_setup <out-dir> [bin…]}"; shift
  local bins=("$@"); [ ${#bins[@]} -gt 0 ] || bins=(rem-graph semble)
  case "$out" in /*) ;; *) out="$PWD/$out";; esac   # the hook runs from the repo's cwd
  local shim="$out/nocg-bin"
  CG_BLOCKED="$(IFS='|'; echo "${bins[*]}")"

  rm -rf "$shim"; mkdir -p "$shim"
  local built="" d e b hit n=0 sd
  local IFS=:
  for d in $PATH; do
    [ -n "$d" ] || continue
    hit=""; for b in "${bins[@]}"; do [ -x "$d/$b" ] && hit=1; done
    if [ -n "$hit" ]; then
      # One replacement dir per PATH dir, so PATH order (and which `claude` wins) is unchanged.
      n=$((n + 1)); sd="$shim/$n"; mkdir -p "$sd"
      for e in "$d"/* "$d"/.[!.]*; do
        [ -e "$e" ] || [ -L "$e" ] || continue   # an unmatched glob stays literal
        hit=""; for b in "${bins[@]}"; do [ "$(basename "$e")" = "$b" ] && hit=1; done
        [ -n "$hit" ] || ln -sf "$e" "$sd/" 2>/dev/null
      done
      d="$sd"
    fi
    built="${built:+$built:}$d"
  done
  unset IFS
  ARM_PATH="$built"

  for b in "${bins[@]}"; do
    if PATH="$ARM_PATH" command -v "$b" >/dev/null 2>&1; then
      echo "'$b' is still on the arm PATH — refusing to run (contaminated arm)"; return 1
    fi
  done
  for e in claude node; do
    PATH="$ARM_PATH" command -v "$e" >/dev/null || { echo "sanitized PATH lost '$e' — refusing to run"; return 1; }
  done

  command -v jq >/dev/null || { echo "jq is required for the CLI-block hook — install it or the arms will be contaminated"; return 1; }
  { printf '%s\n' "$CG_JQ_DEF"; echo '(.tool_input.command // "") | blocked($n)'; } > "$out/no-cli.jq"
  cat > "$out/no-cli-hook.sh" <<HOOK
#!/usr/bin/env bash
# Deny Bash use of the $(IFS=/; echo "${bins[*]}") CLI so the MCP server stays the A/B's
# single variable. Looking for it is fine; running it is not. Fails CLOSED: only an
# explicit "false" from the filter lets a command through (bad input or a jq error denies).
set -uo pipefail
v="\$(jq -r --arg n '$CG_BLOCKED' -f "$out/no-cli.jq" 2>/dev/null)"
if [ "\$v" != false ]; then
  msg="The $(IFS=/; echo "${bins[*]}") CLI is not available in this session. Answer using the tools you have."
  jq -n --arg m "\$msg" '{reason:\$m, hookSpecificOutput:{hookEventName:"PreToolUse",permissionDecision:"deny",permissionDecisionReason:\$m}}'
fi
exit 0
HOOK
  chmod +x "$out/no-cli-hook.sh"
  jq -n --arg c "bash \"$out/no-cli-hook.sh\"" \
    '{hooks:{PreToolUse:[{matcher:"Bash",hooks:[{type:"command",command:$c}]}]}}' > "$out/hook-settings.json"
  # shellcheck disable=SC2034  # read by the sourcing script
  ARM_SETTINGS="$out/hook-settings.json"

  # Prove the hook denies a real invocation of each blocked bin and lets a mere mention through.
  cg_no_cli_probe() { printf '{"tool_input":{"command":%s}}' "$2" | bash "$1/no-cli-hook.sh" | grep -c deny; }
  for b in "${bins[@]}"; do
    [ "$(cg_no_cli_probe "$out" "\"/Users/x/.local/bin/$b explore \\\"q\\\"\"")" = 1 ] || { echo "hook fails to block an absolute-path invocation of $b"; return 1; }
    [ "$(cg_no_cli_probe "$out" "\"env /Users/x/.local/bin/$b q\"")" = 1 ] || { echo "hook fails to block a wrapped invocation of $b"; return 1; }
    [ "$(cg_no_cli_probe "$out" "\"grep -rn $b src/\"")" = 0 ] || { echo "hook over-blocks a plain mention of $b"; return 1; }
  done
  return 0
}

# The counter. Attempts are Bash commands the shared filter calls a use; "blocked" ones got
# the hook's denial back (no output entered the window), the rest LEAKED. An attempt with
# no result at all counts as leaked (conservative). Uses the names of the last
# cg_no_cli_setup (default: both), so a counter run never disagrees with its hook.
cg_contamination() {
  jq -rs --arg n "${CG_BLOCKED:-rem-graph|semble}" "$CG_JQ_DEF"'
    [.[] | select(.type=="assistant") | .message.content[]? | select(.type=="tool_use" and .name=="Bash") | select((.input.command // "") | blocked($n)) | .id] as $ids
    | [.[] | select(.type=="user") | .message.content[]? | select(.type=="tool_result" and (.tool_use_id as $i | $ids | index($i)) != null)
        | select(.is_error == true and ((.content | tostring) | test("not available in this session")))] as $denied
    | "blocked=\($denied | length) leaked=\(($ids | length) - ($denied | length))"' "$@"
}
