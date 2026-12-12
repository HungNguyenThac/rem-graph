---
layout: page
title: RemGraph 对比 grep/ripgrep 与 LSP — RemGraph
description: 对比多轮盲目 grep/LSP 与 RemGraph 9 ms p50 单次确定性代码图谱、3.0 MiB Layer-Lens 多工作树隔离与 17% → 96% Terms Gate。
pageClass: rg-home-page
aside: false
---

<script setup>
import { COMPARE_GREP_LSP_DATA } from "../../.vitepress/theme/components/home/pages/data/compare-grep-lsp";
</script>

<ComparePage :data="COMPARE_GREP_LSP_DATA" locale="zh" />
