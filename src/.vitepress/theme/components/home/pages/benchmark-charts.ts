import type { ChartConfiguration } from "chart.js";
import {
  PILLAR1_DATA,
  PILLAR2_DATA,
  type BenchmarkModelId,
  type BenchmarkSectionCopy,
  type RepoArmMetrics,
} from "../benchmark-data";
import type { ValueLabelSpec } from "./BenchmarkChartCanvas.vue";

const MONO_FONT = '"JetBrains Mono Variable", "JetBrains Mono", ui-monospace, monospace';
const SANS_FONT = '"Inter Variable", "Inter", system-ui, sans-serif';
const GRID_COLOR = "rgba(255, 255, 255, 0.08)";
const TICK_COLOR = "#e4e4e7";
const TICK_DIM = "#a1a1aa";

const BASE_TOOLTIP = {
  backgroundColor: "#111216",
  titleColor: "#ffffff",
  bodyColor: "#e4e4e7",
  borderColor: "rgba(255, 255, 255, 0.16)",
  borderWidth: 1,
  padding: 12,
  cornerRadius: 8,
  titleFont: { family: SANS_FONT, size: 13, weight: 600 as const },
  bodyFont: { family: MONO_FONT, size: 12 },
};

export const fmtNum = (n: number): string => n.toLocaleString("en-US");
export const fmtM = (n: number): string =>
  n >= 1_000_000 ? `${(n / 1_000_000).toFixed(2)}M` : `${Math.round(n / 1000)}K`;
export const fmtPct = (v: number): string => {
  if (Math.abs(v) < 0.05) return "0.0% (baseline)";
  return v < 0 ? `−${Math.abs(v).toFixed(1)}%` : `+${v.toFixed(1)}%`;
};
export const fmtPctShort = (v: number): string => {
  if (Math.abs(v) < 0.05) return "0%";
  return v < 0 ? `−${Math.abs(v).toFixed(1)}%` : `+${v.toFixed(1)}%`;
};

const barColorForDelta = (deltaPct: number, isPrimary?: boolean): string => {
  if (isPrimary) return "#10b981";
  if (Math.abs(deltaPct) < 0.05) return "#71717a";
  return deltaPct < 0 ? "#38bdf8" : "#f43f5e";
};

export interface BuiltChart<T extends "bar" | "line"> {
  config: ChartConfiguration<T>;
  valueLabels: ValueLabelSpec;
}

export function buildHeroChart(
  copy: BenchmarkSectionCopy,
  modelId: BenchmarkModelId,
): BuiltChart<"bar"> {
  const rows = copy.models[modelId].totals;
  const { ui } = copy;
  const minVal = modelId === "hydrogen-high" ? -80 : -100;
  const maxVal = modelId === "hydrogen-high" ? 40 : 100;
  const stepSize = modelId === "hydrogen-high" ? 20 : 50;
  return {
    config: {
      type: "bar",
      data: {
        labels: rows.map((r) => `${r.shortLabel} (${r.passRate})`),
        datasets: [
          {
            label: ui.deltaVsBaselineLabel,
            data: rows.map((r) => r.deltaPct),
            backgroundColor: rows.map((r) => barColorForDelta(r.deltaPct, r.isPrimary)),
            borderRadius: 4,
            barPercentage: 0.62,
          },
        ],
      },
      options: {
        indexAxis: "y",
        layout: { padding: { left: 10, right: 20 } },
        scales: {
          x: {
            min: minVal,
            max: maxVal,
            grid: { color: GRID_COLOR },
            ticks: {
              stepSize,
              color: TICK_DIM,
              font: { family: MONO_FONT, size: 10.5 },
              callback: (val) => `${Number(val) > 0 ? "+" : ""}${val}%`,
            },
            border: { display: false },
          },
          y: {
            grid: { display: false },
            ticks: {
              color: TICK_COLOR,
              font: { family: SANS_FONT, size: 11.5, weight: 600 },
            },
            border: { display: false },
          },
        },
        plugins: {
          legend: { display: false },
          tooltip: {
            ...BASE_TOOLTIP,
            callbacks: {
              label: (ctx) => {
                const r = rows[ctx.dataIndex];
                return r ? `${fmtPct(r.deltaPct)} · ${fmtNum(r.totalTokens)} ${ui.tokUnit}` : "";
              },
              afterLabel: (ctx) => {
                const r = rows[ctx.dataIndex];
                return r
                  ? `${ui.passLabel}: ${r.passRate} · ${ui.turnsLabel}: ${r.avgTurns.toFixed(2)}`
                  : "";
              },
            },
          },
        },
      },
    },
    valueLabels: {
      mode: "diverging-bar",
      primaryRowIndex: 0,
      format: (v) => fmtPctShort(v),
    },
  };
}

