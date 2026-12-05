#!/usr/bin/env bash
# With/without A/B (and optional interactive) eval for a rem-graph version on a
# repo. RemGraph is the ONLY variable: both arms launch claude with
# --strict-mcp-config — with = rem-graph-only MCP (pointed at $CG_BIN),
# without = empty MCP. Built-in Read/Grep/Bash stay available in both arms.
#
# Usage: run-all.sh <repo-path> "<question>" [headless|tmux|all]
#
# Each headless arm reports the three feedback metrics (parse-run.mjs prints all
# three under every run, and compare-arms.mjs puts the arms side by side at the
# end when both ran):
#   residual context occupancy (CG-7)  window still held by the arm's retrieval
#   explore sufficiency        (CG-8)  was the response ENOUGH — the agent's next act
#   allocation efficiency      (CG-9)  share of returned bytes the answer cited
# docs/benchmarks/agent-eval-feedback-metrics.md is the entry point; the three
# per-metric docs it links carry the caveats.
#
# MULTI-TURN: separate questions with "||" to run them as ONE session —
#   run-all.sh <repo> "How does X work?||Where is Y handled in that path?"
# Turn 1 runs normally; every later turn `--resume`s the same session, so the
# earlier turns' tool output is still in the window (that is the whole point:
# residual context occupancy, the cost a single-question run cannot see).
# Segments land in run-<label>.jsonl, run-<label>.t2.jsonl, … and parse-run.mjs
# stitches them back into one session.
#
# Env:   CG_BIN          rem-graph binary (default: command -v rem-graph)
#        AGENT_EVAL_OUT  output dir (default: /tmp/agent-eval)
#        MODEL / EFFORT  claude model/effort (default: sonnet / high — the
#                        standing A/B policy; see CLAUDE.md, don't raise)
set -uo pipefail

REPO="${1:?usage: run-all.sh <repo-path> \"<question>\" [headless|tmux|all]}"
Q="${2:?question required}"
MODE="${3:-headless}"

# Split "Q1||Q2||Q3" into turns (kept bash-3.2-safe: macOS ships 3.2).
TURNS=()
rest="$Q"
while [ "$rest" != "${rest#*||}" ]; do
  TURNS+=("${rest%%||*}")
  rest="${rest#*||}"
done
TURNS+=("$rest")
CG_BIN="${CG_BIN:-$(command -v rem-graph)}"
OUT="${AGENT_EVAL_OUT:-/tmp/agent-eval}"
HARNESS="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$OUT"
ARMS="${CG_ARMS:-both}"   # with|without|cg|2mcp|both(=with+without)|g1(=cg+2mcp+with)

# ---- preflight: any failure here means NO run is made (a failed run is not a data point)
die() { echo "PREFLIGHT FAIL: $*" >&2; exit 1; }

SEMBLE_BIN="${SEMBLE_BIN:-$(command -v semble)}"
# --- preflight. Cheap local checks first, the two claude calls (probe) last. Checks cover every arm that will run, and all of them pass
# before the first arm starts, so a missing prerequisite never yields a half-run set.
case "$ARMS" in
  both) ARMLIST="with without";; g1) ARMLIST="cg 2mcp with";;
  with|without|cg|2mcp) ARMLIST="$ARMS";;
  *) die "CG_ARMS must be with|without|cg|2mcp|both|g1 (got '$ARMS')";;
esac
has() { case " $ARMLIST " in *" $1 "*) return 0;; esac; return 1; }
[ -n "$CG_BIN" ] && [ -x "$CG_BIN" ] || die "no rem-graph binary (set CG_BIN to an executable; 'rem-graph' is not on PATH)"
case "$MODE" in headless|tmux|all) ;; *) die "mode must be headless|tmux|all (got '$MODE')";; esac
[ -d "$REPO/${REM_GRAPH_DIR:-.rem-graph}" ] || die "no ${REM_GRAPH_DIR:-.rem-graph} index at $REPO — index it first"

