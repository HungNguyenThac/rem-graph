<script setup lang="ts">
import { onMounted, useId } from "vue";

export type CompareFlowKind = "compare-grep-lsp";

const props = defineProps<{
  kind: CompareFlowKind;
  ariaLabel: string;
}>();

const emit = defineEmits<{ ready: [] }>();
const uid = useId();
const glowId = `${uid}-glow`;

onMounted(() => emit("ready"));
</script>

<template>
  <!-- 1. REMGRAPH VS GREP/RIPGREP & LSP -->
  <svg
    v-if="props.kind === 'compare-grep-lsp'"
    viewBox="0 0 640 340"
    role="img"
    :aria-label="props.ariaLabel"
    class="rgh-flow-svg"
    fill="none"
  >
    <defs>
      <filter :id="glowId" x="-60%" y="-60%" width="220%" height="220%">
        <feGaussianBlur stdDeviation="2.8" result="blur" />
        <feMerge>
          <feMergeNode in="blur" />
          <feMergeNode in="SourceGraphic" />
        </feMerge>
      </filter>
    </defs>

    <!-- Top lane paths: Blind grep retry loop -->
    <path id="cgl-bad-in" d="M 146 68 L 196 68" class="rg-flow-dash" stroke="#FB7185" stroke-width="1.5" stroke-dasharray="4 6" />
    <path id="cgl-bad-out" d="M 428 68 L 478 68" class="rg-flow-dash" stroke="#FB7185" stroke-width="1.5" stroke-dasharray="4 6" />
    <path id="cgl-bad-loop" d="M 384 116 L 384 134 L 240 134 L 240 116" class="rg-flow-dash" stroke="#FB923C" stroke-width="1.4" stroke-dasharray="4 6" />

    <!-- Divider -->
    <line x1="20" y1="156" x2="294" y2="156" stroke="rgba(255,255,255,0.12)" stroke-width="1" />
    <rect x="298" y="146" width="44" height="20" rx="10" fill="#2B2728" stroke="rgba(255,255,255,0.2)" />
    <text x="320" y="159.5" text-anchor="middle" fill="rgba(255,255,255,0.78)" font-size="9" font-family="DM Mono, monospace">VS</text>
    <line x1="346" y1="156" x2="620" y2="156" stroke="rgba(255,255,255,0.12)" stroke-width="1" />

    <!-- Bottom lane paths: RemGraph 1-shot deterministic graph -->
    <path id="cgl-good-in" d="M 146 232 L 196 232" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.6" stroke-dasharray="4 6" />
    <path id="cgl-good-out" d="M 428 232 L 478 232" class="rg-flow-dash" stroke="#34D399" stroke-width="1.6" stroke-dasharray="4 6" />

    <!-- Top lane blocks -->
    <g class="rg-stage-anim">
      <rect x="14" y="26" width="132" height="84" rx="10" fill="#2E1A20" stroke="rgba(251,113,133,0.52)" />
      <text x="26" y="48" fill="#FB7185" font-size="8.8" font-family="DM Mono, monospace">GREP / LSP</text>
      <text x="26" y="68" fill="#FFFFFF" font-size="11" font-weight="600">Agent Prompt</text>
      <text x="26" y="88" fill="rgba(255,255,255,0.72)" font-size="8.6" font-family="DM Mono, monospace">"strip ANSI color"</text>

      <rect x="196" y="20" width="232" height="96" rx="10" fill="#2B2224" stroke="rgba(251,113,133,0.65)" />
      <text x="210" y="40" fill="#FB7185" font-size="9.2" font-weight="600" font-family="DM Mono, monospace">BLIND MULTI-ROUND SEARCH</text>
      <text x="210" y="60" fill="rgba(255,255,255,0.86)" font-size="9" font-family="DM Mono, monospace">1. rg "ansi" → 400+ noisy hits</text>
      <text x="210" y="78" fill="rgba(255,255,255,0.78)" font-size="9" font-family="DM Mono, monospace">2. open files → guess callers ×5</text>
      <text x="210" y="98" fill="#FB923C" font-size="8.6" font-family="DM Mono, monospace">LSP: cold start · no worktree delta</text>

      <rect x="478" y="26" width="148" height="84" rx="10" fill="#2E1A20" stroke="rgba(251,113,133,0.52)" />
      <text x="490" y="48" fill="#FB7185" font-size="8.8" font-family="DM Mono, monospace">HIGH TOKEN COST</text>
      <text x="490" y="68" fill="#FFFFFF" font-size="11" font-weight="600">Partial Context</text>
      <text x="490" y="88" fill="rgba(255,255,255,0.72)" font-size="8.6" font-family="DM Mono, monospace">missed indirect callers</text>
    </g>

    <!-- Bottom lane blocks -->
    <g class="rg-stage-anim">
      <rect x="14" y="186" width="132" height="92" rx="10" fill="#2B2728" stroke="rgba(255,197,0,0.65)" />
      <text x="26" y="208" fill="#FFC500" font-size="8.8" font-family="DM Mono, monospace">REMGRAPH</text>
      <text x="26" y="228" fill="#FFFFFF" font-size="11" font-weight="600">1-Shot Query</text>
      <text x="26" y="248" fill="rgba(255,255,255,0.75)" font-size="8.6" font-family="DM Mono, monospace">rem_graph_explore</text>
      <text x="26" y="264" fill="#34D399" font-size="8.4" font-family="DM Mono, monospace">CLI / MCP parity</text>

      <rect x="196" y="178" width="232" height="108" rx="11" fill="#231F20" stroke="rgba(245,158,11,0.88)" />
      <circle cx="212" cy="197" r="3.2" fill="#F59E0B" />
      <text x="222" y="201" fill="#F59E0B" font-size="10.2" font-weight="600">Deterministic Graph Engine</text>
      <rect x="210" y="212" width="204" height="24" rx="5" fill="#2B2728" stroke="rgba(255,197,0,0.4)" />
      <text x="312" y="227.5" text-anchor="middle" fill="#FFC500" font-size="8.8" font-family="DM Mono, monospace">Terms Gate (17% → 96%) + FTS5</text>
      <rect x="210" y="242" width="204" height="24" rx="5" fill="#1B2B25" stroke="rgba(52,211,153,0.45)" />
      <text x="312" y="257.5" text-anchor="middle" fill="#34D399" font-size="8.8" font-family="DM Mono, monospace">MVCC Call Graph · 3.0 MiB Layer-Lens</text>
      <text x="312" y="279" text-anchor="middle" fill="rgba(255,255,255,0.7)" font-size="8.2" font-family="DM Mono, monospace">9 ms p50 · 0 LLM calls · 100% local</text>

      <rect x="478" y="186" width="148" height="92" rx="10" fill="#1B2B25" stroke="rgba(52,211,153,0.72)" />
      <text x="490" y="208" fill="#34D399" font-size="8.8" font-family="DM Mono, monospace">VERIFIED RESULT</text>
      <text x="490" y="228" fill="#FFFFFF" font-size="11" font-weight="600">Exact Trail</text>
      <text x="490" y="248" fill="rgba(255,255,255,0.82)" font-size="8.6" font-family="DM Mono, monospace">strip_ansi:485</text>
      <text x="490" y="264" fill="#34D399" font-size="8.4" font-family="DM Mono, monospace">callers + impact (1-shot)</text>
    </g>

    <!-- Port & junction pulse rings -->
    <circle class="rg-pulse-node" cx="146" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="196" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="428" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="478" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="384" cy="116" r="3.2" fill="#231F20" stroke="#FB923C" stroke-width="1.4" />
    <circle class="rg-pulse-node" cx="240" cy="116" r="3.2" fill="#231F20" stroke="#FB923C" stroke-width="1.4" />

    <circle class="rg-pulse-node" cx="146" cy="232" r="3.5" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="196" cy="232" r="3.5" fill="#231F20" stroke="#F59E0B" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="428" cy="232" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="478" cy="232" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />

    <text x="320" y="318" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9.2" font-family="DM Mono, monospace">
      MULTI-ROUND TEXT RETRIES VS 1-SHOT DETERMINISTIC GRAPH · 9 MS P50 · 0 LLM
    </text>

    <!-- Animated light packets strictly on line paths (auto-hide on block entry) -->
    <circle class="rg-packet" opacity="0" data-path="cgl-bad-in" data-dur="1.5" data-delay="0" r="3.4" fill="#FB7185" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="cgl-bad-loop" data-dur="1.7" data-delay="0.3" r="3.4" fill="#FB923C" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="cgl-bad-out" data-dur="1.5" data-delay="0.85" r="3.4" fill="#FB7185" :filter="`url(#${glowId})`" />

    <circle class="rg-packet" opacity="0" data-path="cgl-good-in" data-dur="1.15" data-delay="0.1" r="3.8" fill="#FFC500" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="cgl-good-out" data-dur="1.15" data-delay="0.55" r="3.8" fill="#34D399" :filter="`url(#${glowId})`" />
  </svg>
</template>
