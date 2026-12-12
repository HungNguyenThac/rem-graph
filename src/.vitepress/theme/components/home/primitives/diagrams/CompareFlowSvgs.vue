<script setup lang="ts">
import { computed, onMounted, useId } from "vue";

export type CompareFlowKind =
  | "compare-grep-lsp"
  | "compare-vector-rag"
  | "compare-cloud-indexers"
  | "compare-scip";

interface CompareFlowSpec {
  idPrefix: string;
  badDur: string;
  badOutDelay: string;
  hasBadLoop?: boolean;
  badLeft: { tag: string; title: string; line1: string; line2?: string };
  badCenter: { title: string; line1: string; line2: string; line3: string };
  badRight: { tag: string; title: string; line1: string; line2?: string };
  goodLeft: { tag: string; title: string; line1: string; line2: string };
  goodCenter: { title: string; pill1: string; pill2: string; foot: string };
  goodRight: { tag: string; title: string; line1: string; line2: string };
  footer: string;
}

const COMPARE_SPECS: Record<CompareFlowKind, CompareFlowSpec> = {
  "compare-grep-lsp": {
    idPrefix: "cgl",
    badDur: "1.5",
    badOutDelay: "0.85",
    hasBadLoop: true,
    badLeft: { tag: "GREP / LSP", title: "Agent Prompt", line1: '"strip ANSI color"' },
    badCenter: {
      title: "BLIND MULTI-ROUND SEARCH",
      line1: '1. rg "ansi" → 400+ noisy hits',
      line2: "2. open files → guess callers ×5",
      line3: "LSP: cold start · no worktree delta",
    },
    badRight: {
      tag: "HIGH TOKEN COST",
      title: "Partial Context",
      line1: "missed indirect callers",
    },
    goodLeft: {
      tag: "REMGRAPH",
      title: "1-Shot Query",
      line1: "rem_graph_explore",
      line2: "CLI / MCP parity",
    },
    goodCenter: {
      title: "Deterministic Graph Engine",
      pill1: "Terms Gate (17% → 96%) + FTS5",
      pill2: "MVCC Call Graph · 3.0 MiB Layer-Lens",
      foot: "9 ms p50 · 0 LLM calls · 100% local",
    },
    goodRight: {
      tag: "VERIFIED RESULT",
      title: "Exact Trail",
      line1: "strip_ansi:485",
      line2: "callers + impact (1-shot)",
    },
    footer: "MULTI-ROUND TEXT RETRIES VS 1-SHOT DETERMINISTIC GRAPH · 9 MS P50 · 0 LLM",
  },
  "compare-vector-rag": {
    idPrefix: "cvr",
    badDur: "1.6",
    badOutDelay: "0.65",
    badLeft: {
      tag: "VECTOR-ONLY RAG",
      title: "Fixed Chunks",
      line1: "cut mid-function",
      line2: "external embed API",
    },
    badCenter: {
      title: "COSINE TOP-K SIMILARITY",
      line1: "No call edges · no import graph",
      line2: "Similar-looking stubs rank high",
      line3: "Re-embeds entire branch on switch",
    },
    badRight: {
      tag: "UNVERIFIED GUESS",
      title: "Blind Blast Radius",
      line1: "misses indirect callers",
      line2: "hallucinated edges",
    },
    goodLeft: {
      tag: "REMGRAPH",
      title: "Hybrid Entry",
      line1: "Terms + FTS5",
      line2: "32 MB offline vec",
    },
    goodCenter: {
      title: "Deterministic GraphRAG",
      pill1: "Terms Gate (17%→96%) + potion-16M",
      pill2: "Expand exact AST Call / Import Edges",
      foot: "9 ms p50 · 0 LLM · 3.0 MiB worktree",
    },
    goodRight: {
      tag: "VERIFIED GRAPH",
      title: "Exact Call Chain",
      line1: "verbatim spans",
      line2: "100% reproducible",
    },
    footer: "PROBABILISTIC CHUNKS VS DETERMINISTIC GRAPHRAG · 32 MB OFFLINE · 9 MS P50",
  },
  "compare-cloud-indexers": {
    idPrefix: "cci",
    badDur: "1.75",
    badOutDelay: "0.7",
    badLeft: {
      tag: "CLOUD INDEXER",
      title: "Source Upload",
      line1: "egress + API keys",
      line2: "per-seat billing",
    },
    badCenter: {
      title: "REMOTE MULTI-TENANT QUEUE",
      line1: "Sync lag on uncommitted edits",
      line2: "Blocked in air-gapped networks",
      line3: "Network RTT on every agent query",
    },
    badRight: {
      tag: "COMPLIANCE RISK",
      title: "Stale Remote State",
      line1: "misses dirty worktree",
      line2: "vendor lock-in",
    },
    goodLeft: {
      tag: "LOCAL MACHINE",
      title: "Zero Egress",
      line1: "127.0.0.1 / stdio",
      line2: "MIT · no account",
    },
    goodCenter: {
      title: "Air-Gapped RemGraph Daemon",
      pill1: "SQLite/FTS5 + 70–525 MiB RAM",
      pill2: "Live Layer-Lens (8.1 s / 3.0 MiB)",
      foot: "0 cloud upload · 0 telemetry · 0 LLM",
    },
    goodRight: {
      tag: "ON-DEVICE ANSWER",
      title: "9 ms p50 Local",
      line1: "matches dirty edits",
      line2: "works on flights/VPN",
    },
    footer: "REMOTE CLOUD SYNC LAG VS 100% AIR-GAPPED LOCAL GRAPH · ZERO EGRESS",
  },
  "compare-scip": {
    idPrefix: "csc",
    badDur: "1.7",
    badOutDelay: "0.65",
    badLeft: {
      tag: "SOURCEGRAPH / SCIP",
      title: "CI Build Pipeline",
      line1: "scip-ts / scip-go",
      line2: "per-language SDK",
    },
    badCenter: {
      title: "BATCH .SCIP SNAPSHOT SERVER",
      line1: "Requires full compile + upload",
      line2: "Hosted server stack to operate",
      line3: "Lags behind local dirty edits",
    },
    badRight: {
      tag: "HEAVY OPS",
      title: "Commit Snapshot",
      line1: "no Terms / Flows gate",
      line2: "no local worktree lens",
    },
    goodLeft: {
      tag: "REMGRAPH",
      title: "Zero-Build Parse",
      line1: "38 tree-sitter",
      line2: "single Rust binary",
    },
    goodCenter: {
      title: "Live Local Graph + Layer-Lens",
      pill1: "rem-graph sync · dirty-edit aware",
      pill2: "Terms (17%→96%) + Flows + MCP",
      foot: "8.1 s / 3.0 MiB delta · 9 ms p50",
    },
    goodRight: {
      tag: "INSTANT WORKTREE",
      title: "Live Agent Graph",
      line1: "no CI dump wait",
      line2: "70–525 MiB RAM",
    },
    footer: "CI .SCIP BATCH DUMPS VS ZERO-BUILD LIVE LOCAL GRAPH · 8.1 S / 3.0 MIB",
  },
};