# Model + chunks: only the rem-graph arm ('with') runs semantic, so only it needs them. Ask the
# binary under test, under the env its arm server gets (REM_GRAPH_SEMANTIC=1), instead of guessing
# its lookup here: `status --json` reports whether it finds a model (REM_GRAPH_MODEL_PATH, the
# install dir, the PINNED HF snapshot) and how many files have chunks cut from their current
# content. Short of every file, part of the repo answers graph-only in the 'with' arm.
# ponytail: status checks that a model is found, not that it loads; a corrupt model shows up as
# chunkedFiles < files after the sync that tried it, which this also refuses.
if has with; then
  st="$(REM_GRAPH_SEMANTIC=1 "$CG_BIN" status "$REPO" --json 2>/dev/null)" \
    || die "'$CG_BIN status $REPO --json' failed — cannot tell whether the rem-graph arm has semantic search"
  sem="$(printf '%s' "$st" | jq -c '.index.semantic // empty' 2>/dev/null)"
  [ -n "$sem" ] || die "$CG_BIN status reports no index.semantic (a build before the chunk store?) — the rem-graph arm would silently run as plain CodeGraph"
  [ "$(printf '%s' "$sem" | jq -r '.enabled')" = true ] \
    || die "semantic search off for the rem-graph arm ($(printf '%s' "$sem" | jq -r '.reason // "no reason given"')) — it would silently run as plain CodeGraph"
  cov="$(printf '%s' "$sem" | jq -r '"\(.chunkedFiles) \(.files)"')"
  case "$cov" in
    "0 0") die "semantic chunks: the index at $REPO has no files" ;;
    *) [ "${cov% *}" = "${cov#* }" ] || die "semantic chunks cover ${cov% *} of ${cov#* } files at $REPO — run '$CG_BIN sync $REPO' with the model installed, then retry" ;;
  esac
fi

if has 2mcp; then
  [ -n "$SEMBLE_BIN" ] && [ -x "$SEMBLE_BIN" ] || die "no semble binary for the 2mcp arm (set SEMBLE_BIN)"
  # A semble that can't answer would make the baseline arm quietly worse (or download a model mid-run).
  [ -n "$("$SEMBLE_BIN" search "main entry point" "$REPO" --top-k 1 2>/dev/null)" ] || die "semble search returned nothing for a sample query at $REPO"
fi

# Every arm that will run needs its instructions file: the global CLAUDE.md that used to
# carry them is excluded, so a missing file would silently run that arm with none. An EMPTY
# file is the explicit way to say "this arm gets no instructions".
for a in $ARMLIST; do
  [ "$MODE" = tmux ] && break   # interactive arms don't take --append-system-prompt
  [ -f "${CG_INSTR_DIR:-/nonexistent}/$a.md" ] || die "no instructions for the '$a' arm: put them in \$CG_INSTR_DIR/$a.md (an empty file = deliberately none)"
done

# One live rem-graph MCP writer per project, and its daemon outlives a claude session
# (idle timeout 300s) while keeping the env it was SPAWNED with — so an arm that attaches to a
# predecessor's daemon would get that arm's REM_GRAPH_SEMANTIC. Every arm server below runs
# REM_GRAPH_NO_DAEMON=1 (own process, dies with the session); this check refuses to start (or
# to start the next arm) while any other writer is alive on $REPO.
# The Rust build keeps writer.pid as an EMPTY kernel-lock file that outlives its owner; the
# holder's pid is in writer.json, which exists only while the lock is held
# (crates/rem-graph-daemon/src/writer_lock.rs). So writer.json is the thing to read.
# ponytail: pid liveness, not the kernel lock (macOS has no flock(1)); a writer.json left by a
# killed owner whose pid was since reused would read as busy until removed. `ps -p` rather than
# `kill -0`: the latter answers EPERM for a live writer owned by another user, which reads as dead.
WRITER_JSON="$REPO/${REM_GRAPH_DIR:-.rem-graph}/writer.json"
writer_pid() { jq -r '.pid // empty' "$WRITER_JSON" 2>/dev/null; }
writer_free() {
  local p
  [ -f "$WRITER_JSON" ] || return 0
  p="$(writer_pid)"
  case "$p" in ''|*[!0-9]*) return 1;; esac   # present but unreadable: fail closed, never guess "free"
  ! ps -p "$p" >/dev/null 2>&1
}
writer_free || { wp="$(writer_pid)"; die "a live rem-graph MCP writer (pid ${wp:-unreadable}) already serves $REPO — stop it (rem-graph daemon / end that session), or remove $WRITER_JSON if it is unreadable: it would carry its own REM_GRAPH_SEMANTIC into the arms"; }

