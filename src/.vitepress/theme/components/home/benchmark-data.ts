import type { HomeLocale } from "./data";

export type BenchmarkModelId = "hydrogen-high" | "neon-medium";
export type BenchmarkChartId = "agent-tokens" | "repo-breakdown" | "system-schema" | "accuracy";
export type MatrixCellTone = "best" | "worst";
export type ArmId = "remgraph" | "gitnexus" | "cbm" | "codegraph" | "serena" | "nomcp";

export interface MatrixCell {
  text: string;
  tone?: MatrixCellTone;
}

export interface ArmAgentRow {
  id: ArmId;
  label: string;
  shortLabel: string;
  isPrimary?: boolean;
  passCount: number;
  totalTasks: number;
  passRate: string;
  scultaTokens: number;
  enterpriseTokens: number;
  totalTokens: number;
  uncachedTokens: number;
  thinkingTokens: number;
  avgTurns: number;
  wallSec: number;
  deltaPct: number;
  deltaVsNoMcp: string;
}

export interface RepoArmMetrics {
  id: ArmId;
  label: string;
  shortLabel: string;
  isPrimary?: boolean;
  passRate: string;
  fullTokens: number;
  uncachedTokens: number;
  thinkingTokens: number;
  avgTurns: number;
  mcpCalls: number;
  builtinCalls: number;
  adoptionPct: string;
  wallSec: number;
  deltaPct: number;
  deltaVsNoMcp: string;
}

export interface Pillar1Row {
  id: ArmId;
  label: string;
  shortLabel: string;
  isPrimary?: boolean;
  scultaColdSec: number;
  scultaIncMs: number;
  scultaRamMb: number;
  scultaDiskMb: number;
  enterpriseColdSec: number;
  enterpriseIncMs: number;
  enterpriseRamMb: number;
  enterpriseDiskMb: number;
  schemaTokens: number;
  toolCount: string;
}

export interface Pillar2Row {
  id: ArmId;
  label: string;
  shortLabel: string;
  isPrimary?: boolean;
  scultaPrecision: number | null;
  scultaRecall: number | null;
  scultaF1: number | null;
  scultaDriftPct: number | null;
  scultaRecall5: number;
  scultaRecall10: number;
  enterprisePrecision: number | null;
  enterpriseRecall: number | null;
  enterpriseF1: number | null;
  enterpriseDriftPct: number | null;
  enterpriseRecall5: number;
  enterpriseRecall10: number;
}

export interface TaskArmResult {
  pass: boolean;
  tokens: number;
  turns: number;
  wallSec: number;
}

export interface BenchmarkTaskSpec {
  id: string;
  repo: "sculta" | "enterprise";
  category: string;
  title: string;
  description: string;
  results: Record<BenchmarkModelId, Record<ArmId, TaskArmResult>>;
}

export interface ModelBenchmarkView {
  id: BenchmarkModelId;
  label: string;
  shortLabel: string;
  modelSlug: string;
  heroVisual: {
    kicker: string;
    winBadge: string;
    headline: string;
    subline: string;
  };
  stats: Array<{ value: string; label: string }>;
  totals: ArmAgentRow[];
  sculta: RepoArmMetrics[];
  enterprise: RepoArmMetrics[];
  matrixRows: Array<{
    metric: string;
    cells: Record<ArmId, MatrixCell>;
  }>;
}

export interface BenchmarkTabMeta {
  label: string;
  shortLabel: string;
  title: string;
  caption: string;
  takeaway: Record<BenchmarkModelId, string>;
  corpus: string;
  setup: string;
  tradeoff: string;
}

export interface BenchmarkSectionCopy {
  pill: string;
  heading: string;
  subheading: string;
  modelTabs: {
    label: string;
    hydrogenLabel: string;
    hydrogenSub: string;
    neonLabel: string;
    neonSub: string;
  };
  explorer: {
    pill: string;
    heading: string;
    tablistLabel: string;
    toggleTableShow: string;
    toggleTableHide: string;
    tableRegionLabel: string;
    scrollHint: string;
    metaLabels: {
      corpus: string;
      setup: string;
      tradeoff: string;
    };
  };
  ui: {
    totalLabel: string;
    deltaVsBaselineLabel: string;
    tokUnit: string;
    passLabel: string;
    turnsLabel: string;
    wallLabel: string;
    uncachedLabel: string;
    adoptionLabel: string;
    noJsFallback: string;
    legendSculta: string;
    legendEnterprise: string;
    legendEdgeF1: string;
    legendRecall10: string;
    bestBadgeSr: string;
    worstBadgeSr: string;
    scultaHeading: string;
    scultaSub: string;
    enterpriseHeading: string;
    enterpriseSub: string;
    ramHeading: string;
    ramSub: string;
    schemaHeading: string;
    schemaSub: string;
    accuracyScultaHeading: string;
    accuracyScultaSub: string;
    accuracyEnterpriseHeading: string;
    accuracyEnterpriseSub: string;
    pillar1Cols: [string, string, string, string, string, string];
    pillar2Cols: [string, string, string, string, string, string, string];
    agentCols: [string, string, string, string, string, string];
    repoCols: [string, string, string, string, string, string];
  };
  setupSection: {
    pill: string;
    heading: string;
    intro: string;
    cards: Array<{
      kicker: string;
      title: string;
      body: string;
      meta: string;
    }>;
    tasksHeading: string;
    tasksSub: string;
    repoFilterAll: string;
    repoFilterSculta: string;
    repoFilterEnterprise: string;
    taskTableCols: [string, string, string, string, string, string, string, string];
    taskDescriptions: Record<string, { category: string; title: string; description: string }>;
  };
  page: {
    primaryCta: string;
    secondaryCta: string;
    ctaBannerEyebrow: string;
    ctaBannerTitle: string;
    ctaBannerSub: string;
    ctaBannerPrimary: string;
    ctaBannerSecondary: string;
    matrixEyebrow: string;
    matrixHeading: string;
    matrixSub: string;
    matrixScrollHint: string;
    matrixLegendBest: string;
    matrixLegendWorst: string;
    matrixCols: [string, string, string, string, string, string, string];
    matrixFootnotes: string[];
  };
  tabs: Record<BenchmarkChartId, BenchmarkTabMeta>;
  models: Record<BenchmarkModelId, ModelBenchmarkView>;
  methodology: string;
  fullReportCta: string;
}

export const ARM_ORDER: readonly ArmId[] = [
  "remgraph",
  "nomcp",
  "cbm",
  "serena",
  "codegraph",
  "gitnexus",
];

export const ARM_LABELS: Record<ArmId, { label: string; shortLabel: string }> = {
  remgraph: { label: "RemGraph (6 tools)", shortLabel: "RemGraph" },
  gitnexus: { label: "GitNexus 1.6.12 (17 tools)", shortLabel: "GitNexus" },
  cbm: { label: "codebase-memory-mcp 0.13.0 (17 tools)", shortLabel: "CBM 0.13" },
  codegraph: { label: "colbymchenry/codegraph 1.6.7 (8 tools)", shortLabel: "CodeGraph" },
  serena: { label: "oraios/serena 2.1.0 (22 LSP tools)", shortLabel: "Serena" },
  nomcp: { label: "no-mcp (baseline)", shortLabel: "no-mcp" },
};

export const PILLAR1_DATA: readonly Pillar1Row[] = [
  {
    id: "remgraph",
    label: ARM_LABELS.remgraph.label,
    shortLabel: ARM_LABELS.remgraph.shortLabel,
    isPrimary: true,
    scultaColdSec: 3.88,
    scultaIncMs: 371.1,
    scultaRamMb: 301.6,
    scultaDiskMb: 69.32,
    enterpriseColdSec: 149.6,
    enterpriseIncMs: 2149.5,
    enterpriseRamMb: 1312.5,
    enterpriseDiskMb: 2438.0,
    schemaTokens: 1556,
    toolCount: "6 tools",
  },
  {
    id: "codegraph",
    label: ARM_LABELS.codegraph.label,
    shortLabel: ARM_LABELS.codegraph.shortLabel,
    scultaColdSec: 4.46,
    scultaIncMs: 889.6,
    scultaRamMb: 807.3,
    scultaDiskMb: 40.39,
    enterpriseColdSec: 115.6,
    enterpriseIncMs: 28968.4,
    enterpriseRamMb: 5054.9,
    enterpriseDiskMb: 1239.5,
    schemaTokens: 2999,
    toolCount: "8 tools",
  },
  {
    id: "cbm",
    label: ARM_LABELS.cbm.label,
    shortLabel: ARM_LABELS.cbm.shortLabel,
    scultaColdSec: 3.59,
    scultaIncMs: 3255.2,
    scultaRamMb: 235.1,
    scultaDiskMb: 70.25,
    enterpriseColdSec: 48.15,
    enterpriseIncMs: 53158.4,
    enterpriseRamMb: 2805.2,
    enterpriseDiskMb: 1722.5,
    schemaTokens: 6380,
    toolCount: "17 tools",
  },
  {
    id: "serena",
    label: ARM_LABELS.serena.label,
    shortLabel: ARM_LABELS.serena.shortLabel,
    scultaColdSec: 14.58,
    scultaIncMs: 1876.3,
    scultaRamMb: 271.4,
    scultaDiskMb: 6.99,
    enterpriseColdSec: 202.8,
    enterpriseIncMs: 45647.7,
    enterpriseRamMb: 6095.1,
    enterpriseDiskMb: 1302.3,
    schemaTokens: 8007,
    toolCount: "22 LSP tools",
  },
  {
    id: "gitnexus",
    label: ARM_LABELS.gitnexus.label,
    shortLabel: ARM_LABELS.gitnexus.shortLabel,
    scultaColdSec: 253.3,
    scultaIncMs: 53225.1,
    scultaRamMb: 1736.5,
    scultaDiskMb: 147.9,
    enterpriseColdSec: 295.3,
    enterpriseIncMs: 243760.8,
    enterpriseRamMb: 6250.2,
    enterpriseDiskMb: 2935.7,
    schemaTokens: 16670,
    toolCount: "17 tools",
  },
  {
    id: "nomcp",
    label: ARM_LABELS.nomcp.label,
    shortLabel: ARM_LABELS.nomcp.shortLabel,
    scultaColdSec: 0,
    scultaIncMs: 0,
    scultaRamMb: 0,
    scultaDiskMb: 0,
    enterpriseColdSec: 0,
    enterpriseIncMs: 0,
    enterpriseRamMb: 0,
    enterpriseDiskMb: 0,
    schemaTokens: 0,
    toolCount: "0 MCP",
  },
];

export const PILLAR2_DATA: readonly Pillar2Row[] = [
  {
    id: "remgraph",
    label: ARM_LABELS.remgraph.label,
    shortLabel: ARM_LABELS.remgraph.shortLabel,
    isPrimary: true,
    scultaPrecision: 1.0,
    scultaRecall: 0.95,
    scultaF1: 0.97,
    scultaDriftPct: 0.0,
    scultaRecall5: 0.95,
    scultaRecall10: 1.0,
    enterprisePrecision: 0.85,
    enterpriseRecall: 0.94,
    enterpriseF1: 0.89,
    enterpriseDriftPct: 0.0,
    enterpriseRecall5: 0.85,
    enterpriseRecall10: 1.0,
  },
  {
    id: "codegraph",
    label: ARM_LABELS.codegraph.label,
    shortLabel: ARM_LABELS.codegraph.shortLabel,
    scultaPrecision: 0.95,
    scultaRecall: 1.0,
    scultaF1: 0.97,
    scultaDriftPct: 33.3,
    scultaRecall5: 0.5,
    scultaRecall10: 0.8,
    enterprisePrecision: 0.85,
    enterpriseRecall: 0.94,
    enterpriseF1: 0.89,
    enterpriseDriftPct: 33.3,
    enterpriseRecall5: 0.6,
    enterpriseRecall10: 0.77,
  },
  {
    id: "cbm",
    label: ARM_LABELS.cbm.label,
    shortLabel: ARM_LABELS.cbm.shortLabel,
    scultaPrecision: 1.0,
    scultaRecall: 0.95,
    scultaF1: 0.97,
    scultaDriftPct: 0.0,
    scultaRecall5: 0.48,
    scultaRecall10: 0.48,
    enterprisePrecision: 0.74,
    enterpriseRecall: 0.65,
    enterpriseF1: 0.69,
    enterpriseDriftPct: 0.0,
    enterpriseRecall5: 0.0,
    enterpriseRecall10: 0.0,
  },
  {
    id: "serena",
    label: ARM_LABELS.serena.label,
    shortLabel: ARM_LABELS.serena.shortLabel,
    scultaPrecision: 0.94,
    scultaRecall: 0.89,
    scultaF1: 0.92,
    scultaDriftPct: 33.3,
    scultaRecall5: 0.48,
    scultaRecall10: 0.75,
    enterprisePrecision: 0.81,
    enterpriseRecall: 0.55,
    enterpriseF1: 0.65,
    enterpriseDriftPct: 0.0,
    enterpriseRecall5: 0.18,
    enterpriseRecall10: 0.23,
  },
  {
    id: "gitnexus",
    label: ARM_LABELS.gitnexus.label,
    shortLabel: ARM_LABELS.gitnexus.shortLabel,
    scultaPrecision: 0.95,
    scultaRecall: 0.51,
    scultaF1: 0.67,
    scultaDriftPct: 33.3,
    scultaRecall5: 0.75,
    scultaRecall10: 0.75,
    enterprisePrecision: 0.69,
    enterpriseRecall: 0.94,
    enterpriseF1: 0.8,
    enterpriseDriftPct: 0.0,
    enterpriseRecall5: 0.0,
    enterpriseRecall10: 0.0,
  },
  {
    id: "nomcp",
    label: ARM_LABELS.nomcp.label,
    shortLabel: ARM_LABELS.nomcp.shortLabel,
    scultaPrecision: null,
    scultaRecall: null,
    scultaF1: null,
    scultaDriftPct: null,
    scultaRecall5: 0.62,
    scultaRecall10: 0.83,
    enterprisePrecision: null,
    enterpriseRecall: null,
    enterpriseF1: null,
    enterpriseDriftPct: null,
    enterpriseRecall5: 0.42,
    enterpriseRecall10: 0.47,
  },
];

