/**
 * High-performance, DOM-free 30-degree isometric Canvas 2D simulation engine.
 * Designed to run inside a Web Worker via OffscreenCanvas (with main-thread fallback).
 *
 * Performance optimizations over the raw prototype:
 * - Zero ctx.shadowBlur calls in the frame loop (replaces Gaussian blur with crisp translucent halos)
 * - Cached measureText() widths per (font, text) pair
 * - Camera-viewport frustum culling for drafting grid lines
 * - Pre-allocated tagged RenderItem pool (zero closure allocations per frame)
 * - Opaque { alpha: false } 2D context + DPR capped at 2
 * - Throttled HUD state emission (only fires when displayed values change)
 */

import { DEMO_DURATION_SEC, DEMO_SHOTS } from "./shots.ts";
import { clampCanvasDimensions, clampShotIndex } from "./playback.ts";
import {
  CLUSTERS,
  DARK_PALETTE,
  LIGHT_PALETTE,
  LOGICAL_H,
  LOGICAL_W,
  PHASE_BAYS,
  clamp,
  createPackets,
  createRobots,
  easeInOutCubic,
  easeOutExpo,
  lerp,
  worldToIso,
} from "./config.ts";
import { IsoPrimitives } from "./primitives.ts";
import { drawWorld } from "./worldRenderer.ts";
import { RenderKind } from "./types.ts";
import type {
  BuildingState,
  Canvas2DContext,
  CanvasLike,
  DemoDrawState,
  DemoHudState,
  DemoTheme,
  MiniBay,
  PacketState,
  RenderItem,
  RenderKindValue,
  RobotState,
  SpotOpacity,
  ThemePalette,
} from "./types.ts";

export type { DemoHudState, DemoTheme };

export class IsometricDemoEngine implements DemoDrawState {
  private readonly canvas: CanvasLike;
  private readonly ctx: Canvas2DContext;
  private readonly prims: IsoPrimitives;
  private readonly onHudChange?: (state: DemoHudState) => void;

  palette: ThemePalette;
  private width = LOGICAL_W;
  private height = LOGICAL_H;
  private dpr = 1;
  private scaleX = 1;
  private scaleY = 1;

  private rafId: number | null = null;
  private running = false;
  private lastTs: number | null = null;
  private elapsed = 0;
  private simClock = 0;
  private currentShotIdx = 0;
  private liveAgents = 1;
  liveMemFill = 0.28;
  readonly specCols = [4, 3, 2];
  private specColCursor = 0;

  private readonly shotCams: {
    startX: number;
    startY: number;
    startZoom: number;
    endX: number;
    endY: number;
    endZoom: number;
  }[];

  camX: number;
  camY: number;
  camZoom: number;
  readonly spotOpacity: SpotOpacity = { A: 1, B: 0.34, C: 0.28, D: 0.26 };

  readonly miniBays: MiniBay[];
  private readonly miniBayById: Map<string, MiniBay>;
  readonly buildings: BuildingState[];
  readonly robots: RobotState[];
  readonly packets: PacketState[];

  // Pooled render items (eliminates per-frame GC)
  readonly renderPool: RenderItem[] = [];
  renderCount = 0;

  // Throttled HUD emission
  private lastHudKey = "";

