<script setup lang="ts">
import { computed } from "vue";
import MarketingShell from "../MarketingShell.vue";
import PageHero from "../primitives/PageHero.vue";
import FeatureSplit from "../primitives/FeatureSplit.vue";
import FaqAccordion from "../primitives/FaqAccordion.vue";
import CtaBanner from "../primitives/CtaBanner.vue";
import ProductVisualBlock from "./ProductVisualBlock.vue";
import { type HomeLocale, localizePath } from "../data";
import { useCopyToClipboard } from "../useCopyToClipboard";
import type { LocalizedProductPage, ProductPageCopy } from "./product-types";

const props = withDefaults(
  defineProps<{
    data: LocalizedProductPage;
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

const copy = computed<ProductPageCopy>(() => props.data[props.locale]);
const labels = computed(() => COPY_LABELS[props.locale]);
const link = (href: string) => localizePath(href, props.locale);
const { copiedId, liveAnnouncement, handleCopy } = useCopyToClipboard(
  () => labels.value.announced,
);
</script>

<template>
  <MarketingShell :locale="props.locale" :page-path="`/${copy.slug}`">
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
        <ProductVisualBlock
          :visual="copy.hero.visual"
          :locale="props.locale"
          :theme="copy.hero.theme"
          :page-key="`${copy.slug}-hero`"
          eager
          :copied-id="copiedId"
          :copy-label="labels.copy"
          :copied-label="labels.copied"
          @copy="handleCopy"
        />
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
      :key="`${copy.slug}-split-${idx}`"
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
        <ProductVisualBlock
          :visual="split.visual"
          :locale="props.locale"
          :theme="split.theme"
          :page-key="`${copy.slug}-split-${idx}`"
          :copied-id="copiedId"
          :copy-label="labels.copy"
          :copied-label="labels.copied"
          @copy="handleCopy"
        />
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
