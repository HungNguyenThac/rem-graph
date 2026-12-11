---
layout: page
title: Phát hiện Dead-Code, Vòng Import & Rủi ro hồi quy — RemGraph
description: Bắt sớm vùng ảnh hưởng (9 ms p50), vòng lặp import, symbol chết, tài nguyên Godot mồ côi và lọc đúng bộ test CI chịu tác động một cách xác định.
pageClass: rg-home-page
aside: false
---

<script setup>
import { RISK_DEAD_CODE_DATA } from "../.vitepress/theme/components/home/pages/data/risk-and-dead-code";
</script>

<UseCasePage :data="RISK_DEAD_CODE_DATA" locale="vi" />
