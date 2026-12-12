---
layout: page
title: 本机项目记忆（Terms 与 Flows）— RemGraph
description: 将业务词表（.rem-graph/terms.json，explore 命中率 17% → 96%）与业务流程（.rem-graph/flows/*.json）直接存入 Git，100% 本机零外传并在 CI 持续核验。
pageClass: rg-home-page
aside: false
---

<script setup>
import { AI_MEMORY_DATA } from "../.vitepress/theme/components/home/pages/data/ai-memory";
</script>

<UseCasePage :data="AI_MEMORY_DATA" locale="zh" />
