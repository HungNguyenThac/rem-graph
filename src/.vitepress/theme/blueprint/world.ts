export type SceneId = "terms" | "flows" | "layer-lens" | "overview";

export type LabelTone = "tag" | "emerald" | "emerald-tag" | "blue" | "amber" | "dark";

export interface Point2D {
  x: number;
  y: number;
}

export interface WorldPoint {
  u: number;
  v: number;
  z?: number;
}

export interface StationMeta {
  id: SceneId;
  index: 1 | 2 | 3 | 4;
  label: string;
  u: number;
  v: number;
  center: Point2D;
}

export interface IsoBoxPolygons {
  shadow?: string;
  left: string;
  right: string;
  top: string;
}

export interface IsoHexPrismPolygons {
  shadow: string;
  sides: string[];
  top: string;
  innerTop: string;
  rings: Array<{ cx: number; cy: number; rx: number; ry: number; opacity: number }>;
}

export interface BlueprintLabelSpec {
  id: string;
  text: string;
  pos: Point2D;
  width: number;
  height: number;
  tone: LabelTone;
  font?: "sans" | "mono";
  fontSize?: number;
  rx?: number;
  strokeWidth?: number;
  textY?: number;
  branch?: "a" | "b" | "shared";
}

export interface ShotSpec {
  id: SceneId;
  sheet: string;
  viewBox: string;
  spotlight: Record<SceneId, number>;
  agentAt: WorldPoint;
}

export interface Rect2D {
  x: number;
  y: number;
  width: number;
  height: number;
}

export const COS30 = Math.cos(Math.PI / 6);
export const SIN30 = 0.5;
export const UNIT = 24;

/**
 * Single 30-degree isometric projection shared across T5 (static 4 scenes),
 * T6 (Layer-Lens branch comparison), and T7 (camera director pan/zoom).
 */
export function worldToIso(u: number, v: number, z = 0): Point2D {
  return {
    x: round((u - v) * COS30 * UNIT),
    y: round((u + v) * SIN30 * UNIT - z * UNIT),
  };
}

function round(n: number): number {
  return Math.round(n * 100) / 100;
}

export function pts(points: Point2D[]): string {
  return points.map((p) => `${p.x},${p.y}`).join(" ");
}

export function isoQuad(u0: number, v0: number, du: number, dv: number, z = 0): string {
  return pts([
    worldToIso(u0, v0, z),
    worldToIso(u0 + du, v0, z),
    worldToIso(u0 + du, v0 + dv, z),
    worldToIso(u0, v0 + dv, z),
  ]);
}

export function isoBox(
  u: number,
  v: number,
  du: number,
  dv: number,
  h: number,
  z0 = 0,
  withShadow = false,
): IsoBoxPolygons {
  const b0 = worldToIso(u, v, z0);
  const b1 = worldToIso(u + du, v, z0);
  const b2 = worldToIso(u + du, v + dv, z0);
  const b3 = worldToIso(u, v + dv, z0);
  const t0 = worldToIso(u, v, z0 + h);
  const t1 = worldToIso(u + du, v, z0 + h);
  const t2 = worldToIso(u + du, v + dv, z0 + h);
  const t3 = worldToIso(u, v + dv, z0 + h);

  const box: IsoBoxPolygons = {
    left: pts([b3, b2, t2, t3]),
    right: pts([b1, b2, t2, t1]),
    top: pts([t0, t1, t2, t3]),
  };

  if (withShadow) {
    const s0 = worldToIso(u + 0.14, v + 0.14, 0);
    const s1 = worldToIso(u + du + 0.14, v + 0.14, 0);
    const s2 = worldToIso(u + du + 0.14, v + dv + 0.14, 0);
    const s3 = worldToIso(u + 0.14, v + dv + 0.14, 0);
    box.shadow = pts([s0, s1, s2, s3]);
  }
  return box;
}

