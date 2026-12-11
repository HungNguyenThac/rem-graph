<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { gsap } from "gsap";
import type { HomeLocale } from "../data";

export type FlowDiagramKind =
  | "engine-overview"
  | "engine-daemon"
  | "layer-lens-overview"
  | "layer-lens-isolation"
  | "business-flows"
  | "terms-hybrid"
  | "graphrag-pipeline"
  | "ai-memory-repo"
  | "agentic-mcp-worktrees"
  | "knowledge-graph-extract";

const props = withDefaults(
  defineProps<{
    kind: FlowDiagramKind;
    locale?: HomeLocale;
    ariaLabel: string;
    caption?: string;
  }>(),
  {
    locale: "en",
    caption: "",
  },
);

const UI_LABELS: Record<
  HomeLocale,
  {
    wtA: string;
    wtB: string;
    flowVerified: string;
    flowDrifted: string;
  }
> = {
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

watch(activeBranch, async () => {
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
      <!-- 1. ENGINE OVERVIEW: Parse -> Resolve -> SQLite/FTS5 -> CLI / MCP / Viewer -->
      <svg
        v-if="props.kind === 'engine-overview'"
        viewBox="0 0 640 340"
        role="img"
        :aria-label="props.ariaLabel"
        class="rgh-flow-svg"
        fill="none"
      >
        <defs>
          <linearGradient id="eo-amber" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#FFC500" />
            <stop offset="100%" stop-color="#F0481E" />
          </linearGradient>
          <filter id="eo-glow" x="-60%" y="-60%" width="220%" height="220%">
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
          stroke-dasharray="4 6"
        />

        <!-- Main input & fan-out paths -->
        <path id="eo-in" d="M 130 166 L 166 166" class="rg-flow-dash" stroke="url(#eo-amber)" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="eo-out-1" d="M 436 116 C 464 116 462 84 488 84" class="rg-flow-dash" stroke="#34D399" stroke-width="1.4" stroke-dasharray="4 6" />
        <path id="eo-out-2" d="M 436 166 L 488 166" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="eo-out-3" d="M 436 220 C 464 220 462 252 488 252" class="rg-flow-dash" stroke="#FB923C" stroke-width="1.4" stroke-dasharray="4 6" />

        <!-- Source Repo box -->
        <g class="rg-stage-anim">
          <rect x="14" y="114" width="116" height="104" rx="10" fill="#2B2728" stroke="rgba(255,255,255,0.16)" />
          <text x="72" y="142" text-anchor="middle" fill="#FFFFFF" font-size="12" font-weight="600">Source Repo</text>
          <text x="72" y="162" text-anchor="middle" fill="#FFC500" font-size="10" font-family="DM Mono, monospace">38 Languages</text>
          <text x="72" y="180" text-anchor="middle" fill="rgba(255,255,255,0.65)" font-size="9" font-family="DM Mono, monospace">TS · Rust · Py</text>
          <text x="72" y="195" text-anchor="middle" fill="rgba(255,255,255,0.65)" font-size="9" font-family="DM Mono, monospace">Go · Vue · Godot</text>
        </g>

        <!-- Central RemGraph Rust Binary -->
        <g class="rg-stage-anim">
          <rect x="166" y="48" width="270" height="240" rx="12" fill="#231F20" stroke="rgba(245,158,11,0.8)" />
          <circle cx="184" cy="70" r="3.5" fill="#F59E0B" />
          <text x="195" y="74" fill="#F59E0B" font-size="11.5" font-weight="600">RemGraph Rust Binary</text>
          <text x="422" y="74" text-anchor="end" fill="rgba(255,255,255,0.62)" font-size="9" font-family="DM Mono, monospace">0 LLM calls</text>

          <!-- Internal pipeline S-curve -->
          <path id="eo-p1" d="M 218 134 L 301 134" stroke="rgba(255,197,0,0.45)" stroke-width="1.3" />
          <path id="eo-p2" d="M 315 134 L 384 134" stroke="rgba(255,197,0,0.45)" stroke-width="1.3" />
          <path id="eo-p3" d="M 398 134 C 420 134 420 184 388 184 L 222 184 C 194 184 194 232 214 232" stroke="rgba(255,197,0,0.36)" stroke-width="1.3" />
          <path id="eo-p4" d="M 228 232 L 301 232" stroke="rgba(255,197,0,0.45)" stroke-width="1.3" />
          <path id="eo-p5" d="M 315 232 L 384 232" stroke="rgba(255,197,0,0.45)" stroke-width="1.3" />

          <text x="211" y="114" text-anchor="middle" fill="rgba(255,255,255,0.85)" font-size="9" font-family="DM Mono, monospace">TREE-SITTER</text>
          <circle class="rg-pulse-node" cx="211" cy="134" r="6.5" fill="url(#eo-amber)" filter="url(#eo-glow)" />

          <text x="308" y="114" text-anchor="middle" fill="rgba(255,255,255,0.85)" font-size="9" font-family="DM Mono, monospace">RESOLVE</text>
          <circle class="rg-pulse-node" cx="308" cy="134" r="6.5" fill="url(#eo-amber)" filter="url(#eo-glow)" />

          <text x="391" y="114" text-anchor="middle" fill="rgba(255,255,255,0.85)" font-size="9" font-family="DM Mono, monospace">CONFIDENCE</text>
          <circle class="rg-pulse-node" cx="391" cy="134" r="6.5" fill="url(#eo-amber)" filter="url(#eo-glow)" />

          <text x="221" y="216" text-anchor="middle" fill="rgba(255,255,255,0.85)" font-size="9" font-family="DM Mono, monospace">SQLITE WAL</text>
          <circle class="rg-pulse-node" cx="221" cy="232" r="6.5" fill="url(#eo-amber)" filter="url(#eo-glow)" />

          <text x="308" y="216" text-anchor="middle" fill="rgba(255,255,255,0.85)" font-size="9" font-family="DM Mono, monospace">FTS5 INDEX</text>
          <circle class="rg-pulse-node" cx="308" cy="232" r="6.5" fill="url(#eo-amber)" filter="url(#eo-glow)" />

          <text x="391" y="216" text-anchor="middle" fill="rgba(255,255,255,0.85)" font-size="9" font-family="DM Mono, monospace">9 ms p50</text>
          <circle class="rg-pulse-node" cx="391" cy="232" r="6.5" fill="url(#eo-amber)" filter="url(#eo-glow)" />

          <text x="301" y="272" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9" font-family="DM Mono, monospace">byte-stable incremental sync</text>

          <circle class="rg-packet" data-path="eo-p1" data-dur="1.3" data-delay="0.1" r="3.4" fill="#FFC500" filter="url(#eo-glow)" />
          <circle class="rg-packet" data-path="eo-p2" data-dur="1.2" data-delay="0.45" r="3.4" fill="#FFC500" filter="url(#eo-glow)" />
          <circle class="rg-packet" data-path="eo-p3" data-dur="2.1" data-delay="0.75" r="3.4" fill="#FB6E00" filter="url(#eo-glow)" />
          <circle class="rg-packet" data-path="eo-p4" data-dur="1.3" data-delay="1.2" r="3.4" fill="#FFC500" filter="url(#eo-glow)" />
          <circle class="rg-packet" data-path="eo-p5" data-dur="1.2" data-delay="1.55" r="3.4" fill="#FFC500" filter="url(#eo-glow)" />
        </g>

        <!-- Three surfaces on the right -->
        <g class="rg-stage-anim">
          <rect x="488" y="56" width="138" height="58" rx="9" fill="#1B2B25" stroke="rgba(52,211,153,0.65)" />
          <text x="557" y="80" text-anchor="middle" fill="#34D399" font-size="10.5" font-family="DM Mono, monospace">TERMINAL CLI</text>
          <text x="557" y="98" text-anchor="middle" fill="rgba(255,255,255,0.78)" font-size="9.5" font-family="DM Mono, monospace">callers · impact</text>

          <rect x="488" y="137" width="138" height="58" rx="9" fill="#2B2728" stroke="rgba(255,197,0,0.6)" />
          <text x="557" y="161" text-anchor="middle" fill="#FFC500" font-size="10.5" font-family="DM Mono, monospace">MCP SERVER</text>
          <text x="557" y="179" text-anchor="middle" fill="rgba(255,255,255,0.78)" font-size="9.5" font-family="DM Mono, monospace">15+ AI agents</text>

          <rect x="488" y="222" width="138" height="58" rx="9" fill="#2B2728" stroke="rgba(251,146,60,0.6)" />
          <text x="557" y="246" text-anchor="middle" fill="#FB923C" font-size="10.5" font-family="DM Mono, monospace">VIEWER UI</text>
          <text x="557" y="264" text-anchor="middle" fill="rgba(255,255,255,0.78)" font-size="9.5" font-family="DM Mono, monospace">127.0.0.1:4747</text>
        </g>

        <!-- Bottom telemetry bar -->
        <text x="320" y="318" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9.5" font-family="DM Mono, monospace">
          100% ON-DEVICE · BUNDLED SQLITE/FTS5 · ZERO CLOUD UPLOAD
        </text>

        <circle class="rg-packet" data-path="eo-in" data-dur="1.1" data-delay="0" r="3.6" fill="#FFC500" filter="url(#eo-glow)" />
        <circle class="rg-packet" data-path="eo-out-1" data-dur="1.3" data-delay="0.3" r="3.6" fill="#34D399" filter="url(#eo-glow)" />
        <circle class="rg-packet" data-path="eo-out-2" data-dur="1.2" data-delay="0.65" r="3.6" fill="#FFC500" filter="url(#eo-glow)" />
        <circle class="rg-packet" data-path="eo-out-3" data-dur="1.3" data-delay="1.0" r="3.6" fill="#FB923C" filter="url(#eo-glow)" />
        <circle class="rg-packet" data-path="eo-ret" data-dur="3.4" data-delay="1.2" r="3.4" fill="#FFC500" filter="url(#eo-glow)" />
      </svg>

      <!-- 2. ENGINE DAEMON: File Watcher -> Shared Local Daemon (70-525 MiB) -> Agents/CLI -->
      <svg
        v-else-if="props.kind === 'engine-daemon'"
        viewBox="0 0 640 330"
        role="img"
        :aria-label="props.ariaLabel"
        class="rgh-flow-svg"
        fill="none"
      >
        <defs>
          <filter id="ed-glow" x="-60%" y="-60%" width="220%" height="220%">
            <feGaussianBlur stdDeviation="2.8" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        <path id="ed-in-1" d="M 142 124 L 194 124" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="ed-in-2" d="M 142 204 L 194 204" class="rg-flow-dash" stroke="#FB923C" stroke-width="1.4" stroke-dasharray="4 6" />
        <path id="ed-out-1" d="M 432 104 C 460 104 460 66 488 66" class="rg-flow-dash" stroke="#34D399" stroke-width="1.4" stroke-dasharray="4 6" />
        <path id="ed-out-2" d="M 432 146 C 460 146 460 132 488 132" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.4" stroke-dasharray="4 6" />
        <path id="ed-out-3" d="M 432 188 C 460 188 460 198 488 198" class="rg-flow-dash" stroke="#F472B6" stroke-width="1.4" stroke-dasharray="4 6" />
        <path id="ed-out-4" d="M 432 230 C 460 230 460 264 488 264" class="rg-flow-dash" stroke="#60A5FA" stroke-width="1.4" stroke-dasharray="4 6" />

        <!-- Left inputs -->
        <g class="rg-stage-anim">
          <rect x="14" y="88" width="128" height="72" rx="10" fill="#2B2728" stroke="rgba(255,197,0,0.55)" />
          <text x="78" y="114" text-anchor="middle" fill="#FFC500" font-size="10" font-family="DM Mono, monospace">FS WATCHER</text>
          <text x="78" y="133" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">File Saves</text>
          <text x="78" y="149" text-anchor="middle" fill="rgba(255,255,255,0.62)" font-size="9" font-family="DM Mono, monospace">2 s debounce</text>

          <rect x="14" y="172" width="128" height="64" rx="10" fill="#2B2728" stroke="rgba(255,255,255,0.16)" />
          <text x="78" y="196" text-anchor="middle" fill="#FB923C" font-size="9.5" font-family="DM Mono, monospace">INCREMENTAL</text>
          <text x="78" y="214" text-anchor="middle" fill="#FFFFFF" font-size="11" font-weight="600">size/mtime → sha256</text>
        </g>

        <!-- Center Shared Daemon -->
        <g class="rg-stage-anim">
          <rect x="194" y="54" width="238" height="222" rx="12" fill="#231F20" stroke="rgba(245,158,11,0.85)" />
          <circle cx="212" cy="76" r="3.5" fill="#34D399" class="rg-pulse-node" />
          <text x="223" y="80" fill="#F59E0B" font-size="12" font-weight="600">Shared Local Daemon</text>

          <rect x="210" y="96" width="206" height="44" rx="8" fill="#2B2728" stroke="rgba(255,255,255,0.12)" />
          <text x="222" y="114" fill="#34D399" font-size="9.5" font-family="DM Mono, monospace">MEMORY FOOTPRINT</text>
          <text x="222" y="131" fill="#FFFFFF" font-size="12" font-weight="600">70–525 MiB shared RAM</text>

          <rect x="210" y="148" width="206" height="44" rx="8" fill="#2B2728" stroke="rgba(255,255,255,0.12)" />
          <text x="222" y="166" fill="#FFC500" font-size="9.5" font-family="DM Mono, monospace">SINGLE WAL STORE</text>
          <text x="222" y="183" fill="rgba(255,255,255,0.85)" font-size="10.5" font-family="DM Mono, monospace">.rem-graph/rem-graph.db</text>

          <rect x="210" y="200" width="206" height="58" rx="8" fill="#1B2B25" stroke="rgba(52,211,153,0.45)" />
          <text x="222" y="219" fill="#34D399" font-size="9.5" font-family="DM Mono, monospace">LIVE DISK RE-READ</text>
          <text x="222" y="235" fill="rgba(255,255,255,0.8)" font-size="9.5">Zero stale line numbers ·</text>
          <text x="222" y="249" fill="rgba(255,255,255,0.8)" font-size="9.5">auto-exits when idle</text>

          <circle class="rg-pulse-node" cx="194" cy="124" r="3.5" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
          <circle class="rg-pulse-node" cx="194" cy="204" r="3.5" fill="#231F20" stroke="#FB923C" stroke-width="1.5" />
          <circle class="rg-pulse-node" cx="432" cy="104" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />
          <circle class="rg-pulse-node" cx="432" cy="146" r="3.5" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
          <circle class="rg-pulse-node" cx="432" cy="188" r="3.5" fill="#231F20" stroke="#F472B6" stroke-width="1.5" />
          <circle class="rg-pulse-node" cx="432" cy="230" r="3.5" fill="#231F20" stroke="#60A5FA" stroke-width="1.5" />
        </g>

        <!-- Right clients -->
        <g class="rg-stage-anim">
          <rect x="488" y="42" width="138" height="48" rx="8" fill="#2B2728" stroke="rgba(52,211,153,0.5)" />
          <text x="557" y="63" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">Claude Code</text>
          <text x="557" y="79" text-anchor="middle" fill="#34D399" font-size="9" font-family="DM Mono, monospace">MCP stdio</text>

          <rect x="488" y="108" width="138" height="48" rx="8" fill="#2B2728" stroke="rgba(255,197,0,0.5)" />
          <text x="557" y="129" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">Cursor / Zed</text>
          <text x="557" y="145" text-anchor="middle" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">MCP stdio / HTTP</text>

          <rect x="488" y="174" width="138" height="48" rx="8" fill="#2B2728" stroke="rgba(244,114,182,0.5)" />
          <text x="557" y="195" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">Codex / OpenCode</text>
          <text x="557" y="211" text-anchor="middle" fill="#F472B6" font-size="9" font-family="DM Mono, monospace">Shared IPC lease</text>

          <rect x="488" y="240" width="138" height="48" rx="8" fill="#2B2728" stroke="rgba(96,165,250,0.5)" />
          <text x="557" y="261" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">Terminal / CI</text>
          <text x="557" y="277" text-anchor="middle" fill="#60A5FA" font-size="9" font-family="DM Mono, monospace">REM_GRAPH_NO_DAEMON=1</text>
        </g>

        <text x="320" y="312" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9.5" font-family="DM Mono, monospace">
          ONE SHARED PROCESS PER REPO · ZERO DUPLICATE WATCHERS
        </text>

        <circle class="rg-packet" data-path="ed-in-1" data-dur="1.2" data-delay="0" r="3.6" fill="#FFC500" filter="url(#ed-glow)" />
        <circle class="rg-packet" data-path="ed-in-2" data-dur="1.3" data-delay="0.5" r="3.4" fill="#FB923C" filter="url(#ed-glow)" />
        <circle class="rg-packet" data-path="ed-out-1" data-dur="1.3" data-delay="0.2" r="3.5" fill="#34D399" filter="url(#ed-glow)" />
        <circle class="rg-packet" data-path="ed-out-2" data-dur="1.2" data-delay="0.55" r="3.5" fill="#FFC500" filter="url(#ed-glow)" />
        <circle class="rg-packet" data-path="ed-out-3" data-dur="1.3" data-delay="0.85" r="3.5" fill="#F472B6" filter="url(#ed-glow)" />
        <circle class="rg-packet" data-path="ed-out-4" data-dur="1.4" data-delay="1.15" r="3.5" fill="#60A5FA" filter="url(#ed-glow)" />
      </svg>

      <!-- 3. LAYER-LENS OVERVIEW: Shared main Root DB -> 3 Parallel Worktree Delta Layers -->
      <svg
        v-else-if="props.kind === 'layer-lens-overview'"
        viewBox="0 0 640 340"
        role="img"
        :aria-label="props.ariaLabel"
        class="rgh-flow-svg"
        fill="none"
      >
        <defs>
          <filter id="llo-glow" x="-60%" y="-60%" width="220%" height="220%">
            <feGaussianBlur stdDeviation="2.8" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        <!-- Paths from root store to worktree overlays & results -->
        <path id="llo-b1" d="M 218 118 C 254 118 254 74 292 74" class="rg-flow-dash" stroke="#34D399" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="llo-b2" d="M 218 168 L 292 168" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.6" stroke-dasharray="4 6" />
        <path id="llo-b3" d="M 218 218 C 254 218 254 262 292 262" class="rg-flow-dash" stroke="#F472B6" stroke-width="1.5" stroke-dasharray="4 6" />

        <path id="llo-r1" d="M 464 74 L 502 74" class="rg-flow-dash" stroke="#34D399" stroke-width="1.4" stroke-dasharray="4 6" />
        <path id="llo-r2" d="M 464 168 L 502 168" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="llo-r3" d="M 464 262 L 502 262" class="rg-flow-dash" stroke="#F472B6" stroke-width="1.4" stroke-dasharray="4 6" />

        <!-- Shared Root DB -->
        <g class="rg-stage-anim">
          <rect x="14" y="64" width="204" height="208" rx="12" fill="#231F20" stroke="rgba(245,158,11,0.88)" />
          <circle cx="32" cy="86" r="3.5" fill="#F59E0B" />
          <text x="43" y="90" fill="#F59E0B" font-size="11.5" font-weight="600">Shared main Root DB</text>
          <text x="32" y="110" fill="rgba(255,255,255,0.68)" font-size="9.5" font-family="DM Mono, monospace">SQLite/FTS5 · MVCC</text>

          <!-- Mini graph inside root DB -->
          <line x1="116" y1="136" x2="74" y2="174" stroke="#6B6566" stroke-width="1" />
          <line x1="116" y1="136" x2="158" y2="174" stroke="#6B6566" stroke-width="1" />
          <line x1="74" y1="174" x2="56" y2="210" stroke="#6B6566" stroke-width="1" />
          <line x1="74" y1="174" x2="96" y2="210" stroke="#6B6566" stroke-width="1" />
          <line x1="158" y1="174" x2="140" y2="210" stroke="#F59E0B" stroke-width="1.2" />
          <line x1="158" y1="174" x2="176" y2="210" stroke="#F472B6" stroke-width="1.2" />
          <circle class="rg-pulse-node" cx="116" cy="136" r="5" fill="#FFFFFF" />
          <circle cx="74" cy="174" r="4" fill="#231F20" stroke="#D1CDCE" stroke-width="1.3" />
          <circle class="rg-pulse-node" cx="158" cy="174" r="4.5" fill="#231F20" stroke="#F59E0B" stroke-width="1.5" />
          <circle cx="56" cy="210" r="3.5" fill="#8C8688" />
          <circle cx="96" cy="210" r="3.5" fill="#34D399" />
          <circle class="rg-pulse-node" cx="140" cy="210" r="4" fill="#FFC500" />
          <circle class="rg-pulse-node" cx="176" cy="210" r="4" fill="#F472B6" />

          <rect x="28" y="232" width="176" height="26" rx="5" fill="#2B2728" />
          <text x="116" y="249" text-anchor="middle" fill="#FFC500" font-size="9.5" font-family="DM Mono, monospace">2,949 MiB indexed once</text>

          <circle class="rg-pulse-node" cx="218" cy="118" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.4" />
          <circle class="rg-pulse-node" cx="218" cy="168" r="3.5" fill="#231F20" stroke="#FFC500" stroke-width="1.4" />
          <circle class="rg-pulse-node" cx="218" cy="218" r="3.5" fill="#231F20" stroke="#F472B6" stroke-width="1.4" />
        </g>

        <!-- Parallel Delta Layers -->
        <g class="rg-stage-anim">
          <rect x="292" y="42" width="172" height="64" rx="9" fill="#1B2B25" stroke="rgba(52,211,153,0.65)" />
          <text x="306" y="64" fill="#34D399" font-size="9.5" font-family="DM Mono, monospace">ROOT LAYER · main</text>
          <text x="306" y="82" fill="#FFFFFF" font-size="11.5" font-weight="600">0 B extra copy</text>
          <text x="306" y="97" fill="rgba(255,255,255,0.68)" font-size="9" font-family="DM Mono, monospace">callers p50: 10 ms</text>

          <rect x="292" y="136" width="172" height="64" rx="9" fill="#2B2523" stroke="rgba(255,197,0,0.75)" />
          <text x="306" y="158" fill="#FFC500" font-size="9.5" font-family="DM Mono, monospace">DELTA · ticket/feat/1</text>
          <text x="306" y="176" fill="#FFFFFF" font-size="11.5" font-weight="600">+3.0 MiB · 8.1 s</text>
          <text x="306" y="191" fill="rgba(255,255,255,0.7)" font-size="9" font-family="DM Mono, monospace">980× smaller than full</text>

          <rect x="292" y="230" width="172" height="64" rx="9" fill="#2D1F2A" stroke="rgba(244,114,182,0.68)" />
          <text x="306" y="252" fill="#F472B6" font-size="9.5" font-family="DM Mono, monospace">CHAIN · buffer/auth</text>
          <text x="306" y="270" fill="#FFFFFF" font-size="11.5" font-weight="600">init --parent</text>
          <text x="306" y="285" fill="rgba(255,255,255,0.7)" font-size="9" font-family="DM Mono, monospace">main → buffer → ticket</text>
        </g>

        <!-- Right Agents -->
        <g class="rg-stage-anim">
          <rect x="502" y="50" width="124" height="48" rx="8" fill="#2B2728" stroke="rgba(52,211,153,0.45)" />
          <text x="564" y="71" text-anchor="middle" fill="#FFFFFF" font-size="11" font-weight="600">Agent A</text>
          <text x="564" y="87" text-anchor="middle" fill="#34D399" font-size="9" font-family="DM Mono, monospace">-p main</text>

          <rect x="502" y="144" width="124" height="48" rx="8" fill="#2B2728" stroke="rgba(255,197,0,0.5)" />
          <text x="564" y="165" text-anchor="middle" fill="#FFFFFF" font-size="11" font-weight="600">Agent B</text>
          <text x="564" y="181" text-anchor="middle" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">-p wt-ticket-1</text>

          <rect x="502" y="238" width="124" height="48" rx="8" fill="#2B2728" stroke="rgba(244,114,182,0.5)" />
          <text x="564" y="259" text-anchor="middle" fill="#FFFFFF" font-size="11" font-weight="600">Agent C</text>
          <text x="564" y="275" text-anchor="middle" fill="#F472B6" font-size="9" font-family="DM Mono, monospace">-p wt-auth</text>
        </g>

        <text x="320" y="322" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9.5" font-family="DM Mono, monospace">
          1 PHYSICAL SQLITE STORE · N PARALLEL GIT WORKTREES · ZERO INDEX DUPLICATION
        </text>

        <circle class="rg-packet" data-path="llo-b1" data-dur="1.4" data-delay="0" r="3.5" fill="#34D399" filter="url(#llo-glow)" />
        <circle class="rg-packet" data-path="llo-b2" data-dur="1.2" data-delay="0.35" r="3.8" fill="#FFC500" filter="url(#llo-glow)" />
        <circle class="rg-packet" data-path="llo-b3" data-dur="1.4" data-delay="0.7" r="3.5" fill="#F472B6" filter="url(#llo-glow)" />
        <circle class="rg-packet" data-path="llo-r1" data-dur="1.1" data-delay="0.5" r="3.4" fill="#34D399" filter="url(#llo-glow)" />
        <circle class="rg-packet" data-path="llo-r2" data-dur="1.1" data-delay="0.85" r="3.6" fill="#FFC500" filter="url(#llo-glow)" />
        <circle class="rg-packet" data-path="llo-r3" data-dur="1.1" data-delay="1.2" r="3.4" fill="#F472B6" filter="url(#llo-glow)" />
      </svg>

      <!-- 4. LAYER-LENS ISOLATION: Interactive Worktree A vs Worktree B Callers Diff -->
      <div v-else-if="props.kind === 'layer-lens-isolation'" class="rgh-flow-interactive">
        <div class="rgh-flow-toolbar">
          <span class="rgh-mono rgh-flow-toolbar-meta">
            rem-graph impact <span style="color: #ffc500">strip_ansi</span> --depth 1
          </span>
          <div class="rgh-wt-switcher">
            <button
              type="button"
              class="rgh-mono rgh-wt-btn"
              :class="{ 'is-a': activeBranch === 'A' }"
              :aria-pressed="activeBranch === 'A'"
              @click="activeBranch = 'A'"
            >
              {{ labels.wtA }}
            </button>
            <button
              type="button"
              class="rgh-mono rgh-wt-btn"
              :class="{ 'is-b': activeBranch === 'B' }"
              :aria-pressed="activeBranch === 'B'"
              @click="activeBranch = 'B'"
            >
              {{ labels.wtB }}
            </button>
          </div>
        </div>

        <svg
          viewBox="0 0 640 286"
          role="img"
          :aria-label="props.ariaLabel"
          class="rgh-flow-svg"
          fill="none"
        >
          <defs>
            <filter id="lli-glow" x="-60%" y="-60%" width="220%" height="220%">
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
            :stroke="activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.2)'"
            :stroke-width="activeBranch === 'A' ? 1.8 : 1.1"
            :stroke-dasharray="activeBranch === 'A' ? 'none' : '4 5'"
          />
          <path
            id="lli-in-b"
            d="M 156 196 L 222 196 L 222 158 L 260 158"
            :stroke="activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.2)'"
            :stroke-width="activeBranch === 'B' ? 1.8 : 1.1"
            :stroke-dasharray="activeBranch === 'B' ? 'none' : '4 5'"
          />
          <path
            id="lli-out-a"
            d="M 412 132 L 444 132 L 444 96 L 474 96"
            :stroke="activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.2)'"
            :stroke-width="activeBranch === 'A' ? 1.8 : 1.1"
            :stroke-dasharray="activeBranch === 'A' ? 'none' : '4 5'"
          />
          <path
            id="lli-out-b"
            d="M 412 158 L 444 158 L 444 196 L 474 196"
            :stroke="activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.2)'"
            :stroke-width="activeBranch === 'B' ? 1.8 : 1.1"
            :stroke-dasharray="activeBranch === 'B' ? 'none' : '4 5'"
          />

          <!-- Isolation barrier line -->
          <line x1="20" y1="146" x2="210" y2="146" stroke="rgba(255,255,255,0.16)" stroke-dasharray="3 4" />
          <line x1="456" y1="146" x2="622" y2="146" stroke="rgba(255,255,255,0.16)" stroke-dasharray="3 4" />

          <!-- Left Worktrees -->
          <g class="rg-stage-anim">
            <rect
              x="14"
              y="60"
              width="142"
              height="72"
              rx="9"
              :fill="activeBranch === 'A' ? '#1B2B25' : '#2B2728'"
              :stroke="activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.14)'"
            />
            <text x="28" y="84" :fill="activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.55)'" font-size="9.5" font-family="DM Mono, monospace">WORKTREE A</text>
            <text x="28" y="102" fill="#FFFFFF" font-size="12" font-weight="600">branch: main</text>
            <text x="28" y="119" fill="rgba(255,255,255,0.65)" font-size="9" font-family="DM Mono, monospace">root layer</text>

            <rect
              x="14"
              y="160"
              width="142"
              height="72"
              rx="9"
              :fill="activeBranch === 'B' ? '#2E1A20' : '#2B2728'"
              :stroke="activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.14)'"
            />
            <text x="28" y="184" :fill="activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.55)'" font-size="9.5" font-family="DM Mono, monospace">WORKTREE B</text>
            <text x="28" y="202" fill="#FFFFFF" font-size="12" font-weight="600">ticket/feat/1</text>
            <text x="28" y="219" fill="rgba(255,255,255,0.65)" font-size="9" font-family="DM Mono, monospace">+3.0 MiB delta</text>
          </g>

          <!-- Center MVCC Layer-Lens Engine -->
          <g class="rg-stage-anim">
            <rect x="260" y="76" width="152" height="138" rx="12" fill="#231F20" stroke="rgba(245,158,11,0.85)" />
            <circle cx="278" cy="98" r="3.5" fill="#F59E0B" />
            <text x="288" y="102" fill="#F59E0B" font-size="11" font-weight="600">Layer-Lens MVCC</text>
            <text x="336" y="128" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">Target Symbol</text>
            <rect x="276" y="138" width="120" height="26" rx="5" fill="#2B2728" stroke="rgba(255,197,0,0.55)" />
            <text x="336" y="155" text-anchor="middle" fill="#FFC500" font-size="10.5" font-family="DM Mono, monospace">strip_ansi</text>
            <text x="336" y="184" text-anchor="middle" fill="rgba(255,255,255,0.68)" font-size="9" font-family="DM Mono, monospace">0 cross-branch</text>
            <text x="336" y="198" text-anchor="middle" fill="#34D399" font-size="9" font-family="DM Mono, monospace">leakage ✓</text>

            <circle class="rg-pulse-node" cx="260" cy="132" r="3.5" fill="#231F20" :stroke="activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.3)'" stroke-width="1.5" />
            <circle class="rg-pulse-node" cx="260" cy="158" r="3.5" fill="#231F20" :stroke="activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.3)'" stroke-width="1.5" />
            <circle class="rg-pulse-node" cx="412" cy="132" r="3.5" fill="#231F20" :stroke="activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.3)'" stroke-width="1.5" />
            <circle class="rg-pulse-node" cx="412" cy="158" r="3.5" fill="#231F20" :stroke="activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.3)'" stroke-width="1.5" />
          </g>

          <!-- Right Isolated Outputs -->
          <g class="rg-stage-anim">
            <rect
              x="474"
              y="60"
              width="152"
              height="72"
              rx="9"
              :fill="activeBranch === 'A' ? '#1B2B25' : '#2B2728'"
              :stroke="activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.14)'"
            />
            <text x="488" y="84" :fill="activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.55)'" font-size="9.5" font-family="DM Mono, monospace">CALLER (main)</text>
            <text x="488" y="103" fill="#FFFFFF" font-size="11.5" font-weight="600">unstyle:591</text>
            <text x="488" y="119" fill="rgba(255,255,255,0.65)" font-size="9" font-family="DM Mono, monospace">src/click/termui.py</text>

            <rect
              x="474"
              y="160"
              width="152"
              height="72"
              rx="9"
              :fill="activeBranch === 'B' ? '#2E1A20' : '#2B2728'"
              :stroke="activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.14)'"
            />
            <text x="488" y="184" :fill="activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.55)'" font-size="9.5" font-family="DM Mono, monospace">CALLER (feature)</text>
            <text x="488" y="203" fill="#FFFFFF" font-size="10.5" font-weight="600">plain_terminal_text</text>
            <text x="488" y="219" fill="rgba(255,255,255,0.65)" font-size="9" font-family="DM Mono, monospace">termui.py:603</text>
          </g>

          <text x="320" y="268" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9.5" font-family="DM Mono, monospace">
            VERIFIED ON CLICK 8.1.7 · AUTO-RESOLVES BRANCH ON GIT SWITCH
          </text>

          <circle class="rg-packet" data-path="lli-in-a" data-dur="1.5" data-delay="0" :data-alpha="activeBranch === 'A' ? 1 : 0.3" r="3.6" :fill="activeBranch === 'A' ? '#34D399' : '#9A9596'" filter="url(#lli-glow)" />
          <circle class="rg-packet" data-path="lli-out-a" data-dur="1.4" data-delay="0.55" :data-alpha="activeBranch === 'A' ? 1 : 0.3" r="3.6" :fill="activeBranch === 'A' ? '#34D399' : '#9A9596'" filter="url(#lli-glow)" />
          <circle class="rg-packet" data-path="lli-in-b" data-dur="1.5" data-delay="0.2" :data-alpha="activeBranch === 'B' ? 1 : 0.3" r="3.6" :fill="activeBranch === 'B' ? '#FB7185' : '#9A9596'" filter="url(#lli-glow)" />
          <circle class="rg-packet" data-path="lli-out-b" data-dur="1.4" data-delay="0.75" :data-alpha="activeBranch === 'B' ? 1 : 0.3" r="3.6" :fill="activeBranch === 'B' ? '#FB7185' : '#9A9596'" filter="url(#lli-glow)" />
        </svg>
      </div>

      <!-- 5. BUSINESS FLOWS & CI GATE: Declared Flow -> Live Tree-sitter Verify -> CI Gate -->
      <div v-else-if="props.kind === 'business-flows'" class="rgh-flow-interactive">
        <div class="rgh-flow-toolbar">
          <span class="rgh-mono rgh-flow-toolbar-meta">
            rem-graph <span style="color: #ffc500">flows check</span> · CI gate
          </span>
          <div class="rgh-wt-switcher">
            <button
              type="button"
              class="rgh-mono rgh-wt-btn"
              :class="{ 'is-a': activeBranch === 'A' }"
              :aria-pressed="activeBranch === 'A'"
              @click="activeBranch = 'A'"
            >
              {{ labels.flowVerified }}
            </button>
            <button
              type="button"
              class="rgh-mono rgh-wt-btn"
              :class="{ 'is-b': activeBranch === 'B' }"
              :aria-pressed="activeBranch === 'B'"
              @click="activeBranch = 'B'"
            >
              {{ labels.flowDrifted }}
            </button>
          </div>
        </div>

        <svg
          viewBox="0 0 640 286"
          role="img"
          :aria-label="props.ariaLabel"
          class="rgh-flow-svg"
          fill="none"
        >
          <defs>
            <filter id="bfp-glow" x="-60%" y="-60%" width="220%" height="220%">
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
            :stroke="activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.2)'"
            :stroke-width="activeBranch === 'A' ? 1.8 : 1.1"
            :stroke-dasharray="activeBranch === 'A' ? 'none' : '4 5'"
          />
          <path
            id="bfp-br-b"
            d="M 326 142 L 352 142 L 352 198 L 386 198"
            :stroke="activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.2)'"
            :stroke-width="activeBranch === 'B' ? 1.8 : 1.1"
            :stroke-dasharray="activeBranch === 'B' ? 'none' : '4 5'"
          />
          <path
            id="bfp-out-a"
            d="M 508 86 L 530 86 L 530 142 L 548 142"
            :stroke="activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.2)'"
            :stroke-width="activeBranch === 'A' ? 1.8 : 1.1"
            :stroke-dasharray="activeBranch === 'A' ? 'none' : '4 5'"
          />
          <path
            id="bfp-out-b"
            d="M 508 198 L 530 198 L 530 142 L 548 142"
            :stroke="activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.2)'"
            :stroke-width="activeBranch === 'B' ? 1.8 : 1.1"
            :stroke-dasharray="activeBranch === 'B' ? 'none' : '4 5'"
          />

          <!-- Declared Flow Spec -->
          <g class="rg-stage-anim">
            <rect x="14" y="88" width="132" height="108" rx="9" fill="#2B2728" stroke="rgba(255,255,255,0.16)" />
            <text x="26" y="110" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">DECLARED FLOW</text>
            <rect x="24" y="120" width="112" height="19" rx="4" fill="#231F20" />
            <text x="32" y="133" fill="#FFFFFF" font-size="9" font-family="DM Mono, monospace">1. [entry] unstyle</text>
            <rect x="24" y="144" width="112" height="19" rx="4" fill="#231F20" />
            <text x="32" y="157" fill="#FFFFFF" font-size="9" font-family="DM Mono, monospace">2. [logic] strip_ansi</text>
            <rect x="24" y="168" width="112" height="19" rx="4" fill="#231F20" />
            <text x="32" y="181" fill="rgba(255,255,255,0.72)" font-size="9" font-family="DM Mono, monospace">3. [test] e2e-spec</text>
          </g>

          <!-- Tree-sitter Verifier -->
          <g class="rg-stage-anim">
            <rect x="194" y="96" width="132" height="92" rx="10" fill="#2B2523" stroke="rgba(245,158,11,0.8)" />
            <text x="260" y="122" text-anchor="middle" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">LIVE CALL GRAPH</text>
            <text x="260" y="144" text-anchor="middle" fill="#FFFFFF" font-size="12" font-weight="600">Verify Edges</text>
            <text x="260" y="164" text-anchor="middle" fill="rgba(255,255,255,0.7)" font-size="9" font-family="DM Mono, monospace">flows + terms + check</text>
            <circle class="rg-pulse-node" cx="194" cy="142" r="3.5" fill="#231F20" stroke="#F59E0B" stroke-width="1.5" />
            <circle class="rg-pulse-node" cx="326" cy="142" r="3.5" fill="#231F20" stroke="#F59E0B" stroke-width="1.5" />
          </g>

          <!-- Branch outcomes -->
          <g class="rg-stage-anim">
            <rect
              x="386"
              y="56"
              width="122"
              height="60"
              rx="8"
              :fill="activeBranch === 'A' ? '#1B2B25' : '#2B2728'"
              :stroke="activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.14)'"
            />
            <text x="398" y="79" :fill="activeBranch === 'A' ? '#34D399' : 'rgba(255,255,255,0.55)'" font-size="9.5" font-family="DM Mono, monospace">1 → 2 ✓</text>
            <text x="398" y="99" fill="#FFFFFF" font-size="11" font-weight="600">Edge observed</text>

            <rect
              x="386"
              y="168"
              width="122"
              height="60"
              rx="8"
              :fill="activeBranch === 'B' ? '#2E1A20' : '#2B2728'"
              :stroke="activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.14)'"
            />
            <text x="398" y="191" :fill="activeBranch === 'B' ? '#FB7185' : 'rgba(255,255,255,0.55)'" font-size="9.5" font-family="DM Mono, monospace">DRIFTED !</text>
            <text x="398" y="211" fill="#FFFFFF" font-size="11" font-weight="600">Caller shifted</text>
          </g>

          <!-- CI Gate Badge -->
          <g class="rg-stage-anim">
            <rect
              x="548"
              y="102"
              width="80"
              height="80"
              rx="10"
              :fill="activeBranch === 'A' ? '#1B2B25' : '#2E1A20'"
              :stroke="activeBranch === 'A' ? '#34D399' : '#FB7185'"
            />
            <text x="588" y="136" text-anchor="middle" :fill="activeBranch === 'A' ? '#34D399' : '#FB7185'" font-size="12" font-weight="700">
              {{ activeBranch === "A" ? "PASS ✓" : "FAIL !" }}
            </text>
            <text x="588" y="156" text-anchor="middle" fill="rgba(255,255,255,0.72)" font-size="9" font-family="DM Mono, monospace">
              {{ activeBranch === "A" ? "exit 0" : "exit 1" }}
            </text>
            <circle class="rg-pulse-node" cx="548" cy="142" r="3.8" fill="#231F20" :stroke="activeBranch === 'A' ? '#34D399' : '#FB7185'" stroke-width="1.5" />
          </g>

          <text x="320" y="268" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9.5" font-family="DM Mono, monospace">
            REM_GRAPH_NO_DAEMON=1 · DETERMINISTIC CI FLOW &amp; CYCLE GATES
          </text>

          <circle class="rg-packet" data-path="bfp-in" data-dur="1.2" data-delay="0" r="3.6" fill="#FFC500" filter="url(#bfp-glow)" />
          <circle class="rg-packet" data-path="bfp-br-a" data-dur="1.5" data-delay="0.3" :data-alpha="activeBranch === 'A' ? 1 : 0.3" r="3.6" :fill="activeBranch === 'A' ? '#34D399' : '#9A9596'" filter="url(#bfp-glow)" />
          <circle class="rg-packet" data-path="bfp-out-a" data-dur="1.3" data-delay="0.8" :data-alpha="activeBranch === 'A' ? 1 : 0.3" r="3.6" :fill="activeBranch === 'A' ? '#34D399' : '#9A9596'" filter="url(#bfp-glow)" />
          <circle class="rg-packet" data-path="bfp-br-b" data-dur="1.5" data-delay="0.45" :data-alpha="activeBranch === 'B' ? 1 : 0.3" r="3.6" :fill="activeBranch === 'B' ? '#FB7185' : '#9A9596'" filter="url(#bfp-glow)" />
          <circle class="rg-packet" data-path="bfp-out-b" data-dur="1.3" data-delay="0.95" :data-alpha="activeBranch === 'B' ? 1 : 0.3" r="3.6" :fill="activeBranch === 'B' ? '#FB7185' : '#9A9596'" filter="url(#bfp-glow)" />
        </svg>
      </div>

      <!-- 6. TERMS GATE + HYBRID SEARCH: Matches homepage signature amber S-curve pipeline -->
      <svg
        v-else-if="props.kind === 'terms-hybrid'"
        viewBox="0 0 640 340"
        role="img"
        :aria-label="props.ariaLabel"
        class="rgh-flow-svg"
        fill="none"
      >
        <defs>
          <linearGradient id="ts-amber" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#FFC500" />
            <stop offset="100%" stop-color="#F0481E" />
          </linearGradient>
          <filter id="ts-glow" x="-60%" y="-60%" width="220%" height="220%">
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
          stroke-dasharray="4 6"
        />
        <path id="ts-s1" d="M 118 150 L 146 150" class="rg-flow-dash" stroke="url(#ts-amber)" stroke-width="1.4" stroke-dasharray="4 6" />
        <path id="ts-s2" d="M 454 240 C 478 240 478 176 496 176" class="rg-flow-dash" stroke="#34D399" stroke-width="1.5" stroke-dasharray="4 6" />

        <!-- Prompt Node -->
        <g class="rg-stage-anim">
          <rect x="14" y="112" width="104" height="76" rx="10" fill="#2B2728" stroke="rgba(255,255,255,0.16)" />
          <text x="66" y="138" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">Prompt</text>
          <text x="66" y="158" text-anchor="middle" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">"plain terminal</text>
          <text x="66" y="172" text-anchor="middle" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">output"</text>
        </g>

        <!-- Deterministic Hybrid Pipeline Box -->
        <g class="rg-stage-anim">
          <rect x="146" y="48" width="308" height="238" rx="12" fill="#231F20" stroke="rgba(245,158,11,0.8)" />
          <circle cx="164" cy="70" r="3.5" fill="#F59E0B" />
          <text x="175" y="74" fill="#F59E0B" font-size="11.5" font-weight="600">Terms Gate + Hybrid Search</text>
          <text x="440" y="74" text-anchor="end" fill="rgba(255,255,255,0.65)" font-size="9" font-family="DM Mono, monospace">0 LLM calls</text>

          <!-- S-curve internal paths -->
          <path id="ts-p1" d="M 198 136 L 292 136" stroke="rgba(255,197,0,0.42)" stroke-width="1.3" />
          <path id="ts-p2" d="M 306 136 L 396 136" stroke="rgba(255,197,0,0.42)" stroke-width="1.3" />
          <path id="ts-p3" d="M 410 136 C 436 136 436 190 398 190 L 210 190 C 178 190 178 240 202 240" stroke="rgba(255,197,0,0.36)" stroke-width="1.3" />
          <path id="ts-p4" d="M 216 240 L 292 240" stroke="rgba(255,197,0,0.42)" stroke-width="1.3" />
          <path id="ts-p5" d="M 306 240 L 396 240" stroke="rgba(255,197,0,0.42)" stroke-width="1.3" />

          <text x="191" y="114" text-anchor="middle" fill="rgba(255,255,255,0.86)" font-size="9" font-family="DM Mono, monospace">TERMS.TOML</text>
          <circle class="rg-pulse-node" cx="191" cy="136" r="7" fill="url(#ts-amber)" filter="url(#ts-glow)" />

          <text x="299" y="114" text-anchor="middle" fill="rgba(255,255,255,0.86)" font-size="9" font-family="DM Mono, monospace">BM25 / FTS5</text>
          <circle class="rg-pulse-node" cx="299" cy="136" r="7" fill="url(#ts-amber)" filter="url(#ts-glow)" />

          <text x="403" y="114" text-anchor="middle" fill="rgba(255,255,255,0.86)" font-size="9" font-family="DM Mono, monospace">32 MB CPU VEC</text>
          <circle class="rg-pulse-node" cx="403" cy="136" r="7" fill="url(#ts-amber)" filter="url(#ts-glow)" />

          <text x="209" y="224" text-anchor="middle" fill="rgba(255,255,255,0.86)" font-size="9" font-family="DM Mono, monospace">SYMBOL ANCHOR</text>
          <circle class="rg-pulse-node" cx="209" cy="240" r="6.5" fill="url(#ts-amber)" filter="url(#ts-glow)" />

          <text x="299" y="224" text-anchor="middle" fill="rgba(255,255,255,0.86)" font-size="9" font-family="DM Mono, monospace">CALL GRAPH</text>
          <circle class="rg-pulse-node" cx="299" cy="240" r="6.5" fill="url(#ts-amber)" filter="url(#ts-glow)" />

          <text x="403" y="224" text-anchor="middle" fill="rgba(255,255,255,0.86)" font-size="9" font-family="DM Mono, monospace">SOURCE SLICE</text>
          <circle class="rg-pulse-node" cx="403" cy="240" r="6.5" fill="url(#ts-amber)" filter="url(#ts-glow)" />

          <text x="300" y="272" text-anchor="middle" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">17% → 96% hit rate · potion-code-16M-v2</text>

          <circle class="rg-packet" data-path="ts-p1" data-dur="1.3" data-delay="0.15" r="3.5" fill="#FFC500" filter="url(#ts-glow)" />
          <circle class="rg-packet" data-path="ts-p2" data-dur="1.3" data-delay="0.5" r="3.5" fill="#FFC500" filter="url(#ts-glow)" />
          <circle class="rg-packet" data-path="ts-p3" data-dur="2.1" data-delay="0.8" r="3.5" fill="#FB6E00" filter="url(#ts-glow)" />
          <circle class="rg-packet" data-path="ts-p4" data-dur="1.3" data-delay="1.2" r="3.5" fill="#FFC500" filter="url(#ts-glow)" />
          <circle class="rg-packet" data-path="ts-p5" data-dur="1.3" data-delay="1.55" r="3.5" fill="#FFC500" filter="url(#ts-glow)" />
        </g>

        <!-- Output Context -->
        <g class="rg-stage-anim">
          <rect x="496" y="122" width="132" height="106" rx="10" fill="#1B2B25" stroke="rgba(52,211,153,0.65)" />
          <text x="562" y="148" text-anchor="middle" fill="#34D399" font-size="10" font-family="DM Mono, monospace">EXACT CONTEXT</text>
          <text x="562" y="170" text-anchor="middle" fill="#FFFFFF" font-size="12.5" font-weight="600">strip_ansi</text>
          <text x="562" y="190" text-anchor="middle" fill="rgba(255,255,255,0.75)" font-size="9" font-family="DM Mono, monospace">_compat.py:485</text>
          <text x="562" y="208" text-anchor="middle" fill="rgba(255,255,255,0.62)" font-size="8.5" font-family="DM Mono, monospace">+ 3-hop blast radius</text>
        </g>

        <text x="320" y="318" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9.5" font-family="DM Mono, monospace">
          OFFLINE STATIC EMBEDDINGS · ZERO API KEYS · DETERMINISTIC EXPANSION
        </text>

        <circle class="rg-packet" data-path="ts-s1" data-dur="1.1" data-delay="0" r="3.6" fill="#FFC500" filter="url(#ts-glow)" />
        <circle class="rg-packet" data-path="ts-s2" data-dur="1.4" data-delay="0.85" r="3.8" fill="#34D399" filter="url(#ts-glow)" />
        <circle class="rg-packet" data-path="ts-ret" data-dur="3.4" data-delay="1.3" r="3.5" fill="#FFC500" filter="url(#ts-glow)" />
      </svg>

      <!-- 7. GRAPHRAG PIPELINE: Query -> Terms Gate + 32 MB Static Vec -> Entry Anchors -> Call-Graph Expansion -> Verbatim Context -->
      <svg
        v-else-if="props.kind === 'graphrag-pipeline'"
        viewBox="0 0 640 340"
        role="img"
        :aria-label="props.ariaLabel"
        class="rgh-flow-svg"
        fill="none"
      >
        <defs>
          <linearGradient id="gr-amber" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#FFC500" />
            <stop offset="100%" stop-color="#F0481E" />
          </linearGradient>
          <filter id="gr-glow" x="-60%" y="-60%" width="220%" height="220%">
            <feGaussianBlur stdDeviation="2.8" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        <!-- Exterior lines only: block-edge to block-edge & fork/merge junctions -->
        <path id="gr-in-1" d="M 118 148 L 146 148 L 146 98 L 178 98" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="gr-in-2" d="M 118 148 L 146 148 L 146 198 L 178 198" class="rg-flow-dash" stroke="#FB923C" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="gr-mid-1" d="M 310 98 L 338 98 L 338 148 L 366 148" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="gr-mid-2" d="M 310 198 L 338 198 L 338 148 L 366 148" class="rg-flow-dash" stroke="#FB923C" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="gr-out" d="M 488 148 L 516 148" class="rg-flow-dash" stroke="#34D399" stroke-width="1.6" stroke-dasharray="4 6" />
        <path id="gr-ret" d="M 572 90 L 572 24 L 66 24 L 66 106" class="rg-flow-dash" stroke="rgba(255,197,0,0.42)" stroke-width="1.2" stroke-dasharray="4 6" />

        <!-- Query Box -->
        <g class="rg-stage-anim">
          <rect x="14" y="106" width="104" height="84" rx="10" fill="#2B2728" stroke="rgba(255,255,255,0.16)" />
          <text x="66" y="132" text-anchor="middle" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">1 ROUND-TRIP</text>
          <text x="66" y="151" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">explore</text>
          <text x="66" y="170" text-anchor="middle" fill="rgba(255,255,255,0.68)" font-size="8.8" font-family="DM Mono, monospace">natural query</text>
        </g>

        <!-- Dual Recall Stage (Terms Gate + 32 MB Static Embeddings) -->
        <g class="rg-stage-anim">
          <rect x="178" y="58" width="132" height="80" rx="10" fill="#2B2523" stroke="rgba(255,197,0,0.75)" />
          <text x="244" y="82" text-anchor="middle" fill="#FFC500" font-size="9.5" font-family="DM Mono, monospace">TERMS GATE</text>
          <text x="244" y="101" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">terms.toml</text>
          <text x="244" y="120" text-anchor="middle" fill="#34D399" font-size="9" font-family="DM Mono, monospace">17% → 96% hit</text>

          <rect x="178" y="158" width="132" height="80" rx="10" fill="#2B2728" stroke="rgba(251,146,60,0.65)" />
          <text x="244" y="182" text-anchor="middle" fill="#FB923C" font-size="9.5" font-family="DM Mono, monospace">HYBRID RECALL</text>
          <text x="244" y="201" text-anchor="middle" fill="#FFFFFF" font-size="11" font-weight="600">FTS5 + 32 MB Vec</text>
          <text x="244" y="220" text-anchor="middle" fill="rgba(255,255,255,0.7)" font-size="8.5" font-family="DM Mono, monospace">potion-code-16M-v2</text>
        </g>

        <!-- Deterministic Graph Traversal -->
        <g class="rg-stage-anim">
          <rect x="366" y="76" width="122" height="144" rx="11" fill="#231F20" stroke="rgba(245,158,11,0.85)" />
          <text x="427" y="102" text-anchor="middle" fill="#F59E0B" font-size="9" font-family="DM Mono, monospace">CALL GRAPH</text>
          <text x="427" y="123" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">Deterministic</text>
          <text x="427" y="140" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">Expansion</text>
          <rect x="378" y="154" width="98" height="24" rx="5" fill="#2B2728" stroke="rgba(255,197,0,0.45)" />
          <text x="427" y="170" text-anchor="middle" fill="#FFC500" font-size="9.5" font-family="DM Mono, monospace">9 ms p50</text>
          <text x="427" y="196" text-anchor="middle" fill="rgba(255,255,255,0.7)" font-size="8.8" font-family="DM Mono, monospace">0 LLM calls</text>
          <text x="427" y="210" text-anchor="middle" fill="#34D399" font-size="8.8" font-family="DM Mono, monospace">callers + callees</text>
        </g>

        <!-- Output Verbatim Context -->
        <g class="rg-stage-anim">
          <rect x="516" y="90" width="112" height="116" rx="10" fill="#1B2B25" stroke="rgba(52,211,153,0.7)" />
          <text x="572" y="116" text-anchor="middle" fill="#34D399" font-size="9.5" font-family="DM Mono, monospace">EXACT CONTEXT</text>
          <text x="572" y="138" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">Verbatim Code</text>
          <text x="572" y="158" text-anchor="middle" fill="rgba(255,255,255,0.76)" font-size="9" font-family="DM Mono, monospace">+ 3-hop edges</text>
          <text x="572" y="176" text-anchor="middle" fill="rgba(255,255,255,0.72)" font-size="9" font-family="DM Mono, monospace">live disk lines</text>
          <text x="572" y="194" text-anchor="middle" fill="#FFC500" font-size="8.5" font-family="DM Mono, monospace">no hallucinated chunks</text>
        </g>

        <!-- Port & junction rings at every entry, exit, fork & merge -->
        <circle class="rg-pulse-node" cx="118" cy="148" r="3.5" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="146" cy="148" r="3.8" fill="#231F20" stroke="#FFC500" stroke-width="1.6" />
        <circle class="rg-pulse-node" cx="178" cy="98" r="3.5" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="178" cy="198" r="3.5" fill="#231F20" stroke="#FB923C" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="310" cy="98" r="3.5" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="310" cy="198" r="3.5" fill="#231F20" stroke="#FB923C" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="338" cy="148" r="3.8" fill="#231F20" stroke="#FFC500" stroke-width="1.6" />
        <circle class="rg-pulse-node" cx="366" cy="148" r="3.5" fill="#231F20" stroke="#F59E0B" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="488" cy="148" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="516" cy="148" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="572" cy="90" r="3.3" fill="#231F20" stroke="#FFC500" stroke-width="1.4" />
        <circle class="rg-pulse-node" cx="66" cy="106" r="3.3" fill="#231F20" stroke="#FFC500" stroke-width="1.4" />

        <text x="320" y="312" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9.5" font-family="DM Mono, monospace">
          DETERMINISTIC CODE GRAPHRAG · 9 ms P50 · 0 LLM CALLS · 100% ON-DEVICE
        </text>

        <circle class="rg-packet" data-path="gr-in-1" data-dur="1.4" data-delay="0" r="3.6" fill="#FFC500" filter="url(#gr-glow)" />
        <circle class="rg-packet" data-path="gr-in-2" data-dur="1.5" data-delay="0.25" r="3.5" fill="#FB923C" filter="url(#gr-glow)" />
        <circle class="rg-packet" data-path="gr-mid-1" data-dur="1.4" data-delay="0.55" r="3.6" fill="#FFC500" filter="url(#gr-glow)" />
        <circle class="rg-packet" data-path="gr-mid-2" data-dur="1.5" data-delay="0.8" r="3.5" fill="#FB923C" filter="url(#gr-glow)" />
        <circle class="rg-packet" data-path="gr-out" data-dur="1.0" data-delay="1.05" r="3.8" fill="#34D399" filter="url(#gr-glow)" />
        <circle class="rg-packet" data-path="gr-ret" data-dur="3.6" data-delay="1.4" r="3.4" fill="#FFC500" filter="url(#gr-glow)" />
      </svg>

      <!-- 8. AI MEMORY REPO: Git-committed terms.toml & flows/*.toml -> Local MVCC Index -> Explore / CI Check / MCP (Zero Egress) -->
      <svg
        v-else-if="props.kind === 'ai-memory-repo'"
        viewBox="0 0 640 340"
        role="img"
        :aria-label="props.ariaLabel"
        class="rgh-flow-svg"
        fill="none"
      >
        <defs>
          <filter id="am-glow" x="-60%" y="-60%" width="220%" height="220%">
            <feGaussianBlur stdDeviation="2.8" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        <!-- Zero-egress local enclave frame -->
        <rect x="8" y="14" width="624" height="284" rx="14" fill="rgba(52,211,153,0.03)" stroke="rgba(52,211,153,0.38)" stroke-dasharray="5 5" />
        <text x="24" y="34" fill="#34D399" font-size="9.2" font-family="DM Mono, monospace">LOCAL DEVELOPER MACHINE · ZERO EGRESS · 100% ON-DEVICE</text>

        <!-- Exterior paths strictly between block edges & junction vertices -->
        <path id="am-in-1" d="M 164 108 L 194 108 L 194 156 L 222 156" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="am-in-2" d="M 164 206 L 194 206 L 194 156 L 222 156" class="rg-flow-dash" stroke="#F472B6" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="am-out-1" d="M 382 156 L 414 156 L 414 86 L 448 86" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="am-out-2" d="M 382 156 L 448 156" class="rg-flow-dash" stroke="#34D399" stroke-width="1.6" stroke-dasharray="4 6" />
        <path id="am-out-3" d="M 382 156 L 414 156 L 414 228 L 448 228" class="rg-flow-dash" stroke="#60A5FA" stroke-width="1.5" stroke-dasharray="4 6" />

        <!-- Repo Memory Files (Git-tracked) -->
        <g class="rg-stage-anim">
          <rect x="22" y="66" width="142" height="84" rx="10" fill="#2B2523" stroke="rgba(255,197,0,0.7)" />
          <text x="34" y="88" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">GIT REPO MEMORY</text>
          <text x="34" y="108" fill="#FFFFFF" font-size="11.5" font-weight="600">terms.toml</text>
          <text x="34" y="126" fill="rgba(255,255,255,0.72)" font-size="9" font-family="DM Mono, monospace">phrase → symbol</text>
          <text x="34" y="140" fill="#34D399" font-size="8.8" font-family="DM Mono, monospace">17% → 96% explore</text>

          <rect x="22" y="164" width="142" height="84" rx="10" fill="#2D1F2A" stroke="rgba(244,114,182,0.7)" />
          <text x="34" y="186" fill="#F472B6" font-size="9" font-family="DM Mono, monospace">ARCHITECTURE SPEC</text>
          <text x="34" y="206" fill="#FFFFFF" font-size="11.5" font-weight="600">flows/*.toml</text>
          <text x="34" y="224" fill="rgba(255,255,255,0.72)" font-size="9" font-family="DM Mono, monospace">[entry]→[logic]→[db]</text>
          <text x="34" y="238" fill="#F472B6" font-size="8.8" font-family="DM Mono, monospace">live drift guard</text>
        </g>

        <!-- Center Local SQLite/FTS5 Verifier -->
        <g class="rg-stage-anim">
          <rect x="222" y="86" width="160" height="140" rx="12" fill="#231F20" stroke="rgba(245,158,11,0.85)" />
          <circle cx="240" cy="108" r="3.5" fill="#F59E0B" />
          <text x="251" y="112" fill="#F59E0B" font-size="11" font-weight="600">RemGraph Engine</text>
          <rect x="236" y="124" width="132" height="36" rx="6" fill="#2B2728" stroke="rgba(255,255,255,0.12)" />
          <text x="302" y="140" text-anchor="middle" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">MVCC SQLITE/FTS5</text>
          <text x="302" y="154" text-anchor="middle" fill="rgba(255,255,255,0.75)" font-size="8.5" font-family="DM Mono, monospace">.rem-graph/rem-graph.db</text>
          <rect x="236" y="168" width="132" height="44" rx="6" fill="#1B2B25" stroke="rgba(52,211,153,0.45)" />
          <text x="302" y="186" text-anchor="middle" fill="#34D399" font-size="9" font-family="DM Mono, monospace">DETERMINISTIC CHECK</text>
          <text x="302" y="202" text-anchor="middle" fill="rgba(255,255,255,0.78)" font-size="8.5" font-family="DM Mono, monospace">PR reviewable · 0 cloud</text>
        </g>

        <!-- Right Consumers -->
        <g class="rg-stage-anim">
          <rect x="448" y="56" width="168" height="60" rx="9" fill="#2B2728" stroke="rgba(255,197,0,0.55)" />
          <text x="462" y="79" fill="#FFC500" font-size="9.5" font-family="DM Mono, monospace">EXPLORE &amp; NODE</text>
          <text x="462" y="99" fill="#FFFFFF" font-size="11" font-weight="600">96% declared hit rate</text>

          <rect x="448" y="126" width="168" height="60" rx="9" fill="#1B2B25" stroke="rgba(52,211,153,0.65)" />
          <text x="462" y="149" fill="#34D399" font-size="9.5" font-family="DM Mono, monospace">CI DRIFT GATE</text>
          <text x="462" y="169" fill="#FFFFFF" font-size="11" font-weight="600">terms + flows check</text>

          <rect x="448" y="198" width="168" height="60" rx="9" fill="#2B2728" stroke="rgba(96,165,250,0.55)" />
          <text x="462" y="221" fill="#60A5FA" font-size="9.5" font-family="DM Mono, monospace">SHARED BY 15+ AGENTS</text>
          <text x="462" y="241" fill="#FFFFFF" font-size="11" font-weight="600">No prompt re-explaining</text>
        </g>

        <!-- Port & junction rings -->
        <circle class="rg-pulse-node" cx="164" cy="108" r="3.5" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="164" cy="206" r="3.5" fill="#231F20" stroke="#F472B6" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="194" cy="156" r="3.8" fill="#231F20" stroke="#FFC500" stroke-width="1.6" />
        <circle class="rg-pulse-node" cx="222" cy="156" r="3.5" fill="#231F20" stroke="#F59E0B" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="382" cy="156" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="414" cy="156" r="3.8" fill="#231F20" stroke="#34D399" stroke-width="1.6" />
        <circle class="rg-pulse-node" cx="448" cy="86" r="3.5" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="448" cy="156" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="448" cy="228" r="3.5" fill="#231F20" stroke="#60A5FA" stroke-width="1.5" />

        <text x="320" y="322" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9.5" font-family="DM Mono, monospace">
          VERSIONED IN GIT · VERIFIED ON EVERY COMMIT · ZERO EXTERNAL MEMORY CLOUD
        </text>

        <circle class="rg-packet" data-path="am-in-1" data-dur="1.4" data-delay="0" r="3.6" fill="#FFC500" filter="url(#am-glow)" />
        <circle class="rg-packet" data-path="am-in-2" data-dur="1.4" data-delay="0.35" r="3.6" fill="#F472B6" filter="url(#am-glow)" />
        <circle class="rg-packet" data-path="am-out-1" data-dur="1.4" data-delay="0.65" r="3.5" fill="#FFC500" filter="url(#am-glow)" />
        <circle class="rg-packet" data-path="am-out-2" data-dur="1.1" data-delay="0.95" r="3.6" fill="#34D399" filter="url(#am-glow)" />
        <circle class="rg-packet" data-path="am-out-3" data-dur="1.4" data-delay="1.25" r="3.5" fill="#60A5FA" filter="url(#am-glow)" />
      </svg>

      <!-- 9. AGENTIC MCP + PARALLEL WORKTREES: 15+ Agents -> MCP Tool Surface -> Layer-Lens Branches -> Isolated Answers -->
      <svg
        v-else-if="props.kind === 'agentic-mcp-worktrees'"
        viewBox="0 0 640 340"
        role="img"
        :aria-label="props.ariaLabel"
        class="rgh-flow-svg"
        fill="none"
      >
        <defs>
          <filter id="ag-glow" x="-60%" y="-60%" width="220%" height="220%">
            <feGaussianBlur stdDeviation="2.8" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        <!-- Exterior lines only between blocks & junctions -->
        <path id="ag-in-1" d="M 142 74 L 172 74 L 172 152 L 200 152" class="rg-flow-dash" stroke="#34D399" stroke-width="1.4" stroke-dasharray="4 6" />
        <path id="ag-in-2" d="M 142 152 L 200 152" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.6" stroke-dasharray="4 6" />
        <path id="ag-in-3" d="M 142 230 L 172 230 L 172 152 L 200 152" class="rg-flow-dash" stroke="#F472B6" stroke-width="1.4" stroke-dasharray="4 6" />

        <path id="ag-out-1" d="M 412 152 L 444 152 L 444 86 L 478 86" class="rg-flow-dash" stroke="#34D399" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="ag-out-2" d="M 412 152 L 444 152 L 444 156 L 478 156" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.6" stroke-dasharray="4 6" />
        <path id="ag-out-3" d="M 412 152 L 444 152 L 444 226 L 478 226" class="rg-flow-dash" stroke="#F472B6" stroke-width="1.5" stroke-dasharray="4 6" />

        <!-- Left: 15+ Coding Agents -->
        <g class="rg-stage-anim">
          <rect x="14" y="46" width="128" height="56" rx="9" fill="#2B2728" stroke="rgba(52,211,153,0.55)" />
          <text x="78" y="70" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">Claude Code</text>
          <text x="78" y="88" text-anchor="middle" fill="#34D399" font-size="9" font-family="DM Mono, monospace">MCP stdio</text>

          <rect x="14" y="124" width="128" height="56" rx="9" fill="#2B2728" stroke="rgba(255,197,0,0.6)" />
          <text x="78" y="148" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">Cursor / Zed</text>
          <text x="78" y="166" text-anchor="middle" fill="#FFC500" font-size="9" font-family="DM Mono, monospace">stdio / HTTP</text>

          <rect x="14" y="202" width="128" height="56" rx="9" fill="#2B2728" stroke="rgba(244,114,182,0.55)" />
          <text x="78" y="226" text-anchor="middle" fill="#FFFFFF" font-size="11.5" font-weight="600">Codex / OpenCode</text>
          <text x="78" y="244" text-anchor="middle" fill="#F472B6" font-size="9" font-family="DM Mono, monospace">15+ agents total</text>
        </g>

        <!-- Center: MCP Tool Surface -->
        <g class="rg-stage-anim">
          <rect x="200" y="46" width="212" height="214" rx="12" fill="#231F20" stroke="rgba(245,158,11,0.85)" />
          <circle cx="218" cy="68" r="3.5" fill="#F59E0B" />
          <text x="229" y="72" fill="#F59E0B" font-size="11.5" font-weight="600">RemGraph MCP Server</text>

          <rect x="216" y="86" width="180" height="28" rx="6" fill="#2B2728" stroke="rgba(255,197,0,0.35)" />
          <text x="228" y="104" fill="#FFC500" font-size="9.5" font-family="DM Mono, monospace">rem_graph_explore</text>

          <rect x="216" y="120" width="180" height="28" rx="6" fill="#2B2728" stroke="rgba(52,211,153,0.35)" />
          <text x="228" y="138" fill="#34D399" font-size="9.5" font-family="DM Mono, monospace">rem_graph_node</text>

          <rect x="216" y="154" width="180" height="28" rx="6" fill="#2B2728" stroke="rgba(244,114,182,0.35)" />
          <text x="228" y="172" fill="#F472B6" font-size="9.5" font-family="DM Mono, monospace">rem_graph_flow</text>

          <rect x="216" y="188" width="180" height="28" rx="6" fill="#2B2728" stroke="rgba(96,165,250,0.35)" />
          <text x="228" y="206" fill="#60A5FA" font-size="9.5" font-family="DM Mono, monospace">rem_graph_callers</text>

          <text x="306" y="242" text-anchor="middle" fill="rgba(255,255,255,0.68)" font-size="8.8" font-family="DM Mono, monospace">read-only hints · shared daemon</text>
        </g>

        <!-- Right: Layer-Lens Parallel Worktrees -->
        <g class="rg-stage-anim">
          <rect x="478" y="56" width="148" height="60" rx="9" fill="#1B2B25" stroke="rgba(52,211,153,0.6)" />
          <text x="492" y="79" fill="#34D399" font-size="9.5" font-family="DM Mono, monospace">ROOT · main</text>
          <text x="492" y="99" fill="#FFFFFF" font-size="11" font-weight="600">Shared SQLite DB</text>

          <rect x="478" y="126" width="148" height="60" rx="9" fill="#2B2523" stroke="rgba(255,197,0,0.7)" />
          <text x="492" y="149" fill="#FFC500" font-size="9.5" font-family="DM Mono, monospace">WORKTREE A</text>
          <text x="492" y="169" fill="#FFFFFF" font-size="11" font-weight="600">+3.0 MiB · isolated</text>

          <rect x="478" y="196" width="148" height="60" rx="9" fill="#2D1F2A" stroke="rgba(244,114,182,0.65)" />
          <text x="492" y="219" fill="#F472B6" font-size="9.5" font-family="DM Mono, monospace">WORKTREE B</text>
          <text x="492" y="239" fill="#FFFFFF" font-size="11" font-weight="600">0 branch cross-talk</text>
        </g>

        <!-- Port & junction rings -->
        <circle class="rg-pulse-node" cx="142" cy="74" r="3.4" fill="#231F20" stroke="#34D399" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="142" cy="152" r="3.4" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="142" cy="230" r="3.4" fill="#231F20" stroke="#F472B6" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="172" cy="152" r="3.8" fill="#231F20" stroke="#FFC500" stroke-width="1.6" />
        <circle class="rg-pulse-node" cx="200" cy="152" r="3.5" fill="#231F20" stroke="#F59E0B" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="412" cy="152" r="3.5" fill="#231F20" stroke="#F59E0B" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="444" cy="152" r="3.8" fill="#231F20" stroke="#FFC500" stroke-width="1.6" />
        <circle class="rg-pulse-node" cx="478" cy="86" r="3.4" fill="#231F20" stroke="#34D399" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="478" cy="156" r="3.4" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="478" cy="226" r="3.4" fill="#231F20" stroke="#F472B6" stroke-width="1.5" />

        <text x="320" y="314" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9.5" font-family="DM Mono, monospace">
          ONE MCP SERVER · LAYER-LENS PARALLEL WORKTREES · 9 ms P50 DETERMINISTIC TOOLS
        </text>

        <circle class="rg-packet" data-path="ag-in-1" data-dur="1.4" data-delay="0" r="3.5" fill="#34D399" filter="url(#ag-glow)" />
        <circle class="rg-packet" data-path="ag-in-2" data-dur="1.1" data-delay="0.3" r="3.6" fill="#FFC500" filter="url(#ag-glow)" />
        <circle class="rg-packet" data-path="ag-in-3" data-dur="1.4" data-delay="0.6" r="3.5" fill="#F472B6" filter="url(#ag-glow)" />
        <circle class="rg-packet" data-path="ag-out-1" data-dur="1.4" data-delay="0.5" r="3.5" fill="#34D399" filter="url(#ag-glow)" />
        <circle class="rg-packet" data-path="ag-out-2" data-dur="1.1" data-delay="0.8" r="3.6" fill="#FFC500" filter="url(#ag-glow)" />
        <circle class="rg-packet" data-path="ag-out-3" data-dur="1.4" data-delay="1.1" r="3.5" fill="#F472B6" filter="url(#ag-glow)" />
      </svg>

      <!-- 10. KNOWLEDGE GRAPH EXTRACT: 38 Extractors + Godot -> MVCC SQLite/FTS5 Graph -> Callers/Impact, Dead Code & Godot Audit, Viewer Map -->
      <svg
        v-else-if="props.kind === 'knowledge-graph-extract'"
        viewBox="0 0 640 340"
        role="img"
        :aria-label="props.ariaLabel"
        class="rgh-flow-svg"
        fill="none"
      >
        <defs>
          <filter id="kg-glow" x="-60%" y="-60%" width="220%" height="220%">
            <feGaussianBlur stdDeviation="2.8" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        <!-- Exterior lines strictly between block edges & fork/merge vertices -->
        <path id="kg-in-1" d="M 150 104 L 182 104 L 182 152 L 210 152" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="kg-in-2" d="M 150 204 L 182 204 L 182 152 L 210 152" class="rg-flow-dash" stroke="#34D399" stroke-width="1.5" stroke-dasharray="4 6" />

        <path id="kg-out-1" d="M 420 152 L 450 152 L 450 82 L 480 82" class="rg-flow-dash" stroke="#FFC500" stroke-width="1.5" stroke-dasharray="4 6" />
        <path id="kg-out-2" d="M 420 152 L 480 152" class="rg-flow-dash" stroke="#34D399" stroke-width="1.6" stroke-dasharray="4 6" />
        <path id="kg-out-3" d="M 420 152 L 450 152 L 450 224 L 480 224" class="rg-flow-dash" stroke="#FB923C" stroke-width="1.5" stroke-dasharray="4 6" />

        <!-- Left: 38 Extractors + Godot -->
        <g class="rg-stage-anim">
          <rect x="14" y="56" width="136" height="96" rx="10" fill="#2B2728" stroke="rgba(255,197,0,0.62)" />
          <text x="26" y="79" fill="#FFC500" font-size="9.2" font-family="DM Mono, monospace">38 EXTRACTORS</text>
          <text x="26" y="99" fill="#FFFFFF" font-size="11.5" font-weight="600">Tree-sitter AST</text>
          <text x="26" y="117" fill="rgba(255,255,255,0.72)" font-size="8.8" font-family="DM Mono, monospace">TS · Rust · Py · Go</text>
          <text x="26" y="133" fill="rgba(255,255,255,0.72)" font-size="8.8" font-family="DM Mono, monospace">Java · C# · Vue · C++</text>

          <rect x="14" y="164" width="136" height="80" rx="10" fill="#1B2B25" stroke="rgba(52,211,153,0.62)" />
          <text x="26" y="187" fill="#34D399" font-size="9.2" font-family="DM Mono, monospace">GODOT STATIC</text>
          <text x="26" y="207" fill="#FFFFFF" font-size="11" font-weight="600">project.godot</text>
          <text x="26" y="225" fill="rgba(255,255,255,0.74)" font-size="8.8" font-family="DM Mono, monospace">.tscn · .tres · .gd</text>
        </g>

        <!-- Center: MVCC SQLite/FTS5 Knowledge Graph -->
        <g class="rg-stage-anim">
          <rect x="210" y="42" width="210" height="220" rx="12" fill="#231F20" stroke="rgba(245,158,11,0.86)" />
          <circle cx="228" cy="64" r="3.5" fill="#F59E0B" />
          <text x="239" y="68" fill="#F59E0B" font-size="11" font-weight="600">MVCC SQLite/FTS5</text>

          <rect x="224" y="82" width="86" height="32" rx="6" fill="#2B2728" stroke="rgba(255,197,0,0.4)" />
          <text x="267" y="102" text-anchor="middle" fill="#FFC500" font-size="9.2" font-family="DM Mono, monospace">SYMBOLS</text>

          <rect x="320" y="82" width="86" height="32" rx="6" fill="#2B2728" stroke="rgba(52,211,153,0.4)" />
          <text x="363" y="102" text-anchor="middle" fill="#34D399" font-size="9.2" font-family="DM Mono, monospace">CALLS</text>

          <rect x="224" y="122" width="86" height="32" rx="6" fill="#2B2728" stroke="rgba(251,146,60,0.4)" />
          <text x="267" y="142" text-anchor="middle" fill="#FB923C" font-size="9.2" font-family="DM Mono, monospace">IMPORTS</text>

          <rect x="320" y="122" width="86" height="32" rx="6" fill="#2B2728" stroke="rgba(244,114,182,0.4)" />
          <text x="363" y="142" text-anchor="middle" fill="#F472B6" font-size="9.2" font-family="DM Mono, monospace">INHERITS</text>

          <rect x="224" y="162" width="86" height="32" rx="6" fill="#2B2728" stroke="rgba(96,165,250,0.4)" />
          <text x="267" y="182" text-anchor="middle" fill="#60A5FA" font-size="9.2" font-family="DM Mono, monospace">TYPES</text>

          <rect x="320" y="162" width="86" height="32" rx="6" fill="#1B2B25" stroke="rgba(52,211,153,0.45)" />
          <text x="363" y="182" text-anchor="middle" fill="#34D399" font-size="9.2" font-family="DM Mono, monospace">RESOURCES</text>

          <rect x="224" y="206" width="182" height="40" rx="6" fill="#2B2523" stroke="rgba(255,255,255,0.12)" />
          <text x="315" y="223" text-anchor="middle" fill="#FFFFFF" font-size="9.2" font-family="DM Mono, monospace">Schema v13 · l_* layers</text>
          <text x="315" y="238" text-anchor="middle" fill="rgba(255,255,255,0.68)" font-size="8.5" font-family="DM Mono, monospace">byte-stable · 0 LLM</text>
        </g>

        <!-- Right: Consumers -->
        <g class="rg-stage-anim">
          <rect x="480" y="52" width="146" height="60" rx="9" fill="#2B2728" stroke="rgba(255,197,0,0.55)" />
          <text x="494" y="75" fill="#FFC500" font-size="9.2" font-family="DM Mono, monospace">CALLERS &amp; IMPACT</text>
          <text x="494" y="95" fill="#FFFFFF" font-size="11" font-weight="600">9 ms p50 queries</text>

          <rect x="480" y="122" width="146" height="60" rx="9" fill="#1B2B25" stroke="rgba(52,211,153,0.65)" />
          <text x="494" y="145" fill="#34D399" font-size="9.2" font-family="DM Mono, monospace">AUDIT &amp; GODOT</text>
          <text x="494" y="165" fill="#FFFFFF" font-size="11" font-weight="600">Orphans &amp; cycles</text>

          <rect x="480" y="194" width="146" height="60" rx="9" fill="#2B2728" stroke="rgba(251,146,60,0.58)" />
          <text x="494" y="217" fill="#FB923C" font-size="9.2" font-family="DM Mono, monospace">VIEWER &amp; MCP</text>
          <text x="494" y="237" fill="#FFFFFF" font-size="11" font-weight="600">Maps &amp; 15+ agents</text>
        </g>

        <!-- Port & junction rings -->
        <circle class="rg-pulse-node" cx="150" cy="104" r="3.5" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="150" cy="204" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="182" cy="152" r="3.8" fill="#231F20" stroke="#FFC500" stroke-width="1.6" />
        <circle class="rg-pulse-node" cx="210" cy="152" r="3.5" fill="#231F20" stroke="#F59E0B" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="420" cy="152" r="3.5" fill="#231F20" stroke="#F59E0B" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="450" cy="152" r="3.8" fill="#231F20" stroke="#34D399" stroke-width="1.6" />
        <circle class="rg-pulse-node" cx="480" cy="82" r="3.5" fill="#231F20" stroke="#FFC500" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="480" cy="152" r="3.5" fill="#231F20" stroke="#34D399" stroke-width="1.5" />
        <circle class="rg-pulse-node" cx="480" cy="224" r="3.5" fill="#231F20" stroke="#FB923C" stroke-width="1.5" />

        <text x="320" y="314" text-anchor="middle" fill="rgba(255,255,255,0.58)" font-size="9.5" font-family="DM Mono, monospace">
          38 LANGUAGE &amp; TEMPLATE EXTRACTORS · MVCC SQLITE/FTS5 · GODOT STATIC AUDIT
        </text>

        <circle class="rg-packet" data-path="kg-in-1" data-dur="1.4" data-delay="0" r="3.6" fill="#FFC500" filter="url(#kg-glow)" />
        <circle class="rg-packet" data-path="kg-in-2" data-dur="1.4" data-delay="0.35" r="3.6" fill="#34D399" filter="url(#kg-glow)" />
        <circle class="rg-packet" data-path="kg-out-1" data-dur="1.4" data-delay="0.65" r="3.5" fill="#FFC500" filter="url(#kg-glow)" />
        <circle class="rg-packet" data-path="kg-out-2" data-dur="1.1" data-delay="0.95" r="3.6" fill="#34D399" filter="url(#kg-glow)" />
        <circle class="rg-packet" data-path="kg-out-3" data-dur="1.4" data-delay="1.25" r="3.5" fill="#FB923C" filter="url(#kg-glow)" />
      </svg>
    </div>

    <figcaption v-if="props.caption" class="rgh-flow-cap">
      {{ props.caption }}
    </figcaption>
  </figure>
</template>
