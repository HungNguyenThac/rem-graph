---
layout: page
title: 确定性代码 GraphRAG — RemGraph
description: Terms Gate + 32 MB 离线词向量（potion-code-16M-v2）+ 9 ms p50 确定性调用图遍历，单次往返返回原文代码上下文，零 LLM 调用。
pageClass: rg-home-page
aside: false
---

<script setup>
import { GRAPHRAG_DATA } from "../.vitepress/theme/components/home/pages/data/graphrag";
</script>

<UseCasePage :data="GRAPHRAG_DATA" locale="zh" />
