---
layout: page
title: Terms Gate & Hybrid Search — Offline Semantic + Call Graph
description: Combine deterministic Terms Gate (17% to 96% hit rate), SQLite BM25/FTS5, and 32 MB offline static embeddings (potion-code-16M-v2) with zero LLM calls.
pageClass: rg-home-page
aside: false
---

<script setup>
import { SEARCH_DATA } from "../.vitepress/theme/components/home/pages/data/search";
</script>

<ProductPage :data="SEARCH_DATA" locale="en" />
