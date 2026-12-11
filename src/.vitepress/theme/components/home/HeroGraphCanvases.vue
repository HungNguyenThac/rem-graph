<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from "vue";
import { useData } from "vitepress";
import { gsap } from "gsap";

const { isDark } = useData();

const containerRef = ref<HTMLElement | null>(null);
const wwgRef = ref<HTMLCanvasElement | null>(null);
const kgRef = ref<HTMLCanvasElement | null>(null);

const FEATURED_FLOW_NODES = [
  { name: "checkoutCart", flow: "cart" },
  { name: "createOrder", flow: "order" },
  { name: "authorizePayment", flow: "payment" },
  { name: "reserveInventory", flow: "inventory" },
  { name: "applyCoupon", flow: "pricing" },
  { name: "calculateTax", flow: "billing" },
  { name: "captureCharge", flow: "payment" },
  { name: "verifyWebhook", flow: "payment" },
  { name: "syncLedger", flow: "accounting" },
  { name: "dispatchShipment", flow: "fulfillment" },
  { name: "issueRefund", flow: "refund" },
  { name: "notifyCustomer", flow: "order" },
] as const;

const NODE_COUNT = 124;

let mm: gsap.MatchMedia | null = null;
let observer: IntersectionObserver | null = null;
let onResize: (() => void) | null = null;
let redrawCurrent: (() => void) | null = null;

watch(isDark, () => {
  redrawCurrent?.();
});

