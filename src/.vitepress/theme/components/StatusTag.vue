<script setup lang="ts">
import { computed } from "vue";
import { useData } from "vitepress";

const props = defineProps<{
  status: "available" | "preview";
}>();

const { lang } = useData();

const label = computed(() => {
  if (lang.value === "zh-CN") {
    return props.status === "preview" ? "预览" : "可用";
  }
  if (lang.value === "vi") {
    return props.status === "preview" ? "Bản xem trước" : "Khả dụng";
  }
  return props.status === "preview" ? "Preview" : "Available";
});
</script>

<template>
  <span class="rg-status-tag" :data-status="status">{{ label }}</span>
</template>
