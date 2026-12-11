---
layout: page
title: Dead-Code, Cycles & Regression Risk Detection — RemGraph
description: Catch multi-hop blast radius (9 ms p50), import cycles, unreferenced symbols, orphan Godot resources, and exact affected CI tests deterministically.
pageClass: rg-home-page
aside: false
---

<script setup>
import { RISK_DEAD_CODE_DATA } from "../.vitepress/theme/components/home/pages/data/risk-and-dead-code";
</script>

<UseCasePage :data="RISK_DEAD_CODE_DATA" locale="en" />
