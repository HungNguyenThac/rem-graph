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

export type DemoTheme = "light" | "dark";

export interface DemoHudState {
  shotIndex: number;
  agents: number;
  workflows: number;
  indexMode: "LOCAL" | "SHARED";
  branchMode: "BASE" | "LAYER-LENS";
  zoomText: string;
}

type Canvas2DContext = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;
type CanvasLike = HTMLCanvasElement | OffscreenCanvas;

interface ClusterConfig {
  id: number;
  daemonName: string;
  serviceName: string;
  daemon: { u: number; v: number };
  lensPos: { u: number; v: number };
  building: { u: number; v: number };
}

interface MiniBay {
  id: string;
  u: number;
  v: number;
  count: number;
  max: number;
  flash: number;
  zone: "A" | "C";
  phaseIdx: number;
}

interface BuildingState {
  clusterId: number;
  u: number;
  v: number;
  name: string;
  completedFloors: number;
  currentBlocks: number;
  maxFloors: number;
  flash: number;
}

interface RobotState {
  zone: "A" | "C" | "D";
  role: "hero" | "phase" | "cloud";
  bayId: string;
  phaseIdx: number;
  clusterId: number;
  localIdx: number;
  homeU: number;
  homeV: number;
  hubU: number;
  hubV: number;
  u: number;
  v: number;
  phase: number;
  speed: number;
  carrying: boolean;
  deposited: boolean;
  pickupFlash: number;
  activation: number;
  waveThreshold: number;
  seed: number;
}

interface PacketState {
  zone: "A" | "B" | "C" | "D";
  kind:
    | "selfLearn"
    | "bridge"
    | "flowWarn"
    | "planLink"
    | "compactPacket"
    | "mainTrunk"
    | "execFlow"
    | "specCard"
    | "specDispatch";
  pts: readonly (readonly [number, number, number])[];
  segLens: number[];
  totalLen: number;
  t: number;
  speed: number;
  size: number;
  color: "emerald" | "emeraldSoft" | "amber" | "blue" | "blueSoft" | "specTile";
}

// Tagged union render item — avoids allocating per-frame closures in renderQueue
const RenderKind = {
  MiniBay: 0,
  TermsGate: 1,
  SemanticCyl: 2,
  FlowsHub: 3,
  CheckoutBox: 4,
  BillingBox: 5,
  PlanVault: 6,
  SharedDaemon: 7,
  MemPool: 8,
  Compactor: 9,
  MainDaemon: 10,
  ExecHub: 11,
  SpecBoard: 12,
  ClusterDaemon: 13,
  ClusterLens: 14,
  Building: 15,
  Robot: 16,
} as const;

type RenderKindValue = (typeof RenderKind)[keyof typeof RenderKind];

interface RenderItem {
  depth: number;
  kind: RenderKindValue;
  index: number;
  alpha: number;
}

interface ThemePalette {
  paper: string;
  gridMinorRgb: string;
  gridMajor: string;
  shadow: string;
  padNeutralFill: string;
  padNeutralStroke: string;
  padEmeraldFill: string;
  padEmeraldStroke: string;
  padBlueFill: string;
  padBlueStroke: string;
  conveyorTop: string;
  conveyorLeft: string;
  conveyorRight: string;
  conveyorStroke: string;
  pillLightBg: string;
  pillLightColor: string;
  pillLightBorder: string;
  pillMutedColor: string;
  pillEmeraldBg: string;
  pillEmeraldColor: string;
  pillEmeraldBorder: string;
  pillAmberBg: string;
  pillAmberColor: string;
  pillAmberBorder: string;
  pillBlueBg: string;
  pillBlueColor: string;
  pillBlueBorder: string;
  pillDarkBg: string;
  pillDarkColor: string;
  pillDarkAccent: string;
  buildingPadFill: string;
  buildingPadStroke: string;
  storyTop: string;
  storyLeft: string;
  storyRight: string;
  storyStroke: string;
  scaffStroke: string;
  craneStroke: string;
  cylTop: string;
  cylLeft: string;
  cylRight: string;
  cylStroke: string;
  clusterTop: string;
  clusterLeft: string;
  clusterRight: string;
  clusterStroke: string;
}

const LIGHT_PALETTE: ThemePalette = {
  paper: "#f8f8f5",
  gridMinorRgb: "231, 231, 224",
  gridMajor: "rgba(214, 214, 204, 0.9)",
  shadow: "rgba(15, 23, 42, 0.08)",
  padNeutralFill: "rgba(255, 255, 255, 0.54)",
  padNeutralStroke: "rgba(71, 85, 105, 0.38)",
  padEmeraldFill: "rgba(236, 253, 245, 0.38)",
  padEmeraldStroke: "rgba(5, 150, 105, 0.46)",
  padBlueFill: "rgba(239, 246, 255, 0.65)",
  padBlueStroke: "rgba(37, 99, 235, 0.45)",
  conveyorTop: "#f1f5f4",
  conveyorLeft: "#cbd5e1",
  conveyorRight: "#e2e8f0",
  conveyorStroke: "#475569",
  pillLightBg: "rgba(255, 255, 255, 0.95)",
  pillLightColor: "#1e293b",
  pillLightBorder: "rgba(30, 41, 59, 0.22)",
  pillMutedColor: "#475569",
  pillEmeraldBg: "#ecfdf5",
  pillEmeraldColor: "#065f46",
  pillEmeraldBorder: "#059669",
  pillAmberBg: "#fffbeb",
  pillAmberColor: "#92400e",
  pillAmberBorder: "#d97706",
  pillBlueBg: "#eff6ff",
  pillBlueColor: "#1d4ed8",
  pillBlueBorder: "#2563eb",
  pillDarkBg: "#1e293b",
  pillDarkColor: "#ffffff",
  pillDarkAccent: "#34d399",
  buildingPadFill: "rgba(255, 255, 255, 0.78)",
  buildingPadStroke: "rgba(30, 41, 59, 0.32)",
  storyTop: "#ffffff",
  storyLeft: "#cbd5e1",
  storyRight: "#e2e8f0",
  storyStroke: "#1e293b",
  scaffStroke: "rgba(71, 85, 105, 0.38)",
  craneStroke: "#1e293b",
  cylTop: "#f8fafc",
  cylLeft: "#cbd5e1",
  cylRight: "#e2e8f0",
  cylStroke: "#475569",
  clusterTop: "#ecfdf5",
  clusterLeft: "#cbd5e1",
  clusterRight: "#f1f5f4",
  clusterStroke: "#1e293b",
};

const DARK_PALETTE: ThemePalette = {
  paper: "#0f172a",
  gridMinorRgb: "36, 52, 79",
  gridMajor: "rgba(51, 65, 85, 0.85)",
  shadow: "rgba(2, 6, 23, 0.42)",
  padNeutralFill: "rgba(30, 41, 59, 0.62)",
  padNeutralStroke: "rgba(148, 163, 184, 0.36)",
  padEmeraldFill: "rgba(6, 78, 59, 0.34)",
  padEmeraldStroke: "rgba(52, 211, 153, 0.45)",
  padBlueFill: "rgba(30, 58, 138, 0.4)",
  padBlueStroke: "rgba(96, 165, 250, 0.48)",
  conveyorTop: "#334155",
  conveyorLeft: "#1e293b",
  conveyorRight: "#293548",
  conveyorStroke: "#64748b",
  pillLightBg: "rgba(15, 23, 42, 0.94)",
  pillLightColor: "#f1f5f9",
  pillLightBorder: "rgba(148, 163, 184, 0.38)",
  pillMutedColor: "#cbd5e1",
  pillEmeraldBg: "rgba(6, 78, 59, 0.92)",
  pillEmeraldColor: "#a7f3d0",
  pillEmeraldBorder: "#34d399",
  pillAmberBg: "rgba(120, 53, 15, 0.92)",
  pillAmberColor: "#fde68a",
  pillAmberBorder: "#fbbf24",
  pillBlueBg: "rgba(30, 58, 138, 0.92)",
  pillBlueColor: "#bfdbfe",
  pillBlueBorder: "#60a5fa",
  pillDarkBg: "#020617",
  pillDarkColor: "#f8fafc",
  pillDarkAccent: "#6ee7b7",
  buildingPadFill: "rgba(30, 41, 59, 0.72)",
  buildingPadStroke: "rgba(148, 163, 184, 0.38)",
  storyTop: "#334155",
  storyLeft: "#1e293b",
  storyRight: "#293548",
  storyStroke: "#94a3b8",
  scaffStroke: "rgba(148, 163, 184, 0.42)",
  craneStroke: "#cbd5e1",
  cylTop: "#334155",
  cylLeft: "#1e293b",
  cylRight: "#475569",
  cylStroke: "#94a3b8",
  clusterTop: "#065f46",
  clusterLeft: "#1e293b",
  clusterRight: "#334155",
  clusterStroke: "#94a3b8",
};

const PACKET_PALETTES = {
  emerald: { top: "#34d399", left: "#059669", right: "#10b981", stroke: "#064e3b" },
  emeraldSoft: { top: "#a7f3d0", left: "#10b981", right: "#34d399", stroke: "#059669" },
  amber: { top: "#fcd34d", left: "#d97706", right: "#f59e0b", stroke: "#78350f" },
  blue: { top: "#60a5fa", left: "#1d4ed8", right: "#2563eb", stroke: "#1e3a8a" },
  blueSoft: { top: "#93c5fd", left: "#3b82f6", right: "#60a5fa", stroke: "#1d4ed8" },
  specTile: { top: "#ffffff", left: "#2563eb", right: "#3b82f6", stroke: "#1e3a8a" },
} as const;

