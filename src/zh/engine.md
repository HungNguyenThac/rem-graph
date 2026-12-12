---
layout: page
title: RemGraph 引擎 — 本机 Rust 代码图谱
description: 单文件 Rust 原生二进制，集成 tree-sitter 38 种语言解析器、SQLite/FTS5、9 ms p50 确定性查询与 70–525 MiB 共享守护进程。
pageClass: rg-home-page
aside: false
---

<script setup>
import { ENGINE_DATA } from "../.vitepress/theme/components/home/pages/data/engine";
</script>

<ProductPage :data="ENGINE_DATA" locale="zh" />
