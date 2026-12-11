---
layout: page
title: RemGraph so với Sourcegraph / SCIP — RemGraph
description: "So sánh bản chụp .scip biên dịch trên CI của Sourcegraph với RemGraph cục bộ không cần build: 38 trình trích xuất tree-sitter, Layer-Lens 8.1 s / 3.0 MiB và 9 ms p50."
pageClass: rg-home-page
aside: false
---

<script setup>
import { COMPARE_SCIP_DATA } from "../../.vitepress/theme/components/home/pages/data/compare-scip";
</script>

<ComparePage :data="COMPARE_SCIP_DATA" locale="vi" />