export function buildAgentTokensChart(
  copy: BenchmarkSectionCopy,
  modelId: BenchmarkModelId,
): BuiltChart<"bar"> {
  const rows = copy.models[modelId].totals;
  const { ui } = copy;
  const minVal = modelId === "hydrogen-high" ? -80 : -100;
  const maxVal = modelId === "hydrogen-high" ? 40 : 100;
  return {
    config: {
      type: "bar",
      data: {
        labels: rows.map((r) => `${r.label} · ${r.passRate}`),
        datasets: [
          {
            label: ui.deltaVsBaselineLabel,
            data: rows.map((r) => r.deltaPct),
            backgroundColor: rows.map((r) => barColorForDelta(r.deltaPct, r.isPrimary)),
            borderRadius: 4,
            barPercentage: 0.62,
          },
        ],
      },
      options: {
        indexAxis: "y",
        layout: { padding: { left: 16, right: 42 } },
        scales: {
          x: {
            min: minVal,
            max: maxVal,
            grid: { color: GRID_COLOR },
            ticks: {
              stepSize: 20,
              color: TICK_DIM,
              font: { family: MONO_FONT, size: 11 },
              callback: (val) => `${Number(val) > 0 ? "+" : ""}${val}%`,
            },
            border: { display: false },
          },
          y: {
            grid: { display: false },
            ticks: {
              color: TICK_COLOR,
              font: { family: SANS_FONT, size: 12.5, weight: 600 },
            },
            border: { display: false },
          },
        },
        plugins: {
          legend: { display: false },
          tooltip: {
            ...BASE_TOOLTIP,
            callbacks: {
              label: (ctx) => {
                const r = rows[ctx.dataIndex];
                return r ? `${fmtPct(r.deltaPct)} (${fmtNum(r.totalTokens)} ${ui.tokUnit})` : "";
              },
              afterLabel: (ctx) => {
                const r = rows[ctx.dataIndex];
                if (!r) return [];
                return [
                  `sculta: ${fmtNum(r.scultaTokens)} · enterprise-private: ${fmtNum(r.enterpriseTokens)}`,
                  `${ui.uncachedLabel}: ${fmtNum(r.uncachedTokens)} · ${ui.turnsLabel}: ${r.avgTurns.toFixed(2)} · ${ui.wallLabel}: ${r.wallSec.toFixed(1)}s`,
                ];
              },
            },
          },
        },
      },
    },
    valueLabels: {
      mode: "diverging-bar",
      primaryRowIndex: 0,
      format: (v, _ds, i) => {
        const r = rows[i];
        return r && Math.abs(v) < 0.05 ? `0% (${fmtM(r.totalTokens)})` : fmtPctShort(v);
      },
    },
  };
}