export function isoHexPrism(
  u: number,
  v: number,
  radius: number,
  h: number,
  z0 = 0,
): IsoHexPrismPolygons {
  const basePts: Point2D[] = [];
  const topPts: Point2D[] = [];
  const innerTopPts: Point2D[] = [];
  const shadowPts: Point2D[] = [];
  for (let i = 0; i < 6; i++) {
    const a = (i * Math.PI) / 3 + Math.PI / 6;
    const du = Math.cos(a) * radius;
    const dv = Math.sin(a) * radius;
    basePts.push(worldToIso(u + du, v + dv, z0));
    topPts.push(worldToIso(u + du, v + dv, z0 + h));
    innerTopPts.push(worldToIso(u + du * 0.56, v + dv * 0.56, z0 + h + 0.04));
    shadowPts.push(worldToIso(u + du + 0.16, v + dv + 0.16, 0));
  }
  // Visible front-facing sides in isometric view (indices 5->0, 0->1, 1->2, 2->3)
  const sideIndices: Array<[number, number]> = [
    [5, 0],
    [0, 1],
    [1, 2],
    [2, 3],
  ];
  const sides = sideIndices.map(([a, b]) => pts([basePts[a], basePts[b], topPts[b], topPts[a]]));
  const c = worldToIso(u, v, z0 + 0.02);
  return {
    shadow: pts(shadowPts),
    sides,
    top: pts(topPts),
    innerTop: pts(innerTopPts),
    rings: [
      {
        cx: c.x,
        cy: c.y,
        rx: round(radius * UNIT * 1.45),
        ry: round(radius * UNIT * 0.84),
        opacity: 0.2,
      },
      {
        cx: c.x,
        cy: c.y,
        rx: round(radius * UNIT * 1.12),
        ry: round(radius * UNIT * 0.65),
        opacity: 0.4,
      },
    ],
  };
}

export function isoPolyline(points: WorldPoint[]): string {
  return pts(points.map((p) => worldToIso(p.u, p.v, p.z ?? 0)));
}

export function parseViewBox(viewBox: string): Rect2D {
  const [x, y, width, height] = viewBox.split(" ").map(Number);
  return { x, y, width, height };
}

export function labelBounds(label: BlueprintLabelSpec): Rect2D {
  return {
    x: round(label.pos.x - label.width / 2),
    y: round(label.pos.y - label.height / 2),
    width: label.width,
    height: label.height,
  };
}

/**
 * Four fixed stations on one square in (u, v) space (side = 24 units)
 * that projects to an exact 30-degree isometric diamond:
 *   - Station 1 (Terms):      Left   (-12, +12)
 *   - Station 2 (Flows):      Top    (-12, -12)
 *   - Station 3 (Layer-Lens): Right  (+12, -12)
 *   - Station 4 (CLI / MCP):  Bottom (+12, +12)
 */
const STATION_RADIUS = 12;

export const STATIONS: readonly StationMeta[] = [
  {
    id: "terms",
    index: 1,
    label: "Terms",
    u: -STATION_RADIUS,
    v: STATION_RADIUS,
    center: worldToIso(-STATION_RADIUS, STATION_RADIUS, 0),
  },
  {
    id: "flows",
    index: 2,
    label: "Flows",
    u: -STATION_RADIUS,
    v: -STATION_RADIUS,
    center: worldToIso(-STATION_RADIUS, -STATION_RADIUS, 0),
  },
  {
    id: "layer-lens",
    index: 3,
    label: "Layer-Lens",
    u: STATION_RADIUS,
    v: -STATION_RADIUS,
    center: worldToIso(STATION_RADIUS, -STATION_RADIUS, 0),
  },
  {
    id: "overview",
    index: 4,
    label: "CLI / MCP",
    u: STATION_RADIUS,
    v: STATION_RADIUS,
    center: worldToIso(STATION_RADIUS, STATION_RADIUS, 0),
  },
] as const;

