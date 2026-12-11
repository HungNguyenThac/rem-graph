<script setup lang="ts">
import { computed, onUnmounted, ref } from "vue";
import MarketingShell from "../MarketingShell.vue";
import PageHero from "../primitives/PageHero.vue";
import FeatureSplit from "../primitives/FeatureSplit.vue";
import FaqAccordion from "../primitives/FaqAccordion.vue";
import CtaBanner from "../primitives/CtaBanner.vue";
import ScreenFigure from "../../ScreenFigure.vue";
import { type HomeLocale, localizePath } from "../data";
import type { ProductPageCopy, ProductPageSlug } from "./product-types";
import { PRODUCT_CORE_DATA } from "./product-core-data";

const props = withDefaults(
  defineProps<{
    page: ProductPageSlug;
    locale?: HomeLocale;
  }>(),
  {
    locale: "en",
  },
);

const COPY_LABELS: Record<HomeLocale, { copy: string; copied: string; announced: string }> = {
  en: { copy: "Copy", copied: "Copied", announced: "Command copied to clipboard" },
  zh: { copy: "复制", copied: "已复制", announced: "命令已复制到剪贴板" },
  vi: { copy: "Sao chép", copied: "Đã chép", announced: "Đã sao chép lệnh vào bộ nhớ tạm" },
};

const ALL_PRODUCT_DATA = computed<Partial<Record<ProductPageSlug, Record<HomeLocale, ProductPageCopy>>>>(() => ({
  ...PRODUCT_CORE_DATA,
}));

const copy = computed<ProductPageCopy>(() => {
  const entry = ALL_PRODUCT_DATA.value[props.page];
  if (!entry) {
    throw new Error(`Unknown product page: ${props.page}`);
  }
  return entry[props.locale];
});

const labels = computed(() => COPY_LABELS[props.locale]);
const link = (href: string) => localizePath(href, props.locale);

const copiedId = ref<string | null>(null);
const liveAnnouncement = ref("");
let copyTimer: ReturnType<typeof setTimeout> | null = null;

const handleCopy = async (id: string, text: string) => {
  let ok = false;
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      ok = true;
    }
  } catch {
    ok = false;
  }
  if (!ok && typeof document !== "undefined") {
    try {
      const ta = document.createElement("textarea");
      ta.value = text;
      ta.setAttribute("readonly", "");
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      ok = document.execCommand("copy");
      document.body.removeChild(ta);
    } catch {
      ok = false;
    }
  }
  copiedId.value = id;
  liveAnnouncement.value = labels.value.announced;
  if (copyTimer) clearTimeout(copyTimer);
  copyTimer = setTimeout(() => {
    if (copiedId.value === id) copiedId.value = null;
    liveAnnouncement.value = "";
    copyTimer = null;
  }, 2000);
};

onUnmounted(() => {
  if (copyTimer) clearTimeout(copyTimer);
  copyTimer = null;
});
</script>

