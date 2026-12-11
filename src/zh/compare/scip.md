---
layout: page
title: RemGraph 对比 Sourcegraph / SCIP — RemGraph
description: 对比依赖 CI 编译器导出的 Sourcegraph / SCIP 快照与零编译本机 RemGraph：38 种 tree-sitter 提取器、8.1 s / 3.0 MiB Layer-Lens 与 9 ms p50。
pageClass: rg-home-page
aside: false
---

<script setup>
import { COMPARE_SCIP_DATA } from "../../.vitepress/theme/components/home/pages/data/compare-scip";
</script>

<ComparePage :data="COMPARE_SCIP_DATA" locale="zh" />
