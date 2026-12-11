<script setup lang="ts">
import { onMounted, useId } from "vue";

export type CompareFlowKind =
  | "compare-grep-lsp"
  | "compare-vector-rag"
  | "compare-cloud-indexers"
  | "compare-scip";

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

    <path id="cgl-bad-in" d="M 146 68 L 196 68" class="rg-flow-dash" stroke="#FB7185" stroke-width="1.5" stroke-dasharray="4 6" />
    <path id="cgl-bad-out" d="M 428 68 L 478 68" class="rg-flow-dash" stroke="#FB7185" stroke-width="1.5" stroke-dasharray="4 6" />
    <path id="cgl-bad-loop" d="M 384 116 L 384 134 L 240 134 L 240 116" class="rg-flow-dash" stroke="#FB923C" stroke-width="1.4" stroke-dasharray="4 6" />

    <line x1="20" y1="156" x2="294" y2="156" stroke="rgba(255,255,255,0.12)" stroke-width="1" />
    <rect x="298" y="146" width="44" height="20" rx="10" fill="#2B2728" stroke="rgba(255,255,255,0.2)" />
    <text x="320" y="159.5" text-anchor="middle" fill="rgba(255,255,255,0.78)" font-size="9" font-family="DM Mono, monospace">VS</text>
    <line x1="346" y1="156" x2="620" y2="156" stroke="rgba(255,255,255,0.12)" stroke-width="1" />

    <path id="cgl-good-in" d="M 146 232 L 196 232" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.6" stroke-dasharray="4 6" />
    <path id="cgl-good-out" d="M 428 232 L 478 232" class="rg-flow-dash" stroke="#34D399" stroke-width="1.6" stroke-dasharray="4 6" />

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

    <circle class="rg-packet" opacity="0" data-path="cgl-bad-in" data-dur="1.5" data-delay="0" r="3.4" fill="#FB7185" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="cgl-bad-loop" data-dur="1.7" data-delay="0.3" r="3.4" fill="#FB923C" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="cgl-bad-out" data-dur="1.5" data-delay="0.85" r="3.4" fill="#FB7185" :filter="`url(#${glowId})`" />

    <circle class="rg-packet" opacity="0" data-path="cgl-good-in" data-dur="1.15" data-delay="0.1" r="3.8" fill="#FFC500" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="cgl-good-out" data-dur="1.15" data-delay="0.55" r="3.8" fill="#34D399" :filter="`url(#${glowId})`" />
  </svg>

  <!-- 2. REMGRAPH VS VECTOR-ONLY CODE RAG -->
  <svg
    v-else-if="props.kind === 'compare-vector-rag'"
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

    <path id="cvr-bad-in" d="M 146 68 L 196 68" class="rg-flow-dash" stroke="#FB7185" stroke-width="1.5" stroke-dasharray="4 6" />
    <path id="cvr-bad-out" d="M 428 68 L 478 68" class="rg-flow-dash" stroke="#FB7185" stroke-width="1.5" stroke-dasharray="4 6" />

    <line x1="20" y1="156" x2="294" y2="156" stroke="rgba(255,255,255,0.12)" stroke-width="1" />
    <rect x="298" y="146" width="44" height="20" rx="10" fill="#2B2728" stroke="rgba(255,255,255,0.2)" />
    <text x="320" y="159.5" text-anchor="middle" fill="rgba(255,255,255,0.78)" font-size="9" font-family="DM Mono, monospace">VS</text>
    <line x1="346" y1="156" x2="620" y2="156" stroke="rgba(255,255,255,0.12)" stroke-width="1" />

    <path id="cvr-good-in" d="M 146 232 L 196 232" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.6" stroke-dasharray="4 6" />
    <path id="cvr-good-out" d="M 428 232 L 478 232" class="rg-flow-dash" stroke="#34D399" stroke-width="1.6" stroke-dasharray="4 6" />

    <g class="rg-stage-anim">
      <rect x="14" y="24" width="132" height="88" rx="10" fill="#2E1A20" stroke="rgba(251,113,133,0.52)" />
      <text x="26" y="46" fill="#FB7185" font-size="8.8" font-family="DM Mono, monospace">VECTOR-ONLY RAG</text>
      <text x="26" y="66" fill="#FFFFFF" font-size="11" font-weight="600">Fixed Chunks</text>
      <text x="26" y="86" fill="rgba(255,255,255,0.72)" font-size="8.5" font-family="DM Mono, monospace">cut mid-function</text>
      <text x="26" y="101" fill="#FB923C" font-size="8.3" font-family="DM Mono, monospace">external embed API</text>

      <rect x="196" y="20" width="232" height="96" rx="10" fill="#2B2224" stroke="rgba(251,113,133,0.65)" />
      <text x="210" y="40" fill="#FB7185" font-size="9.2" font-weight="600" font-family="DM Mono, monospace">COSINE TOP-K SIMILARITY</text>
      <text x="210" y="60" fill="rgba(255,255,255,0.86)" font-size="9" font-family="DM Mono, monospace">No call edges · no import graph</text>
      <text x="210" y="78" fill="rgba(255,255,255,0.78)" font-size="9" font-family="DM Mono, monospace">Similar-looking stubs rank high</text>
      <text x="210" y="98" fill="#FB923C" font-size="8.6" font-family="DM Mono, monospace">Re-embeds entire branch on switch</text>

      <rect x="478" y="24" width="148" height="88" rx="10" fill="#2E1A20" stroke="rgba(251,113,133,0.52)" />
      <text x="490" y="46" fill="#FB7185" font-size="8.8" font-family="DM Mono, monospace">UNVERIFIED GUESS</text>
      <text x="490" y="66" fill="#FFFFFF" font-size="11" font-weight="600">Blind Blast Radius</text>
      <text x="490" y="86" fill="rgba(255,255,255,0.72)" font-size="8.5" font-family="DM Mono, monospace">misses indirect callers</text>
      <text x="490" y="101" fill="rgba(255,255,255,0.68)" font-size="8.3" font-family="DM Mono, monospace">hallucinated edges</text>
    </g>

    <g class="rg-stage-anim">
      <rect x="14" y="186" width="132" height="92" rx="10" fill="#2B2728" stroke="rgba(255,197,0,0.65)" />
      <text x="26" y="208" fill="#FFC500" font-size="8.8" font-family="DM Mono, monospace">REMGRAPH</text>
      <text x="26" y="228" fill="#FFFFFF" font-size="11" font-weight="600">Hybrid Entry</text>
      <text x="26" y="248" fill="rgba(255,255,255,0.75)" font-size="8.5" font-family="DM Mono, monospace">Terms + FTS5</text>
      <text x="26" y="264" fill="#34D399" font-size="8.4" font-family="DM Mono, monospace">32 MB offline vec</text>

      <rect x="196" y="178" width="232" height="108" rx="11" fill="#231F20" stroke="rgba(245,158,11,0.88)" />
      <circle cx="212" cy="197" r="3.2" fill="#F59E0B" />
      <text x="222" y="201" fill="#F59E0B" font-size="10.2" font-weight="600">Deterministic GraphRAG</text>
      <rect x="210" y="212" width="204" height="24" rx="5" fill="#2B2728" stroke="rgba(255,197,0,0.4)" />
      <text x="312" y="227.5" text-anchor="middle" fill="#FFC500" font-size="8.8" font-family="DM Mono, monospace">Terms Gate (17%→96%) + potion-16M</text>
      <rect x="210" y="242" width="204" height="24" rx="5" fill="#1B2B25" stroke="rgba(52,211,153,0.45)" />
      <text x="312" y="257.5" text-anchor="middle" fill="#34D399" font-size="8.8" font-family="DM Mono, monospace">Expand exact AST Call / Import Edges</text>
      <text x="312" y="279" text-anchor="middle" fill="rgba(255,255,255,0.7)" font-size="8.2" font-family="DM Mono, monospace">9 ms p50 · 0 LLM · 3.0 MiB worktree</text>

      <rect x="478" y="186" width="148" height="92" rx="10" fill="#1B2B25" stroke="rgba(52,211,153,0.72)" />
      <text x="490" y="208" fill="#34D399" font-size="8.8" font-family="DM Mono, monospace">VERIFIED GRAPH</text>
      <text x="490" y="228" fill="#FFFFFF" font-size="11" font-weight="600">Exact Call Chain</text>
      <text x="490" y="248" fill="rgba(255,255,255,0.82)" font-size="8.5" font-family="DM Mono, monospace">verbatim spans</text>
      <text x="490" y="264" fill="#34D399" font-size="8.4" font-family="DM Mono, monospace">100% reproducible</text>
    </g>

    <circle class="rg-pulse-node" cx="146" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="196" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="428" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="478" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />

    <circle class="rg-pulse-node" cx="146" cy="232" r="3.5" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="196" cy="232" r="3.5" fill="#231F20" stroke="#F59E0B" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="428" cy="232" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="478" cy="232" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />

    <text x="320" y="318" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9.2" font-family="DM Mono, monospace">
      PROBABILISTIC CHUNKS VS DETERMINISTIC GRAPHRAG · 32 MB OFFLINE · 9 MS P50
    </text>

    <circle class="rg-packet" opacity="0" data-path="cvr-bad-in" data-dur="1.6" data-delay="0" r="3.4" fill="#FB7185" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="cvr-bad-out" data-dur="1.6" data-delay="0.65" r="3.4" fill="#FB7185" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="cvr-good-in" data-dur="1.15" data-delay="0.1" r="3.8" fill="#FFC500" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="cvr-good-out" data-dur="1.15" data-delay="0.55" r="3.8" fill="#34D399" :filter="`url(#${glowId})`" />
  </svg>

  <!-- 3. REMGRAPH VS CLOUD CODE INDEXERS -->
  <svg
    v-else-if="props.kind === 'compare-cloud-indexers'"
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

    <path id="cci-bad-in" d="M 146 68 L 196 68" class="rg-flow-dash" stroke="#FB7185" stroke-width="1.5" stroke-dasharray="4 6" />
    <path id="cci-bad-out" d="M 428 68 L 478 68" class="rg-flow-dash" stroke="#FB7185" stroke-width="1.5" stroke-dasharray="4 6" />

    <line x1="20" y1="156" x2="294" y2="156" stroke="rgba(255,255,255,0.12)" stroke-width="1" />
    <rect x="298" y="146" width="44" height="20" rx="10" fill="#2B2728" stroke="rgba(255,255,255,0.2)" />
    <text x="320" y="159.5" text-anchor="middle" fill="rgba(255,255,255,0.78)" font-size="9" font-family="DM Mono, monospace">VS</text>
    <line x1="346" y1="156" x2="620" y2="156" stroke="rgba(255,255,255,0.12)" stroke-width="1" />

    <path id="cci-good-in" d="M 146 232 L 196 232" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.6" stroke-dasharray="4 6" />
    <path id="cci-good-out" d="M 428 232 L 478 232" class="rg-flow-dash" stroke="#34D399" stroke-width="1.6" stroke-dasharray="4 6" />

    <g class="rg-stage-anim">
      <rect x="14" y="24" width="132" height="88" rx="10" fill="#2E1A20" stroke="rgba(251,113,133,0.52)" />
      <text x="26" y="46" fill="#FB7185" font-size="8.8" font-family="DM Mono, monospace">CLOUD INDEXER</text>
      <text x="26" y="66" fill="#FFFFFF" font-size="11" font-weight="600">Source Upload</text>
      <text x="26" y="86" fill="rgba(255,255,255,0.72)" font-size="8.5" font-family="DM Mono, monospace">egress + API keys</text>
      <text x="26" y="101" fill="#FB923C" font-size="8.3" font-family="DM Mono, monospace">per-seat billing</text>

      <rect x="196" y="20" width="232" height="96" rx="10" fill="#2B2224" stroke="rgba(251,113,133,0.65)" />
      <text x="210" y="40" fill="#FB7185" font-size="9.2" font-weight="600" font-family="DM Mono, monospace">REMOTE MULTI-TENANT QUEUE</text>
      <text x="210" y="60" fill="rgba(255,255,255,0.86)" font-size="9" font-family="DM Mono, monospace">Sync lag on uncommitted edits</text>
      <text x="210" y="78" fill="rgba(255,255,255,0.78)" font-size="9" font-family="DM Mono, monospace">Blocked in air-gapped networks</text>
      <text x="210" y="98" fill="#FB923C" font-size="8.6" font-family="DM Mono, monospace">Network RTT on every agent query</text>

      <rect x="478" y="24" width="148" height="88" rx="10" fill="#2E1A20" stroke="rgba(251,113,133,0.52)" />
      <text x="490" y="46" fill="#FB7185" font-size="8.8" font-family="DM Mono, monospace">COMPLIANCE RISK</text>
      <text x="490" y="66" fill="#FFFFFF" font-size="11" font-weight="600">Stale Remote State</text>
      <text x="490" y="86" fill="rgba(255,255,255,0.72)" font-size="8.5" font-family="DM Mono, monospace">misses dirty worktree</text>
      <text x="490" y="101" fill="rgba(255,255,255,0.68)" font-size="8.3" font-family="DM Mono, monospace">vendor lock-in</text>
    </g>

    <g class="rg-stage-anim">
      <rect x="14" y="186" width="132" height="92" rx="10" fill="#2B2728" stroke="rgba(255,197,0,0.65)" />
      <text x="26" y="208" fill="#FFC500" font-size="8.8" font-family="DM Mono, monospace">LOCAL MACHINE</text>
      <text x="26" y="228" fill="#FFFFFF" font-size="11" font-weight="600">Zero Egress</text>
      <text x="26" y="248" fill="rgba(255,255,255,0.75)" font-size="8.5" font-family="DM Mono, monospace">127.0.0.1 / stdio</text>
      <text x="26" y="264" fill="#34D399" font-size="8.4" font-family="DM Mono, monospace">MIT · no account</text>

      <rect x="196" y="178" width="232" height="108" rx="11" fill="#231F20" stroke="rgba(245,158,11,0.88)" />
      <circle cx="212" cy="197" r="3.2" fill="#F59E0B" />
      <text x="222" y="201" fill="#F59E0B" font-size="10.2" font-weight="600">Air-Gapped RemGraph Daemon</text>
      <rect x="210" y="212" width="204" height="24" rx="5" fill="#2B2728" stroke="rgba(255,197,0,0.4)" />
      <text x="312" y="227.5" text-anchor="middle" fill="#FFC500" font-size="8.8" font-family="DM Mono, monospace">SQLite/FTS5 + 70–525 MiB RAM</text>
      <rect x="210" y="242" width="204" height="24" rx="5" fill="#1B2B25" stroke="rgba(52,211,153,0.45)" />
      <text x="312" y="257.5" text-anchor="middle" fill="#34D399" font-size="8.8" font-family="DM Mono, monospace">Live Layer-Lens (8.1 s / 3.0 MiB)</text>
      <text x="312" y="279" text-anchor="middle" fill="rgba(255,255,255,0.7)" font-size="8.2" font-family="DM Mono, monospace">0 cloud upload · 0 telemetry · 0 LLM</text>

      <rect x="478" y="186" width="148" height="92" rx="10" fill="#1B2B25" stroke="rgba(52,211,153,0.72)" />
      <text x="490" y="208" fill="#34D399" font-size="8.8" font-family="DM Mono, monospace">ON-DEVICE ANSWER</text>
      <text x="490" y="228" fill="#FFFFFF" font-size="11" font-weight="600">9 ms p50 Local</text>
      <text x="490" y="248" fill="rgba(255,255,255,0.82)" font-size="8.5" font-family="DM Mono, monospace">matches dirty edits</text>
      <text x="490" y="264" fill="#34D399" font-size="8.4" font-family="DM Mono, monospace">works on flights/VPN</text>
    </g>

    <circle class="rg-pulse-node" cx="146" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="196" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="428" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="478" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />

    <circle class="rg-pulse-node" cx="146" cy="232" r="3.5" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="196" cy="232" r="3.5" fill="#231F20" stroke="#F59E0B" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="428" cy="232" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="478" cy="232" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />

    <text x="320" y="318" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9.2" font-family="DM Mono, monospace">
      REMOTE CLOUD SYNC LAG VS 100% AIR-GAPPED LOCAL GRAPH · ZERO EGRESS
    </text>

    <circle class="rg-packet" opacity="0" data-path="cci-bad-in" data-dur="1.75" data-delay="0" r="3.4" fill="#FB7185" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="cci-bad-out" data-dur="1.75" data-delay="0.7" r="3.4" fill="#FB7185" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="cci-good-in" data-dur="1.15" data-delay="0.1" r="3.8" fill="#FFC500" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="cci-good-out" data-dur="1.15" data-delay="0.55" r="3.8" fill="#34D399" :filter="`url(#${glowId})`" />
  </svg>

  <!-- 4. REMGRAPH VS SOURCEGRAPH / SCIP -->
  <svg
    v-else-if="props.kind === 'compare-scip'"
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

    <path id="csc-bad-in" d="M 146 68 L 196 68" class="rg-flow-dash" stroke="#FB7185" stroke-width="1.5" stroke-dasharray="4 6" />
    <path id="csc-bad-out" d="M 428 68 L 478 68" class="rg-flow-dash" stroke="#FB7185" stroke-width="1.5" stroke-dasharray="4 6" />

    <line x1="20" y1="156" x2="294" y2="156" stroke="rgba(255,255,255,0.12)" stroke-width="1" />
    <rect x="298" y="146" width="44" height="20" rx="10" fill="#2B2728" stroke="rgba(255,255,255,0.2)" />
    <text x="320" y="159.5" text-anchor="middle" fill="rgba(255,255,255,0.78)" font-size="9" font-family="DM Mono, monospace">VS</text>
    <line x1="346" y1="156" x2="620" y2="156" stroke="rgba(255,255,255,0.12)" stroke-width="1" />

    <path id="csc-good-in" d="M 146 232 L 196 232" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.6" stroke-dasharray="4 6" />
    <path id="csc-good-out" d="M 428 232 L 478 232" class="rg-flow-dash" stroke="#34D399" stroke-width="1.6" stroke-dasharray="4 6" />

    <g class="rg-stage-anim">
      <rect x="14" y="24" width="132" height="88" rx="10" fill="#2E1A20" stroke="rgba(251,113,133,0.52)" />
      <text x="26" y="46" fill="#FB7185" font-size="8.8" font-family="DM Mono, monospace">SOURCEGRAPH / SCIP</text>
      <text x="26" y="66" fill="#FFFFFF" font-size="11" font-weight="600">CI Build Pipeline</text>
      <text x="26" y="86" fill="rgba(255,255,255,0.72)" font-size="8.5" font-family="DM Mono, monospace">scip-ts / scip-go</text>
      <text x="26" y="101" fill="#FB923C" font-size="8.3" font-family="DM Mono, monospace">per-language SDK</text>

      <rect x="196" y="20" width="232" height="96" rx="10" fill="#2B2224" stroke="rgba(251,113,133,0.65)" />
      <text x="210" y="40" fill="#FB7185" font-size="9.2" font-weight="600" font-family="DM Mono, monospace">BATCH .SCIP SNAPSHOT SERVER</text>
      <text x="210" y="60" fill="rgba(255,255,255,0.86)" font-size="9" font-family="DM Mono, monospace">Requires full compile + upload</text>
      <text x="210" y="78" fill="rgba(255,255,255,0.78)" font-size="9" font-family="DM Mono, monospace">Hosted server stack to operate</text>
      <text x="210" y="98" fill="#FB923C" font-size="8.6" font-family="DM Mono, monospace">Lags behind local dirty edits</text>

      <rect x="478" y="24" width="148" height="88" rx="10" fill="#2E1A20" stroke="rgba(251,113,133,0.52)" />
      <text x="490" y="46" fill="#FB7185" font-size="8.8" font-family="DM Mono, monospace">HEAVY OPS</text>
      <text x="490" y="66" fill="#FFFFFF" font-size="11" font-weight="600">Commit Snapshot</text>
      <text x="490" y="86" fill="rgba(255,255,255,0.72)" font-size="8.5" font-family="DM Mono, monospace">no Terms / Flows gate</text>
      <text x="490" y="101" fill="rgba(255,255,255,0.68)" font-size="8.3" font-family="DM Mono, monospace">no local worktree lens</text>
    </g>

    <g class="rg-stage-anim">
      <rect x="14" y="186" width="132" height="92" rx="10" fill="#2B2728" stroke="rgba(255,197,0,0.65)" />
      <text x="26" y="208" fill="#FFC500" font-size="8.8" font-family="DM Mono, monospace">REMGRAPH</text>
      <text x="26" y="228" fill="#FFFFFF" font-size="11" font-weight="600">Zero-Build Parse</text>
      <text x="26" y="248" fill="rgba(255,255,255,0.75)" font-size="8.5" font-family="DM Mono, monospace">38 tree-sitter</text>
      <text x="26" y="264" fill="#34D399" font-size="8.4" font-family="DM Mono, monospace">single Rust binary</text>

      <rect x="196" y="178" width="232" height="108" rx="11" fill="#231F20" stroke="rgba(245,158,11,0.88)" />
      <circle cx="212" cy="197" r="3.2" fill="#F59E0B" />
      <text x="222" y="201" fill="#F59E0B" font-size="10.2" font-weight="600">Live Local Graph + Layer-Lens</text>
      <rect x="210" y="212" width="204" height="24" rx="5" fill="#2B2728" stroke="rgba(255,197,0,0.4)" />
      <text x="312" y="227.5" text-anchor="middle" fill="#FFC500" font-size="8.8" font-family="DM Mono, monospace">rem-graph sync · dirty-edit aware</text>
      <rect x="210" y="242" width="204" height="24" rx="5" fill="#1B2B25" stroke="rgba(52,211,153,0.45)" />
      <text x="312" y="257.5" text-anchor="middle" fill="#34D399" font-size="8.8" font-family="DM Mono, monospace">Terms (17%→96%) + Flows + MCP</text>
      <text x="312" y="279" text-anchor="middle" fill="rgba(255,255,255,0.7)" font-size="8.2" font-family="DM Mono, monospace">8.1 s / 3.0 MiB delta · 9 ms p50</text>

      <rect x="478" y="186" width="148" height="92" rx="10" fill="#1B2B25" stroke="rgba(52,211,153,0.72)" />
      <text x="490" y="208" fill="#34D399" font-size="8.8" font-family="DM Mono, monospace">INSTANT WORKTREE</text>
      <text x="490" y="228" fill="#FFFFFF" font-size="11" font-weight="600">Live Agent Graph</text>
      <text x="490" y="248" fill="rgba(255,255,255,0.82)" font-size="8.5" font-family="DM Mono, monospace">no CI dump wait</text>
      <text x="490" y="264" fill="#34D399" font-size="8.4" font-family="DM Mono, monospace">70–525 MiB RAM</text>
    </g>

    <circle class="rg-pulse-node" cx="146" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="196" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="428" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="478" cy="68" r="3.4" fill="#231F20" stroke="#FB7185" stroke-width="1.5" />

    <circle class="rg-pulse-node" cx="146" cy="232" r="3.5" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="196" cy="232" r="3.5" fill="#231F20" stroke="#F59E0B" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="428" cy="232" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />
    <circle class="rg-pulse-node" cx="478" cy="232" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />

    <text x="320" y="318" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9.2" font-family="DM Mono, monospace">
      CI .SCIP BATCH DUMPS VS ZERO-BUILD LIVE LOCAL GRAPH · 8.1 S / 3.0 MIB
    </text>

    <circle class="rg-packet" opacity="0" data-path="csc-bad-in" data-dur="1.7" data-delay="0" r="3.4" fill="#FB7185" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="csc-bad-out" data-dur="1.7" data-delay="0.65" r="3.4" fill="#FB7185" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="csc-good-in" data-dur="1.15" data-delay="0.1" r="3.8" fill="#FFC500" :filter="`url(#${glowId})`" />
    <circle class="rg-packet" opacity="0" data-path="csc-good-out" data-dur="1.15" data-delay="0.55" r="3.8" fill="#34D399" :filter="`url(#${glowId})`" />
  </svg>
</template>
