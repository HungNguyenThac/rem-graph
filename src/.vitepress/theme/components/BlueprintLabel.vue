<script setup lang="ts">
import { computed } from "vue";
import type { BlueprintLabelSpec, LabelTone } from "../blueprint/world";

interface LabelPalette {
  fill: string;
  stroke: string;
  text: string;
  weight: number;
}

const LABEL_PALETTES: Record<LabelTone, LabelPalette> = {
  tag: {
    fill: "var(--rg-bp-tag-bg)",
    stroke: "var(--rg-bp-pad-stroke)",
    text: "var(--rg-bp-ink)",
    weight: 700,
  },
  "emerald-tag": {
    fill: "var(--rg-bp-tag-bg)",
    stroke: "var(--rg-bp-emerald)",
    text: "var(--rg-bp-emerald-strong)",
    weight: 600,
  },
  emerald: {
    fill: "var(--rg-bp-emerald-soft)",
    stroke: "var(--rg-bp-emerald)",
    text: "var(--rg-bp-emerald-strong)",
    weight: 700,
  },
  blue: {
    fill: "var(--rg-bp-blue-soft)",
    stroke: "var(--rg-bp-blue)",
    text: "var(--rg-bp-blue-strong)",
    weight: 700,
  },
  amber: {
    fill: "var(--rg-bp-amber-soft)",
    stroke: "var(--rg-bp-amber)",
    text: "var(--rg-bp-amber-strong)",
    weight: 700,
  },
  dark: {
    fill: "var(--rg-bp-badge-dark-bg)",
    stroke: "var(--rg-bp-emerald)",
    text: "var(--rg-bp-badge-dark-accent)",
    weight: 700,
  },
};

const props = withDefaults(
  defineProps<{
    label: BlueprintLabelSpec;
    opacity?: number;
  }>(),
  {
    opacity: 1,
  },
);

const palette = computed(() => LABEL_PALETTES[props.label.tone]);
const textFill = computed(() =>
  props.label.font === "sans" ? "var(--rg-bp-ink)" : palette.value.text,
);
</script>

<template>
  <g
    :data-branch="label.branch"
    :opacity="opacity"
    :transform="`translate(${label.pos.x}, ${label.pos.y})`">
    <rect
      :x="-label.width / 2"
      :y="-label.height / 2"
      :width="label.width"
      :height="label.height"
      :rx="label.rx ?? 5"
      :fill="palette.fill"
      :stroke="palette.stroke"
      :stroke-width="label.strokeWidth ?? 1.05" />
    <text
      x="0"
      :y="label.textY ?? 3.5"
      text-anchor="middle"
      :class="label.font === 'sans' ? 'rg-bp-sans' : 'rg-bp-mono'"
      :font-size="label.fontSize ?? 9.4"
      :font-weight="palette.weight"
      :fill="textFill">
      {{ label.text }}
    </text>
  </g>
</template>
