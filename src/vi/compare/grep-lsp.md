---
layout: page
title: RemGraph so với grep/ripgrep & LSP — RemGraph
description: So sánh vòng lặp grep/ripgrep và LSP với đồ thị mã nguồn xác định RemGraph 9 ms p50, Layer-Lens 3.0 MiB theo worktree và Terms Gate 17% → 96%.
pageClass: rg-home-page
aside: false
---

<script setup>
import { COMPARE_GREP_LSP_DATA } from "../../.vitepress/theme/components/home/pages/data/compare-grep-lsp";
</script>

<ComparePage :data="COMPARE_GREP_LSP_DATA" locale="vi" />
