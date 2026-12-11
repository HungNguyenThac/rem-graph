---
layout: page
title: Call-Graph & Execution Flow Tracing — RemGraph
description: Trace [entry] → [logic] → [store] call chains hop by hop with honest resolved vs. unresolved confidence signals and Layer-Lens branch diffing at 9 ms p50.
pageClass: rg-home-page
aside: false
---

<script setup>
import { EXECUTION_FLOW_TRACING_DATA } from "../.vitepress/theme/components/home/pages/data/execution-flow-tracing";
</script>

<UseCasePage :data="EXECUTION_FLOW_TRACING_DATA" locale="en" />
