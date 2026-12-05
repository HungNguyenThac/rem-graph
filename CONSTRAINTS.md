# Enterprise Development Constraints

Last reviewed: 2026-12-05

This repository is intended for enterprise development tooling. Changes must
preserve a system that is fast, efficient, secure, economical, reliable and
durable under repeated local and CI use. A green check is not sufficient when
the change weakens an invariant, hides an error or adds avoidable operational
cost.

## Floor

- Preserve deterministic graph output, stable identifiers and clean-index versus
  incremental-sync convergence.
- Fail closed at filesystem, process, MCP and configuration boundaries. Never
  widen project authority through fallbacks or silently continue after an
  integrity failure.
- Do not add secrets, network-dependent runtime behavior, unbounded work,
  disabled assertions, skipped tests or suppression directives to make a check
  pass.
- Keep public CLI, MCP, installer and on-disk state changes backward-compatible
  or document the migration and rollback path in the same change.
- Prefer bounded data structures and algorithms with explicit ownership,
  lifetime and cleanup. Every new cache, queue, retry, or background task must
  state its bound and failure behavior.

## Enforced Gates

| Dimension         | Rule                                                                                                        | Verification                                | Stage               |
| ----------------- | ----------------------------------------------------------------------------------------------------------- | ------------------------------------------- | ------------------- |
| Correctness       | Zero formatter, compiler, lint and test failures                                                            | `make check`                                | CI and before merge |
| Determinism       | Golden artifacts remain stable unless intentionally regenerated with evidence                               | golden tests and `scripts/regen-goldens.sh` | CI                  |
| Security          | Resolve dependency vulnerabilities reported by the existing audit; do not silence a finding to pass CI      | `cargo audit`                               | CI                  |
| Dependency safety | Lockfile changes are reviewed and each direct upgrade is isolated or justified                              | `git diff -- Cargo.lock`, CI                | review              |
| Reliability       | Tests cover error paths, cancellation, restart and stale-state behavior for changed lifecycle code          | focused Rust tests plus CI matrix           | review and CI       |
| Performance       | No unbounded traversal, fetch, retry or memory growth in a hot path; benchmark behavior-changing algorithms | focused benchmark or documented bound       | review              |
| Architecture      | Ownership boundaries remain explicit; feature logic does not leak into shared infrastructure                | code review against `AGENTS.md` invariants  | review              |
| Supply chain      | Actions remain pinned and documentation/site inputs are validated at the boundary                           | `make workflow-lint`, docs checks           | CI                  |

## Exceptions

Exceptions are temporary and must name an owner, remediation issue and expiry
date. An exception may describe existing debt; it must not lower a gate for new
code.

For a performance-sensitive change, state the workload (for example, symbols,
edges, or files changed per sync), expected time and space complexity, and
the alternative considered. Compare against the existing implementation on
the same corpus before claiming an improvement. Prefer the simpler option
when the difference is not material.