export const BENCHMARK_TASKS: readonly BenchmarkTaskSpec[] = [
  {
    id: "sculta-t1-brep-flow",
    repo: "sculta",
    category: "Domain Flow",
    title: "Analytic STEP B-Rep export flow",
    description:
      "Trace scene/unit STEP export into analytic surface lifting and mm-scaled print STEP export across sculta-core & sculta-print.",
    results: {
      "hydrogen-high": {
        remgraph: { pass: true, tokens: 492870, turns: 13, wallSec: 51.0 },
        gitnexus: { pass: true, tokens: 1210129, turns: 19, wallSec: 96.3 },
        cbm: { pass: true, tokens: 793315, turns: 17, wallSec: 91.2 },
        codegraph: { pass: true, tokens: 1591262, turns: 20, wallSec: 82.9 },
        serena: { pass: true, tokens: 1626397, turns: 21, wallSec: 103.3 },
        nomcp: { pass: true, tokens: 1183806, turns: 19, wallSec: 77.1 },
      },
      "neon-medium": {
        remgraph: { pass: true, tokens: 91300, turns: 7, wallSec: 49.4 },
        gitnexus: { pass: true, tokens: 524582, turns: 14, wallSec: 97.3 },
        cbm: { pass: true, tokens: 421709, turns: 14, wallSec: 90.2 },
        codegraph: { pass: true, tokens: 388861, turns: 11, wallSec: 69.3 },
        serena: { pass: true, tokens: 358434, turns: 12, wallSec: 88.9 },
        nomcp: { pass: true, tokens: 214557, turns: 8, wallSec: 49.8 },
      },
    },
  },
  {
    id: "sculta-t2-render-impact",
    repo: "sculta",
    category: "Call-Graph Impact",
    title: "Upstream callers of render_quad_png_bytes",
    description:
      "Find all non-test, non-example callers across the Rust workspace calling render_quad_png_bytes.",
    results: {
      "hydrogen-high": {
        remgraph: { pass: true, tokens: 228090, turns: 9, wallSec: 32.5 },
        gitnexus: { pass: true, tokens: 307478, turns: 9, wallSec: 36.7 },
        cbm: { pass: true, tokens: 236370, turns: 9, wallSec: 38.7 },
        codegraph: { pass: true, tokens: 175031, turns: 8, wallSec: 29.8 },
        serena: { pass: true, tokens: 218153, turns: 9, wallSec: 41.0 },
        nomcp: { pass: true, tokens: 260244, turns: 10, wallSec: 37.4 },
      },
      "neon-medium": {
        remgraph: { pass: true, tokens: 55529, turns: 6, wallSec: 70.9 },
        gitnexus: { pass: true, tokens: 184411, turns: 7, wallSec: 45.0 },
        cbm: { pass: true, tokens: 159481, turns: 8, wallSec: 50.2 },
        codegraph: { pass: true, tokens: 107086, turns: 6, wallSec: 39.4 },
        serena: { pass: true, tokens: 123871, turns: 6, wallSec: 47.7 },
        nomcp: { pass: true, tokens: 121907, turns: 7, wallSec: 36.2 },
      },
    },
  },
  {
    id: "sculta-t3-nudge-edit",
    repo: "sculta",
    category: "Code Edit & Impact",
    title: "Boolean fallback / tool nudge reporting",
    description:
      "Investigate with_tool_nudge_report and tool_nudge_warning in sculta-core/src/boolean.rs and its callers.",
    results: {
      "hydrogen-high": {
        remgraph: { pass: true, tokens: 173044, turns: 8, wallSec: 39.5 },
        gitnexus: { pass: true, tokens: 252805, turns: 9, wallSec: 71.7 },
        cbm: { pass: true, tokens: 341256, turns: 12, wallSec: 63.6 },
        codegraph: { pass: true, tokens: 288967, turns: 12, wallSec: 175.0 },
        serena: { pass: true, tokens: 238282, turns: 9, wallSec: 158.6 },
        nomcp: { pass: true, tokens: 216627, turns: 10, wallSec: 43.3 },
      },
      "neon-medium": {
        remgraph: { pass: true, tokens: 71523, turns: 7, wallSec: 70.1 },
        gitnexus: { pass: true, tokens: 246042, turns: 9, wallSec: 64.5 },
        cbm: { pass: true, tokens: 216136, turns: 10, wallSec: 70.8 },
        codegraph: { pass: true, tokens: 161608, turns: 8, wallSec: 72.1 },
        serena: { pass: true, tokens: 269623, turns: 11, wallSec: 79.3 },
        nomcp: { pass: true, tokens: 173343, turns: 8, wallSec: 51.1 },
      },
    },
  },
  {
    id: "sculta-t4-print-dfm-flow",
    repo: "sculta",
    category: "Domain Flow",
    title: "3D printing audit, orientation & 3MF export",
    description:
      "Trace printability check, build plate auto-orientation, and 3MF export workflow in sculta-print.",
    results: {
      "hydrogen-high": {
        remgraph: { pass: true, tokens: 386443, turns: 11, wallSec: 42.8 },
        gitnexus: { pass: true, tokens: 1047252, turns: 17, wallSec: 60.0 },
        cbm: { pass: true, tokens: 839438, turns: 13, wallSec: 73.0 },
        codegraph: { pass: true, tokens: 824630, turns: 15, wallSec: 60.3 },
        serena: { pass: true, tokens: 736794, turns: 13, wallSec: 81.0 },
        nomcp: { pass: true, tokens: 442212, turns: 5, wallSec: 25.6 },
      },
      "neon-medium": {
        remgraph: { pass: true, tokens: 104582, turns: 7, wallSec: 46.5 },
        gitnexus: { pass: true, tokens: 425707, turns: 11, wallSec: 114.2 },
        cbm: { pass: true, tokens: 227279, turns: 7, wallSec: 56.2 },
        codegraph: { pass: true, tokens: 187834, turns: 7, wallSec: 55.7 },
        serena: { pass: true, tokens: 249936, turns: 10, wallSec: 69.9 },
        nomcp: { pass: true, tokens: 377733, turns: 5, wallSec: 34.0 },
      },
    },
  },
  {
    id: "sculta-t5-cnc-cad-domain",
    repo: "sculta",
    category: "Domain Terminology",
    title: "CNC DFM audit, STEP import & ISO tolerance fit",
    description:
      "Locate CNC machining audit, STEP file import, ISO tolerance fit in sculta-cad, and the MCP dispatcher exposing them.",
    results: {
      "hydrogen-high": {
        remgraph: { pass: true, tokens: 225759, turns: 9, wallSec: 32.5 },
        gitnexus: { pass: true, tokens: 610413, turns: 16, wallSec: 54.9 },
        cbm: { pass: true, tokens: 350263, turns: 10, wallSec: 40.2 },
        codegraph: { pass: true, tokens: 241929, turns: 8, wallSec: 30.4 },
        serena: { pass: true, tokens: 171112, turns: 8, wallSec: 33.3 },
        nomcp: { pass: true, tokens: 161460, turns: 7, wallSec: 24.9 },
      },
      "neon-medium": {
        remgraph: { pass: true, tokens: 62403, turns: 6, wallSec: 35.4 },
        gitnexus: { pass: true, tokens: 285774, turns: 8, wallSec: 61.0 },
        cbm: { pass: true, tokens: 211022, turns: 8, wallSec: 46.7 },
        codegraph: { pass: true, tokens: 125787, turns: 6, wallSec: 30.9 },
        serena: { pass: true, tokens: 106370, turns: 6, wallSec: 38.3 },
        nomcp: { pass: true, tokens: 140243, turns: 4, wallSec: 30.7 },
      },
    },
  },
  {
    id: "sculta-t6-mcp-guard-flow",
    repo: "sculta",
    category: "Architecture Flow",
    title: "MCP tool dispatch & filesystem root guard",
    description:
      "Trace MCP tool dispatch and filesystem root guard in sculta-mcp plus the headless worker handler in sculta-server.",
    results: {
      "hydrogen-high": {
        remgraph: { pass: true, tokens: 251313, turns: 9, wallSec: 28.5 },
        gitnexus: { pass: true, tokens: 955700, turns: 16, wallSec: 74.3 },
        cbm: { pass: true, tokens: 718069, turns: 15, wallSec: 72.8 },
        codegraph: { pass: true, tokens: 1040354, turns: 15, wallSec: 70.6 },
        serena: { pass: true, tokens: 658028, turns: 17, wallSec: 75.8 },
        nomcp: { pass: true, tokens: 694894, turns: 14, wallSec: 57.3 },
      },
      "neon-medium": {
        remgraph: { pass: true, tokens: 67414, turns: 6, wallSec: 37.7 },
        gitnexus: { pass: true, tokens: 502781, turns: 11, wallSec: 79.4 },
        cbm: { pass: true, tokens: 330953, turns: 10, wallSec: 72.0 },
        codegraph: { pass: true, tokens: 262028, turns: 9, wallSec: 51.3 },
        serena: { pass: true, tokens: 244578, turns: 10, wallSec: 63.7 },
        nomcp: { pass: true, tokens: 198361, turns: 5, wallSec: 35.5 },
      },
    },
  },
  {
    id: "enterprise-t1-payment-checkout",
    repo: "enterprise",
    category: "Business Flow",
    title: "Payment checkout (buy course / pay for plan)",
    description:
      "Trace HTTP controller -> commercial proof verification -> payment intent creation -> hosted provider checkout.",
    results: {
      "hydrogen-high": {
        remgraph: { pass: true, tokens: 250211, turns: 9, wallSec: 30.8 },
        gitnexus: { pass: true, tokens: 1100753, turns: 18, wallSec: 85.9 },
        cbm: { pass: true, tokens: 754395, turns: 15, wallSec: 71.9 },
        codegraph: { pass: true, tokens: 1017112, turns: 16, wallSec: 73.6 },
        serena: { pass: true, tokens: 616297, turns: 14, wallSec: 91.6 },
        nomcp: { pass: true, tokens: 2610612, turns: 37, wallSec: 210.9 },
      },
      "neon-medium": {
        remgraph: { pass: true, tokens: 63291, turns: 5, wallSec: 29.9 },
        gitnexus: { pass: true, tokens: 362750, turns: 11, wallSec: 73.1 },
        cbm: { pass: true, tokens: 371078, turns: 10, wallSec: 68.6 },
        codegraph: { pass: true, tokens: 395599, turns: 11, wallSec: 73.8 },
        serena: { pass: true, tokens: 331453, turns: 11, wallSec: 67.8 },
        nomcp: { pass: true, tokens: 208195, turns: 9, wallSec: 54.1 },
      },
    },
  },
  {
    id: "enterprise-t2-creator-fact-impact",
    repo: "enterprise",
    category: "Call-Graph Impact",
    title: "Cross-service callers of createCreatorPlatformOwnerFact",
    description:
      "Upstream caller/impact analysis across the 2.49M LOC monorepo for createCreatorPlatformOwnerFact.",
    results: {
      "hydrogen-high": {
        remgraph: { pass: true, tokens: 613787, turns: 15, wallSec: 61.6 },
        gitnexus: { pass: true, tokens: 532249, turns: 13, wallSec: 45.7 },
        cbm: { pass: true, tokens: 297860, turns: 9, wallSec: 47.8 },
        codegraph: { pass: true, tokens: 616086, turns: 12, wallSec: 56.6 },
        serena: { pass: true, tokens: 226488, turns: 8, wallSec: 49.0 },
        nomcp: { pass: true, tokens: 368667, turns: 10, wallSec: 36.0 },
      },
      "neon-medium": {
        remgraph: { pass: true, tokens: 49543, turns: 4, wallSec: 28.0 },
        gitnexus: { pass: true, tokens: 227395, turns: 7, wallSec: 40.6 },
        cbm: { pass: true, tokens: 204338, turns: 8, wallSec: 53.1 },
        codegraph: { pass: true, tokens: 141658, turns: 6, wallSec: 45.1 },
        serena: { pass: true, tokens: 170429, turns: 7, wallSec: 71.3 },
        nomcp: { pass: true, tokens: 120933, turns: 5, wallSec: 37.1 },
      },
    },
  },
  {
    id: "enterprise-t3-virus-scan-domain",
    repo: "enterprise",
    category: "Domain Terminology",
    title: "Uploaded file virus scan & ClamAV scanner",
    description:
      "Find the resource ingestion virus-scan activity handler and ClamAV malware scanner implementation class + method.",
    results: {
      "hydrogen-high": {
        remgraph: { pass: true, tokens: 252021, turns: 9, wallSec: 27.4 },
        gitnexus: { pass: true, tokens: 543918, turns: 11, wallSec: 36.6 },
        cbm: { pass: true, tokens: 448813, turns: 12, wallSec: 50.4 },
        codegraph: { pass: true, tokens: 435213, turns: 10, wallSec: 32.2 },
        serena: { pass: true, tokens: 522102, turns: 10, wallSec: 78.5 },
        nomcp: { pass: true, tokens: 494048, turns: 13, wallSec: 42.4 },
      },
      "neon-medium": {
        remgraph: { pass: true, tokens: 63526, turns: 5, wallSec: 32.9 },
        gitnexus: { pass: true, tokens: 262868, turns: 9, wallSec: 47.3 },
        cbm: { pass: true, tokens: 202036, turns: 7, wallSec: 43.7 },
        codegraph: { pass: true, tokens: 172067, turns: 6, wallSec: 36.1 },
        serena: { pass: true, tokens: 293772, turns: 10, wallSec: 81.9 },
        nomcp: { pass: true, tokens: 185584, turns: 8, wallSec: 46.1 },
      },
    },
  },
  {
    id: "enterprise-t4-lesson-approval-flow",
    repo: "enterprise",
    category: "Business Flow",
    title: "Approve lesson & publish lesson workflow",
    description:
      "Trace lesson review approval and academic publication across lesson-studio-service and academic-service.",
    results: {
      "hydrogen-high": {
        remgraph: { pass: true, tokens: 327320, turns: 10, wallSec: 36.3 },
        gitnexus: { pass: true, tokens: 1346672, turns: 17, wallSec: 79.5 },
        cbm: { pass: true, tokens: 790075, turns: 15, wallSec: 77.5 },
        codegraph: { pass: true, tokens: 456655, turns: 11, wallSec: 58.3 },
        serena: { pass: true, tokens: 1274420, turns: 19, wallSec: 129.3 },
        nomcp: { pass: true, tokens: 894022, turns: 18, wallSec: 69.8 },
      },
      "neon-medium": {
        remgraph: { pass: true, tokens: 70105, turns: 5, wallSec: 34.4 },
        gitnexus: { pass: true, tokens: 383514, turns: 10, wallSec: 70.7 },
        cbm: { pass: true, tokens: 207028, turns: 7, wallSec: 48.6 },
        codegraph: { pass: true, tokens: 224570, turns: 7, wallSec: 47.9 },
        serena: { pass: true, tokens: 243487, turns: 8, wallSec: 71.8 },
        nomcp: { pass: true, tokens: 151970, turns: 6, wallSec: 42.5 },
      },
    },
  },
  {
    id: "enterprise-t5-slug-edit-impact",
    repo: "enterprise",
    category: "Code Edit & Impact",
    title: "Onboarding slug validation & suggestions",
    description:
      "Locate isValidOnboardingSlug and deriveSlugSuggestions in packages/shared and analyze downstream consumers.",
    results: {
      "hydrogen-high": {
        remgraph: { pass: true, tokens: 480575, turns: 13, wallSec: 54.3 },
        gitnexus: { pass: true, tokens: 336034, turns: 9, wallSec: 48.3 },
        cbm: { pass: true, tokens: 520114, turns: 14, wallSec: 82.2 },
        codegraph: { pass: true, tokens: 333512, turns: 9, wallSec: 44.9 },
        serena: { pass: true, tokens: 417579, turns: 13, wallSec: 74.6 },
        nomcp: { pass: true, tokens: 282301, turns: 10, wallSec: 46.1 },
      },
      "neon-medium": {
        remgraph: { pass: true, tokens: 97944, turns: 7, wallSec: 54.9 },
        gitnexus: { pass: true, tokens: 150305, turns: 5, wallSec: 32.2 },
        cbm: { pass: true, tokens: 184440, turns: 7, wallSec: 43.9 },
        codegraph: { pass: true, tokens: 116712, turns: 5, wallSec: 26.4 },
        serena: { pass: true, tokens: 148392, turns: 6, wallSec: 48.1 },
        nomcp: { pass: true, tokens: 164845, turns: 7, wallSec: 48.5 },
      },
    },
  },
  {
    id: "enterprise-t6-webhook-entitlement",
    repo: "enterprise",
    category: "Business Flow",
    title: "PayOS webhook settlement & course unlock",
    description:
      "Trace payment confirmation callback (PayOS webhook settlement) and unlock-course entitlement grant in payment-service.",
    results: {
      "hydrogen-high": {
        remgraph: { pass: true, tokens: 371754, turns: 11, wallSec: 37.7 },
        gitnexus: { pass: true, tokens: 2051821, turns: 23, wallSec: 105.8 },
        cbm: { pass: true, tokens: 1183072, turns: 19, wallSec: 88.4 },
        codegraph: { pass: true, tokens: 2126220, turns: 25, wallSec: 95.4 },
        serena: { pass: true, tokens: 1328660, turns: 20, wallSec: 97.7 },
        nomcp: { pass: true, tokens: 937335, turns: 18, wallSec: 64.8 },
      },
      "neon-medium": {
        remgraph: { pass: true, tokens: 123448, turns: 8, wallSec: 57.5 },
        gitnexus: { pass: true, tokens: 392169, turns: 11, wallSec: 73.2 },
        cbm: { pass: true, tokens: 371379, turns: 10, wallSec: 83.5 },
        codegraph: { pass: false, tokens: 406334, turns: 10, wallSec: 61.4 },
        serena: { pass: false, tokens: 529921, turns: 13, wallSec: 81.7 },
        nomcp: { pass: true, tokens: 315031, turns: 11, wallSec: 62.3 },
      },
    },
  },
];

