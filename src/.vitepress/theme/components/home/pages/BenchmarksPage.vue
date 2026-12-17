<script setup lang="ts">
import { computed, ref } from "vue";
import "../../../compare.css";
import MarketingShell from "../MarketingShell.vue";
import PageHero from "../primitives/PageHero.vue";
import CtaBanner from "../primitives/CtaBanner.vue";
import BenchmarkChartCanvas from "./BenchmarkChartCanvas.vue";
import BenchmarkExplorer from "./BenchmarkExplorer.vue";
import { buildHeroChart, fmtNum } from "./benchmark-charts";
import { localizePath, type HomeLocale } from "../data";
import {
  ARM_ORDER,
  BENCHMARK_COPY,
  BENCHMARK_TASKS,
  type ArmId,
  type BenchmarkModelId,
  type MatrixCell,
} from "../benchmark-data";

const props = withDefaults(
  defineProps<{
    locale?: HomeLocale;
  }>(),
  {
    locale: "en",
  },
);

const activeModelId = ref<BenchmarkModelId>("hydrogen-high");
const taskRepoFilter = ref<"all" | "sculta" | "enterprise">("all");

const copy = computed(() => BENCHMARK_COPY[props.locale]);
const activeModel = computed(() => copy.value.models[activeModelId.value]);
const heroChart = computed(() => buildHeroChart(copy.value, activeModelId.value));
const link = (href: string) => localizePath(href, props.locale);

const filteredTasks = computed(() => {
  if (taskRepoFilter.value === "all") return BENCHMARK_TASKS;
  return BENCHMARK_TASKS.filter((t) => t.repo === taskRepoFilter.value);
});

const getTaskMeta = (task: (typeof BENCHMARK_TASKS)[number]) => {
  const localized = copy.value.setupSection.taskDescriptions[task.id];
  return {
    category: localized?.category ?? task.category,
    title: localized?.title ?? task.title,
    description: localized?.description ?? task.description,
  };
};

const rowCells = (cells: Record<ArmId, MatrixCell>): MatrixCell[] =>
  ARM_ORDER.map((arm) => cells[arm]);

const minTokensForTask = (task: (typeof BENCHMARK_TASKS)[number]) => {
  const res = task.results[activeModelId.value];
  return Math.min(...ARM_ORDER.filter((a) => res[a].pass).map((a) => res[a].tokens));
};
</script>

