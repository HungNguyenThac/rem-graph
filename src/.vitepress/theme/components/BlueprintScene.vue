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
  STATION_LABELS,
  TERMS_STATION,
  buildAgentRobot,
  type BlueprintLabelSpec,
  type SceneId,
} from "../blueprint/world";
import { branchVisibility, type BranchDisplayMode } from "../blueprint/layerLensCompare";
import BlueprintLabel from "./BlueprintLabel.vue";
import IsoBox from "./IsoBox.vue";

const props = withDefaults(
  defineProps<{
    scene: SceneId;
    alt: string;
    caption: string;
    summary?: string;
    activeBranch?: BranchDisplayMode;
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
const hasSummary = computed(() => props.summary.trim().length > 0);
const visibility = computed(() => branchVisibility(props.activeBranch));
const showBranchA = computed(() => visibility.value.showA);
const showBranchB = computed(() => visibility.value.showB);

function visibleLabels(labels: readonly BlueprintLabelSpec[]): BlueprintLabelSpec[] {
  return labels.filter((label) => {
    if (label.branch === "a") return showBranchA.value;
    if (label.branch === "b") return showBranchB.value;
    return true;
  });
}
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
        :aria-labelledby="titleId"
        :aria-describedby="hasSummary ? descId : undefined">
        <title :id="titleId">{{ alt }}</title>
        <desc v-if="hasSummary" :id="descId">{{ summary }}</desc>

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

          <IsoBox :box="TERMS_STATION.packetIn" tone="emerald" :stroke-width="0.8" />
          <IsoBox :box="TERMS_STATION.packetOut" tone="emerald" :stroke-width="0.8" />

          <!-- Target symbol stack: strip_ansi -->
          <g>
            <IsoBox :box="TERMS_STATION.targetPlinth" tone="plinth" :stroke-width="1" />
            <IsoBox :box="TERMS_STATION.targetBody" tone="neutral" :stroke-width="1.05" />
            <IsoBox :box="TERMS_STATION.targetCap" tone="emerald" :stroke-width="0.95" />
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

          <g v-if="scene === 'terms'">
            <BlueprintLabel
              v-for="lbl in visibleLabels(STATION_LABELS.terms)"
              :key="lbl.id"
              :label="lbl" />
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
            <IsoBox :box="FLOWS_STATION.step1Base" tone="plinth" :stroke-width="0.95" />
            <IsoBox :box="FLOWS_STATION.step1Body" tone="blue" :stroke-width="1.05" />
          </g>

          <!-- Worktree A observed bridge 1 -> 2 -->
          <g v-if="showBranchA" data-branch="a">
            <IsoBox :box="FLOWS_STATION.bridgeDeckA" tone="emerald-pale" :stroke-width="0.9" />
            <polyline
              :points="FLOWS_STATION.edgeA"
              fill="none"
              stroke="var(--rg-bp-emerald)"
              stroke-width="2.5"
              :marker-end="`url(#${idPrefix}-arrow-emerald)`" />
          </g>

          <!-- Worktree B absent direct call edge (amber gap) -->
          <g v-if="showBranchB" data-branch="b">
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
            <IsoBox :box="FLOWS_STATION.step2Base" tone="plinth" :stroke-width="0.95" />
            <IsoBox :box="FLOWS_STATION.step2Body" tone="core" :stroke-width="1.05" />
            <IsoBox :box="FLOWS_STATION.step2Cap" tone="emerald" :stroke-width="0.9" />
          </g>

          <g v-if="scene === 'flows'">
            <BlueprintLabel
              v-for="lbl in visibleLabels(STATION_LABELS.flows)"
              :key="lbl.id"
              :label="lbl" />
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
          <g v-if="showBranchA" data-branch="a">
            <polyline
              :points="LAYER_LENS_STATION.edgeA"
              fill="none"
              stroke="var(--rg-bp-blue)"
              stroke-width="2.2"
              stroke-dasharray="5 3.5"
              :marker-end="`url(#${idPrefix}-arrow-blue)`" />
            <IsoBox :box="LAYER_LENS_STATION.callerA" tone="blue" :stroke-width="1.05" />
          </g>

          <!-- Shared unchanged target: strip_ansi (_compat.py:485) -->
          <g data-branch="shared">
            <IsoBox :box="LAYER_LENS_STATION.targetPlinth" tone="plinth" :stroke-width="0.95" />
            <IsoBox :box="LAYER_LENS_STATION.targetBody" tone="core" :stroke-width="1.05" />
            <IsoBox :box="LAYER_LENS_STATION.targetCap" tone="emerald" :stroke-width="0.95" />
          </g>

          <!-- Branch B elevated emerald glass Layer-Lens overlay -->
          <g v-if="showBranchB" data-branch="b">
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
            <IsoBox :box="LAYER_LENS_STATION.callerB" tone="emerald-pale" :stroke-width="1.05" />
            <polyline
              :points="LAYER_LENS_STATION.edgeB"
              fill="none"
              stroke="var(--rg-bp-emerald)"
              stroke-width="2.5"
              stroke-dasharray="6 3.5"
              :marker-end="`url(#${idPrefix}-arrow-emerald)`" />
            <IsoBox :box="LAYER_LENS_STATION.packetB" tone="emerald" :stroke-width="0.8" />
          </g>

          <g v-if="scene === 'layer-lens'">
            <BlueprintLabel
              v-for="lbl in visibleLabels(STATION_LABELS['layer-lens'])"
              :key="lbl.id"
              :label="lbl" />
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

          <!-- CLI Terminal Block -->
          <g>
            <IsoBox :box="CLI_MCP_STATION.cliBase" tone="plinth" :stroke-width="0.95" />
            <IsoBox :box="CLI_MCP_STATION.cliBody" tone="core" :stroke-width="1.05" />
          </g>

          <!-- MCP Protocol Block -->
          <g>
            <IsoBox :box="CLI_MCP_STATION.mcpBase" tone="plinth" :stroke-width="0.95" />
            <IsoBox :box="CLI_MCP_STATION.mcpBody" tone="blue" :stroke-width="1.05" />
            <IsoBox :box="CLI_MCP_STATION.mcpCap" tone="emerald" :stroke-width="0.9" />
          </g>
        </g>

        <!-- Wide Overview Callouts (Station 4 frames all 4 fixed stations simultaneously) -->
        <g v-if="scene === 'overview'" class="rg-bp-overview-callouts">
          <BlueprintLabel
            v-for="lbl in visibleLabels(STATION_LABELS.overview)"
            :key="lbl.id"
            :label="lbl" />
        </g>

        <!-- Isometric Agent Robot positioned at the active station -->
        <g data-layer="agent-robot">
          <IsoBox :box="robot.base" tone="core" :stroke-width="0.9" />
          <IsoBox :box="robot.chassis" tone="neutral" :stroke-width="0.95" />
          <IsoBox :box="robot.visor" tone="visor" :stroke-width="0.85" />
          <IsoBox :box="robot.beacon" tone="emerald" :stroke-width="0.9" />
        </g>
      </svg>
    </div>

    <figcaption class="rg-bp-caption">{{ caption }}</figcaption>
  </figure>
</template>
