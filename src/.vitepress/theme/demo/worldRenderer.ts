import {
  CLUSTERS,
  EXEC_HUB,
  PACKET_PALETTES,
  PHASE_BAYS,
  SPEC_BOARD,
  clamp,
  lerp,
} from "./config.ts";
import type { IsoPrimitives } from "./primitives.ts";
import { executeRenderItem } from "./renderItems.ts";
import { RenderKind } from "./types.ts";
import type { DemoDrawState } from "./types.ts";

export function drawWorld(
  prims: IsoPrimitives,
  state: DemoDrawState,
  nowSec: number,
  phaseScale: number,
): void {
  const p = state.palette;
  const sp = state.spotOpacity;
  const dashFast = -nowSec * 36;
  const dashMed = -nowSec * 24;

  prims.drawDraftingGrid();

  // Floor pads
  prims.drawZonePad(-27.2, -5.8, 13.0, 10.6, p.padEmeraldFill, p.padEmeraldStroke, true, sp.A);
  prims.drawZonePad(-13.2, -5.6, 10.2, 15.2, p.padNeutralFill, p.padNeutralStroke, true, sp.B);
  prims.drawZonePad(-5.6, -6.4, 13.6, 15.8, p.padEmeraldFill, p.padEmeraldStroke, true, sp.C);
  prims.drawZonePad(6.8, -15.5, 35.2, 41.2, p.padNeutralFill, p.padEmeraldStroke, true, sp.D);
  prims.drawZonePad(18.5, -14.2, 14.2, 7.6, p.padBlueFill, p.padBlueStroke, true, sp.D);

  // Rails
  prims.drawIsoRail(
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
  prims.drawIsoRail(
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
  prims.drawIsoRail(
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

  prims.drawIsoBox(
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
  prims.drawIsoRail(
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
  prims.drawIsoRail(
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
  prims.drawIsoRail(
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
  prims.drawIsoRail(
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
    prims.drawIsoRail(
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

  prims.drawIsoRail(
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
    prims.drawIsoRail(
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
    prims.drawIsoRail(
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
    prims.drawIsoRail(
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

  prims.drawIsoRail(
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
  prims.drawIsoRail(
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
  state.renderCount = 0;
  for (let i = 0; i < state.miniBays.length; i++) {
    const bay = state.miniBays[i];
    const alpha =
      bay.zone === "A"
        ? sp.A
        : sp.C * (0.3 + 0.7 * clamp(phaseScale * 4 - bay.phaseIdx * 0.6, 0, 1));
    state.enqueue(bay.u + bay.v, RenderKind.MiniBay, i, alpha);
  }
  state.enqueue(-15.5, RenderKind.TermsGate, 0, sp.A);
  state.enqueue(-21.1, RenderKind.SemanticCyl, 0, sp.A);
  state.enqueue(-7.5, RenderKind.FlowsHub, 0, sp.B);
  state.enqueue(-12.9, RenderKind.CheckoutBox, 0, sp.B);
  state.enqueue(-7.8, RenderKind.BillingBox, 0, sp.B);
  state.enqueue(-2.6, RenderKind.PlanVault, 0, sp.B);
  state.enqueue(1.5, RenderKind.SharedDaemon, 0, sp.C);
  state.enqueue(9.2, RenderKind.MemPool, 0, sp.C);
  state.enqueue(7.5, RenderKind.Compactor, 0, sp.C);
  state.enqueue(26.0, RenderKind.MainDaemon, 0, sp.D);
  state.enqueue(EXEC_HUB.u + EXEC_HUB.v, RenderKind.ExecHub, 0, sp.D);
  state.enqueue(SPEC_BOARD.u + SPEC_BOARD.v, RenderKind.SpecBoard, 0, sp.D);
  for (let i = 0; i < CLUSTERS.length; i++) {
    const c = CLUSTERS[i];
    state.enqueue(c.daemon.u + c.daemon.v, RenderKind.ClusterDaemon, i, sp.D);
    state.enqueue(c.lensPos.u + c.lensPos.v, RenderKind.ClusterLens, i, sp.D);
    state.enqueue(state.buildings[i].u + state.buildings[i].v, RenderKind.Building, i, sp.D);
  }
  for (let i = 0; i < state.robots.length; i++) {
    const r = state.robots[i];
    const alpha = sp[r.zone] * r.activation;
    if (alpha > 0.05) {
      state.enqueue(r.u + r.v + 0.18, RenderKind.Robot, i, alpha);
    }
  }

  // Insertion sort on near-sorted active prefix (O(n) in steady state, zero slice allocations)
  for (let i = 1; i < state.renderCount; i++) {
    const item = state.renderPool[i];
    const d = item.depth;
    let j = i - 1;
    while (j >= 0 && state.renderPool[j].depth > d) {
      state.renderPool[j + 1] = state.renderPool[j];
      j--;
    }
    state.renderPool[j + 1] = item;
  }

  for (let i = 0; i < state.renderCount; i++) {
    const it = state.renderPool[i];
    executeRenderItem(prims, state, it, nowSec);
  }

  // Packets
  for (let i = 0; i < state.packets.length; i++) {
    const pk = state.packets[i];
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
      prims.drawIsoBox(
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
      prims.drawIsoBox(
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
  prims.drawPillLabel(-25.5, 1.2, 2.0, "AGENT AG-01 · TASK BAY", {
    alpha: sp.A,
    bg: p.pillDarkBg,
    color: p.pillDarkColor,
    border: "#059669",
    minZoom: 0.85,
  });
  prims.drawPillLabel(-17.5, 2, 2.75, "TERMS GATE", {
    alpha: sp.A,
    bg: "#047857",
    color: "#ffffff",
    border: "#065f46",
    minZoom: 0.42,
  });
  prims.drawPillLabel(-21.6, 2.8, 0.75, "Direct term hit", {
    alpha: sp.A,
    bg: p.pillEmeraldBg,
    color: p.pillEmeraldColor,
    border: p.pillEmeraldBorder,
    fontSize: 10.2,
    minZoom: 1.35,
  });
  prims.drawPillLabel(-17.5, -3.6, 1.65, "Semantic Fallback", {
    alpha: sp.A,
    bg: p.pillLightBg,
    color: p.pillMutedColor,
    border: p.pillLightBorder,
    fontSize: 10.2,
    minZoom: 1.15,
  });
  prims.drawPillLabel(-15.0, -1.2, 1.55, "Self-Learn +Term", {
    alpha: sp.A,
    bg: p.pillEmeraldBg,
    color: p.pillEmeraldColor,
    border: p.pillEmeraldBorder,
    fontSize: 10,
    minZoom: 1.45,
  });

  prims.drawPillLabel(-9.5, 2, 2.2, "FLOWS & IMPACT", {
    alpha: sp.B,
    bg: p.pillDarkBg,
    color: p.pillDarkColor,
    border: "#475569",
    minZoom: 0.42,
  });
  prims.drawPillLabel(-9.5, -3.4, 1.45, "Checkout Flow", {
    alpha: sp.B,
    bg: p.pillAmberBg,
    color: p.pillAmberColor,
    border: p.pillAmberBorder,
    fontSize: 10.2,
    minZoom: 1.05,
  });
  prims.drawPillLabel(-5.2, -2.6, 1.45, "Billing Flow", {
    alpha: sp.B,
    bg: p.pillAmberBg,
    color: p.pillAmberColor,
    border: p.pillAmberBorder,
    fontSize: 10.2,
    minZoom: 1.05,
  });
  prims.drawPillLabel(-7.3, -0.8, 1.4, "Impact alert: Checkout & Billing", {
    alpha: sp.B,
    bg: p.pillAmberBg,
    color: p.pillAmberColor,
    border: p.pillAmberBorder,
    fontSize: 10.2,
    minZoom: 1.45,
  });
  prims.drawPillLabel(-10.0, 7.4, 2.05, "plan.md Vault", {
    alpha: sp.B,
    bg: p.pillEmeraldBg,
    color: p.pillEmeraldColor,
    border: p.pillEmeraldBorder,
    fontSize: 10.6,
    minZoom: 0.85,
  });
  prims.drawPillLabel(-10.0, 7.4, 0.0, "Shared Decision Context", {
    offsetY: 22,
    alpha: sp.B,
    bg: p.pillLightBg,
    color: p.pillEmeraldColor,
    border: p.pillEmeraldBorder,
    fontSize: 9.8,
    minZoom: 1.45,
  });

  prims.drawPillLabel(-0.5, 2, 3.25, "SHARED DAEMON", {
    alpha: sp.C,
    bg: "#047857",
    color: "#ffffff",
    border: "#065f46",
    minZoom: 0.42,
  });
  prims.drawPillLabel(-0.5, 2, 0.0, "PHASE 01 · 5 AGENTS · SHARED INDEX", {
    offsetY: 32,
    alpha: sp.C,
    bg: p.pillEmeraldBg,
    color: p.pillEmeraldColor,
    border: p.pillEmeraldBorder,
    fontSize: 10.2,
    minZoom: 0.95,
  });
  prims.drawPillLabel(2.8, 6.4, 3.65, "BOUNDED MEMORY POOL", {
    alpha: sp.C,
    bg: p.pillAmberBg,
    color: p.pillAmberColor,
    border: p.pillAmberBorder,
    fontSize: 10.2,
    minZoom: 0.8,
  });
  prims.drawPillLabel(5.5, 2, 2.25, "CONTEXT COMPACTION", {
    alpha: sp.C,
    bg: p.pillDarkBg,
    color: p.pillDarkAccent,
    border: "#10b981",
    fontSize: 10.2,
    minZoom: 0.8,
  });

  prims.drawPillLabel(21, 5, 4.45, "MAIN DAEMON (CLEAN BASE)", {
    alpha: sp.D,
    bg: p.pillDarkBg,
    color: p.pillDarkAccent,
    border: "#059669",
    fontSize: 11.4,
    minZoom: 0.38,
  });
  prims.drawPillLabel(EXEC_HUB.u, EXEC_HUB.v, 2.65, "FLOW #5 · ARCHITECT · PM", {
    alpha: sp.D,
    bg: "#1d4ed8",
    color: "#ffffff",
    border: "#1e3a8a",
    fontSize: 10.4,
    minZoom: 0.38,
  });
  prims.drawPillLabel(SPEC_BOARD.u, SPEC_BOARD.v, 3.55, "SPEC / TASKS · PLANNING", {
    alpha: sp.D,
    bg: p.pillBlueBg,
    color: p.pillBlueColor,
    border: p.pillBlueBorder,
    fontSize: 10.4,
    minZoom: 0.38,
  });

  for (let i = 0; i < CLUSTERS.length; i++) {
    const c = CLUSTERS[i];
    prims.drawPillLabel(c.daemon.u, c.daemon.v, 2.55, c.daemonName, {
      alpha: sp.D,
      bg: p.pillLightBg,
      color: p.pillLightColor,
      border: "#059669",
      fontSize: 9.8,
      minZoom: 0.56,
    });
    prims.drawPillLabel(c.lensPos.u, c.lensPos.v, 2.15, "LAYER LENS · DELTA", {
      alpha: sp.D,
      bg: p.pillEmeraldBg,
      color: p.pillEmeraldColor,
      border: p.pillEmeraldBorder,
      fontSize: 9.4,
      minZoom: 0.68,
    });
    const b = state.buildings[i];
    const topZ = 0.36 + b.completedFloors * 0.76 + 1.9;
    prims.drawPillLabel(b.u, b.v, topZ, b.name, {
      alpha: sp.D,
      bg: p.pillDarkBg,
      color: p.pillDarkColor,
      border: "#10b981",
      fontSize: 11.2,
      minZoom: 0.38,
    });
  }
}
