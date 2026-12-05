# Enrollment review: evidence versus declaration

Frozen before the `flows show` change. `scripts/eval-flow-evidence.py` sets up
one project and scores three review decisions on one CLI JSON answer. Inspect
the guard in `policy.ts`, the `notify` event and the file-only test; exclude the
same-named guard in `other.ts`. Flag `audit` after its rename. The entry calls
the guard; the guard does not call `notify` just because the author wrote `via`.

Run the script with the baseline binary, a new directory and `--init`. Replay
with the new binary and the same directory, without `--init` or sync. Timing
is median wall time of 11 CLI processes after one warm-up (debug build); token
counts use cl100k_base on pretty-printed stdout. This is an evidence-availability
probe, not a human decision study or a production latency benchmark.

| Version                    | Roles correct/missed | Wrong guard labels | Drift found | True call identified | Unsupported calls | Tokens | ms/answer |
| -------------------------- | -------------------- | ------------------ | ----------- | -------------------- | ----------------- | ------ | --------- |
| Baseline `45d6bce`         | 3/0                  | 0                  | 1           | 0                    | 0                 | 291    | 13.36     |
| Explicit sources and calls | 3/0                  | 0                  | 1           | 1                    | 0                 | 405    | 13.72     |

One previously unsupported decision now has direct evidence, costing 114
additional output tokens. Role selection and drift detection did not improve.
The observed 0.36 ms difference is not a reliable latency effect. These results
do not justify expanding labels, seeding flows or changing retrieval ranking.
