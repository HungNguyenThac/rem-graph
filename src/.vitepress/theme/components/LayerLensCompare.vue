<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useData } from "vitepress";
import {
  BRANCH_IDS,
  LAYER_LENS_BRANCHES,
  LAYER_LENS_COPY,
  LAYER_LENS_TARGET,
  resolveCompareLocale,
  type BranchDisplayMode,
  type BranchId,
  type CompareLocale,
} from "../blueprint/layerLensCompare";
import BlueprintScene from "./BlueprintScene.vue";

const props = withDefaults(
  defineProps<{
    alt: string;
    caption: string;
    summary?: string;
    locale?: CompareLocale;
  }>(),
  {
    summary: "",
  },
);

const { lang } = useData();
const isHydrated = ref(false);
const selectedBranch = ref<BranchId>("a");
const tabRefs = ref<Partial<Record<BranchId, HTMLButtonElement | null>>>({});

const activeLocale = computed<CompareLocale>(() =>
  props.locale ? props.locale : resolveCompareLocale(lang.value),
);
const copy = computed(() => LAYER_LENS_COPY[activeLocale.value]);
const blueprintBranchMode = computed<BranchDisplayMode>(() =>
  isHydrated.value ? selectedBranch.value : "both",
);

const branches = BRANCH_IDS.map((id) => LAYER_LENS_BRANCHES[id]);

function tabId(id: BranchId): string {
  return `rg-lens-tab-${id}`;
}

function panelId(id: BranchId): string {
  return `rg-lens-panel-${id}`;
}

function setTabRef(id: BranchId, el: unknown) {
  tabRefs.value[id] = el instanceof HTMLButtonElement ? el : null;
}

function isTabSelected(id: BranchId): boolean {
  return selectedBranch.value === id;
}

function isPanelHidden(id: BranchId): boolean {
  return isHydrated.value && selectedBranch.value !== id;
}

function selectBranch(id: BranchId, moveFocus = false) {
  selectedBranch.value = id;
  if (moveFocus) {
    tabRefs.value[id]?.focus();
  }
}

function onTabKeydown(event: KeyboardEvent, currentIndex: number) {
  let nextIndex: number | null = null;
  if (event.key === "ArrowRight" || event.key === "ArrowDown") {
    nextIndex = (currentIndex + 1) % BRANCH_IDS.length;
  } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
    nextIndex = (currentIndex - 1 + BRANCH_IDS.length) % BRANCH_IDS.length;
  } else if (event.key === "Home") {
    nextIndex = 0;
  } else if (event.key === "End") {
    nextIndex = BRANCH_IDS.length - 1;
  }

  if (nextIndex !== null) {
    event.preventDefault();
    selectBranch(BRANCH_IDS[nextIndex], true);
  }
}

onMounted(() => {
  isHydrated.value = true;
});
</script>

<template>
  <div
    class="rg-lens-compare"
    :data-locale="activeLocale"
    :data-hydrated="isHydrated ? 'true' : 'false'"
    :data-active-branch="blueprintBranchMode">
    <div class="rg-lens-toolbar">
      <div class="rg-lens-tablist" role="tablist" :aria-label="copy.tablistLabel">
        <button
          v-for="(branch, idx) in branches"
          :id="tabId(branch.id)"
          :key="branch.id"
          :ref="(el) => setTabRef(branch.id, el)"
          type="button"
          role="tab"
          class="rg-lens-tab"
          :data-branch="branch.id"
          :aria-selected="isTabSelected(branch.id) ? 'true' : 'false'"
          :tabindex="isTabSelected(branch.id) ? 0 : -1"
          @click="selectBranch(branch.id, false)"
          @keydown="onTabKeydown($event, idx)">
          <span class="rg-lens-tab-badge" aria-hidden="true">{{ branch.badge }}</span>
          <span class="rg-lens-tab-label">{{ copy.branches[branch.id].tabLabel }}</span>
        </button>
      </div>

      <div class="rg-lens-shared" data-branch="shared">
        <span class="rg-lens-shared-badge">{{ copy.sharedBadge }}</span>
        <span class="rg-lens-shared-meta">
          <span class="rg-lens-shared-key">{{ copy.sharedTargetLabel }}:</span>
          <code>{{ LAYER_LENS_TARGET.symbol }}</code>
          <span class="rg-lens-shared-sep" aria-hidden="true">·</span>
          <code>{{ LAYER_LENS_TARGET.file }}:{{ LAYER_LENS_TARGET.line }}</code>
          <span class="rg-lens-shared-sep" aria-hidden="true">·</span>
          <span>{{ copy.affectedSummary }}</span>
        </span>
      </div>
    </div>

    <BlueprintScene
      scene="layer-lens"
      :active-branch="blueprintBranchMode"
      :alt="alt"
      :caption="caption"
      :summary="summary" />

    <div class="rg-lens-panels">
      <div
        v-for="branch in branches"
        :id="panelId(branch.id)"
        :key="branch.id"
        role="tabpanel"
        class="rg-lens-panel"
        :data-branch="branch.id"
        :aria-labelledby="tabId(branch.id)"
        :hidden="isPanelHidden(branch.id) ? 'until-found' : undefined"
        :tabindex="isPanelHidden(branch.id) ? undefined : 0"
        @beforematch="selectBranch(branch.id, false)">
        <div class="rg-lens-panel-card" :data-branch="branch.id">
          <div class="rg-lens-panel-head">
            <span class="rg-lens-marker" :data-branch="branch.id">
              <span class="rg-lens-marker-code" aria-hidden="true">{{ branch.badge }}</span>
              <span>{{ copy.branches[branch.id].markerLabel }}</span>
            </span>
            <code class="rg-lens-ref">{{ branch.ref }}</code>
          </div>

          <dl class="rg-lens-facts">
            <div class="rg-lens-fact">
              <dt>{{ copy.callerFileLabel }}</dt>
              <dd>
                <code>{{ branch.callerFile }}</code>
              </dd>
            </div>
            <div class="rg-lens-fact">
              <dt>{{ copy.directCallerLabel }}</dt>
              <dd>
                <code>{{ branch.callerSymbol }}:{{ branch.callerLine }}</code>
              </dd>
            </div>
            <div class="rg-lens-fact">
              <dt>{{ copy.relationLabel }}</dt>
              <dd>
                <code>{{ branch.directCall }}</code>
              </dd>
            </div>
            <div class="rg-lens-fact">
              <dt>{{ copy.flowEdgeLabel }}</dt>
              <dd>{{ copy.branches[branch.id].flowNote }}</dd>
            </div>
            <div class="rg-lens-fact rg-lens-fact-cmd">
              <dt>{{ copy.commandLabel }}</dt>
              <dd>
                <code>{{ branch.command }}</code>
              </dd>
            </div>
          </dl>
        </div>
      </div>
    </div>
  </div>
</template>