  constructor(
    canvas: CanvasLike,
    opts: {
      theme: DemoTheme;
      width?: number;
      height?: number;
      dpr?: number;
      onHudChange?: (state: DemoHudState) => void;
    },
  ) {
    this.canvas = canvas;
    const context = canvas.getContext("2d", {
      alpha: false,
      desynchronized: true,
    }) as Canvas2DContext | null;
    if (!context) {
      throw new Error("Could not acquire 2D canvas context");
    }
    this.ctx = context;
    this.palette = opts.theme === "dark" ? DARK_PALETTE : LIGHT_PALETTE;
    this.onHudChange = opts.onHudChange;

    this.shotCams = DEMO_SHOTS.map((s) => {
      const a = worldToIso(s.camStart.u, s.camStart.v, s.camStart.z);
      const b = worldToIso(s.camEnd.u, s.camEnd.v, s.camEnd.z);
      return {
        startX: a.x,
        startY: a.y,
        startZoom: s.camStart.zoom,
        endX: b.x,
        endY: b.y,
        endZoom: s.camEnd.zoom,
      };
    });

    this.camX = this.shotCams[0].startX;
    this.camY = this.shotCams[0].startY;
    this.camZoom = this.shotCams[0].startZoom;
    this.prims = new IsoPrimitives(this.ctx, this);

    this.miniBays = [
      { id: "AG-01", u: -25.5, v: 1.2, count: 5, max: 12, flash: 0, zone: "A", phaseIdx: -1 },
      ...PHASE_BAYS.map((b, i) => ({
        id: b.id,
        u: b.u + (i === 2 ? 1.1 : -1.1),
        v: b.v - 0.6,
        count: 3 + i,
        max: 10,
        flash: 0,
        zone: "C" as const,
        phaseIdx: i,
      })),
    ];
    this.miniBayById = new Map(this.miniBays.map((b) => [b.id, b]));

    this.buildings = CLUSTERS.map((c) => ({
      clusterId: c.id,
      u: c.building.u,
      v: c.building.v,
      name: c.serviceName,
      completedFloors: 2,
      currentBlocks: 2,
      maxFloors: 6,
      flash: 0,
    }));

    this.robots = createRobots();
    this.packets = createPackets();

    for (let i = 0; i < 96; i++) {
      this.renderPool.push({ depth: 0, kind: RenderKind.MiniBay, index: 0, alpha: 1 });
    }

    this.resize(opts.width ?? LOGICAL_W, opts.height ?? LOGICAL_H, opts.dpr ?? 1);
  }

  resize(width: number, height: number, dpr: number): void {
    const dims = clampCanvasDimensions(width, height, dpr);
    this.dpr = dims.dpr;
    this.width = dims.width;
    this.height = dims.height;
    this.scaleX = dims.width / LOGICAL_W;
    this.scaleY = dims.height / LOGICAL_H;
    this.canvas.width = dims.backingWidth;
    this.canvas.height = dims.backingHeight;
    this.ctx.setTransform(this.dpr * this.scaleX, 0, 0, this.dpr * this.scaleY, 0, 0);
    this.renderFrame(0);
  }

  setTheme(theme: DemoTheme): void {
    this.palette = theme === "dark" ? DARK_PALETTE : LIGHT_PALETTE;
    if (!this.running) {
      this.renderFrame(0);
    }
  }

  jumpToShot(index: number): void {
    const clamped = clampShotIndex(index, DEMO_SHOTS.length);
    const shot = DEMO_SHOTS[clamped];
    this.elapsed = shot.startSec + 0.05;
    this.currentShotIdx = clamped;
    const camDef = this.shotCams[clamped];
    this.camX = camDef.startX;
    this.camY = camDef.startY;
    this.camZoom = camDef.startZoom;
    this.spotOpacity.A = shot.spotlight.A;
    this.spotOpacity.B = shot.spotlight.B;
    this.spotOpacity.C = shot.spotlight.C;
    this.spotOpacity.D = shot.spotlight.D;
    this.renderFrame(0);
  }

  renderOnce(): void {
    this.renderFrame(0);
  }

  start(): void {
    if (this.running) return;
    this.running = true;
    this.lastTs = null;
    const loop = (ts: number) => {
      if (!this.running) return;
      const dt = this.lastTs === null ? 0.016 : Math.min(0.05, (ts - this.lastTs) / 1000);
      this.lastTs = ts;
      this.renderFrame(dt);
      this.rafId = requestAnimationFrame(loop);
    };
    this.rafId = requestAnimationFrame(loop);
  }

  pause(): void {
    this.running = false;
    this.lastTs = null;
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
  }

  dispose(): void {
    this.pause();
    this.prims.clearCache();
  }