export function buildRepoChart(
  rows: RepoArmMetrics[],
  copy: BenchmarkSectionCopy,
  minVal: number,
  maxVal: number,
): BuiltChart<"bar"> {
  const { ui } = copy;
  return {
    config: {
      type: "bar",
      data: {
        labels: rows.map((r) => `${r.shortLabel} (${r.passRate})`),
        datasets: [
          {
            label: ui.deltaVsBaselineLabel,
            data: rows.map((r) => r.deltaPct),
            backgroundColor: rows.map((r) => barColorForDelta(r.deltaPct, r.isPrimary)),
            borderRadius: 4,
            barPercentage: 0.6,
          },
        ],
      },
      options: {
        indexAxis: "y",
        layout: { padding: { left: 10, right: 20 } },
        scales: {
          x: {
            min: minVal,
            max: maxVal,
            grid: { color: GRID_COLOR },
            ticks: {
              stepSize: maxVal - minVal >= 180 ? 50 : 20,
              color: TICK_DIM,
              font: { family: MONO_FONT, size: 10.5 },
              callback: (val) => `${Number(val) > 0 ? "+" : ""}${val}%`,
            },
            border: { display: false },
          },
          y: {
            grid: { display: false },
            ticks: {
              color: TICK_COLOR,
              font: { family: SANS_FONT, size: 12, weight: 600 },
            },
            border: { display: false },
          },
        },
        plugins: {
          legend: { display: false },
          tooltip: {
            ...BASE_TOOLTIP,
            callbacks: {
              label: (ctx) => {
                const r = rows[ctx.dataIndex];
                return r ? `${fmtPct(r.deltaPct)} · ${fmtNum(r.fullTokens)} ${ui.tokUnit}` : "";
              },
              afterLabel: (ctx) => {
                const r = rows[ctx.dataIndex];
                return r
                  ? `${ui.turnsLabel}: ${r.avgTurns.toFixed(2)} · ${ui.adoptionLabel}: ${r.adoptionPct} · ${r.wallSec.toFixed(1)}s`
                  : "";
              },
            },
          },
        },
      },
    },
    valueLabels: {
      mode: "diverging-bar",
      primaryRowIndex: 0,
      format: (v) => fmtPctShort(v),
    },
  };
}

export function buildPeakRamChart(copy: BenchmarkSectionCopy): BuiltChart<"bar"> {
  const rows = PILLAR1_DATA.filter((r) => r.id !== "nomcp");
  return {
    config: {
      type: "bar",
      data: {
        labels: rows.map((r) => r.shortLabel),
        datasets: [
          {
            label: copy.ui.ramHeading,
            data: rows.map((r) => r.enterpriseRamMb),
            backgroundColor: rows.map((r) => (r.isPrimary ? "#10b981" : "#d97706")),
            borderRadius: 4,
            barPercentage: 0.58,
          },
        ],
      },
      options: {
        indexAxis: "y",
        layout: { padding: { right: 78 } },
        scales: {
          x: {
            max: 7200,
            grid: { color: GRID_COLOR },
            ticks: {
              stepSize: 1800,
              color: TICK_DIM,
              font: { family: MONO_FONT, size: 10.5 },
              callback: (val) => `${(Number(val) / 1000).toFixed(1)} GB`,
            },
            border: { display: false },
          },
          y: {
            grid: { display: false },
            ticks: {
              color: TICK_COLOR,
              font: { family: SANS_FONT, size: 12, weight: 600 },
            },
            border: { display: false },
          },
        },
        plugins: {
          legend: { display: false },
          tooltip: {
            ...BASE_TOOLTIP,
            callbacks: {
              label: (ctx) => {
                const r = rows[ctx.dataIndex];
                return r
                  ? `${fmtNum(Math.round(r.enterpriseRamMb))} MB RAM · Cold ${r.enterpriseColdSec}s · Inc ${(r.enterpriseIncMs / 1000).toFixed(2)}s`
                  : "";
              },
            },
          },
        },
      },
    },
    valueLabels: {
      mode: "bar-end",
      primaryRowIndex: 0,
      format: (v) => `${(v / 1000).toFixed(2)} GB`,
    },
  };
}

