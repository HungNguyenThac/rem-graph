<script setup lang="ts">
import { computed, defineAsyncComponent, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { gsap } from "gsap";
import type { HomeLocale } from "../data";
import type { ProductFlowKind } from "./diagrams/ProductFlowSvgs.vue";
import type {
  InteractiveFlowKind,
  InteractiveFlowLabels,
} from "./diagrams/InteractiveFlowSvgs.vue";
import type { UseCaseFlowKind } from "./diagrams/UseCaseFlowSvgs.vue";
import type { ExtraUseCaseFlowKind } from "./diagrams/ExtraUseCaseFlowSvgs.vue";
import type { CompareFlowKind } from "./diagrams/CompareFlowSvgs.vue";

export type FlowDiagramKind =
  | ProductFlowKind
  | InteractiveFlowKind
  | UseCaseFlowKind
  | ExtraUseCaseFlowKind
  | CompareFlowKind;

const ProductFlowSvgs = defineAsyncComponent(() => import("./diagrams/ProductFlowSvgs.vue"));
const InteractiveFlowSvgs = defineAsyncComponent(
  () => import("./diagrams/InteractiveFlowSvgs.vue"),
);
const UseCaseFlowSvgs = defineAsyncComponent(() => import("./diagrams/UseCaseFlowSvgs.vue"));
const ExtraUseCaseFlowSvgs = defineAsyncComponent(
  () => import("./diagrams/ExtraUseCaseFlowSvgs.vue"),
);
const CompareFlowSvgs = defineAsyncComponent(() => import("./diagrams/CompareFlowSvgs.vue"));

const INTERACTIVE_KINDS = new Set<FlowDiagramKind>(["layer-lens-isolation", "business-flows"]);
const USE_CASE_KINDS = new Set<FlowDiagramKind>([
  "graphrag-pipeline",
  "ai-memory-repo",
  "agentic-mcp-worktrees",
  "knowledge-graph-extract",
]);
const EXTRA_USE_CASE_KINDS = new Set<FlowDiagramKind>([
  "risk-dead-code",
  "architecture-explore",
  "execution-flow-trace",
]);
const COMPARE_KINDS = new Set<FlowDiagramKind>([
  "compare-grep-lsp",
  "compare-vector-rag",
  "compare-cloud-indexers",
  "compare-scip",
]);

const props = withDefaults(
  defineProps<{
    kind: FlowDiagramKind;
    locale?: HomeLocale;
    ariaLabel: string;
    caption?: string;
    compact?: boolean;
  }>(),
  {
    locale: "en",
    caption: "",
    compact: false,
  },
);

const UI_LABELS: Record<HomeLocale, InteractiveFlowLabels> = {
  en: {
    wtA: "Worktree A (main)",
    wtB: "Worktree B (feature)",
    flowVerified: "main · Verified",
    flowDrifted: "refactor · Drift",
  },
  zh: {
    wtA: "工作树 A (main)",
    wtB: "工作树 B (特性分支)",
    flowVerified: "main · 已校验",
    flowDrifted: "重构分支 · 漂移",
  },
  vi: {
    wtA: "Worktree A (main)",
    wtB: "Worktree B (feature)",
    flowVerified: "main · Hợp lệ",
    flowDrifted: "refactor · Lệch",
  },
};

const labels = computed(() => UI_LABELS[props.locale]);
const diagramGroup = computed<
  "interactive" | "use-case" | "extra-use-case" | "compare" | "product"
>(() => {
  if (INTERACTIVE_KINDS.has(props.kind)) return "interactive";
  if (USE_CASE_KINDS.has(props.kind)) return "use-case";
  if (EXTRA_USE_CASE_KINDS.has(props.kind)) return "extra-use-case";
  if (COMPARE_KINDS.has(props.kind)) return "compare";
  return "product";
});

const activeBranch = ref<"A" | "B">("A");
const frameRef = ref<HTMLElement | null>(null);
const stageRef = ref<HTMLElement | null>(null);

let stageMm: gsap.MatchMedia | null = null;
let stageObserver: IntersectionObserver | null = null;
let isVisible = true;
let activeTweens: gsap.core.Tween[] = [];

const syncPlayback = (visible: boolean) => {
  isVisible = visible;
  for (const tw of activeTweens) {
    if (visible) tw.resume();
    else tw.pause();
  }
};

const runAnimations = () => {
  stageMm?.revert();
  stageMm = null;
  activeTweens = [];
  if (typeof window === "undefined" || !stageRef.value) return;

  stageMm = gsap.matchMedia(stageRef.value);
  stageMm.add("(prefers-reduced-motion: no-preference)", () => {
    const root = stageRef.value;
    if (!root) return;

    const blocks = root.querySelectorAll(".rg-stage-anim");
    if (blocks.length) {
      gsap.fromTo(
        blocks,
        { y: 8, opacity: 0 },
        { y: 0, opacity: 1, duration: 0.4, stagger: 0.045, ease: "power3.out", overwrite: true },
      );
    }

    const looping: gsap.core.Tween[] = [];

    const flowLines = root.querySelectorAll<SVGGeometryElement>(".rg-flow-dash");
    if (flowLines.length) {
      looping.push(
        gsap.to(flowLines, {
          strokeDashoffset: -36,
          duration: 1.5,
          ease: "none",
          repeat: -1,
        }),
      );
    }

    const pulseNodes = root.querySelectorAll(".rg-pulse-node");
    if (pulseNodes.length) {
      looping.push(
        gsap.fromTo(
          pulseNodes,
          { scale: 0.9, opacity: 0.72, transformOrigin: "50% 50%" },
          {
            scale: 1.22,
            opacity: 1,
            duration: 0.78,
            stagger: { each: 0.24, repeat: -1, yoyo: true },
            ease: "sine.inOut",
          },
        ),
      );
    }

    const packets = root.querySelectorAll<SVGCircleElement>(".rg-packet");
    packets.forEach((dot, idx) => {
      const pathId = dot.getAttribute("data-path");
      if (!pathId) return;
      const pathEl = root.querySelector<SVGPathElement>(`#${pathId}`);
      if (!pathEl) return;
      const totalLen = pathEl.getTotalLength();
      if (totalLen <= 1) return;

      const dur = Number(dot.getAttribute("data-dur") || 1.8);
      const delayAttr = dot.getAttribute("data-delay");
      const delay = delayAttr !== null ? Number(delayAttr) : (idx * 0.29) % dur;
      const maxOpacity = Number(dot.getAttribute("data-alpha") || 1);

      const prog = { v: 0 };
      const updatePos = () => {
        const pt = pathEl.getPointAtLength(prog.v * totalLen);
        dot.setAttribute("cx", pt.x.toFixed(1));
        dot.setAttribute("cy", pt.y.toFixed(1));
        const edgeFade = Math.max(0, Math.min(prog.v / 0.14, (1 - prog.v) / 0.14, 1));
        dot.setAttribute("opacity", (edgeFade * maxOpacity).toFixed(3));
      };

      dot.setAttribute("opacity", "0");
      looping.push(
        gsap.to(prog, {
          v: 1,
          duration: dur,
          delay,
          repeat: -1,
          ease: "none",
          onUpdate: updatePos,
        }),
      );
    });

    activeTweens = looping;
    if (!isVisible) {
      for (const tw of activeTweens) tw.pause();
    }
  });
};

const onDiagramReady = async () => {
  await nextTick();
  runAnimations();
};

watch([activeBranch, () => props.kind], async () => {
  await nextTick();
  runAnimations();
});

onMounted(async () => {
  if (typeof IntersectionObserver !== "undefined" && frameRef.value) {
    stageObserver = new IntersectionObserver(
      (entries) => syncPlayback(Boolean(entries[0]?.isIntersecting)),
      { threshold: 0.01 },
    );
    stageObserver.observe(frameRef.value);
  }
  await nextTick();
  runAnimations();
});

onUnmounted(() => {
  stageMm?.revert();
  stageMm = null;
  activeTweens = [];
  stageObserver?.disconnect();
  stageObserver = null;
});
</script>

<template>
  <figure ref="frameRef" class="rgh-flow-frame" :data-flow-kind="props.kind">
    <div ref="stageRef" class="rgh-flow-stage">
      <InteractiveFlowSvgs
        v-if="diagramGroup === 'interactive'"
        :kind="props.kind as InteractiveFlowKind"
        :aria-label="props.ariaLabel"
        :active-branch="activeBranch"
        :labels="labels"
        :compact="props.compact"
        @update:active-branch="activeBranch = $event"
        @ready="onDiagramReady" />
      <UseCaseFlowSvgs
        v-else-if="diagramGroup === 'use-case'"
        :kind="props.kind as UseCaseFlowKind"
        :aria-label="props.ariaLabel"
        @ready="onDiagramReady" />
      <ExtraUseCaseFlowSvgs
        v-else-if="diagramGroup === 'extra-use-case'"
        :kind="props.kind as ExtraUseCaseFlowKind"
        :aria-label="props.ariaLabel"
        @ready="onDiagramReady" />
      <CompareFlowSvgs
        v-else-if="diagramGroup === 'compare'"
        :kind="props.kind as CompareFlowKind"
        :aria-label="props.ariaLabel"
        @ready="onDiagramReady" />
      <ProductFlowSvgs
        v-else
        :kind="props.kind as ProductFlowKind"
        :aria-label="props.ariaLabel"
        @ready="onDiagramReady" />
    </div>

    <figcaption v-if="props.caption && !props.compact" class="rgh-flow-cap">
      {{ props.caption }}
    </figcaption>
  </figure>
</template>
