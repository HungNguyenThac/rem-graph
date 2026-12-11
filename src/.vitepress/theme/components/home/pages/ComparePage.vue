<script setup lang="ts">
import { computed } from "vue";
import "../../../compare.css";
import MarketingShell from "../MarketingShell.vue";
import PageHero from "../primitives/PageHero.vue";
import FeatureSplit from "../primitives/FeatureSplit.vue";
import FaqAccordion from "../primitives/FaqAccordion.vue";
import CtaBanner from "../primitives/CtaBanner.vue";
import ProductVisualBlock from "./ProductVisualBlock.vue";
import { type HomeLocale, localizePath } from "../data";
import { COPY_LABELS, useCopyToClipboard } from "../useCopyToClipboard";
import type { ComparePageCopy, CompareStatus, LocalizedComparePage } from "./compare-types";

const STATUS_BADGE: Record<CompareStatus, { glyph: string; label: Record<HomeLocale, string> }> = {
  yes: {
    glyph: "✓",
    label: { en: "Native", zh: "原生支持", vi: "Hỗ trợ gốc" },
  },
  partial: {
    glyph: "◐",
    label: { en: "Partial", zh: "部分支持", vi: "Một phần" },
  },
  no: {
    glyph: "✕",
    label: { en: "Missing", zh: "不支持", vi: "Không có" },
  },
};

const props = withDefaults(
  defineProps<{
    data: LocalizedComparePage;
    locale?: HomeLocale;
  }>(),
  {
    locale: "en",
  },
);

const copy = computed<ComparePageCopy>(() => props.data[props.locale]);
const labels = computed(() => COPY_LABELS[props.locale]);
const link = (href: string) => localizePath(href, props.locale);
const { copiedId, liveAnnouncement, handleCopy } = useCopyToClipboard(
  () => labels.value.announced,
);