# D11 (CEO-S6-1): --setting-sources project,local must drop ~/.claude/CLAUDE.md while
# HOME and the login stay put. Proved on every invocation, not once: a positive
# control (no flag) must SEE the marker, then the isolated run must NOT. A probe whose
# control can't see the marker proves nothing, so that fails too.
# ponytail: marker = a line only in the author's global CLAUDE.md (override CG_PROBE_MARKER
# on another machine); a model answering NONE for the wrong reason is caught by the
# control, not ruled out. If the flag ever stops working, fall back to CLAUDE_CONFIG_DIR
# + ANTHROPIC_API_KEY per arm (design doc, Next Steps 2) — not built until needed.
MARKER="${CG_PROBE_MARKER:---max-snippet-lines}"
# Runs IN $REPO, like the arms: the project-keyed context (CLAUDE.md, auto-memory) is only
# there, so a probe from another cwd would prove nothing about it.
ask() { # ask <marker> [claude flags…]
  local m="$1"; shift
  (cd "$REPO" && claude -p "Look ONLY at the instructions, memory and context you were given at session start (not files, not tools). Does any of it contain the text $m ? If yes reply 'FOUND: ' plus that line verbatim. If no reply exactly NONE." \
    --model haiku --max-budget-usd 0.3 --tools "" "$@" </dev/null 2>&1)
}
claude --help 2>&1 | grep -q -- --setting-sources || die "this claude CLI has no --setting-sources"
claude --help 2>&1 | grep -q -- --append-system-prompt || die "this claude CLI has no --append-system-prompt"
claude --help 2>&1 | grep -q -- --strict-mcp-config || die "this claude CLI has no --strict-mcp-config"
case "$(ask "$MARKER")" in *FOUND*"$MARKER"*) ;; *) die "probe control cannot see $MARKER in the global CLAUDE.md, so the isolation probe would prove nothing (set CG_PROBE_MARKER to a line that exists there)";; esac
iso="$(ask "$MARKER" --setting-sources project,local)"
case "$iso" in *"$MARKER"*) die "LEAK: --setting-sources project,local still lets the global CLAUDE.md into context";; esac
# Silence is not isolation: an errored call (quota, login) also lacks the marker, so demand the positive NONE.
case "$iso" in *NONE*) ;; *) die "isolated probe gave no NONE answer (call failed?): ${iso:0:200}";; esac
echo "preflight: global CLAUDE.md excluded by --setting-sources project,local (control saw it, isolated run did not)"
# Auto-memory is keyed on the repo's path, not on a setting source: if this repo has one, it is
# a second user-scope channel. Same two-step proof, with a title from its index as the marker.
# ponytail: path key = non-alphanumerics -> '-' (as Claude Code names it; very long paths are
# hashed instead and would simply skip this probe). Only the first index title is probed.
mem="${CLAUDE_CONFIG_DIR:-$HOME/.claude}/projects/$(cd "$REPO" && pwd -P | sed 's/[^A-Za-z0-9]/-/g')/memory/MEMORY.md"
MEMARK=""; [ -f "$mem" ] && MEMARK="$(grep -m1 -oE '\[[^]]{6,}\]' "$mem" | tr -d '[]')"
if [ -n "$MEMARK" ]; then
  case "$(ask "$MEMARK")" in
    *FOUND*) iso="$(ask "$MEMARK" --setting-sources project,local)"
             case "$iso" in *FOUND*) die "LEAK: --setting-sources project,local still lets $REPO's auto-memory into context";; esac
             case "$iso" in *NONE*) ;; *) die "isolated memory probe gave no NONE answer (call failed?): ${iso:0:200}";; esac
             echo "preflight: auto-memory of $REPO excluded too (control saw it, isolated run did not)";;
    *) echo "preflight: $REPO's auto-memory is not in a claude -p context (control cannot see it) — no channel to leak";;
  esac
fi

[ -z "${CG_PREFLIGHT_ONLY:-}" ] || { echo "preflight only — stopping"; exit 0; }

# Neutralize any ambient RemGraph prompt-hook (~/.claude) in BOTH arms:
# the hook injects rem-graph context into every prompt, which contaminates
# the without-arm (free structural context) and double-counts the with-arm.
# The A/B's only variable must be the MCP server wired below.
export REM_GRAPH_NO_PROMPT_HOOK=1

