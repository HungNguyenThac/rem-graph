<script setup lang="ts">
import { computed, onUnmounted, ref } from "vue";
import MarketingShell from "../MarketingShell.vue";
import PageHero from "../primitives/PageHero.vue";
import FeatureSplit from "../primitives/FeatureSplit.vue";
import FaqAccordion from "../primitives/FaqAccordion.vue";
import CtaBanner from "../primitives/CtaBanner.vue";
import { type HomeLocale, REPO_URL, localizePath } from "../data";
import { DOWNLOAD_COPY, type InstallTabId } from "./download-data";

const props = withDefaults(
  defineProps<{
    locale?: HomeLocale;
  }>(),
  {
    locale: "en",
  },
);

const copy = computed(() => DOWNLOAD_COPY[props.locale]);
const link = (href: string) => localizePath(href, props.locale);

const activeTab = ref<InstallTabId>("unix");
const tabRefs = ref<Array<HTMLButtonElement | null>>([]);
const copiedId = ref<string | null>(null);
const liveAnnouncement = ref("");
let copyTimer: ReturnType<typeof setTimeout> | null = null;

const activeTabContent = computed(
  () => copy.value.tabs.items.find((item) => item.id === activeTab.value) ?? copy.value.tabs.items[0],
);

const setTabRef = (el: unknown, idx: number) => {
  tabRefs.value[idx] = el instanceof HTMLButtonElement ? el : null;
};

