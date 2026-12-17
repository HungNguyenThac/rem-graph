<script setup lang="ts">
import { computed, ref } from "vue";
import type { HomeLocale } from "../data";
import {
  PILLAR1_DATA,
  PILLAR2_DATA,
  type BenchmarkChartId,
  type BenchmarkModelId,
  type BenchmarkSectionCopy,
} from "../benchmark-data";
import BenchmarkChartCanvas from "./BenchmarkChartCanvas.vue";
import {
  buildAccuracyChart,
  buildAgentTokensChart,
  buildPeakRamChart,
  buildRepoChart,
  buildSchemaChart,
  fmtNum,
} from "./benchmark-charts";

const props = defineProps<{
  copy: BenchmarkSectionCopy;
  locale: HomeLocale;
  modelId: BenchmarkModelId;
}>();

const emit = defineEmits<{
  "update:modelId": [model: BenchmarkModelId];
}>();

const MODEL_ORDER: readonly BenchmarkModelId[] = ["hydrogen-high", "neon-medium"];
const TAB_ORDER: readonly BenchmarkChartId[] = [
  "agent-tokens",
  "repo-breakdown",
  "system-schema",
  "accuracy",
];

const activeTab = ref<BenchmarkChartId>("agent-tokens");
const showTable = ref(false);
const modelTabRefs = ref<Array<HTMLButtonElement | null>>([]);
const tabRefs = ref<Array<HTMLButtonElement | null>>([]);

const activeModel = computed(() => props.copy.models[props.modelId]);
const activeMeta = computed(() => props.copy.tabs[activeTab.value]);

const agentChart = computed(() => buildAgentTokensChart(props.copy, props.modelId));
const scultaChart = computed(() =>
  buildRepoChart(
    activeModel.value.sculta,
    props.copy,
    props.modelId === "hydrogen-high" ? -60 : -100,
    props.modelId === "hydrogen-high" ? 80 : 100,
  ),
);
const enterpriseChart = computed(() =>
  buildRepoChart(
    activeModel.value.enterprise,
    props.copy,
    props.modelId === "hydrogen-high" ? -80 : -100,
    props.modelId === "hydrogen-high" ? 40 : 100,
  ),
);
const ramChart = computed(() => buildPeakRamChart(props.copy));
const schemaChart = computed(() => buildSchemaChart(props.copy));
const accScultaChart = computed(() => buildAccuracyChart("sculta", props.copy));
const accEnterpriseChart = computed(() => buildAccuracyChart("enterprise", props.copy));

const setModelTabRef = (el: unknown, idx: number) => {
  modelTabRefs.value[idx] = el instanceof HTMLButtonElement ? el : null;
};

const onModelKeydown = (e: KeyboardEvent, idx: number) => {
  let nextIdx: number | null = null;
  if (e.key === "ArrowRight" || e.key === "ArrowLeft") nextIdx = (idx + 1) % MODEL_ORDER.length;
  else if (e.key === "Home") nextIdx = 0;
  else if (e.key === "End") nextIdx = MODEL_ORDER.length - 1;
  if (nextIdx !== null) {
    e.preventDefault();
    emit("update:modelId", MODEL_ORDER[nextIdx]);
    modelTabRefs.value[nextIdx]?.focus();
  }
};

const setTabRef = (el: unknown, idx: number) => {
  tabRefs.value[idx] = el instanceof HTMLButtonElement ? el : null;
};

const selectTab = (id: BenchmarkChartId, idx: number, focusTab = false) => {
  activeTab.value = id;
  const el = tabRefs.value[idx];
  if (el && focusTab) el.focus();
};

const onTabKeydown = (e: KeyboardEvent, idx: number) => {
  let nextIdx: number | null = null;
  if (e.key === "ArrowRight") nextIdx = (idx + 1) % TAB_ORDER.length;
  else if (e.key === "ArrowLeft") nextIdx = (idx - 1 + TAB_ORDER.length) % TAB_ORDER.length;
  else if (e.key === "Home") nextIdx = 0;
  else if (e.key === "End") nextIdx = TAB_ORDER.length - 1;
  if (nextIdx !== null) {
    e.preventDefault();
    selectTab(TAB_ORDER[nextIdx], nextIdx, true);
  }
};

const fmtOpt = (n: number | null, digits = 2) => (n === null ? "—" : n.toFixed(digits));
</script>

