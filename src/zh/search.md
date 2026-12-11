---
layout: page
title: Terms Gate 术语网关与混合检索
description: 结合确定性 Terms Gate（命中率 17% → 96%）、BM25/FTS5 与 32 MB 离线词向量模型（potion-code-16M-v2），零 LLM 调用精准定位代码符号。
pageClass: rg-home-page
aside: false
---

<script setup>
import { SEARCH_DATA } from "../.vitepress/theme/components/home/pages/data/search";
</script>

<ProductPage :data="SEARCH_DATA" locale="zh" />