# Hide the rem-graph AND semble CLIs from EVERY arm, so the only way to reach either is
# the MCP server wired below — which is what makes the MCP wiring the A/B's single
# variable. Two layers (sanitized PATH + a PreToolUse hook that blocks absolute-path
# invocations), both in no-cli-shim.sh, which ab-new-vs-baseline.sh shares; the
# reasoning and the incident that forced each layer are documented there. Set up
# per arm inside headless() (own dir each), so no arm's shim can loosen or tighten
# another's. Sets $ARM_PATH and $ARM_SETTINGS, aborts if a layer fails its probe.
. "$HARNESS/no-cli-shim.sh"


# MCP config files (path form avoids inline-JSON quoting through tmux). Servers are
# launched by ABSOLUTE path: the arm's PATH has the CLIs shimmed out (no-cli-shim.sh).
# The 2mcp arm's "CodeGraph" half is this same rem-graph build, not the global
# codegraph, so the arms differ only in what the doc says they differ in and the
# global ~/.codegraph stays untouched.
# REM_GRAPH_SEMANTIC is set explicitly in EVERY rem-graph server's env (D13): 0 = the
# CodeGraph-alone control and the 2mcp baseline's CodeGraph half; 1 = the rem-graph arm.
# Explicit "1" (not unset) so an ambient REM_GRAPH_SEMANTIC=0 in the caller's shell can't
# silently turn the treatment arm into the control. REM_GRAPH_NO_DAEMON=1 likewise: no
# shared daemon, so no arm can inherit another's env through a daemon it left running.
sg() { jq -n --arg c "$CG_BIN" --arg r "$REPO" --arg sem "$1" \
  '{rem-graph:{command:$c,args:["serve","--mcp","--path",$r],env:{REM_GRAPH_SEMANTIC:$sem,REM_GRAPH_NO_DAEMON:"1"}}}'; }
{ jq -n --argjson sg "$(sg 1)" '{mcpServers:$sg}' > "$OUT/mcp-rem-graph.json" \
  && jq -n --argjson sg "$(sg 0)" '{mcpServers:$sg}' > "$OUT/mcp-cg.json" \
  && jq -n --argjson sg "$(sg 0)" --arg s "$SEMBLE_BIN" '{mcpServers:($sg + {semble:{command:$s,args:[]}})}' > "$OUT/mcp-2mcp.json" \
  && echo '{"mcpServers":{}}' > "$OUT/mcp-empty.json"; } || { echo "cannot write the MCP configs into $OUT" >&2; exit 1; }

echo "###### rem-graph: $CG_BIN"
echo "###### repo:      $REPO"
echo "###### turns:     ${#TURNS[@]}"
for t in "${TURNS[@]}"; do echo "######   - $t"; done
echo

# Pull the session id out of a segment's result event so the next turn can
# --resume it (rather than minting a --session-id, which needs a valid uuid).
session_id_of() {
  node -e '
    const fs=require("fs");
    for (const l of fs.readFileSync(process.argv[1],"utf8").split("\n").reverse()) {
      if (!l) continue; let e; try { e=JSON.parse(l) } catch { continue }
      if (e.session_id) { console.log(e.session_id); break }
    }' "$1" 2>/dev/null
}

