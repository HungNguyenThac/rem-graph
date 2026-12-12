<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { gsap } from "gsap";
import { HOME_COPY, type HomeLocale, type WorkloadId, localizePath } from "./data";

const props = defineProps<{
  locale: HomeLocale;
}>();

const TAB_KEYS: readonly WorkloadId[] = ["terms-gate", "business-flows", "layer-lens", "local-mcp"];
const activeTab = ref<WorkloadId>("terms-gate");
const showOutside = ref(false);
const flowWorktree = ref<"A" | "B">("A");
const sectionRef = ref<HTMLElement | null>(null);
const stageRef = ref<HTMLElement | null>(null);
const detailsRef = ref<HTMLElement | null>(null);
const tabRefs = ref<Array<HTMLButtonElement | null>>([]);

let stageMm: gsap.MatchMedia | null = null;
let stageObserver: IntersectionObserver | null = null;
let isStageVisible = true;
let activeTweens: gsap.core.Tween[] = [];

const copy = computed(() => HOME_COPY[props.locale].workloads);
const current = computed(() => copy.value.items[activeTab.value]);
const link = (href: string) => localizePath(href, props.locale);

const setTabRef = (el: unknown, idx: number) => {
  tabRefs.value[idx] = el instanceof HTMLButtonElement ? el : null;
};

const onTabKeydown = (e: KeyboardEvent, idx: number) => {
  let nextIdx: number | null = null;
  if (e.key === "ArrowRight") nextIdx = (idx + 1) % TAB_KEYS.length;
  else if (e.key === "ArrowLeft") nextIdx = (idx - 1 + TAB_KEYS.length) % TAB_KEYS.length;
  else if (e.key === "Home") nextIdx = 0;
  else if (e.key === "End") nextIdx = TAB_KEYS.length - 1;

  if (nextIdx !== null) {
    e.preventDefault();
    activeTab.value = TAB_KEYS[nextIdx];
    tabRefs.value[nextIdx]?.focus();
  }
};

const syncPlayback = (visible: boolean) => {
  isStageVisible = visible;
  for (const tw of activeTweens) {
    if (visible) tw.resume();
    else tw.pause();
  }
};

const runStageAnimations = () => {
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
        { y: 10, opacity: 0 },
        { y: 0, opacity: 1, duration: 0.42, stagger: 0.055, ease: "power3.out", overwrite: true },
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
            scale: 1.24,
            opacity: 1,
            duration: 0.75,
            stagger: { each: 0.28, repeat: -1, yoyo: true },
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

      const dur = Number(dot.getAttribute("data-dur") || 1.9);
      const delayAttr = dot.getAttribute("data-delay");
      const delay = delayAttr !== null ? Number(delayAttr) : (idx * 0.31) % dur;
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
    if (!isStageVisible) {
      for (const tw of activeTweens) tw.pause();
    }

    if (detailsRef.value) {
      gsap.fromTo(
        detailsRef.value,
        { y: 10, opacity: 0 },
        { y: 0, opacity: 1, duration: 0.35, ease: "power2.out", overwrite: true },
      );
    }
  });
};

watch([activeTab, flowWorktree], async () => {
  await nextTick();
  runStageAnimations();
});