/**
 * Diamond perimeter tracks connecting the four fixed stations strictly along
 * isometric u and v grid lines (map routes, not function-call edges).
 */
export const DIAMOND_TRACKS: ReadonlyArray<{ id: string; points: string }> = [
  {
    id: "terms-to-flows",
    points: isoPolyline([
      { u: -12, v: 7.4, z: 0.04 },
      { u: -12, v: -7.4, z: 0.04 },
    ]),
  },
  {
    id: "flows-to-lens",
    points: isoPolyline([
      { u: -7.4, v: -12, z: 0.04 },
      { u: 7.4, v: -12, z: 0.04 },
    ]),
  },
  {
    id: "lens-to-overview",
    points: isoPolyline([
      { u: 12, v: -7.4, z: 0.04 },
      { u: 12, v: 7.4, z: 0.04 },
    ]),
  },
  {
    id: "overview-to-terms",
    points: isoPolyline([
      { u: 7.4, v: 12, z: 0.04 },
      { u: -7.4, v: 12, z: 0.04 },
    ]),
  },
];

export const DIAMOND_OUTLINE = pts([
  STATIONS[0].center,
  STATIONS[1].center,
  STATIONS[2].center,
  STATIONS[3].center,
]);

/**
 * Architectural drafting paper grid covering the full 4-station world
 * including every cropped shot margin.
 */
export function buildDraftingGrid(): { minor: string; major: string } {
  const minorSegs: string[] = [];
  const majorSegs: string[] = [];
  const min = -36;
  const max = 36;
  const stepMinor = 2;
  const stepMajor = 8;

  for (let u = min; u <= max; u += stepMinor) {
    const a = worldToIso(u, min, 0);
    const b = worldToIso(u, max, 0);
    const seg = `M${a.x} ${a.y}L${b.x} ${b.y}`;
    if (u % stepMajor === 0) {
      majorSegs.push(seg);
    } else {
      minorSegs.push(seg);
    }
  }
  for (let v = min; v <= max; v += stepMinor) {
    const a = worldToIso(min, v, 0);
    const b = worldToIso(max, v, 0);
    const seg = `M${a.x} ${a.y}L${b.x} ${b.y}`;
    if (v % stepMajor === 0) {
      majorSegs.push(seg);
    } else {
      minorSegs.push(seg);
    }
  }

  return {
    minor: minorSegs.join(""),
    major: majorSegs.join(""),
  };
}

export const DRAFTING_GRID = buildDraftingGrid();

/**
 * Compact isometric agent robot geometry at any world (u, v) position.
 */
export function buildAgentRobot(u: number, v: number, z = 0) {
  return {
    base: isoBox(u - 0.55, v - 0.55, 1.1, 1.1, 0.24, z, true),
    chassis: isoBox(u - 0.62, v - 0.62, 1.24, 1.24, 0.72, z + 0.24),
    visor: isoBox(u - 0.42, v - 0.42, 0.84, 0.84, 0.34, z + 0.96),
    beacon: isoBox(u - 0.44, v - 0.44, 0.88, 0.88, 0.54, z + 1.3),
  };
}

/**
 * Station 1 (Terms) geometry centered around (-12, +12).
 * Query term "plain terminal output" -> Terms Gate -> strip_ansi (_compat.py:485)
 */
