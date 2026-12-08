<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useData } from "vitepress";
import { DEMO_SHOTS } from "../demo/shots";
import { clampCanvasDimensions, shouldRunDemo } from "../demo/playback";
import type { DemoHudState, DemoTheme, IsometricDemoEngine } from "../demo/engine";

const { isDark } = useData();

const figureEl = ref<HTMLElement | null>(null);
const stageEl = ref<HTMLElement | null>(null);
const canvasEl = ref<HTMLCanvasElement | null>(null);

const canvasReady = ref(false);
const userPaused = ref(false);
const prefersReducedMotion = ref(false);
const intersecting = ref(true);
const contentSkipped = ref(false);
const tabVisible = ref(true);
const workerFailed = ref(false);
const disposed = ref(false);
const renderBackend = ref<"worker" | "main" | "static">("static");

const hud = ref<DemoHudState>({
  shotIndex: 0,
  agents: 1,
  workflows: 1,
  indexMode: "LOCAL",
  branchMode: "BASE",
  zoomText: "2.1x",
});

const activeShot = computed(() => DEMO_SHOTS[hud.value.shotIndex] ?? DEMO_SHOTS[0]);
const isActivelyPlaying = computed(() =>
  shouldRunDemo({
    userPaused: userPaused.value,
    intersecting: intersecting.value,
    contentSkipped: contentSkipped.value,
    tabVisible: tabVisible.value,
    backendActive: !workerFailed.value,
    disposed: disposed.value,
  }),
);

let worker: Worker | null = null;
let fallbackEngine: IsometricDemoEngine | null = null;
let intersectionObserver: IntersectionObserver | null = null;
let resizeObserver: ResizeObserver | null = null;
let motionQuery: MediaQueryList | null = null;
let initRaf: number | null = null;
let resizeRaf: number | null = null;
let initialized = false;

function currentTheme(): DemoTheme {
  return isDark.value ? "dark" : "light";
}

function syncEnginePlayback(): void {
  const shouldRun = isActivelyPlaying.value;
  if (worker) {
    worker.postMessage({ type: shouldRun ? "play" : "pause" });
  } else if (fallbackEngine) {
    if (shouldRun) fallbackEngine.start();
    else fallbackEngine.pause();
  }
}

function togglePlayback(): void {
  if (workerFailed.value) return;
  userPaused.value = !userPaused.value;
  syncEnginePlayback();
}

function jumpToShot(index: number): void {
  if (workerFailed.value) return;
  hud.value = { ...hud.value, shotIndex: index };
  if (worker) {
    worker.postMessage({ type: "jump", index });
  } else if (fallbackEngine) {
    fallbackEngine.jumpToShot(index);
  }
}

function sendResize(): void {
  if (disposed.value) return;
  const stage = stageEl.value;
  if (!stage) return;
  const rect = stage.getBoundingClientRect();
  if (rect.width < 60 || rect.height < 40) return;
  const dims = clampCanvasDimensions(rect.width, rect.height, window.devicePixelRatio || 1);
  if (worker) {
    worker.postMessage({ type: "resize", width: dims.width, height: dims.height, dpr: dims.dpr });
  } else if (fallbackEngine) {
    fallbackEngine.resize(dims.width, dims.height, dims.dpr);
  }
}

function scheduleResize(): void {
  if (resizeRaf !== null) return;
  resizeRaf = requestAnimationFrame(() => {
    resizeRaf = null;
    sendResize();
  });
}

function onVisibilityChange(): void {
  tabVisible.value = document.visibilityState === "visible";
  syncEnginePlayback();
}

function onContentVisibilityChange(event: Event): void {
  contentSkipped.value = Boolean((event as Event & { skipped?: boolean }).skipped);
  syncEnginePlayback();
}

function onMotionChange(event: MediaQueryListEvent): void {
  prefersReducedMotion.value = event.matches;
  if (event.matches) {
    userPaused.value = true;
  }
  syncEnginePlayback();
}

