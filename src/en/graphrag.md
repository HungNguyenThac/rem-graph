---
layout: page
title: Deterministic Code GraphRAG — RemGraph
description: Terms Gate + 32 MB offline embeddings (potion-code-16M-v2) + deterministic 9 ms p50 call-graph traversal in one round-trip with zero LLM calls.
pageClass: rg-home-page
aside: false
---

<script setup>
import { GRAPHRAG_DATA } from "../.vitepress/theme/components/home/pages/data/graphrag";
</script>

<UseCasePage :data="GRAPHRAG_DATA" locale="en" />
