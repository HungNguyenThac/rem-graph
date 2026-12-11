---
layout: page
title: Khám phá Kiến trúc & Phụ thuộc 360° — RemGraph
description: Nắm bắt kho mã đa ngôn ngữ cục bộ trên 127.0.0.1 với Bản đồ kiến trúc phân tầng, Cây kế thừa kiểu, File Outline, tìm đường đi A → B và lịch sử trail.
pageClass: rg-home-page
aside: false
---

<script setup>
import { ARCHITECTURE_EXPLORATION_DATA } from "../.vitepress/theme/components/home/pages/data/architecture-exploration";
</script>

<UseCasePage :data="ARCHITECTURE_EXPLORATION_DATA" locale="vi" />