const onTabKeydown = (e: KeyboardEvent, idx: number) => {
  const items = copy.value.tabs.items;
  let nextIdx: number | null = null;
  if (e.key === "ArrowRight") nextIdx = (idx + 1) % items.length;
  else if (e.key === "ArrowLeft") nextIdx = (idx - 1 + items.length) % items.length;
  else if (e.key === "Home") nextIdx = 0;
  else if (e.key === "End") nextIdx = items.length - 1;
  if (nextIdx !== null) {
    e.preventDefault();
    activeTab.value = items[nextIdx].id;
    tabRefs.value[nextIdx]?.focus();
  }
};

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
  liveAnnouncement.value = copy.value.tabs.copiedAnnouncement;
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
  <MarketingShell :locale="props.locale" page-path="/download">
    <PageHero
      :eyebrow="copy.hero.eyebrow"
      :title="copy.hero.title"
      :subtitle="copy.hero.subtitle"
      :primary-cta="{ label: copy.hero.primaryCta, href: link('/docs/guide/quick-start') }"
      :secondary-cta="{ label: copy.hero.secondaryCta, href: link('/docs/guide/install') }"
      theme="light"
      align="center"
    />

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

    <!-- OS Install Tabs -->
    <section id="install-options" class="rgh-prim-band is-light">
      <div class="rgh-container">
        <div class="rgh-sub-sec-head js-reveal-up">
          <div class="rgh-mono rgh-prim-eyebrow">{{ copy.tabs.eyebrow }}</div>
          <h2 class="rgh-prim-h2">{{ copy.tabs.heading }}</h2>
        </div>

        <div class="rgh-sub-tabs-card js-reveal-up">
          <div role="tablist" :aria-label="copy.tabs.tablistLabel" class="rgh-sub-tablist">
            <button
              v-for="(tab, idx) in copy.tabs.items"
              :id="`rgh-dl-tab-${tab.id}`"
              :key="tab.id"
              :ref="(el) => setTabRef(el, idx)"
              type="button"
              role="tab"
              :aria-selected="activeTab === tab.id ? 'true' : 'false'"
              aria-controls="rgh-dl-panel"
              :tabindex="activeTab === tab.id ? 0 : -1"
              class="rgh-sub-tab"
              :class="{ 'is-active': activeTab === tab.id }"
              @click="activeTab = tab.id"
              @keydown="onTabKeydown($event, idx)"
            >
              {{ tab.label }}
            </button>
          </div>

          <div
            id="rgh-dl-panel"
            role="tabpanel"
            :aria-labelledby="`rgh-dl-tab-${activeTabContent.id}`"
            tabindex="0"
            class="rgh-sub-tabpanel"
          >
            <p class="rgh-sub-tab-lead">{{ activeTabContent.lead }}</p>

            <div v-if="activeTabContent.showArchiveTable" style="margin-bottom: 20px">
              <div class="rgh-sub-table-wrap">
                <table class="rgh-sub-table">
                  <thead>
                    <tr>
                      <th v-for="col in copy.tabs.archiveColumns" :key="col" scope="col">{{ col }}</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr v-for="row in copy.tabs.archiveRows" :key="row.target">
                      <td><strong>{{ row.platform }}</strong></td>
                      <td><code>{{ row.target }}</code></td>
                      <td><code>{{ row.archive }}</code></td>
                      <td>{{ row.notes }}</td>
                    </tr>
                  </tbody>
                </table>
              </div>
              <div style="margin-top: 12px">
                <a
                  :href="`${REPO_URL}/releases`"
                  target="_blank"
                  rel="noopener noreferrer"
                  class="rgh-inline-link"
                >
                  {{ copy.tabs.releasesLinkLabel }}
                </a>
              </div>
            </div>

            <div class="rgh-sub-code-stack">
              <div v-for="cmd in activeTabContent.commands" :key="cmd.id" class="rgh-sub-code-card">
                <div class="rgh-sub-code-head">
                  <span class="rgh-sub-code-title">{{ cmd.title }}</span>
                  <button
                    type="button"
                    class="rgh-sub-copy-btn"
                    :class="{ 'is-copied': copiedId === cmd.id }"
                    :aria-label="`${copy.tabs.copyLabel} ${cmd.title}`"
                    @click="handleCopy(cmd.id, cmd.code)"
                  >
                    <span>{{ copiedId === cmd.id ? copy.tabs.copiedLabel : copy.tabs.copyLabel }}</span>
                  </button>
                </div>
                <pre class="rgh-sub-pre"><code>{{ cmd.code }}</code></pre>
              </div>
            </div>

            <p class="rgh-sub-note">{{ activeTabContent.note }}</p>
          </div>
        </div>

        <span role="status" aria-live="polite" class="rgh-sr-only">{{ liveAnnouncement }}</span>
      </div>
    </section>

    <!-- Optional 32 MB Offline Model -->
    <FeatureSplit
      :eyebrow="copy.model.eyebrow"
      :title="copy.model.title"
      :description="copy.model.description"
      :bullets="copy.model.bullets"
      :cta="{ label: copy.model.ctaLabel, href: link('/docs/guide/install') }"
      theme="dark"
    >
      <template #visual>
        <div class="rgh-sub-code-card">
          <div class="rgh-sub-code-head">
            <span class="rgh-sub-code-title">{{ copy.model.codeTitle }}</span>
            <button
              type="button"
              class="rgh-sub-copy-btn"
              :class="{ 'is-copied': copiedId === 'model-opt' }"
              :aria-label="`${copy.tabs.copyLabel} ${copy.model.codeTitle}`"
              @click="handleCopy('model-opt', copy.model.code)"
            >
              <span>{{ copiedId === "model-opt" ? copy.tabs.copiedLabel : copy.tabs.copyLabel }}</span>
            </button>
          </div>
          <pre class="rgh-sub-pre"><code>{{ copy.model.code }}</code></pre>
        </div>
        <p class="rgh-sub-note">{{ copy.model.note }}</p>
      </template>
    </FeatureSplit>

    <!-- Verify & First Index Steps -->
    <section class="rgh-prim-band is-surface">
      <div class="rgh-container">
        <div class="rgh-sub-sec-head js-reveal-up">
          <div class="rgh-mono rgh-prim-eyebrow">{{ copy.verify.eyebrow }}</div>
          <h2 class="rgh-prim-h2">{{ copy.verify.title }}</h2>
          <p class="rgh-prim-desc">{{ copy.verify.description }}</p>
        </div>

        <div class="rgh-sub-grid cols-3 js-reveal-up">
          <div v-for="step in copy.verify.steps" :key="step.cmdId" class="rgh-sub-card">
            <div class="rgh-sub-card-tag">{{ step.tag }}</div>
            <h3 class="rgh-sub-card-title">{{ step.title }}</h3>
            <p class="rgh-sub-card-desc">{{ step.desc }}</p>
            <div class="rgh-sub-code-card" style="margin-top: auto">
              <div class="rgh-sub-code-head">
                <span class="rgh-sub-code-title">shell</span>
                <button
                  type="button"
                  class="rgh-sub-copy-btn"
                  :class="{ 'is-copied': copiedId === step.cmdId }"
                  :aria-label="`${copy.tabs.copyLabel} ${step.title}`"
                  @click="handleCopy(step.cmdId, step.cmd)"
                >
                  <span>{{ copiedId === step.cmdId ? copy.tabs.copiedLabel : copy.tabs.copyLabel }}</span>
                </button>
              </div>
              <pre class="rgh-sub-pre"><code>{{ step.cmd }}</code></pre>
            </div>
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
      :primary-cta="{ label: copy.cta.primaryLabel, href: link('/docs/guide/quick-start') }"
      :secondary-cta="{ label: copy.cta.secondaryLabel, href: link('/docs/guide/agents') }"
      theme="dark"
    />
  </MarketingShell>
</template>
