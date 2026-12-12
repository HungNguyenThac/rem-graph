---
layout: page
title: RemGraph 浏览器查看器 — 符号、流程与架构地图 UI
description: 内嵌 Svelte 交互式查看器（REM_GRAPH_UI=1 rem-graph ui），在本机 127.0.0.1 直读索引浏览符号调用链、业务路径、架构地图与死代码。
pageClass: rg-home-page
aside: false
---

<script setup>
import { VIEWER_DATA } from "../.vitepress/theme/components/home/pages/data/viewer";
</script>

<ProductPage :data="VIEWER_DATA" locale="zh" />