export const TERMS_STATION = (() => {
  const su = -STATION_RADIUS;
  const sv = STATION_RADIUS;
  return {
    pad: isoQuad(su - 4.8, sv - 3.6, 9.6, 7.2, 0),
    targetPad: isoQuad(su + 1.9, sv - 3.0, 2.7, 2.7, 0.02),
    gate: isoHexPrism(su, sv, 1.35, 1.45, 0),
    targetPlinth: isoBox(su + 2.25, sv - 2.65, 2.0, 2.0, 0.34, 0, true),
    targetBody: isoBox(su + 2.45, sv - 2.45, 1.6, 1.6, 1.25, 0.34),
    targetCap: isoBox(su + 2.62, sv - 2.28, 1.26, 1.26, 0.28, 1.59),
    packetIn: isoBox(su - 2.25, sv + 1.15, 0.45, 0.45, 0.42, 0.45),
    packetOut: isoBox(su + 1.35, sv - 1.15, 0.45, 0.45, 0.42, 0.45),
    arrowIn: isoPolyline([
      { u: su - 3.1, v: sv + 2.1, z: 0.55 },
      { u: su - 1.35, v: sv + 0.75, z: 0.55 },
    ]),
    arrowOut: isoPolyline([
      { u: su + 1.1, v: sv - 0.8, z: 0.55 },
      { u: su + 2.35, v: sv - 1.5, z: 0.55 },
    ]),
    labels: [
      {
        id: "terms-query",
        text: "“plain terminal output”",
        pos: worldToIso(su - 4.0, sv + 2.5, 2.75),
        width: 164,
        height: 22,
        tone: "emerald-tag",
        font: "sans",
        fontSize: 10.5,
      },
      {
        id: "terms-gate",
        text: "TERMS GATE",
        pos: worldToIso(su, sv, 2.55),
        width: 92,
        height: 21,
        tone: "emerald",
        fontSize: 9.5,
      },
      {
        id: "terms-gate-sub",
        text: "terms.json · A + B",
        pos: worldToIso(su - 0.7, sv + 3.1, 0.05),
        width: 128,
        height: 20,
        tone: "emerald-tag",
        fontSize: 9.2,
      },
      {
        id: "terms-target",
        text: "strip_ansi",
        pos: worldToIso(su + 3.25, sv - 1.65, 2.65),
        width: 96,
        height: 23,
        tone: "dark",
        fontSize: 11.5,
      },
      {
        id: "terms-target-file",
        text: "src/click/_compat.py:485",
        pos: worldToIso(su + 3.7, sv + 0.2, 0.05),
        width: 164,
        height: 20,
        tone: "tag",
        fontSize: 9.2,
      },
    ] satisfies readonly BlueprintLabelSpec[],
  };
})();

/**
 * Station 2 (Flows) geometry centered around (-12, -12).
 * Flow `plain-output`: step 1 [entry] unstyle -> step 2 [logic] strip_ansi.
 * Worktree A has `Observed calls (index): 1 -> 2`; Worktree B lacks direct edge.
 */
