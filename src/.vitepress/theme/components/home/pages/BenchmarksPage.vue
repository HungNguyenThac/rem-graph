<script setup lang="ts">
import { computed, ref } from "vue";
import "../../../compare.css";
import MarketingShell from "../MarketingShell.vue";
import PageHero from "../primitives/PageHero.vue";
import CtaBanner from "../primitives/CtaBanner.vue";
import BenchmarkChartCanvas from "./BenchmarkChartCanvas.vue";
import BenchmarkExplorer from "./BenchmarkExplorer.vue";
import { buildHeroChart } from "./benchmark-charts";
import { localizePath, type HomeLocale } from "../data";
import { BENCHMARK_COPY, type MatrixCell } from "../benchmark-data";

const props = withDefaults(
  defineProps<{
    locale?: HomeLocale;
  }>(),
  {
    locale: "en",
  },
);

const copy = computed(() => BENCHMARK_COPY[props.locale]);
const heroChart = computed(() => buildHeroChart(copy.value));
const link = (href: string) => localizePath(href, props.locale);

const activeAnatomyIdx = ref(0);
const anatomyTabRefs = ref<Array<HTMLButtonElement | null>>([]);
const activeAnatomy = computed(
  () => copy.value.anatomy.items[activeAnatomyIdx.value] ?? copy.value.anatomy.items[0],
);

const setAnatomyTabRef = (el: unknown, idx: number) => {
  anatomyTabRefs.value[idx] = el instanceof HTMLButtonElement ? el : null;
};

const onAnatomyTabKeydown = (e: KeyboardEvent, idx: number) => {
  const count = copy.value.anatomy.items.length;
  let nextIdx: number | null = null;
  if (e.key === "ArrowRight") nextIdx = (idx + 1) % count;
  else if (e.key === "ArrowLeft") nextIdx = (idx - 1 + count) % count;
  else if (e.key === "Home") nextIdx = 0;
  else if (e.key === "End") nextIdx = count - 1;
  if (nextIdx !== null) {
    e.preventDefault();
    activeAnatomyIdx.value = nextIdx;
    anatomyTabRefs.value[nextIdx]?.focus();
  }
};

const rowCells = (row: (typeof copy.value.page.matrixRows)[number]): MatrixCell[] => [
  row.remgraph,
  row.noMcp,
  row.cgTs,
  row.cgRust,
  row.jakedismo,
];
</script>

