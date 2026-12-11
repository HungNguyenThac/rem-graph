---
layout: page
title: RemGraph so với Cloud Code Indexers — RemGraph
description: "So sánh công cụ lập index đám mây phải tải mã lên với RemGraph 100% cục bộ air-gapped: truy vấn 9 ms p50, Layer-Lens 8.1 s / 3.0 MiB và không xuất dữ liệu."
pageClass: rg-home-page
aside: false
---

<script setup>
import { COMPARE_CLOUD_INDEXERS_DATA } from "../../.vitepress/theme/components/home/pages/data/compare-cloud-indexers";
</script>

<ComparePage :data="COMPARE_CLOUD_INDEXERS_DATA" locale="vi" />
