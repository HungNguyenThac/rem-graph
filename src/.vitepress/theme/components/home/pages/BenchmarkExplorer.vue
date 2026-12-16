<script setup lang="ts">
import { computed, ref } from "vue";
import type { HomeLocale } from "../data";
import type { BenchmarkChartId, BenchmarkSectionCopy } from "../benchmark-data";
import BenchmarkChartCanvas from "./BenchmarkChartCanvas.vue";
import {
  buildLatencyChart,
  buildMonorepoChart,
  buildPretrainingChart,
  buildRamChart,
  buildResearchAuditChart,
  buildSuiteBreakdownChart,
  fmtNum,
} from "./benchmark-charts";

const props = defineProps<{
  copy: BenchmarkSectionCopy;
  locale: HomeLocale;
}>();

const TAB_ORDER: readonly BenchmarkChartId[] = [
  "monorepo-tokens",
  "pretraining-trap",
  "latency-ram",
  "suite-audit",
];

const activeTab = ref<BenchmarkChartId>("monorepo-tokens");
const showTable = ref(false);
const tabRefs = ref<Array<HTMLButtonElement | null>>([]);

const activeMeta = computed(() => props.copy.tabs[activeTab.value]);
const monorepoChart = computed(() => buildMonorepoChart(props.copy));
const pretrainingChart = computed(() => buildPretrainingChart(props.copy));
const latencyChart = computed(() => buildLatencyChart(props.copy));
const ramChart = computed(() => buildRamChart(props.copy));
const suiteChart = computed(() => buildSuiteBreakdownChart(props.copy));
const auditChart = computed(() => buildResearchAuditChart(props.copy));

const ramByOrder = computed(() => {
  const [rg, cgRust, cgTs] = props.copy.latencyRam.ramBars;
  return { rg, cgTs, cgRust };
});

