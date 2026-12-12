<script setup lang="ts">
import { onMounted, useId } from "vue";

export type InteractiveFlowKind = "layer-lens-isolation" | "business-flows";

export interface InteractiveFlowLabels {
  wtA: string;
  wtB: string;
  flowVerified: string;
  flowDrifted: string;
}

const props = defineProps<{
  kind: InteractiveFlowKind;
  ariaLabel: string;
  activeBranch: "A" | "B";
  labels: InteractiveFlowLabels;
  compact?: boolean;
}>();

const emit = defineEmits<{
  "update:activeBranch": [branch: "A" | "B"];
  ready: [];
}>();

const uid = useId();
const glowId = `${uid}-glow`;

onMounted(() => emit("ready"));
</script>

<template>
  <!-- 1. LAYER-LENS ISOLATION: Interactive Worktree A vs Worktree B Callers Diff -->
  <div v-if="props.kind === 'layer-lens-isolation'" class="rgh-flow-interactive">
    <div v-if="!props.compact" class="rgh-flow-toolbar">
      <span class="rgh-mono rgh-flow-toolbar-meta">
        rem-graph impact <span style="color: #ffc500">strip_ansi</span> --depth 1
      </span>
      <div class="rgh-wt-switcher">
        <button
          type="button"
          class="rgh-mono rgh-wt-btn"
          :class="{ 'is-a': props.activeBranch === 'A' }"
          :aria-pressed="props.activeBranch === 'A'"
          @click="emit('update:activeBranch', 'A')">
          {{ props.labels.wtA }}
        </button>
        <button
          type="button"
          class="rgh-mono rgh-wt-btn"
          :class="{ 'is-b': props.activeBranch === 'B' }"
          :aria-pressed="props.activeBranch === 'B'"
          @click="emit('update:activeBranch', 'B')">
          {{ props.labels.wtB }}
        </button>
      </div>
    </div>

    <svg
      viewBox="0 0 640 286"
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
        id="lli-in-a"
        d="M 156 96 L 222 96 L 222 132 L 260 132"
        :stroke="props.activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.2)'"
        :stroke-width="props.activeBranch === 'A' ? 1.8 : 1.1"
        :stroke-dasharray="props.activeBranch === 'A' ? 'none' : '4 5'" />
      <path
        id="lli-in-b"
        d="M 156 196 L 222 196 L 222 158 L 260 158"
        :stroke="props.activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.2)'"
        :stroke-width="props.activeBranch === 'B' ? 1.8 : 1.1"
        :stroke-dasharray="props.activeBranch === 'B' ? 'none' : '4 5'" />
      <path
        id="lli-out-a"
        d="M 412 132 L 444 132 L 444 96 L 474 96"
        :stroke="props.activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.2)'"
        :stroke-width="props.activeBranch === 'A' ? 1.8 : 1.1"
        :stroke-dasharray="props.activeBranch === 'A' ? 'none' : '4 5'" />
      <path
        id="lli-out-b"
        d="M 412 158 L 444 158 L 444 196 L 474 196"
        :stroke="props.activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.2)'"
        :stroke-width="props.activeBranch === 'B' ? 1.8 : 1.1"
        :stroke-dasharray="props.activeBranch === 'B' ? 'none' : '4 5'" />

      <!-- Isolation barrier line -->
      <line
        x1="20"
        y1="146"
        x2="210"
        y2="146"
        stroke="rgba(255,255,255,0.16)"
        stroke-dasharray="3 4" />
      <line
        x1="456"
        y1="146"
        x2="622"
        y2="146"
        stroke="rgba(255,255,255,0.16)"
        stroke-dasharray="3 4" />

      <!-- Left Worktrees -->
      <g class="rg-stage-anim">
        <rect
          x="14"
          y="60"
          width="142"
          height="72"
          rx="9"
          :fill="props.activeBranch === 'A' ? '#1B2B25' : '#2B2728'"
          :stroke="props.activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.14)'" />
        <text
          x="28"
          y="84"
          :fill="props.activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.55)'"
          font-size="9.5"
          font-family="DM Mono, monospace">
          WORKTREE A
        </text>
        <text x="28" y="102" fill="#FFFFFF" font-size="12" font-weight="600">branch: main</text>
        <text
          x="28"
          y="119"
          fill="rgba(255,255,255,0.65)"
          font-size="9"
          font-family="DM Mono, monospace">
          root layer
        </text>

        <rect
          x="14"
          y="160"
          width="142"
          height="72"
          rx="9"
          :fill="props.activeBranch === 'B' ? '#2E1A20' : '#2B2728'"
          :stroke="props.activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.14)'" />
        <text
          x="28"
          y="184"
          :fill="props.activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.55)'"
          font-size="9.5"
          font-family="DM Mono, monospace">
          WORKTREE B
        </text>
        <text x="28" y="202" fill="#FFFFFF" font-size="12" font-weight="600">ticket/feat/1</text>
        <text
          x="28"
          y="219"
          fill="rgba(255,255,255,0.65)"
          font-size="9"
          font-family="DM Mono, monospace">
          +3.0 MiB delta
        </text>
      </g>

      <!-- Center MVCC Layer-Lens Engine -->
      <g class="rg-stage-anim">
        <rect
          x="260"
          y="76"
          width="152"
          height="138"
          rx="12"
          fill="#231F20"
          stroke="rgba(245,158,11,0.85)" />
        <circle cx="278" cy="98" r="3.5" fill="#F59E0B" />
        <text x="288" y="102" fill="#F59E0B" font-size="11" font-weight="600">Layer-Lens MVCC</text>
        <text
          x="336"
          y="128"
          text-anchor="middle"
          fill="#FFFFFF"
          font-size="11.5"
          font-weight="600">
          Target Symbol
        </text>
        <rect
          x="276"
          y="138"
          width="120"
          height="26"
          rx="5"
          fill="#2B2728"
          stroke="rgba(255,197,0,0.55)" />
        <text
          x="336"
          y="155"
          text-anchor="middle"
          fill="#FFC500"
          font-size="10.5"
          font-family="DM Mono, monospace">
          strip_ansi
        </text>
        <text
          x="336"
          y="184"
          text-anchor="middle"
          fill="rgba(255,255,255,0.68)"
          font-size="9"
          font-family="DM Mono, monospace">
          0 cross-branch
        </text>
        <text
          x="336"
          y="198"
          text-anchor="middle"
          fill="#34D399"
          font-size="9"
          font-family="DM Mono, monospace">
          leakage ✓
        </text>

        <circle
          class="rg-pulse-node"
          cx="260"
          cy="132"
          r="3.5"
          fill="#231F20"
          :stroke="props.activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.3)'"
          stroke-width="1.5" />
        <circle
          class="rg-pulse-node"
          cx="260"
          cy="158"
          r="3.5"
          fill="#231F20"
          :stroke="props.activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.3)'"
          stroke-width="1.5" />
        <circle
          class="rg-pulse-node"
          cx="412"
          cy="132"
          r="3.5"
          fill="#231F20"
          :stroke="props.activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.3)'"
          stroke-width="1.5" />
        <circle
          class="rg-pulse-node"
          cx="412"
          cy="158"
          r="3.5"
          fill="#231F20"
          :stroke="props.activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.3)'"
          stroke-width="1.5" />
      </g>

      <!-- Right Isolated Outputs -->
      <g class="rg-stage-anim">
        <rect
          x="474"
          y="60"
          width="152"
          height="72"
          rx="9"
          :fill="props.activeBranch === 'A' ? '#1B2B25' : '#2B2728'"
          :stroke="props.activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.14)'" />
        <text
          x="488"
          y="84"
          :fill="props.activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.55)'"
          font-size="9.5"
          font-family="DM Mono, monospace">
          CALLER (main)
        </text>
        <text x="488" y="103" fill="#FFFFFF" font-size="11.5" font-weight="600">unstyle:591</text>
        <text
          x="488"
          y="119"
          fill="rgba(255,255,255,0.65)"
          font-size="9"
          font-family="DM Mono, monospace">
          src/click/termui.py
        </text>

        <rect
          x="474"
          y="160"
          width="152"
          height="72"
          rx="9"
          :fill="props.activeBranch === 'B' ? '#2E1A20' : '#2B2728'"
          :stroke="props.activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.14)'" />
        <text
          x="488"
          y="184"
          :fill="props.activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.55)'"
          font-size="9.5"
          font-family="DM Mono, monospace">
          CALLER (feature)
        </text>
        <text x="488" y="203" fill="#FFFFFF" font-size="10.5" font-weight="600">
          plain_terminal_text
        </text>
        <text
          x="488"
          y="219"
          fill="rgba(255,255,255,0.65)"
          font-size="9"
          font-family="DM Mono, monospace">
          termui.py:603
        </text>
      </g>

      <text
        x="320"
        y="268"
        text-anchor="middle"
        fill="rgba(255,255,255,0.58)"
        font-size="9.5"
        font-family="DM Mono, monospace">
        VERIFIED ON CLICK 8.1.7 · AUTO-RESOLVES BRANCH ON GIT SWITCH
      </text>

      <circle
        class="rg-packet"
        opacity="0"
        data-path="lli-in-a"
        data-dur="1.5"
        data-delay="0"
        :data-alpha="props.activeBranch === 'A' ? 1 : 0.3"
        r="3.6"
        :fill="props.activeBranch === 'A' ? '#34D399' : '#9A9596'"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="lli-out-a"
        data-dur="1.4"
        data-delay="0.55"
        :data-alpha="props.activeBranch === 'A' ? 1 : 0.3"
        r="3.6"
        :fill="props.activeBranch === 'A' ? '#34D399' : '#9A9596'"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="lli-in-b"
        data-dur="1.5"
        data-delay="0.2"
        :data-alpha="props.activeBranch === 'B' ? 1 : 0.3"
        r="3.6"
        :fill="props.activeBranch === 'B' ? '#FB7185' : '#9A9596'"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="lli-out-b"
        data-dur="1.4"
        data-delay="0.75"
        :data-alpha="props.activeBranch === 'B' ? 1 : 0.3"
        r="3.6"
        :fill="props.activeBranch === 'B' ? '#FB7185' : '#9A9596'"
        :filter="`url(#${glowId})`" />
    </svg>
  </div>

  <!-- 2. BUSINESS FLOWS & CI GATE: Declared Flow -> Live Tree-sitter Verify -> CI Gate -->
  <div v-else-if="props.kind === 'business-flows'" class="rgh-flow-interactive">
    <div v-if="!props.compact" class="rgh-flow-toolbar">
      <span class="rgh-mono rgh-flow-toolbar-meta">
        rem-graph <span style="color: #ffc500">flows check</span> · CI gate
      </span>
      <div class="rgh-wt-switcher">
        <button
          type="button"
          class="rgh-mono rgh-wt-btn"
          :class="{ 'is-a': props.activeBranch === 'A' }"
          :aria-pressed="props.activeBranch === 'A'"
          @click="emit('update:activeBranch', 'A')">
          {{ props.labels.flowVerified }}
        </button>
        <button
          type="button"
          class="rgh-mono rgh-wt-btn"
          :class="{ 'is-b': props.activeBranch === 'B' }"
          :aria-pressed="props.activeBranch === 'B'"
          @click="emit('update:activeBranch', 'B')">
          {{ props.labels.flowDrifted }}
        </button>
      </div>
    </div>

    <svg
      viewBox="0 0 640 286"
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

      <path id="bfp-in" d="M 146 142 L 194 142" stroke="#F59E0B" stroke-width="1.6" />
      <path
        id="bfp-br-a"
        d="M 326 142 L 352 142 L 352 86 L 386 86"
        :stroke="props.activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.2)'"
        :stroke-width="props.activeBranch === 'A' ? 1.8 : 1.1"
        :stroke-dasharray="props.activeBranch === 'A' ? 'none' : '4 5'" />
      <path
        id="bfp-br-b"
        d="M 326 142 L 352 142 L 352 198 L 386 198"
        :stroke="props.activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.2)'"
        :stroke-width="props.activeBranch === 'B' ? 1.8 : 1.1"
        :stroke-dasharray="props.activeBranch === 'B' ? 'none' : '4 5'" />
      <path
        id="bfp-out-a"
        d="M 508 86 L 530 86 L 530 142 L 548 142"
        :stroke="props.activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.2)'"
        :stroke-width="props.activeBranch === 'A' ? 1.8 : 1.1"
        :stroke-dasharray="props.activeBranch === 'A' ? 'none' : '4 5'" />
      <path
        id="bfp-out-b"
        d="M 508 198 L 530 198 L 530 142 L 548 142"
        :stroke="props.activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.2)'"
        :stroke-width="props.activeBranch === 'B' ? 1.8 : 1.1"
        :stroke-dasharray="props.activeBranch === 'B' ? 'none' : '4 5'" />

      <!-- Declared Flow Spec -->
      <g class="rg-stage-anim">
        <rect
          x="14"
          y="88"
          width="132"
          height="108"
          rx="9"
          fill="#2B2728"
          stroke="rgba(255,255,255,0.16)" />
        <text x="26" y="110" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">
          DECLARED FLOW
        </text>
        <rect x="24" y="120" width="112" height="19" rx="4" fill="#231F20" />
        <text x="32" y="133" fill="#FFFFFF" font-size="9" font-family="DM Mono, monospace">
          1. [entry] unstyle
        </text>
        <rect x="24" y="144" width="112" height="19" rx="4" fill="#231F20" />
        <text x="32" y="157" fill="#FFFFFF" font-size="9" font-family="DM Mono, monospace">
          2. [logic] strip_ansi
        </text>
        <rect x="24" y="168" width="112" height="19" rx="4" fill="#231F20" />
        <text
          x="32"
          y="181"
          fill="rgba(255,255,255,0.72)"
          font-size="9"
          font-family="DM Mono, monospace">
          3. [test] e2e-spec
        </text>
      </g>

      <!-- Tree-sitter Verifier -->
      <g class="rg-stage-anim">
        <rect
          x="194"
          y="96"
          width="132"
          height="92"
          rx="10"
          fill="#2B2523"
          stroke="rgba(245,158,11,0.8)" />
        <text
          x="260"
          y="122"
          text-anchor="middle"
          fill="#FFC500"
          font-size="9"
          font-family="DM Mono, monospace">
          LIVE CALL GRAPH
        </text>
        <text x="260" y="144" text-anchor="middle" fill="#FFFFFF" font-size="12" font-weight="600">
          Verify Steps
        </text>
        <text
          x="260"
          y="164"
          text-anchor="middle"
          fill="rgba(255,255,255,0.7)"
          font-size="9"
          font-family="DM Mono, monospace">
          flows + terms + check
        </text>
        <circle
          class="rg-pulse-node"
          cx="194"
          cy="142"
          r="3.5"
          fill="#231F20"
          stroke="#F59E0B"
          stroke-width="1.5" />
        <circle
          class="rg-pulse-node"
          cx="326"
          cy="142"
          r="3.5"
          fill="#231F20"
          stroke="#F59E0B"
          stroke-width="1.5" />
      </g>

      <!-- Branch outcomes -->
      <g class="rg-stage-anim">
        <rect
          x="386"
          y="56"
          width="122"
          height="60"
          rx="8"
          :fill="props.activeBranch === 'A' ? '#1B2B25' : '#2B2728'"
          :stroke="props.activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.14)'" />
        <text
          x="398"
          y="79"
          :fill="props.activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.55)'"
          font-size="9.5"
          font-family="DM Mono, monospace">
          1 → 2 ✓
        </text>
        <text x="398" y="99" fill="#FFFFFF" font-size="11" font-weight="600">Edge observed</text>

        <rect
          x="386"
          y="168"
          width="122"
          height="60"
          rx="8"
          :fill="props.activeBranch === 'B' ? '#2E1A20' : '#2B2728'"
          :stroke="props.activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.14)'" />
        <text
          x="398"
          y="191"
          :fill="props.activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.55)'"
          font-size="9.5"
          font-family="DM Mono, monospace">
          MISSING !
        </text>
        <text x="398" y="211" fill="#FFFFFF" font-size="11" font-weight="600">Symbol renamed</text>
      </g>

      <!-- CI Gate Badge -->
      <g class="rg-stage-anim">
        <rect
          x="548"
          y="102"
          width="80"
          height="80"
          rx="10"
          :fill="props.activeBranch === 'A' ? '#1B2B25' : '#2E1A20'"
          :stroke="props.activeBranch === 'A' ? '#34D399' : '#FB7185'" />
        <text
          x="588"
          y="136"
          text-anchor="middle"
          :fill="props.activeBranch === 'A' ? '#34D399' : '#FB7185'"
          font-size="12"
          font-weight="700">
          {{ props.activeBranch === "A" ? "PASS ✓" : "FAIL !" }}
        </text>
        <text
          x="588"
          y="156"
          text-anchor="middle"
          fill="rgba(255,255,255,0.72)"
          font-size="9"
          font-family="DM Mono, monospace">
          {{ props.activeBranch === "A" ? "exit 0" : "exit 1" }}
        </text>
        <circle
          class="rg-pulse-node"
          cx="548"
          cy="142"
          r="3.8"
          fill="#231F20"
          :stroke="props.activeBranch === 'A' ? '#34D399' : '#FB7185'"
          stroke-width="1.5" />
      </g>

      <text
        x="320"
        y="268"
        text-anchor="middle"
        fill="rgba(255,255,255,0.58)"
        font-size="9.5"
        font-family="DM Mono, monospace">
        REM_GRAPH_NO_DAEMON=1 · DETERMINISTIC CI FLOW &amp; CYCLE GATES
      </text>

      <circle
        class="rg-packet"
        opacity="0"
        data-path="bfp-in"
        data-dur="1.2"
        data-delay="0"
        r="3.6"
        fill="#FFC500"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="bfp-br-a"
        data-dur="1.5"
        data-delay="0.3"
        :data-alpha="props.activeBranch === 'A' ? 1 : 0.3"
        r="3.6"
        :fill="props.activeBranch === 'A' ? '#34D399' : '#9A9596'"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="bfp-out-a"
        data-dur="1.3"
        data-delay="0.8"
        :data-alpha="props.activeBranch === 'A' ? 1 : 0.3"
        r="3.6"
        :fill="props.activeBranch === 'A' ? '#34D399' : '#9A9596'"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="bfp-br-b"
        data-dur="1.5"
        data-delay="0.45"
        :data-alpha="props.activeBranch === 'B' ? 1 : 0.3"
        r="3.6"
        :fill="props.activeBranch === 'B' ? '#FB7185' : '#9A9596'"
        :filter="`url(#${glowId})`" />
      <circle
        class="rg-packet"
        opacity="0"
        data-path="bfp-out-b"
        data-dur="1.3"
        data-delay="0.95"
        :data-alpha="props.activeBranch === 'B' ? 1 : 0.3"
        r="3.6"
        :fill="props.activeBranch === 'B' ? '#FB7185' : '#9A9596'"
        :filter="`url(#${glowId})`" />
    </svg>
  </div>
</template>