  enqueue(depth: number, kind: RenderKindValue, index: number, alpha: number): void {
    if (this.renderCount >= this.renderPool.length) {
      this.renderPool.push({ depth, kind, index, alpha });
    } else {
      const slot = this.renderPool[this.renderCount];
      slot.depth = depth;
      slot.kind = kind;
      slot.index = index;
      slot.alpha = alpha;
    }
    this.renderCount++;
  }

  private renderFrame(dt: number): void {
    const timeScale = DEMO_DURATION_SEC / 56.0;
    if (dt > 0 && this.running) {
      this.simClock += dt;
      this.elapsed = (this.elapsed + dt) % DEMO_DURATION_SEC;
    }

    let shotIdx = DEMO_SHOTS.length - 1;
    for (let i = 0; i < DEMO_SHOTS.length; i++) {
      if (this.elapsed >= DEMO_SHOTS[i].startSec && this.elapsed < DEMO_SHOTS[i].endSec) {
        shotIdx = i;
        break;
      }
    }
    this.currentShotIdx = shotIdx;
    const shot = DEMO_SHOTS[shotIdx];
    const camDef = this.shotCams[shotIdx];
    const shotProg = clamp((this.elapsed - shot.startSec) / (shot.endSec - shot.startSec), 0, 1);
    const easedProg = easeInOutCubic(shotProg);

    const smoothRate = dt > 0 ? Math.min(1, dt * 5.5) : 1;
    this.spotOpacity.A += (shot.spotlight.A - this.spotOpacity.A) * smoothRate;
    this.spotOpacity.B += (shot.spotlight.B - this.spotOpacity.B) * smoothRate;
    this.spotOpacity.C += (shot.spotlight.C - this.spotOpacity.C) * smoothRate;
    this.spotOpacity.D += (shot.spotlight.D - this.spotOpacity.D) * smoothRate;

    const driftX = Math.sin(this.simClock * 0.45) * 3.0;
    const driftY = Math.cos(this.simClock * 0.38) * 2.2;
    const targetX = lerp(camDef.startX, camDef.endX, easedProg) + driftX;
    const targetY = lerp(camDef.startY, camDef.endY, easedProg) + driftY;
    const targetZoom = lerp(camDef.startZoom, camDef.endZoom, easedProg);
    this.camX += (targetX - this.camX) * smoothRate;
    this.camY += (targetY - this.camY) * smoothRate;
    this.camZoom += (targetZoom - this.camZoom) * smoothRate;

    const normT = this.elapsed / timeScale;
    const phaseScale = normT >= 12 ? clamp((normT - 12) / 3.0, 0, 1) : 0;
    const cloudWaveProgress =
      normT >= 32 ? clamp((normT - 32) / 11.5, 0, 1) : normT >= 19 ? 0.14 : 0;

    const simDt = dt > 0 ? (dt / timeScale) * 0.72 : 0;
    let activeCloudRobots = 0;

    for (let i = 0; i < this.robots.length; i++) {
      const r = this.robots[i];
      let targetAct = 1;
      if (r.role === "phase") {
        targetAct = clamp(phaseScale * 4 - r.phaseIdx * 0.6, 0, 1);
      } else if (r.role === "cloud") {
        if (normT >= 32) targetAct = cloudWaveProgress >= r.waveThreshold ? 1 : 0;
        else if (normT >= 19) targetAct = r.localIdx === 0 || r.localIdx === 4 ? 1 : 0;
        else targetAct = 0;
      }
      r.activation += (targetAct - r.activation) * (dt > 0 ? Math.min(1, dt * 8.5) : 1);
      if (r.role === "cloud" && r.activation > 0.55) activeCloudRobots++;

      if (r.pickupFlash > 0 && dt > 0) r.pickupFlash = Math.max(0, r.pickupFlash - dt * 2.2);
      if (r.activation > 0.1 && simDt > 0) {
        r.phase = (r.phase + simDt * r.speed) % 1;
        if (r.phase < 0.42) {
          const k = r.phase / 0.42;
          r.u = lerp(r.homeU, r.hubU, k);
          r.v = lerp(r.homeV, r.hubV, k);
          r.carrying = false;
          r.deposited = false;
        } else if (r.phase < 0.52) {
          if (!r.carrying) r.pickupFlash = 1.0;
          r.u = r.hubU;
          r.v = r.hubV;
          r.carrying = true;
        } else if (r.phase < 0.92) {
          const k = (r.phase - 0.52) / 0.4;
          r.u = lerp(r.hubU, r.homeU, k);
          r.v = lerp(r.hubV, r.homeV, k);
          r.carrying = true;
        } else {
          r.u = r.homeU;
          r.v = r.homeV;
          if (!r.deposited) {
            r.deposited = true;
            if (r.role === "cloud") {
              const b = this.buildings[r.clusterId];
              b.currentBlocks++;
              b.flash = 0.65;
              if (b.currentBlocks >= 4) {
                b.currentBlocks = 0;
                b.completedFloors = b.completedFloors >= b.maxFloors ? 2 : b.completedFloors + 1;
              }
            } else {
              const bay = this.miniBayById.get(r.bayId);
              if (bay) {
                bay.count = bay.count >= bay.max ? 2 : bay.count + 1;
                bay.flash = 0.65;
              }
            }
          }
          r.carrying = false;
        }
      }
    }

    if (dt > 0) {
      for (let i = 0; i < this.miniBays.length; i++) {
        if (this.miniBays[i].flash > 0) {
          this.miniBays[i].flash = Math.max(0, this.miniBays[i].flash - dt * 1.8);
        }
      }
      for (let i = 0; i < this.buildings.length; i++) {
        if (this.buildings[i].flash > 0) {
          this.buildings[i].flash = Math.max(0, this.buildings[i].flash - dt * 1.6);
        }
      }
      for (let i = 0; i < this.packets.length; i++) {
        const p = this.packets[i];
        const prevT = p.t;
        p.t = (p.t + simDt * p.speed) % 1;
        if (p.kind === "specCard" && p.t < prevT) {
          this.specCols[this.specColCursor] = (this.specCols[this.specColCursor] % 6) + 1;
          this.specColCursor = (this.specColCursor + 1) % 3;
        }
      }
    }

    // Update conceptual telemetry state
    let targetAgents = 1;
    let targetMem = 0.28;
    let targetFlows = 1;
    if (normT < 12) {
      targetAgents = 1;
      targetMem = 0.28;
      targetFlows = normT < 6 ? 1 : 2;
    } else if (normT < 19) {
      targetAgents = Math.round(lerp(1, 5, easeOutExpo(clamp((normT - 12) / 3.5, 0, 1))));
      targetMem = 0.56;
      targetFlows = 3;
    } else if (normT < 32) {
      targetAgents = 5;
      targetMem = 0.64;
      targetFlows = 5;
    } else if (normT < 48) {
      targetAgents = Math.max(5, Math.min(40, Math.round(5 + (activeCloudRobots / 40) * 35)));
      targetMem = 0.74;
      targetFlows = 5;
    } else {
      targetAgents = 40;
      targetMem = 0.74;
      targetFlows = 5;
    }
    this.liveAgents += (targetAgents - this.liveAgents) * smoothRate;
    this.liveMemFill += (targetMem - this.liveMemFill) * smoothRate;

    drawWorld(this.prims, this, this.simClock, phaseScale);

    if (this.onHudChange) {
      const dispAgents = Math.round(this.liveAgents);
      const indexMode = dispAgents > 1 ? "SHARED" : "LOCAL";
      const branchMode = normT >= 19 ? "LAYER-LENS" : "BASE";
      const zoomText = `${this.camZoom.toFixed(1)}x`;
      const key = `${shotIdx}|${dispAgents}|${targetFlows}|${indexMode}|${branchMode}|${zoomText}`;
      if (key !== this.lastHudKey) {
        this.lastHudKey = key;
        this.onHudChange({
          shotIndex: shotIdx,
          agents: dispAgents,
          workflows: targetFlows,
          indexMode,
          branchMode,
          zoomText,
        });
      }
    }
  }
}
