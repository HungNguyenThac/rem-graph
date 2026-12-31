<script setup lang="ts">
import { onMounted, useId } from "vue";

export type ProductFlowKind =
  | "engine-overview"
  | "engine-daemon"
  | "layer-lens-overview"
  | "terms-hybrid"
  | "agent-hooks";

const props = defineProps<{
  kind: ProductFlowKind;
  ariaLabel: string;
}>();

const emit = defineEmits<{ ready: [] }>();
const uid = useId();
const glowId = `${uid}-glow`;
const amberId = `${uid}-amber`;

onMounted(() => emit("ready"));
</script>

<template>
  <!-- 1. ENGINE OVERVIEW: Parse -> Resolve -> SQLite/FTS5 -> CLI / MCP / Viewer -->
  <svg
    v-if="props.kind === 'engine-overview'"
    viewBox="0 0 640 340"
    role="img"
    :aria-label="props.ariaLabel"
    class="rgh-flow-svg"
    fill="none">
    <defs>
      <linearGradient :id="amberId" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0%" stop-color="#FFC500" />
        <stop offset="100%" stop-color="#F0481E" />
      </linearGradient>
      <filter :id="glowId" x="-60%" y="-60%" width="220%" height="220%">
        <feGaussianBlur stdDeviation="2.8" result="blur" />
        <feMerge>
          <feMergeNode in="blur" />
          <feMergeNode in="SourceGraphic" />
        </feMerge>
      </filter>
    </defs>

    <!-- Outer incremental sync return path -->
    <path
      id="eo-ret"
      d="M 550 56 L 550 22 L 72 22 L 72 114"
      class="rg-flow-dash"
      stroke="rgba(255,197,0,0.42)"
      stroke-width="1.2"
      stroke-dasharray="4 6" />

    <!-- Main input & fan-out paths -->
    <path
      id="eo-in"
      d="M 130 166 L 166 166"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="eo-out-1"
      d="M 436 116 C 464 116 462 84 488 84"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.4"
      stroke-dasharray="4 6" />
    <path
      id="eo-out-2"
      d="M 436 166 L 488 166"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="eo-out-3"
      d="M 436 220 C 464 220 462 252 488 252"
      class="rg-flow-dash"
      stroke="#FB923C"
      stroke-width="1.4"
      stroke-dasharray="4 6" />

    <!-- Source Repo box -->
    <g class="rg-stage-anim">
      <rect
        x="14"
        y="114"
        width="116"
        height="104"
        rx="10"
        fill="#2B2728"
        stroke="rgba(255,255,255,0.16)" />
      <text x="72" y="142" text-anchor="middle" fill="#FFFFFF" font-size="12" font-weight="600">
        Source Repo
      </text>
      <text
        x="72"
        y="162"
        text-anchor="middle"
        fill="#FFC500"
        font-size="10"
        font-family="DM Mono, monospace">
        38 Languages
      </text>
      <text
        x="72"
        y="180"
        text-anchor="middle"
        fill="rgba(255,255,255,0.65)"
        font-size="9"
        font-family="DM Mono, monospace">
        TS · Rust · Py
      </text>
      <text
        x="72"
        y="195"
        text-anchor="middle"
        fill="rgba(255,255,255,0.65)"
        font-size="9"
        font-family="DM Mono, monospace">
        Go · Vue · Godot
      </text>
    </g>

    <!-- Central RemGraph Rust Binary -->
    <g class="rg-stage-anim">
      <rect
        x="166"
        y="48"
        width="270"
        height="242"
        rx="12"
        fill="#231F20"
        stroke="rgba(245,158,11,0.8)" />
      <circle cx="184" cy="70" r="3.5" fill="#F59E0B" />
      <text x="195" y="74" fill="#F59E0B" font-size="11.5" font-weight="600">
        RemGraph Rust Binary
      </text>
      <text
        x="422"
        y="74"
        text-anchor="end"
        fill="rgba(255,255,255,0.62)"
        font-size="9"
        font-family="DM Mono, monospace">
        0 LLM calls
      </text>

      <!-- Internal pipeline S-curve -->
      <path id="eo-p1" d="M 218 132 L 301 132" stroke="rgba(255,197,0,0.45)" stroke-width="1.3" />
      <path id="eo-p2" d="M 315 132 L 384 132" stroke="rgba(255,197,0,0.45)" stroke-width="1.3" />
      <path
        id="eo-p3"
        d="M 398 132 C 420 132 420 176 388 176 L 222 176 C 190 176 190 220 214 220"
        stroke="rgba(255,197,0,0.36)"
        stroke-width="1.3" />
      <path id="eo-p4" d="M 228 220 L 301 220" stroke="rgba(255,197,0,0.45)" stroke-width="1.3" />
      <path id="eo-p5" d="M 315 220 L 384 220" stroke="rgba(255,197,0,0.45)" stroke-width="1.3" />

      <text
        x="211"
        y="112"
        text-anchor="middle"
        fill="rgba(255,255,255,0.85)"
        font-size="9"
        font-family="DM Mono, monospace">
        TREE-SITTER
      </text>
      <circle
        class="rg-pulse-node"
        cx="211"
        cy="132"
        r="6.5"
        :fill="`url(#${amberId})`"
        :filter="`url(#${glowId})`" />

      <text
        x="308"
        y="112"
        text-anchor="middle"
        fill="rgba(255,255,255,0.85)"
        font-size="9"
        font-family="DM Mono, monospace">
        RESOLVE
      </text>
      <circle
        class="rg-pulse-node"
        cx="308"
        cy="132"
        r="6.5"
        :fill="`url(#${amberId})`"
        :filter="`url(#${glowId})`" />

      <text
        x="391"
        y="112"
        text-anchor="middle"
        fill="rgba(255,255,255,0.85)"
        font-size="9"
        font-family="DM Mono, monospace">
        CONFIDENCE
      </text>
      <circle
        class="rg-pulse-node"
        cx="391"
        cy="132"
        r="6.5"
        :fill="`url(#${amberId})`"
        :filter="`url(#${glowId})`" />

      <circle
        class="rg-pulse-node"
        cx="221"
        cy="220"
        r="6.5"
        :fill="`url(#${amberId})`"
        :filter="`url(#${glowId})`" />
      <text
        x="221"
        y="246"
        text-anchor="middle"
        fill="rgba(255,255,255,0.85)"
        font-size="9"
        font-family="DM Mono, monospace">
        SQLITE WAL
      </text>

      <circle
        class="rg-pulse-node"
        cx="308"
        cy="220"
        r="6.5"
        :fill="`url(#${amberId})`"
        :filter="`url(#${glowId})`" />
      <text
        x="308"
        y="246"
        text-anchor="middle"
        fill="rgba(255,255,255,0.85)"
        font-size="9"
        font-family="DM Mono, monospace">
        FTS5 INDEX
      </text>

      <circle
        class="rg-pulse-node"
        cx="391"
        cy="220"
        r="6.5"
        :fill="`url(#${amberId})`"
        :filter="`url(#${glowId})`" />
      <text
        x="391"
        y="246"
        text-anchor="middle"
        fill="rgba(255,255,255,0.85)"
        font-size="9"
        font-family="DM Mono, monospace">
        9 ms p50
      </text>

      <text
        x="301"
        y="276"
        text-anchor="middle"
        fill="rgba(255,255,255,0.58)"
        font-size="9"
        font-family="DM Mono, monospace">
        byte-stable incremental sync
      </text>

      <circle
        class="rg-packet"
        opacity="0"
        data-path="eo-p1"
        data-dur="1.3"
        data-delay="0.1"
        r="3.4"
        fill="#FFC500"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="eo-p2"
        data-dur="1.2"
        data-delay="0.45"
        r="3.4"
        fill="#FFC500"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="eo-p3"
        data-dur="2.1"
        data-delay="0.75"
        r="3.4"
        fill="#FB6E00"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="eo-p4"
        data-dur="1.3"
        data-delay="1.2"
        r="3.4"
        fill="#FFC500"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="eo-p5"
        data-dur="1.2"
        data-delay="1.55"
        r="3.4"
        fill="#FFC500"
        :filter="`url(#${glowId})`" />
    </g>

    <!-- Three surfaces on the right -->
    <g class="rg-stage-anim">
      <rect
        x="488"
        y="56"
        width="138"
        height="58"
        rx="9"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.65)" />
      <text
        x="557"
        y="80"
        text-anchor="middle"
        fill="#34D399"
        font-size="10.5"
        font-family="DM Mono, monospace">
        TERMINAL CLI
      </text>
      <text
        x="557"
        y="98"
        text-anchor="middle"
        fill="rgba(255,255,255,0.78)"
        font-size="9.5"
        font-family="DM Mono, monospace">
        callers · impact
      </text>

      <rect
        x="488"
        y="137"
        width="138"
        height="58"
        rx="9"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.6)" />
      <text
        x="557"
        y="161"
        text-anchor="middle"
        fill="#FFC500"
        font-size="10.5"
        font-family="DM Mono, monospace">
        MCP SERVER
      </text>
      <text
        x="557"
        y="179"
        text-anchor="middle"
        fill="rgba(255,255,255,0.78)"
        font-size="9.5"
        font-family="DM Mono, monospace">
        15+ AI agents
      </text>

      <rect
        x="488"
        y="222"
        width="138"
        height="58"
        rx="9"
        fill="#2B2728"
        stroke="rgba(251,146,60,0.6)" />
      <text
        x="557"
        y="246"
        text-anchor="middle"
        fill="#FB923C"
        font-size="10.5"
        font-family="DM Mono, monospace">
        VIEWER UI
      </text>
      <text
        x="557"
        y="264"
        text-anchor="middle"
        fill="rgba(255,255,255,0.78)"
        font-size="9.5"
        font-family="DM Mono, monospace">
        127.0.0.1:4747
      </text>
    </g>

    <!-- Bottom telemetry bar -->
    <text
      x="320"
      y="318"
      text-anchor="middle"
      fill="rgba(255,255,255,0.58)"
      font-size="9.5"
      font-family="DM Mono, monospace">
      100% ON-DEVICE · BUNDLED SQLITE/FTS5 · ZERO CLOUD UPLOAD
    </text>

    <circle
      class="rg-packet"
      opacity="0"
      data-path="eo-in"
      data-dur="1.1"
      data-delay="0"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="eo-out-1"
      data-dur="1.3"
      data-delay="0.3"
      r="3.6"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="eo-out-2"
      data-dur="1.2"
      data-delay="0.65"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="eo-out-3"
      data-dur="1.3"
      data-delay="1.0"
      r="3.6"
      fill="#FB923C"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="eo-ret"
      data-dur="3.4"
      data-delay="1.2"
      r="3.4"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
  </svg>

  <!-- 2. ENGINE DAEMON: File Watcher -> Shared Local Daemon (70-525 MiB) -> Agents/CLI -->
  <svg
    v-else-if="props.kind === 'engine-daemon'"
    viewBox="0 0 640 330"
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
      id="ed-in-1"
      d="M 142 124 L 194 124"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="ed-in-2"
      d="M 142 204 L 194 204"
      class="rg-flow-dash"
      stroke="#FB923C"
      stroke-width="1.4"
      stroke-dasharray="4 6" />
    <path
      id="ed-out-1"
      d="M 432 104 C 460 104 460 66 488 66"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.4"
      stroke-dasharray="4 6" />
    <path
      id="ed-out-2"
      d="M 432 146 C 460 146 460 132 488 132"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.4"
      stroke-dasharray="4 6" />
    <path
      id="ed-out-3"
      d="M 432 188 C 460 188 460 198 488 198"
      class="rg-flow-dash"
      stroke="#F472B6"
      stroke-width="1.4"
      stroke-dasharray="4 6" />
    <path
      id="ed-out-4"
      d="M 432 230 C 460 230 460 264 488 264"
      class="rg-flow-dash"
      stroke="#60A5FA"
      stroke-width="1.4"
      stroke-dasharray="4 6" />

    <!-- Left inputs -->
    <g class="rg-stage-anim">
      <rect
        x="14"
        y="88"
        width="128"
        height="72"
        rx="10"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.55)" />
      <text
        x="78"
        y="114"
        text-anchor="middle"
        fill="#FFC500"
        font-size="10"
        font-family="DM Mono, monospace">
        FS WATCHER
      </text>
      <text x="78" y="133" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">
        File Saves
      </text>
      <text
        x="78"
        y="149"
        text-anchor="middle"
        fill="rgba(255,255,255,0.62)"
        font-size="9"
        font-family="DM Mono, monospace">
        2 s debounce
      </text>

      <rect
        x="14"
        y="172"
        width="128"
        height="64"
        rx="10"
        fill="#2B2728"
        stroke="rgba(255,255,255,0.16)" />
      <text
        x="78"
        y="196"
        text-anchor="middle"
        fill="#FB923C"
        font-size="9.5"
        font-family="DM Mono, monospace">
        INCREMENTAL
      </text>
      <text x="78" y="214" text-anchor="middle" fill="#FFFFFF" font-size="11" font-weight="600">
        size/mtime → sha256
      </text>
    </g>

    <!-- Center Shared Daemon -->
    <g class="rg-stage-anim">
      <rect
        x="194"
        y="54"
        width="238"
        height="222"
        rx="12"
        fill="#231F20"
        stroke="rgba(245,158,11,0.85)" />
      <circle cx="212" cy="76" r="3.5" fill="#34D399" class="rg-pulse-node" />
      <text x="223" y="80" fill="#F59E0B" font-size="12" font-weight="600">
        Shared Local Daemon
      </text>

      <rect
        x="210"
        y="96"
        width="206"
        height="44"
        rx="8"
        fill="#2B2728"
        stroke="rgba(255,255,255,0.12)" />
      <text x="222" y="114" fill="#34D399" font-size="9.5" font-family="DM Mono, monospace">
        MEMORY FOOTPRINT
      </text>
      <text x="222" y="131" fill="#FFFFFF" font-size="12" font-weight="600">
        70–525 MiB shared RAM
      </text>

      <rect
        x="210"
        y="148"
        width="206"
        height="44"
        rx="8"
        fill="#2B2728"
        stroke="rgba(255,255,255,0.12)" />
      <text x="222" y="166" fill="#FFC500" font-size="9.5" font-family="DM Mono, monospace">
        SINGLE WAL STORE
      </text>
      <text
        x="222"
        y="183"
        fill="rgba(255,255,255,0.85)"
        font-size="10.5"
        font-family="DM Mono, monospace">
        .rem-graph/rem-graph.db
      </text>

      <rect
        x="210"
        y="200"
        width="206"
        height="58"
        rx="8"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.45)" />
      <text x="222" y="219" fill="#34D399" font-size="9.5" font-family="DM Mono, monospace">
        LIVE DISK RE-READ
      </text>
      <text x="222" y="235" fill="rgba(255,255,255,0.8)" font-size="9.5">
        Zero stale line numbers ·
      </text>
      <text x="222" y="249" fill="rgba(255,255,255,0.8)" font-size="9.5">auto-exits when idle</text>

      <circle
        class="rg-pulse-node"
        cx="194"
        cy="124"
        r="3.5"
        fill="#231F20"
        stroke="#FFC500"
        stroke-width="1.5" />
      <circle
        class="rg-pulse-node"
        cx="194"
        cy="204"
        r="3.5"
        fill="#231F20"
        stroke="#FB923C"
        stroke-width="1.5" />
      <circle
        class="rg-pulse-node"
        cx="432"
        cy="104"
        r="3.5"
        fill="#231F20"
        stroke="#34D399"
        stroke-width="1.5" />
      <circle
        class="rg-pulse-node"
        cx="432"
        cy="146"
        r="3.5"
        fill="#231F20"
        stroke="#FFC500"
        stroke-width="1.5" />
      <circle
        class="rg-pulse-node"
        cx="432"
        cy="188"
        r="3.5"
        fill="#231F20"
        stroke="#F472B6"
        stroke-width="1.5" />
      <circle
        class="rg-pulse-node"
        cx="432"
        cy="230"
        r="3.5"
        fill="#231F20"
        stroke="#60A5FA"
        stroke-width="1.5" />
    </g>

    <!-- Right clients -->
    <g class="rg-stage-anim">
      <rect
        x="488"
        y="42"
        width="138"
        height="48"
        rx="8"
        fill="#2B2728"
        stroke="rgba(52,211,153,0.5)" />
      <text x="557" y="63" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">
        Claude Code
      </text>
      <text
        x="557"
        y="79"
        text-anchor="middle"
        fill="#34D399"
        font-size="9"
        font-family="DM Mono, monospace">
        MCP stdio
      </text>

      <rect
        x="488"
        y="108"
        width="138"
        height="48"
        rx="8"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.5)" />
      <text x="557" y="129" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">
        Cursor / Zed
      </text>
      <text
        x="557"
        y="145"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9"
        font-family="DM Mono, monospace">
        MCP stdio / HTTP
      </text>

      <rect
        x="488"
        y="174"
        width="138"
        height="48"
        rx="8"
        fill="#2B2728"
        stroke="rgba(244,114,182,0.5)" />
      <text x="557" y="195" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">
        Codex / OpenCode
      </text>
      <text
        x="557"
        y="211"
        text-anchor="middle"
        fill="#F472B6"
        font-size="9"
        font-family="DM Mono, monospace">
        Shared IPC lease
      </text>

      <rect
        x="488"
        y="240"
        width="138"
        height="48"
        rx="8"
        fill="#2B2728"
        stroke="rgba(96,165,250,0.5)" />
      <text x="557" y="261" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">
        Terminal / CI
      </text>
      <text
        x="557"
        y="277"
        text-anchor="middle"
        fill="#60A5FA"
        font-size="9"
        font-family="DM Mono, monospace">
        REM_GRAPH_NO_DAEMON=1
      </text>
    </g>

    <text
      x="320"
      y="312"
      text-anchor="middle"
      fill="rgba(255,255,255,0.58)"
      font-size="9.5"
      font-family="DM Mono, monospace">
      ONE SHARED PROCESS PER REPO · ZERO DUPLICATE WATCHERS
    </text>

    <circle
      class="rg-packet"
      opacity="0"
      data-path="ed-in-1"
      data-dur="1.2"
      data-delay="0"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ed-in-2"
      data-dur="1.3"
      data-delay="0.5"
      r="3.4"
      fill="#FB923C"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ed-out-1"
      data-dur="1.3"
      data-delay="0.2"
      r="3.5"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ed-out-2"
      data-dur="1.2"
      data-delay="0.55"
      r="3.5"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ed-out-3"
      data-dur="1.3"
      data-delay="0.85"
      r="3.5"
      fill="#F472B6"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ed-out-4"
      data-dur="1.4"
      data-delay="1.15"
      r="3.5"
      fill="#60A5FA"
      :filter="`url(#${glowId})`" />
  </svg>

  <!-- 3. LAYER-LENS OVERVIEW: Shared main Root DB -> 3 Parallel Worktree Delta Layers -->
  <svg
    v-else-if="props.kind === 'layer-lens-overview'"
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

    <!-- Paths from root store to worktree overlays & results -->
    <path
      id="llo-b1"
      d="M 218 118 C 254 118 254 74 292 74"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="llo-b2"
      d="M 218 168 L 292 168"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.6"
      stroke-dasharray="4 6" />
    <path
      id="llo-b3"
      d="M 218 218 C 254 218 254 262 292 262"
      class="rg-flow-dash"
      stroke="#F472B6"
      stroke-width="1.5"
      stroke-dasharray="4 6" />

    <path
      id="llo-r1"
      d="M 464 74 L 502 74"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.4"
      stroke-dasharray="4 6" />
    <path
      id="llo-r2"
      d="M 464 168 L 502 168"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="llo-r3"
      d="M 464 262 L 502 262"
      class="rg-flow-dash"
      stroke="#F472B6"
      stroke-width="1.4"
      stroke-dasharray="4 6" />

    <!-- Shared Root DB -->
    <g class="rg-stage-anim">
      <rect
        x="14"
        y="64"
        width="204"
        height="208"
        rx="12"
        fill="#231F20"
        stroke="rgba(245,158,11,0.88)" />
      <circle cx="32" cy="86" r="3.5" fill="#F59E0B" />
      <text x="43" y="90" fill="#F59E0B" font-size="11.5" font-weight="600">
        Shared main Root DB
      </text>
      <text
        x="32"
        y="110"
        fill="rgba(255,255,255,0.68)"
        font-size="9.5"
        font-family="DM Mono, monospace">
        SQLite/FTS5 · MVCC
      </text>

      <!-- Mini graph inside root DB -->
      <line x1="116" y1="136" x2="74" y2="174" stroke="#6B6566" stroke-width="1" />
      <line x1="116" y1="136" x2="158" y2="174" stroke="#6B6566" stroke-width="1" />
      <line x1="74" y1="174" x2="56" y2="210" stroke="#6B6566" stroke-width="1" />
      <line x1="74" y1="174" x2="96" y2="210" stroke="#6B6566" stroke-width="1" />
      <line x1="158" y1="174" x2="140" y2="210" stroke="#F59E0B" stroke-width="1.2" />
      <line x1="158" y1="174" x2="176" y2="210" stroke="#F472B6" stroke-width="1.2" />
      <circle class="rg-pulse-node" cx="116" cy="136" r="5" fill="#FFFFFF" />
      <circle cx="74" cy="174" r="4" fill="#231F20" stroke="#D1CDCE" stroke-width="1.3" />
      <circle
        class="rg-pulse-node"
        cx="158"
        cy="174"
        r="4.5"
        fill="#231F20"
        stroke="#F59E0B"
        stroke-width="1.5" />
      <circle cx="56" cy="210" r="3.5" fill="#8C8688" />
      <circle cx="96" cy="210" r="3.5" fill="#34D399" />
      <circle class="rg-pulse-node" cx="140" cy="210" r="4" fill="#FFC500" />
      <circle class="rg-pulse-node" cx="176" cy="210" r="4" fill="#F472B6" />

      <rect x="28" y="232" width="176" height="26" rx="5" fill="#2B2728" />
      <text
        x="116"
        y="249"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9.5"
        font-family="DM Mono, monospace">
        2,949 MiB indexed once
      </text>

      <circle
        class="rg-pulse-node"
        cx="218"
        cy="118"
        r="3.5"
        fill="#231F20"
        stroke="#34D399"
        stroke-width="1.4" />
      <circle
        class="rg-pulse-node"
        cx="218"
        cy="168"
        r="3.5"
        fill="#231F20"
        stroke="#FFC500"
        stroke-width="1.4" />
      <circle
        class="rg-pulse-node"
        cx="218"
        cy="218"
        r="3.5"
        fill="#231F20"
        stroke="#F472B6"
        stroke-width="1.4" />
    </g>

    <!-- Parallel Delta Layers -->
    <g class="rg-stage-anim">
      <rect
        x="292"
        y="42"
        width="172"
        height="64"
        rx="9"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.65)" />
      <text x="306" y="64" fill="#34D399" font-size="9.5" font-family="DM Mono, monospace">
        ROOT LAYER · main
      </text>
      <text x="306" y="82" fill="#FFFFFF" font-size="11.5" font-weight="600">0 B extra copy</text>
      <text
        x="306"
        y="97"
        fill="rgba(255,255,255,0.68)"
        font-size="9"
        font-family="DM Mono, monospace">
        callers p50: 10 ms
      </text>

      <rect
        x="292"
        y="136"
        width="172"
        height="64"
        rx="9"
        fill="#2B2523"
        stroke="rgba(255,197,0,0.75)" />
      <text x="306" y="158" fill="#FFC500" font-size="9.5" font-family="DM Mono, monospace">
        DELTA · ticket/feat/1
      </text>
      <text x="306" y="176" fill="#FFFFFF" font-size="11.5" font-weight="600">
        +3.0 MiB · 8.1 s
      </text>
      <text
        x="306"
        y="191"
        fill="rgba(255,255,255,0.7)"
        font-size="9"
        font-family="DM Mono, monospace">
        980× smaller than full
      </text>

      <rect
        x="292"
        y="230"
        width="172"
        height="64"
        rx="9"
        fill="#2D1F2A"
        stroke="rgba(244,114,182,0.68)" />
      <text x="306" y="252" fill="#F472B6" font-size="9.5" font-family="DM Mono, monospace">
        CHAIN · buffer/auth
      </text>
      <text x="306" y="270" fill="#FFFFFF" font-size="11.5" font-weight="600">init --parent</text>
      <text
        x="306"
        y="285"
        fill="rgba(255,255,255,0.7)"
        font-size="9"
        font-family="DM Mono, monospace">
        main → buffer → ticket
      </text>
    </g>

    <!-- Right Agents -->
    <g class="rg-stage-anim">
      <rect
        x="502"
        y="50"
        width="124"
        height="48"
        rx="8"
        fill="#2B2728"
        stroke="rgba(52,211,153,0.45)" />
      <text x="564" y="71" text-anchor="middle" fill="#FFFFFF" font-size="11" font-weight="600">
        Agent A
      </text>
      <text
        x="564"
        y="87"
        text-anchor="middle"
        fill="#34D399"
        font-size="9"
        font-family="DM Mono, monospace">
        -p main
      </text>

      <rect
        x="502"
        y="144"
        width="124"
        height="48"
        rx="8"
        fill="#2B2728"
        stroke="rgba(255,197,0,0.5)" />
      <text x="564" y="165" text-anchor="middle" fill="#FFFFFF" font-size="11" font-weight="600">
        Agent B
      </text>
      <text
        x="564"
        y="181"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9"
        font-family="DM Mono, monospace">
        -p wt-ticket-1
      </text>

      <rect
        x="502"
        y="238"
        width="124"
        height="48"
        rx="8"
        fill="#2B2728"
        stroke="rgba(244,114,182,0.5)" />
      <text x="564" y="259" text-anchor="middle" fill="#FFFFFF" font-size="11" font-weight="600">
        Agent C
      </text>
      <text
        x="564"
        y="275"
        text-anchor="middle"
        fill="#F472B6"
        font-size="9"
        font-family="DM Mono, monospace">
        -p wt-auth
      </text>
    </g>

    <text
      x="320"
      y="322"
      text-anchor="middle"
      fill="rgba(255,255,255,0.58)"
      font-size="9.5"
      font-family="DM Mono, monospace">
      1 PHYSICAL SQLITE STORE · N PARALLEL GIT WORKTREES · ZERO INDEX DUPLICATION
    </text>

    <circle
      class="rg-packet"
      opacity="0"
      data-path="llo-b1"
      data-dur="1.4"
      data-delay="0"
      r="3.5"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="llo-b2"
      data-dur="1.2"
      data-delay="0.35"
      r="3.8"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="llo-b3"
      data-dur="1.4"
      data-delay="0.7"
      r="3.5"
      fill="#F472B6"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="llo-r1"
      data-dur="1.1"
      data-delay="0.5"
      r="3.4"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="llo-r2"
      data-dur="1.1"
      data-delay="0.85"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="llo-r3"
      data-dur="1.1"
      data-delay="1.2"
      r="3.4"
      fill="#F472B6"
      :filter="`url(#${glowId})`" />
  </svg>

  <!-- 4. TERMS GATE + HYBRID SEARCH: Matches homepage signature amber S-curve pipeline -->
  <svg
    v-else-if="props.kind === 'terms-hybrid'"
    viewBox="0 0 640 340"
    role="img"
    :aria-label="props.ariaLabel"
    class="rgh-flow-svg"
    fill="none">
    <defs>
      <linearGradient :id="amberId" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0%" stop-color="#FFC500" />
        <stop offset="100%" stop-color="#F0481E" />
      </linearGradient>
      <filter :id="glowId" x="-60%" y="-60%" width="220%" height="220%">
        <feGaussianBlur stdDeviation="2.8" result="blur" />
        <feMerge>
          <feMergeNode in="blur" />
          <feMergeNode in="SourceGraphic" />
        </feMerge>
      </filter>
    </defs>

    <!-- Outer return loop -->
    <path
      id="ts-ret"
      d="M 556 122 L 556 22 L 66 22 L 66 112"
      class="rg-flow-dash"
      stroke="rgba(255,197,0,0.45)"
      stroke-width="1.2"
      stroke-dasharray="4 6" />
    <path
      id="ts-s1"
      d="M 118 150 L 146 150"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.4"
      stroke-dasharray="4 6" />
    <path
      id="ts-s2"
      d="M 454 240 C 478 240 478 176 496 176"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.5"
      stroke-dasharray="4 6" />

    <!-- Prompt Node -->
    <g class="rg-stage-anim">
      <rect
        x="14"
        y="112"
        width="104"
        height="76"
        rx="10"
        fill="#2B2728"
        stroke="rgba(255,255,255,0.16)" />
      <text x="66" y="138" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">
        Prompt
      </text>
      <text
        x="66"
        y="158"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9"
        font-family="DM Mono, monospace">
        "plain terminal
      </text>
      <text
        x="66"
        y="172"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9"
        font-family="DM Mono, monospace">
        output"
      </text>
    </g>

    <!-- Deterministic Hybrid Pipeline Box -->
    <g class="rg-stage-anim">
      <rect
        x="146"
        y="48"
        width="308"
        height="238"
        rx="12"
        fill="#231F20"
        stroke="rgba(245,158,11,0.8)" />
      <circle cx="164" cy="70" r="3.5" fill="#F59E0B" />
      <text x="175" y="74" fill="#F59E0B" font-size="11.5" font-weight="600">
        Terms Gate · explore Hybrid
      </text>
      <text
        x="440"
        y="74"
        text-anchor="end"
        fill="rgba(255,255,255,0.65)"
        font-size="9"
        font-family="DM Mono, monospace">
        0 LLM calls
      </text>

      <!-- S-curve internal paths -->
      <path id="ts-p1" d="M 198 136 L 292 136" stroke="rgba(255,197,0,0.42)" stroke-width="1.3" />
      <path id="ts-p2" d="M 306 136 L 396 136" stroke="rgba(255,197,0,0.42)" stroke-width="1.3" />
      <path
        id="ts-p3"
        d="M 410 136 C 436 136 436 190 398 190 L 210 190 C 178 190 178 240 202 240"
        stroke="rgba(255,197,0,0.36)"
        stroke-width="1.3" />
      <path id="ts-p4" d="M 216 240 L 292 240" stroke="rgba(255,197,0,0.42)" stroke-width="1.3" />
      <path id="ts-p5" d="M 306 240 L 396 240" stroke="rgba(255,197,0,0.42)" stroke-width="1.3" />

      <text
        x="191"
        y="114"
        text-anchor="middle"
        fill="rgba(255,255,255,0.86)"
        font-size="9"
        font-family="DM Mono, monospace">
        TERMS.JSON
      </text>
      <circle
        class="rg-pulse-node"
        cx="191"
        cy="136"
        r="7"
        :fill="`url(#${amberId})`"
        :filter="`url(#${glowId})`" />

      <text
        x="299"
        y="114"
        text-anchor="middle"
        fill="rgba(255,255,255,0.86)"
        font-size="9"
        font-family="DM Mono, monospace">
        BM25 / FTS5
      </text>
      <circle
        class="rg-pulse-node"
        cx="299"
        cy="136"
        r="7"
        :fill="`url(#${amberId})`"
        :filter="`url(#${glowId})`" />

      <text
        x="403"
        y="114"
        text-anchor="middle"
        fill="rgba(255,255,255,0.86)"
        font-size="9"
        font-family="DM Mono, monospace">
        32 MB CPU VEC
      </text>
      <circle
        class="rg-pulse-node"
        cx="403"
        cy="136"
        r="7"
        :fill="`url(#${amberId})`"
        :filter="`url(#${glowId})`" />

      <text
        x="209"
        y="224"
        text-anchor="middle"
        fill="rgba(255,255,255,0.86)"
        font-size="9"
        font-family="DM Mono, monospace">
        SYMBOL ANCHOR
      </text>
      <circle
        class="rg-pulse-node"
        cx="209"
        cy="240"
        r="6.5"
        :fill="`url(#${amberId})`"
        :filter="`url(#${glowId})`" />

      <text
        x="299"
        y="224"
        text-anchor="middle"
        fill="rgba(255,255,255,0.86)"
        font-size="9"
        font-family="DM Mono, monospace">
        CALL GRAPH
      </text>
      <circle
        class="rg-pulse-node"
        cx="299"
        cy="240"
        r="6.5"
        :fill="`url(#${amberId})`"
        :filter="`url(#${glowId})`" />

      <text
        x="403"
        y="224"
        text-anchor="middle"
        fill="rgba(255,255,255,0.86)"
        font-size="9"
        font-family="DM Mono, monospace">
        SOURCE SLICE
      </text>
      <circle
        class="rg-pulse-node"
        cx="403"
        cy="240"
        r="6.5"
        :fill="`url(#${amberId})`"
        :filter="`url(#${glowId})`" />

      <text
        x="300"
        y="272"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9"
        font-family="DM Mono, monospace">
        17% → 96% hit rate · potion-code-16M-v2
      </text>

      <circle
        class="rg-packet"
        opacity="0"
        data-path="ts-p1"
        data-dur="1.3"
        data-delay="0.15"
        r="3.5"
        fill="#FFC500"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="ts-p2"
        data-dur="1.3"
        data-delay="0.5"
        r="3.5"
        fill="#FFC500"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="ts-p3"
        data-dur="2.1"
        data-delay="0.8"
        r="3.5"
        fill="#FB6E00"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="ts-p4"
        data-dur="1.3"
        data-delay="1.2"
        r="3.5"
        fill="#FFC500"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="ts-p5"
        data-dur="1.3"
        data-delay="1.55"
        r="3.5"
        fill="#FFC500"
        :filter="`url(#${glowId})`" />
    </g>

    <!-- Output Context -->
    <g class="rg-stage-anim">
      <rect
        x="496"
        y="122"
        width="132"
        height="106"
        rx="10"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.65)" />
      <text
        x="562"
        y="148"
        text-anchor="middle"
        fill="#34D399"
        font-size="10"
        font-family="DM Mono, monospace">
        EXACT CONTEXT
      </text>
      <text x="562" y="170" text-anchor="middle" fill="#FFFFFF" font-size="12.5" font-weight="600">
        strip_ansi
      </text>
      <text
        x="562"
        y="190"
        text-anchor="middle"
        fill="rgba(255,255,255,0.75)"
        font-size="9"
        font-family="DM Mono, monospace">
        _compat.py:485
      </text>
      <text
        x="562"
        y="208"
        text-anchor="middle"
        fill="rgba(255,255,255,0.62)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        + 3-hop blast radius
      </text>
    </g>

    <text
      x="320"
      y="318"
      text-anchor="middle"
      fill="rgba(255,255,255,0.58)"
      font-size="9.5"
      font-family="DM Mono, monospace">
      OFFLINE STATIC EMBEDDINGS · ZERO API KEYS · DETERMINISTIC TERMS GATE
    </text>

    <circle
      class="rg-packet"
      opacity="0"
      data-path="ts-s1"
      data-dur="1.1"
      data-delay="0"
      r="3.6"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ts-s2"
      data-dur="1.4"
      data-delay="0.85"
      r="3.8"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ts-ret"
      data-dur="3.4"
      data-delay="1.3"
      r="3.5"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
  </svg>

  <!-- 5. AGENT GUARD HOOKS: Coding Agent -> PreToolUse & Session Guards -> MCP / Outline / Minimal Diff -->
  <svg
    v-else-if="props.kind === 'agent-hooks'"
    viewBox="0 0 640 340"
    role="img"
    :aria-label="props.ariaLabel"
    class="rgh-flow-svg"
    fill="none">
    <defs>
      <linearGradient :id="amberId" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0%" stop-color="#FFC500" />
        <stop offset="100%" stop-color="#F0481E" />
      </linearGradient>
      <filter :id="glowId" x="-60%" y="-60%" width="220%" height="220%">
        <feGaussianBlur stdDeviation="2.8" result="blur" />
        <feMerge>
          <feMergeNode in="blur" />
          <feMergeNode in="SourceGraphic" />
        </feMerge>
      </filter>
    </defs>

    <!-- Feedback return path -->
    <path
      id="ah-ret"
      d="M 552 54 L 552 20 L 74 20 L 74 108"
      class="rg-flow-dash"
      stroke="rgba(52,211,153,0.42)"
      stroke-width="1.2"
      stroke-dasharray="4 6" />

    <!-- Input & fan-out paths -->
    <path
      id="ah-in"
      d="M 134 168 L 168 168"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="ah-out-1"
      d="M 436 112 C 462 112 462 84 484 84"
      class="rg-flow-dash"
      stroke="#34D399"
      stroke-width="1.4"
      stroke-dasharray="4 6" />
    <path
      id="ah-out-2"
      d="M 436 168 L 484 168"
      class="rg-flow-dash"
      stroke="#FFC500"
      stroke-width="1.5"
      stroke-dasharray="4 6" />
    <path
      id="ah-out-3"
      d="M 436 224 C 462 224 462 252 484 252"
      class="rg-flow-dash"
      stroke="#FB923C"
      stroke-width="1.4"
      stroke-dasharray="4 6" />

    <!-- Left: Coding Agent -->
    <g class="rg-stage-anim">
      <rect
        x="14"
        y="108"
        width="120"
        height="120"
        rx="10"
        fill="#2B2728"
        stroke="rgba(255,255,255,0.16)" />
      <text x="74" y="136" text-anchor="middle" fill="#FFFFFF" font-size="12" font-weight="600">
        Coding Agent
      </text>
      <text
        x="74"
        y="156"
        text-anchor="middle"
        fill="#FFC500"
        font-size="9.5"
        font-family="DM Mono, monospace">
        4 Ecosystems
      </text>
      <text
        x="74"
        y="176"
        text-anchor="middle"
        fill="rgba(255,255,255,0.68)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        Claude · Codex
      </text>
      <text
        x="74"
        y="192"
        text-anchor="middle"
        fill="rgba(255,255,255,0.68)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        Cursor · Antigravity
      </text>
      <text
        x="74"
        y="212"
        text-anchor="middle"
        fill="rgba(52,211,153,0.8)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        PreToolUse · Session
      </text>
    </g>

    <!-- Center: Project-Local Guard Hooks -->
    <g class="rg-stage-anim">
      <rect
        x="168"
        y="46"
        width="268"
        height="244"
        rx="12"
        fill="#231F20"
        stroke="rgba(245,158,11,0.8)" />
      <circle cx="186" cy="68" r="3.5" fill="#F59E0B" />
      <text x="197" y="72" fill="#F59E0B" font-size="11.2" font-weight="600">
        Project-Local Hooks
      </text>
      <text
        x="424"
        y="72"
        text-anchor="end"
        fill="rgba(255,255,255,0.62)"
        font-size="9"
        font-family="DM Mono, monospace">
        0 global edits
      </text>

      <!-- 3 Guard Lanes -->
      <rect
        x="184"
        y="88"
        width="236"
        height="46"
        rx="8"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.45)" />
      <circle
        class="rg-pulse-node"
        cx="202"
        cy="111"
        r="5.5"
        fill="#34D399"
        :filter="`url(#${glowId})`" />
      <text
        x="217"
        y="107"
        fill="#34D399"
        font-size="9.5"
        font-weight="600"
        font-family="DM Mono, monospace">
        search-method-guard
      </text>
      <text
        x="217"
        y="123"
        fill="rgba(255,255,255,0.72)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        grep / rg / cat → MCP tools
      </text>

      <rect
        x="184"
        y="145"
        width="236"
        height="46"
        rx="8"
        fill="#2B2720"
        stroke="rgba(255,197,0,0.48)" />
      <circle
        class="rg-pulse-node"
        cx="202"
        cy="168"
        r="5.5"
        :fill="`url(#${amberId})`"
        :filter="`url(#${glowId})`" />
      <text
        x="217"
        y="164"
        fill="#FFC500"
        font-size="9.5"
        font-weight="600"
        font-family="DM Mono, monospace">
        large-read-guard
      </text>
      <text
        x="217"
        y="180"
        fill="rgba(255,255,255,0.72)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        &gt; 250 L / 25k chars · .md outline
      </text>

      <rect
        x="184"
        y="202"
        width="236"
        height="46"
        rx="8"
        fill="#2D231E"
        stroke="rgba(251,146,60,0.48)" />
      <circle
        class="rg-pulse-node"
        cx="202"
        cy="225"
        r="5.5"
        fill="#FB923C"
        :filter="`url(#${glowId})`" />
      <text
        x="217"
        y="221"
        fill="#FB923C"
        font-size="9.5"
        font-weight="600"
        font-family="DM Mono, monospace">
        ponytail
      </text>
      <text
        x="217"
        y="237"
        fill="rgba(255,255,255,0.72)"
        font-size="8.5"
        font-family="DM Mono, monospace">
        reuse ladder · minimal diff
      </text>

      <text
        x="302"
        y="274"
        text-anchor="middle"
        fill="rgba(255,255,255,0.58)"
        font-size="8.8"
        font-family="DM Mono, monospace">
        self-contained .mjs · fail-open
      </text>
    </g>

    <!-- Right: Guarded Outcomes -->
    <g class="rg-stage-anim">
      <rect
        x="484"
        y="55"
        width="142"
        height="58"
        rx="9"
        fill="#1B2B25"
        stroke="rgba(52,211,153,0.65)" />
      <text
        x="555"
        y="79"
        text-anchor="middle"
        fill="#34D399"
        font-size="10.2"
        font-family="DM Mono, monospace">
        GRAPH MCP
      </text>
      <text
        x="555"
        y="97"
        text-anchor="middle"
        fill="rgba(255,255,255,0.78)"
        font-size="9"
        font-family="DM Mono, monospace">
        search · node · callers
      </text>

      <rect
        x="484"
        y="139"
        width="142"
        height="58"
        rx="9"
        fill="#2B2720"
        stroke="rgba(255,197,0,0.62)" />
      <text
        x="555"
        y="163"
        text-anchor="middle"
        fill="#FFC500"
        font-size="10.2"
        font-family="DM Mono, monospace">
        BOUNDED READ
      </text>
      <text
        x="555"
        y="181"
        text-anchor="middle"
        fill="rgba(255,255,255,0.78)"
        font-size="9"
        font-family="DM Mono, monospace">
        ≤ 200 L · --symbols-only
      </text>

      <rect
        x="484"
        y="223"
        width="142"
        height="58"
        rx="9"
        fill="#2D231E"
        stroke="rgba(251,146,60,0.65)" />
      <text
        x="555"
        y="247"
        text-anchor="middle"
        fill="#FB923C"
        font-size="10.2"
        font-family="DM Mono, monospace">
        MINIMAL DIFF
      </text>
      <text
        x="555"
        y="265"
        text-anchor="middle"
        fill="rgba(255,255,255,0.78)"
        font-size="9"
        font-family="DM Mono, monospace">
        reuse-first · stdlib
      </text>
    </g>

    <text
      x="320"
      y="318"
      text-anchor="middle"
      fill="rgba(255,255,255,0.58)"
      font-size="9.5"
      font-family="DM Mono, monospace">
      ZERO NPM DEPS · NODE.JS BUILT-INS · REVERSIBLE VIA UNINSTALL
    </text>

    <!-- Animated packets -->
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ah-in"
      data-dur="1.0"
      data-delay="0"
      r="3.5"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ah-out-1"
      data-dur="1.3"
      data-delay="0.2"
      r="3.4"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ah-out-2"
      data-dur="1.2"
      data-delay="0.55"
      r="3.5"
      fill="#FFC500"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ah-out-3"
      data-dur="1.3"
      data-delay="0.9"
      r="3.4"
      fill="#FB923C"
      :filter="`url(#${glowId})`" />
    <circle
      class="rg-packet"
      opacity="0"
      data-path="ah-ret"
      data-dur="3.4"
      data-delay="1.2"
      r="3.4"
      fill="#34D399"
      :filter="`url(#${glowId})`" />
  </svg>
</template>
