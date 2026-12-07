<script setup lang="ts">
import { computed } from "vue";
import type { IsoBoxPolygons } from "../blueprint/world";

export type IsoBoxTone =
  | "plinth"
  | "neutral"
  | "core"
  | "emerald"
  | "emerald-pale"
  | "blue"
  | "visor";

interface TonePalette {
  left: string;
  right: string;
  top: string;
  stroke: string;
}

const PALETTES: Record<IsoBoxTone, TonePalette> = {
  plinth: {
    left: "var(--rg-bp-plinth-left)",
    right: "var(--rg-bp-plinth-right)",
    top: "var(--rg-bp-plinth-top)",
    stroke: "var(--rg-bp-block-stroke)",
  },
  neutral: {
    left: "var(--rg-bp-neutral-left)",
    right: "var(--rg-bp-neutral-right)",
    top: "var(--rg-bp-neutral-top)",
    stroke: "var(--rg-bp-block-stroke)",
  },
  core: {
    left: "var(--rg-bp-core-left)",
    right: "var(--rg-bp-core-right)",
    top: "var(--rg-bp-core-top)",
    stroke: "var(--rg-bp-core-stroke)",
  },
  emerald: {
    left: "var(--rg-bp-em-left)",
    right: "var(--rg-bp-em-right)",
    top: "var(--rg-bp-em-top)",
    stroke: "var(--rg-bp-em-stroke)",
  },
  "emerald-pale": {
    left: "var(--rg-bp-em-left)",
    right: "var(--rg-bp-em-right)",
    top: "var(--rg-bp-em-pale)",
    stroke: "var(--rg-bp-em-stroke)",
  },
  blue: {
    left: "var(--rg-bp-bl-left)",
    right: "var(--rg-bp-bl-right)",
    top: "var(--rg-bp-bl-top)",
    stroke: "var(--rg-bp-bl-stroke)",
  },
  visor: {
    left: "var(--rg-bp-em-right)",
    right: "var(--rg-bp-em-left)",
    top: "var(--rg-bp-core-top)",
    stroke: "var(--rg-bp-em-stroke)",
  },
};

const props = withDefaults(
  defineProps<{
    box: IsoBoxPolygons;
    tone: IsoBoxTone;
    strokeWidth?: number;
  }>(),
  {
    strokeWidth: 0.95,
  },
);

const palette = computed(() => PALETTES[props.tone]);
</script>

<template>
  <polygon v-if="box.shadow" :points="box.shadow" fill="var(--rg-bp-shadow)" />
  <polygon
    :points="box.left"
    :fill="palette.left"
    :stroke="palette.stroke"
    :stroke-width="strokeWidth"
    stroke-linejoin="round" />
  <polygon
    :points="box.right"
    :fill="palette.right"
    :stroke="palette.stroke"
    :stroke-width="strokeWidth"
    stroke-linejoin="round" />
  <polygon
    :points="box.top"
    :fill="palette.top"
    :stroke="palette.stroke"
    :stroke-width="strokeWidth"
    stroke-linejoin="round" />
</template>
