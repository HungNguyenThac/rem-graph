<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { gsap } from "gsap";
import MarketingShell from "../MarketingShell.vue";
import PageHero from "../primitives/PageHero.vue";
import FlowDiagram from "../primitives/FlowDiagram.vue";
import CtaBanner from "../primitives/CtaBanner.vue";
import { type HomeLocale, localizePath } from "../data";
import {
  USE_CASES_HUB_DATA,
  type UseCaseCategoryId,
  type UseCaseHubCard,
} from "./data/use-cases";

const props = withDefaults(
  defineProps<{
    locale?: HomeLocale;
  }>(),
  {
    locale: "en",
  },
);

const activeCategory = ref<UseCaseCategoryId>("all");
const gridRef = ref<HTMLElement | null>(null);
let filterGsapCtx: gsap.Context | null = null;

const copy = computed(() => USE_CASES_HUB_DATA[props.locale]);
const link = (href: string) => localizePath(href, props.locale);

const validCategoryIds = computed<Set<UseCaseCategoryId>>(
  () => new Set(copy.value.directory.categories.map((c) => c.id)),
);

const categoryCount = (catId: UseCaseCategoryId): number => {
  const all = copy.value.directory.cards;
  if (catId === "all") return all.length;
  return all.filter((card) => card.categories.includes(catId)).length;
};

const filteredCards = computed<UseCaseHubCard[]>(() => {
  const all = copy.value.directory.cards;
  if (activeCategory.value === "all") return all;
  return all.filter((card) => card.categories.includes(activeCategory.value));
});

const countSummary = computed(() =>
  copy.value.directory.countTemplate
    .replace("{count}", String(filteredCards.value.length))
    .replace("{total}", String(copy.value.directory.cards.length)),
);

const selectCategory = (catId: UseCaseCategoryId) => {
  activeCategory.value = catId;
};

watch(activeCategory, async () => {
  await nextTick();
  if (typeof window === "undefined" || !gridRef.value) return;
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  filterGsapCtx?.revert();
  filterGsapCtx = gsap.context(() => {
    gsap.from(".rgh-hub-card", {
      y: 14,
      opacity: 0,
      duration: 0.35,
      stagger: 0.045,
      ease: "power2.out",
      clearProps: "transform,opacity",
    });
  }, gridRef.value);
});

onMounted(() => {
  if (typeof window === "undefined") return;
  const param = new URLSearchParams(window.location.search).get("category") as UseCaseCategoryId | null;
  if (param && validCategoryIds.value.has(param)) {
    activeCategory.value = param;
  }
});

onUnmounted(() => {
  filterGsapCtx?.revert();
  filterGsapCtx = null;
});
</script>

<template>
  <MarketingShell :locale="props.locale" page-path="/use-cases">
    <PageHero
      :eyebrow="copy.hero.eyebrow"
      :title="copy.hero.title"
      :subtitle="copy.hero.subtitle"
      :primary-cta="{
        label: copy.hero.primaryCta.label,
        href: link(copy.hero.primaryCta.href),
      }"
      :secondary-cta="{
        label: copy.hero.secondaryCta.label,
        href: link(copy.hero.secondaryCta.href),
      }"
      theme="light"
    >
      <template #visual>
        <FlowDiagram
          kind="knowledge-graph-extract"
          :locale="props.locale"
          :aria-label="copy.hero.diagramAlt"
          :caption="copy.hero.diagramCaption"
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

    <!-- Interactive Filterable Use Cases Directory -->
    <section id="directory" class="rgh-prim-band is-light">
      <div class="rgh-container">
        <div class="rgh-sub-sec-head js-reveal-up">
          <div class="rgh-mono rgh-prim-eyebrow">{{ copy.directory.eyebrow }}</div>
          <h2 class="rgh-prim-h2">{{ copy.directory.title }}</h2>
          <p class="rgh-prim-desc">{{ copy.directory.subtitle }}</p>
        </div>

        <div class="rgh-hub-filter-bar js-reveal-up">
          <div
            role="group"
            :aria-label="copy.directory.filterAriaLabel"
            class="rgh-hub-filters"
          >
            <button
              v-for="cat in copy.directory.categories"
              :key="cat.id"
              type="button"
              class="rgh-sub-tab rgh-hub-filter-btn"
              :class="{ 'is-active': activeCategory === cat.id }"
              :aria-pressed="activeCategory === cat.id ? 'true' : 'false'"
              :data-category="cat.id"
              @click="selectCategory(cat.id)"
            >
              <span>{{ cat.label }}</span>
              <span class="rgh-mono rgh-hub-filter-count">{{ categoryCount(cat.id) }}</span>
            </button>
          </div>
          <div class="rgh-mono rgh-hub-count" role="status" aria-live="polite">
            {{ countSummary }}
          </div>
        </div>

        <div ref="gridRef" class="rgh-sub-grid cols-3 rgh-hub-grid">
          <a
            v-for="card in filteredCards"
            :key="card.id"
            :href="link(card.href)"
            class="rgh-sub-card rgh-hub-card"
            :data-usecase-id="card.id"
          >
            <div class="rgh-hub-card-top">
              <div class="rgh-hub-icon-wrap">
                <img :src="card.icon" alt="" aria-hidden="true" class="rgh-uc-icon" />
              </div>
              <span class="rgh-mono rgh-hub-num">{{ card.num }}</span>
            </div>
            <div class="rgh-sub-card-tag">{{ card.badge }}</div>
            <h3 class="rgh-sub-card-title">{{ card.title }}</h3>
            <p class="rgh-sub-card-desc">{{ card.desc }}</p>
            <div class="rgh-hub-card-foot">
              <span class="rgh-mono rgh-hub-metric">{{ card.metric }}</span>
              <span class="rgh-inline-link">{{ card.cta }}</span>
            </div>
          </a>
        </div>
      </div>
    </section>

    <CtaBanner
      :eyebrow="copy.cta.eyebrow"
      :title="copy.cta.title"
      :subtitle="copy.cta.subtitle"
      :primary-cta="{
        label: copy.cta.primaryCta.label,
        href: link(copy.cta.primaryCta.href),
      }"
      :secondary-cta="{
        label: copy.cta.secondaryCta.label,
        href: link(copy.cta.secondaryCta.href),
      }"
      theme="dark"
    />
  </MarketingShell>
</template>
