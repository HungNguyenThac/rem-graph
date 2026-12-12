---
layout: page
title: RemGraph so với Vector-only Code RAG — RemGraph
description: So sánh RAG chỉ dùng vector cắt khúc với đồ thị gọi AST xác định RemGraph, Terms Gate (17% → 96%) và embedding ngoại tuyến 32 MB ở 9 ms p50.
pageClass: rg-home-page
aside: false
---

<script setup>
import { COMPARE_VECTOR_RAG_DATA } from "../../.vitepress/theme/components/home/pages/data/compare-vector-rag";
</script>

<ComparePage :data="COMPARE_VECTOR_RAG_DATA" locale="vi" />