onMounted(() => {
  if (!containerRef.value || !wwgRef.value || !kgRef.value) return;

  const wwgCanvas = wwgRef.value;
  const kgCanvas = kgRef.value;

  const setupCanvas = (canvas: HTMLCanvasElement) => {
    const ctx = canvas.getContext("2d");
    if (!ctx) return null;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const cw = canvas.clientWidth;
    const ch = canvas.clientHeight;
    if (cw === 0 || ch === 0) return null;
    canvas.width = Math.max(1, Math.floor(cw * dpr));
    canvas.height = Math.max(1, Math.floor(ch * dpr));
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    return ctx;
  };

  let wwgCtx = setupCanvas(wwgCanvas);
  let kgCtx = setupCanvas(kgCanvas);

  const rand = (seed: number) => {
    const x = Math.sin(seed * 12.9898 + 78.233) * 43758.5453;
    return x - Math.floor(x);
  };

  const featuredIndexMap = new Map<number, { name: string; flow: string }>();
  const featuredIndices: number[] = [];
  for (let k = 0; k < FEATURED_FLOW_NODES.length; k++) {
    const idx = Math.round(14 + (k / (FEATURED_FLOW_NODES.length - 1)) * (NODE_COUNT - 28));
    featuredIndexMap.set(idx, FEATURED_FLOW_NODES[k]);
    featuredIndices.push(idx);
  }

  const nodes = Array.from({ length: NODE_COUNT }, (_, i) => {
    const t = i / (NODE_COUNT - 1);
    const r1 = rand(i * 3 + 1);
    const r2 = rand(i * 3 + 2);
    const r3 = rand(i * 3 + 3);
    const featured = featuredIndexMap.get(i) || null;
    const isHub = Boolean(featured) || i % 11 === 0;
    const u = 0.08 + t * 0.84;
    const nx =
      0.22 +
      u * 0.58 +
      Math.sin(u * Math.PI * 2.1) * 0.11 +
      (r1 - 0.5) * (featured ? 0.16 : 0.28);
    const ny =
      0.06 +
      u * 0.88 +
      Math.cos(u * Math.PI * 1.7) * 0.04 +
      (r2 - 0.5) * (featured ? 0.08 : 0.14);

    return {
      idx: i,
      nx: Math.min(0.92, Math.max(0.08, nx)),
      ny: Math.min(0.94, Math.max(0.06, ny)),
      radius: featured ? 4.8 : isHub ? 3.6 : 1.7 + r3 * 1.8,
      driftPhase: r1 * Math.PI * 2,
      driftSpeed: 0.45 + r3 * 0.4,
      hueMix: Math.min(1, Math.max(0, t * 0.88 + r2 * 0.12)),
      isHub,
      featured,
    };
  });

  const edges: Array<{ a: number; b: number; strength: number; hue: number }> = [];
  const neighborsByNode = new Map<number, Set<number>>();
  const addNeighbor = (u: number, v: number) => {
    if (!neighborsByNode.has(u)) neighborsByNode.set(u, new Set());
    neighborsByNode.get(u)!.add(v);
  };

  for (let i = 0; i < nodes.length; i++) {
    let links = 0;
    for (let j = i + 1; j < nodes.length; j++) {
      const dx = nodes[i].nx - nodes[j].nx;
      const dy = (nodes[i].ny - nodes[j].ny) * 0.88;
      const dist = Math.hypot(dx, dy);
      if (dist < 0.125 && links < 4) {
        links++;
        const strength = Math.pow(1 - dist / 0.125, 1.1);
        edges.push({ a: i, b: j, strength, hue: (nodes[i].hueMix + nodes[j].hueMix) * 0.5 });
        addNeighbor(i, j);
        addNeighbor(j, i);
      }
    }
  }

  const colorForT = (t: number, alpha: number) => {
    const r = Math.round(16 + (2 - 16) * t);
    const g = Math.round(185 + (132 - 185) * t);
    const b = Math.round(129 + (199 - 129) * t);
    return `rgba(${r}, ${g}, ${b}, ${alpha})`;
  };

  const drawRoundedPill = (
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    w: number,
    h: number,
    r: number,
  ) => {
    ctx.beginPath();
    ctx.moveTo(x + r, y);
    ctx.lineTo(x + w - r, y);
    ctx.quadraticCurveTo(x + w, y, x + w, y + r);
    ctx.lineTo(x + w, y + h - r);
    ctx.quadraticCurveTo(x + w, y + h, x + w - r, y + h);
    ctx.lineTo(x + r, y + h);
    ctx.quadraticCurveTo(x, y + h, x, y + h - r);
    ctx.lineTo(x, y + r);
    ctx.quadraticCurveTo(x, y, x + r, y);
    ctx.closePath();
  };

  const firstNode = nodes[featuredIndices[0]];
  const cam = {
    nx: firstNode.nx,
    ny: firstNode.ny,
    zoom: 1.15,
    labelAlpha: 0,
    edgeGlow: 0,
    activeNodeIdx: firstNode.idx,
  };

  let lastTime = 0;
  let isReduced = false;
  let isVisible = true;
  let activeTimeline: gsap.core.Timeline | null = null;

  const drawWwg = (t: number) => {
    if (!wwgCtx) return;
    const w = wwgCanvas.clientWidth;
    const h = wwgCanvas.clientHeight;
    if (w === 0 || h === 0) return;
    wwgCtx.clearRect(0, 0, w, h);

    const grad = wwgCtx.createLinearGradient(w * 0.15, 0, w * 0.85, h);
    grad.addColorStop(0, "rgba(16, 185, 129, 0.72)");
    grad.addColorStop(0.45, "rgba(13, 148, 136, 0.76)");
    grad.addColorStop(1, "rgba(2, 132, 199, 0.72)");
    wwgCtx.strokeStyle = grad;
    wwgCtx.lineWidth = 1.05;

    const strands = 36;
    const steps = 68;
    for (let s = 0; s < strands; s++) {
      const f = s / (strands - 1);
      const ribbonSpread = (f - 0.5) * 300;
      wwgCtx.beginPath();
      for (let i = 0; i <= steps; i++) {
        const u = i / steps;
        const spineX =
          w * 0.28 +
          u * w * 0.56 +
          Math.sin(u * Math.PI * 2.15 + t * 0.22) * (w * 0.16);
        const spineY = -40 + u * (h + 80);
        const twist = Math.cos(u * Math.PI * 1.7 - t * 0.18 + f * 0.9);
        const x = spineX + ribbonSpread * (0.55 + 0.45 * twist);
        const y = spineY + Math.sin(u * Math.PI * 2.4 + f * 1.4 + t * 0.25) * 26 + ribbonSpread * 0.18;
        if (i === 0) wwgCtx.moveTo(x, y);
        else wwgCtx.lineTo(x, y);
      }
      wwgCtx.stroke();
    }
  };

  const drawKg = (t: number, reducedMotion: boolean) => {
    if (!kgCtx) return;
    const w = kgCanvas.clientWidth;
    const h = kgCanvas.clientHeight;
    if (w === 0 || h === 0) return;
    kgCtx.clearRect(0, 0, w, h);

    const driftAmp = reducedMotion ? 0 : 3.2;
    const worldPts = nodes.map((n) => ({
      x: n.nx * w + Math.sin(t * n.driftSpeed + n.driftPhase) * driftAmp,
      y: n.ny * h + Math.cos(t * n.driftSpeed + n.driftPhase) * driftAmp,
      ...n,
    }));

    const viewCenterX = w * 0.52;
    const viewCenterY = h * 0.48;
    const camWorldX = cam.nx * w;
    const camWorldY = cam.ny * h;
    const focusX = viewCenterX + (camWorldX - viewCenterX) * 0.82;
    const focusY = viewCenterY + (camWorldY - viewCenterY) * 0.82;

    const activeIdx = cam.activeNodeIdx;
    const activeNeighbors = neighborsByNode.get(activeIdx) || new Set<number>();
    const activeNode = worldPts[activeIdx];

    kgCtx.save();
    kgCtx.translate(viewCenterX, viewCenterY);
    kgCtx.scale(cam.zoom, cam.zoom);
    kgCtx.translate(-focusX, -focusY);

    kgCtx.strokeStyle = isDark.value ? "rgba(255, 160, 120, 0.08)" : "rgba(218, 28, 92, 0.045)";
    kgCtx.lineWidth = 0.75;
    for (let s = 0; s < 12; s++) {
      const f = s / 11;
      const spread = (f - 0.5) * 185;
      kgCtx.beginPath();
      for (let i = 0; i <= 44; i++) {
        const u = i / 44;
        const x =
          w * 0.22 +
          u * w * 0.58 +
          Math.sin(u * Math.PI * 2.1 + t * 0.18) * (w * 0.11) +
          spread * 0.55;
        const y = 14 + u * (h - 28) + Math.cos(u * Math.PI * 1.8 - t * 0.14 + f) * 20;
        if (i === 0) kgCtx.moveTo(x, y);
        else kgCtx.lineTo(x, y);
      }
      kgCtx.stroke();
    }

    for (const e of edges) {
      const pa = worldPts[e.a];
      const pb = worldPts[e.b];
      const touchesActive = (e.a === activeIdx || e.b === activeIdx) && cam.edgeGlow > 0.02;
      kgCtx.beginPath();
      kgCtx.moveTo(pa.x, pa.y);
      kgCtx.lineTo(pb.x, pb.y);
      kgCtx.strokeStyle = touchesActive
        ? colorForT(activeNode.hueMix, 0.24 + cam.edgeGlow * 0.55)
        : colorForT(e.hue, e.strength * (isDark.value ? 0.34 : 0.24));
      kgCtx.lineWidth = touchesActive ? 1.35 : 0.7;
      kgCtx.stroke();
    }

    for (const p of worldPts) {
      const isFocused = p.idx === activeIdx && cam.edgeGlow > 0.02;
      const isNeighbor = activeNeighbors.has(p.idx) && cam.edgeGlow > 0.05;

      if (isFocused) {
        const pulse = 1 + Math.sin(t * 4.2) * 0.15;
        kgCtx.beginPath();
        kgCtx.arc(p.x, p.y, p.radius * 3.1 * pulse, 0, Math.PI * 2);
        kgCtx.fillStyle = colorForT(p.hueMix, 0.16 * cam.edgeGlow);
        kgCtx.fill();

        kgCtx.beginPath();
        kgCtx.arc(p.x, p.y, p.radius * 1.85, 0, Math.PI * 2);
        kgCtx.strokeStyle = colorForT(p.hueMix, 0.7 * cam.edgeGlow);
        kgCtx.lineWidth = 1.1;
        kgCtx.stroke();
      } else if (p.isHub || isNeighbor) {
        kgCtx.beginPath();
        kgCtx.arc(p.x, p.y, p.radius * 1.9, 0, Math.PI * 2);
        kgCtx.fillStyle = colorForT(p.hueMix, isNeighbor ? 0.2 * cam.edgeGlow : 0.1);
        kgCtx.fill();
      }

      kgCtx.beginPath();
      kgCtx.arc(p.x, p.y, isFocused ? p.radius * 1.12 : p.radius, 0, Math.PI * 2);
      kgCtx.fillStyle = colorForT(p.hueMix, isFocused || isNeighbor ? 0.96 : 0.8);
      kgCtx.fill();
    }

    kgCtx.restore();

    if (activeNode.featured && cam.labelAlpha > 0.01) {
      const screenX = viewCenterX + (activeNode.x - focusX) * cam.zoom;
      const screenY = viewCenterY + (activeNode.y - focusY) * cam.zoom;

      const flowText = activeNode.featured.flow.toUpperCase();
      const nameText = activeNode.featured.name;

      kgCtx.save();
      kgCtx.globalAlpha = cam.labelAlpha;

      kgCtx.font = '500 10px "DM Mono", ui-monospace, monospace';
      const flowW = kgCtx.measureText(flowText).width;
      kgCtx.font = '600 12.5px "Inter Variable", Inter, system-ui, sans-serif';
      const nameW = kgCtx.measureText(nameText).width;

      const padX = 11;
      const pillH = 30;
      const pillW = padX + 8 + flowW + 10 + nameW + padX;
      const placeLeft = screenX + pillW + 24 > w;
      const px = placeLeft ? screenX - pillW - 16 : screenX + 16;
      const py = screenY - pillH / 2;

      kgCtx.beginPath();
      kgCtx.moveTo(screenX + (placeLeft ? -8 : 8), screenY);
      kgCtx.lineTo(placeLeft ? px + pillW : px, screenY);
      kgCtx.strokeStyle = colorForT(activeNode.hueMix, 0.78);
      kgCtx.lineWidth = 1.1;
      kgCtx.stroke();

      kgCtx.shadowColor = isDark.value ? "rgba(0, 0, 0, 0.45)" : "rgba(15, 23, 42, 0.14)";
      kgCtx.shadowBlur = 14;
      kgCtx.shadowOffsetY = 4;
      drawRoundedPill(kgCtx, px, py, pillW, pillH, 8);
      kgCtx.fillStyle = isDark.value ? "rgba(27, 27, 31, 0.96)" : "rgba(255, 255, 255, 0.97)";
      kgCtx.fill();

      kgCtx.shadowColor = "transparent";
      kgCtx.strokeStyle = colorForT(activeNode.hueMix, 0.6);
      kgCtx.lineWidth = 1;
      kgCtx.stroke();

      kgCtx.beginPath();
      kgCtx.arc(px + padX + 2, screenY, 3, 0, Math.PI * 2);
      kgCtx.fillStyle = colorForT(activeNode.hueMix, 1);
      kgCtx.fill();

      kgCtx.font = '500 10px "JetBrains Mono Variable", "JetBrains Mono", ui-monospace, monospace';
      kgCtx.fillStyle = isDark.value ? "#34d399" : "#047857";
      kgCtx.textBaseline = "middle";
      kgCtx.fillText(flowText, px + padX + 10, screenY + 0.5);

      kgCtx.font = '600 12.5px "Inter Variable", Inter, system-ui, sans-serif';
      kgCtx.fillStyle = isDark.value ? "#f4f4f5" : "#18181b";
      kgCtx.fillText(nameText, px + padX + 10 + flowW + 8, screenY + 0.5);

      kgCtx.restore();
    }
  };

  redrawCurrent = () => {
    drawWwg(lastTime);
    drawKg(lastTime, isReduced);
  };

  onResize = () => {
    wwgCtx = setupCanvas(wwgCanvas);
    kgCtx = setupCanvas(kgCanvas);
    redrawCurrent?.();
  };
  window.addEventListener("resize", onResize, { passive: true });

  if (typeof IntersectionObserver !== "undefined" && containerRef.value.parentElement) {
    observer = new IntersectionObserver(
      (entries) => {
        isVisible = Boolean(entries[0]?.isIntersecting);
        if (activeTimeline) {
          if (isVisible) activeTimeline.resume();
          else activeTimeline.pause();
        }
      },
      { threshold: 0.01 },
    );
    observer.observe(containerRef.value.parentElement);
  }

  mm = gsap.matchMedia();

  mm.add("(min-width: 768px) and (prefers-reduced-motion: reduce)", () => {
    isReduced = true;
    wwgCtx = setupCanvas(wwgCanvas);
    kgCtx = setupCanvas(kgCanvas);
    cam.zoom = 1.65;
    cam.labelAlpha = 1;
    cam.edgeGlow = 1;
    drawWwg(0);
    drawKg(0, true);
  });

  mm.add("(min-width: 768px) and (prefers-reduced-motion: no-preference)", () => {
    isReduced = false;
    wwgCtx = setupCanvas(wwgCanvas);
    kgCtx = setupCanvas(kgCanvas);

    const tl = gsap.timeline({ repeat: -1 });
    for (let i = 0; i < featuredIndices.length; i++) {
      const target = nodes[featuredIndices[i]];
      const seg = gsap.timeline();

      seg
        .call(() => {
          cam.activeNodeIdx = target.idx;
        })
        .to(cam, {
          nx: target.nx,
          ny: target.ny,
          duration: 1.55,
          ease: "power3.inOut",
        })
        .to(
          cam,
          {
            zoom: 1.1,
            duration: 0.65,
            ease: "power2.inOut",
          },
          0,
        )
        .to(
          cam,
          {
            zoom: 1.82,
            duration: 1.15,
            ease: "expo.out",
          },
          0.55,
        )
        .to(
          cam,
          {
            edgeGlow: 1,
            labelAlpha: 1,
            duration: 0.5,
            ease: "power2.out",
          },
          1.15,
        )
        .to(cam, {
          zoom: 1.88,
          duration: 1.8,
          ease: "sine.inOut",
        })
        .to(cam, {
          labelAlpha: 0,
          edgeGlow: 0,
          duration: 0.35,
          ease: "power2.in",
        });

      tl.add(seg);
    }

    activeTimeline = tl;
    if (!isVisible) tl.pause();

    const tick = (time: number) => {
      if (!isVisible) return;
      lastTime = time;
      drawWwg(time);
      drawKg(time, false);
    };
    gsap.ticker.add(tick);

    return () => {
      gsap.ticker.remove(tick);
      activeTimeline = null;
    };
  });
});

onUnmounted(() => {
  mm?.revert();
  mm = null;
  observer?.disconnect();
  observer = null;
  if (onResize) window.removeEventListener("resize", onResize);
  onResize = null;
  redrawCurrent = null;
});
</script>

<template>
  <div ref="containerRef" aria-hidden="true" style="display: contents">
    <div class="rgh-hero-canvas-wwg">
      <canvas ref="wwgRef" style="width: 100%; height: 100%; display: block" />
    </div>
    <div class="rgh-hero-canvas-kg">
      <canvas ref="kgRef" style="width: 100%; height: 100%; display: block" />
    </div>
  </div>
</template>
