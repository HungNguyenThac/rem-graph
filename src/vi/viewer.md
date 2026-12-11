---
layout: page
title: RemGraph Viewer UI — Trình xem Symbol, Flow & Bản đồ kiến trúc
description: Trình xem Svelte cục bộ trên 127.0.0.1 (REM_GRAPH_UI=1 rem-graph ui) hiển thị chuỗi gọi Symbol, Business Flow, Bản đồ kiến trúc và Dead Code.
pageClass: rg-home-page
aside: false
---

<script setup>
import { VIEWER_DATA } from "../.vitepress/theme/components/home/pages/data/viewer";
</script>

<ProductPage :data="VIEWER_DATA" locale="vi" />