const statusGlyph = (status: CompareStatus) => STATUS_BADGE[status].glyph;
const statusAria = (status: CompareStatus) => STATUS_BADGE[status].label[props.locale];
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
      <template #visual>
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

    <!-- Verified Benchmark Strip -->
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

    <!-- Responsive Comparison Matrix Table -->
    <section id="comparison-matrix" class="rgh-prim-band is-light">
      <div class="rgh-container">
        <div class="rgh-sub-sec-head js-reveal-up">
          <div class="rgh-mono rgh-prim-eyebrow">{{ copy.matrix.eyebrow }}</div>
          <h2 class="rgh-prim-h2">{{ copy.matrix.title }}</h2>
          <p class="rgh-prim-desc">{{ copy.matrix.description }}</p>
        </div>

        <p class="rgh-mono rgh-cmp-scroll-hint" aria-hidden="true">
          {{ copy.matrix.scrollHint }}
        </p>

        <div
          class="rgh-cmp-table-wrap js-reveal-up"
          role="region"
          :aria-label="copy.matrix.title"
          tabindex="0"
        >
          <table class="rgh-cmp-table">
            <thead>
              <tr>
                <th scope="col" class="rgh-cmp-col-criterion">{{ copy.matrix.criterionColLabel }}</th>
                <th scope="col" class="rgh-cmp-col-rg">{{ copy.matrix.remgraphColLabel }}</th>
                <th scope="col" class="rgh-cmp-col-alt">{{ copy.matrix.alternativeColLabel }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="row in copy.matrix.rows" :key="row.criterion">
                <th scope="row" class="rgh-cmp-criterion-cell">
                  <div class="rgh-cmp-criterion-name">{{ row.criterion }}</div>
                  <div v-if="row.criterionHint" class="rgh-cmp-criterion-hint">
                    {{ row.criterionHint }}
                  </div>
                </th>
                <td class="rgh-cmp-cell-rg">
                  <div class="rgh-cmp-cell-head">
                    <span
                      class="rgh-cmp-badge"
                      :class="`is-${row.remgraph.status}`"
                      role="img"
                      :aria-label="statusAria(row.remgraph.status)"
                    >
                      {{ statusGlyph(row.remgraph.status) }}
                    </span>
                    <strong class="rgh-cmp-cell-summary">{{ row.remgraph.summary }}</strong>
                  </div>
                  <p v-if="row.remgraph.detail" class="rgh-cmp-cell-detail">
                    {{ row.remgraph.detail }}
                  </p>
                </td>
                <td class="rgh-cmp-cell-alt">
                  <div class="rgh-cmp-cell-head">
                    <span
                      class="rgh-cmp-badge"
                      :class="`is-${row.alternative.status}`"
                      role="img"
                      :aria-label="statusAria(row.alternative.status)"
                    >
                      {{ statusGlyph(row.alternative.status) }}
                    </span>
                    <strong class="rgh-cmp-cell-summary">{{ row.alternative.summary }}</strong>
                  </div>
                  <p v-if="row.alternative.detail" class="rgh-cmp-cell-detail">
                    {{ row.alternative.detail }}
                  </p>
                </td>
              </tr>
            </tbody>
          </table>
        </div>

        <p v-if="copy.matrix.footnote" class="rgh-sub-note">
          {{ copy.matrix.footnote }}
        </p>
      </div>
    </section>

    <!-- FeatureSplit Architectural Deep Dives -->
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

    <!-- 3-Step Migration / Adoption Checklist -->
    <section
      id="adoption-steps"
      class="rgh-prim-band"
      :class="`is-${copy.adoption.theme}`"
      :data-nav-theme="copy.adoption.theme === 'dark' ? 'dark' : undefined"
    >
      <div class="rgh-container">
        <div class="rgh-sub-sec-head js-reveal-up">
          <div class="rgh-mono rgh-prim-eyebrow">{{ copy.adoption.eyebrow }}</div>
          <h2 class="rgh-prim-h2">{{ copy.adoption.title }}</h2>
          <p class="rgh-prim-desc">{{ copy.adoption.description }}</p>
        </div>

        <ol class="rgh-cmp-steps js-reveal-up">
          <li
            v-for="step in copy.adoption.steps"
            :key="step.num"
            class="rgh-sub-card rgh-cmp-step-card"
          >
            <div class="rgh-mono rgh-cmp-step-num">{{ step.num }}</div>
            <h3 class="rgh-sub-card-title">{{ step.title }}</h3>
            <p class="rgh-sub-card-desc">{{ step.description }}</p>

            <div class="rgh-sub-code-card rgh-cmp-step-code">
              <div class="rgh-sub-code-head">
                <span class="rgh-sub-code-title">{{ step.codeTitle }}</span>
                <button
                  type="button"
                  class="rgh-sub-copy-btn"
                  :class="{ 'is-copied': copiedId === `${copy.slug}-step-${step.num}` }"
                  :aria-label="`${labels.copy} ${step.codeTitle}`"
                  @click="handleCopy(`${copy.slug}-step-${step.num}`, step.code)"
                >
                  <span>
                    {{ copiedId === `${copy.slug}-step-${step.num}` ? labels.copied : labels.copy }}
                  </span>
                </button>
              </div>
              <pre class="rgh-sub-pre"><code>{{ step.code }}</code></pre>
            </div>
          </li>
        </ol>
      </div>
    </section>

    <!-- Related Comparisons / Pages -->
    <section class="rgh-prim-band is-surface">
      <div class="rgh-container">
        <div class="rgh-sub-sec-head js-reveal-up">
          <div class="rgh-mono rgh-prim-eyebrow">{{ copy.related.eyebrow }}</div>
          <h2 class="rgh-prim-h2">{{ copy.related.title }}</h2>
        </div>

        <div class="rgh-sub-grid cols-3 js-reveal-up">
          <a
            v-for="item in copy.related.items"
            :key="item.href + item.title"
            :href="link(item.href)"
            class="rgh-sub-card rgh-uc-rel-card"
          >
            <div class="rgh-sub-card-tag">{{ item.tag }}</div>
            <h3 class="rgh-sub-card-title">{{ item.title }}</h3>
            <p class="rgh-sub-card-desc">{{ item.desc }}</p>
            <span class="rgh-inline-link rgh-uc-rel-cta">{{ item.cta }}</span>
          </a>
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
