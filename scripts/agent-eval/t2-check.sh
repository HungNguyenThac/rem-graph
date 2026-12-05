#!/usr/bin/env bash
# T2 acceptance check for run-all.sh + no-cli-shim.sh. Free: claude/semble/rem-graph
# are stubs, so no model call is made. Run: bash scripts/agent-eval/t2-check.sh
# T2_REAL=1 adds the one real-claude probe (costs ~1 cent of haiku).
set -uo pipefail
H="$(cd "$(dirname "$0")" && pwd)"
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
FAIL=0
ok()  { echo "  ok   $1"; }
bad() { echo "  FAIL $1"; FAIL=$((FAIL + 1)); }
# expect <name> <want-exit: 0|nz> <grep-pattern or ""> -- <cmd...>   (output -> $T/last)
expect() {
  local name="$1" want="$2" pat="$3"; shift 4
  "$@" >"$T/last" 2>&1; local rc=$?
  { [ "$want" = 0 ] && [ $rc -eq 0 ]; } || { [ "$want" = nz ] && [ $rc -ne 0 ]; } || { bad "$name (exit $rc, wanted $want)"; sed 's/^/       | /' "$T/last" | tail -5; return; }
  [ -z "$pat" ] || grep -Eq -- "$pat" "$T/last" || { bad "$name (no /$pat/ in output)"; sed 's/^/       | /' "$T/last" | tail -5; return; }
  ok "$name"
}

# ---- fixtures: stub binaries first on PATH, a fake repo
B="$T/bin"; mkdir -p "$B" "$T/repo/.rem-graph" "$T/instr"
for a in with without cg 2mcp; do echo "$a-INSTR" > "$T/instr/$a.md"; done
# the repo's auto-memory, under a fake HOME so the harness finds it (key: non-alphanumerics -> '-')
MEMD="$T/home/.claude/projects/$(cd "$T/repo" && pwd -P | sed 's/[^A-Za-z0-9]/-/g')/memory"; mkdir -p "$MEMD"
echo "- [MEMTITLE-abc](a.md) — a hook" > "$MEMD/MEMORY.md"
cat > "$B/claude" <<'EOF'
#!/usr/bin/env bash
# Stub. --help lists the flags; the setting-sources probe answers from $STUB_*;
# a real arm run (-p … stream-json) logs its argv and what its PATH can reach.
if [ "${1:-}" = --help ]; then echo "--setting-sources --append-system-prompt --strict-mcp-config"; exit 0; fi
echo "PROBECWD $PWD" >> "$STUB_LOG.probe"
case " $* " in
  *" --output-format stream-json "*)
    { echo "ARGS $*"; echo "REACH semble=$(command -v semble || echo -) rem-graph=$(command -v rem-graph || echo -)"; } >> "$STUB_LOG"
    [ -z "${STUB_FAIL:-}" ] || exit 1
    # STUB_LEAK=leak: the agent ran the semble CLI through a wrapper and got output back;
    # STUB_LEAK=denied: same attempt, answered by the hook's denial.
    if [ -n "${STUB_LEAK:-}" ]; then
      echo "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"id\":\"a\",\"name\":\"Bash\",\"input\":{\"command\":\"env $(dirname "$0")/semble search q\"}}]}}"
      if [ "$STUB_LEAK" = denied ]; then r='"is_error":true,"content":"The rem-graph/semble CLI is not available in this session."'; else r='"content":"src/a.ts:1 hit"'; fi
      echo "{\"type\":\"user\",\"message\":{\"content\":[{\"type\":\"tool_result\",\"tool_use_id\":\"a\",$r}]}}"
    fi
    echo '{"type":"result","session_id":"s1"}' ;;
  *MEMTITLE*) case " $* " in
      *" --setting-sources "*) echo "${STUB_MEM_ISOLATED:-NONE}" ;;
      *) echo "${STUB_MEM_CONTROL:-FOUND: - [MEMTITLE-abc](a.md)}" ;;
    esac ;;
  *" --setting-sources "*) [ "${STUB_ISOLATED:-}" = ERROR_EMPTY ] && exit 1; echo "${STUB_ISOLATED:-NONE}" ;;
  *) echo "${STUB_CONTROL:-FOUND: semble search x --max-snippet-lines 10}" ;;