<template>
  <MarketingShell :locale="props.locale" page-path="/benchmarks">
    <!-- 1. Light Split Hero with Model Switcher & Live Hero Chart -->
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
            <span class="rgh-mono rgh-bm-hero-kicker">{{ activeModel.heroVisual.kicker }}</span>
            <span class="rgh-mono rgh-bm-hero-win">{{ activeModel.heroVisual.winBadge }}</span>
          </div>

          <div class="rgh-bm-hero-pills" role="group" :aria-label="copy.modelTabs.label">
            <button
              type="button"
              class="rgh-bm-hero-pill"
              :class="{ 'is-active': activeModelId === 'hydrogen-high' }"
              :aria-pressed="activeModelId === 'hydrogen-high' ? 'true' : 'false'"
              @click="activeModelId = 'hydrogen-high'">
              Hydrogen High
            </button>
            <button
              type="button"
              class="rgh-bm-hero-pill"
              :class="{ 'is-active': activeModelId === 'neon-medium' }"
              :aria-pressed="activeModelId === 'neon-medium' ? 'true' : 'false'"
              @click="activeModelId = 'neon-medium'">
              Neon Medium
            </button>
          </div>

          <BenchmarkChartCanvas
            :key="`hero-${props.locale}-${activeModelId}`"
            :config="heroChart.config"
            :value-labels="heroChart.valueLabels"
            :aria-label="activeModel.heroVisual.headline"
            :fallback-text="copy.ui.noJsFallback"
            :height="225" />
          <div class="rgh-bm-hero-cap">
            {{ activeModel.heroVisual.subline }}
          </div>
        </div>
      </template>
    </PageHero>

    <!-- 2. Dark Interactive 4-Pillar Explorer with 2 Model Tabs -->
    <BenchmarkExplorer v-model:model-id="activeModelId" :copy="copy" :locale="props.locale" />

    <!-- 3. Light Band: Benchmark Harness, Setup & 12 Tasks Breakdown -->
    <section id="benchmark-setup" class="rgh-cs-sec">
      <div class="rgh-container">
        <div class="rgh-bm-section-head">
          <div class="rgh-mono rgh-cs-pill">{{ copy.setupSection.pill }}</div>
          <h2 class="rgh-cs-heading">{{ copy.setupSection.heading }}</h2>
          <p class="rgh-bm-anatomy-intro">{{ copy.setupSection.intro }}</p>
        </div>

        <div class="rgh-bm-setup-grid">
          <article
            v-for="card in copy.setupSection.cards"
            :key="card.kicker"
            class="rgh-bm-setup-card">
            <div class="rgh-mono rgh-bm-setup-kicker">{{ card.kicker }}</div>
            <h3 class="rgh-bm-setup-title">{{ card.title }}</h3>
            <p class="rgh-bm-setup-body">{{ card.body }}</p>
            <div class="rgh-bm-setup-meta">{{ card.meta }}</div>
          </article>
        </div>

        <div class="rgh-bm-tasks-header">
          <div>
            <h3 class="rgh-bm-tasks-h3">
              {{ copy.setupSection.tasksHeading }} ·
              <span class="rgh-bm-tasks-model">{{ activeModel.shortLabel }}</span>
            </h3>
            <p class="rgh-bm-tasks-sub">{{ copy.setupSection.tasksSub }}</p>
          </div>

          <div class="rgh-bm-tasks-controls">
            <div class="rgh-bm-filter-group" role="group" :aria-label="copy.modelTabs.label">
              <button
                type="button"
                class="rgh-bm-filter-btn"
                :class="{ 'is-active': activeModelId === 'hydrogen-high' }"
                @click="activeModelId = 'hydrogen-high'">
                Hydrogen High
              </button>
              <button
                type="button"
                class="rgh-bm-filter-btn"
                :class="{ 'is-active': activeModelId === 'neon-medium' }"
                @click="activeModelId = 'neon-medium'">
                Neon Medium
              </button>
            </div>

            <div class="rgh-bm-filter-group">
              <button
                type="button"
                class="rgh-bm-filter-btn"
                :class="{ 'is-active': taskRepoFilter === 'all' }"
                @click="taskRepoFilter = 'all'">
                {{ copy.setupSection.repoFilterAll }}
              </button>
              <button
                type="button"
                class="rgh-bm-filter-btn"
                :class="{ 'is-active': taskRepoFilter === 'sculta' }"
                @click="taskRepoFilter = 'sculta'">
                {{ copy.setupSection.repoFilterSculta }}
              </button>
              <button
                type="button"
                class="rgh-bm-filter-btn"
                :class="{ 'is-active': taskRepoFilter === 'enterprise' }"
                @click="taskRepoFilter = 'enterprise'">
                {{ copy.setupSection.repoFilterEnterprise }}
              </button>
            </div>
          </div>
        </div>

        <div
          role="region"
          tabindex="0"
          :aria-label="copy.setupSection.tasksHeading"
          class="rgh-cmp-table-wrap rgh-bm-matrix-shell">
          <table class="rgh-cmp-table rgh-bm-matrix-table rgh-bm-tasks-table">
            <thead>
              <tr>
                <th
                  v-for="(col, idx) in copy.setupSection.taskTableCols"
                  :key="col"
                  scope="col"
                  :class="idx === 2 ? 'rgh-cmp-col-rg' : undefined">
                  {{ col }}
                </th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="task in filteredTasks" :key="`${activeModelId}-${task.id}`">
                <th scope="row" class="rgh-cmp-criterion-cell">
                  <div class="rgh-mono rgh-bm-task-id">{{ task.id }}</div>
                  <div class="rgh-bm-task-title">{{ getTaskMeta(task).title }}</div>
                  <div class="rgh-bm-task-desc">{{ getTaskMeta(task).description }}</div>
                </th>
                <td class="rgh-bm-task-cat">{{ getTaskMeta(task).category }}</td>
                <td
                  v-for="(arm, aIdx) in ARM_ORDER"
                  :key="`${task.id}-${arm}`"
                  class="rgh-mono"
                  :class="[
                    aIdx === 0 ? 'rgh-cmp-cell-rg' : 'rgh-cmp-cell-alt',
                    !task.results[activeModelId][arm].pass
                      ? 'rgh-bm-cell-worst'
                      : task.results[activeModelId][arm].tokens === minTokensForTask(task)
                        ? 'rgh-bm-cell-best'
                        : undefined,
                  ]">
                  <div>
                    <strong>{{ task.results[activeModelId][arm].pass ? "PASS" : "FAIL" }}</strong>
                    · {{ fmtNum(task.results[activeModelId][arm].tokens) }}t
                  </div>
                  <div class="rgh-bm-task-sub">
                    {{ task.results[activeModelId][arm].turns }}T ·
                    {{ task.results[activeModelId][arm].wallSec.toFixed(1) }}s
                  </div>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
    </section>

    <!-- 4. Surface Band: Complete 4-Pillar Matrix across all 6 Arms -->
    <section id="full-matrix" class="rgh-prim-band is-surface">
      <div class="rgh-container">
        <div class="rgh-bm-matrix-header-row">
          <div class="rgh-bm-section-head">
            <div class="rgh-mono rgh-prim-eyebrow">{{ copy.page.matrixEyebrow }}</div>
            <h2 class="rgh-prim-h2">
              {{ copy.page.matrixHeading }} ({{ activeModel.shortLabel }})
            </h2>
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
              <tr v-for="row in activeModel.matrixRows" :key="`${activeModelId}-${row.metric}`">
                <th scope="row" class="rgh-cmp-criterion-cell">{{ row.metric }}</th>
                <td
                  v-for="(cell, cIdx) in rowCells(row.cells)"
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
