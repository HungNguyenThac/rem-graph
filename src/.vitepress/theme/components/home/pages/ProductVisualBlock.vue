<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import FlowDiagram from "../primitives/FlowDiagram.vue";
import type { HomeLocale } from "../data";
import type { BandTheme, ProductVisual } from "./product-types";

const props = defineProps<{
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

const UI_LABELS: Record<
  HomeLocale,
  { light: string; dark: string; expand: string; close: string; themeGroup: string }
> = {
  en: {
    light: "Light",
    dark: "Dark",
    expand: "Expand full-size screenshot",
    close: "Close preview",
    themeGroup: "Preview theme",
  },
  vi: {
    light: "Sáng",
    dark: "Tối",
    expand: "Phóng to ảnh giao diện",
    close: "Đóng xem trước",
    themeGroup: "Chế độ xem giao diện",
  },
  zh: {
    light: "浅色",
    dark: "深色",
    expand: "查看大图",
    close: "关闭预览",
    themeGroup: "界面主题预览",
  },
};

const ui = computed(() => UI_LABELS[props.locale]);
const previewTheme = ref<"light" | "dark">(props.theme === "dark" ? "dark" : "light");
const dialogRef = ref<HTMLDialogElement | null>(null);

const activeSrc = computed(() => {
  if (props.visual.kind !== "image") return "";
  return previewTheme.value === "dark" ? props.visual.darkSrc : props.visual.lightSrc;
});

function openLightbox() {
  dialogRef.value?.showModal();
}

function closeLightbox() {
  dialogRef.value?.close();
}

// Fallback for browsers without <dialog closedby="any"> (e.g. Safari)
function onDialogClick(event: MouseEvent) {
  const dialog = dialogRef.value;
  if (!dialog || "closedBy" in HTMLDialogElement.prototype) return;
  if (event.target !== dialog) return;
  const rect = dialog.getBoundingClientRect();
  const inside =
    rect.top <= event.clientY &&
    event.clientY <= rect.top + rect.height &&
    rect.left <= event.clientX &&
    event.clientX <= rect.left + rect.width;
  if (!inside) dialog.close();
}

onMounted(() => {
  if (props.theme !== "dark" && document.documentElement.classList.contains("dark")) {
    previewTheme.value = "dark";
  }
});

onBeforeUnmount(() => {
  if (dialogRef.value?.open) dialogRef.value.close();
});
</script>

<template>
  <FlowDiagram
    v-if="visual.kind === 'flow'"
    :kind="visual.diagram"
    :locale="locale"
    :aria-label="visual.alt"
    :caption="visual.caption" />

  <figure v-else-if="visual.kind === 'image'" class="rgh-sub-media">
    <div class="rgh-sub-media-stage">
      <button
        type="button"
        class="rgh-sub-media-trigger"
        :aria-label="`${ui.expand}: ${visual.alt}`"
        @click="openLightbox">
        <img
          :src="activeSrc"
          :width="visual.width"
          :height="visual.height"
          :alt="visual.alt"
          :loading="eager ? 'eager' : 'lazy'"
          :fetchpriority="eager ? 'high' : undefined"
          decoding="async" />
        <span class="rgh-sub-media-zoom" aria-hidden="true">
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
            <path
              d="M10 2h4v4M6 14H2v-4M14 2l-4.5 4.5M2 14l4.5-4.5"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round" />
          </svg>
        </span>
      </button>
    </div>

    <figcaption
      v-if="visual.caption || visual.lightSrc !== visual.darkSrc"
      class="rgh-sub-media-cap">
      <span v-if="visual.caption" class="rgh-sub-media-cap-text">{{ visual.caption }}</span>
      <div
        v-if="visual.lightSrc !== visual.darkSrc"
        class="rgh-sub-theme-toggle"
        role="group"
        :aria-label="ui.themeGroup">
        <button
          type="button"
          class="rgh-sub-theme-btn"
          :class="{ 'is-active': previewTheme === 'light' }"
          :aria-pressed="previewTheme === 'light'"
          @click="previewTheme = 'light'">
          {{ ui.light }}
        </button>
        <button
          type="button"
          class="rgh-sub-theme-btn"
          :class="{ 'is-active': previewTheme === 'dark' }"
          :aria-pressed="previewTheme === 'dark'"
          @click="previewTheme = 'dark'">
          {{ ui.dark }}
        </button>
      </div>
    </figcaption>

    <dialog
      ref="dialogRef"
      class="rgh-media-lightbox"
      closedby="any"
      :aria-label="visual.alt"
      @click="onDialogClick">
      <div class="rgh-media-lightbox-bar">
        <span class="rgh-media-lightbox-cap">{{ visual.caption || visual.alt }}</span>
        <div class="rgh-media-lightbox-actions">
          <div
            v-if="visual.lightSrc !== visual.darkSrc"
            class="rgh-sub-theme-toggle is-lightbox"
            role="group"
            :aria-label="ui.themeGroup">
            <button
              type="button"
              class="rgh-sub-theme-btn"
              :class="{ 'is-active': previewTheme === 'light' }"
              :aria-pressed="previewTheme === 'light'"
              @click="previewTheme = 'light'">
              {{ ui.light }}
            </button>
            <button
              type="button"
              class="rgh-sub-theme-btn"
              :class="{ 'is-active': previewTheme === 'dark' }"
              :aria-pressed="previewTheme === 'dark'"
              @click="previewTheme = 'dark'">
              {{ ui.dark }}
            </button>
          </div>
          <button
            type="button"
            class="rgh-media-lightbox-close"
            :aria-label="ui.close"
            @click="closeLightbox">
            ✕
          </button>
        </div>
      </div>
      <div class="rgh-media-lightbox-body">
        <img
          :src="activeSrc"
          :width="visual.width"
          :height="visual.height"
          :alt="visual.alt"
          decoding="async" />
      </div>
    </dialog>
  </figure>

  <div v-else-if="visual.kind === 'code'" class="rgh-sub-code-stack">
    <div v-for="blk in visual.blocks" :key="blk.id" class="rgh-sub-code-card">
      <div class="rgh-sub-code-head">
        <span class="rgh-sub-code-title">{{ blk.title }}</span>
        <button
          type="button"
          class="rgh-sub-copy-btn"
          :class="{ 'is-copied': copiedId === blk.id }"
          :aria-label="`${copyLabel} ${blk.title}`"
          @click="emit('copy', blk.id, blk.code)">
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