onMounted(async () => {
  if (typeof IntersectionObserver !== "undefined" && sectionRef.value) {
    stageObserver = new IntersectionObserver(
      (entries) => syncPlayback(Boolean(entries[0]?.isIntersecting)),
      { threshold: 0.01 },
    );
    stageObserver.observe(sectionRef.value);
  }
  await nextTick();
  runStageAnimations();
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
  <section ref="sectionRef" data-nav-theme="dark" class="rgh-dark-sec js-reveal-sec">
    <div class="rgh-container">
      <div class="rgh-sec-header js-reveal-up">
        <div class="rgh-pill-dark">
          <span class="rgh-pill-dark-dot" aria-hidden="true" />
          <span>{{ copy.pill }}</span>
        </div>
        <h2 class="rgh-h2 rgh-h2-spaced" style="color: #ffffff">
          {{ copy.heading }}
        </h2>
      </div>

      <div class="rgh-workloads-panel js-reveal-panel">
        <!-- 4-Tab Switcher -->
        <div role="tablist" :aria-label="copy.tablistLabel" class="rgh-tablist">
          <button
            v-for="(id, idx) in TAB_KEYS"
            :id="`rgh-wl-tab-${id}`"
            :key="id"
            :ref="(el) => setTabRef(el, idx)"
            role="tab"
            type="button"
            :aria-selected="activeTab === id ? 'true' : 'false'"
            :aria-controls="'rgh-wl-panel'"
            :tabindex="activeTab === id ? 0 : -1"
            class="rgh-tab"
            :class="{ 'is-active': activeTab === id }"
            @click="activeTab = id"
            @keydown="onTabKeydown($event, idx)">
            <span>{{ copy.items[id].tabLabel }}</span>
            <span v-if="copy.items[id].badge" class="rgh-badge rgh-badge-fire">
              {{ copy.items[id].badge }}
            </span>
          </button>
        </div>

        <span class="rgh-stage-hint">{{ copy.scrollHint }}</span>

        <div
          id="rgh-wl-panel"
          role="tabpanel"
          :aria-labelledby="`rgh-wl-tab-${activeTab}`"
          tabindex="0">
          <!-- Diagram Stage -->
          <div ref="stageRef" class="rgh-stage">
            <!-- TAB 1: TERMS GATE -->
            <div v-if="activeTab === 'terms-gate'" class="rgh-stage-canvas">
              <svg
                viewBox="0 0 920 310"
                role="img"
                :aria-label="current.diagramLabel"
                style="width: 100%; height: auto; display: block"
                fill="none">
                <defs>
                  <linearGradient id="tg-amber" x1="0" y1="0" x2="1" y2="1">
                    <stop offset="0%" stop-color="#FFC500" />
                    <stop offset="100%" stop-color="#F0481E" />
                  </linearGradient>
                  <filter id="tg-glow" x="-60%" y="-60%" width="220%" height="220%">
                    <feGaussianBlur stdDeviation="3" result="blur" />
                    <feMerge>
                      <feMergeNode in="blur" />
                      <feMergeNode in="SourceGraphic" />
                    </feMerge>
                  </filter>
                </defs>

                <path
                  id="tg-s1"
                  d="M 136 135 L 172 135"
                  class="rg-flow-dash"
                  stroke="#FFC500"
                  stroke-width="1.5"
                  stroke-dasharray="4 6" />
                <path
                  id="tg-s2"
                  d="M 274 135 L 302 135"
                  class="rg-flow-dash"
                  stroke="#FFC500"
                  stroke-width="1.5"
                  stroke-dasharray="4 6" />
                <path
                  id="tg-s8"
                  d="M 658 245 C 696 245 696 175 730 175"
                  class="rg-flow-dash"
                  stroke="#34D399"
                  stroke-width="1.5"
                  stroke-dasharray="4 6" />
                <path
                  id="tg-ret"
                  d="M 816 128 L 816 26 L 76 26 L 76 96"
                  stroke="rgba(255,197,0,0.45)"
                  stroke-width="1.2"
                  stroke-dasharray="4 6"
                  class="rg-flow-dash" />

                <g class="rg-stage-anim">
                  <rect
                    x="16"
                    y="96"
                    width="120"
                    height="78"
                    rx="10"
                    fill="#2B2728"
                    stroke="rgba(255,255,255,0.16)" />
                  <text
                    x="76"
                    y="124"
                    text-anchor="middle"
                    fill="#FFFFFF"
                    font-size="12"
                    font-weight="600">
                    Agent Prompt
                  </text>
                  <text
                    x="76"
                    y="144"
                    text-anchor="middle"
                    fill="#FFC500"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    "plain terminal
                  </text>
                  <text
                    x="76"
                    y="158"
                    text-anchor="middle"
                    fill="#FFC500"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    output"
                  </text>
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="172"
                    y="102"
                    width="102"
                    height="66"
                    rx="10"
                    fill="#2B2728"
                    stroke="rgba(245,158,11,0.65)" />
                  <text
                    x="223"
                    y="129"
                    text-anchor="middle"
                    fill="#FFC500"
                    font-size="11.5"
                    font-weight="600">
                    Terms Gate
                  </text>
                  <text
                    x="223"
                    y="147"
                    text-anchor="middle"
                    fill="rgba(255,255,255,0.7)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    terms.json
                  </text>
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="302"
                    y="46"
                    width="356"
                    height="232"
                    rx="12"
                    fill="#231F20"
                    stroke="rgba(245,158,11,0.75)" />
                  <circle cx="322" cy="68" r="3.5" fill="#F59E0B" />
                  <text x="333" y="72" fill="#F59E0B" font-size="12" font-weight="600">
                    RemGraph Deterministic Pipeline
                  </text>
                  <text
                    x="642"
                    y="72"
                    text-anchor="end"
                    fill="rgba(255,255,255,0.65)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    0 LLM calls
                  </text>

                  <path
                    id="tg-s3"
                    d="M 355 135 L 448 135"
                    stroke="rgba(255,197,0,0.4)"
                    stroke-width="1.3" />
                  <path
                    id="tg-s4"
                    d="M 462 135 L 558 135"
                    stroke="rgba(255,197,0,0.4)"
                    stroke-width="1.3" />
                  <path
                    id="tg-s5"
                    d="M 572 135 C 606 135 606 196 564 196 L 378 196 C 344 196 344 245 371 245"
                    stroke="rgba(255,197,0,0.35)"
                    stroke-width="1.3" />
                  <path
                    id="tg-s6"
                    d="M 385 245 L 473 245"
                    stroke="rgba(255,197,0,0.4)"
                    stroke-width="1.3" />
                  <path
                    id="tg-s7"
                    d="M 487 245 L 575 245"
                    stroke="rgba(255,197,0,0.4)"
                    stroke-width="1.3" />

                  <text
                    x="348"
                    y="114"
                    text-anchor="middle"
                    fill="rgba(255,255,255,0.82)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    GLOSSARY MATCH
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="348"
                    cy="135"
                    r="7"
                    fill="url(#tg-amber)"
                    filter="url(#tg-glow)" />

                  <text
                    x="455"
                    y="114"
                    text-anchor="middle"
                    fill="rgba(255,255,255,0.82)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    FTS5 RANK
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="455"
                    cy="135"
                    r="7"
                    fill="url(#tg-amber)"
                    filter="url(#tg-glow)" />

                  <text
                    x="565"
                    y="114"
                    text-anchor="middle"
                    fill="rgba(255,255,255,0.82)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    SYMBOL ANCHOR
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="565"
                    cy="135"
                    r="7"
                    fill="url(#tg-amber)"
                    filter="url(#tg-glow)" />

                  <text
                    x="378"
                    y="230"
                    text-anchor="middle"
                    fill="rgba(255,255,255,0.82)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    strip_ansi:485
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="378"
                    cy="245"
                    r="6.5"
                    fill="url(#tg-amber)"
                    filter="url(#tg-glow)" />

                  <text
                    x="480"
                    y="230"
                    text-anchor="middle"
                    fill="rgba(255,255,255,0.82)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    1-HOP CALLERS
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="480"
                    cy="245"
                    r="6.5"
                    fill="url(#tg-amber)"
                    filter="url(#tg-glow)" />

                  <text
                    x="582"
                    y="230"
                    text-anchor="middle"
                    fill="rgba(255,255,255,0.82)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    SOURCE SLICE
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="582"
                    cy="245"
                    r="6.5"
                    fill="url(#tg-amber)"
                    filter="url(#tg-glow)" />

                  <circle
                    class="rg-packet"
                    opacity="0"
                    data-path="tg-s3"
                    data-dur="1.4"
                    data-delay="0.2"
                    r="3.5"
                    fill="#FFC500"
                    filter="url(#tg-glow)" />
                  <circle
                    class="rg-packet"
                    opacity="0"
                    data-path="tg-s4"
                    data-dur="1.4"
                    data-delay="0.55"
                    r="3.5"
                    fill="#FFC500"
                    filter="url(#tg-glow)" />
                  <circle
                    class="rg-packet"
                    opacity="0"
                    data-path="tg-s5"
                    data-dur="2.1"
                    data-delay="0.85"
                    r="3.5"
                    fill="#FB6E00"
                    filter="url(#tg-glow)" />
                  <circle
                    class="rg-packet"
                    opacity="0"
                    data-path="tg-s6"
                    data-dur="1.4"
                    data-delay="1.25"
                    r="3.5"
                    fill="#FFC500"
                    filter="url(#tg-glow)" />
                  <circle
                    class="rg-packet"
                    opacity="0"
                    data-path="tg-s7"
                    data-dur="1.4"
                    data-delay="1.6"
                    r="3.5"
                    fill="#FFC500"
                    filter="url(#tg-glow)" />
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="730"
                    y="128"
                    width="172"
                    height="94"
                    rx="10"
                    fill="#2B2728"
                    stroke="rgba(16,185,129,0.6)" />
                  <text
                    x="816"
                    y="156"
                    text-anchor="middle"
                    fill="#34D399"
                    font-size="11"
                    font-family="DM Mono, monospace">
                    EXACT CONTEXT
                  </text>
                  <text
                    x="816"
                    y="177"
                    text-anchor="middle"
                    fill="#FFFFFF"
                    font-size="12.5"
                    font-weight="600">
                    strip_ansi
                  </text>
                  <text
                    x="816"
                    y="196"
                    text-anchor="middle"
                    fill="rgba(255,255,255,0.72)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    src/click/_compat.py:485
                  </text>
                  <text
                    x="816"
                    y="211"
                    text-anchor="middle"
                    fill="rgba(255,255,255,0.6)"
                    font-size="9"
                    font-family="DM Mono, monospace">
                    + verbatim caller trail
                  </text>
                </g>

                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="tg-s1"
                  data-dur="1.2"
                  data-delay="0"
                  r="3.6"
                  fill="#FFC500"
                  filter="url(#tg-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="tg-s2"
                  data-dur="1.1"
                  data-delay="0.4"
                  r="3.6"
                  fill="#FFC500"
                  filter="url(#tg-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="tg-s8"
                  data-dur="1.5"
                  data-delay="0.9"
                  r="3.8"
                  fill="#34D399"
                  filter="url(#tg-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="tg-ret"
                  data-dur="3.4"
                  data-delay="1.4"
                  r="3.5"
                  fill="#FFC500"
                  filter="url(#tg-glow)" />
              </svg>
            </div>

            <!-- TAB 2: BUSINESS FLOWS -->
            <div v-else-if="activeTab === 'business-flows'" class="rgh-stage-canvas">
              <div class="rg-stage-anim rgh-stage-toolbar">
                <div class="rgh-mono" style="font-size: 11.5px; color: rgba(255, 255, 255, 0.78)">
                  flow: <span style="color: #ffc500">plain-output</span> · click 8.1.7 (rem-graph
                  flows show)
                </div>
                <div class="rgh-wt-switcher">
                  <button
                    type="button"
                    class="rgh-mono rgh-wt-btn"
                    :class="{ 'is-a': flowWorktree === 'A' }"
                    :aria-pressed="flowWorktree === 'A'"
                    @click="flowWorktree = 'A'">
                    {{ copy.worktreeA }}
                  </button>
                  <button
                    type="button"
                    class="rgh-mono rgh-wt-btn"
                    :class="{ 'is-b': flowWorktree === 'B' }"
                    :aria-pressed="flowWorktree === 'B'"
                    @click="flowWorktree = 'B'">
                    {{ copy.worktreeB }}
                  </button>
                </div>
              </div>

              <svg
                viewBox="0 0 920 275"
                role="img"
                :aria-label="current.diagramLabel"
                style="width: 100%; height: auto; display: block"
                fill="none">
                <defs>
                  <filter id="bf-glow" x="-60%" y="-60%" width="220%" height="220%">
                    <feGaussianBlur stdDeviation="2.8" result="blur" />
                    <feMerge>
                      <feMergeNode in="blur" />
                      <feMergeNode in="SourceGraphic" />
                    </feMerge>
                  </filter>
                </defs>

                <path id="bf-in-1" d="M 162 138 L 236 138" stroke="#F59E0B" stroke-width="1.6" />
                <path
                  id="bf-br-1"
                  d="M 382 138 L 418 138 L 418 68 L 516 68"
                  :stroke="flowWorktree === 'A' ? '#34D399' : 'rgba(255,255,255,0.22)'"
                  :stroke-width="flowWorktree === 'A' ? 1.8 : 1.1"
                  :stroke-dasharray="flowWorktree === 'A' ? 'none' : '4 5'" />
                <path
                  id="bf-br-2"
                  d="M 382 138 L 418 138 L 418 148 L 516 148"
                  :stroke="flowWorktree === 'B' ? '#FB7185' : 'rgba(255,255,255,0.22)'"
                  :stroke-width="flowWorktree === 'B' ? 1.8 : 1.1"
                  :stroke-dasharray="flowWorktree === 'B' ? 'none' : '4 5'" />
                <path
                  id="bf-br-3"
                  d="M 382 138 L 418 138 L 418 225 L 516 225"
                  stroke="rgba(255,255,255,0.2)"
                  stroke-width="1.1"
                  stroke-dasharray="4 5" />

                <path
                  id="bf-out-1"
                  d="M 690 68 L 724 68 L 724 138 L 764 138"
                  :stroke="flowWorktree === 'A' ? '#34D399' : 'rgba(255,255,255,0.22)'"
                  :stroke-width="flowWorktree === 'A' ? 1.8 : 1.1"
                  :stroke-dasharray="flowWorktree === 'A' ? 'none' : '4 5'" />
                <path
                  id="bf-out-2"
                  d="M 690 148 L 724 148 L 724 138 L 764 138"
                  :stroke="flowWorktree === 'B' ? '#FB7185' : 'rgba(255,255,255,0.22)'"
                  :stroke-width="flowWorktree === 'B' ? 1.8 : 1.1"
                  :stroke-dasharray="flowWorktree === 'B' ? 'none' : '4 5'" />
                <path
                  id="bf-out-3"
                  d="M 690 225 L 724 225 L 724 138 L 764 138"
                  stroke="rgba(255,255,255,0.2)"
                  stroke-width="1.1"
                  stroke-dasharray="4 5" />

                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="bf-in-1"
                  data-dur="1.4"
                  data-delay="0"
                  r="3.6"
                  fill="#FFC500"
                  filter="url(#bf-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="bf-in-1"
                  data-dur="1.4"
                  data-delay="0.7"
                  r="3.2"
                  fill="#F59E0B"
                  filter="url(#bf-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="bf-br-1"
                  data-dur="1.8"
                  data-delay="0.2"
                  :data-alpha="flowWorktree === 'A' ? 1 : 0.45"
                  r="3.8"
                  :fill="flowWorktree === 'A' ? '#34D399' : '#9A9596'"
                  filter="url(#bf-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="bf-br-2"
                  data-dur="1.8"
                  data-delay="0.55"
                  :data-alpha="flowWorktree === 'B' ? 1 : 0.45"
                  r="3.8"
                  :fill="flowWorktree === 'B' ? '#FB7185' : '#9A9596'"
                  filter="url(#bf-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="bf-br-3"
                  data-dur="2.1"
                  data-delay="0.9"
                  data-alpha="0.4"
                  r="3.2"
                  fill="#9A9596" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="bf-out-1"
                  data-dur="1.6"
                  data-delay="0.6"
                  :data-alpha="flowWorktree === 'A' ? 1 : 0.4"
                  r="3.8"
                  :fill="flowWorktree === 'A' ? '#34D399' : '#9A9596'"
                  filter="url(#bf-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="bf-out-2"
                  data-dur="1.6"
                  data-delay="0.95"
                  :data-alpha="flowWorktree === 'B' ? 1 : 0.4"
                  r="3.8"
                  :fill="flowWorktree === 'B' ? '#FB7185' : '#9A9596'"
                  filter="url(#bf-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="bf-out-3"
                  data-dur="1.9"
                  data-delay="1.25"
                  data-alpha="0.35"
                  r="3.0"
                  fill="#9A9596" />

                <circle
                  class="rg-pulse-node"
                  cx="418"
                  cy="138"
                  r="5"
                  fill="#231F20"
                  :stroke="flowWorktree === 'A' ? '#34D399' : '#FB7185'"
                  stroke-width="1.6" />
                <circle
                  class="rg-pulse-node"
                  cx="724"
                  cy="138"
                  r="5"
                  fill="#231F20"
                  :stroke="flowWorktree === 'A' ? '#34D399' : '#FB7185'"
                  stroke-width="1.6" />

                <g class="rg-stage-anim">
                  <rect
                    x="16"
                    y="102"
                    width="146"
                    height="72"
                    rx="9"
                    fill="#2B2728"
                    stroke="rgba(255,255,255,0.16)" />
                  <text
                    x="30"
                    y="124"
                    fill="#FFC500"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    1. [ENTRY]
                  </text>
                  <text x="30" y="144" fill="#FFFFFF" font-size="13" font-weight="600">
                    unstyle
                  </text>
                  <text
                    x="30"
                    y="161"
                    fill="rgba(255,255,255,0.65)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    termui.py:591
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="162"
                    cy="138"
                    r="3.5"
                    fill="#231F20"
                    stroke="#F59E0B"
                    stroke-width="1.4" />
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="236"
                    y="102"
                    width="146"
                    height="72"
                    rx="9"
                    fill="#2B2523"
                    stroke="rgba(245,158,11,0.75)" />
                  <text
                    x="250"
                    y="124"
                    fill="#FFC500"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    TREE-SITTER CHECK
                  </text>
                  <text x="250" y="144" fill="#FFFFFF" font-size="12.5" font-weight="600">
                    Verify Call Edge
                  </text>
                  <text
                    x="250"
                    y="161"
                    fill="rgba(255,255,255,0.68)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    target: strip_ansi
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="236"
                    cy="138"
                    r="3.5"
                    fill="#231F20"
                    stroke="#F59E0B"
                    stroke-width="1.4" />
                  <circle
                    class="rg-pulse-node"
                    cx="382"
                    cy="138"
                    r="3.5"
                    fill="#231F20"
                    stroke="#F59E0B"
                    stroke-width="1.4" />
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="434"
                    y="55"
                    width="66"
                    height="24"
                    rx="5"
                    fill="#1F1B1C"
                    :stroke="flowWorktree === 'A' ? '#34D399' : 'rgba(255,255,255,0.18)'" />
                  <text
                    x="467"
                    y="70"
                    text-anchor="middle"
                    :fill="flowWorktree === 'A' ? '#34D399' : 'rgba(255,255,255,0.58)'"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    1 → 2 ✓
                  </text>

                  <rect
                    x="434"
                    y="135"
                    width="66"
                    height="24"
                    rx="5"
                    fill="#1F1B1C"
                    :stroke="flowWorktree === 'B' ? '#FB7185' : 'rgba(255,255,255,0.18)'" />
                  <text
                    x="467"
                    y="150"
                    text-anchor="middle"
                    :fill="flowWorktree === 'B' ? '#FB7185' : 'rgba(255,255,255,0.58)'"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    drifted
                  </text>

                  <rect
                    x="434"
                    y="212"
                    width="66"
                    height="24"
                    rx="5"
                    fill="#1F1B1C"
                    stroke="rgba(255,255,255,0.16)" />
                  <text
                    x="467"
                    y="227"
                    text-anchor="middle"
                    fill="rgba(255,255,255,0.55)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    orphan
                  </text>
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="516"
                    y="42"
                    width="174"
                    height="52"
                    rx="8"
                    :fill="flowWorktree === 'A' ? '#1B2B25' : '#2B2728'"
                    :stroke="flowWorktree === 'A' ? '#34D399' : 'rgba(255,255,255,0.14)'" />
                  <text
                    x="530"
                    y="64"
                    :fill="flowWorktree === 'A' ? '#FFFFFF' : 'rgba(255,255,255,0.6)'"
                    font-size="12"
                    font-weight="600">
                    Observed calls: 1 → 2
                  </text>
                  <text
                    x="530"
                    y="81"
                    :fill="flowWorktree === 'A' ? '#34D399' : 'rgba(255,255,255,0.5)'"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    unstyle → strip_ansi
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="516"
                    cy="68"
                    r="4"
                    fill="#231F20"
                    :stroke="flowWorktree === 'A' ? '#34D399' : 'rgba(255,255,255,0.28)'"
                    stroke-width="1.5" />
                  <circle
                    class="rg-pulse-node"
                    cx="690"
                    cy="68"
                    r="4"
                    fill="#231F20"
                    :stroke="flowWorktree === 'A' ? '#34D399' : 'rgba(255,255,255,0.28)'"
                    stroke-width="1.5" />

                  <rect
                    x="516"
                    y="122"
                    width="174"
                    height="52"
                    rx="8"
                    :fill="flowWorktree === 'B' ? '#2E1A20' : '#2B2728'"
                    :stroke="flowWorktree === 'B' ? '#FB7185' : 'rgba(255,255,255,0.14)'" />
                  <text
                    x="530"
                    y="144"
                    :fill="flowWorktree === 'B' ? '#FFFFFF' : 'rgba(255,255,255,0.6)'"
                    font-size="12"
                    font-weight="600">
                    Caller shifted (B)
                  </text>
                  <text
                    x="530"
                    y="161"
                    :fill="flowWorktree === 'B' ? '#FB7185' : 'rgba(255,255,255,0.5)'"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    plain_terminal_text:603
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="516"
                    cy="148"
                    r="4"
                    fill="#231F20"
                    :stroke="flowWorktree === 'B' ? '#FB7185' : 'rgba(255,255,255,0.28)'"
                    stroke-width="1.5" />
                  <circle
                    class="rg-pulse-node"
                    cx="690"
                    cy="148"
                    r="4"
                    fill="#231F20"
                    :stroke="flowWorktree === 'B' ? '#FB7185' : 'rgba(255,255,255,0.28)'"
                    stroke-width="1.5" />

                  <rect
                    x="516"
                    y="199"
                    width="174"
                    height="52"
                    rx="8"
                    fill="#2B2728"
                    stroke="rgba(255,255,255,0.12)" />
                  <text
                    x="530"
                    y="221"
                    fill="rgba(255,255,255,0.58)"
                    font-size="12"
                    font-weight="500">
                    Dead / Unreached
                  </text>
                  <text
                    x="530"
                    y="238"
                    fill="rgba(255,255,255,0.45)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    0 callers in index
                  </text>
                  <circle
                    cx="516"
                    cy="225"
                    r="3.5"
                    fill="#231F20"
                    stroke="rgba(255,255,255,0.24)"
                    stroke-width="1.3" />
                  <circle
                    cx="690"
                    cy="225"
                    r="3.5"
                    fill="#231F20"
                    stroke="rgba(255,255,255,0.24)"
                    stroke-width="1.3" />
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="764"
                    y="104"
                    width="140"
                    height="68"
                    rx="9"
                    :fill="flowWorktree === 'A' ? '#1B2B25' : '#2E1A20'"
                    :stroke="flowWorktree === 'A' ? '#34D399' : '#FB7185'" />
                  <text
                    x="834"
                    y="133"
                    text-anchor="middle"
                    :fill="flowWorktree === 'A' ? '#34D399' : '#FB7185'"
                    font-size="12.5"
                    font-weight="600">
                    {{ flowWorktree === "A" ? "Verified ✓" : "Drift Alert !" }}
                  </text>
                  <text
                    x="834"
                    y="153"
                    text-anchor="middle"
                    fill="rgba(255,255,255,0.72)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    {{ flowWorktree === "A" ? "CI check green" : "inspect via Layer-Lens" }}
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="764"
                    cy="138"
                    r="4"
                    fill="#231F20"
                    :stroke="flowWorktree === 'A' ? '#34D399' : '#FB7185'"
                    stroke-width="1.5" />
                </g>
              </svg>
            </div>

            <!-- TAB 3: LAYER-LENS -->
            <div v-else-if="activeTab === 'layer-lens'" class="rgh-stage-canvas">
              <svg
                viewBox="0 0 920 315"
                role="img"
                :aria-label="current.diagramLabel"
                style="width: 100%; height: auto; display: block"
                fill="none">
                <defs>
                  <filter id="ll-glow" x="-60%" y="-60%" width="220%" height="220%">
                    <feGaussianBlur stdDeviation="2.8" result="blur" />
                    <feMerge>
                      <feMergeNode in="blur" />
                      <feMergeNode in="SourceGraphic" />
                    </feMerge>
                  </filter>
                </defs>

                <path
                  id="ll-top-r"
                  d="M 555 82 L 555 34 L 440 34"
                  stroke="#EA7C1B"
                  stroke-width="1.4" />
                <path
                  id="ll-top-l"
                  d="M 190 34 L 92 34 L 92 114"
                  stroke="#EA7C1B"
                  stroke-width="1.4" />
                <polygon points="87,104 97,104 92,113" fill="#EA7C1B" />

                <path
                  id="ll-in-a"
                  d="M 166 156 L 218 156"
                  class="rg-flow-dash"
                  stroke="#FFC500"
                  stroke-width="1.4"
                  stroke-dasharray="4 6" />
                <path
                  id="ll-in-b"
                  d="M 166 204 L 218 204"
                  class="rg-flow-dash"
                  stroke="#FB7185"
                  stroke-width="1.4"
                  stroke-dasharray="4 6" />
                <path
                  id="ll-mid"
                  d="M 404 172 L 456 172"
                  class="rg-flow-dash"
                  stroke="#F59E0B"
                  stroke-width="1.5"
                  stroke-dasharray="4 6" />
                <path
                  id="ll-out-a"
                  d="M 656 168 L 708 168"
                  class="rg-flow-dash"
                  stroke="#FFC500"
                  stroke-width="1.4"
                  stroke-dasharray="4 6" />
                <path
                  id="ll-out-b"
                  d="M 656 212 L 708 212"
                  class="rg-flow-dash"
                  stroke="#FB7185"
                  stroke-width="1.4"
                  stroke-dasharray="4 6" />

                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="ll-in-a"
                  data-dur="1.3"
                  data-delay="0"
                  r="3.5"
                  fill="#FFC500"
                  filter="url(#ll-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="ll-in-b"
                  data-dur="1.3"
                  data-delay="0.45"
                  r="3.5"
                  fill="#FB7185"
                  filter="url(#ll-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="ll-mid"
                  data-dur="1.2"
                  data-delay="0.7"
                  r="3.8"
                  fill="#F59E0B"
                  filter="url(#ll-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="ll-out-a"
                  data-dur="1.3"
                  data-delay="1.0"
                  r="3.5"
                  fill="#FFC500"
                  filter="url(#ll-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="ll-out-b"
                  data-dur="1.3"
                  data-delay="1.35"
                  r="3.5"
                  fill="#FB7185"
                  filter="url(#ll-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="ll-top-r"
                  data-dur="1.7"
                  data-delay="0.3"
                  r="3.6"
                  fill="#FFC500"
                  filter="url(#ll-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="ll-top-l"
                  data-dur="1.7"
                  data-delay="1.15"
                  r="3.6"
                  fill="#EA7C1B"
                  filter="url(#ll-glow)" />

                <g class="rg-stage-anim">
                  <rect
                    x="190"
                    y="18"
                    width="250"
                    height="30"
                    rx="15"
                    fill="#2E2A2B"
                    stroke="rgba(255,255,255,0.16)" />
                  <text
                    x="315"
                    y="37"
                    text-anchor="middle"
                    fill="rgba(255,255,255,0.92)"
                    font-size="10.5"
                    font-family="DM Mono, monospace">
                    rem-graph impact -p A / -p B
                  </text>
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="16"
                    y="114"
                    width="150"
                    height="114"
                    rx="10"
                    fill="#2B2728"
                    stroke="rgba(255,255,255,0.14)" />
                  <text x="32" y="140" fill="#FFFFFF" font-size="12.5" font-weight="600">
                    Git Worktrees
                  </text>
                  <text x="32" y="156" fill="rgba(255,255,255,0.68)" font-size="10">
                    Parallel branches
                  </text>
                  <rect x="30" y="168" width="122" height="20" rx="4" fill="#343031" />
                  <text
                    x="38"
                    y="182"
                    fill="#FFC500"
                    font-size="10"
                    font-family="DM Mono, monospace">
                    -p A · main
                  </text>
                  <rect x="30" y="194" width="122" height="20" rx="4" fill="#343031" />
                  <text
                    x="38"
                    y="208"
                    fill="#FB7185"
                    font-size="10"
                    font-family="DM Mono, monospace">
                    -p B · feature
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="166"
                    cy="156"
                    r="3.5"
                    fill="#231F20"
                    stroke="#FFC500"
                    stroke-width="1.4" />
                  <circle
                    class="rg-pulse-node"
                    cx="166"
                    cy="204"
                    r="3.5"
                    fill="#231F20"
                    stroke="#FB7185"
                    stroke-width="1.4" />
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="218"
                    y="88"
                    width="186"
                    height="168"
                    rx="10"
                    fill="#2B2728"
                    stroke="rgba(255,255,255,0.14)" />
                  <text x="234" y="114" fill="#FFFFFF" font-size="12.5" font-weight="600">
                    Layer-Lens Overlays
                  </text>
                  <text x="234" y="131" fill="rgba(255,255,255,0.68)" font-size="10">
                    Per-branch delta · 0 copy
                  </text>
                  <rect
                    x="232"
                    y="144"
                    width="158"
                    height="36"
                    rx="6"
                    fill="#231F20"
                    stroke="rgba(245,158,11,0.75)" />
                  <text
                    x="242"
                    y="160"
                    fill="#FFC500"
                    font-size="10.5"
                    font-family="DM Mono, monospace">
                    overlay: feature
                  </text>
                  <text x="242" y="173" fill="rgba(255,255,255,0.7)" font-size="9.5">
                    only changed files re-parsed
                  </text>
                  <rect x="232" y="188" width="158" height="24" rx="4" fill="#343031" />
                  <text
                    x="242"
                    y="204"
                    fill="rgba(255,255,255,0.88)"
                    font-size="10"
                    font-family="DM Mono, monospace">
                    pins: isolated per WT
                  </text>
                  <rect x="232" y="218" width="158" height="24" rx="4" fill="#343031" />
                  <text
                    x="242"
                    y="234"
                    fill="rgba(255,255,255,0.88)"
                    font-size="10"
                    font-family="DM Mono, monospace">
                    delta: +3.0 MiB
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="218"
                    cy="156"
                    r="3.5"
                    fill="#231F20"
                    stroke="#FFC500"
                    stroke-width="1.4" />
                  <circle
                    class="rg-pulse-node"
                    cx="218"
                    cy="204"
                    r="3.5"
                    fill="#231F20"
                    stroke="#FB7185"
                    stroke-width="1.4" />
                  <circle
                    class="rg-pulse-node"
                    cx="404"
                    cy="172"
                    r="3.5"
                    fill="#231F20"
                    stroke="#F59E0B"
                    stroke-width="1.4" />
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="456"
                    y="82"
                    width="200"
                    height="178"
                    rx="12"
                    fill="#231F20"
                    stroke="rgba(245,158,11,0.88)" />
                  <circle cx="474" cy="104" r="3.5" fill="#F59E0B" />
                  <text x="484" y="108" fill="#F59E0B" font-size="12" font-weight="600">
                    Shared Base DB
                  </text>
                  <line x1="556" y1="130" x2="514" y2="170" stroke="#6B6566" stroke-width="1" />
                  <line x1="556" y1="130" x2="598" y2="170" stroke="#6B6566" stroke-width="1" />
                  <line x1="514" y1="170" x2="496" y2="212" stroke="#6B6566" stroke-width="1" />
                  <line x1="514" y1="170" x2="536" y2="212" stroke="#6B6566" stroke-width="1" />
                  <line x1="598" y1="170" x2="582" y2="212" stroke="#F59E0B" stroke-width="1.2" />
                  <line x1="598" y1="170" x2="622" y2="212" stroke="#E10046" stroke-width="1.2" />
                  <circle class="rg-pulse-node" cx="556" cy="130" r="5.5" fill="#FFFFFF" />
                  <circle
                    cx="514"
                    cy="170"
                    r="4.5"
                    fill="#231F20"
                    stroke="#D1CDCE"
                    stroke-width="1.4" />
                  <circle
                    class="rg-pulse-node"
                    cx="598"
                    cy="170"
                    r="4.5"
                    fill="#231F20"
                    stroke="#F59E0B"
                    stroke-width="1.6" />
                  <circle cx="496" cy="212" r="3.8" fill="#8C8688" />
                  <circle cx="536" cy="212" r="3.8" fill="#FFC500" />
                  <circle class="rg-pulse-node" cx="582" cy="212" r="4.2" fill="#FB6E00" />
                  <circle class="rg-pulse-node" cx="622" cy="212" r="4.2" fill="#E10046" />
                  <text
                    x="556"
                    y="246"
                    text-anchor="middle"
                    fill="rgba(255,255,255,0.68)"
                    font-size="9.5"
                    font-family="DM Mono, monospace">
                    1 SQLite/FTS5 · N worktrees
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="456"
                    cy="172"
                    r="3.5"
                    fill="#231F20"
                    stroke="#F59E0B"
                    stroke-width="1.4" />
                  <circle
                    class="rg-pulse-node"
                    cx="656"
                    cy="168"
                    r="3.5"
                    fill="#231F20"
                    stroke="#FFC500"
                    stroke-width="1.4" />
                  <circle
                    class="rg-pulse-node"
                    cx="656"
                    cy="212"
                    r="3.5"
                    fill="#231F20"
                    stroke="#FB7185"
                    stroke-width="1.4" />
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="708"
                    y="96"
                    width="196"
                    height="152"
                    rx="10"
                    fill="#2B2728"
                    stroke="rgba(16,185,129,0.55)" />
                  <text
                    x="724"
                    y="122"
                    fill="#34D399"
                    font-size="10"
                    font-family="DM Mono, monospace">
                    IMPACT DIFF · DEPTH 1
                  </text>
                  <text x="724" y="142" fill="#FFFFFF" font-size="13" font-weight="600">
                    strip_ansi
                  </text>
                  <rect
                    x="722"
                    y="156"
                    width="168"
                    height="34"
                    rx="6"
                    fill="#231F20"
                    stroke="rgba(255,255,255,0.12)" />
                  <text
                    x="732"
                    y="170"
                    fill="rgba(255,255,255,0.68)"
                    font-size="9"
                    font-family="DM Mono, monospace">
                    A (main)
                  </text>
                  <text
                    x="732"
                    y="183"
                    fill="#FFC500"
                    font-size="10"
                    font-family="DM Mono, monospace">
                    unstyle:591
                  </text>
                  <rect
                    x="722"
                    y="198"
                    width="168"
                    height="34"
                    rx="6"
                    fill="#2E1A20"
                    stroke="rgba(225,0,70,0.55)" />
                  <text
                    x="732"
                    y="212"
                    fill="rgba(255,255,255,0.68)"
                    font-size="9"
                    font-family="DM Mono, monospace">
                    B (feature)
                  </text>
                  <text
                    x="732"
                    y="225"
                    fill="#FB7185"
                    font-size="10"
                    font-family="DM Mono, monospace">
                    plain_terminal_text:603
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="708"
                    cy="168"
                    r="3.5"
                    fill="#231F20"
                    stroke="#FFC500"
                    stroke-width="1.4" />
                  <circle
                    class="rg-pulse-node"
                    cx="708"
                    cy="212"
                    r="3.5"
                    fill="#231F20"
                    stroke="#FB7185"
                    stroke-width="1.4" />
                </g>
              </svg>
            </div>

            <!-- TAB 4: LOCAL CLI & MCP -->
            <div v-else class="rgh-stage-canvas">
              <div class="rg-stage-anim rgh-stage-switch-row">
                <button
                  type="button"
                  role="switch"
                  :aria-checked="showOutside ? 'true' : 'false'"
                  aria-labelledby="rgh-outside-switch-label"
                  class="rgh-switch"
                  :class="{ 'is-on': showOutside }"
                  @click="showOutside = !showOutside">
                  <span class="rgh-switch-thumb" aria-hidden="true" />
                </button>
                <span id="rgh-outside-switch-label" class="rgh-switch-label">
                  {{ copy.outsideToggleLabel }}
                </span>
              </div>

              <svg
                viewBox="0 0 920 356"
                role="img"
                :aria-label="current.diagramLabel"
                style="width: 100%; height: auto; display: block"
                fill="none">
                <defs>
                  <filter id="mcp-glow" x="-60%" y="-60%" width="220%" height="220%">
                    <feGaussianBlur stdDeviation="2.8" result="blur" />
                    <feMerge>
                      <feMergeNode in="blur" />
                      <feMergeNode in="SourceGraphic" />
                    </feMerge>
                  </filter>
                </defs>

                <path
                  id="mcp-top-r"
                  d="M 556 84 L 556 34 L 444 34"
                  stroke="#EA7C1B"
                  stroke-width="1.4" />
                <path
                  id="mcp-top-l"
                  d="M 164 34 L 88 34 L 88 124"
                  stroke="#EA7C1B"
                  stroke-width="1.4" />
                <polygon points="83,115 93,115 88,124" fill="#EA7C1B" />

                <path
                  id="mcp-s1"
                  d="M 164 176 L 216 176"
                  class="rg-flow-dash"
                  stroke="#FFC500"
                  stroke-width="1.4"
                  stroke-dasharray="4 6" />
                <path
                  id="mcp-s2"
                  d="M 404 152 L 456 152"
                  class="rg-flow-dash"
                  stroke="#FFC500"
                  stroke-width="1.4"
                  stroke-dasharray="4 6" />
                <path
                  id="mcp-s3"
                  d="M 404 202 L 456 202"
                  class="rg-flow-dash"
                  stroke="#F59E0B"
                  stroke-width="1.4"
                  stroke-dasharray="4 6" />
                <path
                  id="mcp-s4"
                  d="M 656 152 L 708 152"
                  class="rg-flow-dash"
                  stroke="#EA7C1B"
                  stroke-width="1.4"
                  stroke-dasharray="4 6" />
                <path
                  id="mcp-s5"
                  d="M 708 202 L 656 202"
                  class="rg-flow-dash"
                  stroke="#34D399"
                  stroke-width="1.4"
                  stroke-dasharray="4 6" />

                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="mcp-s1"
                  data-dur="1.3"
                  data-delay="0"
                  r="3.6"
                  fill="#FFC500"
                  filter="url(#mcp-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="mcp-s2"
                  data-dur="1.2"
                  data-delay="0.35"
                  r="3.6"
                  fill="#FFC500"
                  filter="url(#mcp-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="mcp-s3"
                  data-dur="1.4"
                  data-delay="0.75"
                  r="3.5"
                  fill="#F59E0B"
                  filter="url(#mcp-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="mcp-s4"
                  data-dur="1.3"
                  data-delay="0.5"
                  r="3.5"
                  fill="#EA7C1B"
                  filter="url(#mcp-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="mcp-s5"
                  data-dur="1.3"
                  data-delay="1.05"
                  r="3.6"
                  fill="#34D399"
                  filter="url(#mcp-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="mcp-top-r"
                  data-dur="1.6"
                  data-delay="0.2"
                  r="3.6"
                  fill="#FFC500"
                  filter="url(#mcp-glow)" />
                <circle
                  class="rg-packet"
                  opacity="0"
                  data-path="mcp-top-l"
                  data-dur="1.6"
                  data-delay="1.0"
                  r="3.6"
                  fill="#EA7C1B"
                  filter="url(#mcp-glow)" />

                <g class="rg-stage-anim">
                  <rect
                    x="164"
                    y="18"
                    width="280"
                    height="30"
                    rx="15"
                    fill="#2E2A2B"
                    stroke="rgba(255,255,255,0.16)" />
                  <text
                    x="304"
                    y="37"
                    text-anchor="middle"
                    fill="rgba(255,255,255,0.92)"
                    font-size="10.5"
                    font-family="DM Mono, monospace">
                    MCP stdio / HTTP · deterministic context
                  </text>
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="16"
                    y="124"
                    width="148"
                    height="104"
                    rx="10"
                    fill="#2B2728"
                    stroke="rgba(255,255,255,0.14)" />
                  <text x="32" y="152" fill="#FFFFFF" font-size="12.5" font-weight="600">
                    Developer / Agent
                  </text>
                  <text x="32" y="172" fill="rgba(255,255,255,0.7)" font-size="10.5">
                    Claude Code, Codex,
                  </text>
                  <text x="32" y="188" fill="rgba(255,255,255,0.7)" font-size="10.5">
                    Cursor, OpenCode or
                  </text>
                  <text x="32" y="204" fill="rgba(255,255,255,0.7)" font-size="10.5">
                    Terminal CLI
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="164"
                    cy="176"
                    r="3.5"
                    fill="#231F20"
                    stroke="#FFC500"
                    stroke-width="1.4" />
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="216"
                    y="84"
                    width="188"
                    height="184"
                    rx="10"
                    fill="#2B2728"
                    stroke="rgba(255,255,255,0.14)" />
                  <text x="232" y="108" fill="#FFFFFF" font-size="12.5" font-weight="600">
                    CLI &amp; MCP Tools
                  </text>
                  <text x="232" y="124" fill="rgba(255,255,255,0.68)" font-size="10">
                    Same deterministic engine
                  </text>
                  <rect
                    x="230"
                    y="136"
                    width="160"
                    height="26"
                    rx="5"
                    fill="#231F20"
                    stroke="rgba(245,158,11,0.75)" />
                  <text
                    x="240"
                    y="153"
                    fill="#FFC500"
                    font-size="10.5"
                    font-family="DM Mono, monospace">
                    rem_graph_explore
                  </text>
                  <rect x="230" y="168" width="160" height="24" rx="4" fill="#343031" />
                  <text
                    x="240"
                    y="184"
                    fill="rgba(255,255,255,0.88)"
                    font-size="10.5"
                    font-family="DM Mono, monospace">
                    rem_graph_flow
                  </text>
                  <rect x="230" y="198" width="160" height="24" rx="4" fill="#343031" />
                  <text
                    x="240"
                    y="214"
                    fill="rgba(255,255,255,0.88)"
                    font-size="10.5"
                    font-family="DM Mono, monospace">
                    rem_graph_callers
                  </text>
                  <rect x="230" y="228" width="160" height="24" rx="4" fill="#343031" />
                  <text
                    x="240"
                    y="244"
                    fill="rgba(255,255,255,0.88)"
                    font-size="10.5"
                    font-family="DM Mono, monospace">
                    rem_graph_node
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="216"
                    cy="176"
                    r="3.5"
                    fill="#231F20"
                    stroke="#FFC500"
                    stroke-width="1.4" />
                  <circle
                    class="rg-pulse-node"
                    cx="404"
                    cy="152"
                    r="3.5"
                    fill="#231F20"
                    stroke="#FFC500"
                    stroke-width="1.4" />
                  <circle
                    class="rg-pulse-node"
                    cx="404"
                    cy="202"
                    r="3.5"
                    fill="#231F20"
                    stroke="#F59E0B"
                    stroke-width="1.4" />
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="456"
                    y="84"
                    width="200"
                    height="184"
                    rx="12"
                    fill="#231F20"
                    stroke="rgba(245,158,11,0.88)" />
                  <circle cx="474" cy="106" r="3.5" fill="#F59E0B" />
                  <text x="484" y="110" fill="#F59E0B" font-size="12" font-weight="600">
                    RemGraph DB
                  </text>
                  <line x1="556" y1="132" x2="608" y2="132" stroke="#6B6566" stroke-width="1" />
                  <line x1="556" y1="132" x2="518" y2="170" stroke="#6B6566" stroke-width="1" />
                  <line x1="556" y1="132" x2="594" y2="170" stroke="#6B6566" stroke-width="1" />
                  <line x1="518" y1="170" x2="500" y2="206" stroke="#6B6566" stroke-width="1" />
                  <line x1="518" y1="170" x2="534" y2="206" stroke="#6B6566" stroke-width="1" />
                  <line x1="594" y1="170" x2="576" y2="206" stroke="#6B6566" stroke-width="1" />
                  <line x1="594" y1="170" x2="614" y2="206" stroke="#6B6566" stroke-width="1" />
                  <polyline
                    points="504,234 540,224 566,242 600,238 622,224"
                    fill="none"
                    stroke="#EA7C1B"
                    stroke-width="1.2" />
                  <circle class="rg-pulse-node" cx="556" cy="132" r="5" fill="#FFFFFF" />
                  <text
                    x="544"
                    y="135"
                    text-anchor="end"
                    fill="#C4BFC0"
                    font-size="9"
                    font-family="DM Mono, monospace">
                    Term
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="608"
                    cy="132"
                    r="4"
                    fill="#231F20"
                    stroke="#F59E0B"
                    stroke-width="1.5" />
                  <text
                    x="617"
                    y="135"
                    fill="#C4BFC0"
                    font-size="8.5"
                    font-family="DM Mono, monospace">
                    Flow
                  </text>
                  <circle
                    cx="518"
                    cy="170"
                    r="4"
                    fill="#231F20"
                    stroke="#D1CDCE"
                    stroke-width="1.3" />
                  <text
                    x="508"
                    y="173"
                    text-anchor="end"
                    fill="#C4BFC0"
                    font-size="9"
                    font-family="DM Mono, monospace">
                    Symbol
                  </text>
                  <circle
                    cx="594"
                    cy="170"
                    r="4"
                    fill="#231F20"
                    stroke="#D1CDCE"
                    stroke-width="1.3" />
                  <text
                    x="630"
                    y="188"
                    text-anchor="middle"
                    fill="#C4BFC0"
                    font-size="8.5"
                    font-family="DM Mono, monospace">
                    Layer
                  </text>
                  <circle cx="500" cy="206" r="3.2" fill="#8C8688" />
                  <text
                    x="492"
                    y="209"
                    text-anchor="end"
                    fill="#B5B0B1"
                    font-size="8.5"
                    font-family="DM Mono, monospace">
                    Caller
                  </text>
                  <circle cx="534" cy="206" r="3.2" fill="#8C8688" />
                  <circle cx="576" cy="206" r="3.2" fill="#8C8688" />
                  <circle cx="614" cy="206" r="3.2" fill="#8C8688" />
                  <circle class="rg-pulse-node" cx="504" cy="234" r="4" fill="#FFC500" />
                  <circle class="rg-pulse-node" cx="540" cy="224" r="4" fill="#FB6E00" />
                  <circle cx="566" cy="242" r="3.8" fill="#E10046" />
                  <circle cx="600" cy="238" r="3.8" fill="#E10046" />
                  <circle cx="622" cy="224" r="3.8" fill="#F0481E" />
                  <text
                    x="644"
                    y="256"
                    text-anchor="end"
                    fill="#B5B0B1"
                    font-size="9"
                    font-family="DM Mono, monospace">
                    SQLite + FTS5
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="456"
                    cy="152"
                    r="3.5"
                    fill="#231F20"
                    stroke="#FFC500"
                    stroke-width="1.4" />
                  <circle
                    class="rg-pulse-node"
                    cx="456"
                    cy="202"
                    r="3.5"
                    fill="#231F20"
                    stroke="#F59E0B"
                    stroke-width="1.4" />
                  <circle
                    class="rg-pulse-node"
                    cx="656"
                    cy="152"
                    r="3.5"
                    fill="#231F20"
                    stroke="#EA7C1B"
                    stroke-width="1.4" />
                  <circle
                    class="rg-pulse-node"
                    cx="656"
                    cy="202"
                    r="3.5"
                    fill="#231F20"
                    stroke="#34D399"
                    stroke-width="1.4" />
                </g>

                <g class="rg-stage-anim">
                  <rect
                    x="708"
                    y="102"
                    width="196"
                    height="148"
                    rx="10"
                    fill="#2B2728"
                    stroke="rgba(255,255,255,0.14)" />
                  <text x="724" y="128" fill="#FFFFFF" font-size="12.5" font-weight="600">
                    Tree-sitter Indexer
                  </text>
                  <text x="724" y="144" fill="rgba(255,255,255,0.68)" font-size="10">
                    Incremental sync on save
                  </text>
                  <rect
                    x="722"
                    y="156"
                    width="168"
                    height="26"
                    rx="5"
                    fill="#231F20"
                    stroke="rgba(245,158,11,0.75)" />
                  <text
                    x="732"
                    y="173"
                    fill="#FFC500"
                    font-size="10.5"
                    font-family="DM Mono, monospace">
                    No LLM required
                  </text>
                  <rect x="722" y="188" width="168" height="24" rx="4" fill="#343031" />
                  <text x="732" y="204" fill="rgba(255,255,255,0.88)" font-size="10.5">
                    Symbols, calls &amp; imports
                  </text>
                  <rect x="722" y="218" width="168" height="24" rx="4" fill="#343031" />
                  <text x="732" y="234" fill="rgba(255,255,255,0.88)" font-size="10.5">
                    Multi-worktree layers
                  </text>
                  <circle
                    class="rg-pulse-node"
                    cx="708"
                    cy="152"
                    r="3.5"
                    fill="#231F20"
                    stroke="#EA7C1B"
                    stroke-width="1.4" />
                  <circle
                    class="rg-pulse-node"
                    cx="708"
                    cy="202"
                    r="3.5"
                    fill="#231F20"
                    stroke="#34D399"
                    stroke-width="1.4" />
                </g>

                <line
                  x1="16"
                  y1="296"
                  x2="904"
                  y2="296"
                  :stroke="showOutside ? 'rgba(16,185,129,0.85)' : 'rgba(255,255,255,0.16)'"
                  stroke-dasharray="4 5" />
                <text
                  x="16"
                  y="318"
                  fill="rgba(255,255,255,0.68)"
                  font-size="9.5"
                  font-family="DM Mono, monospace"
                  letter-spacing="1.2">
                  YOUR MACHINE (100% LOCAL)
                </text>
                <text
                  x="16"
                  y="340"
                  :fill="showOutside ? '#34D399' : 'rgba(255,255,255,0.58)'"
                  font-size="9.5"
                  font-family="DM Mono, monospace"
                  letter-spacing="1.2">
                  OUTSIDE NETWORK
                </text>

                <text
                  x="668"
                  y="330"
                  text-anchor="end"
                  :fill="showOutside ? '#34D399' : 'rgba(255,255,255,0.62)'"
                  font-size="9.5"
                  font-family="DM Mono, monospace">
                  zero telemetry · zero API keys · zero code upload
                </text>
                <rect
                  x="686"
                  y="310"
                  width="218"
                  height="34"
                  rx="8"
                  :fill="showOutside ? 'rgba(16,185,129,0.14)' : 'rgba(43,39,40,0.72)'"
                  :stroke="showOutside ? '#10B981' : 'rgba(255,255,255,0.24)'"
                  stroke-dasharray="4 4" />
                <text
                  x="795"
                  y="331"
                  text-anchor="middle"
                  :fill="showOutside ? '#34D399' : 'rgba(255,255,255,0.84)'"
                  font-size="10.5"
                  font-family="DM Mono, monospace">
                  Nothing leaves your machine ✓
                </text>
              </svg>
            </div>
          </div>

          <!-- Details 2-Column -->
          <div ref="detailsRef" class="rgh-workload-details">
            <div>
              <div class="rgh-workload-title-row">
                <h3 class="rgh-workload-title">{{ current.title }}</h3>
                <span v-if="current.badge" class="rgh-badge rgh-badge-fire">{{
                  current.badge
                }}</span>
              </div>
              <p class="rgh-workload-desc">{{ current.description }}</p>
              <a :href="link(current.href)" class="rgh-workload-cta"> {{ current.cta }} → </a>
            </div>

            <div class="rgh-meta-list">
              <div class="rgh-meta-row">
                <div class="rgh-meta-k">{{ copy.inputsLabel }}</div>
                <p class="rgh-meta-v">{{ current.inputs }}</p>
              </div>
              <div class="rgh-meta-row">
                <div class="rgh-meta-k">{{ copy.worksWithLabel }}</div>
                <p class="rgh-meta-v">{{ current.worksWith }}</p>
              </div>
              <div class="rgh-meta-row">
                <div class="rgh-meta-k">{{ copy.outputsLabel }}</div>
                <p class="rgh-meta-v">{{ current.outputs }}</p>
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- Metrics Strip -->
      <div class="rgh-metrics-wrap js-reveal-metrics">
        <div class="rgh-spectrum" />
        <div class="rgh-metrics">
          <div v-for="metric in copy.metrics" :key="metric.value" class="js-metric-item">
            <div class="rgh-metric-val">{{ metric.value }}</div>
            <div class="rgh-metric-lbl">{{ metric.label }}</div>
          </div>
        </div>
        <div class="rgh-spectrum" />
      </div>

      <!-- Layer-Lens Callout Banner -->
      <div class="rgh-banner-dark js-reveal-up">
        <div class="rgh-banner-left">
          <div class="rgh-banner-icon">
            <img src="/icons/layer-lens.svg" alt="" aria-hidden="true" />
          </div>
          <div>
            <div class="rgh-banner-title">{{ copy.bannerTitle }}</div>
            <p class="rgh-banner-desc">{{ copy.bannerDesc }}</p>
          </div>
        </div>
        <a :href="link('/layer-lens')" class="rgh-banner-cta">
          {{ copy.bannerCta }}
        </a>
      </div>
    </div>
  </section>
</template>
