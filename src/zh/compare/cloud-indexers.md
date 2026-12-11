---
layout: page
title: RemGraph 对比云端代码索引 — RemGraph
description: 对比需要上传私有源码的云端代码索引与 100% 离线本机 RemGraph：9 ms p50、8.1 s / 3.0 MiB Layer-Lens 工作树隔离、0 LLM 调用。
pageClass: rg-home-page
aside: false
---

<script setup>
import { COMPARE_CLOUD_INDEXERS_DATA } from "../../.vitepress/theme/components/home/pages/data/compare-cloud-indexers";
</script>

<ComparePage :data="COMPARE_CLOUD_INDEXERS_DATA" locale="zh" />