async function initEngine(): Promise<void> {
  if (initialized || disposed.value) return;
  const canvas = canvasEl.value;
  const stage = stageEl.value;
  if (!canvas || !stage) return;
  initialized = true;

  const rect = stage.getBoundingClientRect();
  if (rect.height > 0 && typeof window !== "undefined") {
    intersecting.value = rect.bottom > -120 && rect.top < window.innerHeight + 120;
  }
  const rawWidth = rect.width || 920;
  const rawHeight = rect.height || (rawWidth * 9) / 16;
  const dims = clampCanvasDimensions(rawWidth, rawHeight, window.devicePixelRatio || 1);
  const autoplay = isActivelyPlaying.value;
  const theme = currentTheme();

  const canUseOffscreenWorker =
    typeof Worker !== "undefined" && typeof canvas.transferControlToOffscreen === "function";

  if (canUseOffscreenWorker) {
    let w: Worker | null = null;
    try {
      // Construct Worker before transferControlToOffscreen() so the canvas stays usable
      // for the main-thread fallback if Worker creation is blocked (e.g. strict CSP).
      w = new Worker(new URL("../demo/demo.worker.ts", import.meta.url), {
        type: "module",
      });
      w.addEventListener("message", (ev: MessageEvent<{ type: string; state?: DemoHudState }>) => {
        if (disposed.value) return;
        if (ev.data.type === "ready") {
          canvasReady.value = true;
        } else if (ev.data.type === "hud" && ev.data.state) {
          hud.value = ev.data.state;
        }
      });
      w.addEventListener("error", () => {
        w?.terminate();
        if (worker === w) {
          worker = null;
        }
        workerFailed.value = true;
        userPaused.value = true;
        canvasReady.value = false;
        renderBackend.value = "static";
      });
      const offscreen = canvas.transferControlToOffscreen();
      w.postMessage(
        {
          type: "init",
          canvas: offscreen,
          theme,
          width: dims.width,
          height: dims.height,
          dpr: dims.dpr,
          autoplay,
        },
        [offscreen],
      );
      worker = w;
      renderBackend.value = "worker";
      return;
    } catch {
      w?.terminate();
      // Fall through cleanly to main-thread fallback if Worker creation is restricted
    }
  }

  try {
    const { IsometricDemoEngine: EngineCtor } = await import("../demo/engine");
    if (disposed.value) return;
    const engine = new EngineCtor(canvas, {
      theme,
      width: dims.width,
      height: dims.height,
      dpr: dims.dpr,
      onHudChange: (state) => {
        if (!disposed.value) {
          hud.value = state;
        }
      },
    });
    engine.renderOnce();
    fallbackEngine = engine;
    renderBackend.value = "main";
    canvasReady.value = true;
    if (isActivelyPlaying.value) {
      engine.start();
    }
  } catch {
    workerFailed.value = true;
    userPaused.value = true;
    canvasReady.value = false;
    renderBackend.value = "static";
  }
}

watch(isDark, () => {
  const theme = currentTheme();
  if (worker) {
    worker.postMessage({ type: "theme", theme });
  } else if (fallbackEngine) {
    fallbackEngine.setTheme(theme);
  }
});

onMounted(() => {
  if (typeof window === "undefined") return;

  if (typeof window.matchMedia === "function") {
    motionQuery = window.matchMedia("(prefers-reduced-motion: reduce)");
    prefersReducedMotion.value = motionQuery.matches;
    if (motionQuery.matches) {
      userPaused.value = true;
    }
    motionQuery.addEventListener("change", onMotionChange);
  }

  tabVisible.value = document.visibilityState === "visible";
  document.addEventListener("visibilitychange", onVisibilityChange);

  const fig = figureEl.value;
  if (fig) {
    fig.addEventListener("contentvisibilityautostatechange", onContentVisibilityChange);
  }

  if (typeof IntersectionObserver !== "undefined" && stageEl.value) {
    intersectionObserver = new IntersectionObserver(
      (entries) => {
        intersecting.value = entries.some((e) => e.isIntersecting);
        syncEnginePlayback();
      },
      { rootMargin: "120px 0px" },
    );
    intersectionObserver.observe(stageEl.value);
  }

  if (typeof ResizeObserver !== "undefined" && stageEl.value) {
    resizeObserver = new ResizeObserver(() => scheduleResize());
    resizeObserver.observe(stageEl.value);
  }

  // Defer Worker startup by one frame so the SSR WebP poster paints cleanly for LCP first
  initRaf = requestAnimationFrame(() => {
    initRaf = null;
    void initEngine();
  });
});

