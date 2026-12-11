---
layout: page
title: RemGraph Viewer UI — Symbol, Flow & Architecture Map
description: Interactive local Svelte reader (REM_GRAPH_UI=1 rem-graph ui) on 127.0.0.1 for Symbol call trails, Business Flows, Architecture Maps, and Dead Code audits.
pageClass: rg-home-page
aside: false
---

<script setup>
import { VIEWER_DATA } from "../.vitepress/theme/components/home/pages/data/viewer";
</script>

<ProductPage :data="VIEWER_DATA" locale="en" />