# Headless arm: claude -p with stream-json -> exact tool sequence + tokens/cost
# + residual context occupancy. One session, one segment file per turn.
headless() {
  local label="$1" cfg="$2" arm="$3"
  # Per-arm instructions (--append-system-prompt) from $CG_INSTR_DIR/<arm>.md. The
  # global CLAUDE.md that used to carry them is excluded below, so this is the only way in.
  local instr=()
  [ -s "${CG_INSTR_DIR:-/nonexistent}/$arm.md" ] && instr=(--append-system-prompt "$(cat "$CG_INSTR_DIR/$arm.md")")   # preflight guarantees the file exists; empty = none on purpose
  # The previous arm's server must be gone before this one starts (see writer_free above).
  local _; for _ in $(seq 1 20); do writer_free && break; sleep 0.5; done
  writer_free || { echo "ABORT [$label]: another rem-graph MCP writer is still alive on $REPO" >&2; return 1; }
  cg_no_cli_setup "$OUT/shim-$arm" rem-graph semble || exit 1
  echo "############################## HEADLESS [$label] ##############################"
  local sid="" seg=0 out="" files=() rc bad=0
  : > "$OUT/run-$label.err"
  for q in "${TURNS[@]}"; do
    seg=$((seg + 1))
    out="$OUT/run-$label.jsonl"
    [ "$seg" -gt 1 ] && out="$OUT/run-$label.t$seg.jsonl"
    local resume=()
    [ -n "$sid" ] && resume=(--resume "$sid")
    ( cd "$REPO" && PATH="$ARM_PATH" claude -p "$q" \
        --output-format stream-json --verbose \
        --permission-mode bypassPermissions \
        --model "${MODEL:-sonnet}" --effort "${EFFORT:-high}" \
        --max-budget-usd 4 \
        --strict-mcp-config --mcp-config "$cfg" \
        --setting-sources project,local \
        --settings "$ARM_SETTINGS" \
        ${instr[@]+"${instr[@]}"} \
        ${resume[@]+"${resume[@]}"} \
        </dev/null > "$out" 2>>"$OUT/run-$label.err" )
    rc=$?
    echo "exit $rc -> $out ($(wc -l < "$out" | tr -d ' ') lines) [turn $seg/${#TURNS[@]}]"
    files+=("$out")
    # A run that died (nonzero exit, or no result event) is not a data point, and an empty
    # file would otherwise read as "contamination 0".
    if [ "$rc" -ne 0 ] || ! grep -q '"type":"result"' "$out" 2>/dev/null; then
      echo "!! [$label] RUN FAILED (exit $rc, no result event in $out)"; bad=1
    fi
    sid="$(session_id_of "$out")"
    if [ -z "$sid" ] && [ "$seg" -lt "${#TURNS[@]}" ]; then
      echo "  WARN: no session_id in $out — later turns would start a FRESH context; stopping this arm"
      break
    fi
  done
  tail -2 "$OUT/run-$label.err" 2>/dev/null
  # Contamination = CLI calls that RETURNED output. Blocked attempts are fine (no output
  # reached the window); leaked must be 0 or the arm is not measuring what it claims.
  local c; c="$(cg_contamination "${files[@]}" 2>&1)"
  echo "contamination [$label]: $c"
  case "$c" in *"leaked=0") ;; *) echo "!! [$label] CONTAMINATED: a rem-graph/semble CLI call returned output through Bash (or the counter failed)"; bad=1;; esac
  node "$HARNESS/parse-run.mjs" "${files[@]}" 2>&1 || true
  echo
  return $bad
}

if [ "$MODE" = headless ] || [ "$MODE" = all ]; then
  labels=()
  for a in $ARMLIST; do
    case "$a" in with) cfg=mcp-rem-graph.json;; without) cfg=mcp-empty.json;; *) cfg="mcp-$a.json";; esac
    # An invalid arm (failed or contaminated) stays out of the comparison and fails the run.
    if headless "headless-$a" "$OUT/$cfg" "$a"; then labels+=("headless-$a"); else INVALID="${INVALID:+$INVALID }$a"; fi
  done
  # Per-arm blocks above say WHY a number moved; this says whether it moved at all.
  [ "${#labels[@]}" -eq 0 ] || node "$HARNESS/compare-arms.mjs" "$OUT" "${labels[@]}" 2>&1 || true
fi

if [ "$MODE" = tmux ] || [ "$MODE" = all ]; then
  # itrun.sh types `claude …` into a fresh tmux shell, which owns its own PATH, so only the
  # hook layer (--settings) reaches an interactive arm; it denies by command text, so it
  # catches `semble …` by name as well as by absolute path.
  # ponytail: no PATH shim and no contamination count in tmux mode. Upgrade: let itrun.sh
  # take an env prefix for the claude line, then reuse cg_no_cli_setup's $ARM_PATH.
  for a in with without; do
    case "$a" in with) cfg=mcp-rem-graph.json;; without) cfg=mcp-empty.json;; esac
    cg_no_cli_setup "$OUT/shim-int-$a" rem-graph semble || exit 1
    echo "############################## INTERACTIVE [$a] ##############################"
    CLAUDE_EXTRA_ARGS="--model ${MODEL:-sonnet} --effort ${EFFORT:-high} --strict-mcp-config --mcp-config $OUT/$cfg --setting-sources project,local --settings $ARM_SETTINGS" \
      bash "$HARNESS/itrun.sh" "$REPO" "int-$a" "${TURNS[0]}" 2>&1 || echo "[itrun $a failed]"
    echo
  done
fi
echo "############################## RUN-ALL COMPLETE ##############################"
[ -z "${INVALID:-}" ] || { echo "!! INVALID arm(s): $INVALID — their numbers must not be used" >&2; exit 1; }
