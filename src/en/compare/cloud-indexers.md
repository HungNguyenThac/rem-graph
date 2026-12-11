---
layout: page
title: RemGraph vs Cloud Code Indexers — RemGraph
description: "Compare remote cloud code indexers and sync lag against 100% air-gapped local RemGraph: 9 ms p50 queries, 8.1 s / 3.0 MiB Layer-Lens worktrees, and zero egress."
pageClass: rg-home-page
aside: false
---

<script setup>
import { COMPARE_CLOUD_INDEXERS_DATA } from "../../.vitepress/theme/components/home/pages/data/compare-cloud-indexers";
</script>

<ComparePage :data="COMPARE_CLOUD_INDEXERS_DATA" locale="en" />
