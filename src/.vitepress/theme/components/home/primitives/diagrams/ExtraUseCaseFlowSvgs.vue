<script setup lang="ts">
import { onMounted, useId } from "vue";

export type ExtraUseCaseFlowKind =
  | "risk-dead-code"
  | "architecture-explore"
  | "execution-flow-trace";

const props = defineProps<{
  kind: ExtraUseCaseFlowKind;
  ariaLabel: string;
}>();

const emit = defineEmits<{ ready: [] }>();
const uid = useId();
const glowId = `${uid}-glow`;

onMounted(() => emit("ready"));
</script>

<template>
  <!-- 1. RISK & DEAD CODE: PR Diff + Godot -> Impact / Check / Audit / Affected -> Blast Radius, Cycles & Targeted Tests -->
  <svg
    v-if="props.kind === 'risk-dead-code'"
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
      id="rd-in-1"
      d="M 148 104 L 180 104 L 180 152 L 208 152"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="rd-in-2"
      d="M 148 202 L 180 202 L 180 152 L 208 152"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.5"
      stroke-dasharray="4 6" />

    <path
      id="rd-out-1"
      d="M 418 152 L 448 152 L 448 82 L 480 82"
      class="rg-flow-dash"
      stroke="#FB7185"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="rd-out-2"
      d="M 418 152 L 480 152"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.6"
      stroke-dasharray="4 6" />
    <path
      id="rd-out-3"
      d="M 418 152 L 448 152 L 448 224 L 480 224"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.5"
      stroke-dasharray="4 6" />

    <g class="rg-stage-anim">
      <rect
        x="14"
        y="64"
        width="134"
        height="80"
        rx="10"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.62)" />
      <text x="26" y="88" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">
        PR DIFF
      </text>
      <text x="26" y="108" fill="#FFFFFF" font-size="11.5" font-weight="600">Changed Files</text>
      <text
        x="26"
        y="126"
        fill="rgba(255,255,255,0.72)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        src/pricing.ts
      </text>

      <rect
        x="14"
        y="162"
        width="134"
        height="80"
        rx="10"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.62)" />
      <text x="26" y="186" fill="#34D399" font-size="9" font-family="DM Mono, monospace">
        GODOT / REPO
      </text>
      <text x="26" y="206" fill="#FFFFFF" font-size="11" font-weight="600">Scenes &amp; Graph</text>
      <text
        x="26"
        y="224"
        fill="rgba(255,255,255,0.72)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        .tscn · .tres · .gd
      </text>
    </g>

    <g class="rg-stage-anim">
      <rect
        x="208"
        y="48"
        width="210"
        height="208"
        rx="12"
        fill="#231F20"
        stroke="rgba(245,158,11,0.86)" />
      <circle cx="226" cy="70" r="3.5" fill="#F59E0B" />
      <text x="237" y="74" fill="#F59E0B" font-size="11" font-weight="600">Static Risk Engine</text>

      <rect
        x="224"
        y="88"
        width="178"
        height="30"
        rx="6"
        fill="#2B2728"
        stroke="rgba(251,113,133,0.45)" />
      <text x="236" y="107" fill="#FB7185" font-size="9.5" font-family="DM Mono, monospace">
        rem-graph impact --depth 3
      </text>

      <rect
        x="224"
        y="124"
        width="178"
        height="30"
        rx="6"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.45)" />
      <text x="236" y="143" fill="#FFC500" font-size="9.5" font-family="DM Mono, monospace">
        rem-graph check &amp; audit
      </text>

      <rect
        x="224"
        y="160"
        width="178"
        height="30"
        rx="6"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.45)" />
      <text x="236" y="179" fill="#34D399" font-size="9.5" font-family="DM Mono, monospace">
        rem-graph affected
      </text>

      <text
        x="313"
        y="218"
        text-anchor="middle"
        fill="rgba(255,255,255,0.72)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        REM_GRAPH_NO_DAEMON=1 · 9 ms p50
      </text>
      <text
        x="313"
        y="236"
        text-anchor="middle"
        fill="#34D399"
        font-size="8.8"
        font-family="DM Mono, monospace">
        deterministic exit 0/1
      </text>
    </g>

    <g class="rg-stage-anim">
      <rect
        x="480"
        y="52"
        width="146"
        height="60"
        rx="9"
        fill="#2E1A20"
        stroke="rgba(251,113,133,0.65)" />
      <text x="494" y="75" fill="#FB7185" font-size="9.2" font-family="DM Mono, monospace">
        BLAST RADIUS
      </text>
      <text x="494" y="95" fill="#FFFFFF" font-size="11" font-weight="600">Multi-hop callers</text>

      <rect
        x="480"
        y="122"
        width="146"
        height="60"
        rx="9"
        fill="#2B2523"
        stroke="rgba(255,197,0,0.62)" />
      <text x="494" y="145" fill="#FFC500" font-size="9.2" font-family="DM Mono, monospace">
        CYCLES &amp; ORPHANS
      </text>
      <text x="494" y="165" fill="#FFFFFF" font-size="11" font-weight="600">
        Viewer + Godot audit
      </text>

      <rect
        x="480"
        y="194"
        width="146"
        height="60"
        rx="9"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.65)" />
      <text x="494" y="217" fill="#34D399" font-size="9.2" font-family="DM Mono, monospace">
        TARGETED CI
      </text>
      <text x="494" y="237" fill="#FFFFFF" font-size="11" font-weight="600">
        Affected test specs
      </text>
    </g>

    <circle
      class="rg-pulse-node"
      cx="148"
      cy="104"
      r="3.5"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="148"
      cy="202"
      r="3.5"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="180"
      cy="152"
      r="3.8"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.6" />
    <circle
      class="rg-pulse-node"
      cx="208"
      cy="152"
      r="3.5"
      fill="#231F20"
      stroke="#F59E0B"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="418"
      cy="152"
      r="3.5"
      fill="#231F20"
      stroke="#F59E0B"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="448"
      cy="152"
      r="3.8"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.6" />
    <circle
      class="rg-pulse-node"
      cx="480"
      cy="82"
      r="3.5"
      fill="#231F20"
      stroke="#FB7185"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="480"
      cy="152"
      r="3.5"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="480"
      cy="224"
      r="3.5"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.5" />

    <text
      x="320"
      y="314"
      text-anchor="middle"
      fill="rgba(255,255,255,0.58)"
      font-size="9.5"
      font-family="DM Mono, monospace">
      PRE-EDIT BLAST RADIUS · IMPORT CYCLES · GODOT AUDIT · AFFECTED CI TESTS
    </text>

    <circle
      class="rg-packet"
      opacity="0"
      data-path="rd-in-1"
      data-dur="1.4"
      data-delay="0"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="rd-in-2"
      data-dur="1.4"
      data-delay="0.35"
      r="3.6"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="rd-out-1"
      data-dur="1.4"
      data-delay="0.65"
      r="3.5"
      fill="#FB7185"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="rd-out-2"
      data-dur="1.1"
      data-delay="0.95"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="rd-out-3"
      data-dur="1.4"
      data-delay="1.25"
      r="3.5"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
  </svg>

  <!-- 2. ARCHITECTURE EXPLORE: 38 Extractors -> RemGraph Viewer (7 local views) -> SVG/PNG Maps & Saved Trails -->
  <svg
    v-else-if="props.kind === 'architecture-explore'"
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
      id="ae-in"
      d="M 148 152 L 204 152"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.6"
      stroke-dasharray="4 6" />
    <path
      id="ae-out-1"
      d="M 424 152 L 454 152 L 454 96 L 484 96"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="ae-out-2"
      d="M 424 152 L 454 152 L 454 206 L 484 206"
      class="rg-flow-dash"
      stroke="#FB923C"
      stroke-width="1.5"
      stroke-dasharray="4 6" />

    <g class="rg-stage-anim">
      <rect
        x="14"
        y="96"
        width="134"
        height="112"
        rx="10"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.62)" />
      <text x="26" y="122" fill="#FFC500" font-size="9.2" font-family="DM Mono, monospace">
        LOCAL INDEX
      </text>
      <text x="26" y="142" fill="#FFFFFF" font-size="11.5" font-weight="600">38 Extractors</text>
      <text
        x="26"
        y="162"
        fill="rgba(255,255,255,0.72)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        SQLite/FTS5 WAL
      </text>
      <text x="26" y="180" fill="#34D399" font-size="8.8" font-family="DM Mono, monospace">
        127.0.0.1:4747
      </text>
    </g>

    <g class="rg-stage-anim">
      <rect
        x="204"
        y="46"
        width="220"
        height="214"
        rx="12"
        fill="#231F20"
        stroke="rgba(245,158,11,0.86)" />
      <circle cx="222" cy="68" r="3.5" fill="#F59E0B" />
      <text x="233" y="72" fill="#F59E0B" font-size="11" font-weight="600">
        RemGraph Viewer · 7 Views
      </text>

      <rect
        x="218"
        y="86"
        width="90"
        height="28"
        rx="6"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.4)" />
      <text
        x="263"
        y="104"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9"
        font-family="DM Mono, monospace">
        START / MAP
      </text>

      <rect
        x="318"
        y="86"
        width="90"
        height="28"
        rx="6"
        fill="#2B2728"
        stroke="rgba(52,211,153,0.4)" />
      <text
        x="363"
        y="104"
        text-anchor="middle"
        fill="#34D399"
        font-size="9"
        font-family="DM Mono, monospace">
        SYMBOL
      </text>

      <rect
        x="218"
        y="122"
        width="90"
        height="28"
        rx="6"
        fill="#2B2728"
        stroke="rgba(244,114,182,0.4)" />
      <text
        x="263"
        y="140"
        text-anchor="middle"
        fill="#F472B6"
        font-size="9"
        font-family="DM Mono, monospace">
        HIERARCHY
      </text>

      <rect
        x="318"
        y="122"
        width="90"
        height="28"
        rx="6"
        fill="#2B2728"
        stroke="rgba(96,165,250,0.4)" />
      <text
        x="363"
        y="140"
        text-anchor="middle"
        fill="#60A5FA"
        font-size="9"
        font-family="DM Mono, monospace">
        FILE OUTLINE
      </text>

      <rect
        x="218"
        y="158"
        width="90"
        height="28"
        rx="6"
        fill="#2B2728"
        stroke="rgba(251,146,60,0.4)" />
      <text
        x="263"
        y="176"
        text-anchor="middle"
        fill="#FB923C"
        font-size="9"
        font-family="DM Mono, monospace">
        FLOWS
      </text>

      <rect
        x="318"
        y="158"
        width="90"
        height="28"
        rx="6"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.45)" />
      <text
        x="363"
        y="176"
        text-anchor="middle"
        fill="#34D399"
        font-size="9"
        font-family="DM Mono, monospace">
        DEAD CODE
      </text>

      <rect
        x="218"
        y="198"
        width="190"
        height="42"
        rx="6"
        fill="#2B2523"
        stroke="rgba(255,255,255,0.12)" />
      <text
        x="313"
        y="216"
        text-anchor="middle"
        fill="#FFFFFF"
        font-size="9.2"
        font-family="DM Mono, monospace">
        Ctrl+K / ⌘K · A → B path
      </text>
      <text
        x="313"
        y="232"
        text-anchor="middle"
        fill="rgba(255,255,255,0.68)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        loopback-only · Host/Origin checked
      </text>
    </g>

    <g class="rg-stage-anim">
      <rect
        x="484"
        y="60"
        width="142"
        height="72"
        rx="9"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.65)" />
      <text x="498" y="84" fill="#34D399" font-size="9.2" font-family="DM Mono, monospace">
        EXPORT MAPS
      </text>
      <text x="498" y="104" fill="#FFFFFF" font-size="11.5" font-weight="600">SVG &amp; PNG</text>
      <text
        x="498"
        y="120"
        fill="rgba(255,255,255,0.72)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        RFCs &amp; ADRs
      </text>

      <rect
        x="484"
        y="170"
        width="142"
        height="72"
        rx="9"
        fill="#2B2728"
        stroke="rgba(251,146,60,0.62)" />
      <text x="498" y="194" fill="#FB923C" font-size="9.2" font-family="DM Mono, monospace">
        SAVED TRAILS
      </text>
      <text x="498" y="214" fill="#FFFFFF" font-size="11" font-weight="600">ui/trails/</text>
      <text
        x="498"
        y="230"
        fill="rgba(255,255,255,0.72)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        shareable walkthroughs
      </text>
    </g>

    <circle
      class="rg-pulse-node"
      cx="148"
      cy="152"
      r="3.5"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="204"
      cy="152"
      r="3.5"
      fill="#231F20"
      stroke="#F59E0B"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="424"
      cy="152"
      r="3.5"
      fill="#231F20"
      stroke="#F59E0B"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="454"
      cy="152"
      r="3.8"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.6" />
    <circle
      class="rg-pulse-node"
      cx="484"
      cy="96"
      r="3.5"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="484"
      cy="206"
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
      360° LOCAL ARCHITECTURE VIEWER · 7 INTERACTIVE VIEWS · ZERO CLOUD UPLOAD
    </text>

    <circle
      class="rg-packet"
      opacity="0"
      data-path="ae-in"
      data-dur="1.2"
      data-delay="0"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ae-out-1"
      data-dur="1.4"
      data-delay="0.45"
      r="3.6"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ae-out-2"
      data-dur="1.4"
      data-delay="0.85"
      r="3.6"
      fill="#FB923C"
      :filter="`url(#${glowId})`" />
  </svg>

  <!-- 3. EXECUTION FLOW TRACE: Entry Symbol + flows/*.json -> Confidence-Aware Call Tracer -> Verified Trail / Dynamic Flags / Worktree Diff -->
  <svg
    v-else-if="props.kind === 'execution-flow-trace'"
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
      id="ef-in-1"
      d="M 150 104 L 180 104 L 180 152 L 210 152"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="ef-in-2"
      d="M 150 202 L 180 202 L 180 152 L 210 152"
      class="rg-flow-dash"
      stroke="#F472B6"
      stroke-width="1.5"
      stroke-dasharray="4 6" />

    <path
      id="ef-out-1"
      d="M 418 152 L 448 152 L 448 82 L 478 82"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="ef-out-2"
      d="M 418 152 L 478 152"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.6"
      stroke-dasharray="4 6" />
    <path
      id="ef-out-3"
      d="M 418 152 L 448 152 L 448 224 L 478 224"
      class="rg-flow-dash"
      stroke="#F472B6"
      stroke-width="1.5"
      stroke-dasharray="4 6" />

    <g class="rg-stage-anim">
      <rect
        x="14"
        y="64"
        width="136"
        height="80"
        rx="10"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.62)" />
      <text x="26" y="88" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">
        ENTRY SYMBOL
      </text>
      <text x="26" y="108" fill="#FFFFFF" font-size="11.5" font-weight="600">unstyle →</text>
      <text
        x="26"
        y="126"
        fill="rgba(255,255,255,0.72)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        callers / callees
      </text>

      <rect
        x="14"
        y="162"
        width="136"
        height="80"
        rx="10"
        fill="#2D1F2A"
        stroke="rgba(244,114,182,0.65)" />
      <text x="26" y="186" fill="#F472B6" font-size="9" font-family="DM Mono, monospace">
        DECLARED SPEC
      </text>
      <text x="26" y="206" fill="#FFFFFF" font-size="11.5" font-weight="600">flows/*.json</text>
      <text
        x="26"
        y="224"
        fill="rgba(255,255,255,0.72)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        [entry]→[logic]→[db]
      </text>
    </g>

    <g class="rg-stage-anim">
      <rect
        x="210"
        y="54"
        width="208"
        height="196"
        rx="12"
        fill="#231F20"
        stroke="rgba(245,158,11,0.86)" />
      <circle cx="228" cy="76" r="3.5" fill="#F59E0B" />
      <text x="239" y="80" fill="#F59E0B" font-size="11" font-weight="600">Confidence Tracer</text>

      <rect
        x="224"
        y="96"
        width="180"
        height="36"
        rx="6"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.45)" />
      <text
        x="314"
        y="112"
        text-anchor="middle"
        fill="#34D399"
        font-size="9"
        font-family="DM Mono, monospace">
        l_resolved_refs
      </text>
      <text
        x="314"
        y="126"
        text-anchor="middle"
        fill="rgba(255,255,255,0.75)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        verified static call hops
      </text>

      <rect
        x="224"
        y="140"
        width="180"
        height="36"
        rx="6"
        fill="#2B2523"
        stroke="rgba(255,197,0,0.45)" />
      <text
        x="314"
        y="156"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9"
        font-family="DM Mono, monospace">
        l_unresolved_refs
      </text>
      <text
        x="314"
        y="170"
        text-anchor="middle"
        fill="rgba(255,255,255,0.75)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        explicit dynamic dispatch
      </text>

      <text
        x="314"
        y="206"
        text-anchor="middle"
        fill="rgba(255,255,255,0.72)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        9 ms p50 · observedCalls
      </text>
      <text
        x="314"
        y="224"
        text-anchor="middle"
        fill="#F472B6"
        font-size="8.8"
        font-family="DM Mono, monospace">
        Layer-Lens branch diffs
      </text>
    </g>

    <g class="rg-stage-anim">
      <rect
        x="478"
        y="52"
        width="148"
        height="60"
        rx="9"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.65)" />
      <text x="492" y="75" fill="#34D399" font-size="9.2" font-family="DM Mono, monospace">
        VERIFIED TRAIL
      </text>
      <text x="492" y="95" fill="#FFFFFF" font-size="11" font-weight="600">1 → 2 → 3 evidence</text>

      <rect
        x="478"
        y="122"
        width="148"
        height="60"
        rx="9"
        fill="#2B2523"
        stroke="rgba(255,197,0,0.62)" />
      <text x="492" y="145" fill="#FFC500" font-size="9.2" font-family="DM Mono, monospace">
        HONESTY FLAGS
      </text>
      <text x="492" y="165" fill="#FFFFFF" font-size="11" font-weight="600">
        Dynamic boundaries
      </text>

      <rect
        x="478"
        y="194"
        width="148"
        height="60"
        rx="9"
        fill="#2D1F2A"
        stroke="rgba(244,114,182,0.65)" />
      <text x="492" y="217" fill="#F472B6" font-size="9.2" font-family="DM Mono, monospace">
        WORKTREE DIFF
      </text>
      <text x="492" y="237" fill="#FFFFFF" font-size="11" font-weight="600">main vs. refactor</text>
    </g>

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
      cy="202"
      r="3.5"
      fill="#231F20"
      stroke="#F472B6"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="180"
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
      cx="418"
      cy="152"
      r="3.5"
      fill="#231F20"
      stroke="#F59E0B"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="448"
      cy="152"
      r="3.8"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.6" />
    <circle
      class="rg-pulse-node"
      cx="478"
      cy="82"
      r="3.5"
      fill="#231F20"
      stroke="#34D399"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="478"
      cy="152"
      r="3.5"
      fill="#231F20"
      stroke="#FFC500"
      stroke-width="1.5" />
    <circle
      class="rg-pulse-node"
      cx="478"
      cy="224"
      r="3.5"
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
      CONFIDENCE-AWARE CALL TRACING · HONEST DYNAMIC DISPATCH · LAYER-LENS DIFFS
    </text>

    <circle
      class="rg-packet"
      opacity="0"
      data-path="ef-in-1"
      data-dur="1.4"
      data-delay="0"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ef-in-2"
      data-dur="1.4"
      data-delay="0.35"
      r="3.6"
      fill="#F472B6"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ef-out-1"
      data-dur="1.4"
      data-delay="0.65"
      r="3.5"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ef-out-2"
      data-dur="1.1"
      data-delay="0.95"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ef-out-3"
      data-dur="1.4"
      data-delay="1.25"
      r="3.5"
      fill="#F472B6"
      :filter="`url(#${glowId})`" />
  </svg>
</template>
