<script setup lang="ts">
import ScreenFigure from "../../ScreenFigure.vue";
import FlowDiagram from "../primitives/FlowDiagram.vue";
import type { HomeLocale } from "../data";
import type { BandTheme, ProductVisual } from "./product-types";

defineProps<{
  visual: ProductVisual;
  locale: HomeLocale;
  theme: BandTheme;
  pageKey: string;
  eager?: boolean;
  copiedId: string | null;
  copyLabel: string;
  copiedLabel: string;
}>();

const emit = defineEmits<{
  copy: [id: string, code: string];
}>();
</script>

<template>
  <FlowDiagram
    v-if="visual.kind === 'flow'"
    :kind="visual.diagram"
    :locale="locale"
    :aria-label="visual.alt"
    :caption="visual.caption"
  />

  <div v-else-if="visual.kind === 'image'" class="rgh-sub-media">
    <img
      v-if="theme === 'dark'"
      :src="visual.darkSrc"
      :width="visual.width"
      :height="visual.height"
      :alt="visual.alt"
      :loading="eager ? 'eager' : 'lazy'"
      :fetchpriority="eager ? 'high' : undefined"
      decoding="async"
    />
    <ScreenFigure
      v-else
      :src="visual.lightSrc"
      :dark="visual.darkSrc"
      :width="visual.width"
      :height="visual.height"
      :alt="visual.alt"
      :eager="eager"
    />
    <div v-if="visual.caption" class="rgh-sub-media-cap">
      {{ visual.caption }}
    </div>
  </div>

  <div v-else-if="visual.kind === 'code'" class="rgh-sub-code-stack">
    <div v-for="blk in visual.blocks" :key="blk.id" class="rgh-sub-code-card">
      <div class="rgh-sub-code-head">
        <span class="rgh-sub-code-title">{{ blk.title }}</span>
        <button
          type="button"
          class="rgh-sub-copy-btn"
          :class="{ 'is-copied': copiedId === blk.id }"
          :aria-label="`${copyLabel} ${blk.title}`"
          @click="emit('copy', blk.id, blk.code)"
        >
          <span>{{ copiedId === blk.id ? copiedLabel : copyLabel }}</span>
        </button>
      </div>
      <pre class="rgh-sub-pre"><code>{{ blk.code }}</code></pre>
    </div>
    <p v-if="visual.note" class="rgh-sub-note">{{ visual.note }}</p>
  </div>

  <div v-else-if="visual.kind === 'table'">
    <div class="rgh-sub-table-wrap">
      <table class="rgh-sub-table">
        <thead>
          <tr>
            <th v-for="col in visual.columns" :key="col" scope="col">{{ col }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(row, rIdx) in visual.rows" :key="`${pageKey}-row-${rIdx}`">
            <td v-for="(cell, cIdx) in row" :key="`${pageKey}-cell-${rIdx}-${cIdx}`">
              <code v-if="cell.code">{{ cell.code }}</code>
              <strong v-else-if="cell.strong">{{ cell.text }}</strong>
              <span v-else>{{ cell.text }}</span>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
    <p v-if="visual.note" class="rgh-sub-note">{{ visual.note }}</p>
  </div>
</template>