const HYDROGEN_TOTALS: ArmAgentRow[] = [
  {
    id: "remgraph",
    label: ARM_LABELS.remgraph.label,
    shortLabel: ARM_LABELS.remgraph.shortLabel,
    isPrimary: true,
    passCount: 12,
    totalTasks: 12,
    passRate: "12/12",
    scultaTokens: 1757519,
    enterpriseTokens: 2295668,
    totalTokens: 4053187,
    uncachedTokens: 664524,
    thinkingTokens: 27754,
    avgTurns: 10.5,
    wallSec: 474.9,
    deltaPct: -52.6,
    deltaVsNoMcp: "−52.6%",
  },
  {
    id: "cbm",
    label: ARM_LABELS.cbm.label,
    shortLabel: ARM_LABELS.cbm.shortLabel,
    passCount: 12,
    totalTasks: 12,
    passRate: "12/12",
    scultaTokens: 3278711,
    enterpriseTokens: 3994329,
    totalTokens: 7273040,
    uncachedTokens: 958946,
    thinkingTokens: 43509,
    avgTurns: 13.33,
    wallSec: 797.7,
    deltaPct: -14.9,
    deltaVsNoMcp: "−14.9%",
  },
  {
    id: "serena",
    label: ARM_LABELS.serena.label,
    shortLabel: ARM_LABELS.serena.shortLabel,
    passCount: 12,
    totalTasks: 12,
    passRate: "12/12",
    scultaTokens: 3648766,
    enterpriseTokens: 4385546,
    totalTokens: 8034312,
    uncachedTokens: 1001766,
    thinkingTokens: 49128,
    avgTurns: 13.42,
    wallSec: 1013.5,
    deltaPct: -6.0,
    deltaVsNoMcp: "−6.0%",
  },
  {
    id: "nomcp",
    label: ARM_LABELS.nomcp.label,
    shortLabel: ARM_LABELS.nomcp.shortLabel,
    passCount: 12,
    totalTasks: 12,
    passRate: "12/12",
    scultaTokens: 2959243,
    enterpriseTokens: 5586985,
    totalTokens: 8546228,
    uncachedTokens: 1058343,
    thinkingTokens: 48612,
    avgTurns: 14.25,
    wallSec: 735.6,
    deltaPct: 0.0,
    deltaVsNoMcp: "0.0% (baseline)",
  },
  {
    id: "codegraph",
    label: ARM_LABELS.codegraph.label,
    shortLabel: ARM_LABELS.codegraph.shortLabel,
    passCount: 12,
    totalTasks: 12,
    passRate: "12/12",
    scultaTokens: 4162173,
    enterpriseTokens: 4984798,
    totalTokens: 9146971,
    uncachedTokens: 1048154,
    thinkingTokens: 44810,
    avgTurns: 13.42,
    wallSec: 810.0,
    deltaPct: 7.0,
    deltaVsNoMcp: "+7.0%",
  },
  {
    id: "gitnexus",
    label: ARM_LABELS.gitnexus.label,
    shortLabel: ARM_LABELS.gitnexus.shortLabel,
    passCount: 12,
    totalTasks: 12,
    passRate: "12/12",
    scultaTokens: 4383777,
    enterpriseTokens: 5911447,
    totalTokens: 10295224,
    uncachedTokens: 1179861,
    thinkingTokens: 48516,
    avgTurns: 14.75,
    wallSec: 795.7,
    deltaPct: 20.5,
    deltaVsNoMcp: "+20.5%",
  },
];

const HYDROGEN_SCULTA: RepoArmMetrics[] = [
  {
    id: "remgraph",
    label: ARM_LABELS.remgraph.label,
    shortLabel: ARM_LABELS.remgraph.shortLabel,
    isPrimary: true,
    passRate: "6/6",
    fullTokens: 1757519,
    uncachedTokens: 311475,
    thinkingTokens: 13850,
    avgTurns: 9.83,
    mcpCalls: 74,
    builtinCalls: 17,
    adoptionPct: "81.3%",
    wallSec: 226.8,
    deltaPct: -40.6,
    deltaVsNoMcp: "−40.6%",
  },
  {
    id: "nomcp",
    label: ARM_LABELS.nomcp.label,
    shortLabel: ARM_LABELS.nomcp.shortLabel,
    passRate: "6/6",
    fullTokens: 2959243,
    uncachedTokens: 488173,
    thinkingTokens: 18388,
    avgTurns: 10.83,
    mcpCalls: 0,
    builtinCalls: 101,
    adoptionPct: "0.0%",
    wallSec: 265.6,
    deltaPct: 0.0,
    deltaVsNoMcp: "0.0%",
  },
  {
    id: "cbm",
    label: ARM_LABELS.cbm.label,
    shortLabel: ARM_LABELS.cbm.shortLabel,
    passRate: "6/6",
    fullTokens: 3278711,
    uncachedTokens: 466006,
    thinkingTokens: 22452,
    avgTurns: 12.67,
    mcpCalls: 165,
    builtinCalls: 24,
    adoptionPct: "87.3%",
    wallSec: 379.5,
    deltaPct: 10.8,
    deltaVsNoMcp: "+10.8%",
  },
  {
    id: "serena",
    label: ARM_LABELS.serena.label,
    shortLabel: ARM_LABELS.serena.shortLabel,
    passRate: "6/6",
    fullTokens: 3648766,
    uncachedTokens: 462150,
    thinkingTokens: 22837,
    avgTurns: 12.83,
    mcpCalls: 134,
    builtinCalls: 47,
    adoptionPct: "74.0%",
    wallSec: 492.8,
    deltaPct: 23.3,
    deltaVsNoMcp: "+23.3%",
  },
  {
    id: "codegraph",
    label: ARM_LABELS.codegraph.label,
    shortLabel: ARM_LABELS.codegraph.shortLabel,
    passRate: "6/6",
    fullTokens: 4162173,
    uncachedTokens: 513590,
    thinkingTokens: 22134,
    avgTurns: 13.0,
    mcpCalls: 137,
    builtinCalls: 12,
    adoptionPct: "91.9%",
    wallSec: 449.1,
    deltaPct: 40.6,
    deltaVsNoMcp: "+40.6%",
  },
  {
    id: "gitnexus",
    label: ARM_LABELS.gitnexus.label,
    shortLabel: ARM_LABELS.gitnexus.shortLabel,
    passRate: "6/6",
    fullTokens: 4383777,
    uncachedTokens: 528455,
    thinkingTokens: 24368,
    avgTurns: 14.33,
    mcpCalls: 66,
    builtinCalls: 93,
    adoptionPct: "41.5%",
    wallSec: 393.9,
    deltaPct: 48.1,
    deltaVsNoMcp: "+48.1%",
  },
];

const HYDROGEN_ENTERPRISE: RepoArmMetrics[] = [
  {
    id: "remgraph",
    label: ARM_LABELS.remgraph.label,
    shortLabel: ARM_LABELS.remgraph.shortLabel,
    isPrimary: true,
    passRate: "6/6",
    fullTokens: 2295668,
    uncachedTokens: 353049,
    thinkingTokens: 13904,
    avgTurns: 11.17,
    mcpCalls: 66,
    builtinCalls: 19,
    adoptionPct: "77.6%",
    wallSec: 248.1,
    deltaPct: -58.9,
    deltaVsNoMcp: "−58.9%",
  },
  {
    id: "cbm",
    label: ARM_LABELS.cbm.label,
    shortLabel: ARM_LABELS.cbm.shortLabel,
    passRate: "6/6",
    fullTokens: 3994329,
    uncachedTokens: 492940,
    thinkingTokens: 21057,
    avgTurns: 14.0,
    mcpCalls: 149,
    builtinCalls: 36,
    adoptionPct: "80.5%",
    wallSec: 418.2,
    deltaPct: -28.5,
    deltaVsNoMcp: "−28.5%",
  },
  {
    id: "serena",
    label: ARM_LABELS.serena.label,
    shortLabel: ARM_LABELS.serena.shortLabel,
    passRate: "6/6",
    fullTokens: 4385546,
    uncachedTokens: 539616,
    thinkingTokens: 26291,
    avgTurns: 14.0,
    mcpCalls: 123,
    builtinCalls: 33,
    adoptionPct: "78.8%",
    wallSec: 520.7,
    deltaPct: -21.5,
    deltaVsNoMcp: "−21.5%",
  },
  {
    id: "codegraph",
    label: ARM_LABELS.codegraph.label,
    shortLabel: ARM_LABELS.codegraph.shortLabel,
    passRate: "6/6",
    fullTokens: 4984798,
    uncachedTokens: 534564,
    thinkingTokens: 22676,
    avgTurns: 13.83,
    mcpCalls: 160,
    builtinCalls: 17,
    adoptionPct: "90.4%",
    wallSec: 360.9,
    deltaPct: -10.8,
    deltaVsNoMcp: "−10.8%",
  },
  {
    id: "nomcp",
    label: ARM_LABELS.nomcp.label,
    shortLabel: ARM_LABELS.nomcp.shortLabel,
    passRate: "6/6",
    fullTokens: 5586985,
    uncachedTokens: 570170,
    thinkingTokens: 30224,
    avgTurns: 17.67,
    mcpCalls: 0,
    builtinCalls: 181,
    adoptionPct: "0.0%",
    wallSec: 470.0,
    deltaPct: 0.0,
    deltaVsNoMcp: "0.0%",
  },
  {
    id: "gitnexus",
    label: ARM_LABELS.gitnexus.label,
    shortLabel: ARM_LABELS.gitnexus.shortLabel,
    passRate: "6/6",
    fullTokens: 5911447,
    uncachedTokens: 651406,
    thinkingTokens: 24148,
    avgTurns: 15.17,
    mcpCalls: 99,
    builtinCalls: 91,
    adoptionPct: "52.1%",
    wallSec: 401.8,
    deltaPct: 5.8,
    deltaVsNoMcp: "+5.8%",
  },
];

const NEON_TOTALS: ArmAgentRow[] = [
  {
    id: "remgraph",
    label: ARM_LABELS.remgraph.label,
    shortLabel: ARM_LABELS.remgraph.shortLabel,
    isPrimary: true,
    passCount: 12,
    totalTasks: 12,
    passRate: "12/12",
    scultaTokens: 452751,
    enterpriseTokens: 467857,
    totalTokens: 920608,
    uncachedTokens: 235582,
    thinkingTokens: 17468,
    avgTurns: 6.08,
    wallSec: 547.7,
    deltaPct: -61.2,
    deltaVsNoMcp: "−61.2%",
  },
  {
    id: "nomcp",
    label: ARM_LABELS.nomcp.label,
    shortLabel: ARM_LABELS.nomcp.shortLabel,
    passCount: 12,
    totalTasks: 12,
    passRate: "12/12",
    scultaTokens: 1226144,
    enterpriseTokens: 1146558,
    totalTokens: 2372702,
    uncachedTokens: 581412,
    thinkingTokens: 15900,
    avgTurns: 6.92,
    wallSec: 527.8,
    deltaPct: 0.0,
    deltaVsNoMcp: "0.0% (baseline)",
  },
  {
    id: "codegraph",
    label: ARM_LABELS.codegraph.label,
    shortLabel: ARM_LABELS.codegraph.shortLabel,
    passCount: 11,
    totalTasks: 12,
    passRate: "11/12",
    scultaTokens: 1233204,
    enterpriseTokens: 1456940,
    totalTokens: 2690144,
    uncachedTokens: 547510,
    thinkingTokens: 21354,
    avgTurns: 7.67,
    wallSec: 609.5,
    deltaPct: 13.4,
    deltaVsNoMcp: "+13.4%",
  },
  {
    id: "serena",
    label: ARM_LABELS.serena.label,
    shortLabel: ARM_LABELS.serena.shortLabel,
    passCount: 11,
    totalTasks: 12,
    passRate: "11/12",
    scultaTokens: 1352812,
    enterpriseTokens: 1717454,
    totalTokens: 3070266,
    uncachedTokens: 563765,
    thinkingTokens: 25713,
    avgTurns: 9.17,
    wallSec: 810.1,
    deltaPct: 29.4,
    deltaVsNoMcp: "+29.4%",
  },
  {
    id: "cbm",
    label: ARM_LABELS.cbm.label,
    shortLabel: ARM_LABELS.cbm.shortLabel,
    passCount: 12,
    totalTasks: 12,
    passRate: "12/12",
    scultaTokens: 1566580,
    enterpriseTokens: 1540299,
    totalTokens: 3106879,
    uncachedTokens: 642514,
    thinkingTokens: 21804,
    avgTurns: 8.83,
    wallSec: 727.4,
    deltaPct: 30.9,
    deltaVsNoMcp: "+30.9%",
  },
  {
    id: "gitnexus",
    label: ARM_LABELS.gitnexus.label,
    shortLabel: ARM_LABELS.gitnexus.shortLabel,
    passCount: 12,
    totalTasks: 12,
    passRate: "12/12",
    scultaTokens: 2169297,
    enterpriseTokens: 1779001,
    totalTokens: 3948298,
    uncachedTokens: 691354,
    thinkingTokens: 24305,
    avgTurns: 9.42,
    wallSec: 798.5,
    deltaPct: 66.4,
    deltaVsNoMcp: "+66.4%",
  },
];

