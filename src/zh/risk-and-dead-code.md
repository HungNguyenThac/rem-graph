---
layout: page
title: 死代码、循环依赖与回归风险检测 — RemGraph
description: 在本机与 CI 中以 9 ms p50 确定性检测影响面爆炸半径、循环导入、未引用死代码、孤立 Godot 资源与受影响测试集。
pageClass: rg-home-page
aside: false
---

<script setup>
import { RISK_DEAD_CODE_DATA } from "../.vitepress/theme/components/home/pages/data/risk-and-dead-code";
</script>

<UseCasePage :data="RISK_DEAD_CODE_DATA" locale="zh" />
