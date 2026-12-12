---
layout: page
title: RemGraph 对比纯向量 Code RAG — RemGraph
description: 对比按块余弦近似检索的纯向量 Code RAG 与 RemGraph 确定性 AST 调用图、Terms Gate（17% → 96%）及 32 MB 离线词向量。
pageClass: rg-home-page
aside: false
---

<script setup>
import { COMPARE_VECTOR_RAG_DATA } from "../../.vitepress/theme/components/home/pages/data/compare-vector-rag";
</script>

<ComparePage :data="COMPARE_VECTOR_RAG_DATA" locale="zh" />