const auditByArm = computed(() => {
  const map = new Map(props.copy.suiteAudit.auditRows.map((r) => [r.id, r]));
  return {
    rg: map.get("rg"),
    noMcp: map.get("no-mcp"),
    cgTs: map.get("cg-ts"),
    cgRust: map.get("cg-rust"),
  };
});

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

      <!-- Homepage HomeWorkloads-aligned Dark Panel -->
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
          <!-- Stage matching .rgh-stage -->
          <div class="rgh-stage rgh-bm-stage">
            <!-- Tab 1: 2.49M LOC Stacked Horizontal Bar (4 core arms) -->
            <figure v-if="activeTab === 'monorepo-tokens'" class="rgh-bm-figure">
              <BenchmarkChartCanvas
                :key="`mono-${props.locale}`"
                :config="monorepoChart.config"
                :value-labels="monorepoChart.valueLabels"
                :aria-label="activeMeta.title"
                aria-describedby="rgh-bm-takeaway"
                :fallback-text="copy.ui.noJsFallback"
                :height="290"
                :min-width="540" />
              <figcaption class="rgh-bm-caption">{{ activeMeta.caption }}</figcaption>
            </figure>

            <!-- Tab 2: Slope LineChart — Public tokio -> Private Monorepo -->
            <figure v-else-if="activeTab === 'pretraining-trap'" class="rgh-bm-figure">
              <BenchmarkChartCanvas
                :key="`pre-${props.locale}`"
                :config="pretrainingChart.config"
                :value-labels="pretrainingChart.valueLabels"
                :aria-label="activeMeta.title"
                aria-describedby="rgh-bm-takeaway"
                :fallback-text="copy.ui.noJsFallback"
                :height="340"
                :min-width="590" />

              <div class="rgh-bm-editorial-note">
                <h3 class="rgh-bm-trap-title">{{ copy.pretraining.calloutTitle }}</h3>
                <p class="rgh-bm-trap-body">{{ copy.pretraining.calloutBody }}</p>
                <ul class="rgh-bm-trap-points">
                  <li v-for="pt in copy.pretraining.calloutPoints" :key="pt.label">
                    <strong>{{ pt.label }}:</strong> {{ pt.text }}
                  </li>
                </ul>
              </div>
              <figcaption class="rgh-bm-caption">{{ activeMeta.caption }}</figcaption>
            </figure>

            <!-- Tab 3: Dual Bar Charts — Latency & Peak RAM -->
            <figure v-else-if="activeTab === 'latency-ram'" class="rgh-bm-figure">
              <div class="rgh-bm-dual-grid">
                <div class="rgh-bm-subcard">
                  <h3 class="rgh-bm-subcard-title">{{ copy.latencyRam.latencyHeading }}</h3>
                  <p class="rgh-bm-subcard-sub">{{ copy.latencyRam.latencySub }}</p>
                  <div class="rgh-bm-subcard-canvas">
                    <BenchmarkChartCanvas
                      :key="`lat-${props.locale}`"
                      :config="latencyChart.config"
                      :value-labels="latencyChart.valueLabels"
                      :aria-label="copy.latencyRam.latencyHeading"
                      aria-describedby="rgh-bm-takeaway"
                      :fallback-text="copy.ui.noJsFallback"
                      :height="270"
                      :min-width="400" />
                  </div>
                </div>

                <div class="rgh-bm-subcard">
                  <h3 class="rgh-bm-subcard-title">{{ copy.latencyRam.ramHeading }}</h3>
                  <p class="rgh-bm-subcard-sub">{{ copy.latencyRam.ramSub }}</p>
                  <div class="rgh-bm-subcard-canvas">
                    <BenchmarkChartCanvas
                      :key="`ram-${props.locale}`"
                      :config="ramChart.config"
                      :value-labels="ramChart.valueLabels"
                      :aria-label="copy.latencyRam.ramHeading"
                      aria-describedby="rgh-bm-takeaway"
                      :fallback-text="copy.ui.noJsFallback"
                      :height="230"
                      :min-width="400" />
                  </div>
                  <p class="rgh-bm-inline-note">{{ copy.latencyRam.jakedismoNote }}</p>
                </div>
              </div>
              <figcaption class="rgh-bm-caption">{{ activeMeta.caption }}</figcaption>
            </figure>

            <!-- Tab 4: Task Category Breakdown & Multi-File Research Audit -->
            <figure v-else class="rgh-bm-figure">
              <div class="rgh-bm-dual-grid">
                <div class="rgh-bm-subcard">
                  <div class="rgh-bm-replay-head">
                    <div>
                      <h3 class="rgh-bm-subcard-title">{{ copy.suiteAudit.suiteHeading }}</h3>
                      <p class="rgh-bm-subcard-sub">{{ copy.suiteAudit.suiteSub }}</p>
                    </div>
                    <span class="rgh-mono rgh-bm-replay-num is-flat">
                      {{ copy.suiteAudit.suiteBadge }}
                    </span>
                  </div>
                  <div class="rgh-bm-subcard-canvas">
                    <BenchmarkChartCanvas
                      :key="`suite-${props.locale}`"
                      :config="suiteChart.config"
                      :value-labels="suiteChart.valueLabels"
                      :aria-label="copy.suiteAudit.suiteAria"
                      aria-describedby="rgh-bm-takeaway"
                      :fallback-text="copy.ui.noJsFallback"
                      :height="280"
                      :min-width="400" />
                  </div>
                </div>

                <div class="rgh-bm-subcard">
                  <div class="rgh-bm-replay-head">
                    <div>
                      <h3 class="rgh-bm-subcard-title">{{ copy.suiteAudit.auditHeading }}</h3>
                      <p class="rgh-bm-subcard-sub">{{ copy.suiteAudit.auditSub }}</p>
                    </div>
                    <span class="rgh-mono rgh-bm-replay-num is-flat">
                      {{ copy.suiteAudit.auditBadge }}
                    </span>
                  </div>
                  <div class="rgh-bm-subcard-canvas">
                    <BenchmarkChartCanvas
                      :key="`audit-${props.locale}`"
                      :config="auditChart.config"
                      :value-labels="auditChart.valueLabels"
                      :aria-label="copy.suiteAudit.auditAria"
                      aria-describedby="rgh-bm-takeaway"
                      :fallback-text="copy.ui.noJsFallback"
                      :height="250"
                      :min-width="400" />
                  </div>
                </div>
              </div>

              <p class="rgh-bm-inline-note">{{ copy.suiteAudit.note }}</p>
              <figcaption class="rgh-bm-caption">{{ activeMeta.caption }}</figcaption>
            </figure>
          </div>

          <!-- 2-Column Details matching HomeWorkloads .rgh-workload-details -->
          <div class="rgh-workload-details">
            <div>
              <h3 class="rgh-workload-title">{{ activeMeta.title }}</h3>
              <p id="rgh-bm-takeaway" class="rgh-workload-desc">{{ activeMeta.takeaway }}</p>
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

          <!-- Collapsible 100% Localized Raw Data Table -->
          <div
            v-if="showTable"
            id="rgh-bm-data-table"
            role="region"
            tabindex="0"
            :aria-label="copy.explorer.tableRegionLabel"
            class="rgh-bm-table-wrap">
            <table v-if="activeTab === 'monorepo-tokens'" class="rgh-bm-table">
              <caption class="rgh-sr-only">
                {{
                  activeMeta.title
                }}
              </caption>
              <thead>
                <tr>
                  <th v-for="col in copy.monorepo.columns" :key="col" scope="col">{{ col }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="row in copy.monorepo.rows" :key="`tbl-${row.id}`">
                  <th scope="row">{{ row.label }}</th>
                  <td>{{ row.passRate }}</td>
                  <td class="rgh-mono">{{ fmtNum(row.totalTokens) }} ({{ row.deltaLabel }})</td>
                  <td class="rgh-mono">{{ fmtNum(row.contentTokens) }}</td>
                  <td class="rgh-mono">{{ row.rawCharsLabel }}</td>
                </tr>
              </tbody>
            </table>

            <table v-else-if="activeTab === 'pretraining-trap'" class="rgh-bm-table">
              <caption class="rgh-sr-only">
                {{
                  activeMeta.title
                }}
              </caption>
              <thead>
                <tr>
                  <th v-for="col in copy.pretraining.columns" :key="col" scope="col">{{ col }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="row in copy.pretraining.rows" :key="`ptbl-${row.id}`">
                  <th scope="row">{{ row.label }}</th>
                  <td class="rgh-mono">{{ fmtNum(row.publicTokens) }} ({{ row.publicPass }})</td>
                  <td class="rgh-mono">{{ fmtNum(row.privateTokens) }} ({{ row.privatePass }})</td>
                  <td class="rgh-mono">{{ row.multiplierLabel }}</td>
                </tr>
              </tbody>
            </table>

            <table v-else-if="activeTab === 'latency-ram'" class="rgh-bm-table">
              <caption class="rgh-sr-only">
                {{
                  activeMeta.title
                }}
              </caption>
              <thead>
                <tr>
                  <th v-for="col in copy.latencyRam.columns" :key="col" scope="col">{{ col }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="row in copy.latencyRam.latencyRows" :key="`ltbl-${row.id}`">
                  <th scope="row">{{ row.tableLabel }}</th>
                  <td class="rgh-mono">
                    {{ row.rgMs.toFixed(1) }} ms · {{ row.rgRssMib.toFixed(1) }} MiB
                  </td>
                  <td class="rgh-mono">
                    {{ row.cgTsMs.toFixed(1) }} ms · {{ row.cgTsRssMib.toFixed(1) }} MiB
                  </td>
                  <td class="rgh-mono">
                    {{ row.cgRustMs.toFixed(1) }} ms · {{ row.cgRustRssMib.toFixed(1) }} MiB
                  </td>
                </tr>
                <tr>
                  <th scope="row">{{ copy.latencyRam.ramTableRowLabel }}</th>
                  <td class="rgh-mono">{{ ramByOrder.rg?.tableValue }}</td>
                  <td class="rgh-mono">{{ ramByOrder.cgTs?.tableValue }}</td>
                  <td class="rgh-mono">{{ ramByOrder.cgRust?.tableValue }}</td>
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
                  <th v-for="col in copy.suiteAudit.tableColumns" :key="col" scope="col">
                    {{ col }}
                  </th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="cat in copy.suiteAudit.categories" :key="`stbl-${cat.id}`">
                  <th scope="row">{{ cat.label }}</th>
                  <td class="rgh-mono">{{ fmtNum(cat.rgTokens) }} {{ copy.ui.tokUnit }}</td>
                  <td class="rgh-mono">{{ fmtNum(cat.noMcpTokens) }} {{ copy.ui.tokUnit }}</td>
                  <td class="rgh-mono">{{ fmtNum(cat.cgTsTokens) }} {{ copy.ui.tokUnit }}</td>
                  <td class="rgh-mono">{{ fmtNum(cat.cgRustTokens) }} {{ copy.ui.tokUnit }}</td>
                </tr>
                <tr>
                  <th scope="row">{{ copy.suiteAudit.auditTableRowLabel }}</th>
                  <td class="rgh-mono">
                    {{ auditByArm.rg?.qualityLabel }} ·
                    {{ fmtNum(auditByArm.rg?.apiTokens ?? 0) }}
                  </td>
                  <td class="rgh-mono">
                    {{ auditByArm.noMcp?.qualityLabel }} ·
                    {{ fmtNum(auditByArm.noMcp?.apiTokens ?? 0) }}
                  </td>
                  <td class="rgh-mono">
                    {{ auditByArm.cgTs?.qualityLabel }} ·
                    {{ fmtNum(auditByArm.cgTs?.apiTokens ?? 0) }}
                  </td>
                  <td class="rgh-mono">
                    {{ auditByArm.cgRust?.qualityLabel }} ·
                    {{ fmtNum(auditByArm.cgRust?.apiTokens ?? 0) }}
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      </div>

      <!-- Homepage HomeWorkloads-aligned Spectrum Metrics Strip -->
      <div class="rgh-metrics-wrap">
        <div class="rgh-spectrum" />
        <div class="rgh-metrics">
          <div v-for="stat in copy.page.stats" :key="stat.value">
            <div class="rgh-metric-val">{{ stat.value }}</div>
            <div class="rgh-metric-lbl">{{ stat.label }}</div>
          </div>
        </div>
        <div class="rgh-spectrum" />
      </div>
    </div>
  </section>
</template>
