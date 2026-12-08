import {
  BUILDING_SLOTS,
  COS30,
  LOGICAL_H,
  LOGICAL_W,
  MINI_BAY_SLOTS,
  SIN30,
  UNIT,
  VIEW_CX,
  VIEW_CY,
  clamp,
  lerp,
} from "./config.ts";
import type {
  BuildingState,
  CameraViewState,
  Canvas2DContext,
  MiniBay,
  RobotState,
} from "./types.ts";

export class IsoPrimitives {
  readonly ctx: Canvas2DContext;
  private readonly view: CameraViewState;
  private readonly textWidthCache = new Map<string, number>();

  constructor(ctx: Canvas2DContext, view: CameraViewState) {
    this.ctx = ctx;
    this.view = view;
  }

  clearCache(): void {
    this.textWidthCache.clear();
  }

  toScreen(u: number, v: number, z = 0): { x: number; y: number } {
    const xIso = (u - v) * COS30 * UNIT;
    const yIso = (u + v) * SIN30 * UNIT - z * UNIT;
    return {
      x: VIEW_CX + (xIso - this.view.camX) * this.view.camZoom,
      y: VIEW_CY + (yIso - this.view.camY) * this.view.camZoom,
    };
  }

  drawDraftingGrid(): void {
    const ctx = this.ctx;
    const p = this.view.palette;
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
      const xIso = (corners[i].sx - VIEW_CX) / this.view.camZoom + this.view.camX;
      const yIso = (corners[i].sy - VIEW_CY) / this.view.camZoom + this.view.camY;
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

    const minorAlpha = clamp((this.view.camZoom - 0.36) / 0.55, 0.22, 0.85);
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

  drawZonePad(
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
    ctx.lineWidth = Math.max(0.85, 1.1 * Math.min(1.2, this.view.camZoom));
    if (dashed)
      ctx.setLineDash([6 * Math.min(1.1, this.view.camZoom), 4 * Math.min(1.1, this.view.camZoom)]);
    ctx.stroke();
    ctx.restore();
  }

  drawIsoRail(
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
    const lineW = Math.max(0.85, width * clamp(this.view.camZoom, 0.52, 1.45));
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
      const k = clamp(this.view.camZoom, 0.58, 1.3);
      ctx.setLineDash([dashed[0] * k, dashed[1] * k]);
      ctx.lineDashOffset = dashOffset * k;
    }
    ctx.stroke();
    ctx.restore();
  }

  drawIsoBox(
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
      ctx.fillStyle = this.view.palette.shadow;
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
    ctx.lineWidth = Math.max(0.6, lineWidth * clamp(this.view.camZoom, 0.55, 1.35));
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

  drawIsoCylinder(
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
    const rx = radius * UNIT * this.view.camZoom * 1.16;
    const ry = rx * 0.577;

    ctx.save();
    ctx.globalAlpha = alpha;
    const cShad = this.toScreen(u + 0.2, v + 0.2, 0);
    ctx.beginPath();
    ctx.ellipse(cShad.x, cShad.y, rx * 1.05, ry * 1.05, 0, 0, Math.PI * 2);
    ctx.fillStyle = this.view.palette.shadow;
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
    ctx.lineWidth = Math.max(0.75, 1.05 * clamp(this.view.camZoom, 0.55, 1.3));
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
      ctx.lineWidth = Math.max(1.0, 1.5 * clamp(this.view.camZoom, 0.55, 1.3));
      ctx.stroke();
    }
    ctx.restore();
  }

  drawIsoHexPrism(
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
    ctx.lineWidth = Math.max(0.8, 1.1 * clamp(this.view.camZoom, 0.6, 1.3));
    ctx.lineJoin = "round";

    ctx.beginPath();
    for (let i = 0; i < 6; i++) {
      if (i === 0) ctx.moveTo(ptsBot[i].x + 4, ptsBot[i].y + 4);
      else ctx.lineTo(ptsBot[i].x + 4, ptsBot[i].y + 4);
    }
    ctx.closePath();
    ctx.fillStyle = this.view.palette.shadow;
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
    ctx.lineWidth = Math.max(0.8, 1.3 * clamp(this.view.camZoom, 0.6, 1.3));
    ctx.stroke();
    ctx.restore();
  }

  drawLayerLensPlate(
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
    ctx.lineWidth = Math.max(0.6, 0.9 * clamp(this.view.camZoom, 0.5, 1.2));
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
    ctx.lineWidth = Math.max(0.75, 1.3 * clamp(this.view.camZoom, 0.55, 1.3));
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(lerp(p0.x, p1.x, 0.2), lerp(p0.y, p1.y, 0.2));
    ctx.lineTo(lerp(p3.x, p2.x, 0.6), lerp(p3.y, p2.y, 0.6));
    ctx.strokeStyle = "rgba(255, 255, 255, 0.72)";
    ctx.lineWidth = Math.max(0.6, 1.0 * clamp(this.view.camZoom, 0.55, 1.2));
    ctx.stroke();
    ctx.restore();
  }

  drawIsoRobot(r: RobotState, alpha: number, nowSec: number): void {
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
    if (this.view.camZoom > 0.75) {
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
        (0.9 + (1 - r.pickupFlash) * 0.9) * UNIT * this.view.camZoom * 0.7,
        (0.5 + (1 - r.pickupFlash) * 0.5) * UNIT * this.view.camZoom * 0.7,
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

  drawMiniBay(bay: MiniBay, alpha: number): void {
    this.drawZonePad(
      bay.u - 0.85,
      bay.v - 0.85,
      1.7,
      1.7,
      this.view.palette.padEmeraldFill,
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

  drawBuilding(b: BuildingState, nowSec: number, alpha: number): void {
    const p = this.view.palette;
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
    ctx.lineWidth = Math.max(0.65, 0.9 * clamp(this.view.camZoom, 0.5, 1.2));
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
    ctx.lineWidth = Math.max(1.0, 1.5 * clamp(this.view.camZoom, 0.5, 1.25));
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
    ctx.lineWidth = Math.max(0.7, 0.9 * clamp(this.view.camZoom, 0.5, 1.2));
    ctx.beginPath();
    ctx.moveTo(lerp(mastTop.x, jibTip.x, 0.78), lerp(mastTop.y, jibTip.y, 0.78));
    ctx.lineTo(hookEnd.x, hookEnd.y);
    ctx.stroke();
    ctx.restore();
  }

  drawPillLabel(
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
    if (this.view.camZoom < minZoom || opts.alpha <= 0.05) return;

    let zoomFade = 1;
    if (this.view.camZoom - minZoom < 0.12)
      zoomFade = clamp((this.view.camZoom - minZoom) / 0.12, 0, 1);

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
}
