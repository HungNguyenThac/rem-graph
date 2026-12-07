<script setup lang="ts">
import { computed } from "vue";
import {
  CLI_MCP_STATION,
  DIAMOND_OUTLINE,
  DIAMOND_TRACKS,
  DRAFTING_GRID,
  FLOWS_STATION,
  LAYER_LENS_STATION,
  SHOTS,
  STATIONS,
  TERMS_STATION,
  buildAgentRobot,
  type SceneId,
} from "../blueprint/world";

const props = withDefaults(
  defineProps<{
    scene: SceneId;
    alt: string;
    caption: string;
    summary?: string;
    activeBranch?: "both" | "a" | "b";
  }>(),
  {
    summary: "",
    activeBranch: "both",
  },
);

const shot = computed(() => SHOTS[props.scene]);
const robot = computed(() =>
  buildAgentRobot(shot.value.agentAt.u, shot.value.agentAt.v, shot.value.agentAt.z ?? 0),
);
const idPrefix = computed(() => `rg-bp-${props.scene}`);
const titleId = computed(() => `${idPrefix.value}-title`);
const descId = computed(() => `${idPrefix.value}-desc`);
const isOverview = computed(() => props.scene === "overview");
const branchAOpacity = computed(() => (props.activeBranch === "b" ? 0.25 : 1));
const branchBOpacity = computed(() => (props.activeBranch === "a" ? 0.25 : 1));
</script>