onBeforeUnmount(() => {
  disposed.value = true;
  if (initRaf !== null) {
    cancelAnimationFrame(initRaf);
    initRaf = null;
  }
  if (resizeRaf !== null) {
    cancelAnimationFrame(resizeRaf);
    resizeRaf = null;
  }
  document.removeEventListener("visibilitychange", onVisibilityChange);
  figureEl.value?.removeEventListener(
    "contentvisibilityautostatechange",
    onContentVisibilityChange,
  );
  motionQuery?.removeEventListener("change", onMotionChange);
  intersectionObserver?.disconnect();
  resizeObserver?.disconnect();

  if (worker) {
    worker.postMessage({ type: "dispose" });
    worker.terminate();
    worker = null;
  }
  if (fallbackEngine) {
    fallbackEngine.dispose();
    fallbackEngine = null;
  }
});
</script>

<template>
  <figure ref="figureEl" class="rg-demo-figure" aria-label="RemGraph isometric use-case demo">
    <div class="rg-demo-header">
      <div class="rg-demo-brand">
        <span class="rg-bp-mark" aria-hidden="true" />
        <span class="rg-demo-title">Use-Case Demo</span>
        <span class="rg-demo-badge">CONCEPTUAL · 1 → 40 AGENTS</span>
      </div>

      <div class="rg-demo-telemetry" aria-hidden="true">
        <span class="rg-demo-pill rg-demo-pill-em">AGENTS {{ hud.agents }}</span>
        <span class="rg-demo-pill">FLOWS {{ hud.workflows }}</span>
        <span class="rg-demo-pill">{{ hud.indexMode }}</span>
        <span class="rg-demo-pill">{{ hud.branchMode }}</span>
      </div>

      <div class="rg-demo-actions">
        <span v-if="workerFailed" class="rg-demo-status">Static preview</span>
        <span v-else-if="prefersReducedMotion && userPaused" class="rg-demo-status">
          Reduced motion · static
        </span>
        <button
          type="button"
          class="rg-demo-play-btn"
          :data-state="userPaused ? 'paused' : 'playing'"
          :disabled="workerFailed"
          @click="togglePlayback">
          {{ userPaused ? "Play demo" : "Pause demo" }}
        </button>
      </div>
    </div>

    <div
      ref="stageEl"
      class="rg-demo-stage"
      :data-backend="renderBackend"
      :data-playing="isActivelyPlaying ? 'true' : 'false'"
      :data-paused="userPaused ? 'true' : 'false'"
      :data-shot="activeShot.id">
      <img
        class="rg-demo-poster rg-demo-poster-light"
        src="/media/usecase-demo-light-poster.webp"
        width="1280"
        height="720"
        decoding="async"
        fetchpriority="high"
        alt="Isometric use-case preview showing RemGraph routing agent queries through Terms Gate, Flows, Shared Daemon, and Layer-Lens." />
      <img
        class="rg-demo-poster rg-demo-poster-dark"
        src="/media/usecase-demo-dark-poster.webp"
        width="1280"
        height="720"
        decoding="async"
        fetchpriority="high"
        alt="Dark-mode isometric use-case preview showing RemGraph routing agent queries through Terms Gate, Flows, Shared Daemon, and Layer-Lens." />
      <canvas
        ref="canvasEl"
        class="rg-demo-canvas"
        :data-ready="canvasReady ? 'true' : 'false'"
        width="1280"
        height="720"
        role="img"
        aria-label="Live isometric canvas animation illustrating RemGraph scaling from one agent querying Terms Gate and Flows to forty parallel agents using a Shared Daemon and isolated Layer-Lens overlays." />
    </div>

    <div class="rg-demo-chapters" role="group" aria-label="Jump to demo scene">
      <button
        v-for="shot in DEMO_SHOTS"
        :key="shot.id"
        type="button"
        class="rg-demo-chapter-btn"
        :data-active="shot.index === hud.shotIndex ? 'true' : 'false'"
        :aria-pressed="shot.index === hud.shotIndex ? 'true' : 'false'"
        :disabled="workerFailed"
        @click="jumpToShot(shot.index)">
        {{ shot.shortLabel }}
      </button>
    </div>

    <figcaption class="rg-demo-caption">
      <p class="rg-demo-shot-line">
        <strong>{{ activeShot.title }}:</strong> {{ activeShot.summary }}
      </p>
      <p class="rg-demo-note">
        Live vector canvas rendered off the main thread (illustrative workflow scale, not a
        benchmark). Scroll below for the reproducible <code>Click 8.1.7</code> CLI walkthrough you
        can run locally.
      </p>
    </figcaption>
  </figure>
</template>
