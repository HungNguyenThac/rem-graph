import type { ChartConfiguration } from "chart.js";
import type { BenchmarkSectionCopy } from "../benchmark-data";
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

const SLOPE_COLORS = ["#10b981", "#38bdf8", "#f59e0b", "#94a3b8"] as const;

export const fmtNum = (n: number): string => n.toLocaleString("en-US");
export const fmtK = (n: number): string => `${(n / 1000).toFixed(1)}K`;

export interface BuiltChart<T extends "bar" | "line"> {
  config: ChartConfiguration<T>;
  valueLabels: ValueLabelSpec;
}

export function buildHeroChart(copy: BenchmarkSectionCopy): BuiltChart<"bar"> {
  const { rows } = copy.monorepo;
  const { ui } = copy;
  return {
    config: {
      type: "bar",
      data: {
        labels: rows.map((r) => r.shortLabel),
        datasets: [
          {
            label: ui.legendContent,
            data: rows.map((r) => r.contentTokens),
            backgroundColor: rows.map((r) => (r.isPrimary ? "#10b981" : "#64748b")),
            borderRadius: 3,
            barPercentage: 0.58,
          },
          {
            label: ui.legendOverhead,
            data: rows.map((r) => r.overheadTokens),
            backgroundColor: rows.map((r) =>
              r.isPrimary ? "rgba(52, 211, 153, 0.34)" : "rgba(113, 113, 122, 0.38)",
            ),
            borderRadius: 3,
            barPercentage: 0.58,
          },
        ],
      },
      options: {
        indexAxis: "y",
        layout: { padding: { right: 56 } },
        scales: {
          x: {
            stacked: true,
            max: 500000,
            grid: { color: GRID_COLOR },
            ticks: {
              color: TICK_DIM,
              font: { family: MONO_FONT, size: 10.5 },
              stepSize: 100000,
              callback: (val) => `${Math.round(Number(val) / 1000)}K`,
            },
            border: { display: false },
          },
          y: {
            stacked: true,
            grid: { display: false },
            ticks: {
              color: TICK_COLOR,
              font: { family: MONO_FONT, size: 11.5, weight: 600 },
            },
            border: { display: false },
          },
        },
        plugins: {
          legend: { display: false },
          tooltip: {
            ...BASE_TOOLTIP,
            callbacks: {
              afterBody: (items) => {
                const r = rows[items[0]?.dataIndex ?? 0];
                return r
                  ? [
                      `${ui.totalLabel}: ${fmtNum(r.totalTokens)} ${ui.tokUnit} (${r.deltaLabel}) · ${r.passRate}`,
                    ]
                  : [];
              },
            },
          },
        },
      },
    },
    valueLabels: {
      mode: "stacked-end",
      primaryRowIndex: 0,
      format: (total) => fmtK(total),
    },
  };
}

export function buildMonorepoChart(copy: BenchmarkSectionCopy): BuiltChart<"bar"> {
  const { rows } = copy.monorepo;
  const { ui } = copy;
  return {
    config: {
      type: "bar",
      data: {
        labels: rows.map((r) => `${r.label} (${r.passRate})`),
        datasets: [
          {
            label: ui.legendContent,
            data: rows.map((r) => r.contentTokens),
            backgroundColor: rows.map((r) => (r.isPrimary ? "#10b981" : "#64748b")),
            borderRadius: 3,
            barPercentage: 0.6,
          },
          {
            label: ui.legendOverhead,
            data: rows.map((r) => r.overheadTokens),
            backgroundColor: rows.map((r) =>
              r.isPrimary ? "rgba(52, 211, 153, 0.36)" : "rgba(113, 113, 122, 0.38)",
            ),
            borderRadius: 3,
            barPercentage: 0.6,
          },
        ],
      },
      options: {
        indexAxis: "y",
        layout: { padding: { right: 118 } },
        scales: {
          x: {
            stacked: true,
            max: 500000,
            grid: { color: GRID_COLOR },
            ticks: {
              color: TICK_DIM,
              font: { family: MONO_FONT, size: 11 },
              stepSize: 100000,
              callback: (val) => `${Math.round(Number(val) / 1000)}K`,
            },
            border: { display: false },
          },
          y: {
            stacked: true,
            grid: { display: false },
            ticks: {
              color: TICK_COLOR,
              font: { family: SANS_FONT, size: 12.5, weight: 600 },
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
              boxWidth: 11,
              boxHeight: 11,
              padding: 16,
              font: { family: SANS_FONT, size: 12 },
            },
          },
          tooltip: {
            ...BASE_TOOLTIP,
            callbacks: {
              afterBody: (items) => {
                const r = rows[items[0]?.dataIndex ?? 0];
                if (!r) return [];
                return [
                  `${ui.totalLabel}: ${fmtNum(r.totalTokens)} ${ui.tokUnit} (${r.deltaLabel})`,
                  `${ui.rawContextLabel}: ${r.rawCharsLabel} · ${ui.passLabel}: ${r.passRate}`,
                ];
              },
            },
          },
        },
      },
    },
    valueLabels: {
      mode: "stacked-end",
      primaryRowIndex: 0,
      format: (total, _ds, i, allVisible) => {
        const r = rows[i];
        if (!r || !allVisible) return fmtK(total);
        return r.deltaLabel.startsWith("−") || r.deltaLabel.startsWith("+")
          ? `${fmtK(total)} (${r.deltaLabel})`
          : fmtK(total);
      },
    },
  };
}