const NEON_SCULTA: RepoArmMetrics[] = [
  {
    id: "remgraph",
    label: ARM_LABELS.remgraph.label,
    shortLabel: ARM_LABELS.remgraph.shortLabel,
    isPrimary: true,
    passRate: "6/6",
    fullTokens: 452751,
    uncachedTokens: 113730,
    thinkingTokens: 9097,
    avgTurns: 6.5,
    mcpCalls: 35,
    builtinCalls: 5,
    adoptionPct: "87.5%",
    wallSec: 310.0,
    deltaPct: -63.1,
    deltaVsNoMcp: "−63.1%",
  },
  {
    id: "nomcp",
    label: ARM_LABELS.nomcp.label,
    shortLabel: ARM_LABELS.nomcp.shortLabel,
    passRate: "6/6",
    fullTokens: 1226144,
    uncachedTokens: 330398,
    thinkingTokens: 7424,
    avgTurns: 6.17,
    mcpCalls: 0,
    builtinCalls: 53,
    adoptionPct: "0.0%",
    wallSec: 237.3,
    deltaPct: 0.0,
    deltaVsNoMcp: "0.0%",
  },
  {
    id: "codegraph",
    label: ARM_LABELS.codegraph.label,
    shortLabel: ARM_LABELS.codegraph.shortLabel,
    passRate: "6/6",
    fullTokens: 1233204,
    uncachedTokens: 262375,
    thinkingTokens: 11895,
    avgTurns: 7.83,
    mcpCalls: 65,
    builtinCalls: 4,
    adoptionPct: "94.2%",
    wallSec: 318.7,
    deltaPct: 0.6,
    deltaVsNoMcp: "+0.6%",
  },
  {
    id: "serena",
    label: ARM_LABELS.serena.label,
    shortLabel: ARM_LABELS.serena.shortLabel,
    passRate: "6/6",
    fullTokens: 1352812,
    uncachedTokens: 267513,
    thinkingTokens: 13552,
    avgTurns: 9.17,
    mcpCalls: 71,
    builtinCalls: 23,
    adoptionPct: "75.5%",
    wallSec: 387.6,
    deltaPct: 10.3,
    deltaVsNoMcp: "+10.3%",
  },
  {
    id: "cbm",
    label: ARM_LABELS.cbm.label,
    shortLabel: ARM_LABELS.cbm.shortLabel,
    passRate: "6/6",
    fullTokens: 1566580,
    uncachedTokens: 329005,
    thinkingTokens: 11597,
    avgTurns: 9.5,
    mcpCalls: 90,
    builtinCalls: 11,
    adoptionPct: "89.1%",
    wallSec: 385.9,
    deltaPct: 27.8,
    deltaVsNoMcp: "+27.8%",
  },
  {
    id: "gitnexus",
    label: ARM_LABELS.gitnexus.label,
    shortLabel: ARM_LABELS.gitnexus.shortLabel,
    passRate: "6/6",
    fullTokens: 2169297,
    uncachedTokens: 368800,
    thinkingTokens: 14833,
    avgTurns: 10.0,
    mcpCalls: 59,
    builtinCalls: 43,
    adoptionPct: "57.8%",
    wallSec: 461.4,
    deltaPct: 76.9,
    deltaVsNoMcp: "+76.9%",
  },
];

const NEON_ENTERPRISE: RepoArmMetrics[] = [
  {
    id: "remgraph",
    label: ARM_LABELS.remgraph.label,
    shortLabel: ARM_LABELS.remgraph.shortLabel,
    isPrimary: true,
    passRate: "6/6",
    fullTokens: 467857,
    uncachedTokens: 121852,
    thinkingTokens: 8371,
    avgTurns: 5.67,
    mcpCalls: 27,
    builtinCalls: 6,
    adoptionPct: "81.8%",
    wallSec: 237.7,
    deltaPct: -59.2,
    deltaVsNoMcp: "−59.2%",
  },
  {
    id: "nomcp",
    label: ARM_LABELS.nomcp.label,
    shortLabel: ARM_LABELS.nomcp.shortLabel,
    passRate: "6/6",
    fullTokens: 1146558,
    uncachedTokens: 251014,
    thinkingTokens: 8476,
    avgTurns: 7.67,
    mcpCalls: 0,
    builtinCalls: 46,
    adoptionPct: "0.0%",
    wallSec: 290.5,
    deltaPct: 0.0,
    deltaVsNoMcp: "0.0%",
  },
  {
    id: "codegraph",
    label: ARM_LABELS.codegraph.label,
    shortLabel: ARM_LABELS.codegraph.shortLabel,
    passRate: "5/6",
    fullTokens: 1456940,
    uncachedTokens: 285135,
    thinkingTokens: 9459,
    avgTurns: 7.5,
    mcpCalls: 47,
    builtinCalls: 4,
    adoptionPct: "92.2%",
    wallSec: 290.8,
    deltaPct: 27.1,
    deltaVsNoMcp: "+27.1%",
  },
  {
    id: "cbm",
    label: ARM_LABELS.cbm.label,
    shortLabel: ARM_LABELS.cbm.shortLabel,
    passRate: "6/6",
    fullTokens: 1540299,
    uncachedTokens: 313509,
    thinkingTokens: 10207,
    avgTurns: 8.17,
    mcpCalls: 61,
    builtinCalls: 10,
    adoptionPct: "85.9%",
    wallSec: 341.5,
    deltaPct: 34.3,
    deltaVsNoMcp: "+34.3%",
  },
  {
    id: "serena",
    label: ARM_LABELS.serena.label,
    shortLabel: ARM_LABELS.serena.shortLabel,
    passRate: "5/6",
    fullTokens: 1717454,
    uncachedTokens: 296252,
    thinkingTokens: 12161,
    avgTurns: 9.17,
    mcpCalls: 69,
    builtinCalls: 7,
    adoptionPct: "90.8%",
    wallSec: 422.5,
    deltaPct: 49.8,
    deltaVsNoMcp: "+49.8%",
  },
  {
    id: "gitnexus",
    label: ARM_LABELS.gitnexus.label,
    shortLabel: ARM_LABELS.gitnexus.shortLabel,
    passRate: "6/6",
    fullTokens: 1779001,
    uncachedTokens: 322554,
    thinkingTokens: 9472,
    avgTurns: 8.83,
    mcpCalls: 51,
    builtinCalls: 21,
    adoptionPct: "70.8%",
    wallSec: 337.1,
    deltaPct: 55.2,
    deltaVsNoMcp: "+55.2%",
  },
];

function buildMatrixRows(
  model: BenchmarkModelId,
  labels: {
    total12: string;
    scultaAgent: string;
    enterpriseAgent: string;
    edgeF1Sculta: string;
    edgeF1Enterprise: string;
    recall10: string;
    postEditDrift: string;
    coldIndex: string;
    incSync: string;
    peakRam: string;
    mcpSchema: string;
  },
): Array<{ metric: string; cells: Record<ArmId, MatrixCell> }> {
  const isHydrogen = model === "hydrogen-high";
  return [
    {
      metric: labels.total12,
      cells: isHydrogen
        ? {
            remgraph: { text: "12/12 · −52.6% (4.05M)", tone: "best" },
            nomcp: { text: "12/12 · 0.0% (8.55M)" },
            cbm: { text: "12/12 · −14.9% (7.27M)" },
            serena: { text: "12/12 · −6.0% (8.03M)" },
            codegraph: { text: "12/12 · +7.0% (9.15M)" },
            gitnexus: { text: "12/12 · +20.5% (10.30M)", tone: "worst" },
          }
        : {
            remgraph: { text: "12/12 · −61.2% (0.92M)", tone: "best" },
            nomcp: { text: "12/12 · 0.0% (2.37M)" },
            cbm: { text: "12/12 · +30.9% (3.11M)" },
            serena: { text: "11/12 · +29.4% (3.07M)", tone: "worst" },
            codegraph: { text: "11/12 · +13.4% (2.69M)", tone: "worst" },
            gitnexus: { text: "12/12 · +66.4% (3.95M)", tone: "worst" },
          },
    },
    {
      metric: labels.scultaAgent,
      cells: isHydrogen
        ? {
            remgraph: { text: "6/6 · −40.6% · 9.8T · 226.8s", tone: "best" },
            nomcp: { text: "6/6 · 0.0% · 10.8T · 265.6s" },
            cbm: { text: "6/6 · +10.8% · 12.7T · 379.5s" },
            serena: { text: "6/6 · +23.3% · 12.8T · 492.8s" },
            codegraph: { text: "6/6 · +40.6% · 13.0T · 449.1s" },
            gitnexus: { text: "6/6 · +48.1% · 14.3T · 393.9s", tone: "worst" },
          }
        : {
            remgraph: { text: "6/6 · −63.1% · 6.5T · 310.0s", tone: "best" },
            nomcp: { text: "6/6 · 0.0% · 6.2T · 237.3s" },
            cbm: { text: "6/6 · +27.8% · 9.5T · 385.9s" },
            serena: { text: "6/6 · +10.3% · 9.2T · 387.6s" },
            codegraph: { text: "6/6 · +0.6% · 7.8T · 318.7s" },
            gitnexus: { text: "6/6 · +76.9% · 10.0T · 461.4s", tone: "worst" },
          },
    },
    {
      metric: labels.enterpriseAgent,
      cells: isHydrogen
        ? {
            remgraph: { text: "6/6 · −58.9% · 11.2T · 248.1s", tone: "best" },
            nomcp: { text: "6/6 · 0.0% · 17.7T · 470.0s" },
            cbm: { text: "6/6 · −28.5% · 14.0T · 418.2s" },
            serena: { text: "6/6 · −21.5% · 14.0T · 520.7s" },
            codegraph: { text: "6/6 · −10.8% · 13.8T · 360.9s" },
            gitnexus: { text: "6/6 · +5.8% · 15.2T · 401.8s", tone: "worst" },
          }
        : {
            remgraph: { text: "6/6 · −59.2% · 5.7T · 237.7s", tone: "best" },
            nomcp: { text: "6/6 · 0.0% · 7.7T · 290.5s" },
            cbm: { text: "6/6 · +34.3% · 8.2T · 341.5s" },
            serena: { text: "5/6 · +49.8% · 9.2T · 422.5s", tone: "worst" },
            codegraph: { text: "5/6 · +27.1% · 7.5T · 290.8s", tone: "worst" },
            gitnexus: { text: "6/6 · +55.2% · 8.8T · 337.1s", tone: "worst" },
          },
    },
    {
      metric: labels.edgeF1Sculta,
      cells: {
        remgraph: { text: "0.97 (P 1.00 / R 0.95)", tone: "best" },
        nomcp: { text: "—" },
        cbm: { text: "0.97 (P 1.00 / R 0.95)", tone: "best" },
        serena: { text: "0.92 (P 0.94 / R 0.89)" },
        codegraph: { text: "0.97 (P 0.95 / R 1.00)", tone: "best" },
        gitnexus: { text: "0.67 (P 0.95 / R 0.51)", tone: "worst" },
      },
    },
    {
      metric: labels.edgeF1Enterprise,
      cells: {
        remgraph: { text: "0.89 (P 0.85 / R 0.94)", tone: "best" },
        nomcp: { text: "—" },
        cbm: { text: "0.69 (P 0.74 / R 0.65)" },
        serena: { text: "0.65 (P 0.81 / R 0.55)", tone: "worst" },
        codegraph: { text: "0.89 (P 0.85 / R 0.94)", tone: "best" },
        gitnexus: { text: "0.80 (P 0.69 / R 0.94)" },
      },
    },
    {
      metric: labels.recall10,
      cells: {
        remgraph: { text: "1.00 / 1.00 (R@5: 0.95 / 0.85)", tone: "best" },
        nomcp: { text: "0.83 / 0.47" },
        cbm: { text: "0.48 / 0.00", tone: "worst" },
        serena: { text: "0.75 / 0.23" },
        codegraph: { text: "0.80 / 0.77" },
        gitnexus: { text: "0.75 / 0.00", tone: "worst" },
      },
    },
    {
      metric: labels.postEditDrift,
      cells: {
        remgraph: { text: "0.00% / 0.00%", tone: "best" },
        nomcp: { text: "—" },
        cbm: { text: "0.00% / 0.00%", tone: "best" },
        serena: { text: "33.3% / 0.00%" },
        codegraph: { text: "33.3% / 33.3%", tone: "worst" },
        gitnexus: { text: "33.3% / 0.00%" },
      },
    },
    {
      metric: labels.coldIndex,
      cells: {
        remgraph: { text: "3.88 s / 149.6 s" },
        nomcp: { text: "N/A" },
        cbm: { text: "3.59 s / 48.15 s", tone: "best" },
        serena: { text: "14.58 s / 202.8 s" },
        codegraph: { text: "4.46 s / 115.6 s" },
        gitnexus: { text: "253.3 s / 295.3 s", tone: "worst" },
      },
    },
    {
      metric: labels.incSync,
      cells: {
        remgraph: { text: "371 ms / 2.15 s", tone: "best" },
        nomcp: { text: "N/A" },
        cbm: { text: "3.26 s / 53.16 s" },
        serena: { text: "1.88 s / 45.65 s" },
        codegraph: { text: "890 ms / 28.97 s" },
        gitnexus: { text: "53.23 s / 243.76 s", tone: "worst" },
      },
    },
    {
      metric: labels.peakRam,
      cells: {
        remgraph: { text: "301.6 MB / 1.31 GB", tone: "best" },
        nomcp: { text: "N/A" },
        cbm: { text: "235.1 MB / 2.81 GB" },
        serena: { text: "271.4 MB / 6.10 GB" },
        codegraph: { text: "807.3 MB / 5.05 GB" },
        gitnexus: { text: "1.74 GB / 6.25 GB", tone: "worst" },
      },
    },
    {
      metric: labels.mcpSchema,
      cells: {
        remgraph: { text: "1,556 tok (6 tools)", tone: "best" },
        nomcp: { text: "0 tok (no MCP)" },
        cbm: { text: "6,380 tok (17 tools)" },
        serena: { text: "8,007 tok (22 LSP)" },
        codegraph: { text: "2,999 tok (8 tools)" },
        gitnexus: { text: "16,670 tok (17 tools)", tone: "worst" },
      },
    },
  ];
}