export const FLOWS_STATION = (() => {
  const su = -STATION_RADIUS;
  const sv = -STATION_RADIUS;
  return {
    pad: isoQuad(su - 4.8, sv - 3.6, 9.6, 7.2, 0),
    step1Pad: isoQuad(su - 3.8, sv + 0.2, 2.7, 2.6, 0.02),
    step2Pad: isoQuad(su + 1.2, sv - 2.8, 2.7, 2.6, 0.02),
    step1Base: isoBox(su - 3.4, sv + 0.6, 1.85, 1.85, 0.32, 0, true),
    step1Body: isoBox(su - 3.2, sv + 0.8, 1.45, 1.45, 1.05, 0.32),
    step2Base: isoBox(su + 1.6, sv - 2.4, 1.85, 1.85, 0.32, 0, true),
    step2Body: isoBox(su + 1.8, sv - 2.2, 1.45, 1.45, 1.2, 0.32),
    step2Cap: isoBox(su + 1.98, sv - 2.02, 1.08, 1.08, 0.26, 1.52),
    // Worktree A: solid emerald observed-call bridge 1 -> 2
    bridgeDeckA: isoBox(su - 1.3, sv - 0.85, 2.75, 0.9, 0.22, 0.45),
    edgeA: isoPolyline([
      { u: su - 1.5, v: sv + 0.9, z: 0.72 },
      { u: su + 1.4, v: sv - 1.2, z: 0.72 },
    ]),
    // Worktree B: parallel lane showing absent direct edge (amber gap)
    edgeBLeft: isoPolyline([
      { u: su - 1.2, v: sv + 1.8, z: 0.45 },
      { u: su - 0.1, v: sv + 0.95, z: 0.45 },
    ]),
    edgeBRight: isoPolyline([
      { u: su + 0.9, v: sv + 0.2, z: 0.45 },
      { u: su + 1.9, v: sv - 0.55, z: 0.45 },
    ]),
    gapMarkerB: worldToIso(su + 0.4, sv + 0.58, 0.55),
    labels: [
      {
        id: "flows-title",
        text: "FLOW · plain-output",
        pos: worldToIso(su - 1.2, sv - 4.1, 2.3),
        width: 132,
        height: 21,
        tone: "tag",
        fontSize: 9.4,
      },
      {
        id: "flows-step1",
        text: "1. [entry] unstyle:591",
        pos: worldToIso(su - 3.3, sv + 0.8, 2.9),
        width: 148,
        height: 21,
        tone: "blue",
        fontSize: 9.5,
      },
      {
        id: "flows-step2",
        text: "2. [logic] strip_ansi:485",
        pos: worldToIso(su + 2.8, sv - 2.3, 3.35),
        width: 152,
        height: 22,
        tone: "dark",
        fontSize: 9.5,
      },
      {
        id: "flows-observed-a",
        text: "A · Observed: 1 → 2",
        pos: worldToIso(su - 0.5, sv - 0.1, 1.35),
        width: 140,
        height: 20,
        tone: "emerald",
        fontSize: 9.2,
        branch: "a",
      },
      {
        id: "flows-missing-b",
        text: "B · no direct 1 → 2 edge",
        pos: worldToIso(su + 0.8, sv + 2.7, 0.05),
        width: 152,
        height: 20,
        tone: "amber",
        fontSize: 9.2,
        branch: "b",
      },
    ] satisfies readonly BlueprintLabelSpec[],
  };
})();

/**
 * Station 3 (Layer-Lens) geometry centered around (+12, -12).
 * Unchanged target: strip_ansi (_compat.py:485, 10 affected symbols).
 * Direct caller in src/click/termui.py:
 *   - Branch A (main): unstyle:591 (base blue slab)
 *   - Branch B (fixture/plain-output): plain_terminal_text:603 (elevated emerald glass lens)
 */