<template>
  <figure class="rg-bp-figure" :data-scene="scene" :data-branch-mode="activeBranch">
    <div class="rg-bp-header">
      <div class="rg-bp-brand">
        <span class="rg-bp-mark" aria-hidden="true" />
        <span class="rg-bp-name">rem-graph</span>
        <span class="rg-bp-corpus">CLICK 8.1.7 · 874ca2bc</span>
      </div>
      <div class="rg-bp-stations" aria-hidden="true">
        <span
          v-for="st in STATIONS"
          :key="st.id"
          class="rg-bp-station-pill"
          :data-active="st.id === scene ? 'true' : 'false'">
          <span class="rg-bp-station-num">{{ st.index }}</span>
          <span class="rg-bp-station-name">{{ st.label }}</span>
        </span>
      </div>
      <span class="rg-bp-sheet">{{ shot.sheet }}</span>
    </div>

    <div class="rg-bp-stage">
      <svg
        class="rg-bp-svg"
        xmlns="http://www.w3.org/2000/svg"
        :viewBox="shot.viewBox"
        preserveAspectRatio="xMidYMid meet"
        role="img"
        :aria-label="alt"
        :aria-labelledby="`${titleId} ${descId}`">
        <title :id="titleId">{{ alt }}</title>
        <desc :id="descId">{{ summary || caption }}</desc>

        <defs>
          <marker
            :id="`${idPrefix}-arrow-emerald`"
            viewBox="0 0 10 10"
            refX="7"
            refY="5"
            markerWidth="6"
            markerHeight="6"
            orient="auto">
            <path d="M1 1.5L8.5 5L1 8.5z" fill="var(--rg-bp-emerald)" />
          </marker>
          <marker
            :id="`${idPrefix}-arrow-blue`"
            viewBox="0 0 10 10"
            refX="7"
            refY="5"
            markerWidth="6"
            markerHeight="6"
            orient="auto">
            <path d="M1 1.5L8.5 5L1 8.5z" fill="var(--rg-bp-blue)" />
          </marker>
          <marker
            :id="`${idPrefix}-arrow-amber`"
            viewBox="0 0 10 10"
            refX="7"
            refY="5"
            markerWidth="6"
            markerHeight="6"
            orient="auto">
            <path d="M1 1.5L8.5 5L1 8.5z" fill="var(--rg-bp-amber)" />
          </marker>
          <marker
            :id="`${idPrefix}-arrow-slate`"
            viewBox="0 0 10 10"
            refX="7"
            refY="5"
            markerWidth="5.5"
            markerHeight="5.5"
            orient="auto">
            <path d="M1 1.5L8.5 5L1 8.5z" fill="var(--rg-bp-ink-soft)" />
          </marker>
        </defs>

        <!-- Drafting paper surface & 30-degree isometric grid -->
        <rect x="-1200" y="-900" width="2400" height="1800" fill="var(--rg-bp-paper)" />
        <path
          :d="DRAFTING_GRID.minor"
          stroke="var(--rg-bp-grid-minor)"
          stroke-width="0.9"
          fill="none" />
        <path
          :d="DRAFTING_GRID.major"
          stroke="var(--rg-bp-grid-major)"
          stroke-width="1.05"
          fill="none" />

        <!-- Shared 4-station diamond map perimeter (map routes, not call edges) -->
        <g class="rg-bp-tracks" data-layer="diamond-routes">
          <polygon
            :points="DIAMOND_OUTLINE"
            fill="var(--rg-bp-diamond-fill)"
            stroke="var(--rg-bp-track)"
            stroke-width="1.35"
            stroke-dasharray="6 5" />
          <polyline
            v-for="track in DIAMOND_TRACKS"
            :key="track.id"
            :points="track.points"
            fill="none"
            stroke="var(--rg-bp-track-strong)"
            stroke-width="2"
            stroke-dasharray="8 6" />
        </g>

        <!-- ================= STATION 1: TERMS (-12, +12) ================= -->
        <g data-station="terms" :opacity="shot.spotlight.terms">
          <polygon
            :points="TERMS_STATION.pad"
            fill="var(--rg-bp-pad-emerald)"
            stroke="var(--rg-bp-emerald-border)"
            stroke-width="1.2"
            stroke-dasharray="5 4" />
          <polygon
            :points="TERMS_STATION.targetPad"
            fill="var(--rg-bp-pad-neutral)"
            stroke="var(--rg-bp-pad-stroke)"
            stroke-width="1.1" />

          <!-- Query arrows -->
          <polyline
            :points="TERMS_STATION.arrowIn"
            fill="none"
            stroke="var(--rg-bp-emerald)"
            stroke-width="2.2"
            stroke-dasharray="5 3.5"
            :marker-end="`url(#${idPrefix}-arrow-emerald)`" />
          <polyline
            :points="TERMS_STATION.arrowOut"
            fill="none"
            stroke="var(--rg-bp-emerald)"
            stroke-width="2.4"
            stroke-dasharray="5 3.5"
            :marker-end="`url(#${idPrefix}-arrow-emerald)`" />

          <!-- Packet cubes -->
          <g>
            <polygon
              :points="TERMS_STATION.packetIn.left"
              fill="var(--rg-bp-em-left)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.8"
              stroke-linejoin="round" />
            <polygon
              :points="TERMS_STATION.packetIn.right"
              fill="var(--rg-bp-em-right)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.8"
              stroke-linejoin="round" />
            <polygon
              :points="TERMS_STATION.packetIn.top"
              fill="var(--rg-bp-em-top)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.8"
              stroke-linejoin="round" />
          </g>
          <g>
            <polygon
              :points="TERMS_STATION.packetOut.left"
              fill="var(--rg-bp-em-left)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.8"
              stroke-linejoin="round" />
            <polygon
              :points="TERMS_STATION.packetOut.right"
              fill="var(--rg-bp-em-right)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.8"
              stroke-linejoin="round" />
            <polygon
              :points="TERMS_STATION.packetOut.top"
              fill="var(--rg-bp-em-top)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.8"
              stroke-linejoin="round" />
          </g>

          <!-- Target symbol stack: strip_ansi -->
          <g>
            <polygon
              v-if="TERMS_STATION.targetPlinth.shadow"
              :points="TERMS_STATION.targetPlinth.shadow"
              fill="var(--rg-bp-shadow)" />
            <polygon
              :points="TERMS_STATION.targetPlinth.left"
              fill="var(--rg-bp-plinth-left)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="1"
              stroke-linejoin="round" />
            <polygon
              :points="TERMS_STATION.targetPlinth.right"
              fill="var(--rg-bp-plinth-right)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="1"
              stroke-linejoin="round" />
            <polygon
              :points="TERMS_STATION.targetPlinth.top"
              fill="var(--rg-bp-plinth-top)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="1"
              stroke-linejoin="round" />
            <polygon
              :points="TERMS_STATION.targetBody.left"
              fill="var(--rg-bp-neutral-left)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="TERMS_STATION.targetBody.right"
              fill="var(--rg-bp-neutral-right)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="TERMS_STATION.targetBody.top"
              fill="var(--rg-bp-neutral-top)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="TERMS_STATION.targetCap.left"
              fill="var(--rg-bp-em-left)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="TERMS_STATION.targetCap.right"
              fill="var(--rg-bp-em-right)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="TERMS_STATION.targetCap.top"
              fill="var(--rg-bp-em-top)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
          </g>

          <!-- Hexagonal Terms Gate -->
          <g>
            <ellipse
              v-for="(ring, idx) in TERMS_STATION.gate.rings"
              :key="idx"
              :cx="ring.cx"
              :cy="ring.cy"
              :rx="ring.rx"
              :ry="ring.ry"
              fill="none"
              stroke="var(--rg-bp-emerald-bright)"
              stroke-width="1.2"
              :opacity="ring.opacity" />
            <polygon :points="TERMS_STATION.gate.shadow" fill="var(--rg-bp-shadow)" />
            <polygon
              v-for="(side, idx) in TERMS_STATION.gate.sides"
              :key="idx"
              :points="side"
              :fill="idx % 2 === 0 ? 'var(--rg-bp-em-left)' : 'var(--rg-bp-em-right)'"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="1.1"
              stroke-linejoin="round" />
            <polygon
              :points="TERMS_STATION.gate.top"
              fill="var(--rg-bp-em-pale)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="1.1"
              stroke-linejoin="round" />
            <polygon
              :points="TERMS_STATION.gate.innerTop"
              fill="var(--rg-bp-emerald-glass)"
              stroke="var(--rg-bp-emerald)"
              stroke-width="1.2"
              stroke-linejoin="round" />
          </g>

          <!-- Station 1 labels -->
          <g v-if="!isOverview">
            <g
              :transform="`translate(${TERMS_STATION.labels.query.x}, ${TERMS_STATION.labels.query.y})`">
              <rect
                x="-82"
                y="-12"
                width="164"
                height="22"
                rx="5"
                fill="var(--rg-bp-tag-bg)"
                stroke="var(--rg-bp-emerald)"
                stroke-width="1.05" />
              <text
                x="0"
                y="3"
                text-anchor="middle"
                class="rg-bp-sans"
                font-size="10.5"
                font-weight="600"
                fill="var(--rg-bp-ink)">
                “plain terminal output”
              </text>
            </g>
            <g
              :transform="`translate(${TERMS_STATION.labels.gate.x}, ${TERMS_STATION.labels.gate.y})`">
              <rect
                x="-46"
                y="-11"
                width="92"
                height="21"
                rx="5"
                fill="var(--rg-bp-emerald-soft)"
                stroke="var(--rg-bp-emerald)"
                stroke-width="1.05" />
              <text
                x="0"
                y="3"
                text-anchor="middle"
                class="rg-bp-mono"
                font-size="9.5"
                font-weight="700"
                fill="var(--rg-bp-emerald-strong)">
                TERMS GATE
              </text>
            </g>
            <g
              :transform="`translate(${TERMS_STATION.labels.gateSub.x}, ${TERMS_STATION.labels.gateSub.y})`">
              <rect
                x="-64"
                y="-10"
                width="128"
                height="20"
                rx="5"
                fill="var(--rg-bp-tag-bg)"
                stroke="var(--rg-bp-emerald-border)"
                stroke-width="1" />
              <text
                x="0"
                y="3.5"
                text-anchor="middle"
                class="rg-bp-mono"
                font-size="9.2"
                font-weight="600"
                fill="var(--rg-bp-emerald-strong)">
                terms.json · A + B
              </text>
            </g>
            <g
              :transform="`translate(${TERMS_STATION.labels.target.x}, ${TERMS_STATION.labels.target.y})`">
              <rect
                x="-48"
                y="-12"
                width="96"
                height="23"
                rx="5"
                fill="var(--rg-bp-badge-dark-bg)"
                stroke="var(--rg-bp-emerald)"
                stroke-width="1.1" />
              <text
                x="0"
                y="3.5"
                text-anchor="middle"
                class="rg-bp-mono"
                font-size="11.5"
                font-weight="700"
                fill="var(--rg-bp-badge-dark-accent)">
                strip_ansi
              </text>
            </g>
            <g
              :transform="`translate(${TERMS_STATION.labels.targetFile.x}, ${TERMS_STATION.labels.targetFile.y})`">
              <rect
                x="-82"
                y="-10"
                width="164"
                height="20"
                rx="5"
                fill="var(--rg-bp-tag-bg)"
                stroke="var(--rg-bp-pad-stroke)"
                stroke-width="1" />
              <text
                x="0"
                y="3.5"
                text-anchor="middle"
                class="rg-bp-mono"
                font-size="9.2"
                font-weight="600"
                fill="var(--rg-bp-ink)">
                src/click/_compat.py:485
              </text>
            </g>
          </g>
        </g>

        <!-- ================= STATION 2: FLOWS (-12, -12) ================= -->
        <g data-station="flows" :opacity="shot.spotlight.flows">
          <polygon
            :points="FLOWS_STATION.pad"
            fill="var(--rg-bp-pad-amber)"
            stroke="var(--rg-bp-amber-border)"
            stroke-width="1.2"
            stroke-dasharray="5 4" />
          <polygon
            :points="FLOWS_STATION.step1Pad"
            fill="var(--rg-bp-pad-blue)"
            stroke="var(--rg-bp-blue-border)"
            stroke-width="1.1" />
          <polygon
            :points="FLOWS_STATION.step2Pad"
            fill="var(--rg-bp-pad-neutral)"
            stroke="var(--rg-bp-pad-stroke)"
            stroke-width="1.1" />

          <!-- Step 1: [entry] unstyle -->
          <g>
            <polygon
              v-if="FLOWS_STATION.step1Base.shadow"
              :points="FLOWS_STATION.step1Base.shadow"
              fill="var(--rg-bp-shadow)" />
            <polygon
              :points="FLOWS_STATION.step1Base.left"
              fill="var(--rg-bp-plinth-left)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.step1Base.right"
              fill="var(--rg-bp-plinth-right)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.step1Base.top"
              fill="var(--rg-bp-plinth-top)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.step1Body.left"
              fill="var(--rg-bp-bl-left)"
              stroke="var(--rg-bp-bl-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.step1Body.right"
              fill="var(--rg-bp-bl-right)"
              stroke="var(--rg-bp-bl-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.step1Body.top"
              fill="var(--rg-bp-bl-top)"
              stroke="var(--rg-bp-bl-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
          </g>

          <!-- Worktree A observed bridge 1 -> 2 -->
          <g data-branch="a">
            <polygon
              :points="FLOWS_STATION.bridgeDeckA.left"
              fill="var(--rg-bp-em-left)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.9"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.bridgeDeckA.right"
              fill="var(--rg-bp-em-right)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.9"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.bridgeDeckA.top"
              fill="var(--rg-bp-em-pale)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.9"
              stroke-linejoin="round" />
            <polyline
              :points="FLOWS_STATION.edgeA"
              fill="none"
              stroke="var(--rg-bp-emerald)"
              stroke-width="2.5"
              :marker-end="`url(#${idPrefix}-arrow-emerald)`" />
          </g>

          <!-- Worktree B absent direct call edge (amber gap) -->
          <g data-branch="b">
            <polyline
              :points="FLOWS_STATION.edgeBLeft"
              fill="none"
              stroke="var(--rg-bp-amber)"
              stroke-width="2.1"
              stroke-dasharray="4 3" />
            <polyline
              :points="FLOWS_STATION.edgeBRight"
              fill="none"
              stroke="var(--rg-bp-amber)"
              stroke-width="2.1"
              stroke-dasharray="4 3"
              :marker-end="`url(#${idPrefix}-arrow-amber)`" />
            <circle
              :cx="FLOWS_STATION.gapMarkerB.x"
              :cy="FLOWS_STATION.gapMarkerB.y"
              r="9"
              fill="var(--rg-bp-amber-soft)"
              stroke="var(--rg-bp-amber)"
              stroke-width="1.4" />
            <path
              :d="`M${FLOWS_STATION.gapMarkerB.x - 3.5} ${FLOWS_STATION.gapMarkerB.y - 3.5}L${FLOWS_STATION.gapMarkerB.x + 3.5} ${FLOWS_STATION.gapMarkerB.y + 3.5}M${FLOWS_STATION.gapMarkerB.x + 3.5} ${FLOWS_STATION.gapMarkerB.y - 3.5}L${FLOWS_STATION.gapMarkerB.x - 3.5} ${FLOWS_STATION.gapMarkerB.y + 3.5}`"
              stroke="var(--rg-bp-amber-strong)"
              stroke-width="1.6"
              stroke-linecap="round" />
          </g>

          <!-- Step 2: [logic] strip_ansi -->
          <g>
            <polygon
              v-if="FLOWS_STATION.step2Base.shadow"
              :points="FLOWS_STATION.step2Base.shadow"
              fill="var(--rg-bp-shadow)" />
            <polygon
              :points="FLOWS_STATION.step2Base.left"
              fill="var(--rg-bp-plinth-left)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.step2Base.right"
              fill="var(--rg-bp-plinth-right)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.step2Base.top"
              fill="var(--rg-bp-plinth-top)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.step2Body.left"
              fill="var(--rg-bp-core-left)"
              stroke="var(--rg-bp-core-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.step2Body.right"
              fill="var(--rg-bp-core-right)"
              stroke="var(--rg-bp-core-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.step2Body.top"
              fill="var(--rg-bp-core-top)"
              stroke="var(--rg-bp-core-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.step2Cap.left"
              fill="var(--rg-bp-em-left)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.9"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.step2Cap.right"
              fill="var(--rg-bp-em-right)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.9"
              stroke-linejoin="round" />
            <polygon
              :points="FLOWS_STATION.step2Cap.top"
              fill="var(--rg-bp-em-top)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.9"
              stroke-linejoin="round" />
          </g>

          <!-- Station 2 labels -->
          <g v-if="!isOverview">
            <g
              :transform="`translate(${FLOWS_STATION.labels.flowTitle.x}, ${FLOWS_STATION.labels.flowTitle.y})`">
              <rect
                x="-66"
                y="-11"
                width="132"
                height="21"
                rx="5"
                fill="var(--rg-bp-tag-bg)"
                stroke="var(--rg-bp-pad-stroke)"
                stroke-width="1" />
              <text
                x="0"
                y="3"
                text-anchor="middle"
                class="rg-bp-mono"
                font-size="9.4"
                font-weight="700"
                fill="var(--rg-bp-ink)">
                FLOW · plain-output
              </text>
            </g>
            <g
              :transform="`translate(${FLOWS_STATION.labels.step1.x}, ${FLOWS_STATION.labels.step1.y})`">
              <rect
                x="-74"
                y="-11"
                width="148"
                height="21"
                rx="5"
                fill="var(--rg-bp-blue-soft)"
                stroke="var(--rg-bp-blue)"
                stroke-width="1.05" />
              <text
                x="0"
                y="3"
                text-anchor="middle"
                class="rg-bp-mono"
                font-size="9.5"
                font-weight="700"
                fill="var(--rg-bp-blue-strong)">
                1. [entry] unstyle:591
              </text>
            </g>
            <g
              :transform="`translate(${FLOWS_STATION.labels.step2.x}, ${FLOWS_STATION.labels.step2.y})`">
              <rect
                x="-76"
                y="-11"
                width="152"
                height="22"
                rx="5"
                fill="var(--rg-bp-badge-dark-bg)"
                stroke="var(--rg-bp-emerald)"
                stroke-width="1.05" />
              <text
                x="0"
                y="3.5"
                text-anchor="middle"
                class="rg-bp-mono"
                font-size="9.5"
                font-weight="700"
                fill="var(--rg-bp-badge-dark-accent)">
                2. [logic] strip_ansi:485
              </text>
            </g>
            <g
              :transform="`translate(${FLOWS_STATION.labels.observedA.x}, ${FLOWS_STATION.labels.observedA.y})`">
              <rect
                x="-70"
                y="-10"
                width="140"
                height="20"
                rx="5"
                fill="var(--rg-bp-emerald-soft)"
                stroke="var(--rg-bp-emerald)"
                stroke-width="1" />
              <text
                x="0"
                y="3.5"
                text-anchor="middle"
                class="rg-bp-mono"
                font-size="9.2"
                font-weight="700"
                fill="var(--rg-bp-emerald-strong)">
                A · Observed: 1 → 2
              </text>
            </g>
            <g
              :transform="`translate(${FLOWS_STATION.labels.missingB.x}, ${FLOWS_STATION.labels.missingB.y})`">
              <rect
                x="-76"
                y="-10"
                width="152"
                height="20"
                rx="5"
                fill="var(--rg-bp-amber-soft)"
                stroke="var(--rg-bp-amber)"
                stroke-width="1" />
              <text
                x="0"
                y="3.5"
                text-anchor="middle"
                class="rg-bp-mono"
                font-size="9.2"
                font-weight="700"
                fill="var(--rg-bp-amber-strong)">
                B · no direct 1 → 2 edge
              </text>
            </g>
          </g>
        </g>

        <!-- ================= STATION 3: LAYER-LENS (+12, -12) ================= -->
        <g data-station="layer-lens" :opacity="shot.spotlight['layer-lens']">
          <polygon
            :points="LAYER_LENS_STATION.pad"
            fill="var(--rg-bp-pad-neutral)"
            stroke="var(--rg-bp-pad-stroke)"
            stroke-width="1.2"
            stroke-dasharray="5 4" />
          <polygon
            :points="LAYER_LENS_STATION.callerPadA"
            fill="var(--rg-bp-pad-blue)"
            stroke="var(--rg-bp-blue-border)"
            stroke-width="1.1" />
          <polygon
            :points="LAYER_LENS_STATION.targetPad"
            fill="var(--rg-bp-pad-neutral)"
            stroke="var(--rg-bp-pad-stroke)"
            stroke-width="1.1" />

          <!-- Branch A (main) caller & edge -->
          <g data-branch="a" :opacity="branchAOpacity">
            <polyline
              :points="LAYER_LENS_STATION.edgeA"
              fill="none"
              stroke="var(--rg-bp-blue)"
              stroke-width="2.2"
              stroke-dasharray="5 3.5"
              :marker-end="`url(#${idPrefix}-arrow-blue)`" />
            <polygon
              v-if="LAYER_LENS_STATION.callerA.shadow"
              :points="LAYER_LENS_STATION.callerA.shadow"
              fill="var(--rg-bp-shadow)" />
            <polygon
              :points="LAYER_LENS_STATION.callerA.left"
              fill="var(--rg-bp-bl-left)"
              stroke="var(--rg-bp-bl-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="LAYER_LENS_STATION.callerA.right"
              fill="var(--rg-bp-bl-right)"
              stroke="var(--rg-bp-bl-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="LAYER_LENS_STATION.callerA.top"
              fill="var(--rg-bp-bl-top)"
              stroke="var(--rg-bp-bl-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
          </g>

          <!-- Shared unchanged target: strip_ansi (_compat.py:485) -->
          <g data-branch="shared">
            <polygon
              v-if="LAYER_LENS_STATION.targetPlinth.shadow"
              :points="LAYER_LENS_STATION.targetPlinth.shadow"
              fill="var(--rg-bp-shadow)" />
            <polygon
              :points="LAYER_LENS_STATION.targetPlinth.left"
              fill="var(--rg-bp-plinth-left)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="LAYER_LENS_STATION.targetPlinth.right"
              fill="var(--rg-bp-plinth-right)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="LAYER_LENS_STATION.targetPlinth.top"
              fill="var(--rg-bp-plinth-top)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="LAYER_LENS_STATION.targetBody.left"
              fill="var(--rg-bp-core-left)"
              stroke="var(--rg-bp-core-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="LAYER_LENS_STATION.targetBody.right"
              fill="var(--rg-bp-core-right)"
              stroke="var(--rg-bp-core-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="LAYER_LENS_STATION.targetBody.top"
              fill="var(--rg-bp-core-top)"
              stroke="var(--rg-bp-core-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="LAYER_LENS_STATION.targetCap.left"
              fill="var(--rg-bp-em-left)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="LAYER_LENS_STATION.targetCap.right"
              fill="var(--rg-bp-em-right)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="LAYER_LENS_STATION.targetCap.top"
              fill="var(--rg-bp-em-top)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
          </g>

          <!-- Branch B elevated emerald glass Layer-Lens overlay -->
          <g data-branch="b" :opacity="branchBOpacity">
            <line
              v-for="(ray, idx) in LAYER_LENS_STATION.dropRays"
              :key="idx"
              :x1="ray.top.x"
              :y1="ray.top.y"
              :x2="ray.bottom.x"
              :y2="ray.bottom.y"
              stroke="var(--rg-bp-emerald-bright)"
              stroke-width="1.15"
              stroke-dasharray="3.5 2.5"
              opacity="0.6" />
            <polygon :points="LAYER_LENS_STATION.lensShadow" fill="var(--rg-bp-emerald-shadow)" />
            <polygon
              :points="LAYER_LENS_STATION.lensGlass"
              fill="var(--rg-bp-emerald-glass)"
              stroke="var(--rg-bp-emerald)"
              stroke-width="1.5"
              stroke-linejoin="round" />
            <line
              :x1="LAYER_LENS_STATION.lensSheen.a.x"
              :y1="LAYER_LENS_STATION.lensSheen.a.y"
              :x2="LAYER_LENS_STATION.lensSheen.b.x"
              :y2="LAYER_LENS_STATION.lensSheen.b.y"
              stroke="var(--rg-bp-glass-sheen)"
              stroke-width="1.4"
              stroke-linecap="round" />
            <polygon
              :points="LAYER_LENS_STATION.callerB.left"
              fill="var(--rg-bp-em-left)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="LAYER_LENS_STATION.callerB.right"
              fill="var(--rg-bp-em-right)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="LAYER_LENS_STATION.callerB.top"
              fill="var(--rg-bp-em-pale)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polyline
              :points="LAYER_LENS_STATION.edgeB"
              fill="none"
              stroke="var(--rg-bp-emerald)"
              stroke-width="2.5"
              stroke-dasharray="6 3.5"
              :marker-end="`url(#${idPrefix}-arrow-emerald)`" />
            <polygon
              :points="LAYER_LENS_STATION.packetB.left"
              fill="var(--rg-bp-em-left)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.8"
              stroke-linejoin="round" />
            <polygon
              :points="LAYER_LENS_STATION.packetB.right"
              fill="var(--rg-bp-em-right)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.8"
              stroke-linejoin="round" />
            <polygon
              :points="LAYER_LENS_STATION.packetB.top"
              fill="var(--rg-bp-em-top)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.8"
              stroke-linejoin="round" />
          </g>

          <!-- Station 3 labels -->
          <g v-if="!isOverview">
            <g
              data-branch="b"
              :opacity="branchBOpacity"
              :transform="`translate(${LAYER_LENS_STATION.labels.branchB.x}, ${LAYER_LENS_STATION.labels.branchB.y})`">
              <rect
                x="-116"
                y="-11"
                width="232"
                height="21"
                rx="5"
                fill="var(--rg-bp-emerald-soft)"
                stroke="var(--rg-bp-emerald)"
                stroke-width="1.05" />
              <text
                x="0"
                y="3"
                text-anchor="middle"
                class="rg-bp-mono"
                font-size="9.4"
                font-weight="700"
                fill="var(--rg-bp-emerald-strong)">
                B · Layer-Lens: plain_terminal_text:603
              </text>
            </g>
            <g
              data-branch="a"
              :opacity="branchAOpacity"
              :transform="`translate(${LAYER_LENS_STATION.labels.branchA.x}, ${LAYER_LENS_STATION.labels.branchA.y})`">
              <rect
                x="-76"
                y="-10"
                width="152"
                height="20"
                rx="5"
                fill="var(--rg-bp-blue-soft)"
                stroke="var(--rg-bp-blue)"
                stroke-width="1.05" />
              <text
                x="0"
                y="3.5"
                text-anchor="middle"
                class="rg-bp-mono"
                font-size="9.4"
                font-weight="700"
                fill="var(--rg-bp-blue-strong)">
                A · main: unstyle:591
              </text>
            </g>
            <g
              data-branch="shared"
              :transform="`translate(${LAYER_LENS_STATION.labels.targetTag.x}, ${LAYER_LENS_STATION.labels.targetTag.y})`">
              <rect
                x="-66"
                y="-11"
                width="132"
                height="21"
                rx="5"
                fill="var(--rg-bp-badge-dark-bg)"
                stroke="var(--rg-bp-emerald)"
                stroke-width="1.05" />
              <text
                x="0"
                y="3"
                text-anchor="middle"
                class="rg-bp-mono"
                font-size="9.2"
                font-weight="700"
                fill="var(--rg-bp-badge-dark-accent)">
                SAME TARGET · A + B
              </text>
            </g>
            <g
              data-branch="shared"
              :transform="`translate(${LAYER_LENS_STATION.labels.targetFile.x}, ${LAYER_LENS_STATION.labels.targetFile.y})`">
              <rect
                x="-86"
                y="-10"
                width="172"
                height="20"
                rx="5"
                fill="var(--rg-bp-tag-bg)"
                stroke="var(--rg-bp-pad-stroke)"
                stroke-width="1" />
              <text
                x="0"
                y="3.5"
                text-anchor="middle"
                class="rg-bp-mono"
                font-size="9.2"
                font-weight="700"
                fill="var(--rg-bp-ink)">
                strip_ansi (_compat.py:485)
              </text>
            </g>
          </g>
        </g>

        <!-- ================= STATION 4: CLI / MCP (+12, +12) ================= -->
        <g data-station="overview" :opacity="shot.spotlight.overview">
          <polygon
            :points="CLI_MCP_STATION.pad"
            fill="var(--rg-bp-pad-emerald)"
            stroke="var(--rg-bp-emerald-border)"
            stroke-width="1.2"
            stroke-dasharray="5 4" />
          <polygon
            :points="CLI_MCP_STATION.cliPad"
            fill="var(--rg-bp-pad-neutral)"
            stroke="var(--rg-bp-pad-stroke)"
            stroke-width="1.1" />
          <polygon
            :points="CLI_MCP_STATION.mcpPad"
            fill="var(--rg-bp-pad-blue)"
            stroke="var(--rg-bp-blue-border)"
            stroke-width="1.1" />

          <!-- Exit arrows from agent to CLI and MCP -->
          <polyline
            :points="CLI_MCP_STATION.cliEdge"
            fill="none"
            stroke="var(--rg-bp-emerald)"
            stroke-width="2.2"
            stroke-dasharray="5 3.5"
            :marker-end="`url(#${idPrefix}-arrow-emerald)`" />
          <polyline
            :points="CLI_MCP_STATION.mcpEdge"
            fill="none"
            stroke="var(--rg-bp-blue)"
            stroke-width="2.2"
            stroke-dasharray="5 3.5"
            :marker-end="`url(#${idPrefix}-arrow-blue)`" />

          <!-- CLI Terminal Terminal Block -->
          <g>
            <polygon
              v-if="CLI_MCP_STATION.cliBase.shadow"
              :points="CLI_MCP_STATION.cliBase.shadow"
              fill="var(--rg-bp-shadow)" />
            <polygon
              :points="CLI_MCP_STATION.cliBase.left"
              fill="var(--rg-bp-plinth-left)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="CLI_MCP_STATION.cliBase.right"
              fill="var(--rg-bp-plinth-right)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="CLI_MCP_STATION.cliBase.top"
              fill="var(--rg-bp-plinth-top)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="CLI_MCP_STATION.cliBody.left"
              fill="var(--rg-bp-core-left)"
              stroke="var(--rg-bp-core-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="CLI_MCP_STATION.cliBody.right"
              fill="var(--rg-bp-core-right)"
              stroke="var(--rg-bp-core-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="CLI_MCP_STATION.cliBody.top"
              fill="var(--rg-bp-core-top)"
              stroke="var(--rg-bp-core-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
          </g>

          <!-- MCP Protocol Block -->
          <g>
            <polygon
              v-if="CLI_MCP_STATION.mcpBase.shadow"
              :points="CLI_MCP_STATION.mcpBase.shadow"
              fill="var(--rg-bp-shadow)" />
            <polygon
              :points="CLI_MCP_STATION.mcpBase.left"
              fill="var(--rg-bp-plinth-left)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="CLI_MCP_STATION.mcpBase.right"
              fill="var(--rg-bp-plinth-right)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="CLI_MCP_STATION.mcpBase.top"
              fill="var(--rg-bp-plinth-top)"
              stroke="var(--rg-bp-block-stroke)"
              stroke-width="0.95"
              stroke-linejoin="round" />
            <polygon
              :points="CLI_MCP_STATION.mcpBody.left"
              fill="var(--rg-bp-bl-left)"
              stroke="var(--rg-bp-bl-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="CLI_MCP_STATION.mcpBody.right"
              fill="var(--rg-bp-bl-right)"
              stroke="var(--rg-bp-bl-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="CLI_MCP_STATION.mcpBody.top"
              fill="var(--rg-bp-bl-top)"
              stroke="var(--rg-bp-bl-stroke)"
              stroke-width="1.05"
              stroke-linejoin="round" />
            <polygon
              :points="CLI_MCP_STATION.mcpCap.left"
              fill="var(--rg-bp-em-left)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.9"
              stroke-linejoin="round" />
            <polygon
              :points="CLI_MCP_STATION.mcpCap.right"
              fill="var(--rg-bp-em-right)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.9"
              stroke-linejoin="round" />
            <polygon
              :points="CLI_MCP_STATION.mcpCap.top"
              fill="var(--rg-bp-em-top)"
              stroke="var(--rg-bp-em-stroke)"
              stroke-width="0.9"
              stroke-linejoin="round" />
          </g>
        </g>

        <!-- Wide Overview Callouts (Station 4 frames all 4 fixed stations simultaneously) -->
        <g v-if="isOverview" class="rg-bp-overview-callouts">
          <g
            v-for="st in STATIONS"
            :key="st.id"
            :transform="`translate(${st.center.x}, ${st.center.y - 108})`">
            <rect
              x="-94"
              y="-20"
              width="188"
              height="40"
              rx="8"
              :fill="st.id === 'overview' ? 'var(--rg-bp-badge-dark-bg)' : 'var(--rg-bp-tag-bg)'"
              :stroke="st.id === 'overview' ? 'var(--rg-bp-emerald)' : 'var(--rg-bp-pad-stroke)'"
              stroke-width="1.8" />
            <text
              x="0"
              y="6"
              text-anchor="middle"
              class="rg-bp-mono"
              font-size="20"
              font-weight="700"
              :fill="st.id === 'overview' ? 'var(--rg-bp-badge-dark-accent)' : 'var(--rg-bp-ink)'">
              {{ st.index }} · {{ st.label }}
            </text>
          </g>

          <!-- Sub-labels for CLI & MCP exits in wide view -->
          <g
            :transform="`translate(${CLI_MCP_STATION.labels.cliCmd.x - 135}, ${CLI_MCP_STATION.labels.cliCmd.y + 42})`">
            <rect
              x="-158"
              y="-17"
              width="316"
              height="34"
              rx="7"
              fill="var(--rg-bp-tag-bg)"
              stroke="var(--rg-bp-emerald)"
              stroke-width="1.5" />
            <text
              x="0"
              y="5"
              text-anchor="middle"
              class="rg-bp-mono"
              font-size="16"
              font-weight="700"
              fill="var(--rg-bp-emerald-strong)">
              CLI: flows show plain-output -p B
            </text>
          </g>
          <g
            :transform="`translate(${CLI_MCP_STATION.labels.mcpTool.x + 135}, ${CLI_MCP_STATION.labels.mcpTool.y + 42})`">
            <rect
              x="-148"
              y="-17"
              width="296"
              height="34"
              rx="7"
              fill="var(--rg-bp-blue-soft)"
              stroke="var(--rg-bp-blue)"
              stroke-width="1.5" />
            <text
              x="0"
              y="5"
              text-anchor="middle"
              class="rg-bp-mono"
              font-size="16"
              font-weight="700"
              fill="var(--rg-bp-blue-strong)">
              MCP: rem_graph_flow (plain-output)
            </text>
          </g>
        </g>

        <!-- Isometric Agent Robot positioned at the active station -->
        <g data-layer="agent-robot">
          <polygon
            v-if="robot.base.shadow"
            :points="robot.base.shadow"
            fill="var(--rg-bp-shadow)" />
          <polygon
            :points="robot.base.left"
            fill="var(--rg-bp-core-left)"
            stroke="var(--rg-bp-core-stroke)"
            stroke-width="0.9"
            stroke-linejoin="round" />
          <polygon
            :points="robot.base.right"
            fill="var(--rg-bp-core-right)"
            stroke="var(--rg-bp-core-stroke)"
            stroke-width="0.9"
            stroke-linejoin="round" />
          <polygon
            :points="robot.base.top"
            fill="var(--rg-bp-core-top)"
            stroke="var(--rg-bp-core-stroke)"
            stroke-width="0.9"
            stroke-linejoin="round" />
          <polygon
            :points="robot.chassis.left"
            fill="var(--rg-bp-neutral-left)"
            stroke="var(--rg-bp-block-stroke)"
            stroke-width="0.95"
            stroke-linejoin="round" />
          <polygon
            :points="robot.chassis.right"
            fill="var(--rg-bp-neutral-right)"
            stroke="var(--rg-bp-block-stroke)"
            stroke-width="0.95"
            stroke-linejoin="round" />
          <polygon
            :points="robot.chassis.top"
            fill="var(--rg-bp-neutral-top)"
            stroke="var(--rg-bp-block-stroke)"
            stroke-width="0.95"
            stroke-linejoin="round" />
          <polygon
            :points="robot.visor.left"
            fill="var(--rg-bp-em-right)"
            stroke="var(--rg-bp-em-stroke)"
            stroke-width="0.85"
            stroke-linejoin="round" />
          <polygon
            :points="robot.visor.right"
            fill="var(--rg-bp-em-left)"
            stroke="var(--rg-bp-em-stroke)"
            stroke-width="0.85"
            stroke-linejoin="round" />
          <polygon
            :points="robot.visor.top"
            fill="var(--rg-bp-core-top)"
            stroke="var(--rg-bp-em-stroke)"
            stroke-width="0.85"
            stroke-linejoin="round" />
          <polygon
            :points="robot.beacon.left"
            fill="var(--rg-bp-em-left)"
            stroke="var(--rg-bp-em-stroke)"
            stroke-width="0.9"
            stroke-linejoin="round" />
          <polygon
            :points="robot.beacon.right"
            fill="var(--rg-bp-em-right)"
            stroke="var(--rg-bp-em-stroke)"
            stroke-width="0.9"
            stroke-linejoin="round" />
          <polygon
            :points="robot.beacon.top"
            fill="var(--rg-bp-em-top)"
            stroke="var(--rg-bp-em-stroke)"
            stroke-width="0.9"
            stroke-linejoin="round" />
        </g>
      </svg>
    </div>

    <figcaption class="rg-bp-caption">{{ caption }}</figcaption>
  </figure>
</template>