esac
EOF
cat > "$B/semble" <<'EOF'
#!/usr/bin/env bash
[ -z "${STUB_SEMBLE_FAIL:-}" ] || exit 1
echo "src/a.ts:1 hit"
EOF
cat > "$B/rem-graph" <<'EOF'
#!/usr/bin/env bash
# Stub. `status <repo> --json` reports index.semantic from $STUB_SEMANTIC (default: on, all files
# chunked), and honors REM_GRAPH_SEMANTIC=0 as the real binary does.
if [ "${1:-}" = status ]; then
  [ -z "${STUB_STATUS_FAIL:-}" ] || exit 1
  d='{"enabled":true,"reason":null,"chunkedFiles":2,"files":2}'
  [ "${REM_GRAPH_SEMANTIC:-}" = 0 ] && d='{"enabled":false,"reason":"disabled by REM_GRAPH_SEMANTIC=0","chunkedFiles":2,"files":2}'
  echo "{\"index\":{\"semantic\":${STUB_SEMANTIC:-$d}}}"
  exit 0
fi
echo rem-graph stub
EOF
chmod +x "$B"/*
export STUB_LOG="$T/stub.log"; : > "$STUB_LOG"
# run-all.sh as a subprocess; CG_PREFLIGHT_ONLY=1 stops right after the preflight (no configs written).
runall() { # runall <env…> -- (env assignments before the dashes)
  env PATH="$B:$PATH" HOME="$T/home" CG_BIN="$B/rem-graph" AGENT_EVAL_OUT="$T/out" HF_HOME="$T/nohf" \
      CG_INSTR_DIR="$T/instr" "$@" \
      bash "$H/run-all.sh" "$T/repo" "q" headless
}

echo "[1] --setting-sources probe"
expect "probe passes when the flag drops the global CLAUDE.md" 0 "global CLAUDE.md excluded" -- \
  runall CG_PREFLIGHT_ONLY=1 CG_ARMS=cg
[ "$(sort -u "$STUB_LOG.probe")" = "PROBECWD $T/repo" ] && ok "every probe ran inside the repo (where project CLAUDE.md and auto-memory live)" || bad "probe cwd: $(sort -u "$STUB_LOG.probe")"
expect "probe fails when the global CLAUDE.md still leaks" nz "LEAK" -- \
  runall CG_PREFLIGHT_ONLY=1 CG_ARMS=cg STUB_ISOLATED="FOUND: semble search x --max-snippet-lines 10"
expect "probe fails when the control can't see the marker (proves nothing)" nz "control" -- \
  runall CG_PREFLIGHT_ONLY=1 CG_ARMS=cg STUB_CONTROL=NONE
expect "probe fails when the isolated claude call itself errors (silence is not isolation)" nz "isolated" -- \
  runall CG_PREFLIGHT_ONLY=1 CG_ARMS=cg STUB_ISOLATED=ERROR_EMPTY

expect "auto-memory probe: control sees it, isolated run does not" 0 "auto-memory of .* excluded too" -- \
  runall CG_PREFLIGHT_ONLY=1 CG_ARMS=cg
expect "auto-memory probe fails when --setting-sources still lets the repo's memory in" nz "LEAK.*auto-memory" -- \
  runall CG_PREFLIGHT_ONLY=1 CG_ARMS=cg STUB_MEM_ISOLATED="FOUND: - [MEMTITLE-abc]"
expect "auto-memory probe: memory the control cannot see is no channel (no false alarm)" 0 "no channel to leak" -- \
  runall CG_PREFLIGHT_ONLY=1 CG_ARMS=cg STUB_MEM_CONTROL=NONE
expect "auto-memory probe: an errored isolated call is not isolation" nz "isolated memory probe" -- \
  runall CG_PREFLIGHT_ONLY=1 CG_ARMS=cg STUB_MEM_ISOLATED=oops

echo "[2] 2-MCP arm (rem-graph build + semble, strict MCP, own instructions, no global CLAUDE.md)"
echo "2MCP-INSTRUCTIONS-MARKER" > "$T/instr/2mcp.md"
: > "$STUB_LOG"
expect "2mcp arm runs end to end against the stub claude" 0 "headless-2mcp" -- runall CG_ARMS=2mcp
C="$T/out/mcp-2mcp.json"
jq -e '.mcpServers | keys == ["semble","rem-graph"]' "$C" >/dev/null 2>&1 && ok "mcp-2mcp.json wires exactly rem-graph + semble" || bad "mcp-2mcp.json wires exactly rem-graph + semble"
jq -e --arg s "$B/semble" '.mcpServers.semble.command == $s' "$C" >/dev/null 2>&1 && ok "semble MCP launched by absolute path (survives the PATH shim)" || bad "semble MCP absolute path"
grep -q -- "--strict-mcp-config --mcp-config $T/out/mcp-2mcp.json" "$STUB_LOG" && ok "claude got --strict-mcp-config + the 2mcp config" || bad "claude argv lacks strict 2mcp config"
grep -q -- "--setting-sources project,local" "$STUB_LOG" && ok "claude got --setting-sources project,local" || bad "claude argv lacks --setting-sources"
grep -q -- "--append-system-prompt 2MCP-INSTRUCTIONS-MARKER" "$STUB_LOG" && ok "arm instructions delivered via --append-system-prompt" || bad "claude argv lacks the arm instructions"

echo "[3] REM_GRAPH_SEMANTIC switch"
: > "$STUB_LOG"; rm -f "$T"/out/mcp-*.json   # no stale configs from [2] standing in for this run's
expect "g1 run with a hostile ambient REM_GRAPH_SEMANTIC=0 completes" 0 "" -- runall CG_ARMS=g1 REM_GRAPH_SEMANTIC=0
sem() { jq -r '.mcpServers.rem-graph.env.REM_GRAPH_SEMANTIC // "unset"' "$T/out/mcp-$1.json"; }
[ "$(sem cg)" = 0 ]       && ok "cg arm: rem-graph MCP env REM_GRAPH_SEMANTIC=0" || bad "cg arm env is '$(sem cg)', want 0"
[ "$(sem 2mcp)" = 0 ]     && ok "2mcp arm: CodeGraph half runs semantic-off" || bad "2mcp env is '$(sem 2mcp)', want 0"
[ "$(sem rem-graph)" = 1 ] && ok "with arm: semantic explicitly on, despite ambient REM_GRAPH_SEMANTIC=0" || bad "with arm env is '$(sem rem-graph)', want 1"
for c in cg 2mcp rem-graph; do
  [ "$(jq -r '.mcpServers.rem-graph.env.REM_GRAPH_NO_DAEMON' "$T/out/mcp-$c.json")" = 1 ] && ok "$c arm: REM_GRAPH_NO_DAEMON=1 (no daemon carries another arm's env)" || bad "$c arm lacks REM_GRAPH_NO_DAEMON=1"
done
jq -e '.mcpServers.rem-graph.env | keys == ["REM_GRAPH_NO_DAEMON","REM_GRAPH_SEMANTIC"]' "$T/out/mcp-cg.json" >/dev/null && ok "no other env smuggled into the arm" || bad "cg env has extra keys"

echo "[4] no-cli shim: right binary, right arm, nothing else"
# shim <dir> [bins…]: set up in a subshell, then run $SHIM_BODY with ARM_PATH / ARM_SETTINGS in scope
shim() { local d="$1"; shift; ( . "$H/no-cli-shim.sh"; PATH="$B:$PATH"; cg_no_cli_setup "$d" "$@" >/dev/null || exit 9; eval "$SHIM_BODY" ); }
reach() { SHIM_BODY='PATH="$ARM_PATH" command -v '"$1"' || echo -' shim "${@:2}"; }
hook()  { printf '{"tool_input":{"command":%s}}' "$(jq -Rn --arg c "$2" '$c')" | bash "$1/no-cli-hook.sh" | grep -c deny; }

[ "$(reach semble "$T/s-all" | tail -1)" = - ] && [ "$(reach rem-graph "$T/s-all" | tail -1)" = - ] && ok "PATH layer: default hides both semble and rem-graph" || bad "PATH layer default"
[ "$(reach claude "$T/s-all" | tail -1)" != - ] && ok "PATH layer: claude still reachable through the shim" || bad "claude lost from shim PATH"
[ "$(reach rem-graph "$T/s-sem" semble | tail -1)" != - ] && [ "$(reach semble "$T/s-sem" semble | tail -1)" = - ] && ok "subset: blocking only semble leaves rem-graph reachable" || bad "subset blocking"
[ -x "$B/semble" ] && [ -x "$B/rem-graph" ] && ok "the shim leaves the real binaries where they were" || bad "shim removed the real binaries"
for c in 'semble search x' "$B/semble search x" 'cd r && rem-graph explore q' 'FOO=1 /abs/bin/rem-graph status' 'uvx semble search q' 'uvx --from "semble[mcp]==0.6.2" semble search q' \
  "env $B/semble search q" "sh -c '$B/rem-graph explore q'" "{ $B/semble search q; }" "\"$B/semble\" search q" "time $B/rem-graph status" 'exec /x/rem-graph status' \
  'xargs -I{} /x/semble search {}' 'echo "/x/semble q" | sh' 'if /x/semble q; then echo y; fi' 'find . -name x -exec /x/semble {} \;' 'grep foo $(/x/semble q)'; do
  [ "$(hook "$T/s-all" "$c")" = 1 ] && ok "hook denies: $c" || bad "hook should deny: $c"
done
for c in 'grep -rn semble src/' 'ls .rem-graph' 'which semble' 'echo rem-graph' 'cat semble.md' 'uv run pytest tests/' 'find / -maxdepth 4 -iname "*rem-graph*"' 'ls -la ~/.rem-graph/ | head' 'cat .rem-graph/config.json' 'git status'; do
  [ "$(hook "$T/s-all" "$c")" = 0 ] && ok "hook allows: $c" || bad "hook should allow: $c"
done
[ "$(hook "$T/s-sem" 'semble search q')" = 1 ] && [ "$(hook "$T/s-sem" 'rem-graph explore q')" = 0 ] && ok "subset hook: denies semble, lets rem-graph through" || bad "subset hook"
printf '%s' '{"tool_input":' | bash "$T/s-all/no-cli-hook.sh" | grep -q deny && ok "hook fails closed on unparseable input" || bad "hook fails open on unparseable input"
d="$T/dir with space"; mkdir -p "$d"
hcmd="$( . "$H/no-cli-shim.sh"; PATH="$B:$PATH"; cg_no_cli_setup "$d" >/dev/null && jq -r '.hooks.PreToolUse[0].hooks[0].command' "$d/hook-settings.json")"
printf '{"tool_input":{"command":"semble q"}}' | sh -c "$hcmd" | grep -q deny && ok "hook command survives a path with spaces" || bad "hook breaks on a path with spaces: $hcmd"
[ "$(hook "$T/s-all" 'rem-graph explore q')" = 1 ] && ok "arms are independent: another arm's shim dir does not loosen this one" || bad "arm isolation"

printf '%s\n' \
 '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"a","name":"Bash","input":{"command":"semble search q"}},{"type":"tool_use","id":"b","name":"Bash","input":{"command":"/x/rem-graph explore q"}},{"type":"tool_use","id":"c","name":"Bash","input":{"command":"ls"}}]}}' \
 '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a","is_error":true,"content":"The rem-graph/semble CLI is not available in this session."},{"type":"tool_result","tool_use_id":"b","content":"RESULT"},{"type":"tool_result","tool_use_id":"c","content":"x"}]}}' > "$T/run.jsonl"
[ "$(. "$H/no-cli-shim.sh"; cg_contamination "$T/run.jsonl")" = "blocked=1 leaked=1" ] && ok "contamination counter: 1 blocked, 1 leaked, ignores unrelated Bash" || bad "contamination counter: $(. "$H/no-cli-shim.sh"; cg_contamination "$T/run.jsonl" 2>&1)"
# the counter must see a wrapped absolute-path call the old command-position regex missed
printf '%s\n' \
 '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"a","name":"Bash","input":{"command":"env /x/bin/semble search q"}},{"type":"tool_use","id":"b","name":"Bash","input":{"command":"sh -c \"/x/rem-graph explore q\""}},{"type":"tool_use","id":"c","name":"Bash","input":{"command":"grep -rn semble src/"}}]}}' \
 '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a","content":"hit"},{"type":"tool_result","tool_use_id":"b","content":"hit"},{"type":"tool_result","tool_use_id":"c","content":"x"}]}}' > "$T/wrapped.jsonl"
[ "$(. "$H/no-cli-shim.sh"; cg_contamination "$T/wrapped.jsonl")" = "blocked=0 leaked=2" ] && ok "contamination counter sees wrapped absolute-path calls (and not a grep)" || bad "counter blind to wrapped calls: $(. "$H/no-cli-shim.sh"; cg_contamination "$T/wrapped.jsonl" 2>&1)"

: > "$STUB_LOG"
expect "g1 run reports contamination for every arm" 0 "contamination.*headless-cg.*leaked=0" -- runall CG_ARMS=g1
[ "$(grep -c 'REACH semble=- rem-graph=-' "$STUB_LOG")" = 3 ] && ok "all three arms ran with semble+rem-graph hidden from their PATH" || bad "arm PATH reach: $(grep REACH "$STUB_LOG")"

echo "[4b] a contaminated or dead arm is flagged, excluded, and fails the run"
expect "leaked CLI call: arm flagged CONTAMINATED, counter says leaked=1, run exits nonzero" nz "CONTAMINATED" -- runall CG_ARMS=cg STUB_LEAK=leak
grep -q "contamination \[headless-cg\]: blocked=0 leaked=1" "$T/last" && ok "counter reports leaked=1 for the wrapped call" || bad "counter line: $(grep contamination "$T/last")"
grep -q "INVALID arm(s): cg" "$T/last" && ok "invalid arm named in the final verdict" || bad "no INVALID verdict"
expect "denied attempt is fine: blocked=1 leaked=0, run exits 0" 0 "blocked=1 leaked=0" -- runall CG_ARMS=cg STUB_LEAK=denied
! grep -q CONTAMINATED "$T/last" && ok "a denied attempt is not contamination" || bad "denied attempt flagged"
expect "claude dying mid-run is RUN FAILED, not a clean arm" nz "RUN FAILED" -- runall CG_ARMS=cg STUB_FAIL=1

echo "[5] preflight: no semantic search for the rem-graph arm fails loudly and no arm runs"
# The model and chunk check asks the binary (`status --json`), so the stub's answer drives it here;
# [7] checks the same against the real binary's lookup and JSON.
OFF='{"enabled":false,"reason":"no model installed","chunkedFiles":0,"files":2}'
: > "$STUB_LOG"
expect "no model found by the binary: rem-graph arm refuses to run" nz "PREFLIGHT FAIL.*semantic search off.*no model installed" -- runall CG_ARMS=with STUB_SEMANTIC="$OFF"
expect "same for g1 (the missing model blocks ALL arms, not just its own)" nz "PREFLIGHT FAIL.*semantic search off" -- runall CG_ARMS=g1 STUB_SEMANTIC="$OFF"
[ ! -s "$STUB_LOG" ] && ok "no claude arm run was started after a failed preflight" || bad "an arm ran despite failed preflight"
expect "semantic-off arms don't ask for a model (cg)" 0 "headless-cg" -- runall CG_ARMS=cg STUB_SEMANTIC="$OFF"
expect "semantic-off arms don't ask for a model (2mcp)" 0 "headless-2mcp" -- runall CG_ARMS=2mcp STUB_STATUS_FAIL=1
expect "partial chunk coverage fails (part of the repo would answer graph-only)" nz "PREFLIGHT FAIL.*cover 1 of 2 files" -- \
  runall CG_ARMS=with STUB_SEMANTIC='{"enabled":true,"reason":null,"chunkedFiles":1,"files":2}'
expect "an empty index fails" nz "PREFLIGHT FAIL.*no files" -- runall CG_ARMS=with STUB_SEMANTIC='{"enabled":true,"reason":null,"chunkedFiles":0,"files":0}'
expect "a status without index.semantic (older build) fails" nz "PREFLIGHT FAIL.*no index.semantic" -- runall CG_ARMS=with STUB_SEMANTIC=null
expect "status itself failing fails" nz "PREFLIGHT FAIL.*status.*failed" -- runall CG_ARMS=with STUB_STATUS_FAIL=1
expect "model found, every file chunked: passes" 0 "headless-with" -- runall CG_ARMS=with
expect "an ambient REM_GRAPH_SEMANTIC=0 cannot turn the check (or the arm) off" 0 "headless-with" -- runall CG_ARMS=with REM_GRAPH_SEMANTIC=0
for a in 2mcp cg with without; do
  mv "$T/instr/$a.md" "$T/instr/$a.md.bak"
  expect "$a arm without its instructions file fails" nz "PREFLIGHT FAIL.*instructions.*$a" -- runall CG_ARMS=$a
  mv "$T/instr/$a.md.bak" "$T/instr/$a.md"
done
mv "$T/instr/cg.md" "$T/instr/cg.md.bak"; : > "$T/instr/cg.md"; : > "$STUB_LOG"
expect "an EMPTY instructions file is allowed (deliberately none)" 0 "headless-cg" -- runall CG_ARMS=cg
grep -q -- "--append-system-prompt" "$STUB_LOG" && bad "empty instructions still passed --append-system-prompt" || ok "empty instructions file: no --append-system-prompt"
mv "$T/instr/cg.md.bak" "$T/instr/cg.md"
expect "2mcp fails when a sample semble search fails" nz "PREFLIGHT FAIL.*semble" -- runall CG_ARMS=2mcp STUB_SEMBLE_FAIL=1
expect "cg arm doesn't run semble at all" 0 "headless-cg" -- runall CG_ARMS=cg STUB_SEMBLE_FAIL=1
# Rust layout (rem-graph-daemon/src/writer_lock.rs): writer.pid is an EMPTY kernel-lock file that
# persists after exit; the holder's pid lives in writer.json, which exists only while it is held.
: > "$T/repo/.rem-graph/writer.pid"
echo "{\"pid\":$$,\"mode\":\"direct\",\"startedAt\":1}" > "$T/repo/.rem-graph/writer.json"
expect "a live rem-graph writer on the repo blocks every arm" nz "PREFLIGHT FAIL.*writer.*pid $$" -- runall CG_ARMS=cg
sleep 0 & dead=$!; wait "$dead" 2>/dev/null; echo "{\"pid\":$dead,\"mode\":\"direct\",\"startedAt\":1}" > "$T/repo/.rem-graph/writer.json"
expect "a stale writer.json (dead pid, owner was killed) does not" 0 "headless-cg" -- runall CG_ARMS=cg
rm -f "$T/repo/.rem-graph/writer.json"
expect "an idle empty writer.pid alone (no writer.json) does not" 0 "headless-cg" -- runall CG_ARMS=cg
echo '{"pi' > "$T/repo/.rem-graph/writer.json"
expect "an unreadable writer.json blocks (fail closed, not 'free')" nz "PREFLIGHT FAIL.*writer.*pid unreadable" -- runall CG_ARMS=cg
echo '{"pid":1,"mode":"direct","startedAt":1}' > "$T/repo/.rem-graph/writer.json"
expect "a live writer owned by another user (pid 1, kill -0 says EPERM) blocks" nz "PREFLIGHT FAIL.*writer.*pid 1" -- runall CG_ARMS=cg
rm -f "$T/repo/.rem-graph/writer.pid" "$T/repo/.rem-graph/writer.json"
expect "missing index fails" nz "PREFLIGHT FAIL.*index" -- env PATH="$B:$PATH" CG_BIN="$B/rem-graph" AGENT_EVAL_OUT="$T/out" bash "$H/run-all.sh" "$T" q headless

echo "[6] tmux/interactive mode gets the same isolation (hook layer)"
# run-all.sh locates its siblings by its own path, so copy it beside a stub itrun.sh that logs what it was given
HX="$T/harness"; mkdir -p "$HX"; cp "$H/run-all.sh" "$H/no-cli-shim.sh" "$HX/"
printf '#!/usr/bin/env bash\necho "ITRUN $2 EXTRA=$CLAUDE_EXTRA_ARGS" >> "$STUB_LOG"\n' > "$HX/itrun.sh"
: > "$STUB_LOG"
env PATH="$B:$PATH" CG_BIN="$B/rem-graph" AGENT_EVAL_OUT="$T/outtmux" HF_HOME="$T/nohf" CG_ARMS=with \
  bash "$HX/run-all.sh" "$T/repo" q tmux >/dev/null 2>&1
for a in int-with int-without; do
  l="$(grep "^ITRUN $a " "$STUB_LOG")"
  case "$l" in *"--setting-sources project,local"*"--settings $T/outtmux/shim-$a/hook-settings.json"*) ok "$a: --setting-sources + that arm's own hook settings";; *) bad "$a extra args: $l";; esac
done
[ "$(printf '%s' "$(grep -c "^ITRUN" "$STUB_LOG")")" = 2 ] && ok "both interactive arms launched" || bad "interactive arms did not both launch"
bash -c 'printf "{\"tool_input\":{\"command\":\"semble search q\"}}" | bash "$0" | grep -q deny' "$T/outtmux/shim-int-with/no-cli-hook.sh" && ok "tmux hook denies semble" || bad "tmux hook does not deny"

echo "[7] contract with the REAL rem-graph binary (everything above uses a stub)"
# What run-all.sh relies on from the binary it launches: `serve --mcp --path` under the env the arm
# configs set, a rem_graph_explore tool, the writer.json the writer guard reads, and section headers
# parse-run.mjs can split. Free: no model call. Skipped (not failed) when no binary is built.
RB="${CG_REAL_BIN:-$H/../../target/release/rem-graph}"
if [ ! -x "$RB" ]; then
  echo "  skip no binary at $RB (cargo build --release, or set CG_REAL_BIN)"
else
  R="$T/real"; mkdir -p "$R/src"
  printf 'export function loadConfig() { return parseConfig("x") }\nexport function parseConfig(s: string) { return s }\n' > "$R/src/config.ts"
  printf 'import { loadConfig } from "./config"\nexport function main() { return loadConfig() }\n' > "$R/src/main.ts"
  (cd "$R" && git init -q . && git add -A && git -c user.email=t@t -c user.name=t commit -qm init) >/dev/null 2>&1
  expect "real: rem-graph init indexes the fixture" 0 "" -- "$RB" init "$R"
  preflight_real() { env PATH="$B:$PATH" HOME="$T/home" CG_BIN="$B/rem-graph" AGENT_EVAL_OUT="$T/outr" HF_HOME="$T/nohf" \
    CG_INSTR_DIR="$T/instr" CG_PREFLIGHT_ONLY=1 CG_ARMS=cg bash "$H/run-all.sh" "$R" q headless; }
  # Same command and env as the arm MCP configs run-all.sh writes (sg()), stdin held open on a FIFO.
  mkfifo "$T/mcp-in"
  REM_GRAPH_SEMANTIC=0 REM_GRAPH_NO_DAEMON=1 "$RB" serve --mcp --path "$R" <"$T/mcp-in" >"$T/mcp-out" 2>"$T/mcp-err" &
  srv=$!
  # <> not >: a plain write-end open blocks forever (or SIGPIPEs the script) when the server died
  # before opening its read end; holding both ends keeps the check reporting instead of hanging.
  exec 3<>"$T/mcp-in"
  printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t2-check","version":"0"}}}' \
    '{"jsonrpc":"2.0","method":"notifications/initialized"}' '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
    '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"rem_graph_explore","arguments":{"query":"loadConfig parseConfig"}}}' >&3
  for _ in $(seq 1 40); do jq -e 'select(.id==3)' "$T/mcp-out" >/dev/null 2>&1 && break; sleep 0.25; done
  jq -e 'select(.id==1) | .result.serverInfo' "$T/mcp-out" >/dev/null 2>&1 && ok "real: initialize answered over stdio" || bad "real: no initialize result ($(tail -2 "$T/mcp-err"))"
  jq -e 'select(.id==2) | [.result.tools[].name] | index("rem_graph_explore")' "$T/mcp-out" >/dev/null 2>&1 && ok "real: tools/list has rem_graph_explore" || bad "real: tools/list lacks rem_graph_explore"
  expect "real: run-all's writer guard sees the live server" nz "PREFLIGHT FAIL.*writer.*pid $srv" -- preflight_real
  jq -r 'select(.id==3) | .result.content[0].text' "$T/mcp-out" > "$T/explore.txt" 2>/dev/null
  # argv[1] is a dummy: parse-run.mjs runs its CLI when argv[1] is its own path.
  got="$(node -e 'import(process.argv[2]).then((m) => { const r = m.parseExploreCall(require("fs").readFileSync(process.argv[3], "utf8"));
    console.log(r.files.filter((f) => f.symbols.length).map((f) => f.path).sort().join(",")) })' t2 "$H/parse-run.mjs" "$T/explore.txt" 2>&1)"
  case "$got" in *src/config.ts*) ok "real: parse-run splits the explore response into file sections ($got)";; *) bad "real: parse-run found no sections with symbols in the explore response: '$got'";; esac
  exec 3>&-
  for _ in $(seq 1 40); do kill -0 "$srv" 2>/dev/null || break; sleep 0.25; done
  kill "$srv" 2>/dev/null; wait "$srv" 2>/dev/null
  expect "real: the guard frees once the server exits" 0 "preflight only" -- preflight_real
  # The rem-graph arm's model/chunk check reads the real binary's status JSON and model lookup.
  with_real() { env -u XDG_DATA_HOME -u HF_HUB_CACHE PATH="$B:$PATH" CG_BIN="$RB" AGENT_EVAL_OUT="$T/outr" \
    CG_INSTR_DIR="$T/instr" CG_PREFLIGHT_ONLY=1 CG_ARMS=with "$@" bash "$H/run-all.sh" "$R" q headless; }
  expect "real: no model anywhere the binary looks -> rem-graph arm refuses" nz "PREFLIGHT FAIL.*semantic search off.*no model installed" -- \
    with_real HOME="$T/home" HF_HOME="$T/nohf" REM_GRAPH_MODEL_PATH="$T/does/not/exist"
  if [ "$(REM_GRAPH_SEMANTIC=1 "$RB" status "$R" --json 2>/dev/null | jq -r '.index.semantic.enabled')" = true ]; then
    # A model is installed here, so `init` above chunked the fixture: the real check passes. Same
    # model env as the init; the fake HOME only hides the auto-memory the probe looks for.
    expect "real: installed model + fully chunked index -> rem-graph arm passes" 0 "preflight only" -- \
      with_real HOME="$T/home" HF_HOME="${HF_HOME:-$HOME/.cache/huggingface}" \
        XDG_DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}" REM_GRAPH_MODEL_PATH="${REM_GRAPH_MODEL_PATH:-}"
  else
    echo "  skip real: no installed model, so a passing rem-graph preflight is not checked against the real binary"
  fi
fi

if [ "${T2_REAL:-0}" = 1 ]; then
  echo "[real] probe against the installed claude"
  expect "real claude: global CLAUDE.md excluded" 0 "global CLAUDE.md excluded" -- \
    env CG_BIN="$B/rem-graph" AGENT_EVAL_OUT="$T/outreal" CG_INSTR_DIR="$T/instr" CG_PREFLIGHT_ONLY=1 CG_ARMS=cg \
        bash "$H/run-all.sh" "$T/repo" q headless
fi

echo; [ $FAIL -eq 0 ] && echo "T2 CHECK: PASS" || echo "T2 CHECK: $FAIL FAILED"
exit $((FAIL > 0))