export const LAYER_LENS_STATION = (() => {
  const su = STATION_RADIUS;
  const sv = -STATION_RADIUS;
  const callerU = su - 2.8;
  const callerV = sv + 0.4;
  const lensZ = 2.05;
  const dropCorners: Array<[number, number]> = [
    [callerU - 0.35, callerV - 0.35],
    [callerU + 2.25, callerV - 0.35],
    [callerU + 2.25, callerV + 2.15],
    [callerU - 0.35, callerV + 2.15],
  ];

  return {
    pad: isoQuad(su - 4.8, sv - 3.6, 9.6, 7.2, 0),
    callerPadA: isoQuad(callerU - 0.35, callerV - 0.35, 2.6, 2.5, 0.02),
    targetPad: isoQuad(su + 1.7, sv - 2.7, 2.7, 2.7, 0.02),
    // Shared unchanged target
    targetPlinth: isoBox(su + 2.05, sv - 2.35, 2.0, 2.0, 0.34, 0, true),
    targetBody: isoBox(su + 2.25, sv - 2.15, 1.6, 1.6, 1.35, 0.34),
    targetCap: isoBox(su + 2.42, sv - 1.98, 1.26, 1.26, 0.26, 1.69),
    // Branch A base caller (main: unstyle:591)
    callerA: isoBox(callerU + 0.25, callerV + 0.25, 1.45, 1.45, 0.82, 0, true),
    edgeA: isoPolyline([
      { u: callerU + 1.7, v: callerV + 0.85, z: 0.45 },
      { u: su + 2.0, v: sv - 1.25, z: 0.45 },
    ]),
    // Branch B elevated Layer-Lens glass overlay (fixture/plain-output: plain_terminal_text:603)
    lensShadow: isoQuad(callerU - 0.25, callerV - 0.25, 2.5, 2.4, 0.04),
    lensGlass: isoQuad(callerU - 0.35, callerV - 0.35, 2.6, 2.5, lensZ),
    lensSheen: {
      a: worldToIso(callerU + 0.3, callerV - 0.2, lensZ + 0.02),
      b: worldToIso(callerU + 1.5, callerV + 2.0, lensZ + 0.02),
    },
    dropRays: dropCorners.map(([cu, cv]) => ({
      top: worldToIso(cu, cv, lensZ),
      bottom: worldToIso(cu, cv, 0.05),
    })),
    callerB: isoBox(callerU + 0.25, callerV + 0.25, 1.45, 1.45, 0.82, lensZ + 0.05),
    edgeB: isoPolyline([
      { u: callerU + 1.7, v: callerV + 0.85, z: lensZ + 0.45 },
      { u: su + 0.6, v: sv - 0.4, z: lensZ + 0.25 },
      { u: su + 2.15, v: sv - 1.35, z: 1.45 },
    ]),
    packetB: isoBox(su + 0.35, sv - 0.6, 0.45, 0.45, 0.42, lensZ + 0.05),
    labels: [
      {
        id: "lens-branch-b",
        text: "B · Layer-Lens: plain_terminal_text:603",
        pos: worldToIso(callerU + 0.85, callerV + 0.8, lensZ + 2.05),
        width: 232,
        height: 21,
        tone: "emerald",
        fontSize: 9.4,
        branch: "b",
      },
      {
        id: "lens-branch-a",
        text: "A · main: unstyle:591",
        pos: worldToIso(callerU + 0.45, callerV + 3.0, 0.05),
        width: 152,
        height: 20,
        tone: "blue",
        fontSize: 9.4,
        branch: "a",
      },
      {
        id: "lens-target-tag",
        text: "SAME TARGET · A + B",
        pos: worldToIso(su + 3.05, sv - 1.35, 2.85),
        width: 132,
        height: 21,
        tone: "dark",
        fontSize: 9.2,
        branch: "shared",
      },
      {
        id: "lens-target-file",
        text: "strip_ansi (_compat.py:485)",
        pos: worldToIso(su + 3.35, sv + 0.55, 0.05),
        width: 172,
        height: 20,
        tone: "tag",
        fontSize: 9.2,
        branch: "shared",
      },
    ] satisfies readonly BlueprintLabelSpec[],
  };
})();

/**
 * Station 4 (CLI / MCP) geometry centered around (+12, +12).
 * Two same-origin exits for the query: CLI terminal and MCP tool (`rem_graph_flow`).
 */