const CLUSTERS: readonly ClusterConfig[] = [
  {
    id: 0,
    daemonName: "Shared Daemon #1 · Frontend",
    serviceName: "FRONTEND",
    daemon: { u: 13.0, v: -3.0 },
    lensPos: { u: 12.2, v: -6.8 },
    building: { u: 11.5, v: -11.5 },
  },
  {
    id: 1,
    daemonName: "Shared Daemon #2 · Cart",
    serviceName: "CART SERVICE",
    daemon: { u: 29.0, v: -3.0 },
    lensPos: { u: 33.0, v: -2.7 },
    building: { u: 37.5, v: -2.5 },
  },
  {
    id: 2,
    daemonName: "Shared Daemon #3 · Payment",
    serviceName: "PAYMENT SERVICE",
    daemon: { u: 13.0, v: 13.0 },
    lensPos: { u: 12.2, v: 17.0 },
    building: { u: 11.5, v: 21.5 },
  },
  {
    id: 3,
    daemonName: "Shared Daemon #4 · Order",
    serviceName: "ORDER SERVICE",
    daemon: { u: 29.0, v: 13.0 },
    lensPos: { u: 33.0, v: 13.8 },
    building: { u: 37.5, v: 14.5 },
  },
];

const PHASE_BAYS = [
  { id: "AG-02", u: -3.4, v: -3.6 },
  { id: "AG-03", u: 0.4, v: -4.6 },
  { id: "AG-04", u: 3.8, v: -3.0 },
  { id: "AG-05", u: -3.6, v: 7.2 },
] as const;

const EXEC_HUB = { u: 21.5, v: -9.5 };
const SPEC_BOARD = { u: 29.0, v: -11.2 };
const BUILDING_SLOTS = [
  { du: -1.3, dv: -1.3 },
  { du: 0.15, dv: -1.3 },
  { du: -1.3, dv: 0.15 },
  { du: 0.15, dv: 0.15 },
] as const;
const MINI_BAY_SLOTS = [
  [-0.52, -0.52],
  [0.05, -0.52],
  [-0.52, 0.05],
  [0.05, 0.05],
] as const;

const LOGICAL_W = 1280;
const LOGICAL_H = 720;
const VIEW_CX = 640;
const VIEW_CY = 374;
const COS30 = Math.cos(Math.PI / 6);
const SIN30 = 0.5;
const UNIT = 22.0;

function worldToIso(u: number, v: number, z = 0) {
  return {
    x: (u - v) * COS30 * UNIT,
    y: (u + v) * SIN30 * UNIT - z * UNIT,
  };
}

function easeInOutCubic(t: number): number {
  return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
}

function easeOutExpo(t: number): number {
  return t === 1 ? 1 : 1 - Math.pow(2, -10 * t);
}

function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

function clamp(val: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, val));
}

function makePacket(
  zone: PacketState["zone"],
  kind: PacketState["kind"],
  pts: readonly (readonly [number, number, number])[],
  t: number,
  speed: number,
  size: number,
  color: PacketState["color"],
): PacketState {
  const segLens: number[] = [];
  let totalLen = 0;
  for (let i = 0; i < pts.length - 1; i++) {
    const a = pts[i];
    const b = pts[i + 1];
    const d = Math.hypot(b[0] - a[0], b[1] - a[1], (b[2] - a[2]) * 0.8);
    segLens.push(d);
    totalLen += d;
  }
  return { zone, kind, pts, segLens, totalLen, t, speed, size, color };
}

export class IsometricDemoEngine {
  private readonly canvas: CanvasLike;
  private readonly ctx: Canvas2DContext;
  private readonly onHudChange?: (state: DemoHudState) => void;

  private palette: ThemePalette;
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
  private liveMemFill = 0.28;
  private specCols = [4, 3, 2];
  private specColCursor = 0;

  private readonly shotCams: {
    startX: number;
    startY: number;
    startZoom: number;
    endX: number;
    endY: number;
    endZoom: number;
  }[];

  private camX: number;
  private camY: number;
  private camZoom: number;
  private readonly spotOpacity = { A: 1, B: 0.34, C: 0.28, D: 0.26 };

  private readonly miniBays: MiniBay[];
  private readonly miniBayById: Map<string, MiniBay>;
  private readonly buildings: BuildingState[];
  private readonly robots: RobotState[];
  private readonly packets: PacketState[];

  // Pooled render items & measureText cache (eliminates per-frame GC & layout thrash)
  private readonly renderPool: RenderItem[] = [];
  private renderCount = 0;
  private readonly textWidthCache = new Map<string, number>();

  // Last emitted HUD snapshot for throttling postMessage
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

    this.robots = this.createRobots();
    this.packets = this.createPackets();

    for (let i = 0; i < 96; i++) {
      this.renderPool.push({ depth: 0, kind: RenderKind.MiniBay, index: 0, alpha: 1 });
    }

