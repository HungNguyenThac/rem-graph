export interface DemoShotMeta {
  index: number;
  id: string;
  shortLabel: string;
  title: string;
  summary: string;
  startSec: number;
  endSec: number;
  spotlight: { A: number; B: number; C: number; D: number };
  camStart: { u: number; v: number; z: number; zoom: number };
  camEnd: { u: number; v: number; z: number; zoom: number };
}

export const DEMO_DURATION_SEC = 36.0;

export const DEMO_SHOTS: readonly DemoShotMeta[] = [
  {
    index: 0,
    id: "terms",
    shortLabel: "01 Terms",
    title: "Terms Gate",
    summary:
      "Agent AG-01 resolves a domain phrase through Terms Gate to reach the target symbol directly, while Semantic Fallback feeds new vocabulary back via Self-Learn +Term.",
    startSec: 0,
    endSec: 4.5,
    spotlight: { A: 1.0, B: 0.34, C: 0.28, D: 0.26 },
    camStart: { u: -21.0, v: 1.2, z: 0.4, zoom: 2.1 },
    camEnd: { u: -18.5, v: 0.6, z: 0.4, zoom: 2.0 },
  },
  {
    index: 1,
    id: "flows",
    shortLabel: "02 Flows",
    title: "Flows & Impact + plan.md",
    summary:
      "Flows & Impact flags affected Checkout and Billing paths and points agents straight to plan.md architectural context before editing code.",
    startSec: 4.5,
    endSec: 9.0,
    spotlight: { A: 0.42, B: 1.0, C: 0.34, D: 0.28 },
    camStart: { u: -10.8, v: 1.4, z: 0.4, zoom: 1.88 },
    camEnd: { u: -8.6, v: 1.2, z: 0.4, zoom: 1.78 },
  },
  {
    index: 2,
    id: "daemon",
    shortLabel: "03 Daemon",
    title: "Shared Daemon",
    summary:
      "Five parallel agents query one Shared Daemon with a bounded memory pool and compact context slices instead of maintaining duplicate per-session indexes.",
    startSec: 9.0,
    endSec: 14.0,
    spotlight: { A: 0.4, B: 0.48, C: 1.0, D: 0.36 },
    camStart: { u: -1.0, v: 1.6, z: 0.5, zoom: 1.38 },
    camEnd: { u: 1.5, v: 1.6, z: 0.5, zoom: 1.24 },
  },
  {
    index: 3,
    id: "layer-lens",
    shortLabel: "04 Layer-Lens",
    title: "Main Daemon & Layer-Lens",
    summary:
      "Four coding daemons branch off a clean Main Daemon with isolated Layer-Lens overlays while Flow #5 feeds architecture and spec planning.",
    startSec: 14.0,
    endSec: 21.5,
    spotlight: { A: 0.32, B: 0.36, C: 0.5, D: 1.0 },
    camStart: { u: 20.8, v: -0.8, z: 0.6, zoom: 0.94 },
    camEnd: { u: 22.0, v: -1.6, z: 0.6, zoom: 0.78 },
  },
  {
    index: 4,
    id: "scale",
    shortLabel: "05 Scale",
    title: "40 Agents · 4 Services",
    summary:
      "Forty parallel agents pull targeted graph context through worktree Layer-Lens overlays to build Frontend, Cart, Payment, and Order services on one shared base.",
    startSec: 21.5,
    endSec: 30.5,
    spotlight: { A: 1.0, B: 1.0, C: 1.0, D: 1.0 },
    camStart: { u: 21.5, v: -1.0, z: 0.4, zoom: 0.78 },
    camEnd: { u: 13.5, v: 3.2, z: 0.0, zoom: 0.46 },
  },
  {
    index: 5,
    id: "overview",
    shortLabel: "06 Overview",
    title: "End-to-End Topology",
    summary:
      "One shared code-graph architecture from a single local developer query to multi-agent teams working concurrently across isolated branches.",
    startSec: 30.5,
    endSec: DEMO_DURATION_SEC,
    spotlight: { A: 1.0, B: 1.0, C: 1.0, D: 1.0 },
    camStart: { u: 13.5, v: 3.2, z: 0.0, zoom: 0.46 },
    camEnd: { u: 14.5, v: 3.0, z: 0.0, zoom: 0.52 },
  },
];
