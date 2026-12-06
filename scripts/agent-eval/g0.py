"""G0 (design T6): score rem-graph on Semble's benchmark with Semble's own metric.

Run from the Semble checkout so its `benchmarks` package and `semble` import:

    cd semble && uv run python ../rem-graph/scripts/agent-eval/g0.py \
        --bin ../rem-graph/target/release/rem-graph --out /tmp/g0.jsonl [--repo flask]

Per query it records NDCG@10 for four rankings, all scored by Semble's
`target_matches_location` + `ndcg_at_k` (the body of `metrics.target_rank`):
  port    top-10 chunks of rem-graph's port of Semble search (same unit as 0.855)
  seeds   the roots `explore` starts from (<= 8 symbols), semantic on
  graph   the roots with REM_GRAPH_SEMANTIC=0 (CodeGraph name search, the baseline)
  semble  real `semble` top-10 chunks on the same checkout (parity reference)
plus the top-10 overlap of port vs semble and the classifier route.
"""

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

from benchmarks.data import Target, Task, grouped_tasks, load_filtered_tasks, target_matches_location
from benchmarks.metrics import ndcg_at_k

TOP_K = 10


def rank_of(locs: list[tuple[str, int, int]], target: Target) -> int | None:
    """metrics.target_rank over (path, start, end) instead of SearchResult."""
    for i, (path, start, end) in enumerate(locs, 1):
        if target_matches_location(path, start, end, target):
            return i
    return None


def ndcg10(locs: list[tuple[str, int, int]], task: Task) -> float:
    ranks = [r for t in task.all_relevant if (r := rank_of(locs, t)) is not None]
    return ndcg_at_k(ranks, len(task.all_relevant), TOP_K)


def probe(bin_: str, root: Path, queries: list[str], semantic: bool) -> list[dict]:
    env = {**os.environ, "REM_GRAPH_NO_DAEMON": "1", "REM_GRAPH_NO_WATCH": "1"}
    env.pop("REM_GRAPH_SEMANTIC", None)
    if not semantic:
        env["REM_GRAPH_SEMANTIC"] = "0"
    # One query per line: flatten any newline so lines stay aligned with tasks.
    stdin = "".join(q.replace("\n", " ") + "\n" for q in queries)
    out = subprocess.run(
        [bin_, "probe", "-p", str(root), "--top-k", str(TOP_K)],
        input=stdin, capture_output=True, text=True, env=env, check=True,
    ).stdout.splitlines()
    assert len(out) == len(queries), f"probe returned {len(out)} lines for {len(queries)} queries"
    return [json.loads(line) for line in out]


def locs(items: list[dict]) -> list[tuple[str, int, int]]:
    return [(i["path"], i["start"], i["end"]) for i in items]


def run_repo(bin_: str, spec, tasks: list[Task], with_semble: bool) -> list[dict]:
    root = spec.benchmark_dir
    if not (root / ".rem-graph").exists():
        subprocess.run([bin_, "init", str(root)], check=True, capture_output=True,
                       env={**os.environ, "REM_GRAPH_NO_DAEMON": "1", "REM_GRAPH_NO_WATCH": "1"})
    queries = [t.query for t in tasks]
    on = probe(bin_, root, queries, semantic=True)
    off = probe(bin_, root, queries, semantic=False)
    semble = None
    if with_semble:
        from semble import SembleIndex

        index = SembleIndex.from_path(root)
        semble = [
            [(r.chunk.file_path, r.chunk.start_line, r.chunk.end_line) for r in index.search(q, top_k=TOP_K)]
            for q in queries
        ]
    records = []
    for i, task in enumerate(tasks):
        port, seeds, graph = locs(on[i]["chunks"]), locs(on[i]["roots"]), locs(off[i]["roots"])
        rec = {
            "repo": spec.name, "language": spec.language, "category": task.category, "query": task.query,
            "route": on[i]["route"],
            "port": ndcg10(port, task), "seeds": ndcg10(seeds, task), "graph": ndcg10(graph, task),
        }
        if semble is not None:
            ref = semble[i]
            rec["semble"] = ndcg10(ref, task)
            rec["overlap"] = len(set(port) & set(ref)) / len(ref) if ref else (1.0 if not port else 0.0)
        records.append(rec)
    return records


def mean(xs: list[float]) -> float:
    return sum(xs) / len(xs) if xs else float("nan")


def summarize(records: list[dict]) -> None:
    if not records:
        print("no records to summarize", file=sys.stderr)
        return
    groups = {
        "all": records,
        "nl/mixed": [r for r in records if r["category"] != "symbol"],
        **{c: [r for r in records if r["category"] == c] for c in ("symbol", "semantic", "architecture")},
    }
    # A resumed file may mix runs with and without --no-semble: report a
    # column only when every record has it.
    cols = [c for c in ("port", "seeds", "graph", "semble", "overlap") if all(c in r for r in records)]
    print(f"{'set':<14}{'n':>6}" + "".join(f"{c:>10}" for c in cols), file=sys.stderr)
    for name, rs in groups.items():
        if rs:
            print(f"{name:<14}{len(rs):>6}" + "".join(f"{mean([r[c] for r in rs]):>10.4f}" for c in cols),
                  file=sys.stderr)
    want = {"symbol": "symbol", "semantic": "nl", "architecture": "nl"}
    for cat, route in want.items():
        rs = groups[cat]
        if rs:
            ok = sum(r["route"] == route for r in rs)
            print(f"route {cat:<13}-> {route:<7} {ok}/{len(rs)} = {ok / len(rs):.3f}", file=sys.stderr)
    if "semble" in cols:
        delta = mean([r["port"] for r in records]) - mean([r["semble"] for r in records])
        ov = mean([r["overlap"] for r in records])
        verdict = "PASS" if abs(delta) <= 0.02 and ov >= 0.8 else "FAIL"
        print(f"parity: dNDCG@10={delta:+.4f} (<=0.02) overlap={ov:.3f} (>=0.8) -> {verdict}", file=sys.stderr)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--bin", required=True)
    ap.add_argument("--out", required=True, type=Path, help="per-query JSONL; existing repos are kept (resume)")
    ap.add_argument("--repo", action="append", default=[])
    ap.add_argument("--no-semble", action="store_true", help="skip the real-semble parity reference")
    ap.add_argument("--skip-language", action="append", default=[],
                    help="leave out a language rem-graph does not index (the G0 gate skips bash, zig, elixir, haskell)")
    args = ap.parse_args()

    specs, tasks = load_filtered_tasks(args.repo or None, None)
    tasks = [t for t in tasks if t.language not in args.skip_language]
    done: list[dict] = []
    if args.out.exists():
        done = [json.loads(line) for line in args.out.read_text().splitlines() if line]
    finished = {r["repo"] for r in done}
    with args.out.open("a") as fh:
        for repo, repo_tasks in sorted(grouped_tasks(tasks).items()):
            if repo in finished:
                continue
            print(f"{repo} ({len(repo_tasks)} queries)", file=sys.stderr, flush=True)
            recs = run_repo(args.bin, specs[repo], repo_tasks, not args.no_semble)
            fh.writelines(json.dumps(r) + "\n" for r in recs)
            fh.flush()
            done += recs
    summarize([r for r in done if (not args.repo or r["repo"] in args.repo)
               and r["language"] not in args.skip_language])


if __name__ == "__main__":
    main()