export const BENCHMARK_COPY: Record<HomeLocale, BenchmarkSectionCopy> = {
  en: {
    pill: "HARBOR 0.28.0 COMPETITIVE BENCHMARK",
    heading: "Up to 61.2% fewer agent tokens than no-mcp. 100% pass rate on both models.",
    subheading:
      "Evaluated with Harbor 0.28.0 across 12 real-world tasks on sculta (95.7K LOC Rust) and enterprise-private (2.49M LOC TS/NestJS/React monorepo), comparing RemGraph against GitNexus, codebase-memory-mcp, CodeGraph, Serena, and the no-mcp baseline.",
    modelTabs: {
      label: "Select benchmark LLM model",
      hydrogenLabel: "Gemini 4 Hydrogen High",
      hydrogenSub: "gemini/gemini-4-hydrogen-high · 12 tasks",
      neonLabel: "Gemini 4 Neon Medium",
      neonSub: "gemini/gemini-4-neon-medium · 12 tasks",
    },
    explorer: {
      pill: "INTERACTIVE 4-PILLAR BENCHMARK",
      heading: "Compare RemGraph against 4 MCP competitors & no-mcp (0% baseline)",
      tablistLabel: "Benchmark dimensions",
      toggleTableShow: "View raw data table",
      toggleTableHide: "Hide raw data table",
      tableRegionLabel: "Benchmark raw data table",
      scrollHint: "← Swipe chart or table horizontally →",
      metaLabels: {
        corpus: "CORPUS",
        setup: "HARNESS & SETUP",
        tradeoff: "DISCLOSED TRADE-OFF",
      },
    },
    ui: {
      totalLabel: "Full Tokens",
      deltaVsBaselineLabel: "% vs no-mcp baseline",
      tokUnit: "tok",
      passLabel: "Pass",
      turnsLabel: "Avg Turns",
      wallLabel: "Wall Time",
      uncachedLabel: "Uncached",
      adoptionLabel: "MCP Adoption",
      noJsFallback:
        "Enable JavaScript to view the interactive chart, or open the raw data table below.",
      legendSculta: "sculta (95.7K LOC Rust · 6 tasks)",
      legendEnterprise: "enterprise-private (2.49M LOC TS · 6 tasks)",
      legendEdgeF1: "Edge F1 (Graph accuracy)",
      legendRecall10: "Retrieval Recall@10",
      bestBadgeSr: "Best in row",
      worstBadgeSr: "Worst / highest cost or failed in row",
      scultaHeading: "sculta (95.7K LOC Rust · 6 tasks)",
      scultaSub: "% token change vs no-mcp (0%) · negative = savings",
      enterpriseHeading: "enterprise-private (2.49M LOC TS Monorepo · 6 tasks)",
      enterpriseSub: "% token change vs no-mcp (0%) · negative = savings",
      ramHeading: "Peak RAM / RSS on 2.49M LOC Monorepo (MB)",
      ramSub: "Cold-index peak memory footprint · lower is safer for laptops",
      schemaHeading: "MCP Tool Schema Overhead (o200k tokens)",
      schemaSub: "Static tool schema tokens injected on every session · lower is better",
      accuracyScultaHeading: "sculta (Rust) — Edge F1 & Recall@10",
      accuracyScultaSub: "Cross-crate / pub use / turbofish graph accuracy & search retrieval",
      accuracyEnterpriseHeading: "enterprise-private (TS) — Edge F1 & Recall@10",
      accuracyEnterpriseSub: "Import-only caller filtering & domain/flow retrieval accuracy",
      pillar1Cols: [
        "Tool",
        "sculta Cold / Inc",
        "sculta RAM / Disk",
        "enterprise-private Cold / Inc",
        "enterprise-private RAM / Disk",
        "MCP Schema (o200k)",
      ],
      pillar2Cols: [
        "Tool",
        "sculta P / R / F1",
        "sculta Drift",
        "sculta R@5 / R@10",
        "enterprise-private P / R / F1",
        "enterprise-private Drift",
        "enterprise-private R@5 / R@10",
      ],
      agentCols: [
        "Arm",
        "Pass (12)",
        "Full Tokens (% vs no-mcp)",
        "Uncached",
        "Avg Turns",
        "Wall (s)",
      ],
      repoCols: [
        "Arm",
        "Pass (6)",
        "Full Tokens (% vs no-mcp)",
        "Uncached",
        "Avg Turns · Adoption",
        "Wall (s)",
      ],
    },
    setupSection: {
      pill: "BENCHMARK HARNESS & TASKS",
      heading: "Exact benchmark tool, repositories, and 12 real-world tasks",
      intro:
        "Every arm ran on identical pre-indexed workspaces inside isolated macOS sandboxes with zero cross-tool leakage (0/120 leak audit).",
      cards: [
        {
          kicker: "01 · BENCHMARK HARNESS",
          title: "Harbor 0.28.0 (LocalMacEnvironment)",
          body: "Executed via LocalAntigravityOAuthCli (macOS OAuth) with isolated HOME and mcp_config.json per trial (-n 1 per arm). Automated JSON verifier checks exact symbol names, call-graph files, and flow paths.",
          meta: "Leak audit: 0/120 trials touched docs/remgraph/ or .rem-graph/ (leak = 0)",
        },
        {
          kicker: "02 · COMPETITOR ARMS (6 TOTAL)",
          title: "RemGraph vs 4 MCP Servers + no-mcp baseline",
          body: "RemGraph runs with its 6 MCP tools (1,556-tok schema, 791-tok initialize.instructions). Competitors run with all official MCP tools enabled: GitNexus 1.6.12 (17), codebase-memory-mcp 0.13.0 (17), colbymchenry/codegraph 1.6.7 (8), oraios/serena 2.1.0 (22 LSP), plus bare no-mcp as the 0% baseline.",
          meta: "2 models: gemini-4-hydrogen-high & gemini-4-neon-medium",
        },
        {
          kicker: "03 · TARGET REPOSITORIES",
          title: "sculta (Rust) & enterprise-private (TS Monorepo)",
          body: "sculta (wrong-nebula/sculta): 300 files, ~95.7K LOC Rust workspace (30 declared terms, 8 flows). enterprise-private: 15,178 files, ~2.49M LOC unseen private TypeScript/NestJS/React monorepo (302 terms, 83 flows).",
          meta: "12 deterministic tasks (6 per repo) · 144 total trials across 2 models",
        },
      ],
      tasksHeading: "Per-task breakdown (12 tasks)",
      tasksSub:
        "Switch between Gemini 4 Hydrogen High and Gemini 4 Neon Medium above to inspect every task's pass status, full tokens, turns, and wall time.",
      repoFilterAll: "All 12 tasks",
      repoFilterSculta: "sculta (6)",
      repoFilterEnterprise: "enterprise-private (6)",
      taskTableCols: [
        "Task & Problem",
        "Category",
        "RemGraph",
        "no-mcp",
        "CBM 0.13",
        "Serena 2.1",
        "CodeGraph 1.6",
        "GitNexus 1.6",
      ],
      taskDescriptions: {},
    },
    page: {
      primaryCta: "Explore interactive charts",
      secondaryCta: "Install RemGraph",
      ctaBannerEyebrow: "REPRODUCE LOCALLY",
      ctaBannerTitle: "Cut agent token bills on your own repository",
      ctaBannerSub:
        "Install one native Rust binary, index locally with zero LLM calls, and compare your real multi-turn coding agent sessions.",
      ctaBannerPrimary: "Download RemGraph",
      ctaBannerSecondary: "Full benchmark methodology",
      matrixEyebrow: "COMPLETE 4-PILLAR MATRIX",
      matrixHeading: "Full comparison matrix across all 6 arms",
      matrixSub:
        "Agent metrics show % change vs no-mcp (0% baseline) and update live with the selected model tab; system performance and graph accuracy are model-independent.",
      matrixScrollHint: "← Swipe table horizontally to compare all 6 arms →",
      matrixLegendBest: "Best / lowest cost in row",
      matrixLegendWorst: "Highest cost / slowest / failed in row",
      matrixCols: [
        "Metric",
        "RemGraph",
        "no-mcp (0% base)",
        "CBM 0.13.0",
        "Serena 2.1.0",
        "CodeGraph 1.6.7",
        "GitNexus 1.6.12",
      ],
      matrixFootnotes: [
        "All token percentages are computed relative to bare no-mcp = 0.0% baseline: negative (%) = token savings, positive (%) = extra tokens consumed.",
        "Harbor 0.28.0 leak audit confirmed 0/120 competitor and no-mcp trials accessed docs/remgraph/ or .rem-graph/ (leak = 0); RemGraph recorded 0 overflow/truncation events across all 24 trials.",
      ],
    },
    tabs: {
      "agent-tokens": {
        label: "Token Delta vs no-mcp",
        shortLabel: "Token Delta",
        title: "Token Savings / Overhead vs no-mcp Baseline (12 Harbor Tasks)",
        caption:
          "Diverging horizontal bar chart centered at no-mcp (0% baseline). Bars to the left (negative %) save tokens; bars to the right (positive %) burn more tokens than no-mcp.",
        takeaway: {
          "hydrogen-high":
            "On Gemini 4 Hydrogen High, RemGraph cuts tokens by −52.6% vs no-mcp (4.05M vs 8.55M, 12/12 pass) — outperforming CBM (−14.9%), Serena (−6.0%), CodeGraph (+7.0%), and GitNexus (+20.5%).",
          "neon-medium":
            "On Gemini 4 Neon Medium, RemGraph is the only MCP server that beats no-mcp (−61.2%, 0.92M vs 2.37M, 12/12 pass). Every competitor burns +13.4% to +66.4% more tokens than no-mcp, and CodeGraph/Serena drop to 11/12.",
        },
        corpus:
          "sculta (95.7K LOC Rust, 6 tasks) + enterprise-private (2.49M LOC TS monorepo, 6 tasks).",
        setup:
          "Harbor 0.28.0 (LocalMacEnvironment + LocalAntigravityOAuthCli), isolated HOME & mcp_config.json, -n 1 per arm, 0/120 leaks.",
        tradeoff:
          "RemGraph uses declared project terms & flows with 6 MCP tools (1,556-tok schema). Competitors use their full official MCP toolsets (8–22 tools).",
      },
      "repo-breakdown": {
        label: "By Repo (Rust vs TS)",
        shortLabel: "By Repo",
        title: "% Token Delta vs no-mcp by Repository: sculta vs enterprise-private",
        caption:
          "Side-by-side diverging bars showing % savings (−) or % increase (+) relative to no-mcp (0%) on sculta (Rust) and enterprise-private (2.49M LOC TS).",
        takeaway: {
          "hydrogen-high":
            "RemGraph saves −40.6% on sculta (while every other MCP tool burns +10.8% to +48.1% more than no-mcp) and saves −58.9% on enterprise-private (vs −28.5% CBM, −21.5% Serena, −10.8% CodeGraph, +5.8% GitNexus).",
          "neon-medium":
            "RemGraph saves −63.1% on sculta and −59.2% on enterprise-private with 12/12 pass, while every other MCP tool burns +0.6% to +76.9% more tokens than no-mcp and CodeGraph/Serena fail enterprise-t6 (5/6).",
        },
        corpus:
          "sculta (300 files, 95.7K LOC Rust) vs enterprise-private (15,178 files, 2.49M LOC TS/NestJS/React).",
        setup:
          "Same 6-arm Harbor 0.28.0 harness; every arm receives identical task prompts and automated JSON verifiers.",
        tradeoff:
          "On Neon Medium sculta, bare no-mcp has lower wall time (237.3s vs 310.0s) due to zero MCP startup overhead, but RemGraph still cuts token usage by −63.1%.",
      },
      "system-schema": {
        label: "System & MCP Schema",
        shortLabel: "System & Schema",
        title: "Pillar 1: Peak RAM (2.49M LOC), Incremental Sync & MCP Schema Overhead",
        caption:
          "Left: Peak RAM (MB) indexing the 2.49M LOC enterprise-private monorepo. Right: Static MCP tool schema size in o200k tokens. Lower is better.",
        takeaway: {
          "hydrogen-high":
            "RemGraph uses the lowest monorepo RAM (1,312.5 MB — 4.8× less than GitNexus, 4.6× less than Serena, 3.9× less than CodeGraph), fastest incremental sync (2.15 s vs 29–244 s), and smallest MCP schema (1,556 tok vs 2,999–16,670 tok).",
          "neon-medium":
            "RemGraph uses the lowest monorepo RAM (1,312.5 MB — 4.8× less than GitNexus, 4.6× less than Serena, 3.9× less than CodeGraph), fastest incremental sync (2.15 s vs 29–244 s), and smallest MCP schema (1,556 tok vs 2,999–16,670 tok).",
        },
        corpus:
          "Measured on both sculta (95.7K LOC) and enterprise-private (2.49M LOC); open raw table for full metrics.",
        setup:
          "Cold full index, incremental single-file sync, peak RSS, disk footprint, and o200k_base MCP tools/list token count.",
        tradeoff:
          "codebase-memory-mcp cold-indexes enterprise-private faster (48.15 s vs 149.6 s) because RemGraph builds semantic vectors and flow indices, but RemGraph's incremental sync is 24.7× faster (2.15 s vs 53.16 s).",
      },
      accuracy: {
        label: "Graph & Retrieval Accuracy",
        shortLabel: "Accuracy",
        title: "Pillar 2: Deterministic Call-Graph Edge F1 & Search Recall@10",
        caption:
          "Deterministic evaluation of call-graph Edge F1 and search retrieval Recall@10 on sculta (Rust) and enterprise-private (TypeScript). Higher is better.",
        takeaway: {
          "hydrogen-high":
            "RemGraph achieves 1.00 Recall@10 and 0.00% post-edit drift on both repos, with Edge F1 = 0.97 on Rust (P 1.00 / R 0.95) and 0.89 on TypeScript (P 0.85 / R 0.94) — the only tool combining top graph F1, 100% Recall@10, and zero drift.",
          "neon-medium":
            "RemGraph achieves 1.00 Recall@10 and 0.00% post-edit drift on both repos, with Edge F1 = 0.97 on Rust (P 1.00 / R 0.95) and 0.89 on TypeScript (P 0.85 / R 0.94) — the only tool combining top graph F1, 100% Recall@10, and zero drift.",
        },
        corpus:
          "Deterministic ground-truth call edges, post-edit drift probes, and Recall@5/Recall@10 retrieval suites on both repos.",
        setup: "Direct MCP/CLI queries against indexed graphs with zero LLM involvement.",
        tradeoff:
          "CodeGraph matches RemGraph's Edge F1 (0.97 / 0.89) but suffers 33.3% post-edit drift on both repos and lower Recall@10 (0.80 / 0.77). CBM has 0% drift but 0.00 Recall@10 on enterprise-private.",
      },
    },
    models: {
      "hydrogen-high": {
        id: "hydrogen-high",
        label: "Gemini 4 Hydrogen High",
        shortLabel: "Hydrogen High",
        modelSlug: "gemini/gemini-4-hydrogen-high",
        heroVisual: {
          kicker: "HARBOR 0.28.0 · HYDROGEN HIGH · % VS NO-MCP (0%)",
          winBadge: "−52.6%",
          headline: "52.6% fewer tokens than no-mcp on Gemini 4 Hydrogen High (12/12 pass)",
          subline:
            "Baseline no-mcp = 0% (8.55M tok across 12 tasks). RemGraph: −52.6% (4.05M) vs CBM −14.9%, Serena −6.0%, CodeGraph +7.0%, GitNexus +20.5%.",
        },
        stats: [
          { value: "−52.6%", label: "Tokens vs no-mcp baseline (12 tasks · Hydrogen High)" },
          { value: "−58.9%", label: "Tokens vs no-mcp on enterprise-private (2.49M LOC)" },
          { value: "100%", label: "Recall@10 & 0.00% post-edit drift on both repos" },
          { value: "1.31 GB", label: "2.49M LOC peak RAM · 2.15 s incremental sync" },
        ],
        totals: HYDROGEN_TOTALS,
        sculta: HYDROGEN_SCULTA,
        enterprise: HYDROGEN_ENTERPRISE,
        matrixRows: buildMatrixRows("hydrogen-high", {
          total12: "Hydrogen High · 12 Tasks (Pass · % vs no-mcp)",
          scultaAgent: "Hydrogen High · sculta (6 Rust tasks)",
          enterpriseAgent: "Hydrogen High · enterprise-private (6 TS tasks)",
          edgeF1Sculta: "Pillar 2 · sculta Edge F1 (Precision / Recall)",
          edgeF1Enterprise: "Pillar 2 · enterprise-private Edge F1 (P / R)",
          recall10: "Pillar 2 · Retrieval Recall@10 (sculta / enterprise)",
          postEditDrift: "Pillar 2 · Post-Edit Drift % (sculta / enterprise)",
          coldIndex: "Pillar 1 · Cold Index Time (sculta / enterprise)",
          incSync: "Pillar 1 · Incremental Sync (sculta / enterprise)",
          peakRam: "Pillar 1 · Peak RAM / RSS (sculta / enterprise)",
          mcpSchema: "Pillar 1 · MCP Schema Overhead (o200k)",
        }),
      },
      "neon-medium": {
        id: "neon-medium",
        label: "Gemini 4 Neon Medium",
        shortLabel: "Neon Medium",
        modelSlug: "gemini/gemini-4-neon-medium",
        heroVisual: {
          kicker: "HARBOR 0.28.0 · NEON MEDIUM · % VS NO-MCP (0%)",
          winBadge: "−61.2%",
          headline: "61.2% fewer tokens than no-mcp on Gemini 4 Neon Medium (12/12 pass)",
          subline:
            "Baseline no-mcp = 0% (2.37M tok). RemGraph is the only tool saving tokens (−61.2%); competitors burn +13.4% to +66.4% more.",
        },
        stats: [
          { value: "−61.2%", label: "Tokens vs no-mcp baseline (only tool with savings)" },
          { value: "−63.1%", label: "Tokens vs no-mcp on sculta (95.7K LOC Rust)" },
          { value: "12/12", label: "Pass rate (CodeGraph & Serena drop to 11/12)" },
          { value: "6.08", label: "Avg turns per task (lowest across all 6 arms)" },
        ],
        totals: NEON_TOTALS,
        sculta: NEON_SCULTA,
        enterprise: NEON_ENTERPRISE,
        matrixRows: buildMatrixRows("neon-medium", {
          total12: "Neon Medium · 12 Tasks (Pass · % vs no-mcp)",
          scultaAgent: "Neon Medium · sculta (6 Rust tasks)",
          enterpriseAgent: "Neon Medium · enterprise-private (6 TS tasks)",
          edgeF1Sculta: "Pillar 2 · sculta Edge F1 (Precision / Recall)",
          edgeF1Enterprise: "Pillar 2 · enterprise-private Edge F1 (P / R)",
          recall10: "Pillar 2 · Retrieval Recall@10 (sculta / enterprise)",
          postEditDrift: "Pillar 2 · Post-Edit Drift % (sculta / enterprise)",
          coldIndex: "Pillar 1 · Cold Index Time (sculta / enterprise)",
          incSync: "Pillar 1 · Incremental Sync (sculta / enterprise)",
          peakRam: "Pillar 1 · Peak RAM / RSS (sculta / enterprise)",
          mcpSchema: "Pillar 1 · MCP Schema Overhead (o200k)",
        }),
      },
    },
    methodology:
      "All numbers come directly from Harbor 0.28.0 runs (final_benchmark_summary.json, pillar1_and_schema.json, pillar2_accuracy.json) with no-mcp set as the 0% token baseline.",
    fullReportCta: "Read full benchmark docs →",
  },
  vi: {
    pill: "BENCHMARK CẠNH TRANH HARBOR 0.28.0",
    heading: "Tiết kiệm tới 61,2% token so với no-mcp. Đạt 100% pass rate trên cả 2 model.",
    subheading:
      "Đo bằng Harbor 0.28.0 trên 12 bài toán thực tế ở sculta (95.7K LOC Rust) và enterprise-private (monorepo 2.49M LOC TS/NestJS/React), đối chiếu RemGraph với GitNexus, codebase-memory-mcp, CodeGraph, Serena lấy no-mcp làm mốc chuẩn 0%.",
    modelTabs: {
      label: "Chọn model LLM benchmark",
      hydrogenLabel: "Gemini 4 Hydrogen High",
      hydrogenSub: "gemini/gemini-4-hydrogen-high · 12 bài toán",
      neonLabel: "Gemini 4 Neon Medium",
      neonSub: "gemini/gemini-4-neon-medium · 12 bài toán",
    },
    explorer: {
      pill: "BENCHMARK TƯƠNG TÁC 4 TRỤ CỘT",
      heading: "So sánh RemGraph với 4 đối thủ MCP (mốc chuẩn no-mcp = 0%)",
      tablistLabel: "Các trụ cột benchmark",
      toggleTableShow: "Xem bảng dữ liệu thô",
      toggleTableHide: "Ẩn bảng dữ liệu thô",
      tableRegionLabel: "Bảng dữ liệu benchmark thô",
      scrollHint: "← Vuốt ngang biểu đồ hoặc bảng →",
      metaLabels: {
        corpus: "KHO MÃ NGUỒN",
        setup: "CÔNG CỤ & CẤU HÌNH",
        tradeoff: "ĐÁNH ĐỔI MINH BẠCH",
      },
    },
    ui: {
      totalLabel: "Tổng Token",
      deltaVsBaselineLabel: "% chênh lệch so với no-mcp",
      tokUnit: "tok",
      passLabel: "Pass",
      turnsLabel: "Lượt TB",
      wallLabel: "Thời gian",
      uncachedLabel: "Uncached",
      adoptionLabel: "Dùng MCP",
      noJsFallback: "Bật JavaScript để xem biểu đồ tương tác, hoặc mở bảng dữ liệu bên dưới.",
      legendSculta: "sculta (95.7K LOC Rust · 6 bài toán)",
      legendEnterprise: "enterprise-private (2.49M LOC TS · 6 bài toán)",
      legendEdgeF1: "Edge F1 (Độ chính xác đồ thị)",
      legendRecall10: "Truy xuất Recall@10",
      bestBadgeSr: "Tốt nhất hàng",
      worstBadgeSr: "Chi phí cao nhất / chậm nhất / trượt trong hàng",
      scultaHeading: "sculta (95.7K LOC Rust · 6 bài toán)",
      scultaSub: "% tăng/giảm token so với no-mcp (0%) · số âm = tiết kiệm",
      enterpriseHeading: "enterprise-private (2.49M LOC TS Monorepo · 6 bài toán)",
      enterpriseSub: "% tăng/giảm token so với no-mcp (0%) · số âm = tiết kiệm",
      ramHeading: "RAM đỉnh (Peak RSS) trên Monorepo 2.49M LOC (MB)",
      ramSub: "Bộ nhớ đỉnh khi cold-index · thấp hơn là an toàn hơn cho laptop",
      schemaHeading: "Chi phí Schema MCP (o200k tokens)",
      schemaSub: "Số token schema công cụ MCP nạp tĩnh vào context · thấp hơn là tốt hơn",
      accuracyScultaHeading: "sculta (Rust) — Edge F1 & Recall@10",
      accuracyScultaSub: "Độ chính xác đồ thị cross-crate / pub use / turbofish & truy xuất",
      accuracyEnterpriseHeading: "enterprise-private (TS) — Edge F1 & Recall@10",
      accuracyEnterpriseSub: "Loại bỏ import-only callers & truy xuất domain/luồng nghiệp vụ",
      pillar1Cols: [
        "Công cụ",
        "sculta Cold / Inc",
        "sculta RAM / Disk",
        "enterprise-private Cold / Inc",
        "enterprise-private RAM / Disk",
        "MCP Schema (o200k)",
      ],
      pillar2Cols: [
        "Công cụ",
        "sculta P / R / F1",
        "sculta Drift",
        "sculta R@5 / R@10",
        "enterprise-private P / R / F1",
        "enterprise-private Drift",
        "enterprise-private R@5 / R@10",
      ],
      agentCols: [
        "Arm",
        "Pass (12)",
        "Tổng Token (% vs no-mcp)",
        "Uncached",
        "Lượt TB",
        "Wall (s)",
      ],
      repoCols: [
        "Arm",
        "Pass (6)",
        "Tổng Token (% vs no-mcp)",
        "Uncached",
        "Lượt TB · Dùng MCP",
        "Wall (s)",
      ],
    },
    setupSection: {
      pill: "CÔNG CỤ BENCHMARK & BÀI TOÁN",
      heading: "Chi tiết công cụ đo, kho mã nguồn và 12 bài toán thực nghiệm",
      intro:
        "Mọi đối thủ chạy trên cùng workspace đã index trong sandbox macOS cô lập hoàn toàn, kiểm toán chống rò rỉ 0/120 trial (leak = 0).",
      cards: [
        {
          kicker: "01 · CÔNG CỤ BENCHMARK (HARNESS)",
          title: "Harbor 0.28.0 (LocalMacEnvironment)",
          body: "Chạy qua LocalAntigravityOAuthCli (OAuth macOS), cô lập HOME và mcp_config.json riêng cho từng trial (-n 1 mỗi arm). Script verifier tự động kiểm chứng chính xác tên hàm, file caller và luồng thực thi trong answer.json.",
          meta: "Kiểm toán chống rò rỉ: 0/120 trial đối thủ & no-mcp truy cập docs/remgraph/ hoặc .rem-graph/ (leak = 0)",
        },
        {
          kicker: "02 · 6 ARM ĐỐI CHIẾU",
          title: "RemGraph vs 4 MCP Server + mốc chuẩn no-mcp",
          body: "RemGraph sử dụng 6 MCP tools (schema 1,556 tok, initialize.instructions 791 tok). Các đối thủ bật đầy đủ MCP tools chính thức: GitNexus 1.6.12 (17), codebase-memory-mcp 0.13.0 (17), colbymchenry/codegraph 1.6.7 (8), oraios/serena 2.1.0 (22 LSP), lấy no-mcp làm mốc chuẩn 0%.",
          meta: "Đo chéo 2 model: gemini-4-hydrogen-high & gemini-4-neon-medium",
        },
        {
          kicker: "03 · 2 KHO MÃ NGUỒN BENCHMARK",
          title: "sculta (Rust) & enterprise-private (TS Monorepo)",
          body: "sculta (wrong-nebula/sculta): 300 file, ~95.7K LOC Rust workspace (30 terms, 8 flows). enterprise-private: 15,178 file, ~2.49M LOC monorepo nội bộ TypeScript/NestJS/React (302 terms, 83 flows).",
          meta: "12 bài toán tất định (6 bài/repo) · tổng 144 trial trên 2 model",
        },
      ],
      tasksHeading: "Chi tiết từng bài toán (12 tasks)",
      tasksSub:
        "Chuyển đổi giữa 2 tab Gemini 4 Hydrogen High và Gemini 4 Neon Medium ở trên để xem kết quả PASS/FAIL, tổng token, số lượt và thời gian của từng bài toán.",
      repoFilterAll: "Tất cả 12 bài",
      repoFilterSculta: "sculta (6 bài)",
      repoFilterEnterprise: "enterprise-private (6 bài)",
      taskTableCols: [
        "Bài toán (Task)",
        "Loại bài toán",
        "RemGraph",
        "no-mcp",
        "CBM 0.13",
        "Serena 2.1",
        "CodeGraph 1.6",
        "GitNexus 1.6",
      ],
      taskDescriptions: {
        "sculta-t1-brep-flow": {
          category: "Luồng nghiệp vụ",
          title: "Luồng xuất STEP B-Rep giải tích",
          description:
            "Truy vết từ scene/unit STEP export qua analytic surface lifting đến xuất STEP theo mm ở sculta-core & sculta-print.",
        },
        "sculta-t2-render-impact": {
          category: "Phân tích Caller",
          title: "Phân tích caller của render_quad_png_bytes",
          description:
            "Tìm toàn bộ file nguồn non-test/non-example gọi trực tiếp render_quad_png_bytes trên toàn Rust workspace.",
        },
        "sculta-t3-nudge-edit": {
          category: "Sửa mã & Tác động",
          title: "Báo cáo boolean fallback / tool nudge",
          description:
            "Khảo sát with_tool_nudge_report và tool_nudge_warning trong sculta-core/src/boolean.rs cùng các caller liên quan.",
        },
        "sculta-t4-print-dfm-flow": {
          category: "Luồng nghiệp vụ",
          title: "Kiểm định in 3D, xoay hướng & xuất 3MF",
          description:
            "Truy vết quy trình printability check, auto-orientation trên build plate và xuất file 3MF trong sculta-print.",
        },
        "sculta-t5-cnc-cad-domain": {
          category: "Thuật ngữ Domain",
          title: "Kiểm định CNC DFM, nhập STEP & dung sai ISO",
          description:
            "Tìm vị trí cài đặt CNC machining audit, STEP import, ISO tolerance fit trong sculta-cad và MCP dispatcher.",
        },
        "sculta-t6-mcp-guard-flow": {
          category: "Luồng kiến trúc",
          title: "Điều phối MCP tool & bảo vệ thư mục gốc",
          description:
            "Truy vết MCP tool dispatch, filesystem root guard trong sculta-mcp và headless worker trong sculta-server.",
        },
        "enterprise-t1-payment-checkout": {
          category: "Luồng nghiệp vụ",
          title: "Thanh toán mua khóa học / gói dịch vụ",
          description:
            "Truy vết từ HTTP controller -> xác thực commercial proof -> tạo payment intent -> tạo hosted checkout.",
        },
        "enterprise-t2-creator-fact-impact": {
          category: "Phân tích Caller",
          title: "Caller xuyên service của createCreatorPlatformOwnerFact",
          description:
            "Phân tích upstream callers/impact trên toàn monorepo 2.49M LOC cho createCreatorPlatformOwnerFact.",
        },
        "enterprise-t3-virus-scan-domain": {
          category: "Thuật ngữ Domain",
          title: "Quét virus file tải lên & bộ quét ClamAV",
          description:
            "Tìm activity handler điều phối quét virus khi upload tài nguyên và class + method ClamAV malware scanner.",
        },
        "enterprise-t4-lesson-approval-flow": {
          category: "Luồng nghiệp vụ",
          title: "Duyệt bài giảng & xuất bản học thuật",
          description:
            "Truy vết luồng approve lesson và publish lesson xuyên suốt lesson-studio-service và academic-service.",
        },
        "enterprise-t5-slug-edit-impact": {
          category: "Sửa mã & Tác động",
          title: "Kiểm tra & gợi ý onboarding slug",
          description:
            "Định vị isValidOnboardingSlug và deriveSlugSuggestions trong packages/shared cùng các điểm gọi downstream.",
        },
        "enterprise-t6-webhook-entitlement": {
          category: "Luồng nghiệp vụ",
          title: "Webhook PayOS & mở khóa quyền truy cập khóa học",
          description:
            "Truy vết callback xác nhận thanh toán (PayOS webhook settlement) và cấp entitlement mở khóa học trong payment-service.",
        },
      },
    },
    page: {
      primaryCta: "Khám phá biểu đồ tương tác",
      secondaryCta: "Cài đặt RemGraph",
      ctaBannerEyebrow: "TÁI LẬP TRÊN MÁY BẠN",
      ctaBannerTitle: "Cắt giảm hóa đơn token agent trên chính kho mã của bạn",
      ctaBannerSub:
        "Cài một file thực thi Rust duy nhất, lập chỉ mục cục bộ không tốn LLM và so sánh trực tiếp trên phiên agent đa lượt của bạn.",
      ctaBannerPrimary: "Tải RemGraph",
      ctaBannerSecondary: "Phương pháp benchmark đầy đủ",
      matrixEyebrow: "MA TRẬN ĐẦY ĐỦ 4 TRỤ CỘT",
      matrixHeading: "Bảng so sánh toàn diện 6 arm",
      matrixSub:
        "Các chỉ số Agent tính % tăng/giảm so với no-mcp (mốc chuẩn 0%) và cập nhật theo tab model đang chọn; hiệu năng hệ thống và độ chính xác đồ thị không phụ thuộc model.",
      matrixScrollHint: "← Vuốt ngang bảng để so sánh đủ 6 arm →",
      matrixLegendBest: "Tốt nhất / thấp nhất hàng",
      matrixLegendWorst: "Cao nhất / chậm nhất / trượt hàng",
      matrixCols: [
        "Chỉ số",
        "RemGraph",
        "no-mcp (mốc 0%)",
        "CBM 0.13.0",
        "Serena 2.1.0",
        "CodeGraph 1.6.7",
        "GitNexus 1.6.12",
      ],
      matrixFootnotes: [
        "Mọi tỷ lệ % token đều lấy baseline no-mcp = 0,0% làm mốc chuẩn: giá trị âm (−%) là tiết kiệm token, giá trị dương (+%) là tốn nhiều token hơn no-mcp.",
        "Kiểm toán chống rò rỉ Harbor 0.28.0 xác nhận 0/120 trial của đối thủ và no-mcp truy cập docs/remgraph/ hoặc .rem-graph/ (leak = 0); RemGraph ghi nhận 0 lượt overflow/truncation trên cả 24 trial.",
      ],
    },
    tabs: {
      "agent-tokens": {
        label: "% Token vs no-mcp",
        shortLabel: "% Token",
        title: "% Tiết kiệm / Tăng Token so với mốc chuẩn no-mcp (12 bài Harbor)",
        caption:
          "Biểu đồ cột phân kỳ lấy no-mcp = 0% làm trục chuẩn. Cột hướng sang trái (−%) là tiết kiệm token; cột sang phải (+%) là tiêu tốn nhiều token hơn no-mcp.",
        takeaway: {
          "hydrogen-high":
            "Trên Gemini 4 Hydrogen High, RemGraph tiết kiệm −52,6% token so với no-mcp (4,05M vs 8,55M, 12/12 pass) — vượt xa CBM (−14,9%), Serena (−6,0%), trong khi CodeGraph (+7,0%) và GitNexus (+20,5%) tốn nhiều hơn no-mcp.",
          "neon-medium":
            "Trên Gemini 4 Neon Medium, RemGraph là công cụ MCP duy nhất tiết kiệm token so với no-mcp (−61,2%, 0,92M vs 2,37M, 12/12 pass). Mọi đối thủ đều tăng +13,4% đến +66,4% token, riêng CodeGraph và Serena giảm còn 11/12.",
        },
        corpus:
          "sculta (95.7K LOC Rust, 6 bài) + enterprise-private (2.49M LOC TS monorepo, 6 bài).",
        setup:
          "Harbor 0.28.0 (LocalMacEnvironment + LocalAntigravityOAuthCli), cô lập HOME & mcp_config.json, -n 1 mỗi arm, 0/120 leak.",
        tradeoff:
          "RemGraph dùng 6 MCP tools (schema 1,556 tok) cùng project terms & flows. Đối thủ bật đủ bộ MCP tools chính thức (8–22 tools).",
      },
      "repo-breakdown": {
        label: "Theo Repo (Rust vs TS)",
        shortLabel: "Theo Repo",
        title: "% Chênh lệch Token so với no-mcp theo Repo: sculta vs enterprise-private",
        caption:
          "So sánh song song % tiết kiệm (−) hoặc % tăng (+) so với mốc chuẩn no-mcp (0%) trên sculta (Rust) và enterprise-private (2.49M LOC TS).",
        takeaway: {
          "hydrogen-high":
            "RemGraph tiết kiệm −40,6% trên sculta (mọi đối thủ MCP khác tăng +10,8% đến +48,1% so với no-mcp) và tiết kiệm −58,9% trên enterprise-private (so với CBM −28,5%, Serena −21,5%, CodeGraph −10,8%, GitNexus +5,8%).",
          "neon-medium":
            "RemGraph tiết kiệm −63,1% trên sculta và −59,2% trên enterprise-private với 12/12 pass, trong khi tất cả đối thủ MCP khác tăng +0,6% đến +76,9% token và CodeGraph/Serena trượt bài enterprise-t6 (5/6).",
        },
        corpus:
          "sculta (300 file, 95.7K LOC Rust) vs enterprise-private (15,178 file, 2.49M LOC TS/NestJS/React).",
        setup: "Cùng harness Harbor 0.28.0 cho 6 arm; đề bài và verifier tự động giống hệt nhau.",
        tradeoff:
          "Trên sculta với Neon Medium, no-mcp có wall time thấp hơn (237,3s vs 310,0s) do không có độ trễ khởi tạo MCP, nhưng RemGraph vẫn tiết kiệm −63,1% token.",
      },
      "system-schema": {
        label: "Hệ thống & MCP Schema",
        shortLabel: "Hệ thống & Schema",
        title: "Trụ cột 1: Peak RAM (2.49M LOC), Incremental Sync & MCP Schema",
        caption:
          "Trái: Peak RAM (MB) khi lập chỉ mục monorepo enterprise-private 2.49M LOC. Phải: kích thước schema MCP tĩnh tính bằng o200k tokens. Thấp hơn là tốt hơn.",
        takeaway: {
          "hydrogen-high":
            "RemGraph tiêu thụ RAM thấp nhất trên monorepo 2.49M LOC (1.312,5 MB — thấp hơn GitNexus 4,8×, Serena 4,6×, CodeGraph 3,9×), incremental sync nhanh nhất (2,15s vs 29–244s) và schema MCP gọn nhất (1.556 tok vs 2.999–16.670 tok).",
          "neon-medium":
            "RemGraph tiêu thụ RAM thấp nhất trên monorepo 2.49M LOC (1.312,5 MB — thấp hơn GitNexus 4,8×, Serena 4,6×, CodeGraph 3,9×), incremental sync nhanh nhất (2,15s vs 29–244s) và schema MCP gọn nhất (1.556 tok vs 2.999–16.670 tok).",
        },
        corpus:
          "Đo trên cả sculta (95.7K LOC) và enterprise-private (2.49M LOC); mở bảng dữ liệu thô để xem đủ 2 repo.",
        setup:
          "Đo cold full index, incremental sync, peak RSS, dung lượng ổ đĩa và o200k_base MCP tools/list tokens.",
        tradeoff:
          "codebase-memory-mcp cold-index enterprise-private nhanh hơn (48,15s vs 149,6s) vì RemGraph xây dựng thêm semantic vectors và flow index, đổi lại incremental sync của RemGraph nhanh gấp 24,7× (2,15s vs 53,16s).",
      },
      accuracy: {
        label: "Độ chính xác Đồ thị",
        shortLabel: "Độ chính xác",
        title: "Trụ cột 2: Độ chính xác Đồ thị (Edge F1) & Truy xuất (Recall@10)",
        caption:
          "Đánh giá tất định Edge F1 của đồ thị lời gọi và Recall@10 truy xuất trên sculta (Rust) & enterprise-private (TypeScript). Cao hơn là tốt hơn.",
        takeaway: {
          "hydrogen-high":
            "RemGraph đạt Recall@10 = 1,00 và 0,00% post-edit drift trên cả 2 repo, Edge F1 = 0,97 trên Rust (P 1,00 / R 0,95) và 0,89 trên TypeScript (P 0,85 / R 0,94) — công cụ duy nhất dẫn đầu đồng thời cả Edge F1, Recall@10 và 0% drift.",
          "neon-medium":
            "RemGraph đạt Recall@10 = 1,00 và 0,00% post-edit drift trên cả 2 repo, Edge F1 = 0,97 trên Rust (P 1,00 / R 0,95) và 0,89 trên TypeScript (P 0,85 / R 0,94) — công cụ duy nhất dẫn đầu đồng thời cả Edge F1, Recall@10 và 0% drift.",
        },
        corpus:
          "Bộ kiểm thử tất định cạnh call-graph, đo drift sau chỉnh sửa và Recall@5/Recall@10 trên cả 2 repo.",
        setup: "Truy vấn trực tiếp qua MCP/CLI vào đồ thị đã index, không dùng LLM.",
        tradeoff:
          "CodeGraph đạt Edge F1 ngang RemGraph (0,97 / 0,89) nhưng bị 33,3% post-edit drift trên cả 2 repo và Recall@10 thấp hơn (0,80 / 0,77). CBM có 0% drift nhưng Recall@10 = 0,00 trên enterprise-private.",
      },
    },
    models: {
      "hydrogen-high": {
        id: "hydrogen-high",
        label: "Gemini 4 Hydrogen High",
        shortLabel: "Hydrogen High",
        modelSlug: "gemini/gemini-4-hydrogen-high",
        heroVisual: {
          kicker: "HARBOR 0.28.0 · HYDROGEN HIGH · % VS NO-MCP (0%)",
          winBadge: "−52,6%",
          headline: "Tiết kiệm 52,6% token so với no-mcp trên Gemini 4 Hydrogen High (12/12 pass)",
          subline:
            "Mốc chuẩn no-mcp = 0% (8,55M tok). RemGraph: −52,6% (4,05M) vs CBM −14,9%, Serena −6,0%, CodeGraph +7,0%, GitNexus +20,5%.",
        },
        stats: [
          { value: "−52,6%", label: "Token vs mốc chuẩn no-mcp (12 bài · Hydrogen High)" },
          { value: "−58,9%", label: "Token vs no-mcp trên enterprise-private (2.49M LOC)" },
          { value: "100%", label: "Recall@10 & 0,00% post-edit drift trên cả 2 repo" },
          { value: "1,31 GB", label: "Peak RAM trên 2.49M LOC · 2,15s incremental sync" },
        ],
        totals: HYDROGEN_TOTALS,
        sculta: HYDROGEN_SCULTA,
        enterprise: HYDROGEN_ENTERPRISE,
        matrixRows: buildMatrixRows("hydrogen-high", {
          total12: "Hydrogen High · 12 Bài toán (Pass · % vs no-mcp)",
          scultaAgent: "Hydrogen High · sculta (6 bài Rust)",
          enterpriseAgent: "Hydrogen High · enterprise-private (6 bài TS)",
          edgeF1Sculta: "Trụ cột 2 · sculta Edge F1 (Precision / Recall)",
          edgeF1Enterprise: "Trụ cột 2 · enterprise-private Edge F1 (P / R)",
          recall10: "Trụ cột 2 · Truy xuất Recall@10 (sculta / enterprise)",
          postEditDrift: "Trụ cột 2 · Post-Edit Drift % (sculta / enterprise)",
          coldIndex: "Trụ cột 1 · Cold Index (sculta / enterprise)",
          incSync: "Trụ cột 1 · Incremental Sync (sculta / enterprise)",
          peakRam: "Trụ cột 1 · Peak RAM / RSS (sculta / enterprise)",
          mcpSchema: "Trụ cột 1 · Chi phí MCP Schema (o200k)",
        }),
      },
      "neon-medium": {
        id: "neon-medium",
        label: "Gemini 4 Neon Medium",
        shortLabel: "Neon Medium",
        modelSlug: "gemini/gemini-4-neon-medium",
        heroVisual: {
          kicker: "HARBOR 0.28.0 · NEON MEDIUM · % VS NO-MCP (0%)",
          winBadge: "−61,2%",
          headline: "Tiết kiệm 61,2% token so với no-mcp trên Gemini 4 Neon Medium (12/12 pass)",
          subline:
            "Mốc chuẩn no-mcp = 0% (2,37M tok). RemGraph là công cụ duy nhất tiết kiệm (−61,2%); các đối thủ tăng +13,4% đến +66,4%.",
        },
        stats: [
          { value: "−61,2%", label: "Token vs mốc chuẩn no-mcp (duy nhất tiết kiệm)" },
          { value: "−63,1%", label: "Token vs no-mcp trên sculta (95.7K LOC Rust)" },
          { value: "12/12", label: "Pass rate (CodeGraph & Serena chỉ đạt 11/12)" },
          { value: "6,08", label: "Số lượt TB mỗi bài toán (thấp nhất 6 arm)" },
        ],
        totals: NEON_TOTALS,
        sculta: NEON_SCULTA,
        enterprise: NEON_ENTERPRISE,
        matrixRows: buildMatrixRows("neon-medium", {
          total12: "Neon Medium · 12 Bài toán (Pass · % vs no-mcp)",
          scultaAgent: "Neon Medium · sculta (6 bài Rust)",
          enterpriseAgent: "Neon Medium · enterprise-private (6 bài TS)",
          edgeF1Sculta: "Trụ cột 2 · sculta Edge F1 (Precision / Recall)",
          edgeF1Enterprise: "Trụ cột 2 · enterprise-private Edge F1 (P / R)",
          recall10: "Trụ cột 2 · Truy xuất Recall@10 (sculta / enterprise)",
          postEditDrift: "Trụ cột 2 · Post-Edit Drift % (sculta / enterprise)",
          coldIndex: "Trụ cột 1 · Cold Index (sculta / enterprise)",
          incSync: "Trụ cột 1 · Incremental Sync (sculta / enterprise)",
          peakRam: "Trụ cột 1 · Peak RAM / RSS (sculta / enterprise)",
          mcpSchema: "Trụ cột 1 · Chi phí MCP Schema (o200k)",
        }),
      },
    },
    methodology:
      "Mọi số liệu được trích trực tiếp từ báo cáo Harbor 0.28.0 (final_benchmark_summary.json, pillar1_and_schema.json, pillar2_accuracy.json), lấy no-mcp làm mốc chuẩn 0%.",
    fullReportCta: "Xem tài liệu benchmark chi tiết →",
  },
  zh: {
    pill: "HARBOR 0.28.0 横向基准测试",
    heading: "较 no-mcp 最高节省 61.2% Token，双模型全部 100% 通过。",
    subheading:
      "基于 Harbor 0.28.0 在 sculta（95.7K LOC Rust）与 enterprise-private（2.49M LOC TS/NestJS/React 私有 Monorepo）共 12 项真实任务上，以 no-mcp 为 0% 基线，全面对比 RemGraph 与 GitNexus、codebase-memory-mcp、CodeGraph、Serena。",
    modelTabs: {
      label: "选择基准测试模型",
      hydrogenLabel: "Gemini 4 Hydrogen High",
      hydrogenSub: "gemini/gemini-4-hydrogen-high · 12 项任务",
      neonLabel: "Gemini 4 Neon Medium",
      neonSub: "gemini/gemini-4-neon-medium · 12 项任务",
    },
    explorer: {
      pill: "四大支柱交互式基准",
      heading: "RemGraph 对比 4 款 MCP 竞品（no-mcp = 0% 基线）",
      tablistLabel: "基准维度",
      toggleTableShow: "查看原始数据表",
      toggleTableHide: "隐藏原始数据表",
      tableRegionLabel: "基准原始数据表",
      scrollHint: "← 左右滑动查看图表或表格 →",
      metaLabels: {
        corpus: "测试仓库",
        setup: "基准工具与配置",
        tradeoff: "透明权衡说明",
      },
    },
    ui: {
      totalLabel: "总 Token",
      deltaVsBaselineLabel: "相对 no-mcp 基线变化 %",
      tokUnit: "tok",
      passLabel: "通过率",
      turnsLabel: "平均轮次",
      wallLabel: "耗时",
      uncachedLabel: "未缓存",
      adoptionLabel: "MCP 使用率",
      noJsFallback: "请启用 JavaScript 查看交互图表，或展开下方原始数据表。",
      legendSculta: "sculta (95.7K LOC Rust · 6 任务)",
      legendEnterprise: "enterprise-private (2.49M LOC TS · 6 任务)",
      legendEdgeF1: "Edge F1（图谱准确率）",
      legendRecall10: "检索 Recall@10",
      bestBadgeSr: "该行最佳",
      worstBadgeSr: "该行成本最高 / 最慢 / 失败",
      scultaHeading: "sculta (95.7K LOC Rust · 6 任务)",
      scultaSub: "相对 no-mcp (0%) 的 Token 增减 % · 负值代表节省",
      enterpriseHeading: "enterprise-private (2.49M LOC TS Monorepo · 6 任务)",
      enterpriseSub: "相对 no-mcp (0%) 的 Token 增减 % · 负值代表节省",
      ramHeading: "2.49M LOC Monorepo 峰值内存 RSS (MB)",
      ramSub: "冷索引峰值内存占用 · 越低越适合笔记本",
      schemaHeading: "MCP 工具 Schema 开销 (o200k tokens)",
      schemaSub: "每次会话注入的静态 MCP Schema 大小 · 越低越好",
      accuracyScultaHeading: "sculta (Rust) — Edge F1 与 Recall@10",
      accuracyScultaSub: "跨 crate / pub use / turbofish 调用图精度与检索召回",
      accuracyEnterpriseHeading: "enterprise-private (TS) — Edge F1 与 Recall@10",
      accuracyEnterpriseSub: "过滤仅导入调用方与领域/业务流检索精度",
      pillar1Cols: [
        "工具",
        "sculta 冷索引 / 增量",
        "sculta 内存 / 磁盘",
        "enterprise-private 冷索引 / 增量",
        "enterprise-private 内存 / 磁盘",
        "MCP Schema (o200k)",
      ],
      pillar2Cols: [
        "工具",
        "sculta P / R / F1",
        "sculta 漂移",
        "sculta R@5 / R@10",
        "enterprise-private P / R / F1",
        "enterprise-private 漂移",
        "enterprise-private R@5 / R@10",
      ],
      agentCols: ["对比项", "通过 (12)", "总 Token (vs no-mcp)", "未缓存", "平均轮次", "耗时 (s)"],
      repoCols: [
        "对比项",
        "通过 (6)",
        "总 Token (vs no-mcp)",
        "未缓存",
        "轮次 · MCP 占比",
        "耗时 (s)",
      ],
    },
    setupSection: {
      pill: "基准工具与 12 项任务",
      heading: "完整披露基准框架、测试仓库与 12 项真实任务",
      intro: "所有对比项均在独立 macOS 沙盒与预索引工作区上运行，防泄漏审计 0/120（leak = 0）。",
      cards: [
        {
          kicker: "01 · 基准评测框架",
          title: "Harbor 0.28.0 (LocalMacEnvironment)",
          body: "通过 LocalAntigravityOAuthCli（macOS OAuth）执行，每次实验隔离 HOME 与 mcp_config.json（每 arm -n 1），由自动化脚本校验 answer.json 中的精确符号名、调用文件与流程路径。",
          meta: "防泄漏审计：0/120 竞品与 no-mcp 实验访问 docs/remgraph/ 或 .rem-graph/ (leak = 0)",
        },
        {
          kicker: "02 · 6 组对比方案",
          title: "RemGraph vs 4 款 MCP + no-mcp 基线",
          body: "RemGraph 使用 6 个 MCP 工具（Schema 1,556 tok，initialize.instructions 791 tok）。竞品均启用全部官方工具：GitNexus 1.6.12 (17)、codebase-memory-mcp 0.13.0 (17)、colbymchenry/codegraph 1.6.7 (8)、oraios/serena 2.1.0 (22 LSP)，以 no-mcp 为 0% 基线。",
          meta: "双模型对比：gemini-4-hydrogen-high 与 gemini-4-neon-medium",
        },
        {
          kicker: "03 · 2 个目标代码仓",
          title: "sculta (Rust) 与 enterprise-private (TS Monorepo)",
          body: "sculta (wrong-nebula/sculta)：300 文件，约 95.7K LOC Rust 工程（30 个术语，8 条业务流）。enterprise-private：15,178 文件，约 2.49M LOC TypeScript/NestJS/React 私有 Monorepo（302 个术语，83 条业务流）。",
          meta: "12 项确定性任务（每仓 6 项）· 双模型共 144 次实验",
        },
      ],
      tasksHeading: "逐任务明细（12 项任务）",
      tasksSub:
        "切换上方 Gemini 4 Hydrogen High 与 Gemini 4 Neon Medium 标签页，查看每项任务的通过状态、总 Token、轮次与耗时。",
      repoFilterAll: "全部 12 项",
      repoFilterSculta: "sculta (6)",
      repoFilterEnterprise: "enterprise-private (6)",
      taskTableCols: [
        "任务与问题",
        "类别",
        "RemGraph",
        "no-mcp",
        "CBM 0.13",
        "Serena 2.1",
        "CodeGraph 1.6",
        "GitNexus 1.6",
      ],
      taskDescriptions: {},
    },
    page: {
      primaryCta: "探索交互图表",
      secondaryCta: "安装 RemGraph",
      ctaBannerEyebrow: "本地复现",
      ctaBannerTitle: "在您自己的代码仓上削减 Agent Token 成本",
      ctaBannerSub:
        "安装单个原生 Rust 二进制文件，零 LLM 调用完成本地索引，直接对比真实多轮编码会话。",
      ctaBannerPrimary: "下载 RemGraph",
      ctaBannerSecondary: "查看完整基准方法论",
      matrixEyebrow: "四大支柱完整矩阵",
      matrixHeading: "6 组方案全维度对比矩阵",
      matrixSub:
        "Agent 指标以 no-mcp (0%) 为基线展示增减比例并随模型标签页实时切换；系统性能与图谱精度与模型无关。",
      matrixScrollHint: "← 左右滑动表格对比全部 6 组方案 →",
      matrixLegendBest: "该行最佳 / 最低成本",
      matrixLegendWorst: "该行最高成本 / 最慢 / 失败",
      matrixCols: [
        "指标",
        "RemGraph",
        "no-mcp (0% 基线)",
        "CBM 0.13.0",
        "Serena 2.1.0",
        "CodeGraph 1.6.7",
        "GitNexus 1.6.12",
      ],
      matrixFootnotes: [
        "所有 Token 百分比均以 no-mcp = 0.0% 为基准计算：负值（−%）表示节省 Token，正值（+%）表示比 no-mcp 消耗更多 Token。",
        "Harbor 0.28.0 防泄漏审计确认 0/120 竞品与 no-mcp 实验访问过 docs/remgraph/ 或 .rem-graph/（leak = 0）；RemGraph 24 次实验零溢出/截断。",
      ],
    },
    tabs: {
      "agent-tokens": {
        label: "相对 no-mcp 增减 %",
        shortLabel: "Token 增减 %",
        title: "相对 no-mcp (0% 基线) 的 Token 节省 / 增加比例（12 项任务）",
        caption:
          "以 no-mcp (0%) 为中轴的双向条形图：向左（−%）代表节省 Token，向右（+%）代表比 no-mcp 消耗更多 Token。",
        takeaway: {
          "hydrogen-high":
            "在 Gemini 4 Hydrogen High 上，RemGraph 较 no-mcp 节省 −52.6%（4.05M vs 8.55M，12/12 通过），大幅领先 CBM (−14.9%) 与 Serena (−6.0%)；CodeGraph (+7.0%) 与 GitNexus (+20.5%) 反而高于 no-mcp。",
          "neon-medium":
            "在 Gemini 4 Neon Medium 上，RemGraph 是唯一低于 no-mcp 的 MCP 工具（−61.2%，12/12 通过）；其余竞品全部增加 +13.4% 至 +66.4%，且 CodeGraph 与 Serena 降至 11/12。",
        },
        corpus:
          "sculta (95.7K LOC Rust, 6 任务) + enterprise-private (2.49M LOC TS Monorepo, 6 任务)。",
        setup:
          "Harbor 0.28.0 (LocalMacEnvironment + LocalAntigravityOAuthCli)，隔离 HOME 与 mcp_config.json，每 arm -n 1，0/120 泄漏。",
        tradeoff:
          "RemGraph 使用 6 个 MCP 工具（1,556-tok Schema）与项目术语/业务流；竞品启用全部官方 MCP 工具（8–22 个）。",
      },
      "repo-breakdown": {
        label: "分仓库对比 (Rust vs TS)",
        shortLabel: "分仓库对比",
        title: "按仓库对比相对 no-mcp 的 Token 增减 %：sculta vs enterprise-private",
        caption:
          "并排展示 sculta（Rust）与 enterprise-private（2.49M LOC TS）相对 no-mcp (0%) 的 Token 节省（−）与增加（+）。",
        takeaway: {
          "hydrogen-high":
            "RemGraph 在 sculta 节省 −40.6%（其余 MCP 工具均增加 +10.8% 至 +48.1%），在 enterprise-private 节省 −58.9%（CBM −28.5%、Serena −21.5%、CodeGraph −10.8%、GitNexus +5.8%）。",
          "neon-medium":
            "RemGraph 在 sculta 节省 −63.1%、enterprise-private 节省 −59.2%（12/12 通过），其余竞品全部增加 +0.6% 至 +76.9%，且 CodeGraph 与 Serena 在 enterprise-t6 失败（5/6）。",
        },
        corpus:
          "sculta (300 文件, 95.7K LOC Rust) vs enterprise-private (15,178 文件, 2.49M LOC TS/NestJS/React)。",
        setup: "相同的 Harbor 0.28.0 评测框架、统一任务提示词与自动化 JSON 校验脚本。",
        tradeoff:
          "在 Neon Medium sculta 上，no-mcp 因无 MCP 启动开销耗时更短（237.3s vs 310.0s），但 RemGraph 仍节省 −63.1% Token。",
      },
      "system-schema": {
        label: "系统性能与 Schema",
        shortLabel: "系统与 Schema",
        title: "支柱 1：2.49M LOC 峰值内存、增量同步与 MCP Schema 开销",
        caption:
          "左：2.49M LOC enterprise-private 索引峰值内存（MB）。右：MCP 工具静态 Schema（o200k tokens）。越低越好。",
        takeaway: {
          "hydrogen-high":
            "RemGraph 在 2.49M LOC 上峰值内存最低（1,312.5 MB，比 GitNexus 低 4.8×、Serena 低 4.6×、CodeGraph 低 3.9×），增量同步最快（2.15s vs 29–244s），MCP Schema 最小（1,556 tok vs 2,999–16,670 tok）。",
          "neon-medium":
            "RemGraph 在 2.49M LOC 上峰值内存最低（1,312.5 MB，比 GitNexus 低 4.8×、Serena 低 4.6×、CodeGraph 低 3.9×），增量同步最快（2.15s vs 29–244s），MCP Schema 最小（1,556 tok vs 2,999–16,670 tok）。",
        },
        corpus:
          "覆盖 sculta (95.7K LOC) 与 enterprise-private (2.49M LOC)；展开数据表查看完整指标。",
        setup: "测量冷索引、增量同步、峰值 RSS、磁盘占用与 o200k_base MCP tools/list Token 数。",
        tradeoff:
          "codebase-memory-mcp 冷索引 enterprise-private 更快（48.15s vs 149.6s），但 RemGraph 构建了语义与业务流索引，且增量同步快 24.7×（2.15s vs 53.16s）。",
      },
      accuracy: {
        label: "图谱与检索精度",
        shortLabel: "图谱精度",
        title: "支柱 2：确定性调用图 Edge F1 与检索 Recall@10",
        caption:
          "在 sculta (Rust) 与 enterprise-private (TypeScript) 上的确定性 Edge F1 与 Recall@10 评估，越高越好。",
        takeaway: {
          "hydrogen-high":
            "RemGraph 在双仓均实现 Recall@10 = 1.00 与 0.00% 编辑后漂移，Rust Edge F1 = 0.97、TypeScript Edge F1 = 0.89，是唯一同时保持最高图谱 F1、100% 召回与零漂移的工具。",
          "neon-medium":
            "RemGraph 在双仓均实现 Recall@10 = 1.00 与 0.00% 编辑后漂移，Rust Edge F1 = 0.97、TypeScript Edge F1 = 0.89，是唯一同时保持最高图谱 F1、100% 召回与零漂移的工具。",
        },
        corpus: "双仓确定性调用边真值集、编辑后漂移探针及 Recall@5 / Recall@10 检索集。",
        setup: "直接通过 MCP/CLI 查询已索引图谱，不依赖 LLM。",
        tradeoff:
          "CodeGraph 的 Edge F1 与 RemGraph 持平（0.97 / 0.89），但在双仓均出现 33.3% 编辑漂移且 Recall@10 更低（0.80 / 0.77）；CBM 虽无漂移但在 enterprise-private 上 Recall@10 为 0.00。",
      },
    },
    models: {
      "hydrogen-high": {
        id: "hydrogen-high",
        label: "Gemini 4 Hydrogen High",
        shortLabel: "Hydrogen High",
        modelSlug: "gemini/gemini-4-hydrogen-high",
        heroVisual: {
          kicker: "HARBOR 0.28.0 · HYDROGEN HIGH · 相对 NO-MCP (0%)",
          winBadge: "−52.6%",
          headline: "在 Gemini 4 Hydrogen High 上较 no-mcp 节省 52.6% Token（12/12 通过）",
          subline:
            "基线 no-mcp = 0% (8.55M tok)。RemGraph −52.6% (4.05M) vs CBM −14.9%、Serena −6.0%、CodeGraph +7.0%、GitNexus +20.5%。",
        },
        stats: [
          { value: "−52.6%", label: "较 no-mcp 基线节省 Token（12 任务 · Hydrogen High）" },
          { value: "−58.9%", label: "在 enterprise-private (2.49M LOC) 较 no-mcp 节省" },
          { value: "100%", label: "双仓 Recall@10 与 0.00% 编辑后漂移" },
          { value: "1.31 GB", label: "2.49M LOC 峰值内存 · 2.15s 增量同步" },
        ],
        totals: HYDROGEN_TOTALS,
        sculta: HYDROGEN_SCULTA,
        enterprise: HYDROGEN_ENTERPRISE,
        matrixRows: buildMatrixRows("hydrogen-high", {
          total12: "Hydrogen High · 12 项任务（通过 · vs no-mcp）",
          scultaAgent: "Hydrogen High · sculta（6 项 Rust 任务）",
          enterpriseAgent: "Hydrogen High · enterprise-private（6 项 TS 任务）",
          edgeF1Sculta: "支柱 2 · sculta Edge F1 (Precision / Recall)",
          edgeF1Enterprise: "支柱 2 · enterprise-private Edge F1 (P / R)",
          recall10: "支柱 2 · 检索 Recall@10 (sculta / enterprise)",
          postEditDrift: "支柱 2 · 编辑后漂移 % (sculta / enterprise)",
          coldIndex: "支柱 1 · 冷索引耗时 (sculta / enterprise)",
          incSync: "支柱 1 · 增量同步耗时 (sculta / enterprise)",
          peakRam: "支柱 1 · 峰值内存 RSS (sculta / enterprise)",
          mcpSchema: "支柱 1 · MCP Schema 开销 (o200k)",
        }),
      },
      "neon-medium": {
        id: "neon-medium",
        label: "Gemini 4 Neon Medium",
        shortLabel: "Neon Medium",
        modelSlug: "gemini/gemini-4-neon-medium",
        heroVisual: {
          kicker: "HARBOR 0.28.0 · NEON MEDIUM · 相对 NO-MCP (0%)",
          winBadge: "−61.2%",
          headline: "在 Gemini 4 Neon Medium 上较 no-mcp 节省 61.2% Token（12/12 通过）",
          subline:
            "基线 no-mcp = 0% (2.37M tok)。RemGraph 是唯一节省 Token 的工具（−61.2%）；其余竞品增加 +13.4% 至 +66.4%。",
        },
        stats: [
          { value: "−61.2%", label: "较 no-mcp 基线节省 Token（唯一实现节省）" },
          { value: "−63.1%", label: "在 sculta (95.7K LOC Rust) 较 no-mcp 节省" },
          { value: "12/12", label: "通过率（CodeGraph 与 Serena 降至 11/12）" },
          { value: "6.08", label: "平均每任务轮次（6 组方案最低）" },
        ],
        totals: NEON_TOTALS,
        sculta: NEON_SCULTA,
        enterprise: NEON_ENTERPRISE,
        matrixRows: buildMatrixRows("neon-medium", {
          total12: "Neon Medium · 12 项任务（通过 · vs no-mcp）",
          scultaAgent: "Neon Medium · sculta（6 项 Rust 任务）",
          enterpriseAgent: "Neon Medium · enterprise-private（6 项 TS 任务）",
          edgeF1Sculta: "支柱 2 · sculta Edge F1 (Precision / Recall)",
          edgeF1Enterprise: "支柱 2 · enterprise-private Edge F1 (P / R)",
          recall10: "支柱 2 · 检索 Recall@10 (sculta / enterprise)",
          postEditDrift: "支柱 2 · 编辑后漂移 % (sculta / enterprise)",
          coldIndex: "支柱 1 · 冷索引耗时 (sculta / enterprise)",
          incSync: "支柱 1 · 增量同步耗时 (sculta / enterprise)",
          peakRam: "支柱 1 · 峰值内存 RSS (sculta / enterprise)",
          mcpSchema: "支柱 1 · MCP Schema 开销 (o200k)",
        }),
      },
    },
    methodology:
      "全部数据直接源自 Harbor 0.28.0 实测报告（final_benchmark_summary.json、pillar1_and_schema.json、pillar2_accuracy.json），以 no-mcp 为 0% Token 基线。",
    fullReportCta: "阅读完整基准文档 →",
  },
};
