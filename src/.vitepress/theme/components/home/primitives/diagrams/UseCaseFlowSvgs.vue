<script setup lang="ts">
import { onMounted, useId } from "vue";

export type UseCaseFlowKind =
  | "graphrag-pipeline"
  | "ai-memory-repo"
  | "agentic-mcp-worktrees"
  | "knowledge-graph-extract";

const props = defineProps<{
  kind: UseCaseFlowKind;
  ariaLabel: string;
}>();

const emit = defineEmits<{ ready: [] }>();
const uid = useId();
const glowId = `${uid}-glow`;

onMounted(() => emit("ready"));
</script>

<template>
  <!-- 1. GRAPHRAG PIPELINE: Query -> Terms Gate + 32 MB Static Vec -> Call-Graph Expansion -> Verbatim Context -->
  <svg
    v-if="props.kind === 'graphrag-pipeline'"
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

    <!-- Exterior lines only: block-edge to block-edge & fork/merge junctions -->
    <path
      id="gr-in-1"
      d="M 118 148 L 146 148 L 146 98 L 178 98"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="gr-in-2"
      d="M 118 148 L 146 148 L 146 198 L 178 198"
      class="rg-flow-dash"
      stroke="#FB923C"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="gr-mid-1"
      d="M 310 98 L 338 98 L 338 148 L 366 148"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="gr-mid-2"
      d="M 310 198 L 338 198 L 338 148 L 366 148"
      class="rg-flow-dash"
      stroke="#FB923C"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="gr-out"
      d="M 488 148 L 516 148"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.6"
      stroke-dasharray="4 6" />
    <path
      id="gr-ret"
      d="M 572 90 L 572 24 L 66 24 L 66 106"
      class="rg-flow-dash"
      stroke="rgba(255,197,0,0.42)"
      stroke-width="1.2"
      stroke-dasharray="4 6" />

    <!-- Query Box -->
    <g class="rg-stage-anim">
      <rect
        x="14"
        y="106"
        width="104"
        height="84"
        rx="10"
        fill="#2B2728"
        stroke="rgba(255,255,255,0.16)" />
      <text
        x="66"
        y="132"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9"
        font-family="DM Mono, monospace">
        1 ROUND-TRIP
      </text>
      <text x="66" y="151" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">
        explore
      </text>
      <text
        x="66"
        y="170"
        text-anchor="middle"
        fill="rgba(255,255,255,0.68)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        natural query
      </text>
    </g>

    <!-- Dual Recall Stage (Terms Gate + 32 MB Static Embeddings) -->
    <g class="rg-stage-anim">
      <rect
        x="178"
        y="58"
        width="132"
        height="80"
        rx="10"
        fill="#2B2523"
        stroke="rgba(255,197,0,0.75)" />
      <text
        x="244"
        y="82"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9.5"
        font-family="DM Mono, monospace">
        TERMS GATE
      </text>
      <text x="244" y="101" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">
        terms.json
      </text>
      <text
        x="244"
        y="120"
        text-anchor="middle"
        fill="#34D399"
        font-size="9"
        font-family="DM Mono, monospace">
        17% → 96% hit
      </text>

      <rect
        x="178"
        y="158"
        width="132"
        height="80"
        rx="10"
        fill="#2B2728"
        stroke="rgba(251,146,60,0.65)" />
      <text
        x="244"
        y="182"
        text-anchor="middle"
        fill="#FB923C"
        font-size="9.5"
        font-family="DM Mono, monospace">
        HYBRID RECALL
      </text>
      <text x="244" y="201" text-anchor="middle" fill="#FFFFFF" font-size="11" font-weight="600">
        FTS5 + 32 MB Vec
      </text>
      <text
        x="244"
        y="220"
        text-anchor="middle"
        fill="rgba(255,255,255,0.7)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        potion-code-16M-v2
      </text>
    </g>

    <!-- Deterministic Graph Traversal -->
    <g class="rg-stage-anim">
      <rect
        x="366"
        y="76"
        width="122"
        height="144"
        rx="11"
        fill="#231F20"
        stroke="rgba(245,158,11,0.85)" />
      <text
        x="427"
        y="102"
        text-anchor="middle"
        fill="#F59E0B"
        font-size="9"
        font-family="DM Mono, monospace">
        CALL GRAPH
      </text>
      <text x="427" y="123" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">
        Deterministic
      </text>
      <text x="427" y="140" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">
        Expansion
      </text>
      <rect
        x="378"
        y="154"
        width="98"
        height="24"
        rx="5"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.45)" />
      <text
        x="427"
        y="170"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9.5"
        font-family="DM Mono, monospace">
        9 ms p50
      </text>
      <text
        x="427"
        y="196"
        text-anchor="middle"
        fill="rgba(255,255,255,0.7)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        0 LLM calls
      </text>
      <text
        x="427"
        y="210"
        text-anchor="middle"
        fill="#34D399"
        font-size="8.8"
        font-family="DM Mono, monospace">
        callers + callees
      </text>
    </g>

    <!-- Output Verbatim Context -->
    <g class="rg-stage-anim">
      <rect
        x="516"
        y="90"
        width="112"
        height="116"
        rx="10"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.7)" />
      <text
        x="572"
        y="116"
        text-anchor="middle"
        fill="#34D399"
        font-size="9.5"
        font-family="DM Mono, monospace">
        EXACT CONTEXT
      </text>
      <text x="572" y="138" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">
        Verbatim Code
      </text>
      <text
        x="572"
        y="158"
        text-anchor="middle"
        fill="rgba(255,255,255,0.76)"
        font-size="9"
        font-family="DM Mono, monospace">
        + 3-hop edges
      </text>
      <text
        x="572"
        y="176"
        text-anchor="middle"
        fill="rgba(255,255,255,0.72)"
        font-size="9"
        font-family="DM Mono, monospace">
        live disk lines
      </text>
      <text
        x="572"
        y="194"
        text-anchor="middle"
        fill="#FFC500"
        font-size="8.5"
        font-family="DM Mono, monospace">
        no hallucinated chunks
      </text>
    </g>

    <!-- Port & junction rings at every entry, exit, fork & merge -->
    <circle
      class="rg-pulse-node"
      cx="118"
      cy="148"
      r="3.5"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="146"
      cy="148"
      r="3.8"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.6" />
    <circle
      class="rg-pulse-node"
      cx="178"
      cy="98"
      r="3.5"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="178"
      cy="198"
      r="3.5"
      fill="#231F20"
      stroke="#FB923C"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="310"
      cy="98"
      r="3.5"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="310"
      cy="198"
      r="3.5"
      fill="#231F20"
      stroke="#FB923C"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="338"
      cy="148"
      r="3.8"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.6" />
    <circle
      class="rg-pulse-node"
      cx="366"
      cy="148"
      r="3.5"
      fill="#231F20"
      stroke="#F59E0B"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="488"
      cy="148"
      r="3.5"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="516"
      cy="148"
      r="3.5"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="572"
      cy="90"
      r="3.3"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.4" />
    <circle
      class="rg-pulse-node"
      cx="66"
      cy="106"
      r="3.3"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.4" />

    <text
      x="320"
      y="312"
      text-anchor="middle"
      fill="rgba(255,255,255,0.58)"
      font-size="9.5"
      font-family="DM Mono, monospace">
      DETERMINISTIC CODE GRAPHRAG · 9 ms P50 · 0 LLM CALLS · 100% ON-DEVICE
    </text>

    <circle
      class="rg-packet"
      opacity="0"
      data-path="gr-in-1"
      data-dur="1.4"
      data-delay="0"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="gr-in-2"
      data-dur="1.5"
      data-delay="0.25"
      r="3.5"
      fill="#FB923C"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="gr-mid-1"
      data-dur="1.4"
      data-delay="0.55"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="gr-mid-2"
      data-dur="1.5"
      data-delay="0.8"
      r="3.5"
      fill="#FB923C"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="gr-out"
      data-dur="1.0"
      data-delay="1.05"
      r="3.8"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="gr-ret"
      data-dur="3.6"
      data-delay="1.4"
      r="3.4"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
  </svg>

  <!-- 2. AI MEMORY REPO: Git-committed terms.json & flows/*.json -> Local MVCC Index -> Explore / CI Check / MCP -->
  <svg
    v-else-if="props.kind === 'ai-memory-repo'"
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

    <!-- Zero-egress local enclave frame -->
    <rect
      x="8"
      y="14"
      width="624"
      height="284"
      rx="14"
      fill="rgba(52,211,153,0.03)"
      stroke="rgba(52,211,153,0.38)"
      stroke-dasharray="5 5" />
    <text x="24" y="34" fill="#34D399" font-size="9.2" font-family="DM Mono, monospace">
      LOCAL DEVELOPER MACHINE · ZERO EGRESS · 100% ON-DEVICE
    </text>

    <!-- Exterior paths strictly between block edges & junction vertices -->
    <path
      id="am-in-1"
      d="M 164 108 L 194 108 L 194 156 L 222 156"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="am-in-2"
      d="M 164 206 L 194 206 L 194 156 L 222 156"
      class="rg-flow-dash"
      stroke="#F472B6"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="am-out-1"
      d="M 382 156 L 414 156 L 414 86 L 448 86"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="am-out-2"
      d="M 382 156 L 448 156"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.6"
      stroke-dasharray="4 6" />
    <path
      id="am-out-3"
      d="M 382 156 L 414 156 L 414 228 L 448 228"
      class="rg-flow-dash"
      stroke="#60A5FA"
      stroke-width="1.5"
      stroke-dasharray="4 6" />

    <!-- Repo Memory Files (Git-tracked) -->
    <g class="rg-stage-anim">
      <rect
        x="22"
        y="66"
        width="142"
        height="84"
        rx="10"
        fill="#2B2523"
        stroke="rgba(255,197,0,0.7)" />
      <text x="34" y="88" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">
        GIT REPO MEMORY
      </text>
      <text x="34" y="108" fill="#FFFFFF" font-size="11.5" font-weight="600">terms.json</text>
      <text
        x="34"
        y="126"
        fill="rgba(255,255,255,0.72)"
        font-size="9"
        font-family="DM Mono, monospace">
        phrase → symbol
      </text>
      <text x="34" y="140" fill="#34D399" font-size="8.8" font-family="DM Mono, monospace">
        17% → 96% explore
      </text>

      <rect
        x="22"
        y="164"
        width="142"
        height="84"
        rx="10"
        fill="#2D1F2A"
        stroke="rgba(244,114,182,0.7)" />
      <text x="34" y="186" fill="#F472B6" font-size="9" font-family="DM Mono, monospace">
        ARCHITECTURE SPEC
      </text>
      <text x="34" y="206" fill="#FFFFFF" font-size="11.5" font-weight="600">flows/*.json</text>
      <text
        x="34"
        y="224"
        fill="rgba(255,255,255,0.72)"
        font-size="9"
        font-family="DM Mono, monospace">
        [entry]→[logic]→[db]
      </text>
      <text x="34" y="238" fill="#F472B6" font-size="8.8" font-family="DM Mono, monospace">
        live drift guard
      </text>
    </g>

    <!-- Center Local SQLite/FTS5 Verifier -->
    <g class="rg-stage-anim">
      <rect
        x="222"
        y="86"
        width="160"
        height="140"
        rx="12"
        fill="#231F20"
        stroke="rgba(245,158,11,0.85)" />
      <circle cx="240" cy="108" r="3.5" fill="#F59E0B" />
      <text x="251" y="112" fill="#F59E0B" font-size="11" font-weight="600">RemGraph Engine</text>
      <rect
        x="236"
        y="124"
        width="132"
        height="36"
        rx="6"
        fill="#2B2728"
        stroke="rgba(255,255,255,0.12)" />
      <text
        x="302"
        y="140"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9"
        font-family="DM Mono, monospace">
        MVCC SQLITE/FTS5
      </text>
      <text
        x="302"
        y="154"
        text-anchor="middle"
        fill="rgba(255,255,255,0.75)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        .rem-graph/rem-graph.db
      </text>
      <rect
        x="236"
        y="168"
        width="132"
        height="44"
        rx="6"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.45)" />
      <text
        x="302"
        y="186"
        text-anchor="middle"
        fill="#34D399"
        font-size="9"
        font-family="DM Mono, monospace">
        DETERMINISTIC CHECK
      </text>
      <text
        x="302"
        y="202"
        text-anchor="middle"
        fill="rgba(255,255,255,0.78)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        PR reviewable · 0 cloud
      </text>
    </g>

    <!-- Right Consumers -->
    <g class="rg-stage-anim">
      <rect
        x="448"
        y="56"
        width="168"
        height="60"
        rx="9"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.55)" />
      <text x="462" y="79" fill="#FFC500" font-size="9.5" font-family="DM Mono, monospace">
        EXPLORE &amp; NODE
      </text>
      <text x="462" y="99" fill="#FFFFFF" font-size="11" font-weight="600">
        96% declared hit rate
      </text>

      <rect
        x="448"
        y="126"
        width="168"
        height="60"
        rx="9"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.65)" />
      <text x="462" y="149" fill="#34D399" font-size="9.5" font-family="DM Mono, monospace">
        CI DRIFT GATE
      </text>
      <text x="462" y="169" fill="#FFFFFF" font-size="11" font-weight="600">
        terms + flows check
      </text>

      <rect
        x="448"
        y="198"
        width="168"
        height="60"
        rx="9"
        fill="#2B2728"
        stroke="rgba(96,165,250,0.55)" />
      <text x="462" y="221" fill="#60A5FA" font-size="9.5" font-family="DM Mono, monospace">
        SHARED BY 15+ AGENTS
      </text>
      <text x="462" y="241" fill="#FFFFFF" font-size="11" font-weight="600">
        No prompt re-explaining
      </text>
    </g>

    <!-- Port & junction rings -->
    <circle
      class="rg-pulse-node"
      cx="164"
      cy="108"
      r="3.5"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="164"
      cy="206"
      r="3.5"
      fill="#231F20"
      stroke="#F472B6"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="194"
      cy="156"
      r="3.8"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.6" />
    <circle
      class="rg-pulse-node"
      cx="222"
      cy="156"
      r="3.5"
      fill="#231F20"
      stroke="#F59E0B"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="382"
      cy="156"
      r="3.5"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="414"
      cy="156"
      r="3.8"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.6" />
    <circle
      class="rg-pulse-node"
      cx="448"
      cy="86"
      r="3.5"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="448"
      cy="156"
      r="3.5"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="448"
      cy="228"
      r="3.5"
      fill="#231F20"
      stroke="#60A5FA"
      stroke-width="1.5" />

    <text
      x="320"
      y="322"
      text-anchor="middle"
      fill="rgba(255,255,255,0.58)"
      font-size="9.5"
      font-family="DM Mono, monospace">
      VERSIONED IN GIT · VERIFIED ON EVERY COMMIT · ZERO EXTERNAL MEMORY CLOUD
    </text>

    <circle
      class="rg-packet"
      opacity="0"
      data-path="am-in-1"
      data-dur="1.4"
      data-delay="0"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="am-in-2"
      data-dur="1.4"
      data-delay="0.35"
      r="3.6"
      fill="#F472B6"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="am-out-1"
      data-dur="1.4"
      data-delay="0.65"
      r="3.5"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="am-out-2"
      data-dur="1.1"
      data-delay="0.95"
      r="3.6"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="am-out-3"
      data-dur="1.4"
      data-delay="1.25"
      r="3.5"
      fill="#60A5FA"
      :filter="`url(#${glowId})`" />
  </svg>

  <!-- 3. AGENTIC MCP + PARALLEL WORKTREES -->
  <svg
    v-else-if="props.kind === 'agentic-mcp-worktrees'"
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

    <!-- Exterior lines only between blocks & junctions -->
    <path
      id="ag-in-1"
      d="M 142 74 L 172 74 L 172 152 L 200 152"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.4"
      stroke-dasharray="4 6" />
    <path
      id="ag-in-2"
      d="M 142 152 L 200 152"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.6"
      stroke-dasharray="4 6" />
    <path
      id="ag-in-3"
      d="M 142 230 L 172 230 L 172 152 L 200 152"
      class="rg-flow-dash"
      stroke="#F472B6"
      stroke-width="1.4"
      stroke-dasharray="4 6" />

    <path
      id="ag-out-1"
      d="M 412 152 L 444 152 L 444 86 L 478 86"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="ag-out-2"
      d="M 412 152 L 444 152 L 444 156 L 478 156"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.6"
      stroke-dasharray="4 6" />
    <path
      id="ag-out-3"
      d="M 412 152 L 444 152 L 444 226 L 478 226"
      class="rg-flow-dash"
      stroke="#F472B6"
      stroke-width="1.5"
      stroke-dasharray="4 6" />

    <!-- Left: 15+ Coding Agents -->
    <g class="rg-stage-anim">
      <rect
        x="14"
        y="46"
        width="128"
        height="56"
        rx="9"
        fill="#2B2728"
        stroke="rgba(52,211,153,0.55)" />
      <text x="78" y="70" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">
        Claude Code
      </text>
      <text
        x="78"
        y="88"
        text-anchor="middle"
        fill="#34D399"
        font-size="9"
        font-family="DM Mono, monospace">
        MCP stdio
      </text>

      <rect
        x="14"
        y="124"
        width="128"
        height="56"
        rx="9"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.6)" />
      <text x="78" y="148" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">
        Cursor / Zed
      </text>
      <text
        x="78"
        y="166"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9"
        font-family="DM Mono, monospace">
        stdio / HTTP
      </text>

      <rect
        x="14"
        y="202"
        width="128"
        height="56"
        rx="9"
        fill="#2B2728"
        stroke="rgba(244,114,182,0.55)" />
      <text x="78" y="226" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">
        Codex / OpenCode
      </text>
      <text
        x="78"
        y="244"
        text-anchor="middle"
        fill="#F472B6"
        font-size="9"
        font-family="DM Mono, monospace">
        15+ agents total
      </text>
    </g>

    <!-- Center: MCP Tool Surface -->
    <g class="rg-stage-anim">
      <rect
        x="200"
        y="46"
        width="212"
        height="214"
        rx="12"
        fill="#231F20"
        stroke="rgba(245,158,11,0.85)" />
      <circle cx="218" cy="68" r="3.5" fill="#F59E0B" />
      <text x="229" y="72" fill="#F59E0B" font-size="11.5" font-weight="600">
        RemGraph MCP Server
      </text>

      <rect
        x="216"
        y="86"
        width="180"
        height="28"
        rx="6"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.35)" />
      <text x="228" y="104" fill="#FFC500" font-size="9.5" font-family="DM Mono, monospace">
        rem_graph_explore
      </text>

      <rect
        x="216"
        y="120"
        width="180"
        height="28"
        rx="6"
        fill="#2B2728"
        stroke="rgba(52,211,153,0.35)" />
      <text x="228" y="138" fill="#34D399" font-size="9.5" font-family="DM Mono, monospace">
        rem_graph_node
      </text>

      <rect
        x="216"
        y="154"
        width="180"
        height="28"
        rx="6"
        fill="#2B2728"
        stroke="rgba(244,114,182,0.35)" />
      <text x="228" y="172" fill="#F472B6" font-size="9.5" font-family="DM Mono, monospace">
        rem_graph_flow
      </text>

      <rect
        x="216"
        y="188"
        width="180"
        height="28"
        rx="6"
        fill="#2B2728"
        stroke="rgba(96,165,250,0.35)" />
      <text x="228" y="206" fill="#60A5FA" font-size="9.5" font-family="DM Mono, monospace">
        rem_graph_callers
      </text>

      <text
        x="306"
        y="242"
        text-anchor="middle"
        fill="rgba(255,255,255,0.68)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        read-only hints · shared daemon
      </text>
    </g>

    <!-- Right: Layer-Lens Parallel Worktrees -->
    <g class="rg-stage-anim">
      <rect
        x="478"
        y="56"
        width="148"
        height="60"
        rx="9"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.6)" />
      <text x="492" y="79" fill="#34D399" font-size="9.5" font-family="DM Mono, monospace">
        ROOT · main
      </text>
      <text x="492" y="99" fill="#FFFFFF" font-size="11" font-weight="600">Shared SQLite DB</text>

      <rect
        x="478"
        y="126"
        width="148"
        height="60"
        rx="9"
        fill="#2B2523"
        stroke="rgba(255,197,0,0.7)" />
      <text x="492" y="149" fill="#FFC500" font-size="9.5" font-family="DM Mono, monospace">
        WORKTREE A
      </text>
      <text x="492" y="169" fill="#FFFFFF" font-size="11" font-weight="600">
        +3.0 MiB · isolated
      </text>

      <rect
        x="478"
        y="196"
        width="148"
        height="60"
        rx="9"
        fill="#2D1F2A"
        stroke="rgba(244,114,182,0.65)" />
      <text x="492" y="219" fill="#F472B6" font-size="9.5" font-family="DM Mono, monospace">
        WORKTREE B
      </text>
      <text x="492" y="239" fill="#FFFFFF" font-size="11" font-weight="600">
        0 branch cross-talk
      </text>
    </g>

    <!-- Port & junction rings -->
    <circle
      class="rg-pulse-node"
      cx="142"
      cy="74"
      r="3.4"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="142"
      cy="152"
      r="3.4"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="142"
      cy="230"
      r="3.4"
      fill="#231F20"
      stroke="#F472B6"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="172"
      cy="152"
      r="3.8"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.6" />
    <circle
      class="rg-pulse-node"
      cx="200"
      cy="152"
      r="3.5"
      fill="#231F20"
      stroke="#F59E0B"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="412"
      cy="152"
      r="3.5"
      fill="#231F20"
      stroke="#F59E0B"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="444"
      cy="152"
      r="3.8"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.6" />
    <circle
      class="rg-pulse-node"
      cx="478"
      cy="86"
      r="3.4"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="478"
      cy="156"
      r="3.4"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="478"
      cy="226"
      r="3.4"
      fill="#231F20"
      stroke="#F472B6"
      stroke-width="1.5" />

    <text
      x="320"
      y="314"
      text-anchor="middle"
      fill="rgba(255,255,255,0.58)"
      font-size="9.5"
      font-family="DM Mono, monospace">
      ONE MCP SERVER · LAYER-LENS PARALLEL WORKTREES · 9 ms P50 DETERMINISTIC TOOLS
    </text>

    <circle
      class="rg-packet"
      opacity="0"
      data-path="ag-in-1"
      data-dur="1.4"
      data-delay="0"
      r="3.5"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ag-in-2"
      data-dur="1.1"
      data-delay="0.3"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ag-in-3"
      data-dur="1.4"
      data-delay="0.6"
      r="3.5"
      fill="#F472B6"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ag-out-1"
      data-dur="1.4"
      data-delay="0.5"
      r="3.5"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ag-out-2"
      data-dur="1.1"
      data-delay="0.8"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ag-out-3"
      data-dur="1.4"
      data-delay="1.1"
      r="3.5"
      fill="#F472B6"
      :filter="`url(#${glowId})`" />
  </svg>

  <!-- 4. KNOWLEDGE GRAPH EXTRACT -->
  <svg
    v-else-if="props.kind === 'knowledge-graph-extract'"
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

    <!-- Exterior lines strictly between block edges & fork/merge vertices -->
    <path
      id="kg-in-1"
      d="M 150 104 L 182 104 L 182 152 L 210 152"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="kg-in-2"
      d="M 150 204 L 182 204 L 182 152 L 210 152"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.5"
      stroke-dasharray="4 6" />

    <path
      id="kg-out-1"
      d="M 420 152 L 450 152 L 450 82 L 480 82"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="kg-out-2"
      d="M 420 152 L 480 152"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.6"
      stroke-dasharray="4 6" />
    <path
      id="kg-out-3"
      d="M 420 152 L 450 152 L 450 224 L 480 224"
      class="rg-flow-dash"
      stroke="#FB923C"
      stroke-width="1.5"
      stroke-dasharray="4 6" />

    <!-- Left: 38 Extractors + Godot -->
    <g class="rg-stage-anim">
      <rect
        x="14"
        y="56"
        width="136"
        height="96"
        rx="10"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.62)" />
      <text x="26" y="79" fill="#FFC500" font-size="9.2" font-family="DM Mono, monospace">
        38 EXTRACTORS
      </text>
      <text x="26" y="99" fill="#FFFFFF" font-size="11.5" font-weight="600">Tree-sitter AST</text>
      <text
        x="26"
        y="117"
        fill="rgba(255,255,255,0.72)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        TS · Rust · Py · Go
      </text>
      <text
        x="26"
        y="133"
        fill="rgba(255,255,255,0.72)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        Java · C# · Vue · C++
      </text>

      <rect
        x="14"
        y="164"
        width="136"
        height="80"
        rx="10"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.62)" />
      <text x="26" y="187" fill="#34D399" font-size="9.2" font-family="DM Mono, monospace">
        GODOT STATIC
      </text>
      <text x="26" y="207" fill="#FFFFFF" font-size="11" font-weight="600">project.godot</text>
      <text
        x="26"
        y="225"
        fill="rgba(255,255,255,0.74)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        .tscn · .tres · .gd
      </text>
    </g>

    <!-- Center: MVCC SQLite/FTS5 Knowledge Graph -->
    <g class="rg-stage-anim">
      <rect
        x="210"
        y="42"
        width="210"
        height="220"
        rx="12"
        fill="#231F20"
        stroke="rgba(245,158,11,0.86)" />
      <circle cx="228" cy="64" r="3.5" fill="#F59E0B" />
      <text x="239" y="68" fill="#F59E0B" font-size="11" font-weight="600">MVCC SQLite/FTS5</text>

      <rect
        x="224"
        y="82"
        width="86"
        height="32"
        rx="6"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.4)" />
      <text
        x="267"
        y="102"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9.2"
        font-family="DM Mono, monospace">
        SYMBOLS
      </text>

      <rect
        x="320"
        y="82"
        width="86"
        height="32"
        rx="6"
        fill="#2B2728"
        stroke="rgba(52,211,153,0.4)" />
      <text
        x="363"
        y="102"
        text-anchor="middle"
        fill="#34D399"
        font-size="9.2"
        font-family="DM Mono, monospace">
        CALLS
      </text>

      <rect
        x="224"
        y="122"
        width="86"
        height="32"
        rx="6"
        fill="#2B2728"
        stroke="rgba(251,146,60,0.4)" />
      <text
        x="267"
        y="142"
        text-anchor="middle"
        fill="#FB923C"
        font-size="9.2"
        font-family="DM Mono, monospace">
        IMPORTS
      </text>

      <rect
        x="320"
        y="122"
        width="86"
        height="32"
        rx="6"
        fill="#2B2728"
        stroke="rgba(244,114,182,0.4)" />
      <text
        x="363"
        y="142"
        text-anchor="middle"
        fill="#F472B6"
        font-size="9.2"
        font-family="DM Mono, monospace">
        INHERITS
      </text>

      <rect
        x="224"
        y="162"
        width="86"
        height="32"
        rx="6"
        fill="#2B2728"
        stroke="rgba(96,165,250,0.4)" />
      <text
        x="267"
        y="182"
        text-anchor="middle"
        fill="#60A5FA"
        font-size="9.2"
        font-family="DM Mono, monospace">
        TYPES
      </text>

      <rect
        x="320"
        y="162"
        width="86"
        height="32"
        rx="6"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.45)" />
      <text
        x="363"
        y="182"
        text-anchor="middle"
        fill="#34D399"
        font-size="9.2"
        font-family="DM Mono, monospace">
        RESOURCES
      </text>

      <rect
        x="224"
        y="206"
        width="182"
        height="40"
        rx="6"
        fill="#2B2523"
        stroke="rgba(255,255,255,0.12)" />
      <text
        x="315"
        y="223"
        text-anchor="middle"
        fill="#FFFFFF"
        font-size="9.2"
        font-family="DM Mono, monospace">
        Schema v13 · l_* layers
      </text>
      <text
        x="315"
        y="238"
        text-anchor="middle"
        fill="rgba(255,255,255,0.68)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        byte-stable · 0 LLM
      </text>
    </g>

    <!-- Right: Consumers -->
    <g class="rg-stage-anim">
      <rect
        x="480"
        y="52"
        width="146"
        height="60"
        rx="9"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.55)" />
      <text x="494" y="75" fill="#FFC500" font-size="9.2" font-family="DM Mono, monospace">
        CALLERS &amp; IMPACT
      </text>
      <text x="494" y="95" fill="#FFFFFF" font-size="11" font-weight="600">9 ms p50 queries</text>

      <rect
        x="480"
        y="122"
        width="146"
        height="60"
        rx="9"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.65)" />
      <text x="494" y="145" fill="#34D399" font-size="9.2" font-family="DM Mono, monospace">
        AUDIT &amp; GODOT
      </text>
      <text x="494" y="165" fill="#FFFFFF" font-size="11" font-weight="600">
        Orphans &amp; cycles
      </text>

      <rect
        x="480"
        y="194"
        width="146"
        height="60"
        rx="9"
        fill="#2B2728"
        stroke="rgba(251,146,60,0.58)" />
      <text x="494" y="217" fill="#FB923C" font-size="9.2" font-family="DM Mono, monospace">
        VIEWER &amp; MCP
      </text>
      <text x="494" y="237" fill="#FFFFFF" font-size="11" font-weight="600">
        Maps &amp; 15+ agents
      </text>
    </g>

    <!-- Port & junction rings -->
    <circle
      class="rg-pulse-node"
      cx="150"
      cy="104"
      r="3.5"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="150"
      cy="204"
      r="3.5"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="182"
      cy="152"
      r="3.8"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.6" />
    <circle
      class="rg-pulse-node"
      cx="210"
      cy="152"
      r="3.5"
      fill="#231F20"
      stroke="#F59E0B"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="420"
      cy="152"
      r="3.5"
      fill="#231F20"
      stroke="#F59E0B"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="450"
      cy="152"
      r="3.8"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.6" />
    <circle
      class="rg-pulse-node"
      cx="480"
      cy="82"
      r="3.5"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="480"
      cy="152"
      r="3.5"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="480"
      cy="224"
      r="3.5"
      fill="#231F20"
      stroke="#FB923C"
      stroke-width="1.5" />

    <text
      x="320"
      y="314"
      text-anchor="middle"
      fill="rgba(255,255,255,0.58)"
      font-size="9.5"
      font-family="DM Mono, monospace">
      38 LANGUAGE &amp; TEMPLATE EXTRACTORS · MVCC SQLITE/FTS5 · GODOT STATIC AUDIT
    </text>

    <circle
      class="rg-packet"
      opacity="0"
      data-path="kg-in-1"
      data-dur="1.4"
      data-delay="0"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="kg-in-2"
      data-dur="1.4"
      data-delay="0.35"
      r="3.6"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="kg-out-1"
      data-dur="1.4"
      data-delay="0.65"
      r="3.5"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="kg-out-2"
      data-dur="1.1"
      data-delay="0.95"
      r="3.6"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="kg-out-3"
      data-dur="1.4"
      data-delay="1.25"
      r="3.5"
      fill="#FB923C"
      :filter="`url(#${glowId})`" />
  </svg>
</template>
