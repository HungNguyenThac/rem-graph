---
layout: page
title: RemGraph vs grep/ripgrep & LSP — RemGraph
description: Compare blind multi-round grep/ripgrep and LSP cold starts against RemGraph 9 ms p50 deterministic graph queries, 3.0 MiB Layer-Lens worktrees, and 17% → 96% Terms Gate.
pageClass: rg-home-page
aside: false
---

<script setup>
import { COMPARE_GREP_LSP_DATA } from "../../.vitepress/theme/components/home/pages/data/compare-grep-lsp";
</script>

<ComparePage :data="COMPARE_GREP_LSP_DATA" locale="en" />