export function buildSchemaChart(copy: BenchmarkSectionCopy): BuiltChart<"bar"> {
  const rows = PILLAR1_DATA.filter((r) => r.id !== "nomcp");
  return {
    config: {
      type: "bar",
      data: {
        labels: rows.map((r) => `${r.shortLabel} (${r.toolCount})`),
        datasets: [
          {
            label: copy.ui.schemaHeading,
            data: rows.map((r) => r.schemaTokens),
            backgroundColor: rows.map((r) => (r.isPrimary ? "#10b981" : "#64748b")),
            borderRadius: 4,
            barPercentage: 0.58,
          },
        ],
      },
      options: {
        indexAxis: "y",
        layout: { padding: { right: 76 } },
        scales: {
          x: {
            max: 19000,
            grid: { color: GRID_COLOR },
            ticks: {
              stepSize: 4000,
              color: TICK_DIM,
              font: { family: MONO_FONT, size: 10.5 },
              callback: (val) => `${Math.round(Number(val) / 1000)}K`,
            },
            border: { display: false },
          },
          y: {
            grid: { display: false },
            ticks: {
              color: TICK_COLOR,
              font: { family: SANS_FONT, size: 12, weight: 600 },
            },
            border: { display: false },
          },
        },
        plugins: {
          legend: { display: false },
          tooltip: {
            ...BASE_TOOLTIP,
            callbacks: {
              label: (ctx) => {
                const r = rows[ctx.dataIndex];
                return r ? `${fmtNum(r.schemaTokens)} o200k tok (${r.toolCount})` : "";
              },
            },
          },
        },
      },
    },
    valueLabels: {
      mode: "bar-end",
      primaryRowIndex: 0,
      format: (v) => `${fmtNum(v)}`,
    },
  };
}

export function buildAccuracyChart(
  repo: "sculta" | "enterprise",
  copy: BenchmarkSectionCopy,
): BuiltChart<"bar"> {
  const rows = PILLAR2_DATA;
  const { ui } = copy;
  return {
    config: {
      type: "bar",
      data: {
        labels: rows.map((r) => r.shortLabel),
        datasets: [
          {
            label: ui.legendEdgeF1,
            data: rows.map((r) => (repo === "sculta" ? (r.scultaF1 ?? 0) : (r.enterpriseF1 ?? 0))),
            backgroundColor: "#10b981",
            borderRadius: 3,
          },
          {
            label: ui.legendRecall10,
            data: rows.map((r) => (repo === "sculta" ? r.scultaRecall10 : r.enterpriseRecall10)),
            backgroundColor: "#38bdf8",
            borderRadius: 3,
          },
        ],
      },
      options: {
        indexAxis: "y",
        layout: { padding: { right: 54 } },
        scales: {
          x: {
            min: 0,
            max: 1.08,
            grid: { color: GRID_COLOR },
            ticks: {
              stepSize: 0.25,
              color: TICK_DIM,
              font: { family: MONO_FONT, size: 10.5 },
              callback: (val) => `${Math.round(Number(val) * 100)}%`,
            },
            border: { display: false },
          },
          y: {
            grid: { display: false },
            ticks: {
              color: TICK_COLOR,
              font: { family: SANS_FONT, size: 12, weight: 600 },
            },
            border: { display: false },
          },
        },
        plugins: {
          legend: {
            position: "top",
            align: "start",
            labels: {
              color: TICK_COLOR,
              boxWidth: 10,
              boxHeight: 10,
              padding: 12,
              font: { family: SANS_FONT, size: 11.5 },
            },
          },
          tooltip: {
            ...BASE_TOOLTIP,
            callbacks: {
              label: (ctx) => {
                const r = rows[ctx.dataIndex];
                if (!r) return "";
                const val = Number(ctx.raw);
                if (ctx.datasetIndex === 0 && r.id === "nomcp") return `${ui.legendEdgeF1}: N/A`;
                return `${ctx.dataset.label}: ${val.toFixed(2)}`;
              },
              afterBody: (items) => {
                const r = rows[items[0]?.dataIndex ?? 0];
                if (!r) return [];
                const drift = repo === "sculta" ? r.scultaDriftPct : r.enterpriseDriftPct;
                const r5 = repo === "sculta" ? r.scultaRecall5 : r.enterpriseRecall5;
                return [
                  `Recall@5: ${r5.toFixed(2)} · Drift: ${drift === null ? "—" : `${drift.toFixed(1)}%`}`,
                ];
              },
            },
          },
        },
      },
    },
    valueLabels: {
      mode: "bar-end",
      format: (v) => (v > 0 ? v.toFixed(2) : "—"),
    },
  };
}
