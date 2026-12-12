---
layout: page
title: Truy vết Đồ thị gọi & Luồng thực thi — RemGraph
description: Truy vết chuỗi gọi [entry] → [logic] → [store] từng bước kèm tín hiệu độ tin cậy resolved/unresolved trung thực và đối chiếu nhánh Layer-Lens trong 9 ms p50.
pageClass: rg-home-page
aside: false
---

<script setup>
import { EXECUTION_FLOW_TRACING_DATA } from "../.vitepress/theme/components/home/pages/data/execution-flow-tracing";
</script>

<UseCasePage :data="EXECUTION_FLOW_TRACING_DATA" locale="vi" />
