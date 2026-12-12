---
layout: page
title: 360° 代码库架构与依赖探索 — RemGraph
description: 通过 RemGraph 查看器在本机 127.0.0.1 以架构地图、类型层级、文件大纲、Ctrl+K A → B 路径查找与保存轨迹快速读懂多语言仓库。
pageClass: rg-home-page
aside: false
---

<script setup>
import { ARCHITECTURE_EXPLORATION_DATA } from "../.vitepress/theme/components/home/pages/data/architecture-exploration";
</script>

<UseCasePage :data="ARCHITECTURE_EXPLORATION_DATA" locale="zh" />