const props = defineProps<{
  kind: CompareFlowKind;
  ariaLabel: string;
}>();

const emit = defineEmits<{ ready: [] }>();
const uid = useId();
const glowId = `${uid}-glow`;
const spec = computed(() => COMPARE_SPECS[props.kind]);
const p = computed(() => spec.value.idPrefix);

onMounted(() => emit("ready"));
</script>

<template>
  <svg
    viewBox="0 0 640 340"
    role="img"
    :aria-label="props.ariaLabel"
    class="rgh-flow-svg"
    fill="none">
    <defs>
      <filter :id="glowId" x="-60%" y="-60%" width="220%" height="220%">
        <feGaussianBlur stdDeviation="2.8" result="blur" />
        <feMerge>
          <feMergeNode in="blur" />
          <feMergeNode in="SourceGraphic" />
        </feMerge>
      </filter>
    </defs>

    <path
      :id="`${p}-bad-in`"
      d="M 146 68 L 196 68"
      class="rg-flow-dash"
      stroke="#FB7185"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      :id="`${p}-bad-out`"
      d="M 428 68 L 478 68"
      class="rg-flow-dash"
      stroke="#FB7185"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      v-if="spec.hasBadLoop"
      :id="`${p}-bad-loop`"
      d="M 384 116 L 384 134 L 240 134 L 240 116"
      class="rg-flow-dash"
      stroke="#FB923C"
      stroke-width="1.4"
      stroke-dasharray="4 6" />

    <line x1="20" y1="156" x2="294" y2="156" stroke="rgba(255,255,255,0.12)" stroke-width="1" />
    <rect
      x="298"
      y="146"
      width="44"
      height="20"
      rx="10"
      fill="#2B2728"
      stroke="rgba(255,255,255,0.2)" />
    <text
      x="320"
      y="159.5"
      text-anchor="middle"
      fill="rgba(255,255,255,0.78)"
      font-size="9"
      font-family="DM Mono, monospace">
      VS
    </text>
    <line x1="346" y1="156" x2="620" y2="156" stroke="rgba(255,255,255,0.12)" stroke-width="1" />

    <path
      :id="`${p}-good-in`"
      d="M 146 232 L 196 232"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.6"
      stroke-dasharray="4 6" />
    <path
      :id="`${p}-good-out`"
      d="M 428 232 L 478 232"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.6"
      stroke-dasharray="4 6" />

    <g class="rg-stage-anim">
      <rect
        x="14"
        y="24"
        width="132"
        height="88"
        rx="10"
        fill="#2E1A20"
        stroke="rgba(251,113,133,0.52)" />
      <text x="26" y="46" fill="#FB7185" font-size="8.8" font-family="DM Mono, monospace">
        {{ spec.badLeft.tag }}
      </text>
      <text x="26" y="66" fill="#FFFFFF" font-size="11" font-weight="600">
        {{ spec.badLeft.title }}
      </text>
      <text
        x="26"
        y="86"
        fill="rgba(255,255,255,0.72)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        {{ spec.badLeft.line1 }}
      </text>
      <text
        v-if="spec.badLeft.line2"
        x="26"
        y="101"
        fill="#FB923C"
        font-size="8.3"
        font-family="DM Mono, monospace">
        {{ spec.badLeft.line2 }}
      </text>

      <rect
        x="196"
        y="20"
        width="232"
        height="96"
        rx="10"
        fill="#2B2224"
        stroke="rgba(251,113,133,0.65)" />
      <text
        x="210"
        y="40"
        fill="#FB7185"
        font-size="9.2"
        font-weight="600"
        font-family="DM Mono, monospace">
        {{ spec.badCenter.title }}
      </text>
      <text
        x="210"
        y="60"
        fill="rgba(255,255,255,0.86)"
        font-size="9"
        font-family="DM Mono, monospace">
        {{ spec.badCenter.line1 }}
      </text>
      <text
        x="210"
        y="78"
        fill="rgba(255,255,255,0.78)"
        font-size="9"
        font-family="DM Mono, monospace">
        {{ spec.badCenter.line2 }}
      </text>
      <text x="210" y="98" fill="#FB923C" font-size="8.6" font-family="DM Mono, monospace">
        {{ spec.badCenter.line3 }}
      </text>

      <rect
        x="478"
        y="24"
        width="148"
        height="88"
        rx="10"
        fill="#2E1A20"
        stroke="rgba(251,113,133,0.52)" />
      <text x="490" y="46" fill="#FB7185" font-size="8.8" font-family="DM Mono, monospace">
        {{ spec.badRight.tag }}
      </text>
      <text x="490" y="66" fill="#FFFFFF" font-size="11" font-weight="600">
        {{ spec.badRight.title }}
      </text>
      <text
        x="490"
        y="86"
        fill="rgba(255,255,255,0.72)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        {{ spec.badRight.line1 }}
      </text>
      <text
        v-if="spec.badRight.line2"
        x="490"
        y="101"
        fill="rgba(255,255,255,0.68)"
        font-size="8.3"
        font-family="DM Mono, monospace">
        {{ spec.badRight.line2 }}
      </text>
    </g>

    <g class="rg-stage-anim">
      <rect
        x="14"
        y="186"
        width="132"
        height="92"
        rx="10"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.65)" />
      <text x="26" y="208" fill="#FFC500" font-size="8.8" font-family="DM Mono, monospace">
        {{ spec.goodLeft.tag }}
      </text>
      <text x="26" y="228" fill="#FFFFFF" font-size="11" font-weight="600">
        {{ spec.goodLeft.title }}
      </text>
      <text
        x="26"
        y="248"
        fill="rgba(255,255,255,0.75)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        {{ spec.goodLeft.line1 }}
      </text>
      <text x="26" y="264" fill="#34D399" font-size="8.4" font-family="DM Mono, monospace">
        {{ spec.goodLeft.line2 }}
      </text>

      <rect
        x="196"
        y="178"
        width="232"
        height="108"
        rx="11"
        fill="#231F20"
        stroke="rgba(245,158,11,0.88)" />
      <circle cx="212" cy="197" r="3.2" fill="#F59E0B" />
      <text x="222" y="201" fill="#F59E0B" font-size="10.2" font-weight="600">
        {{ spec.goodCenter.title }}
      </text>
      <rect
        x="210"
        y="212"
        width="204"
        height="24"
        rx="5"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.4)" />
      <text
        x="312"
        y="227.5"
        text-anchor="middle"
        fill="#FFC500"
        font-size="8.8"
        font-family="DM Mono, monospace">
        {{ spec.goodCenter.pill1 }}
      </text>
      <rect
        x="210"
        y="242"
        width="204"
        height="24"
        rx="5"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.45)" />
      <text
        x="312"
        y="257.5"
        text-anchor="middle"
        fill="#34D399"
        font-size="8.8"
        font-family="DM Mono, monospace">
        {{ spec.goodCenter.pill2 }}
      </text>
      <text
        x="312"
        y="279"
        text-anchor="middle"
        fill="rgba(255,255,255,0.7)"
        font-size="8.2"
        font-family="DM Mono, monospace">
        {{ spec.goodCenter.foot }}
      </text>

      <rect
        x="478"
        y="186"
        width="148"
        height="92"
        rx="10"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.72)" />
      <text x="490" y="208" fill="#34D399" font-size="8.8" font-family="DM Mono, monospace">
        {{ spec.goodRight.tag }}
      </text>
      <text x="490" y="228" fill="#FFFFFF" font-size="11" font-weight="600">
        {{ spec.goodRight.title }}
      </text>
      <text
        x="490"
        y="248"
        fill="rgba(255,255,255,0.82)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        {{ spec.goodRight.line1 }}
      </text>
      <text x="490" y="264" fill="#34D399" font-size="8.4" font-family="DM Mono, monospace">
        {{ spec.goodRight.line2 }}
      </text>
    </g>

    <circle
      class="rg-pulse-node"
      cx="146"
      cy="68"
      r="3.4"
      fill="#231F20"
      stroke="#FB7185"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="196"
      cy="68"
      r="3.4"
      fill="#231F20"
      stroke="#FB7185"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="428"
      cy="68"
      r="3.4"
      fill="#231F20"
      stroke="#FB7185"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="478"
      cy="68"
      r="3.4"
      fill="#231F20"
      stroke="#FB7185"
      stroke-width="1.5" />
    <template v-if="spec.hasBadLoop">
      <circle
        class="rg-pulse-node"
        cx="384"
        cy="116"
        r="3.2"
        fill="#231F20"
        stroke="#FB923C"
        stroke-width="1.4" />
      <circle
        class="rg-pulse-node"
        cx="240"
        cy="116"
        r="3.2"
        fill="#231F20"
        stroke="#FB923C"
        stroke-width="1.4" />
    </template>

    <circle
      class="rg-pulse-node"
      cx="146"
      cy="232"
      r="3.5"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="196"
      cy="232"
      r="3.5"
      fill="#231F20"
      stroke="#F59E0B"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="428"
      cy="232"
      r="3.5"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="478"
      cy="232"
      r="3.5"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.5" />

    <text
      x="320"
      y="318"
      text-anchor="middle"
      fill="rgba(255,255,255,0.58)"
      font-size="9.2"
      font-family="DM Mono, monospace">
      {{ spec.footer }}
    </text>

    <circle
      class="rg-packet"
      opacity="0"
      :data-path="`${p}-bad-in`"
      :data-dur="spec.badDur"
      data-delay="0"
      r="3.4"
      fill="#FB7185"
      :filter="`url(#${glowId})`" />
    <circle
      v-if="spec.hasBadLoop"
      class="rg-packet"
      opacity="0"
      :data-path="`${p}-bad-loop`"
      data-dur="1.7"
      data-delay="0.3"
      r="3.4"
      fill="#FB923C"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      :data-path="`${p}-bad-out`"
      :data-dur="spec.badDur"
      :data-delay="spec.badOutDelay"
      r="3.4"
      fill="#FB7185"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      :data-path="`${p}-good-in`"
      data-dur="1.15"
      data-delay="0.1"
      r="3.8"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      :data-path="`${p}-good-out`"
      data-dur="1.15"
      data-delay="0.55"
      r="3.8"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
  </svg>
</template>