<template>
  <MarketingShell :locale="props.locale" page-path="/benchmarks">
    <!-- 1. Light Split Hero (matching RemGraph homepage visual rhythm) -->
    <PageHero
      :eyebrow="copy.pill"
      :title="copy.heading"
      :subtitle="copy.subheading"
      :primary-cta="{ label: copy.page.primaryCta, href: '#charts' }"
      :secondary-cta="{ label: copy.page.secondaryCta, href: link('/download') }"
      theme="light"
      align="left">
      <template #visual>
        <div class="rgh-bm-hero-panel">
          <div class="rgh-bm-hero-head">
            <span class="rgh-mono rgh-bm-hero-kicker">{{ copy.heroVisual.kicker }}</span>
            <span class="rgh-mono rgh-bm-hero-win">{{ copy.heroVisual.winBadge }}</span>
          </div>
          <BenchmarkChartCanvas
            :key="`hero-${props.locale}`"
            :config="heroChart.config"
            :value-labels="heroChart.valueLabels"
            :aria-label="copy.heroVisual.headline"
            :fallback-text="copy.ui.noJsFallback"
            :height="210" />
          <div class="rgh-bm-hero-cap">
            {{ copy.heroVisual.subline }}
          </div>
        </div>
      </template>
    </PageHero>

    <!-- 2. Dark Interactive Explorer + Spectrum KPI Strip (exact HomeWorkloads DNA) -->
    <BenchmarkExplorer :copy="copy" :locale="props.locale" />

    <!-- 3. Light Band: Token Leaks & Fixes (exact HomePage Section 5 .rgh-cs-box style) -->
    <section id="token-anatomy" class="rgh-cs-sec">
      <div class="rgh-container">
        <div class="rgh-bm-section-head">
          <div class="rgh-mono rgh-cs-pill">{{ copy.anatomy.pill }}</div>
          <h2 class="rgh-cs-heading">{{ copy.anatomy.heading }}</h2>
          <p class="rgh-bm-anatomy-intro">{{ copy.anatomy.intro }}</p>
        </div>

        <div class="rgh-cs-box">
          <div class="rgh-cs-dark">
            <div role="tablist" :aria-label="copy.anatomy.tablistLabel" class="rgh-cs-tabs">
              <button
                v-for="(item, idx) in copy.anatomy.items"
                :id="`rgh-anat-tab-${item.id}`"
                :key="item.id"
                :ref="(el) => setAnatomyTabRef(el, idx)"
                role="tab"
                type="button"
                :aria-selected="idx === activeAnatomyIdx ? 'true' : 'false'"
                aria-controls="rgh-anat-panel"
                :tabindex="idx === activeAnatomyIdx ? 0 : -1"
                class="rgh-cs-tab rgh-bm-anat-tab"
                :class="{ 'is-active': idx === activeAnatomyIdx }"
                @click="activeAnatomyIdx = idx"
                @keydown="onAnatomyTabKeydown($event, idx)">
                {{ item.num }} · {{ item.tabLabel }}
              </button>
            </div>

            <div
              id="rgh-anat-panel"
              role="tabpanel"
              :aria-labelledby="`rgh-anat-tab-${activeAnatomy.id}`"
              tabindex="0"
              class="rgh-cs-body">
              <div class="rgh-cs-quote-wrap">
                <p class="rgh-cs-quote">
                  {{ activeAnatomy.quoteBefore
                  }}<span class="rgh-cs-quote-hi">{{ activeAnatomy.quoteHighlight }}</span
                  >{{ activeAnatomy.quoteAfter }}
                </p>
                <div class="rgh-cs-meta">
                  <div class="rgh-cs-author">{{ activeAnatomy.fixTitle }}</div>
                  <div class="rgh-cs-org">
                    <code class="rgh-bm-anat-cmd">{{ activeAnatomy.fixCommand }}</code>
                  </div>
                </div>
              </div>

              <div class="rgh-cs-stat-circle">
                <div class="rgh-cs-stat-val">{{ activeAnatomy.badgeVal }}</div>
                <div class="rgh-mono rgh-cs-stat-sub">{{ activeAnatomy.badgeSub }}</div>
              </div>
            </div>
          </div>

          <div class="rgh-cs-cards rgh-bm-anat-cards">
            <button
              v-for="(item, idx) in copy.anatomy.items"
              :key="item.id"
              type="button"
              class="rgh-cs-card rgh-bm-anat-card"
              :class="{ 'is-active': idx === activeAnatomyIdx }"
              :aria-pressed="idx === activeAnatomyIdx ? 'true' : 'false'"
              @mouseenter="activeAnatomyIdx = idx"
              @focus="activeAnatomyIdx = idx"
              @click="activeAnatomyIdx = idx">
              <div>
                <div class="rgh-mono rgh-cs-card-cat">{{ item.cardCategory }}</div>
                <h3 class="rgh-cs-card-title">{{ item.cardTitle }}</h3>
              </div>
              <div class="rgh-cs-card-cta rgh-bm-anat-card-foot">
                <span class="rgh-mono rgh-bm-anat-card-val">{{ item.badgeVal }}</span>
                <span>· {{ item.cardFooter }}</span>
              </div>
            </button>
          </div>
        </div>
      </div>
    </section>

    <!-- 4. Surface Band: Complete 3-Round Verification Matrix with Best / Worst Highlights -->
    <section id="full-matrix" class="rgh-prim-band is-surface">
      <div class="rgh-container">
        <div class="rgh-bm-matrix-header-row">
          <div class="rgh-bm-section-head">
            <div class="rgh-mono rgh-prim-eyebrow">{{ copy.page.matrixEyebrow }}</div>
            <h2 class="rgh-prim-h2">{{ copy.page.matrixHeading }}</h2>
            <p class="rgh-prim-desc">{{ copy.page.matrixSub }}</p>
          </div>

          <div class="rgh-bm-matrix-legend">
            <span class="rgh-bm-legend-pill is-best">
              <span aria-hidden="true">✓</span>
              {{ copy.page.matrixLegendBest }}
            </span>
            <span class="rgh-bm-legend-pill is-worst">
              <span aria-hidden="true">▲</span>
              {{ copy.page.matrixLegendWorst }}
            </span>
          </div>
        </div>

        <p class="rgh-mono rgh-cmp-scroll-hint rgh-bm-matrix-hint" aria-hidden="true">
          {{ copy.page.matrixScrollHint }}
        </p>

        <div
          role="region"
          tabindex="0"
          :aria-label="copy.page.matrixHeading"
          class="rgh-cmp-table-wrap rgh-bm-matrix-shell">
          <table class="rgh-cmp-table rgh-bm-matrix-table">
            <caption class="rgh-sr-only">
              {{
                copy.page.matrixHeading
              }}
            </caption>
            <thead>
              <tr>
                <th
                  v-for="(col, idx) in copy.page.matrixCols"
                  :key="col"
                  scope="col"
                  :class="idx === 1 ? 'rgh-cmp-col-rg' : undefined">
                  {{ col }}
                </th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="row in copy.page.matrixRows" :key="row.metric">
                <th scope="row" class="rgh-cmp-criterion-cell">{{ row.metric }}</th>
                <td
                  v-for="(cell, cIdx) in rowCells(row)"
                  :key="`${row.metric}-${cIdx}`"
                  class="rgh-mono"
                  :class="[
                    cIdx === 0 ? 'rgh-cmp-cell-rg' : 'rgh-cmp-cell-alt',
                    cell.tone ? `rgh-bm-cell-${cell.tone}` : undefined,
                  ]">
                  <span class="rgh-bm-cell-inner">
                    <span
                      v-if="cell.tone === 'best'"
                      class="rgh-bm-tone-mark is-best"
                      aria-hidden="true"
                      >✓</span
                    >
                    <span
                      v-else-if="cell.tone === 'worst'"
                      class="rgh-bm-tone-mark is-worst"
                      aria-hidden="true"
                      >▲</span
                    >
                    <span>{{ cell.text }}</span>
                    <span v-if="cell.tone === 'best'" class="rgh-sr-only">
                      ({{ copy.ui.bestBadgeSr }})
                    </span>
                    <span v-else-if="cell.tone === 'worst'" class="rgh-sr-only">
                      ({{ copy.ui.worstBadgeSr }})
                    </span>
                  </span>
                </td>
              </tr>
            </tbody>
          </table>
        </div>

        <div class="rgh-bm-matrix-notes">
          <p v-for="note in copy.page.matrixFootnotes" :key="note" class="rgh-bm-method-text">
            {{ note }}
          </p>
        </div>

        <div class="rgh-bm-method-foot">
          <p class="rgh-bm-method-text">{{ copy.methodology }}</p>
          <a :href="link('/docs/dev/benchmark-comparison')" class="rgh-inline-link">
            {{ copy.fullReportCta }}
          </a>
        </div>
      </div>
    </section>

    <!-- 5. Dark CTA Banner -->
    <CtaBanner
      :eyebrow="copy.page.ctaBannerEyebrow"
      :title="copy.page.ctaBannerTitle"
      :subtitle="copy.page.ctaBannerSub"
      :primary-cta="{ label: copy.page.ctaBannerPrimary, href: link('/download') }"
      :secondary-cta="{
        label: copy.page.ctaBannerSecondary,
        href: link('/docs/dev/benchmark-comparison'),
      }"
      theme="dark" />
  </MarketingShell>
</template>