    this.resize(opts.width ?? LOGICAL_W, opts.height ?? LOGICAL_H, opts.dpr ?? 1);
  }

  private createRobots(): RobotState[] {
    const out: RobotState[] = [
      {
        zone: "A",
        role: "hero",
        bayId: "AG-01",
        phaseIdx: -1,
        clusterId: -1,
        localIdx: 0,
        homeU: -23.9,
        homeV: 2.0,
        hubU: -19.15,
        hubV: 2.0,
        u: -24.2,
        v: 2.0,
        phase: 0.08,
        speed: 0.3,
        carrying: false,
        deposited: false,
        pickupFlash: 0,
        activation: 1,
        waveThreshold: 0,
        seed: 1.1,
      },
    ];

    PHASE_BAYS.forEach((b, idx) => {
      const dirU = -0.5 - b.u;
      const dirV = 2.0 - b.v;
      const dist = Math.hypot(dirU, dirV);
      out.push({
        zone: "C",
        role: "phase",
        bayId: b.id,
        phaseIdx: idx,
        clusterId: -1,
        localIdx: idx,
        homeU: b.u,
        homeV: b.v,
        hubU: -0.5 - (dirU / dist) * 2.1,
        hubV: 2.0 - (dirV / dist) * 2.1,
        u: b.u,
        v: b.v,
        phase: (0.15 + idx * 0.24) % 1,
        speed: 0.28 + idx * 0.015,
        carrying: false,
        deposited: false,
        pickupFlash: 0,
        activation: 0,
        waveThreshold: 0,
        seed: 2.3 + idx * 1.4,
      });
    });

    let clNum = 1;
    CLUSTERS.forEach((c, cIdx) => {
      const du = c.building.u - c.daemon.u;
      const dv = c.building.v - c.daemon.v;
      const len = Math.hypot(du, dv);
      const nx = du / len;
      const ny = dv / len;
      const px = -ny;
      const py = nx;
      for (let r = 0; r < 10; r++) {
        const lane = ((r % 5) - 2) * 0.85;
        const rowShift = r >= 5 ? 0.5 : 0;
        const homeU = c.building.u - nx * 2.6 + px * lane;
        const homeV = c.building.v - ny * 2.6 + py * lane;
        const hubU = c.daemon.u + nx * 1.9 + px * (lane * 0.55);
        const hubV = c.daemon.v + ny * 1.9 + py * (lane * 0.55);
        out.push({
          zone: "D",
          role: "cloud",
          bayId: "",
          phaseIdx: -1,
          clusterId: cIdx,
          localIdx: r,
          homeU,
          homeV,
          hubU,
          hubV,
          u: homeU,
          v: homeV,
          phase: (r * 0.11 + cIdx * 0.19 + rowShift) % 1,
          speed: 0.24 + (r % 4) * 0.025,
          carrying: false,
          deposited: false,
          pickupFlash: 0,
          activation: 0,
          waveThreshold: clamp(cIdx * 0.14 + (r / 10) * 0.44, 0.02, 0.94),
          seed: 10 + clNum * 1.3,
        });
        clNum++;
      }
    });
    return out;
  }

  private createPackets(): PacketState[] {
    const list: PacketState[] = [
      makePacket(
        "A",
        "selfLearn",
        [
          [-17.5, 2, 0.45],
          [-17.5, -3.6, 0.45],
          [-15.2, -1.2, 1.15],
          [-17.5, 2, 0.65],
        ],
        0.1,
        0.22,
        0.32,
        "emeraldSoft",
      ),
      makePacket(
        "B",
        "flowWarn",
        [
          [-9.5, 2, 0.55],
          [-9.5, -3.4, 0.45],
          [-9.5, 2, 0.55],
        ],
        0.0,
        0.32,
        0.3,
        "amber",
      ),
      makePacket(
        "B",
        "flowWarn",
        [
          [-9.5, 2, 0.55],
          [-5.2, 2, 0.45],
          [-5.2, -2.6, 0.45],
        ],
        0.5,
        0.3,
        0.3,
        "amber",
      ),
      makePacket(
        "B",
        "planLink",
        [
          [-9.5, 2, 0.55],
          [-10.0, 7.4, 0.55],
          [-9.5, 2, 0.55],
        ],
        0.2,
        0.28,
        0.3,
        "emerald",
      ),
    ];
    for (let i = 0; i < 3; i++) {
      list.push(
        makePacket(
          "B",
          "bridge",
          [
            [-17.0, 2, 0.55],
            [-9.5, 2, 0.55],
            [-0.5, 2, 0.55],
          ],
          i * 0.33,
          0.22,
          0.34,
          "emerald",
        ),
      );
    }
    for (let i = 0; i < 4; i++) {
      list.push(
        makePacket(
          "C",
          "compactPacket",
          [
            [-0.5, 2, 0.55],
            [5.5, 2, 0.55],
            [11.5, 2, 0.55],
            [11.5, 5, 0.55],
            [21, 5, 0.65],
          ],
          i * 0.25,
          0.18,
          0.46,
          "emerald",
        ),
      );
    }
    CLUSTERS.forEach((c, idx) => {
      for (let k = 0; k < 2; k++) {
        list.push(
          makePacket(
            "D",
            "mainTrunk",
            [
              [21, 5, 0.65],
              [c.daemon.u, c.daemon.v, 0.55],
              [21, 5, 0.65],
            ],
            (idx * 0.21 + k * 0.5) % 1,
            0.26,
            0.34,
            "emerald",
          ),
        );
      }
      list.push(
        makePacket(
          "D",
          "specDispatch",
          [
            [29.0, -10.2, 0.55],
            [c.daemon.u, c.daemon.v, 0.55],
          ],
          (idx * 0.26) % 1,
          0.19,
          0.24,
          "blueSoft",
        ),
      );
    });
    for (let k = 0; k < 3; k++) {
      list.push(
        makePacket(
          "D",
          "execFlow",
          [
            [21, 5, 0.72],
            [21.5, -9.5, 0.72],
            [21, 5, 0.72],
          ],
          k * 0.33,
          0.24,
          0.34,
          "blue",
        ),
      );
    }
    for (let k = 0; k < 4; k++) {
      list.push(
        makePacket(
          "D",
          "specCard",
          [
            [22.6, -9.8, 0.75],
            [27.8, -11.0, 0.75],
          ],
          k * 0.25,
          0.28,
          0.42,
          "specTile",
        ),
      );
    }
    return list;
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
    this.textWidthCache.clear();
  }

  private toScreen(u: number, v: number, z = 0): { x: number; y: number } {
    const xIso = (u - v) * COS30 * UNIT;
    const yIso = (u + v) * SIN30 * UNIT - z * UNIT;
    return {
      x: VIEW_CX + (xIso - this.camX) * this.camZoom,
      y: VIEW_CY + (yIso - this.camY) * this.camZoom,
    };
  }

  private enqueue(depth: number, kind: RenderKindValue, index: number, alpha: number): void {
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

    this.drawWorld(this.simClock, phaseScale);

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

  private drawDraftingGrid(): void {
    const ctx = this.ctx;
    const p = this.palette;
    ctx.fillStyle = p.paper;
    ctx.fillRect(0, 0, LOGICAL_W, LOGICAL_H);

    // Camera frustum culling: convert 4 screen corners back to (u, v) world coordinates
    const corners = [
      { sx: -60, sy: -60 },
      { sx: LOGICAL_W + 60, sy: -60 },
      { sx: LOGICAL_W + 60, sy: LOGICAL_H + 60 },
      { sx: -60, sy: LOGICAL_H + 60 },
    ];
    let minU = Infinity;
    let maxU = -Infinity;
    let minV = Infinity;
    let maxV = -Infinity;
    for (let i = 0; i < 4; i++) {
      const xIso = (corners[i].sx - VIEW_CX) / this.camZoom + this.camX;
      const yIso = (corners[i].sy - VIEW_CY) / this.camZoom + this.camY;
      const uMinusV = xIso / (COS30 * UNIT);
      const uPlusV = yIso / (SIN30 * UNIT);
      const u = 0.5 * (uPlusV + uMinusV);
      const v = 0.5 * (uPlusV - uMinusV);
      if (u < minU) minU = u;
      if (u > maxU) maxU = u;
      if (v < minV) minV = v;
      if (v > maxV) maxV = v;
    }

    const uStart = Math.floor(minU / 2) * 2;
    const uEnd = Math.ceil(maxU / 2) * 2;
    const vStart = Math.floor(minV / 2) * 2;
    const vEnd = Math.ceil(maxV / 2) * 2;

    const minorAlpha = clamp((this.camZoom - 0.36) / 0.55, 0.22, 0.85);
    ctx.lineWidth = 1;
    ctx.strokeStyle = `rgba(${p.gridMinorRgb}, ${minorAlpha.toFixed(2)})`;
    ctx.beginPath();
    for (let u = uStart; u <= uEnd; u += 2) {
      if (u % 8 === 0) continue;
      const a = this.toScreen(u, vStart, 0);
      const b = this.toScreen(u, vEnd, 0);
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
    }
    for (let v = vStart; v <= vEnd; v += 2) {
      if (v % 8 === 0) continue;
      const a = this.toScreen(uStart, v, 0);
      const b = this.toScreen(uEnd, v, 0);
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
    }
    ctx.stroke();

    ctx.strokeStyle = p.gridMajor;
    ctx.lineWidth = 1.1;
    ctx.beginPath();
    const uMajStart = Math.floor(minU / 8) * 8;
    const vMajStart = Math.floor(minV / 8) * 8;
    for (let u = uMajStart; u <= uEnd; u += 8) {
      const a = this.toScreen(u, vStart, 0);
      const b = this.toScreen(u, vEnd, 0);
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
    }
    for (let v = vMajStart; v <= vEnd; v += 8) {
      const a = this.toScreen(uStart, v, 0);
      const b = this.toScreen(uEnd, v, 0);
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
    }
    ctx.stroke();
  }

  private drawZonePad(
    u0: number,
    v0: number,
    du: number,
    dv: number,
    fill: string,
    stroke: string,
    dashed: boolean,
    alpha: number,
  ): void {
    const ctx = this.ctx;
    const p0 = this.toScreen(u0, v0, 0);
    const p1 = this.toScreen(u0 + du, v0, 0);
    const p2 = this.toScreen(u0 + du, v0 + dv, 0);
    const p3 = this.toScreen(u0, v0 + dv, 0);
    ctx.save();
    ctx.globalAlpha = alpha;
    ctx.beginPath();
    ctx.moveTo(p0.x, p0.y);
    ctx.lineTo(p1.x, p1.y);
    ctx.lineTo(p2.x, p2.y);
    ctx.lineTo(p3.x, p3.y);
    ctx.closePath();
    ctx.fillStyle = fill;
    ctx.fill();
    ctx.strokeStyle = stroke;
    ctx.lineWidth = Math.max(0.85, 1.1 * Math.min(1.2, this.camZoom));
    if (dashed) ctx.setLineDash([6 * Math.min(1.1, this.camZoom), 4 * Math.min(1.1, this.camZoom)]);
    ctx.stroke();
    ctx.restore();
  }

  private drawIsoRail(
    pts: readonly (readonly [number, number, number])[],
    stroke: string,
    width: number,
    dashed: readonly [number, number] | null,
    dashOffset: number,
    alpha: number,
    halo = false,
  ): void {
    const ctx = this.ctx;
    ctx.save();
    ctx.beginPath();
    for (let i = 0; i < pts.length; i++) {
      const s = this.toScreen(pts[i][0], pts[i][1], pts[i][2]);
      if (i === 0) ctx.moveTo(s.x, s.y);
      else ctx.lineTo(s.x, s.y);
    }
    const lineW = Math.max(0.85, width * clamp(this.camZoom, 0.52, 1.45));
    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // Zero-shadowBlur soft halo: single translucent wide stroke is ~5x faster than shadowBlur
    if (halo) {
      ctx.globalAlpha = alpha * 0.22;
      ctx.strokeStyle = stroke;
      ctx.lineWidth = lineW * 3.0;
      ctx.stroke();
    }

    ctx.globalAlpha = alpha;
    ctx.strokeStyle = stroke;
    ctx.lineWidth = lineW;
    if (dashed) {
      const k = clamp(this.camZoom, 0.58, 1.3);
      ctx.setLineDash([dashed[0] * k, dashed[1] * k]);
      ctx.lineDashOffset = dashOffset * k;
    }
    ctx.stroke();
    ctx.restore();
  }

  private drawIsoBox(
    u0: number,
    v0: number,
    du: number,
    dv: number,
    z0: number,
    dz: number,
    top: string,
    left: string,
    right: string,
    stroke: string,
    lineWidth: number,
    alpha: number,
    shadow = true,
  ): void {
    const ctx = this.ctx;
    ctx.save();
    ctx.globalAlpha = alpha;

    if (shadow && z0 >= 0) {
      const s0 = this.toScreen(u0 + 0.18, v0 + 0.18, 0);
      const s1 = this.toScreen(u0 + du + 0.18, v0 + 0.18, 0);
      const s2 = this.toScreen(u0 + du + 0.18, v0 + dv + 0.18, 0);
      const s3 = this.toScreen(u0 + 0.18, v0 + dv + 0.18, 0);
      ctx.beginPath();
      ctx.moveTo(s0.x, s0.y);
      ctx.lineTo(s1.x, s1.y);
      ctx.lineTo(s2.x, s2.y);
      ctx.lineTo(s3.x, s3.y);
      ctx.closePath();
      ctx.fillStyle = this.palette.shadow;
      ctx.fill();
    }

    const p100 = this.toScreen(u0 + du, v0, z0);
    const p110 = this.toScreen(u0 + du, v0 + dv, z0);
    const p010 = this.toScreen(u0, v0 + dv, z0);
    const p001 = this.toScreen(u0, v0, z0 + dz);
    const p101 = this.toScreen(u0 + du, v0, z0 + dz);
    const p111 = this.toScreen(u0 + du, v0 + dv, z0 + dz);
    const p011 = this.toScreen(u0, v0 + dv, z0 + dz);

    ctx.strokeStyle = stroke;
    ctx.lineWidth = Math.max(0.6, lineWidth * clamp(this.camZoom, 0.55, 1.35));
    ctx.lineJoin = "round";

    ctx.beginPath();
    ctx.moveTo(p010.x, p010.y);
    ctx.lineTo(p110.x, p110.y);
    ctx.lineTo(p111.x, p111.y);
    ctx.lineTo(p011.x, p011.y);
    ctx.closePath();
    ctx.fillStyle = left;
    ctx.fill();
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(p100.x, p100.y);
    ctx.lineTo(p110.x, p110.y);
    ctx.lineTo(p111.x, p111.y);
    ctx.lineTo(p101.x, p101.y);
    ctx.closePath();
    ctx.fillStyle = right;
    ctx.fill();
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(p001.x, p001.y);
    ctx.lineTo(p101.x, p101.y);
    ctx.lineTo(p111.x, p111.y);
    ctx.lineTo(p011.x, p011.y);
    ctx.closePath();
    ctx.fillStyle = top;
    ctx.fill();
    ctx.stroke();
    ctx.restore();
  }

  private drawIsoCylinder(
    u: number,
    v: number,
    radius: number,
    z0: number,
    height: number,
    top: string,
    bodyLeft: string,
    bodyRight: string,
    stroke: string,
    accentRing: string | null,
    alpha: number,
  ): void {
    const ctx = this.ctx;
    const cBot = this.toScreen(u, v, z0);
    const cTop = this.toScreen(u, v, z0 + height);
    const rx = radius * UNIT * this.camZoom * 1.16;
    const ry = rx * 0.577;

    ctx.save();
    ctx.globalAlpha = alpha;
    const cShad = this.toScreen(u + 0.2, v + 0.2, 0);
    ctx.beginPath();
    ctx.ellipse(cShad.x, cShad.y, rx * 1.05, ry * 1.05, 0, 0, Math.PI * 2);
    ctx.fillStyle = this.palette.shadow;
    ctx.fill();

    const grad = ctx.createLinearGradient(cTop.x - rx, 0, cTop.x + rx, 0);
    grad.addColorStop(0, bodyLeft);
    grad.addColorStop(0.55, bodyRight);
    grad.addColorStop(1, bodyLeft);

    ctx.beginPath();
    ctx.moveTo(cTop.x - rx, cTop.y);
    ctx.lineTo(cBot.x - rx, cBot.y);
    ctx.ellipse(cBot.x, cBot.y, rx, ry, 0, Math.PI, 0, true);
    ctx.lineTo(cTop.x + rx, cTop.y);
    ctx.closePath();
    ctx.fillStyle = grad;
    ctx.fill();
    ctx.strokeStyle = stroke;
    ctx.lineWidth = Math.max(0.75, 1.05 * clamp(this.camZoom, 0.55, 1.3));
    ctx.stroke();

    ctx.beginPath();
    ctx.ellipse(cTop.x, cTop.y, rx, ry, 0, 0, Math.PI * 2);
    ctx.fillStyle = top;
    ctx.fill();
    ctx.stroke();

    if (accentRing) {
      ctx.beginPath();
      ctx.ellipse(cTop.x, cTop.y, rx * 0.64, ry * 0.64, 0, 0, Math.PI * 2);
      ctx.strokeStyle = accentRing;
      ctx.lineWidth = Math.max(1.0, 1.5 * clamp(this.camZoom, 0.55, 1.3));
      ctx.stroke();
    }
    ctx.restore();
  }

  private drawIsoHexPrism(
    u: number,
    v: number,
    radius: number,
    z0: number,
    height: number,
    alpha: number,
  ): void {
    const ctx = this.ctx;
    const ptsBot: { x: number; y: number }[] = [];
    const ptsTop: { x: number; y: number }[] = [];
    for (let i = 0; i < 6; i++) {
      const ang = (Math.PI / 3) * i + Math.PI / 6;
      const du = Math.cos(ang) * radius;
      const dv = Math.sin(ang) * radius;
      ptsBot.push(this.toScreen(u + du, v + dv, z0));
      ptsTop.push(this.toScreen(u + du, v + dv, z0 + height));
    }
    ctx.save();
    ctx.globalAlpha = alpha;
    ctx.strokeStyle = "#064e3b";
    ctx.lineWidth = Math.max(0.8, 1.1 * clamp(this.camZoom, 0.6, 1.3));
    ctx.lineJoin = "round";

    ctx.beginPath();
    for (let i = 0; i < 6; i++) {
      if (i === 0) ctx.moveTo(ptsBot[i].x + 4, ptsBot[i].y + 4);
      else ctx.lineTo(ptsBot[i].x + 4, ptsBot[i].y + 4);
    }
    ctx.closePath();
    ctx.fillStyle = this.palette.shadow;
    ctx.fill();

    const faces = [];
    for (let i = 0; i < 6; i++) {
      const j = (i + 1) % 6;
      faces.push({ i, j, midY: (ptsBot[i].y + ptsBot[j].y) * 0.5 });
    }
    faces.sort((a, b) => a.midY - b.midY);
    for (let k = 2; k < 6; k++) {
      const f = faces[k];
      ctx.beginPath();
      ctx.moveTo(ptsBot[f.i].x, ptsBot[f.i].y);
      ctx.lineTo(ptsBot[f.j].x, ptsBot[f.j].y);
      ctx.lineTo(ptsTop[f.j].x, ptsTop[f.j].y);
      ctx.lineTo(ptsTop[f.i].x, ptsTop[f.i].y);
      ctx.closePath();
      ctx.fillStyle = k % 2 === 0 ? "#059669" : "#10b981";
      ctx.fill();
      ctx.stroke();
    }

    ctx.beginPath();
    for (let i = 0; i < 6; i++) {
      if (i === 0) ctx.moveTo(ptsTop[i].x, ptsTop[i].y);
      else ctx.lineTo(ptsTop[i].x, ptsTop[i].y);
    }
    ctx.closePath();
    ctx.fillStyle = "#ecfdf5";
    ctx.fill();
    ctx.stroke();

    ctx.beginPath();
    for (let i = 0; i < 6; i++) {
      const ang = (Math.PI / 3) * i + Math.PI / 6;
      const p = this.toScreen(
        u + Math.cos(ang) * radius * 0.58,
        v + Math.sin(ang) * radius * 0.58,
        z0 + height,
      );
      if (i === 0) ctx.moveTo(p.x, p.y);
      else ctx.lineTo(p.x, p.y);
    }
    ctx.closePath();
    ctx.strokeStyle = "#059669";
    ctx.lineWidth = Math.max(0.8, 1.3 * clamp(this.camZoom, 0.6, 1.3));
    ctx.stroke();
    ctx.restore();
  }

  private drawLayerLensPlate(
    u: number,
    v: number,
    size: number,
    zBase: number,
    alpha: number,
    floatOffset: number,
  ): void {
    const ctx = this.ctx;
    const z = zBase + floatOffset;
    const hs = size * 0.5;
    const p0 = this.toScreen(u - hs, v - hs, z);
    const p1 = this.toScreen(u + hs, v - hs, z);
    const p2 = this.toScreen(u + hs, v + hs, z);
    const p3 = this.toScreen(u - hs, v + hs, z);

    ctx.save();
    ctx.globalAlpha = alpha;
    ctx.strokeStyle = "rgba(16, 185, 129, 0.35)";
    ctx.lineWidth = Math.max(0.6, 0.9 * clamp(this.camZoom, 0.5, 1.2));
    ctx.setLineDash([3, 3]);
    const t1 = this.toScreen(u - hs * 0.65, v - hs * 0.65, z);
    const b1 = this.toScreen(u - hs * 0.65, v - hs * 0.65, Math.max(0.05, zBase - 0.8));
    const t2 = this.toScreen(u + hs * 0.65, v + hs * 0.65, z);
    const b2 = this.toScreen(u + hs * 0.65, v + hs * 0.65, Math.max(0.05, zBase - 0.8));
    ctx.beginPath();
    ctx.moveTo(t1.x, t1.y);
    ctx.lineTo(b1.x, b1.y);
    ctx.moveTo(t2.x, t2.y);
    ctx.lineTo(b2.x, b2.y);
    ctx.stroke();
    ctx.setLineDash([]);

    ctx.beginPath();
    ctx.moveTo(p0.x, p0.y);
    ctx.lineTo(p1.x, p1.y);
    ctx.lineTo(p2.x, p2.y);
    ctx.lineTo(p3.x, p3.y);
    ctx.closePath();
    ctx.fillStyle = "rgba(16, 185, 129, 0.32)";
    ctx.fill();
    ctx.strokeStyle = "#059669";
    ctx.lineWidth = Math.max(0.75, 1.3 * clamp(this.camZoom, 0.55, 1.3));
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(lerp(p0.x, p1.x, 0.2), lerp(p0.y, p1.y, 0.2));
    ctx.lineTo(lerp(p3.x, p2.x, 0.6), lerp(p3.y, p2.y, 0.6));
    ctx.strokeStyle = "rgba(255, 255, 255, 0.72)";
    ctx.lineWidth = Math.max(0.6, 1.0 * clamp(this.camZoom, 0.55, 1.2));
    ctx.stroke();
    ctx.restore();
  }

  private drawIsoRobot(r: RobotState, alpha: number, nowSec: number): void {
    const s = r.role === "cloud" ? 0.88 : 1.0;
    const bob = Math.abs(Math.sin(nowSec * 12 + r.seed)) * 0.1;
    const u = r.u;
    const v = r.v;
    const z = 0.05;

    this.drawIsoBox(
      u - 0.32 * s,
      v - 0.32 * s,
      0.64 * s,
      0.64 * s,
      z,
      0.18 * s,
      "#334155",
      "#0f172a",
      "#1e293b",
      "#0f172a",
      0.75,
      alpha,
      true,
    );
    this.drawIsoBox(
      u - 0.36 * s,
      v - 0.36 * s,
      0.72 * s,
      0.72 * s,
      z + 0.18 * s + bob,
      0.58 * s,
      "#ffffff",
      "#cbd5e1",
      "#e2e8f0",
      "#1e293b",
      0.85,
      alpha,
      false,
    );
    if (this.camZoom > 0.75) {
      this.drawIsoBox(
        u - 0.46 * s,
        v - 0.12 * s,
        0.12 * s,
        0.24 * s,
        z + 0.32 * s + bob,
        0.32 * s,
        "#94a3b8",
        "#475569",
        "#64748b",
        "#1e293b",
        0.6,
        alpha,
        false,
      );
      this.drawIsoBox(
        u + 0.34 * s,
        v - 0.12 * s,
        0.12 * s,
        0.24 * s,
        z + 0.32 * s + bob,
        0.32 * s,
        "#94a3b8",
        "#475569",
        "#64748b",
        "#1e293b",
        0.6,
        alpha,
        false,
      );
    }
    this.drawIsoBox(
      u - 0.25 * s,
      v - 0.25 * s,
      0.5 * s,
      0.5 * s,
      z + 0.76 * s + bob,
      0.28 * s,
      "#1e293b",
      "#10b981",
      "#059669",
      "#064e3b",
      0.75,
      alpha,
      false,
    );

    if (r.carrying) {
      const bSz = 0.52 * s;
      this.drawIsoBox(
        u - bSz * 0.5,
        v - bSz * 0.5,
        bSz,
        bSz,
        z + 1.12 * s + bob,
        bSz * 0.88,
        "#34d399",
        "#059669",
        "#10b981",
        "#064e3b",
        0.85,
        alpha,
        false,
      );
    }

    if (r.pickupFlash > 0.05) {
      const c = this.toScreen(u, v, z + 0.9 * s);
      const ctx = this.ctx;
      ctx.save();
      ctx.globalAlpha = r.pickupFlash * alpha;
      ctx.beginPath();
      ctx.ellipse(
        c.x,
        c.y,
        (0.9 + (1 - r.pickupFlash) * 0.9) * UNIT * this.camZoom * 0.7,
        (0.5 + (1 - r.pickupFlash) * 0.5) * UNIT * this.camZoom * 0.7,
        0,
        0,
        Math.PI * 2,
      );
      ctx.strokeStyle = "#10b981";
      ctx.lineWidth = 1.6;
      ctx.stroke();
      ctx.restore();
    }
  }

  private drawMiniBay(bay: MiniBay, alpha: number): void {
    this.drawZonePad(
      bay.u - 0.85,
      bay.v - 0.85,
      1.7,
      1.7,
      this.palette.padEmeraldFill,
      "#059669",
      false,
      alpha,
    );
    for (let i = 0; i < bay.count; i++) {
      const layer = Math.floor(i / 4);
      const s = MINI_BAY_SLOTS[i % 4];
      const isNewest = i === bay.count - 1 && bay.flash > 0.05;
      this.drawIsoBox(
        bay.u + s[0],
        bay.v + s[1],
        0.48,
        0.48,
        0.04 + layer * 0.44,
        0.4,
        isNewest ? "#6ee7b7" : "#ecfdf5",
        isNewest ? "#059669" : "#10b981",
        isNewest ? "#10b981" : "#34d399",
        "#064e3b",
        0.75,
        alpha,
        layer === 0,
      );
    }
  }

  private drawBuilding(b: BuildingState, nowSec: number, alpha: number): void {
    const p = this.palette;
    const { u, v } = b;
    this.drawZonePad(
      u - 2.6,
      v - 2.6,
      5.2,
      5.2,
      p.buildingPadFill,
      p.buildingPadStroke,
      false,
      alpha,
    );
    this.drawIsoBox(
      u - 2.0,
      v - 2.0,
      4.0,
      4.0,
      0,
      0.36,
      p.storyRight,
      "#64748b",
      p.storyLeft,
      p.storyStroke,
      0.9,
      alpha,
      true,
    );

    const floorH = 0.76;
    for (let f = 0; f < b.completedFloors; f++) {
      const z = 0.36 + f * floorH;
      const isFresh = b.flash > 0.05 && b.currentBlocks === 0 && f === b.completedFloors - 1;
      this.drawIsoBox(
        u - 1.72,
        v - 1.72,
        3.44,
        3.44,
        z,
        floorH - 0.06,
        isFresh ? "#d1fae5" : p.storyTop,
        isFresh ? "#6ee7b7" : p.storyLeft,
        isFresh ? "#a7f3d0" : p.storyRight,
        isFresh ? "#059669" : p.storyStroke,
        0.85,
        alpha,
        false,
      );
    }

    const topZ = 0.36 + b.completedFloors * floorH;
    for (let i = 0; i < b.currentBlocks; i++) {
      const slot = BUILDING_SLOTS[i];
      const isFlash = b.flash > 0.05 && i === b.currentBlocks - 1;
      this.drawIsoBox(
        u + slot.du,
        v + slot.dv,
        1.18,
        1.18,
        topZ,
        floorH - 0.08,
        isFlash ? "#6ee7b7" : "#ecfdf5",
        "#059669",
        "#10b981",
        "#064e3b",
        0.85,
        alpha,
        false,
      );
    }

    const scaffTopZ = topZ + floorH + 0.65;
    const ctx = this.ctx;
    ctx.save();
    ctx.globalAlpha = alpha;
    ctx.strokeStyle = p.scaffStroke;
    ctx.lineWidth = Math.max(0.65, 0.9 * clamp(this.camZoom, 0.5, 1.2));
    ctx.setLineDash([3, 3]);
    ctx.beginPath();
    for (const [cu, cv] of [
      [-1.92, -1.92],
      [1.92, -1.92],
      [1.92, 1.92],
      [-1.92, 1.92],
    ]) {
      const pBot = this.toScreen(u + cu, v + cv, 0.36);
      const pTop = this.toScreen(u + cu, v + cv, scaffTopZ);
      ctx.moveTo(pBot.x, pBot.y);
      ctx.lineTo(pTop.x, pTop.y);
    }
    ctx.stroke();
    ctx.setLineDash([]);

    const mastBase = this.toScreen(u + 1.92, v - 1.92, scaffTopZ);
    const mastTop = this.toScreen(u + 1.92, v - 1.92, scaffTopZ + 0.75);
    const ang = Math.sin(nowSec * 0.75 + b.clusterId * 1.4) * 0.65;
    const jibTip = this.toScreen(
      u + 1.92 - Math.cos(ang) * 2.8,
      v - 1.92 + Math.sin(ang) * 2.8,
      scaffTopZ + 0.85,
    );
    const counter = this.toScreen(
      u + 1.92 + Math.cos(ang) * 0.9,
      v - 1.92 - Math.sin(ang) * 0.9,
      scaffTopZ + 0.85,
    );
    ctx.strokeStyle = p.craneStroke;
    ctx.lineWidth = Math.max(1.0, 1.5 * clamp(this.camZoom, 0.5, 1.25));
    ctx.beginPath();
    ctx.moveTo(mastBase.x, mastBase.y);
    ctx.lineTo(mastTop.x, mastTop.y);
    ctx.moveTo(counter.x, counter.y);
    ctx.lineTo(jibTip.x, jibTip.y);
    ctx.stroke();

    const hookEnd = this.toScreen(
      u + 1.92 - Math.cos(ang) * 2.2,
      v - 1.92 + Math.sin(ang) * 2.2,
      topZ + 0.55,
    );
    ctx.strokeStyle = "#10b981";
    ctx.lineWidth = Math.max(0.7, 0.9 * clamp(this.camZoom, 0.5, 1.2));
    ctx.beginPath();
    ctx.moveTo(lerp(mastTop.x, jibTip.x, 0.78), lerp(mastTop.y, jibTip.y, 0.78));
    ctx.lineTo(hookEnd.x, hookEnd.y);
    ctx.stroke();
    ctx.restore();
  }

  private drawPillLabel(
    u: number,
    v: number,
    z: number,
    text: string,
    opts: {
      offsetY?: number;
      bg: string;
      border: string;
      color: string;
      fontSize?: number;
      alpha: number;
      minZoom?: number;
    },
  ): void {
    const minZoom = opts.minZoom ?? 0;
    if (this.camZoom < minZoom || opts.alpha <= 0.05) return;

    let zoomFade = 1;
    if (this.camZoom - minZoom < 0.12) zoomFade = clamp((this.camZoom - minZoom) / 0.12, 0, 1);

    const pos = this.toScreen(u, v, z);
    const px = pos.x;
    const py = pos.y + (opts.offsetY ?? 0);
    if (px < -140 || px > LOGICAL_W + 140 || py < -40 || py > LOGICAL_H + 40) return;

    const fs = opts.fontSize ?? 11.5;
    const font = `600 ${fs}px "JetBrains Mono Variable", "JetBrains Mono", ui-monospace, monospace`;
    const cacheKey = `${fs}|${text}`;
    const ctx = this.ctx;

    let textW = this.textWidthCache.get(cacheKey);
    ctx.save();
    ctx.font = font;
    if (textW === undefined) {
      textW = ctx.measureText(text).width;
      this.textWidthCache.set(cacheKey, textW);
    }

    const w = textW + 16;
    const h = fs + 9;
    const rx = px - w * 0.5;
    const ry = py - h * 0.5;
    const r = 5;

    ctx.globalAlpha = opts.alpha * zoomFade;
    ctx.beginPath();
    ctx.moveTo(rx + r, ry);
    ctx.lineTo(rx + w - r, ry);
    ctx.quadraticCurveTo(rx + w, ry, rx + w, ry + r);
    ctx.lineTo(rx + w, ry + h - r);
    ctx.quadraticCurveTo(rx + w, ry + h, rx + w - r, ry + h);
    ctx.lineTo(rx + r, ry + h);
    ctx.quadraticCurveTo(rx, ry + h, rx, ry + h - r);
    ctx.lineTo(rx, ry + r);
    ctx.quadraticCurveTo(rx, ry, rx + r, ry);
    ctx.closePath();

    ctx.fillStyle = opts.bg;
    ctx.fill();
    ctx.strokeStyle = opts.border;
    ctx.lineWidth = 1.1;
    ctx.stroke();

    ctx.fillStyle = opts.color;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(text, px, py + 0.5);
    ctx.restore();
  }

  private drawWorld(nowSec: number, phaseScale: number): void {
    const p = this.palette;
    const sp = this.spotOpacity;
    const dashFast = -nowSec * 36;
    const dashMed = -nowSec * 24;

    this.drawDraftingGrid();

    // Floor pads
    this.drawZonePad(-27.2, -5.8, 13.0, 10.6, p.padEmeraldFill, p.padEmeraldStroke, true, sp.A);
    this.drawZonePad(-13.2, -5.6, 10.2, 15.2, p.padNeutralFill, p.padNeutralStroke, true, sp.B);
    this.drawZonePad(-5.6, -6.4, 13.6, 15.8, p.padEmeraldFill, p.padEmeraldStroke, true, sp.C);
    this.drawZonePad(6.8, -15.5, 35.2, 41.2, p.padNeutralFill, p.padEmeraldStroke, true, sp.D);
    this.drawZonePad(18.5, -14.2, 14.2, 7.6, p.padBlueFill, p.padBlueStroke, true, sp.D);

    // Rails
    this.drawIsoRail(
      [
        [-24.2, 2, 0.25],
        [-17.5, 2, 0.25],
      ],
      "#059669",
      2.2,
      [6, 4],
      dashFast,
      sp.A,
    );
    this.drawIsoRail(
      [
        [-17.5, 2, 0.35],
        [-17.5, -3.6, 0.35],
      ],
      "#64748b",
      1.4,
      [4, 4],
      dashMed,
      sp.A * 0.85,
    );
    this.drawIsoRail(
      [
        [-17.5, -3.6, 0.65],
        [-15.2, -1.2, 1.15],
        [-17.5, 2, 0.65],
      ],
      "#10b981",
      1.5,
      [4, 3],
      dashFast,
      sp.A,
      true,
    );

    this.drawIsoBox(
      -17.5,
      1.35,
      23.8,
      1.3,
      0.15,
      0.25,
      p.conveyorTop,
      p.conveyorLeft,
      p.conveyorRight,
      p.conveyorStroke,
      0.9,
      Math.max(sp.A, sp.B, sp.C),
      true,
    );
    this.drawIsoRail(
      [
        [-17.2, 2, 0.44],
        [5.5, 2, 0.44],
      ],
      "#10b981",
      1.6,
      [7, 5],
      dashFast,
      Math.max(sp.B, sp.C),
    );

    const flowPulse = 0.72 + 0.28 * Math.sin(nowSec * 4.2);
    this.drawIsoRail(
      [
        [-9.5, 2, 0.42],
        [-9.5, -3.4, 0.32],
      ],
      "#d97706",
      2.1,
      [6, 3],
      dashFast,
      sp.B * flowPulse,
      true,
    );
    this.drawIsoRail(
      [
        [-9.5, 2, 0.42],
        [-5.2, 2, 0.38],
        [-5.2, -2.6, 0.32],
      ],
      "#d97706",
      2.1,
      [6, 3],
      dashFast,
      sp.B * flowPulse,
      true,
    );
    this.drawIsoRail(
      [
        [-9.5, 2, 0.42],
        [-10.0, 7.4, 0.42],
      ],
      "#059669",
      2.2,
      [5, 3],
      dashFast,
      sp.B,
      true,
    );

    for (let i = 0; i < PHASE_BAYS.length; i++) {
      const b = PHASE_BAYS[i];
      const act = clamp(phaseScale * 4 - i * 0.6, 0, 1);
      this.drawIsoRail(
        [
          [b.u, b.v, 0.22],
          [-0.5, 2, 0.28],
        ],
        act > 0.3 ? "#10b981" : "#94a3b8",
        act > 0.3 ? 1.8 : 1.1,
        [5, 4],
        dashFast,
        sp.C * (0.35 + 0.65 * act),
      );
    }

    this.drawIsoRail(
      [
        [5.5, 2, 0.42],
        [11.5, 2, 0.42],
        [11.5, 5, 0.42],
        [21, 5, 0.42],
      ],
      "#059669",
      2.2,
      [8, 4],
      dashFast,
      Math.max(sp.C, sp.D) * 0.9,
    );

    for (let i = 0; i < CLUSTERS.length; i++) {
      const c = CLUSTERS[i];
      this.drawIsoRail(
        [
          [21, 5, 0.46],
          [c.daemon.u, c.daemon.v, 0.42],
        ],
        "#059669",
        2.3,
        [7, 4],
        dashFast,
        sp.D,
      );
      this.drawIsoRail(
        [
          [c.daemon.u, c.daemon.v, 0.16],
          [c.building.u, c.building.v, 0.16],
        ],
        "#10b981",
        1.5,
        [4, 5],
        dashMed,
        sp.D * 0.65,
      );
      this.drawIsoRail(
        [
          [29.0, -10.2, 0.35],
          [c.daemon.u, c.daemon.v, 0.35],
        ],
        "#60a5fa",
        1.15,
        [4, 6],
        dashMed,
        sp.D * 0.58,
      );
    }

    this.drawIsoRail(
      [
        [21, 5, 0.5],
        [21.5, -9.5, 0.5],
      ],
      "#2563eb",
      2.6,
      [7, 4],
      dashFast,
      sp.D,
      true,
    );
    this.drawIsoRail(
      [
        [21.5, -9.5, 0.5],
        [29.0, -11.2, 0.5],
      ],
      "#2563eb",
      2.6,
      [7, 4],
      dashFast,
      sp.D,
      true,
    );

    // Depth-sorted pooled render queue (zero closures allocated!)
    this.renderCount = 0;
    for (let i = 0; i < this.miniBays.length; i++) {
      const bay = this.miniBays[i];
      const alpha =
        bay.zone === "A"
          ? sp.A
          : sp.C * (0.3 + 0.7 * clamp(phaseScale * 4 - bay.phaseIdx * 0.6, 0, 1));
      this.enqueue(bay.u + bay.v, RenderKind.MiniBay, i, alpha);
    }
    this.enqueue(-15.5, RenderKind.TermsGate, 0, sp.A);
    this.enqueue(-21.1, RenderKind.SemanticCyl, 0, sp.A);
    this.enqueue(-7.5, RenderKind.FlowsHub, 0, sp.B);
    this.enqueue(-12.9, RenderKind.CheckoutBox, 0, sp.B);
    this.enqueue(-7.8, RenderKind.BillingBox, 0, sp.B);
    this.enqueue(-2.6, RenderKind.PlanVault, 0, sp.B);
    this.enqueue(1.5, RenderKind.SharedDaemon, 0, sp.C);
    this.enqueue(9.2, RenderKind.MemPool, 0, sp.C);
    this.enqueue(7.5, RenderKind.Compactor, 0, sp.C);
    this.enqueue(26.0, RenderKind.MainDaemon, 0, sp.D);
    this.enqueue(EXEC_HUB.u + EXEC_HUB.v, RenderKind.ExecHub, 0, sp.D);
    this.enqueue(SPEC_BOARD.u + SPEC_BOARD.v, RenderKind.SpecBoard, 0, sp.D);
    for (let i = 0; i < CLUSTERS.length; i++) {
      const c = CLUSTERS[i];
      this.enqueue(c.daemon.u + c.daemon.v, RenderKind.ClusterDaemon, i, sp.D);
      this.enqueue(c.lensPos.u + c.lensPos.v, RenderKind.ClusterLens, i, sp.D);
      this.enqueue(this.buildings[i].u + this.buildings[i].v, RenderKind.Building, i, sp.D);
    }
    for (let i = 0; i < this.robots.length; i++) {
      const r = this.robots[i];
      const alpha = sp[r.zone] * r.activation;
      if (alpha > 0.05) {
        this.enqueue(r.u + r.v + 0.18, RenderKind.Robot, i, alpha);
      }
    }

    // Insertion sort on near-sorted active prefix (O(n) in steady state, zero slice allocations)
    for (let i = 1; i < this.renderCount; i++) {
      const item = this.renderPool[i];
      const d = item.depth;
      let j = i - 1;
      while (j >= 0 && this.renderPool[j].depth > d) {
        this.renderPool[j + 1] = this.renderPool[j];
        j--;
      }
      this.renderPool[j + 1] = item;
    }

    for (let i = 0; i < this.renderCount; i++) {
      const it = this.renderPool[i];
      this.executeRenderItem(it, nowSec);
    }

    // Packets
    for (let i = 0; i < this.packets.length; i++) {
      const pk = this.packets[i];
      const pAlpha = sp[pk.zone];
      if (pAlpha < 0.15) continue;
      let target = pk.t * pk.totalLen;
      let pu = pk.pts[0][0];
      let pv = pk.pts[0][1];
      let pz = pk.pts[0][2];
      for (let s = 0; s < pk.segLens.length; s++) {
        const seg = pk.segLens[s];
        if (target <= seg || s === pk.segLens.length - 1) {
          const ratio = seg > 0 ? clamp(target / seg, 0, 1) : 0;
          const a = pk.pts[s];
          const b = pk.pts[s + 1];
          pu = lerp(a[0], b[0], ratio);
          pv = lerp(a[1], b[1], ratio);
          pz = lerp(a[2], b[2], ratio);
          break;
        }
        target -= seg;
      }

      const pal = PACKET_PALETTES[pk.color];
      if (pk.color === "specTile") {
        this.drawIsoBox(
          pu - 0.38,
          pv - 0.22,
          0.76,
          0.44,
          pz,
          0.16,
          pal.top,
          pal.left,
          pal.right,
          pal.stroke,
          0.8,
          pAlpha,
          false,
        );
      } else {
        const sz = pk.kind === "compactPacket" ? (pu < 5.5 ? 0.5 : 0.24) : pk.size;
        this.drawIsoBox(
          pu - sz * 0.5,
          pv - sz * 0.5,
          sz,
          sz,
          pz,
          sz,
          pal.top,
          pal.left,
          pal.right,
          pal.stroke,
          0.75,
          pAlpha,
          false,
        );
      }
    }

    // 100% English architectural labels (cached text widths, zero overlap)
    this.drawPillLabel(-25.5, 1.2, 2.0, "AGENT AG-01 · TASK BAY", {
      alpha: sp.A,
      bg: p.pillDarkBg,
      color: p.pillDarkColor,
      border: "#059669",
      minZoom: 0.85,
    });
    this.drawPillLabel(-17.5, 2, 2.75, "TERMS GATE", {
      alpha: sp.A,
      bg: "#047857",
      color: "#ffffff",
      border: "#065f46",
      minZoom: 0.42,
    });
    this.drawPillLabel(-21.6, 2.8, 0.75, "Direct term hit", {
      alpha: sp.A,
      bg: p.pillEmeraldBg,
      color: p.pillEmeraldColor,
      border: p.pillEmeraldBorder,
      fontSize: 10.2,
      minZoom: 1.35,
    });
    this.drawPillLabel(-17.5, -3.6, 1.65, "Semantic Fallback", {
      alpha: sp.A,
      bg: p.pillLightBg,
      color: p.pillMutedColor,
      border: p.pillLightBorder,
      fontSize: 10.2,
      minZoom: 1.15,
    });
    this.drawPillLabel(-15.0, -1.2, 1.55, "Self-Learn +Term", {
      alpha: sp.A,
      bg: p.pillEmeraldBg,
      color: p.pillEmeraldColor,
      border: p.pillEmeraldBorder,
      fontSize: 10,
      minZoom: 1.45,
    });

    this.drawPillLabel(-9.5, 2, 2.2, "FLOWS & IMPACT", {
      alpha: sp.B,
      bg: p.pillDarkBg,
      color: p.pillDarkColor,
      border: "#475569",
      minZoom: 0.42,
    });
    this.drawPillLabel(-9.5, -3.4, 1.45, "Checkout Flow", {
      alpha: sp.B,
      bg: p.pillAmberBg,
      color: p.pillAmberColor,
      border: p.pillAmberBorder,
      fontSize: 10.2,
      minZoom: 1.05,
    });
    this.drawPillLabel(-5.2, -2.6, 1.45, "Billing Flow", {
      alpha: sp.B,
      bg: p.pillAmberBg,
      color: p.pillAmberColor,
      border: p.pillAmberBorder,
      fontSize: 10.2,
      minZoom: 1.05,
    });
    this.drawPillLabel(-7.3, -0.8, 1.4, "Impact alert: Checkout & Billing", {
      alpha: sp.B,
      bg: p.pillAmberBg,
      color: p.pillAmberColor,
      border: p.pillAmberBorder,
      fontSize: 10.2,
      minZoom: 1.45,
    });
    this.drawPillLabel(-10.0, 7.4, 2.05, "plan.md Vault", {
      alpha: sp.B,
      bg: p.pillEmeraldBg,
      color: p.pillEmeraldColor,
      border: p.pillEmeraldBorder,
      fontSize: 10.6,
      minZoom: 0.85,
    });
    this.drawPillLabel(-10.0, 7.4, 0.0, "Shared Decision Context", {
      offsetY: 22,
      alpha: sp.B,
      bg: p.pillLightBg,
      color: p.pillEmeraldColor,
      border: p.pillEmeraldBorder,
      fontSize: 9.8,
      minZoom: 1.45,
    });

    this.drawPillLabel(-0.5, 2, 3.25, "SHARED DAEMON", {
      alpha: sp.C,
      bg: "#047857",
      color: "#ffffff",
      border: "#065f46",
      minZoom: 0.42,
    });
    this.drawPillLabel(-0.5, 2, 0.0, "PHASE 01 · 5 AGENTS · SHARED INDEX", {
      offsetY: 32,
      alpha: sp.C,
      bg: p.pillEmeraldBg,
      color: p.pillEmeraldColor,
      border: p.pillEmeraldBorder,
      fontSize: 10.2,
      minZoom: 0.95,
    });
    this.drawPillLabel(2.8, 6.4, 3.65, "BOUNDED MEMORY POOL", {
      alpha: sp.C,
      bg: p.pillAmberBg,
      color: p.pillAmberColor,
      border: p.pillAmberBorder,
      fontSize: 10.2,
      minZoom: 0.8,
    });
    this.drawPillLabel(5.5, 2, 2.25, "CONTEXT COMPACTION", {
      alpha: sp.C,
      bg: p.pillDarkBg,
      color: p.pillDarkAccent,
      border: "#10b981",
      fontSize: 10.2,
      minZoom: 0.8,
    });

    this.drawPillLabel(21, 5, 4.45, "MAIN DAEMON (CLEAN BASE)", {
      alpha: sp.D,
      bg: p.pillDarkBg,
      color: p.pillDarkAccent,
      border: "#059669",
      fontSize: 11.4,
      minZoom: 0.38,
    });
    this.drawPillLabel(EXEC_HUB.u, EXEC_HUB.v, 2.65, "FLOW #5 · ARCHITECT · PM", {
      alpha: sp.D,
      bg: "#1d4ed8",
      color: "#ffffff",
      border: "#1e3a8a",
      fontSize: 10.4,
      minZoom: 0.38,
    });
    this.drawPillLabel(SPEC_BOARD.u, SPEC_BOARD.v, 3.55, "SPEC / TASKS · PLANNING", {
      alpha: sp.D,
      bg: p.pillBlueBg,
      color: p.pillBlueColor,
      border: p.pillBlueBorder,
      fontSize: 10.4,
      minZoom: 0.38,
    });

    for (let i = 0; i < CLUSTERS.length; i++) {
      const c = CLUSTERS[i];
      this.drawPillLabel(c.daemon.u, c.daemon.v, 2.55, c.daemonName, {
        alpha: sp.D,
        bg: p.pillLightBg,
        color: p.pillLightColor,
        border: "#059669",
        fontSize: 9.8,
        minZoom: 0.56,
      });
      this.drawPillLabel(c.lensPos.u, c.lensPos.v, 2.15, "LAYER LENS · DELTA", {
        alpha: sp.D,
        bg: p.pillEmeraldBg,
        color: p.pillEmeraldColor,
        border: p.pillEmeraldBorder,
        fontSize: 9.4,
        minZoom: 0.68,
      });
      const b = this.buildings[i];
      const topZ = 0.36 + b.completedFloors * 0.76 + 1.9;
      this.drawPillLabel(b.u, b.v, topZ, b.name, {
        alpha: sp.D,
        bg: p.pillDarkBg,
        color: p.pillDarkColor,
        border: "#10b981",
        fontSize: 11.2,
        minZoom: 0.38,
      });
    }
  }

  private executeRenderItem(it: RenderItem, nowSec: number): void {
    const p = this.palette;
    const ctx = this.ctx;
    const a = it.alpha;

    switch (it.kind) {
      case RenderKind.MiniBay:
        this.drawMiniBay(this.miniBays[it.index], a);
        return;
      case RenderKind.TermsGate: {
        const rPulse = 1.85 + (nowSec % 1.4) * 1.1;
        const rAlpha = Math.max(0, 1 - (nowSec % 1.4) / 1.4) * 0.45 * a;
        const c = this.toScreen(-17.5, 2, 0.05);
        ctx.save();
        ctx.beginPath();
        ctx.ellipse(
          c.x,
          c.y,
          rPulse * UNIT * this.camZoom * 1.15,
          rPulse * UNIT * this.camZoom * 0.66,
          0,
          0,
          Math.PI * 2,
        );
        ctx.strokeStyle = `rgba(16, 185, 129, ${rAlpha.toFixed(2)})`;
        ctx.lineWidth = 1.6;
        ctx.stroke();
        ctx.restore();
        this.drawIsoHexPrism(-17.5, 2, 1.55, 0.1, 1.75, a);
        return;
      }
      case RenderKind.SemanticCyl:
        this.drawIsoCylinder(
          -17.5,
          -3.6,
          0.95,
          0,
          1.15,
          p.cylTop,
          p.cylLeft,
          p.cylRight,
          p.cylStroke,
          "#10b981",
          a,
        );
        return;
      case RenderKind.FlowsHub:
        this.drawIsoBox(
          -10.8,
          0.7,
          2.6,
          2.6,
          0.1,
          1.35,
          p.storyTop,
          p.storyLeft,
          p.storyRight,
          p.storyStroke,
          1.0,
          a,
          true,
        );
        this.drawIsoBox(
          -10.3,
          1.1,
          1.6,
          0.65,
          1.45,
          0.16,
          "#10b981",
          "#059669",
          "#047857",
          "#064e3b",
          0.9,
          a,
          false,
        );
        this.drawIsoBox(
          -10.3,
          2.1,
          1.6,
          0.65,
          1.45,
          0.16,
          "#f59e0b",
          "#d97706",
          "#b45309",
          "#78350f",
          0.9,
          a,
          false,
        );
        return;
      case RenderKind.CheckoutBox:
        this.drawIsoBox(
          -10.4,
          -4.3,
          1.8,
          1.8,
          0,
          0.95,
          "#fffbeb",
          "#fde68a",
          "#fef3c7",
          "#d97706",
          1.0,
          a,
          true,
        );
        return;
      case RenderKind.BillingBox:
        this.drawIsoBox(
          -6.1,
          -3.5,
          1.8,
          1.8,
          0,
          0.95,
          "#fffbeb",
          "#fde68a",
          "#fef3c7",
          "#d97706",
          1.0,
          a,
          true,
        );
        return;
      case RenderKind.PlanVault:
        this.drawIsoBox(
          -11.4,
          6.2,
          2.8,
          2.4,
          0,
          0.42,
          "#ecfdf5",
          "#a7f3d0",
          "#d1fae5",
          "#059669",
          1.0,
          a,
          true,
        );
        for (let s = 0; s < 3; s++) {
          this.drawIsoBox(
            -11.1,
            6.5,
            2.2,
            1.8,
            0.58 + s * 0.34 + Math.sin(nowSec * 2 + s) * 0.04,
            0.12,
            "rgba(255,255,255,0.92)",
            "rgba(16,185,129,0.28)",
            "rgba(16,185,129,0.18)",
            "#059669",
            0.9,
            a,
            false,
          );
        }
        return;
      case RenderKind.SharedDaemon: {
        const c = this.toScreen(-0.5, 2, 0.06);
        ctx.save();
        for (let r = 0; r < 2; r++) {
          const prog = (nowSec * 0.65 + r * 0.5) % 1;
          const rad = 1.9 + prog * 2.5;
          ctx.beginPath();
          ctx.ellipse(
            c.x,
            c.y,
            rad * UNIT * this.camZoom * 1.15,
            rad * UNIT * this.camZoom * 0.66,
            0,
            0,
            Math.PI * 2,
          );
          ctx.strokeStyle = `rgba(16, 185, 129, ${((1 - prog) * 0.5 * a).toFixed(2)})`;
          ctx.lineWidth = 1.5;
          ctx.stroke();
        }
        ctx.restore();
        this.drawIsoCylinder(
          -0.5,
          2,
          1.75,
          0.1,
          2.45,
          "#1e293b",
          "#334155",
          "#475569",
          "#0f172a",
          "#10b981",
          a,
        );
        this.drawIsoCylinder(
          -0.5,
          2,
          1.82,
          1.15,
          0.26,
          "#34d399",
          "#059669",
          "#10b981",
          "#064e3b",
          null,
          a,
        );
        return;
      }
      case RenderKind.MemPool: {
        const totalH = 3.2;
        const capZ = 2.65;
        const fillH = clamp(this.liveMemFill * capZ, 0.45, capZ - 0.2);
        this.drawIsoBox(
          2.1,
          5.7,
          1.4,
          1.4,
          0,
          totalH,
          "rgba(255,255,255,0.45)",
          "rgba(226,232,240,0.35)",
          "rgba(241,245,244,0.35)",
          "#64748b",
          0.9,
          a,
          true,
        );
        this.drawIsoBox(
          2.26,
          5.86,
          1.08,
          1.08,
          0.05,
          fillH,
          "#34d399",
          "#059669",
          "#10b981",
          "#047857",
          0.8,
          a,
          false,
        );
        const p0 = this.toScreen(1.85, 5.45, capZ);
        const p1 = this.toScreen(3.75, 5.45, capZ);
        const p2 = this.toScreen(3.75, 7.35, capZ);
        const p3 = this.toScreen(1.85, 7.35, capZ);
        ctx.save();
        ctx.globalAlpha = a;
        ctx.beginPath();
        ctx.moveTo(p0.x, p0.y);
        ctx.lineTo(p1.x, p1.y);
        ctx.lineTo(p2.x, p2.y);
        ctx.lineTo(p3.x, p3.y);
        ctx.closePath();
        ctx.fillStyle = "rgba(217, 119, 6, 0.14)";
        ctx.fill();
        ctx.strokeStyle = "#d97706";
        ctx.lineWidth = 1.6;
        ctx.setLineDash([5, 3]);
        ctx.stroke();
        ctx.restore();
        return;
      }
      case RenderKind.Compactor:
        this.drawIsoBox(
          4.5,
          1.0,
          2.0,
          2.0,
          0.25,
          1.45,
          "rgba(16, 185, 129, 0.35)",
          "rgba(5, 150, 105, 0.45)",
          "rgba(16, 185, 129, 0.25)",
          "#059669",
          1.25,
          a,
          true,
        );
        this.drawIsoBox(
          4.9,
          1.4,
          1.2,
          1.2,
          0.55,
          0.85,
          "#ecfdf5",
          "#10b981",
          "#34d399",
          "#047857",
          0.9,
          a,
          false,
        );
        return;
      case RenderKind.MainDaemon:
        this.drawIsoBox(
          18.5,
          2.5,
          5.0,
          5.0,
          0,
          0.42,
          "#ecfdf5",
          "#d1fae5",
          "#a7f3d0",
          "#059669",
          1.0,
          a,
          true,
        );
        this.drawIsoBox(
          19.2,
          3.2,
          3.6,
          3.6,
          0.42,
          3.1,
          "#1e293b",
          "#0f172a",
          "#334155",
          "#059669",
          1.35,
          a,
          false,
        );
        this.drawIsoBox(
          19.65,
          3.65,
          2.7,
          2.7,
          3.52,
          0.28,
          "#34d399",
          "#059669",
          "#10b981",
          "#ecfdf5",
          0.9,
          a,
          false,
        );
        return;
      case RenderKind.ExecHub: {
        const { u, v } = EXEC_HUB;
        this.drawIsoBox(
          u - 2.0,
          v - 1.8,
          4.0,
          3.6,
          0,
          0.36,
          "#eff6ff",
          "#bfdbfe",
          "#dbeafe",
          "#2563eb",
          1.0,
          a,
          true,
        );
        for (const [idx, du] of [-1.1, 0, 1.1].entries()) {
          const h = 1.35 + (idx === 1 ? 0.35 : 0);
          this.drawIsoBox(
            u + du - 0.38,
            v - 0.5,
            0.76,
            1.0,
            0.36,
            h,
            "#1e293b",
            "#0f172a",
            "#334155",
            "#2563eb",
            0.95,
            a,
            false,
          );
          this.drawIsoBox(
            u + du - 0.26,
            v - 0.38,
            0.52,
            0.76,
            0.36 + h,
            0.2,
            "#60a5fa",
            "#2563eb",
            "#3b82f6",
            "#1d4ed8",
            0.7,
            a,
            false,
          );
        }
        return;
      }
      case RenderKind.SpecBoard: {
        const { u, v } = SPEC_BOARD;
        this.drawIsoBox(
          u - 2.1,
          v - 1.6,
          4.2,
          3.2,
          0,
          0.36,
          p.storyTop,
          p.storyLeft,
          p.storyRight,
          "#1e3a8a",
          1.0,
          a,
          true,
        );
        this.drawIsoBox(
          u - 1.8,
          v - 0.45,
          3.6,
          0.7,
          0.36,
          2.75,
          "#2563eb",
          "#1d4ed8",
          "#3b82f6",
          "#0f172a",
          1.0,
          a,
          false,
        );
        for (let col = 0; col < 3; col++) {
          const count = this.specCols[col];
          for (let row = 0; row < count; row++) {
            this.drawIsoBox(
              u - 1.45 + col * 1.1,
              v + 0.26,
              0.85,
              0.14,
              0.6 + row * 0.38,
              0.28,
              "#ffffff",
              "#eff6ff",
              "#dbeafe",
              "#1e40af",
              0.65,
              a,
              false,
            );
          }
        }
        return;
      }
      case RenderKind.ClusterDaemon: {
        const c = CLUSTERS[it.index];
        this.drawIsoCylinder(
          c.daemon.u,
          c.daemon.v,
          1.55,
          0.08,
          1.85,
          p.clusterTop,
          p.clusterLeft,
          p.clusterRight,
          p.clusterStroke,
          "#059669",
          a,
        );
        this.drawIsoCylinder(
          c.daemon.u,
          c.daemon.v,
          1.62,
          0.85,
          0.2,
          "#10b981",
          "#059669",
          "#10b981",
          "#064e3b",
          null,
          a,
        );
        return;
      }
      case RenderKind.ClusterLens: {
        const c = CLUSTERS[it.index];
        const floatZ = Math.sin(nowSec * 2.3 + c.id) * 0.08;
        this.drawLayerLensPlate(c.lensPos.u, c.lensPos.v, 2.25, 1.45, a, floatZ);
        return;
      }
      case RenderKind.Building:
        this.drawBuilding(this.buildings[it.index], nowSec, a);
        return;
      case RenderKind.Robot:
        this.drawIsoRobot(this.robots[it.index], a, nowSec);
        return;
    }
  }
}
