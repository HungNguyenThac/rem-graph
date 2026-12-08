import { CLUSTERS, EXEC_HUB, SPEC_BOARD, UNIT, clamp } from "./config.ts";
import type { IsoPrimitives } from "./primitives.ts";
import { RenderKind } from "./types.ts";
import type { DemoDrawState, RenderItem } from "./types.ts";

export function executeRenderItem(
  prims: IsoPrimitives,
  state: DemoDrawState,
  it: RenderItem,
  nowSec: number,
): void {
  const p = state.palette;
  const ctx = prims.ctx;
  const a = it.alpha;

  switch (it.kind) {
    case RenderKind.MiniBay:
      prims.drawMiniBay(state.miniBays[it.index], a);
      return;
    case RenderKind.TermsGate: {
      const rPulse = 1.85 + (nowSec % 1.4) * 1.1;
      const rAlpha = Math.max(0, 1 - (nowSec % 1.4) / 1.4) * 0.45 * a;
      const c = prims.toScreen(-17.5, 2, 0.05);
      ctx.save();
      ctx.beginPath();
      ctx.ellipse(
        c.x,
        c.y,
        rPulse * UNIT * state.camZoom * 1.15,
        rPulse * UNIT * state.camZoom * 0.66,
        0,
        0,
        Math.PI * 2,
      );
      ctx.strokeStyle = `rgba(16, 185, 129, ${rAlpha.toFixed(2)})`;
      ctx.lineWidth = 1.6;
      ctx.stroke();
      ctx.restore();
      prims.drawIsoHexPrism(-17.5, 2, 1.55, 0.1, 1.75, a);
      return;
    }
    case RenderKind.SemanticCyl:
      prims.drawIsoCylinder(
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
      prims.drawIsoBox(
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
      prims.drawIsoBox(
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
      prims.drawIsoBox(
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
      prims.drawIsoBox(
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
      prims.drawIsoBox(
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
      prims.drawIsoBox(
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
        prims.drawIsoBox(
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
      const c = prims.toScreen(-0.5, 2, 0.06);
      ctx.save();
      for (let r = 0; r < 2; r++) {
        const prog = (nowSec * 0.65 + r * 0.5) % 1;
        const rad = 1.9 + prog * 2.5;
        ctx.beginPath();
        ctx.ellipse(
          c.x,
          c.y,
          rad * UNIT * state.camZoom * 1.15,
          rad * UNIT * state.camZoom * 0.66,
          0,
          0,
          Math.PI * 2,
        );
        ctx.strokeStyle = `rgba(16, 185, 129, ${((1 - prog) * 0.5 * a).toFixed(2)})`;
        ctx.lineWidth = 1.5;
        ctx.stroke();
      }
      ctx.restore();
      prims.drawIsoCylinder(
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
      prims.drawIsoCylinder(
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
      const fillH = clamp(state.liveMemFill * capZ, 0.45, capZ - 0.2);
      prims.drawIsoBox(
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
      prims.drawIsoBox(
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
      const p0 = prims.toScreen(1.85, 5.45, capZ);
      const p1 = prims.toScreen(3.75, 5.45, capZ);
      const p2 = prims.toScreen(3.75, 7.35, capZ);
      const p3 = prims.toScreen(1.85, 7.35, capZ);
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
      prims.drawIsoBox(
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
      prims.drawIsoBox(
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
      prims.drawIsoBox(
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
      prims.drawIsoBox(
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
      prims.drawIsoBox(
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
      prims.drawIsoBox(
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
        prims.drawIsoBox(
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
        prims.drawIsoBox(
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
      prims.drawIsoBox(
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
      prims.drawIsoBox(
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
        const count = state.specCols[col];
        for (let row = 0; row < count; row++) {
          prims.drawIsoBox(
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
      prims.drawIsoCylinder(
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
      prims.drawIsoCylinder(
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
      prims.drawLayerLensPlate(c.lensPos.u, c.lensPos.v, 2.25, 1.45, a, floatZ);
      return;
    }
    case RenderKind.Building:
      prims.drawBuilding(state.buildings[it.index], nowSec, a);
      return;
    case RenderKind.Robot:
      prims.drawIsoRobot(state.robots[it.index], a, nowSec);
      return;
  }
}