<template>
  <section id="charts" data-nav-theme="dark" class="rgh-dark-sec">
    <div class="rgh-container">
      <div class="rgh-sec-header">
        <div class="rgh-pill-dark">
          <span class="rgh-pill-dark-dot" aria-hidden="true" />
          <span>{{ copy.explorer.pill }}</span>
        </div>
        <h2 class="rgh-h2 rgh-h2-spaced rgh-bm-dark-h2">
          {{ copy.explorer.heading }}
        </h2>
      </div>

      <!-- Primary 2-Tab Model Switcher: Hydrogen High vs Neon Medium -->
      <div role="tablist" :aria-label="copy.modelTabs.label" class="rgh-bm-model-tabs">
        <button
          id="rgh-bm-model-hydrogen-high"
          :ref="(el) => setModelTabRef(el, 0)"
          role="tab"
          type="button"
          :aria-selected="props.modelId === 'hydrogen-high' ? 'true' : 'false'"
          :tabindex="props.modelId === 'hydrogen-high' ? 0 : -1"
          class="rgh-bm-model-tab"
          :class="{ 'is-active': props.modelId === 'hydrogen-high' }"
          @click="emit('update:modelId', 'hydrogen-high')"
          @keydown="onModelKeydown($event, 0)">
          <span class="rgh-bm-model-tab-title">{{ copy.modelTabs.hydrogenLabel }}</span>
          <span class="rgh-mono rgh-bm-model-tab-sub">{{ copy.modelTabs.hydrogenSub }}</span>
        </button>

        <button
          id="rgh-bm-model-neon-medium"
          :ref="(el) => setModelTabRef(el, 1)"
          role="tab"
          type="button"
          :aria-selected="props.modelId === 'neon-medium' ? 'true' : 'false'"
          :tabindex="props.modelId === 'neon-medium' ? 0 : -1"
          class="rgh-bm-model-tab"
          :class="{ 'is-active': props.modelId === 'neon-medium' }"
          @click="emit('update:modelId', 'neon-medium')"
          @keydown="onModelKeydown($event, 1)">
          <span class="rgh-bm-model-tab-title">{{ copy.modelTabs.neonLabel }}</span>
          <span class="rgh-mono rgh-bm-model-tab-sub">{{ copy.modelTabs.neonSub }}</span>
        </button>
      </div>

      <!-- Dark Interactive Explorer Panel -->
      <div class="rgh-workloads-panel">
        <div role="tablist" :aria-label="copy.explorer.tablistLabel" class="rgh-tablist">
          <button
            v-for="(tabId, idx) in TAB_ORDER"
            :id="`rgh-bm-tab-${tabId}`"
            :key="tabId"
            :ref="(el) => setTabRef(el, idx)"
            role="tab"
            type="button"
            :aria-selected="activeTab === tabId ? 'true' : 'false'"
            aria-controls="rgh-bm-panel"
            :tabindex="activeTab === tabId ? 0 : -1"
            class="rgh-tab rgh-bm-tab-item"
            :class="{ 'is-active': activeTab === tabId }"
            @click="selectTab(tabId, idx)"
            @keydown="onTabKeydown($event, idx)">
            {{ copy.tabs[tabId].label }}
          </button>
        </div>

        <span class="rgh-stage-hint" aria-hidden="true">{{ copy.explorer.scrollHint }}</span>

        <div
          id="rgh-bm-panel"
          role="tabpanel"
          :aria-labelledby="`rgh-bm-tab-${activeTab}`"
          tabindex="0">
          <div class="rgh-stage rgh-bm-stage">
            <!-- Dimension 1: Total Agent Tokens (12 tasks) -->
            <figure v-if="activeTab === 'agent-tokens'" class="rgh-bm-figure">
              <BenchmarkChartCanvas
                :key="`agent-${props.locale}-${props.modelId}`"
                :config="agentChart.config"
                :value-labels="agentChart.valueLabels"
                :aria-label="activeMeta.title"
                aria-describedby="rgh-bm-takeaway"
                :fallback-text="copy.ui.noJsFallback"
                :height="320"
                :min-width="560" />
              <figcaption class="rgh-bm-caption">{{ activeMeta.caption }}</figcaption>
            </figure>

            <!-- Dimension 2: Repo Breakdown (sculta vs anhduong-academy) -->
            <figure v-else-if="activeTab === 'repo-breakdown'" class="rgh-bm-figure">
              <div class="rgh-bm-dual-grid">
                <div class="rgh-bm-subcard">
                  <h3 class="rgh-bm-subcard-title">{{ copy.ui.scultaHeading }}</h3>
                  <p class="rgh-bm-subcard-sub">{{ copy.ui.scultaSub }}</p>
                  <div class="rgh-bm-subcard-canvas">
                    <BenchmarkChartCanvas
                      :key="`sculta-${props.locale}-${props.modelId}`"
                      :config="scultaChart.config"
                      :value-labels="scultaChart.valueLabels"
                      :aria-label="copy.ui.scultaHeading"
                      aria-describedby="rgh-bm-takeaway"
                      :fallback-text="copy.ui.noJsFallback"
                      :height="270"
                      :min-width="380" />
                  </div>
                </div>

                <div class="rgh-bm-subcard">
                  <h3 class="rgh-bm-subcard-title">{{ copy.ui.enterpriseHeading }}</h3>
                  <p class="rgh-bm-subcard-sub">{{ copy.ui.enterpriseSub }}</p>
                  <div class="rgh-bm-subcard-canvas">
                    <BenchmarkChartCanvas
                      :key="`enterprise-${props.locale}-${props.modelId}`"
                      :config="enterpriseChart.config"
                      :value-labels="enterpriseChart.valueLabels"
                      :aria-label="copy.ui.enterpriseHeading"
                      aria-describedby="rgh-bm-takeaway"
                      :fallback-text="copy.ui.noJsFallback"
                      :height="270"
                      :min-width="380" />
                  </div>
                </div>
              </div>
              <figcaption class="rgh-bm-caption">{{ activeMeta.caption }}</figcaption>
            </figure>

            <!-- Dimension 3: Pillar 1 — System Performance & MCP Schema -->
            <figure v-else-if="activeTab === 'system-schema'" class="rgh-bm-figure">
              <div class="rgh-bm-dual-grid">
                <div class="rgh-bm-subcard">
                  <h3 class="rgh-bm-subcard-title">{{ copy.ui.ramHeading }}</h3>
                  <p class="rgh-bm-subcard-sub">{{ copy.ui.ramSub }}</p>
                  <div class="rgh-bm-subcard-canvas">
                    <BenchmarkChartCanvas
                      :key="`ram-${props.locale}`"
                      :config="ramChart.config"
                      :value-labels="ramChart.valueLabels"
                      :aria-label="copy.ui.ramHeading"
                      aria-describedby="rgh-bm-takeaway"
                      :fallback-text="copy.ui.noJsFallback"
                      :height="260"
                      :min-width="380" />
                  </div>
                </div>

                <div class="rgh-bm-subcard">
                  <h3 class="rgh-bm-subcard-title">{{ copy.ui.schemaHeading }}</h3>
                  <p class="rgh-bm-subcard-sub">{{ copy.ui.schemaSub }}</p>
                  <div class="rgh-bm-subcard-canvas">
                    <BenchmarkChartCanvas
                      :key="`schema-${props.locale}`"
                      :config="schemaChart.config"
                      :value-labels="schemaChart.valueLabels"
                      :aria-label="copy.ui.schemaHeading"
                      aria-describedby="rgh-bm-takeaway"
                      :fallback-text="copy.ui.noJsFallback"
                      :height="260"
                      :min-width="380" />
                  </div>
                </div>
              </div>
              <figcaption class="rgh-bm-caption">{{ activeMeta.caption }}</figcaption>
            </figure>

            <!-- Dimension 4: Pillar 2 — Graph & Retrieval Accuracy -->
            <figure v-else class="rgh-bm-figure">
              <div class="rgh-bm-dual-grid">
                <div class="rgh-bm-subcard">
                  <h3 class="rgh-bm-subcard-title">{{ copy.ui.accuracyScultaHeading }}</h3>
                  <p class="rgh-bm-subcard-sub">{{ copy.ui.accuracyScultaSub }}</p>
                  <div class="rgh-bm-subcard-canvas">
                    <BenchmarkChartCanvas
                      :key="`acc-sculta-${props.locale}`"
                      :config="accScultaChart.config"
                      :value-labels="accScultaChart.valueLabels"
                      :aria-label="copy.ui.accuracyScultaHeading"
                      aria-describedby="rgh-bm-takeaway"
                      :fallback-text="copy.ui.noJsFallback"
                      :height="290"
                      :min-width="380" />
                  </div>
                </div>

                <div class="rgh-bm-subcard">
                  <h3 class="rgh-bm-subcard-title">{{ copy.ui.accuracyEnterpriseHeading }}</h3>
                  <p class="rgh-bm-subcard-sub">{{ copy.ui.accuracyEnterpriseSub }}</p>
                  <div class="rgh-bm-subcard-canvas">
                    <BenchmarkChartCanvas
                      :key="`acc-enterprise-${props.locale}`"
                      :config="accEnterpriseChart.config"
                      :value-labels="accEnterpriseChart.valueLabels"
                      :aria-label="copy.ui.accuracyEnterpriseHeading"
                      aria-describedby="rgh-bm-takeaway"
                      :fallback-text="copy.ui.noJsFallback"
                      :height="290"
                      :min-width="380" />
                  </div>
                </div>
              </div>
              <figcaption class="rgh-bm-caption">{{ activeMeta.caption }}</figcaption>
            </figure>
          </div>

          <!-- 2-Column Details -->
          <div class="rgh-workload-details">
            <div>
              <h3 class="rgh-workload-title">{{ activeMeta.title }}</h3>
              <p id="rgh-bm-takeaway" class="rgh-workload-desc">
                {{ activeMeta.takeaway[props.modelId] }}
              </p>
              <button
                type="button"
                class="rgh-bm-table-toggle"
                :aria-expanded="showTable ? 'true' : 'false'"
                :aria-controls="showTable ? 'rgh-bm-data-table' : undefined"
                @click="showTable = !showTable">
                {{ showTable ? copy.explorer.toggleTableHide : copy.explorer.toggleTableShow }}
              </button>
            </div>

            <div class="rgh-meta-list">
              <div class="rgh-meta-row">
                <div class="rgh-meta-k">{{ copy.explorer.metaLabels.corpus }}</div>
                <p class="rgh-meta-v">{{ activeMeta.corpus }}</p>
              </div>
              <div class="rgh-meta-row">
                <div class="rgh-meta-k">{{ copy.explorer.metaLabels.setup }}</div>
                <p class="rgh-meta-v">{{ activeMeta.setup }}</p>
              </div>
              <div class="rgh-meta-row">
                <div class="rgh-meta-k">{{ copy.explorer.metaLabels.tradeoff }}</div>
                <p class="rgh-meta-v">{{ activeMeta.tradeoff }}</p>
              </div>
            </div>
          </div>

          <!-- Collapsible Raw Data Table -->
          <div
            v-if="showTable"
            id="rgh-bm-data-table"
            role="region"
            tabindex="0"
            :aria-label="copy.explorer.tableRegionLabel"
            class="rgh-bm-table-wrap">
            <table v-if="activeTab === 'agent-tokens'" class="rgh-bm-table">
              <caption class="rgh-sr-only">
                {{
                  activeMeta.title
                }}
              </caption>
              <thead>
                <tr>
                  <th v-for="col in copy.ui.agentCols" :key="col" scope="col">{{ col }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="row in activeModel.totals" :key="`atbl-${row.id}`">
                  <th scope="row">{{ row.label }}</th>
                  <td class="rgh-mono">{{ row.passRate }}</td>
                  <td class="rgh-mono">{{ fmtNum(row.totalTokens) }} ({{ row.deltaVsNoMcp }})</td>
                  <td class="rgh-mono">{{ fmtNum(row.uncachedTokens) }}</td>
                  <td class="rgh-mono">{{ row.avgTurns.toFixed(2) }}</td>
                  <td class="rgh-mono">{{ row.wallSec.toFixed(1) }}s</td>
                </tr>
              </tbody>
            </table>

            <table v-else-if="activeTab === 'repo-breakdown'" class="rgh-bm-table">
              <caption class="rgh-sr-only">
                {{
                  activeMeta.title
                }}
              </caption>
              <thead>
                <tr>
                  <th v-for="col in copy.ui.repoCols" :key="col" scope="col">{{ col }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="row in activeModel.sculta" :key="`rs-${row.id}`">
                  <th scope="row">sculta · {{ row.shortLabel }}</th>
                  <td class="rgh-mono">{{ row.passRate }}</td>
                  <td class="rgh-mono">{{ fmtNum(row.fullTokens) }} ({{ row.deltaVsNoMcp }})</td>
                  <td class="rgh-mono">{{ fmtNum(row.uncachedTokens) }}</td>
                  <td class="rgh-mono">{{ row.avgTurns.toFixed(2) }} · {{ row.adoptionPct }}</td>
                  <td class="rgh-mono">{{ row.wallSec.toFixed(1) }}s</td>
                </tr>
                <tr v-for="row in activeModel.enterprise" :key="`re-${row.id}`">
                  <th scope="row">enterprise-private · {{ row.shortLabel }}</th>
                  <td class="rgh-mono">{{ row.passRate }}</td>
                  <td class="rgh-mono">{{ fmtNum(row.fullTokens) }} ({{ row.deltaVsNoMcp }})</td>
                  <td class="rgh-mono">{{ fmtNum(row.uncachedTokens) }}</td>
                  <td class="rgh-mono">{{ row.avgTurns.toFixed(2) }} · {{ row.adoptionPct }}</td>
                  <td class="rgh-mono">{{ row.wallSec.toFixed(1) }}s</td>
                </tr>
              </tbody>
            </table>

            <table v-else-if="activeTab === 'system-schema'" class="rgh-bm-table">
              <caption class="rgh-sr-only">
                {{
                  activeMeta.title
                }}
              </caption>
              <thead>
                <tr>
                  <th v-for="col in copy.ui.pillar1Cols" :key="col" scope="col">{{ col }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="row in PILLAR1_DATA" :key="`p1-${row.id}`">
                  <th scope="row">{{ row.label }}</th>
                  <td class="rgh-mono">{{ row.scultaColdSec }}s / {{ row.scultaIncMs }}ms</td>
                  <td class="rgh-mono">{{ row.scultaRamMb }}MB / {{ row.scultaDiskMb }}MB</td>
                  <td class="rgh-mono">
                    {{ row.enterpriseColdSec }}s / {{ row.enterpriseIncMs }}ms
                  </td>
                  <td class="rgh-mono">
                    {{ row.enterpriseRamMb }}MB / {{ row.enterpriseDiskMb }}MB
                  </td>
                  <td class="rgh-mono">{{ fmtNum(row.schemaTokens) }} ({{ row.toolCount }})</td>
                </tr>
              </tbody>
            </table>

            <table v-else class="rgh-bm-table">
              <caption class="rgh-sr-only">
                {{
                  activeMeta.title
                }}
              </caption>
              <thead>
                <tr>
                  <th v-for="col in copy.ui.pillar2Cols" :key="col" scope="col">{{ col }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="row in PILLAR2_DATA" :key="`p2-${row.id}`">
                  <th scope="row">{{ row.label }}</th>
                  <td class="rgh-mono">
                    {{ fmtOpt(row.scultaPrecision) }} / {{ fmtOpt(row.scultaRecall) }} /
                    {{ fmtOpt(row.scultaF1) }}
                  </td>
                  <td class="rgh-mono">
                    {{ row.scultaDriftPct === null ? "—" : `${row.scultaDriftPct.toFixed(1)}%` }}
                  </td>
                  <td class="rgh-mono">
                    {{ row.scultaRecall5.toFixed(2) }} / {{ row.scultaRecall10.toFixed(2) }}
                  </td>
                  <td class="rgh-mono">
                    {{ fmtOpt(row.enterprisePrecision) }} / {{ fmtOpt(row.enterpriseRecall) }} /
                    {{ fmtOpt(row.enterpriseF1) }}
                  </td>
                  <td class="rgh-mono">
                    {{
                      row.enterpriseDriftPct === null
                        ? "—"
                        : `${row.enterpriseDriftPct.toFixed(1)}%`
                    }}
                  </td>
                  <td class="rgh-mono">
                    {{ row.enterpriseRecall5.toFixed(2) }} / {{ row.enterpriseRecall10.toFixed(2) }}
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      </div>

      <!-- Spectrum KPI Strip (updates with active model tab) -->
      <div class="rgh-metrics-wrap">
        <div class="rgh-spectrum" />
        <div class="rgh-metrics">
          <div v-for="stat in activeModel.stats" :key="`${props.modelId}-${stat.value}`">
            <div class="rgh-metric-val">{{ stat.value }}</div>
            <div class="rgh-metric-lbl">{{ stat.label }}</div>
          </div>
        </div>
        <div class="rgh-spectrum" />
      </div>
    </div>
  </section>
</template>