export function buildPretrainingChart(copy: BenchmarkSectionCopy): BuiltChart<"line"> {
  const { rows, publicAxisLabel, privateAxisLabel } = copy.pretraining;
  const { ui } = copy;
  return {
    config: {
      type: "line",
      data: {
        labels: [publicAxisLabel, privateAxisLabel],
        datasets: rows.map((r, idx) => ({
          label: `${r.label} (${r.multiplierLabel})`,
          data: [r.publicTokens, r.privateTokens],
          borderColor: SLOPE_COLORS[idx] ?? "#a1a1aa",
          backgroundColor: SLOPE_COLORS[idx] ?? "#a1a1aa",
          borderWidth: r.isPrimary ? 3.5 : 2.25,
          pointRadius: r.isPrimary ? 6 : 5,
          pointHoverRadius: 8,
          tension: 0,
        })),
      },
      options: {
        layout: { padding: { left: 68, right: 205, top: 14, bottom: 8 } },
        scales: {
          x: {
            offset: true,
            grid: { color: "rgba(255, 255, 255, 0.14)" },
            ticks: {
              color: TICK_COLOR,
              font: { family: SANS_FONT, size: 12.5, weight: 600 },
            },
            border: { display: false },
          },
          y: {
            min: 0,
            max: 480000,
            grid: { color: GRID_COLOR },
            ticks: {
              stepSize: 100000,
              color: TICK_DIM,
              font: { family: MONO_FONT, size: 11 },
              callback: (val) => `${Math.round(Number(val) / 1000)}K`,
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
              boxWidth: 14,
              boxHeight: 3,
              padding: 16,
              font: { family: SANS_FONT, size: 12 },
            },
          },
          tooltip: {
            ...BASE_TOOLTIP,
            callbacks: {
              label: (ctx) => `${ctx.dataset.label}: ${fmtNum(Number(ctx.raw))} ${ui.tokUnit}`,
              afterLabel: (ctx) => {
                const r = rows[ctx.datasetIndex];
                return r ? `${r.publicPass} → ${r.privatePass} · ${r.note}` : "";
              },
            },
          },
        },
      },
    },
    valueLabels: {
      mode: "slope",
      format: (v) => fmtK(v),
      slopeLeftFormat: (v) => fmtK(v),
      slopeRightFormat: (v, dsIdx) => {
        const r = rows[dsIdx];
        return `${r?.shortLabel ?? ""} ${fmtK(v)} (${r?.multiplierLabel ?? ""})`;
      },
    },
  };
}

export function buildLatencyChart(copy: BenchmarkSectionCopy): BuiltChart<"bar"> {
  const { latencyRows, armLabels } = copy.latencyRam;
  return {
    config: {
      type: "bar",
      data: {
        labels: latencyRows.map((r) => r.metric),
        datasets: [
          {
            label: armLabels.remgraph,
            data: latencyRows.map((r) => r.rgMs),
            backgroundColor: "#10b981",
            borderRadius: 3,
          },
          {
            label: armLabels.cgRust,
            data: latencyRows.map((r) => r.cgRustMs),
            backgroundColor: "#64748b",
            borderRadius: 3,
          },
          {
            label: armLabels.cgTs,
            data: latencyRows.map((r) => r.cgTsMs),
            backgroundColor: "#d97706",
            borderRadius: 3,
          },
        ],
      },
      options: {
        indexAxis: "y",
        layout: { padding: { right: 64 } },
        scales: {
          x: {
            max: 600,
            grid: { color: GRID_COLOR },
            ticks: {
              stepSize: 100,
              color: TICK_DIM,
              font: { family: MONO_FONT, size: 11 },
              callback: (val) => `${val} ms`,
            },
            border: { display: false },
          },
          y: {
            grid: { display: false },
            ticks: {
              color: TICK_COLOR,
              font: { family: MONO_FONT, size: 12, weight: 600 },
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
              boxWidth: 11,
              boxHeight: 11,
              padding: 12,
              font: { family: SANS_FONT, size: 11.5 },
            },
          },
          tooltip: {
            ...BASE_TOOLTIP,
            callbacks: {
              label: (ctx) => `${ctx.dataset.label}: ${Number(ctx.raw).toFixed(1)} ms`,
            },
          },
        },
      },
    },
    valueLabels: {
      mode: "bar-end",
      format: (v) => `${v.toFixed(1)} ms`,
    },
  };
}