<template>
  <MarketingShell :locale="props.locale" :page-path="`/${props.page}`">
    <PageHero
      :eyebrow="copy.hero.eyebrow"
      :title="copy.hero.title"
      :subtitle="copy.hero.subtitle"
      :primary-cta="{
        label: copy.hero.primaryCta.label,
        href: link(copy.hero.primaryCta.href),
        external: copy.hero.primaryCta.external,
      }"
      :secondary-cta="{
        label: copy.hero.secondaryCta.label,
        href: link(copy.hero.secondaryCta.href),
        external: copy.hero.secondaryCta.external,
      }"
      :theme="copy.hero.theme"
    >
      <template v-if="copy.hero.visual" #visual>
        <div v-if="copy.hero.visual.kind === 'image'" class="rgh-sub-media">
          <img
            v-if="copy.hero.theme === 'dark'"
            :src="copy.hero.visual.darkSrc"
            :width="copy.hero.visual.width"
            :height="copy.hero.visual.height"
            :alt="copy.hero.visual.alt"
            decoding="async"
          />
          <ScreenFigure
            v-else
            :src="copy.hero.visual.lightSrc"
            :dark="copy.hero.visual.darkSrc"
            :width="copy.hero.visual.width"
            :height="copy.hero.visual.height"
            :alt="copy.hero.visual.alt"
          />
          <div v-if="copy.hero.visual.caption" class="rgh-sub-media-cap">
            {{ copy.hero.visual.caption }}
          </div>
        </div>

        <div v-else-if="copy.hero.visual.kind === 'code'" class="rgh-sub-code-stack">
          <div v-for="blk in copy.hero.visual.blocks" :key="blk.id" class="rgh-sub-code-card">
            <div class="rgh-sub-code-head">
              <span class="rgh-sub-code-title">{{ blk.title }}</span>
              <button
                type="button"
                class="rgh-sub-copy-btn"
                :class="{ 'is-copied': copiedId === blk.id }"
                :aria-label="`${labels.copy} ${blk.title}`"
                @click="handleCopy(blk.id, blk.code)"
              >
                <span>{{ copiedId === blk.id ? labels.copied : labels.copy }}</span>
              </button>
            </div>
            <pre class="rgh-sub-pre"><code>{{ blk.code }}</code></pre>
          </div>
          <p v-if="copy.hero.visual.note" class="rgh-sub-note">{{ copy.hero.visual.note }}</p>
        </div>
      </template>
    </PageHero>

    <!-- Stats Strip -->
    <section class="rgh-prim-band is-surface" style="padding-top: 32px; padding-bottom: 32px">
      <div class="rgh-container">
        <div class="rgh-sub-stats js-reveal-up">
          <div v-for="stat in copy.stats" :key="stat.value" class="rgh-sub-stat">
            <div class="rgh-sub-stat-val">{{ stat.value }}</div>
            <div class="rgh-sub-stat-label">{{ stat.label }}</div>
          </div>
        </div>
      </div>
    </section>

    <!-- FeatureSplit Bands -->
    <FeatureSplit
      v-for="(split, idx) in copy.splits"
      :key="`${props.page}-split-${idx}`"
      :eyebrow="split.eyebrow"
      :title="split.title"
      :description="split.description"
      :bullets="split.bullets ?? []"
      :cta="
        split.cta
          ? {
              label: split.cta.label,
              href: link(split.cta.href),
              external: split.cta.external,
            }
          : undefined
      "
      :reverse="split.reverse"
      :theme="split.theme"
    >
      <div v-if="split.pills && split.pills.length" class="rgh-sub-pills">
        <span v-for="pill in split.pills" :key="pill" class="rgh-sub-pill">{{ pill }}</span>
      </div>

      <template #visual>
        <div v-if="split.visual.kind === 'image'" class="rgh-sub-media">
          <img
            v-if="split.theme === 'dark'"
            :src="split.visual.darkSrc"
            :width="split.visual.width"
            :height="split.visual.height"
            :alt="split.visual.alt"
            loading="lazy"
            decoding="async"
          />
          <ScreenFigure
            v-else
            :src="split.visual.lightSrc"
            :dark="split.visual.darkSrc"
            :width="split.visual.width"
            :height="split.visual.height"
            :alt="split.visual.alt"
          />
          <div v-if="split.visual.caption" class="rgh-sub-media-cap">
            {{ split.visual.caption }}
          </div>
        </div>

        <div v-else-if="split.visual.kind === 'code'" class="rgh-sub-code-stack">
          <div v-for="blk in split.visual.blocks" :key="blk.id" class="rgh-sub-code-card">
            <div class="rgh-sub-code-head">
              <span class="rgh-sub-code-title">{{ blk.title }}</span>
              <button
                type="button"
                class="rgh-sub-copy-btn"
                :class="{ 'is-copied': copiedId === blk.id }"
                :aria-label="`${labels.copy} ${blk.title}`"
                @click="handleCopy(blk.id, blk.code)"
              >
                <span>{{ copiedId === blk.id ? labels.copied : labels.copy }}</span>
              </button>
            </div>
            <pre class="rgh-sub-pre"><code>{{ blk.code }}</code></pre>
          </div>
          <p v-if="split.visual.note" class="rgh-sub-note">{{ split.visual.note }}</p>
        </div>

        <div v-else-if="split.visual.kind === 'table'">
          <div class="rgh-sub-table-wrap">
            <table class="rgh-sub-table">
              <thead>
                <tr>
                  <th v-for="col in split.visual.columns" :key="col" scope="col">{{ col }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="(row, rIdx) in split.visual.rows" :key="`${props.page}-row-${rIdx}`">
                  <td v-for="(cell, cIdx) in row" :key="`${props.page}-cell-${rIdx}-${cIdx}`">
                    <code v-if="cell.code">{{ cell.code }}</code>
                    <strong v-else-if="cell.strong">{{ cell.text }}</strong>
                    <span v-else>{{ cell.text }}</span>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
          <p v-if="split.visual.note" class="rgh-sub-note">{{ split.visual.note }}</p>
        </div>
      </template>
    </FeatureSplit>

    <!-- Optional Card Grid Section -->
    <section
      v-if="copy.cards"
      class="rgh-prim-band"
      :class="`is-${copy.cards.theme}`"
      :data-nav-theme="copy.cards.theme === 'dark' ? 'dark' : undefined"
    >
      <div class="rgh-container">
        <div class="rgh-sub-sec-head js-reveal-up">
          <div class="rgh-mono rgh-prim-eyebrow">{{ copy.cards.eyebrow }}</div>
          <h2 class="rgh-prim-h2">{{ copy.cards.title }}</h2>
          <p v-if="copy.cards.description" class="rgh-prim-desc">{{ copy.cards.description }}</p>
        </div>
        <div class="rgh-sub-grid js-reveal-up" :class="`cols-${copy.cards.cols}`">
          <div v-for="item in copy.cards.items" :key="item.title" class="rgh-sub-card">
            <div class="rgh-sub-card-tag">{{ item.tag }}</div>
            <h3 class="rgh-sub-card-title">{{ item.title }}</h3>
            <p class="rgh-sub-card-desc">{{ item.desc }}</p>
          </div>
        </div>
      </div>
    </section>

    <FaqAccordion
      :eyebrow="copy.faq.eyebrow"
      :title="copy.faq.title"
      :items="copy.faq.items"
      theme="light"
    />

    <CtaBanner
      :eyebrow="copy.cta.eyebrow"
      :title="copy.cta.title"
      :subtitle="copy.cta.subtitle"
      :primary-cta="{
        label: copy.cta.primaryCta.label,
        href: link(copy.cta.primaryCta.href),
        external: copy.cta.primaryCta.external,
      }"
      :secondary-cta="{
        label: copy.cta.secondaryCta.label,
        href: link(copy.cta.secondaryCta.href),
        external: copy.cta.secondaryCta.external,
      }"
      theme="dark"
    />

    <span role="status" aria-live="polite" class="rgh-sr-only">{{ liveAnnouncement }}</span>
  </MarketingShell>
</template>