export const CLI_MCP_STATION = (() => {
  const su = STATION_RADIUS;
  const sv = STATION_RADIUS;
  const exitPillY = round(STATIONS[3].center.y + 114);
  return {
    pad: isoQuad(su - 4.8, sv - 3.6, 9.6, 7.2, 0),
    cliPad: isoQuad(su - 3.7, sv - 1.4, 2.8, 2.8, 0.02),
    mcpPad: isoQuad(su + 0.9, sv - 1.4, 2.8, 2.8, 0.02),
    cliBase: isoBox(su - 3.3, sv - 1.0, 2.0, 2.0, 0.32, 0, true),
    cliBody: isoBox(su - 3.05, sv - 0.75, 1.5, 1.5, 1.1, 0.32),
    mcpBase: isoBox(su + 1.3, sv - 1.0, 2.0, 2.0, 0.32, 0, true),
    mcpBody: isoBox(su + 1.55, sv - 0.75, 1.5, 1.5, 1.1, 0.32),
    mcpCap: isoBox(su + 1.75, sv - 0.55, 1.1, 1.1, 0.25, 1.42),
    cliEdge: isoPolyline([
      { u: su - 0.4, v: sv + 1.8, z: 0.45 },
      { u: su - 1.85, v: sv + 0.75, z: 0.45 },
    ]),
    mcpEdge: isoPolyline([
      { u: su + 0.4, v: sv + 1.8, z: 0.45 },
      { u: su + 1.85, v: sv + 0.75, z: 0.45 },
    ]),
    overviewLabels: [
      ...STATIONS.map((st): BlueprintLabelSpec => ({
        id: `overview-station-${st.id}`,
        text: `${st.index} · ${st.label}`,
        pos: { x: st.center.x, y: round(st.center.y - 108) },
        width: 188,
        height: 40,
        tone: st.id === "overview" ? "dark" : "tag",
        fontSize: 20,
        rx: 8,
        strokeWidth: 1.8,
        textY: 6,
      })),
      {
        id: "overview-cli-exit",
        text: "CLI: flows show plain-output -p B",
        pos: { x: -230, y: exitPillY },
        width: 328,
        height: 34,
        tone: "emerald-tag",
        fontSize: 16,
        rx: 7,
        strokeWidth: 1.5,
        textY: 5,
      },
      {
        id: "overview-mcp-exit",
        text: "MCP: rem_graph_flow (plain-output)",
        pos: { x: 230, y: exitPillY },
        width: 312,
        height: 34,
        tone: "blue",
        fontSize: 16,
        rx: 7,
        strokeWidth: 1.5,
        textY: 5,
      },
    ] satisfies readonly BlueprintLabelSpec[],
  };
})();

export const STATION_LABELS: Record<SceneId, readonly BlueprintLabelSpec[]> = {
  terms: TERMS_STATION.labels,
  flows: FLOWS_STATION.labels,
  "layer-lens": LAYER_LENS_STATION.labels,
  overview: CLI_MCP_STATION.overviewLabels,
};

/**
 * Four fixed camera shots (`viewBox` crops) over the single unified 4-station
 * isometric world. T5 renders each shot statically; T7 animates directly between
 * these viewBoxes and spotlight weights without redrawing the world.
 */
export const SHOTS: Record<SceneId, ShotSpec> = {
  terms: {
    id: "terms",
    sheet: "01 / 04 · TERMS",
    viewBox: `${round(STATIONS[0].center.x - 245)} ${round(STATIONS[0].center.y - 165)} 490 315`,
    spotlight: { terms: 1, flows: 0.28, "layer-lens": 0.24, overview: 0.24 },
    agentAt: { u: -STATION_RADIUS - 3.4, v: STATION_RADIUS + 2.2, z: 0 },
  },
  flows: {
    id: "flows",
    sheet: "02 / 04 · FLOWS",
    viewBox: `${round(STATIONS[1].center.x - 270)} ${round(STATIONS[1].center.y - 180)} 540 345`,
    spotlight: { terms: 0.32, flows: 1, "layer-lens": 0.32, overview: 0.24 },
    agentAt: { u: -STATION_RADIUS - 4.9, v: -STATION_RADIUS + 3.3, z: 0 },
  },
  "layer-lens": {
    id: "layer-lens",
    sheet: "03 / 04 · LAYER-LENS",
    viewBox: `${round(STATIONS[2].center.x - 255)} ${round(STATIONS[2].center.y - 186)} 510 336`,
    spotlight: { terms: 0.24, flows: 0.32, "layer-lens": 1, overview: 0.32 },
    agentAt: { u: STATION_RADIUS - 4.4, v: -STATION_RADIUS + 2.1, z: 0 },
  },
  overview: {
    id: "overview",
    sheet: "04 / 04 · CLI / MCP",
    viewBox: "-700 -440 1400 900",
    spotlight: { terms: 0.85, flows: 0.85, "layer-lens": 0.85, overview: 1 },
    agentAt: { u: STATION_RADIUS, v: STATION_RADIUS + 2.25, z: 0 },
  },
};
