---
layout: page
title: 调用图与执行流追踪 — RemGraph
description: 逐跳追踪 [entry] → [logic] → [store] 调用链，透明区分 resolved_refs 与动态分发，并用 Layer-Lens 在 9 ms p50 内对比多工作树分支差异。
pageClass: rg-home-page
aside: false
---

<script setup>
import { EXECUTION_FLOW_TRACING_DATA } from "../.vitepress/theme/components/home/pages/data/execution-flow-tracing";
</script>

<UseCasePage :data="EXECUTION_FLOW_TRACING_DATA" locale="zh" />