export function buildRamChart(copy: BenchmarkSectionCopy): BuiltChart<"bar"> {
  const { ramBars } = copy.latencyRam;
  const { ui } = copy;
  return {
    config: {
      type: "bar",
      data: {
        labels: ramBars.map((b) => b.label),
        datasets: [
          {
            label: ui.peakRssLabel,
            data: ramBars.map((b) => b.gib),
            backgroundColor: ramBars.map((b) => (b.isPrimary ? "#10b981" : "#d97706")),
            borderRadius: 4,
            barPercentage: 0.54,
          },
        ],
      },
      options: {
        indexAxis: "y",
        layout: { padding: { right: 68 } },
        scales: {
          x: {
            max: 6,
            grid: { color: GRID_COLOR },
            ticks: {
              stepSize: 1,
              color: TICK_DIM,
              font: { family: MONO_FONT, size: 11 },
              callback: (val) => `${val} GiB`,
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
                const b = ramBars[ctx.dataIndex];
                return b ? `${b.gib.toFixed(2)} GiB (${b.wallLabel})` : "";
              },
              afterLabel: (ctx) => ramBars[ctx.dataIndex]?.sub ?? "",
            },
          },
        },
      },
    },
    valueLabels: {
      mode: "bar-end",
      primaryRowIndex: 0,
      format: (v) => `${v.toFixed(2)} GiB`,
    },
  };
}

export function buildSuiteBreakdownChart(copy: BenchmarkSectionCopy): BuiltChart<"bar"> {
  const { categories, armLabels } = copy.suiteAudit;
  const { ui } = copy;
  return {
    config: {
      type: "bar",
      data: {
        labels: categories.map((c) => c.label),
        datasets: [
          {
            label: armLabels.remgraph,
            data: categories.map((c) => Number((c.rgTokens / 1000).toFixed(1))),
            backgroundColor: "#10b981",
            borderRadius: 3,
          },
          {
            label: armLabels.noMcp,
            data: categories.map((c) => Number((c.noMcpTokens / 1000).toFixed(1))),
            backgroundColor: "#38bdf8",
            borderRadius: 3,
          },
          {
            label: armLabels.cgTs,
            data: categories.map((c) => Number((c.cgTsTokens / 1000).toFixed(1))),
            backgroundColor: "#f59e0b",
            borderRadius: 3,
          },
          {
            label: armLabels.cgRust,
            data: categories.map((c) => Number((c.cgRustTokens / 1000).toFixed(1))),
            backgroundColor: "#64748b",
            borderRadius: 3,
          },
        ],
      },
      options: {
        indexAxis: "y",
        layout: { padding: { right: 56 } },
        scales: {
          x: {
            max: 300,
            grid: { color: GRID_COLOR },
            ticks: {
              stepSize: 60,
              color: TICK_DIM,
              font: { family: MONO_FONT, size: 11 },
              callback: (val) => `${val}K`,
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
              label: (ctx) => `${ctx.dataset.label}: ${Number(ctx.raw).toFixed(1)}K ${ui.tokUnit}`,
            },
          },
        },
      },
    },
    valueLabels: {
      mode: "bar-end",
      format: (v) => `${v.toFixed(1)}K`,
    },
  };
}

export function buildResearchAuditChart(copy: BenchmarkSectionCopy): BuiltChart<"bar"> {
  const { auditRows } = copy.suiteAudit;
  const { ui } = copy;
  return {
    config: {
      type: "bar",
      data: {
        labels: auditRows.map((r) => r.label),
        datasets: [
          {
            label: ui.totalLabel,
            data: auditRows.map((r) => r.apiTokens),
            backgroundColor: auditRows.map((r) => (r.isPrimary ? "#10b981" : "#64748b")),
            borderRadius: 4,
            barPercentage: 0.56,
          },
        ],
      },
      options: {
        indexAxis: "y",
        layout: { padding: { right: 64 } },
        scales: {
          x: {
            max: 360000,
            grid: { color: GRID_COLOR },
            ticks: {
              stepSize: 90000,
              color: TICK_DIM,
              font: { family: MONO_FONT, size: 11 },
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
                const r = auditRows[ctx.dataIndex];
                return r ? `${fmtNum(r.apiTokens)} ${ui.tokUnit}` : "";
              },
              afterLabel: (ctx) => {
                const r = auditRows[ctx.dataIndex];
                return r
                  ? `${ui.qualityLabel}: ${r.qualityLabel} · ${ui.verifiedPathsLabel}: ${r.verifiedPaths}`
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
      format: (v) => fmtK(v),
    },
  };
}
