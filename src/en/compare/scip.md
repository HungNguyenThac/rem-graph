---
layout: page
title: RemGraph vs Sourcegraph / SCIP — RemGraph
description: "Compare CI-compiled Sourcegraph / SCIP snapshots against zero-build local RemGraph: 38 tree-sitter extractors, 8.1 s / 3.0 MiB Layer-Lens worktrees, and 9 ms p50 MCP."
pageClass: rg-home-page
aside: false
---

<script setup>
import { COMPARE_SCIP_DATA } from "../../.vitepress/theme/components/home/pages/data/compare-scip";
</script>

<ComparePage :data="COMPARE_SCIP_DATA" locale="en" />
