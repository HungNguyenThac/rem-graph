---
description: "RemGraph guides and reference directory covering local installation, quick start, MCP agent setup, hooks, configuration, browser viewer, and CLI/MCP references."
---

# RemGraph documentation

[Install and verify your version](../../docs/site/en/guide/install.md), then initialize a project or wire up your coding agents from the repository root:

```sh
rem-graph init .
rem-graph status . -v
rem-graph install --target=auto --yes --init
```

The index lives in `.rem-graph/` inside your project. Press `/` or `⌘K` (`Ctrl+K`) in the top bar to search every guide, CLI subcommand, and MCP tool.

## Guide

<div class="rg-docs-grid">
<div class="rg-docs-card">

[What is RemGraph](../../docs/site/en/guide/what-is-rem-graph.md)

Architecture overview, deterministic parsing, hybrid local search, Terms, Flows, and Layer-Lens.

</div>
<div class="rg-docs-card">

[Install](../../docs/site/en/guide/install.md)

Prebuilt binaries for macOS, Linux, and Windows with SHA-256 verification and build attestation.

</div>
<div class="rg-docs-card">

[Quick start](../../docs/site/en/guide/quick-start.md)

Index a sample project and run `status`, `node`, `explore`, `search`, `callers`, and `impact`.

</div>
<div class="rg-docs-card">

[Coding agents](../../docs/site/en/guide/agents.md)

One-command project-local MCP setup, default guard hooks, embedded skill, and client activation.

</div>
<div class="rg-docs-card">

[Agent guard hooks](../../docs/site/en/guide/hooks.md)

Project-local `search-method-guard`, `large-read-guard` (with Markdown outlines), and `ponytail` across 4 clients.

</div>
<div class="rg-docs-card">

[Project terms](../../docs/site/en/guide/terms.md)

Map domain phrases and non-English vocabulary in `terms.json` to exact symbols for `explore` and `semantic`.

</div>
<div class="rg-docs-card">

[Business flows](../../docs/site/en/guide/flows.md)

Declare multi-step behaviors in `.rem-graph/flows/` (events, jobs, UI, tests) and surface them in every answer.

</div>
<div class="rg-docs-card">

[Layer-Lens (Worktrees)](../../docs/site/en/guide/layer-lens.md)

Branch-isolated child layers over one shared `main` index with `init --parent`, `sync --reanchor`, and `layers prune`.

</div>
<div class="rg-docs-card">

[Configuration](../../docs/site/en/guide/configuration.md)

Tune `.rem-graph/config.toml` (`[indexing]`, `[explore]`, `[node]`, `[terms]`, `[flows]`, `[daemon]`, `[layers]`).

</div>
<div class="rg-docs-card">

[Browser viewer](../../docs/site/en/guide/viewer.md)

Explore callers, type hierarchies, call flows, module maps, and dead code locally in your browser.

</div>
<div class="rg-docs-card">

[Keeping current](../../docs/site/en/guide/keeping-current.md)

Shared background daemon, file watching, manual `sync`, CI `affected` tests, and lock recovery.

</div>
</div>

## Reference

<div class="rg-docs-grid">
<div class="rg-docs-card">

[CLI reference](../../docs/cli.md)

Complete subcommand, flag, hook, and environment variable inventory for `rem-graph`.

</div>
<div class="rg-docs-card">

[MCP reference](../../docs/mcp.md)

All 12 MCP tools, skeleton/budget modes, Markdown document reading, stdio and HTTP transports.

</div>
<div class="rg-docs-card">

[Browser viewer reference](../../docs/ui.md)

Loopback HTTP API, live updates, security boundaries, and frontend development notes.

</div>
<div class="rg-docs-card">

[Supported languages](../../docs/languages.md)

38 code and template language IDs across 3 extraction tiers plus custom extension mappings.

</div>
<div class="rg-docs-card">

[Godot support](../../docs/godot.md)

Static GDScript, `.tscn`, `.tres`, `.gdshader`, and `rem-graph audit` resource verification.

</div>
<div class="rg-docs-card">

[Troubleshooting](../../docs/troubleshooting.md)

Fix slow indexing (`--debug`), hook/Node setup, `--global` rejection, locks/WAL, and WSL `/mnt/`.

</div>
</div>

## Architecture & benchmarks

<div class="rg-docs-grid">
<div class="rg-docs-card">

[Architecture](../../docs/architecture.md)

Workspace crate graph, indexing pipeline, daemon lifecycle, and determinism boundaries.

</div>
<div class="rg-docs-card">

[Data model](../../docs/data-model.md)

SQLite schema, FTS5 indexes, layered worktree storage, migrations, and connection policy.

</div>
<div class="rg-docs-card">

[Equivalence](../../docs/equivalence.md)

Node ID formulas, oracle tiers, byte-stable golden contracts, and regeneration rules.

</div>
<div class="rg-docs-card">

[Grammar manifest](../../docs/grammar-manifest.md)

Tree-sitter grammars, custom extractors, and `tree-sitter-md` document outline support.

</div>
<div class="rg-docs-card">

[Embedded extraction](../../docs/embedded-extraction.md)

How Vue, Svelte, Astro, Razor, Liquid, and MyBatis extractors map embedded regions to line numbers.

</div>
<div class="rg-docs-card">

[Benchmark methodology](../../docs/benchmark.md)

Pinned corpora, harness commands, A/B protocol, and reproducible evidence rules.

</div>
<div class="rg-docs-card">

[Benchmark results](../../docs/benchmark-results.md)

Current harness snapshot policy and checklist for publishing verified runs.

</div>
<div class="rg-docs-card">

[Benchmark comparison](../../docs/benchmark-comparison.md)

Latency, recall, Terms lift, and Layer-Lens comparison methodology and measured limits.

</div>
</div>

## More

<div class="rg-docs-grid">
<div class="rg-docs-card">

[FAQ](../../docs/site/en/reference/faq.md)

Answers to common questions on privacy, `.rem-graph/`, compact `status`, hooks, locks, and WSL.

</div>
<div class="rg-docs-card">

[Community](../../docs/site/en/reference/community.md)

Official GitHub Issues, release notes, self-service support, and contribution channels.

</div>
<div class="rg-docs-card">

[Privacy](../../docs/site/en/privacy.md)

Complete inventory of files RemGraph reads and writes, offline guarantees, and listening sockets.

</div>
<div class="rg-docs-card">

[Developers](../../docs/site/en/developers.md)

Build from source, workspace crates, core invariants, and docs-site workflow.

</div>
</div>
