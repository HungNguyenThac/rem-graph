"""Replay the enrollment edit on one index. Usage: script BIN FIXTURE [--init].

Use a fresh directory with --init for baseline, then omit --init for replay.
Score only explicit evidence in the answer; do not infer a call from order.
Requires tiktoken for output tokens; timing includes process launch.
"""

import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time

import tiktoken

binary, root = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()


def run(*args):
    return subprocess.check_output([binary, *args], cwd=root, text=True, env={
        **os.environ, "REM_GRAPH_NO_DAEMON": "1", "REM_GRAPH_NO_WATCH": "1", "REM_GRAPH_SEMANTIC": "0"})


if sys.argv[3:] == ["--init"]:
    root.mkdir()  # Never overwrite a user's project.
    (root / "policy.ts").write_text("export function allowed() { return true; }\n")
    (root / "other.ts").write_text("export function allowed() { return false; }\n")
    (root / "join.ts").write_text("import { allowed } from './policy';\nexport function enroll() { return allowed(); }\n")
    event = root / "event.ts"
    event.write_text("export function notify() {}\nexport function audit() {}\n")
    run("init", ".")
    event.write_text("export function notify() {}\nexport function logAudit() {}\n")
    run("sync", ".")
    (root / "enroll.spec.ts").touch()  # Present on disk, never indexed.
    flows = root / ".rem-graph/flows"
    flows.mkdir(exist_ok=True)
    (flows / "join.json").write_text(json.dumps({"id":"join", "title":"Enrollment", "description":"Admit a student.", "steps":[
        {"role":"entry", "symbol":"enroll"}, {"role":"guard", "symbol":"allowed", "file":"policy.ts"},
        {"role":"event", "symbol":"notify", "via":"enrollment.created"}, {"role":"test", "file":"enroll.spec.ts"},
        {"role":"logic", "symbol":"audit"}]}))

# One review answer, three decisions: which guard/event/test to inspect, which
# declaration drifted, and which direct call can be claimed from the index?
times = []
for i in range(12):
    start = time.perf_counter()
    answer = run("flows", "show", "join", "--json", "-p", ".")
    if i:
        times.append(1000 * (time.perf_counter() - start))
data = json.loads(answer)
entry, guard, event, test, stale = data["steps"]
locations = lambda step: {loc["file"] for loc in step["locations"]}
roles = [guard["role"] == "guard" and locations(guard) == {"policy.ts"},
         event["role"] == "event" and locations(event) == {"event.ts"},
         test["role"] == "test" and test["file"] == "enroll.spec.ts" and test["status"] == "ok"]
calls = {(e["fromStep"], e["toStep"]) for e in data.get("observedCalls", [])}
print(json.dumps({"rolesCorrect":sum(roles), "rolesMissed":3-sum(roles),
                  "wrongGuardLabels":int("other.ts" in locations(guard)), "driftDetected":stale["status"] == "missing",
                  "confirmedCallIdentified":(1,2) in calls, "unsupportedCalls":len(calls - {(1,2)}),
                  "tokens_cl100k":len(tiktoken.get_encoding("cl100k_base").encode(answer)),
                  "median_cli_ms":round(statistics.median(times),2)}))
