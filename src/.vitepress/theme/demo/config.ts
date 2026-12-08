import type { ClusterConfig, PacketState, RobotState, ThemePalette } from "./types.ts";

export const LIGHT_PALETTE: ThemePalette = {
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

export const DARK_PALETTE: ThemePalette = {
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

export const PACKET_PALETTES = {
  emerald: { top: "#34d399", left: "#059669", right: "#10b981", stroke: "#064e3b" },
  emeraldSoft: { top: "#a7f3d0", left: "#10b981", right: "#34d399", stroke: "#059669" },
  amber: { top: "#fcd34d", left: "#d97706", right: "#f59e0b", stroke: "#78350f" },
  blue: { top: "#60a5fa", left: "#1d4ed8", right: "#2563eb", stroke: "#1e3a8a" },
  blueSoft: { top: "#93c5fd", left: "#3b82f6", right: "#60a5fa", stroke: "#1d4ed8" },
  specTile: { top: "#ffffff", left: "#2563eb", right: "#3b82f6", stroke: "#1e3a8a" },
} as const;

export const CLUSTERS: readonly ClusterConfig[] = [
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

export const PHASE_BAYS = [
  { id: "AG-02", u: -3.4, v: -3.6 },
  { id: "AG-03", u: 0.4, v: -4.6 },
  { id: "AG-04", u: 3.8, v: -3.0 },
  { id: "AG-05", u: -3.6, v: 7.2 },
] as const;

export const EXEC_HUB = { u: 21.5, v: -9.5 };
export const SPEC_BOARD = { u: 29.0, v: -11.2 };
export const BUILDING_SLOTS = [
  { du: -1.3, dv: -1.3 },
  { du: 0.15, dv: -1.3 },
  { du: -1.3, dv: 0.15 },
  { du: 0.15, dv: 0.15 },
] as const;
export const MINI_BAY_SLOTS = [
  [-0.52, -0.52],
  [0.05, -0.52],
  [-0.52, 0.05],
  [0.05, 0.05],
] as const;

export const LOGICAL_W = 1280;
export const LOGICAL_H = 720;
export const VIEW_CX = 640;
export const VIEW_CY = 374;
export const COS30 = Math.cos(Math.PI / 6);
export const SIN30 = 0.5;
export const UNIT = 22.0;

export function worldToIso(u: number, v: number, z = 0) {
  return {
    x: (u - v) * COS30 * UNIT,
    y: (u + v) * SIN30 * UNIT - z * UNIT,
  };
}

export function easeInOutCubic(t: number): number {
  return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
}

export function easeOutExpo(t: number): number {
  return t === 1 ? 1 : 1 - Math.pow(2, -10 * t);
}

export function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

export function clamp(val: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, val));
}

export function makePacket(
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

export function createRobots(): RobotState[] {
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

export function createPackets(): PacketState[] {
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
