---
layout: page
title: RemGraph vs Vector-only Code RAG — RemGraph
description: Compare chunk-and-embed Vector-only Code RAG against RemGraph deterministic AST call edges, Terms Gate (17% → 96%), and 32 MB offline embeddings at 9 ms p50.
pageClass: rg-home-page
aside: false
---

<script setup>
import { COMPARE_VECTOR_RAG_DATA } from "../../.vitepress/theme/components/home/pages/data/compare-vector-rag";
</script>

<ComparePage :data="COMPARE_VECTOR_RAG_DATA" locale="en" />
