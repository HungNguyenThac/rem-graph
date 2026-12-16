import type { HomeLocale } from "./data";

export type BenchmarkChartId =
  | "monorepo-tokens"
  | "pretraining-trap"
  | "latency-ram"
  | "suite-audit";
export type MatrixCellTone = "best" | "worst";

export interface MatrixCell {
  text: string;
  tone?: MatrixCellTone;
}

export interface MonorepoBarRow {
  id: string;
  label: string;
  shortLabel: string;
  isPrimary?: boolean;
  passRate: string;
  totalTokens: number;
  contentTokens: number;
  overheadTokens: number;
  rawCharsLabel: string;
  deltaLabel: string;
}

export interface PretrainingPairRow {
  id: string;
  label: string;
  shortLabel: string;
  isPrimary?: boolean;
  publicTokens: number;
  publicPass: string;
  privateTokens: number;
  privatePass: string;
  multiplierLabel: string;
  note: string;
}

export interface LatencyMetricRow {
  id: string;
  metric: string;
  tableLabel: string;
  rgMs: number;
  rgRssMib: number;
  cgTsMs: number;
  cgTsRssMib: number;
  cgRustMs: number;
  cgRustRssMib: number;
}

export interface RamBarItem {
  label: string;
  shortLabel: string;
  sub: string;
  tableValue: string;
  gib: number;
  wallLabel: string;
  isPrimary?: boolean;
}

export interface SuiteCategoryRow {
  id: string;
  label: string;
  rgTokens: number;
  noMcpTokens: number;
  cgTsTokens: number;
  cgRustTokens: number;
}

export interface ResearchAuditRow {
  id: string;
  label: string;
  shortLabel: string;
  isPrimary?: boolean;
  qualityScore: number;
  qualityLabel: string;
  apiTokens: number;
  verifiedPaths: string;
}

export interface WasteFixItem {
  id: string;
  num: string;
  tabLabel: string;
  quoteBefore: string;
  quoteHighlight: string;
  quoteAfter: string;
  fixTitle: string;
  fixCommand: string;
  badgeVal: string;
  badgeSub: string;
  cardCategory: string;
  cardTitle: string;
  cardFooter: string;
}

export interface BenchmarkTabMeta {
  label: string;
  shortLabel: string;
  title: string;
  caption: string;
  takeaway: string;
  corpus: string;
  setup: string;
  tradeoff: string;
}

export interface BenchmarkSectionCopy {
  pill: string;
  heading: string;
  subheading: string;
  heroVisual: {
    kicker: string;
    winBadge: string;
    headline: string;
    subline: string;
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
    tokUnit: string;
    rawContextLabel: string;
    passLabel: string;
    peakRssLabel: string;
    qualityLabel: string;
    verifiedPathsLabel: string;
    noJsFallback: string;
    legendContent: string;
    legendOverhead: string;
    bestBadgeSr: string;
    worstBadgeSr: string;
  };
  page: {
    primaryCta: string;
    secondaryCta: string;
    ctaBannerEyebrow: string;
    ctaBannerTitle: string;
    ctaBannerSub: string;
    ctaBannerPrimary: string;
    ctaBannerSecondary: string;
    stats: Array<{ value: string; label: string }>;
    matrixEyebrow: string;
    matrixHeading: string;
    matrixSub: string;
    matrixScrollHint: string;
    matrixLegendBest: string;
    matrixLegendWorst: string;
    matrixCols: [string, string, string, string, string, string];
    matrixRows: Array<{
      metric: string;
      remgraph: MatrixCell;
      noMcp: MatrixCell;
      cgTs: MatrixCell;
      cgRust: MatrixCell;
      jakedismo: MatrixCell;
    }>;
    matrixFootnotes: string[];
  };
  tabs: Record<BenchmarkChartId, BenchmarkTabMeta>;
  monorepo: {
    columns: [string, string, string, string, string];
    rows: MonorepoBarRow[];
  };
  pretraining: {
    publicAxisLabel: string;
    privateAxisLabel: string;
    columns: [string, string, string, string];
    rows: PretrainingPairRow[];
    calloutTitle: string;
    calloutBody: string;
    calloutPoints: Array<{ label: string; text: string }>;
  };
  latencyRam: {
    latencyHeading: string;
    latencySub: string;
    ramHeading: string;
    ramSub: string;
    ramTableRowLabel: string;
    jakedismoNote: string;
    armLabels: {
      remgraph: string;
      cgTs: string;
      cgRust: string;
    };
    columns: [string, string, string, string];
    latencyRows: LatencyMetricRow[];
    ramBars: RamBarItem[];
  };
  suiteAudit: {
    suiteHeading: string;
    suiteSub: string;
    suiteBadge: string;
    suiteAria: string;
    auditHeading: string;
    auditSub: string;
    auditBadge: string;
    auditAria: string;
    armLabels: {
      remgraph: string;
      noMcp: string;
      cgTs: string;
      cgRust: string;
    };
    categories: SuiteCategoryRow[];
    auditRows: ResearchAuditRow[];
    tableColumns: [string, string, string, string, string];
    auditTableRowLabel: string;
    note: string;
  };
  anatomy: {
    pill: string;
    heading: string;
    intro: string;
    tablistLabel: string;
    items: WasteFixItem[];
  };
  methodology: string;
  fullReportCta: string;
}

const MONOREPO_NUMS = {
  rgFull: { total: 78281, content: 34624, overhead: 43657 },
  noMcp: { total: 201603, content: 181449, overhead: 20154 },
  cgTs: { total: 267352, content: 238621, overhead: 28731 },
  cgRust: { total: 444907, content: 372504, overhead: 72403 },
} as const;

const PRETRAINING_NUMS = {
  rgFull: { pub: 63017, priv: 78281 },
  noMcp: { pub: 52158, priv: 201603 },
  cgTs: { pub: 80275, priv: 267352 },
  cgRust: { pub: 119669, priv: 444907 },
} as const;

const LATENCY_BASE: Array<Omit<LatencyMetricRow, "tableLabel">> = [
  {
    id: "callers",
    metric: "callers",
    rgMs: 13.7,
    rgRssMib: 10.9,
    cgTsMs: 94.8,
    cgTsRssMib: 65.4,
    cgRustMs: 125.9,
    cgRustRssMib: 172.6,
  },
  {
    id: "impact",
    metric: "impact",
    rgMs: 15.9,
    rgRssMib: 12.0,
    cgTsMs: 94.7,
    cgTsRssMib: 66.9,
    cgRustMs: 128.4,
    cgRustRssMib: 173.7,
  },
  {
    id: "explore",
    metric: "explore (--skeleton)",
    rgMs: 136.0,
    rgRssMib: 42.6,
    cgTsMs: 510.8,
    cgTsRssMib: 338.1,
    cgRustMs: 203.8,
    cgRustRssMib: 176.6,
  },
];

const SUITE_BASE = {
  code: { rgTokens: 24642, noMcpTokens: 31900, cgTsTokens: 32700, cgRustTokens: 40000 },
  domain: { rgTokens: 30290, noMcpTokens: 37800, cgTsTokens: 35900, cgRustTokens: 131300 },
  flow: { rgTokens: 23349, noMcpTokens: 131957, cgTsTokens: 198776, cgRustTokens: 273563 },
} as const;

const AUDIT_BASE = {
  rg: { qualityScore: 9.5, apiTokens: 198937, verifiedPaths: "100%" },
  cgRust: { qualityScore: 6.5, apiTokens: 206747, verifiedPaths: "100%*" },
  noMcp: { qualityScore: 7.5, apiTokens: 232881, verifiedPaths: "88%" },
  cgTs: { qualityScore: 9.5, apiTokens: 319437, verifiedPaths: "100%" },
} as const;

export const BENCHMARK_COPY: Record<HomeLocale, BenchmarkSectionCopy> = {
  en: {
    pill: "3-ROUND COMPETITIVE BENCHMARK",
    heading: "Cut agent token cost by 61%. Keep monorepo RAM under 1.1 GiB.",
    subheading:
      "Benchmarked against grep+read, CodeGraph TS, and CodeGraph Rust on four public repos and an unseen 2.49M LOC private monorepo. Every live run executes in an isolated MCP sandbox on Apple M4 Pro with zero built-in tool leaks.",
    heroVisual: {
      kicker: "UNSEEN 2.49M LOC MONOREPO · 9 AGENT TASKS",
      winBadge: "−61.2%",
      headline: "61.2% fewer API tokens than grep + read (9/9 pass)",
      subline:
        "3 Code, 3 Domain, and 3 Business Flow tasks on gemini-4-hydrogen-low (o200k_base, 0 built-in tool leaks).",
    },
    explorer: {
      pill: "INTERACTIVE BENCHMARK DATA",
      heading: "Inspect every measurement across all four dimensions",
      tablistLabel: "Interactive benchmark charts",
      toggleTableShow: "View raw data table",
      toggleTableHide: "Hide raw data table",
      tableRegionLabel: "Benchmark raw data table",
      scrollHint: "← Swipe chart or table horizontally →",
      metaLabels: {
        corpus: "CORPUS",
        setup: "TEST SETUP",
        tradeoff: "DISCLOSED TRADE-OFF",
      },
    },
    ui: {
      totalLabel: "Total",
      tokUnit: "tok",
      rawContextLabel: "Raw context",
      passLabel: "Pass",
      peakRssLabel: "Peak RSS (GiB)",
      qualityLabel: "Quality",
      verifiedPathsLabel: "Verified paths",
      noJsFallback:
        "Enable JavaScript to view the interactive chart, or open the raw data table below.",
      legendContent: "Actual content tokens (code & tool payloads)",
      legendOverhead: "System, MCP schema, history replay & thinking",
      bestBadgeSr: "Best in row",
      worstBadgeSr: "Worst / highest cost in row",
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
      stats: [
        { value: "−61.2%", label: "API tokens vs grep + read (2.49M LOC)" },
        { value: "−80.9%", label: "Actual content tokens sent to model" },
        { value: "13.7 ms", label: "callers p50 on TypeScript 424K LOC" },
        { value: "1.09 GiB", label: "2.49M LOC cold-index RAM (+semantic)" },
      ],
      matrixEyebrow: "VERIFIED 3-ROUND MATRIX",
      matrixHeading: "Complete 3-round benchmark matrix",
      matrixSub:
        "Every number cross-checked against raw JSON outputs on Apple M4 Pro (12 cores, 48 GB RAM, macOS 15.7).",
      matrixScrollHint: "← Swipe table horizontally to compare all tools →",
      matrixLegendBest: "Best / lowest cost in row",
      matrixLegendWorst: "Highest cost / slowest / failed in row",
      matrixCols: [
        "Metric",
        "RemGraph",
        "no-mcp (rg+read)",
        "CodeGraph TS (v1.6.7)",
        "CodeGraph Rust (v0.57.1)",
        "Jakedismo (1.0.0)",
      ],
      matrixRows: [
        {
          metric: "Private 2.49M LOC · Pass & API tokens (9 tasks)",
          remgraph: { text: "9/9 · 78,281 (−61.2%)", tone: "best" },
          noMcp: { text: "8/9 · 201,603" },
          cgTs: { text: "6/9 · 267,352" },
          cgRust: { text: "9/9 · 444,907", tone: "worst" },
          jakedismo: { text: "N/A (LLM-bound)" },
        },
        {
          metric: "Private 2.49M LOC · Actual content tokens",
          remgraph: { text: "34,624 (−80.9%)", tone: "best" },
          noMcp: { text: "181,449" },
          cgTs: { text: "238,621" },
          cgRust: { text: "372,504", tone: "worst" },
          jakedismo: { text: "—" },
        },
        {
          metric: "Private 2.49M LOC · Business-flow tasks (3)",
          remgraph: { text: "23,349 tok (−82.3%)", tone: "best" },
          noMcp: { text: "131,957 tok" },
          cgTs: { text: "198,776 tok" },
          cgRust: { text: "273,563 tok", tone: "worst" },
          jakedismo: { text: "—" },
        },
        {
          metric: "Public tokio 93K LOC · Pass & API tokens (9 tasks)",
          remgraph: { text: "9/9 · 63,017 (27.7K content)" },
          noMcp: { text: "9/9 · 52,158 (46.5K content)", tone: "best" },
          cgTs: { text: "9/9 · 80,275" },
          cgRust: { text: "9/9 · 119,669", tone: "worst" },
          jakedismo: { text: "—" },
        },
        {
          metric: "Multi-file research audit (2.49M LOC) · Quality / Tokens¹",
          remgraph: { text: "9.5/10 · 198,937 (100% paths)", tone: "best" },
          noMcp: { text: "7.5/10 · 232,881 (88%)" },
          cgTs: { text: "9.5/10 · 319,437 (100%)", tone: "worst" },
          cgRust: { text: "6.5/10 · 206,747", tone: "worst" },
          jakedismo: { text: "—" },
        },
        {
          metric: "callers / impact p50 (TypeScript 424K LOC)",
          remgraph: { text: "13.7 ms / 15.9 ms (11–12 MiB)", tone: "best" },
          noMcp: { text: "—" },
          cgTs: { text: "94.8 ms / 94.7 ms (66 MiB)" },
          cgRust: { text: "125.9 ms / 128.4 ms (173 MiB)", tone: "worst" },
          jakedismo: { text: "Non-deterministic" },
        },
        {
          metric: "Cold index · TypeScript 424K LOC (Wall · RAM)",
          remgraph: { text: "17.9 s AST / 22.0 s +sem (624 MiB)" },
          noMcp: { text: "N/A" },
          cgTs: { text: "86.0 s (1.84 GiB)" },
          cgRust: { text: "14.8 s AST (507 MiB)", tone: "best" },
          jakedismo: { text: "Timeout (>180 s)", tone: "worst" },
        },
        {
          metric: "Cold index · 2.49M LOC (Peak RAM · Wall)²",
          remgraph: { text: "1.09 GiB (+sem · 157–195 s)", tone: "best" },
          noMcp: { text: "N/A" },
          cgTs: { text: "5.62 GiB (AST · 60.1 s)", tone: "worst" },
          cgRust: { text: "1.53 GiB (AST · 115.5 s)" },
          jakedismo: { text: "Did not finish", tone: "worst" },
        },
        {
          metric: "Incremental sync · TypeScript 424K (1 / 10 files)",
          remgraph: { text: "60–68 ms / 6.2 s (522 MiB)", tone: "best" },
          noMcp: { text: "N/A" },
          cgTs: { text: "173.7 s / Timeout (>180 s)", tone: "worst" },
          cgRust: { text: "185 ms / 19.4 s (1.0 GiB)" },
          jakedismo: { text: "—" },
        },
        {
          metric: "MCP tools/list schema (o200k) & Multi-worktree",
          remgraph: { text: "1,025 (5 tools) / 1,197 (6 w/ flows) · Layer-Lens +3 MiB" },
          noMcp: { text: "0 tok", tone: "best" },
          cgTs: { text: "465 tok (1 tool) · No layers" },
          cgRust: { text: "1,378 tok (4 tools) · No layers", tone: "worst" },
          jakedismo: { text: "940 tok (4 tools) · No layers" },
        },
      ],
      matrixFootnotes: [
        "¹ Research audit 9.5/10 (198,937 tok) was recorded on RemGraph v0.63 + Terms/Flows/Guard Hooks. In the single-shot Round 3 run (1a13f2e), tool exec dropped −51.9% (2.26 s) with the smallest raw context (91.8K chars, 100% paths), while the LLM missed an unindexed Grafana JSON file via local glob (6.5/10).",
        "² Cold-index wall time on 2.49M LOC ranged 157–195 s across two runs because RemGraph builds full offline semantic embeddings; CodeGraph TS (60.1 s) and CodeGraph Rust (115.5 s) index AST only.",
      ],
    },
    tabs: {
      "monorepo-tokens": {
        label: "Token Cost (2.49M LOC)",
        shortLabel: "2.49M Tokens",
        title: "Live Agent API Tokens on an Unseen 2.49M LOC Monorepo",
        caption:
          "Horizontal stacked bar chart comparing total API tokens (actual content vs fixed overhead) across 3 Code, 3 Domain, and 3 Business Flow tasks. Lower is better.",
        takeaway:
          "RemGraph finishes 9/9 tasks in 78.3K API tokens: 61.2% less than grep+read, 70.7% less than CodeGraph TS, and 82.4% less than CodeGraph Rust, with 80.9% fewer content tokens.",
        corpus: "Private enterprise monorepo (2.49M LOC, 11,842 files, 273K nodes, 842K edges).",
        setup:
          "gemini-4-hydrogen-low, o200k_base tokenizer, isolated git sandboxes with PreToolUse deny-all hook (0 built-in tool leaks).",
        tradeoff:
          "RemGraph uses declared Terms + Flows for domain navigation; raw shell grep+read pays 0 MCP schema overhead yet still burns 2.58× more total tokens.",
      },
      "pretraining-trap": {
        label: "Public vs Private Trap",
        shortLabel: "Pretraining Trap",
        title: "Why Pretraining-Memorized Repos Skew Benchmarks",
        caption:
          "Slope comparison of total API tokens on public tokio (93K LOC, seen in pretraining) versus a private 2.49M LOC enterprise monorepo (zero memorization).",
        takeaway:
          "Across a 27× larger unseen codebase, RemGraph grows only 1.24× (63.0K → 78.3K, 9/9). Bare grep+read jumps 3.87× (52.2K → 201.6K, 8/9) and CodeGraph TS drops to 6/9 at 267.4K.",
        corpus:
          "Public tokio (93K LOC, 9 tasks) vs private enterprise monorepo (2.49M LOC, 9 tasks).",
        setup:
          "Identical harness, model, and tokenizer on both repositories so only codebase size and pretraining familiarity vary.",
        tradeoff:
          "On memorized public tokio, grep+read pays 0 MCP schema tokens (52.2K vs 63.0K uncached total), yet RemGraph still sends 40.5% fewer content tokens (27.7K vs 46.5K).",
      },
      "latency-ram": {
        label: "Latency & Peak RAM",
        shortLabel: "Latency & RAM",
        title: "Deterministic Query Latency (424K LOC) & Cold-Index Peak RAM (2.49M LOC)",
        caption:
          "Median cold CLI query latency on TypeScript (424K LOC) alongside full cold-index peak resident memory on the 2.49M LOC monorepo.",
        takeaway:
          "RemGraph answers callers in 13.7 ms (9.2× faster than CodeGraph Rust, 6.9× faster than CodeGraph TS) and indexes 2.49M LOC with offline semantic embeddings in 1.09 GiB RAM, fitting safely on a 16 GB laptop alongside an IDE.",
        corpus:
          "microsoft/TypeScript (424K LOC) for CLI latency; 2.49M LOC monorepo for peak cold-index RAM.",
        setup:
          "Cold CLI process per call and /usr/bin/time -l peak RSS on isolated APFS clones (REM_GRAPH_NO_DAEMON=1).",
        tradeoff:
          "CodeGraph TS (60.1 s) and CodeGraph Rust (115.5 s) finish 2.49M LOC cold-index wall time faster by skipping embeddings; RemGraph indexes AST + embeddings in 157–195 s, while 10-file incremental sync takes 6.2 s vs 19.4 s (CodeGraph Rust) and >180 s timeout (CodeGraph TS).",
      },
      "suite-audit": {
        label: "Task Breakdown & Audit",
        shortLabel: "Suite & Audit",
        title: "Token Cost by Task Type & Multi-File Research Audit (2.49M LOC)",
        caption:
          "Left: 2.49M LOC API token split across Code (3), Domain (3), and Business Flow (3) tasks. Right: multi-file codebase audit comparing API tokens and verified 10-point quality scores.",
        takeaway:
          "Savings widen sharply as tasks cross module boundaries: on Business Flows, RemGraph uses 23.3K tokens vs 132.0K (no-mcp), 198.8K (CodeGraph TS), and 273.6K (CodeGraph Rust). On the multi-file audit, RemGraph ties CodeGraph TS at 9.5/10 while spending 37.7% fewer tokens.",
        corpus:
          "2.49M LOC private enterprise monorepo — 9 scoped tasks (Suite B) + 10-point multi-file research audit (Suite C).",
        setup:
          "Same isolated MCP sandboxes (0 built-in leaks) on Suite B; standard coding-agent workflow with local file reads allowed on Suite C.",
        tradeoff:
          "CodeGraph Rust finished the research audit in 206.7K tokens but scored 6.5/10 due to a false claim; CodeGraph TS matched 9.5/10 but consumed 319.4K tokens (178.3K raw chars).",
      },
    },
    monorepo: {
      columns: ["Arm", "Pass", "Total API Tokens", "Content Tokens", "Raw Context"],
      rows: [
        {
          id: "rg-full",
          label: "RemGraph",
          shortLabel: "RemGraph",
          isPrimary: true,
          passRate: "9/9",
          totalTokens: MONOREPO_NUMS.rgFull.total,
          contentTokens: MONOREPO_NUMS.rgFull.content,
          overheadTokens: MONOREPO_NUMS.rgFull.overhead,
          rawCharsLabel: "87.1K chars",
          deltaLabel: "−61.2%",
        },
        {
          id: "no-mcp",
          label: "no-mcp (glob + rg + read)",
          shortLabel: "no-mcp",
          passRate: "8/9",
          totalTokens: MONOREPO_NUMS.noMcp.total,
          contentTokens: MONOREPO_NUMS.noMcp.content,
          overheadTokens: MONOREPO_NUMS.noMcp.overhead,
          rawCharsLabel: "235.0K chars",
          deltaLabel: "baseline",
        },
        {
          id: "cg-ts",
          label: "CodeGraph TS (v1.6.7)",
          shortLabel: "CodeGraph TS",
          passRate: "6/9",
          totalTokens: MONOREPO_NUMS.cgTs.total,
          contentTokens: MONOREPO_NUMS.cgTs.content,
          overheadTokens: MONOREPO_NUMS.cgTs.overhead,
          rawCharsLabel: "440.1K chars",
          deltaLabel: "+32.6%",
        },
        {
          id: "cg-rust",
          label: "CodeGraph Rust (v0.57.1)",
          shortLabel: "CodeGraph Rust",
          passRate: "9/9",
          totalTokens: MONOREPO_NUMS.cgRust.total,
          contentTokens: MONOREPO_NUMS.cgRust.content,
          overheadTokens: MONOREPO_NUMS.cgRust.overhead,
          rawCharsLabel: "584.6K chars",
          deltaLabel: "+120.7%",
        },
      ],
    },
    pretraining: {
      publicAxisLabel: "Public tokio (93K LOC)",
      privateAxisLabel: "Private monorepo (2.49M LOC)",
      columns: ["Arm", "Public tokio (93K)", "Private Monorepo (2.49M)", "Scale Factor"],
      rows: [
        {
          id: "rg",
          label: "RemGraph",
          shortLabel: "RemGraph",
          isPrimary: true,
          publicTokens: PRETRAINING_NUMS.rgFull.pub,
          publicPass: "9/9",
          privateTokens: PRETRAINING_NUMS.rgFull.priv,
          privatePass: "9/9",
          multiplierLabel: "1.24×",
          note: "Flat cost across 27× more code",
        },
        {
          id: "no-mcp",
          label: "no-mcp (rg + read)",
          shortLabel: "no-mcp",
          publicTokens: PRETRAINING_NUMS.noMcp.pub,
          publicPass: "9/9",
          privateTokens: PRETRAINING_NUMS.noMcp.priv,
          privatePass: "8/9",
          multiplierLabel: "3.87×",
          note: "Memorization shortcut disappears",
        },
        {
          id: "cg-ts",
          label: "CodeGraph TS (v1.6.7)",
          shortLabel: "CodeGraph TS",
          publicTokens: PRETRAINING_NUMS.cgTs.pub,
          publicPass: "9/9",
          privateTokens: PRETRAINING_NUMS.cgTs.priv,
          privatePass: "6/9",
          multiplierLabel: "3.33×",
          note: "Context bloat + missed domain symbols",
        },
        {
          id: "cg-rust",
          label: "CodeGraph Rust (v0.57.1)",
          shortLabel: "CodeGraph Rust",
          publicTokens: PRETRAINING_NUMS.cgRust.pub,
          publicPass: "9/9",
          privateTokens: PRETRAINING_NUMS.cgRust.priv,
          privatePass: "9/9",
          multiplierLabel: "3.72×",
          note: "Verbose payloads across 5 med turns",
        },
      ],
      calloutTitle: "Why benchmarks on famous open-source repos can mislead you",
      calloutBody:
        "Models trained on GitHub already know where tokio's sync/broadcast.rs or express's router live. On those repos, bare ripgrep looks artificially cheap because the agent guesses exact paths in one shot and pays zero MCP schema tokens.",
      calloutPoints: [
        {
          label: "Memorized paths hide discovery cost",
          text: "On public tokio, no-mcp wins uncached totals (52.2K vs 63.0K), yet RemGraph already reads 40.5% fewer actual content tokens (27.7K vs 46.5K).",
        },
        {
          label: "Private repos expose blind-search decay",
          text: "On a 2.49M LOC internal monorepo with custom domain language, the model cannot guess file paths: no-mcp jumps 3.87× to 201.6K tokens and misses cross-module checks (8/9).",
        },
        {
          label: "Deterministic graph + Terms stay flat",
          text: "RemGraph resolves exact symbols, callers, and declared business flows locally, holding total cost at 78.3K tokens and 9/9 accuracy regardless of repo size.",
        },
      ],
    },
    latencyRam: {
      latencyHeading: "Query Latency p50 (TypeScript · 424K LOC)",
      latencySub: "Cold CLI process per call · lower is faster",
      ramHeading: "Cold-Index Peak RAM (Private Monorepo · 2.49M LOC)",
      ramSub: "Peak RSS measured via /usr/bin/time -l · lower is safer for laptops",
      ramTableRowLabel: "Cold-index Peak RAM (2.49M LOC)",
      jakedismoNote:
        "Jakedismo (1.0.0) timed out (>180 s, crashed) indexing TypeScript (424K LOC) and requires an external LLM for queries. On 2.49M LOC hot-paths, RemGraph runs directory explore in 18.9 ms and Class#method node in 13.5 ms.",
      armLabels: {
        remgraph: "RemGraph",
        cgTs: "CodeGraph TS (v1.6.7)",
        cgRust: "CodeGraph Rust (v0.57.1)",
      },
      columns: ["Metric", "RemGraph", "CodeGraph TS (v1.6.7)", "CodeGraph Rust (v0.57.1)"],
      latencyRows: [
        { ...LATENCY_BASE[0], tableLabel: "callers p50 (424K LOC)" },
        { ...LATENCY_BASE[1], tableLabel: "impact p50 (424K LOC)" },
        { ...LATENCY_BASE[2], tableLabel: "explore --skeleton (424K LOC)" },
      ],
      ramBars: [
        {
          label: "RemGraph (+100% semantic)",
          shortLabel: "RemGraph (+sem)",
          sub: "AST + SQLite/FTS5 + 32 MB static embeddings",
          tableValue: "1.09 GiB (+semantic)",
          gib: 1.09,
          wallLabel: "157–195 s wall",
          isPrimary: true,
        },
        {
          label: "CodeGraph Rust (AST-only)",
          shortLabel: "CodeGraph Rust (AST)",
          sub: "No semantic model · no Layer-Lens",
          tableValue: "1.53 GiB (AST-only)",
          gib: 1.53,
          wallLabel: "115.5 s wall",
        },
        {
          label: "CodeGraph TS (AST-only · Node 22)",
          shortLabel: "CodeGraph TS (AST)",
          sub: "WASM tree-sitter · 5.2× higher RAM",
          tableValue: "5.62 GiB (AST-only)",
          gib: 5.62,
          wallLabel: "60.1 s wall",
        },
      ],
    },
    suiteAudit: {
      suiteHeading: "API Tokens by Task Category (2.49M LOC)",
      suiteSub: "3 Code · 3 Domain · 3 Business Flow tasks · lower is better",
      suiteBadge: "−82.3% ON FLOWS",
      suiteAria: "Grouped bar chart of API tokens by Code, Domain, and Business Flow categories",
      auditHeading: "Multi-File Research Audit (2.49M LOC)",
      auditSub: "Total API tokens (bars) + verified 10-point audit rubric score",
      auditBadge: "9.5/10 · 198.9K TOK",
      auditAria:
        "Horizontal bar chart comparing multi-file research audit tokens and quality scores",
      armLabels: {
        remgraph: "RemGraph",
        noMcp: "no-mcp",
        cgTs: "CodeGraph TS",
        cgRust: "CodeGraph Rust",
      },
      categories: [
        { id: "code", label: "Code (3 tasks)", ...SUITE_BASE.code },
        { id: "domain", label: "Domain (3 tasks)", ...SUITE_BASE.domain },
        { id: "flow", label: "Business Flows (3 tasks)", ...SUITE_BASE.flow },
      ],
      auditRows: [
        {
          id: "rg",
          label: "RemGraph (9.5/10)",
          shortLabel: "RemGraph",
          isPrimary: true,
          qualityLabel: "9.5/10",
          ...AUDIT_BASE.rg,
        },
        {
          id: "cg-rust",
          label: "CodeGraph Rust (6.5/10)",
          shortLabel: "CodeGraph Rust",
          qualityLabel: "6.5/10",
          ...AUDIT_BASE.cgRust,
        },
        {
          id: "no-mcp",
          label: "no-mcp (7.5/10)",
          shortLabel: "no-mcp",
          qualityLabel: "7.5/10",
          ...AUDIT_BASE.noMcp,
        },
        {
          id: "cg-ts",
          label: "CodeGraph TS (9.5/10)",
          shortLabel: "CodeGraph TS",
          qualityLabel: "9.5/10",
          ...AUDIT_BASE.cgTs,
        },
      ],
      tableColumns: ["Suite / Benchmark", "RemGraph", "no-mcp", "CodeGraph TS", "CodeGraph Rust"],
      auditTableRowLabel: "Research audit (Quality · API tok)",
      note: "Across Business Flows, CodeGraph Rust burns 11.7× more tokens than RemGraph (273.6K vs 23.3K), while CodeGraph TS misses 2/3 Domain tasks (1/3 pass) despite lower Domain token totals.",
    },
    anatomy: {
      pill: "TOKEN EFFICIENCY ARCHITECTURE",
      heading: "Where AI coding agents waste tokens and how RemGraph stops it",
      intro:
        "Coding agents rarely spend their budget on the final answer. Most of the bill comes from four structural leaks inside the multi-turn tool loop.",
      tablistLabel: "Token leak mechanisms and RemGraph fixes",
      items: [
        {
          id: "mcp-handshake",
          num: "01",
          tabLabel: "MCP Handshake",
          quoteBefore:
            "Every turn re-sends your full MCP tool schemas and instructions, burning 10–15K tokens before a 5-turn session even reads code. ",
          quoteHighlight:
            "RemGraph hides unused flow tools automatically and keeps instructions under 3 KB — cutting static handshake cost from 3,646 to 1,743 tokens (−52.2%).",
          quoteAfter: "",
          fixTitle: "Dynamic tool visibility & <3 KB instructions",
          fixCommand: "tools/list: 1,025 tok (5 tools) · instructions 2.7 KB",
          badgeVal: "−52.2%",
          badgeSub: "STATIC HANDSHAKE",
          cardCategory: "01 · PAID EVERY TURN",
          cardTitle: "Oversized MCP schemas & instructions",
          cardFooter: "Dynamic visibility · 2.7 KB",
        },
        {
          id: "whole-file-dumps",
          num: "02",
          tabLabel: "Whole-File Dumps",
          quoteBefore:
            "Without a code graph, agents grep broad terms and open 800-line files end-to-end, burning 181K–373K content tokens across 9 tasks. ",
          quoteHighlight:
            "RemGraph returns compact structural skeletons first and caps raw reads via Guard Hooks — slashing actual content tokens sent to the model by 80.9%.",
          quoteAfter: "",
          fixTitle: "Skeleton-first queries + Project-local Guard Hooks",
          fixCommand: "explore --skeleton · maxSnippetLines: 0 · 250-line cap",
          badgeVal: "−80.9%",
          badgeSub: "CONTENT TOKENS",
          cardCategory: "02 · 181K–373K TOK",
          cardTitle: "Broad ripgrep loops & whole-file dumps",
          cardFooter: "Skeleton-first + Guard Hooks",
        },
        {
          id: "jargon-flows",
          num: "03",
          tabLabel: "Jargon & Flows",
          quoteBefore:
            "Specs say 'payment webhook' while code says settleIncomingHook, forcing agents to guess filenames or dump full 75-flow lists (26.2 KB per call). ",
          quoteHighlight:
            "Terms Gate lifts declared phrase hits from 17% → 96% and query-filtered Business Flows trim Turn-1 output to 258–954 chars — cutting flow tokens by 82.3% vs grep+read.",
          quoteAfter: "",
          fixTitle: "Terms Gate + query-filtered Business Flows",
          fixCommand: "terms.json + rem_graph_flow(query=...)",
          badgeVal: "−82.3%",
          badgeSub: "FLOW TOKENS",
          cardCategory: "03 · 132K–274K TOK",
          cardTitle: "Product jargon mismatch & unfiltered lists",
          cardFooter: "Terms Gate + filtered flows",
        },
        {
          id: "serial-turns",
          num: "04",
          tabLabel: "Serial Tool Turns",
          quoteBefore:
            "Reading 4 symbols across 4 separate turns forces stateless LLM loops to replay the full prompt and prior tool outputs four times. ",
          quoteHighlight:
            "One batched Turn-2 rem_graph_node call pulls 2–4 pinned symbols with verified caller/callee trails — collapsing median turns from 4–5 down to 3.0.",
          quoteAfter: "",
          fixTitle: "Batched multi-symbol graph reads",
          fixCommand: "rem_graph_node(symbols: [file#A, file#B, file#C])",
          badgeVal: "3.0",
          badgeSub: "MEDIAN TURNS",
          cardCategory: "04 · O(T²) REPLAY",
          cardTitle: "Sequential single-symbol tool turns",
          cardFooter: "Batched Turn-2 node reads",
        },
      ],
    },
    methodology:
      "All numbers come from repeatable local harnesses (tiktoken o200k_base, /usr/bin/time -l, isolated APFS clones, 18/18 static H2H regression gates passed with 0 failures). Callers parity vs CodeGraph Rust: Jaccard 1.000 across all 4 public corpora.",
    fullReportCta: "Read full benchmark methodology →",
  },

  vi: {
    pill: "BENCHMARK ĐỐI ĐẦU 3 ĐỢT",
    heading: "Giảm 61% chi phí token agent. Giữ RAM monorepo dưới 1.1 GiB.",
    subheading:
      "Đối chiếu trực tiếp với grep+read, CodeGraph TS và CodeGraph Rust trên 4 kho mã mở và một monorepo doanh nghiệp nội bộ 2.49M LOC. Mọi phiên chạy đều thực hiện trên Apple M4 Pro trong sandbox MCP cách ly hoàn toàn, không rò rỉ tool tích hợp.",
    heroVisual: {
      kicker: "MONOREPO NỘI BỘ 2.49M LOC · 9 TÁC VỤ AGENT",
      winBadge: "−61.2%",
      headline: "Ít hơn 61.2% API token so với grep + read (đạt 9/9)",
      subline:
        "Gồm 3 bài Code, 3 bài Domain và 3 bài Business Flow trên gemini-4-hydrogen-low (o200k_base, 0 rò rỉ tool).",
    },
    explorer: {
      pill: "DỮ LIỆU BENCHMARK TƯƠNG TÁC",
      heading: "Kiểm tra trực tiếp từng phép đo ở cả 4 chiều đánh giá",
      tablistLabel: "Biểu đồ benchmark tương tác",
      toggleTableShow: "Xem bảng số liệu gốc",
      toggleTableHide: "Ẩn bảng số liệu gốc",
      tableRegionLabel: "Bảng dữ liệu benchmark gốc",
      scrollHint: "← Vuốt ngang biểu đồ hoặc bảng để xem đầy đủ →",
      metaLabels: {
        corpus: "KHO MÃ ĐO",
        setup: "CẤU HÌNH ĐO",
        tradeoff: "ĐÁNH ĐỔI ĐƯỢC NÊU RÕ",
      },
    },
    ui: {
      totalLabel: "Tổng",
      tokUnit: "tok",
      rawContextLabel: "Ngữ cảnh thô",
      passLabel: "Đạt",
      peakRssLabel: "Peak RSS (GiB)",
      qualityLabel: "Chất lượng",
      verifiedPathsLabel: "Đường dẫn xác thực",
      noJsFallback: "Bật JavaScript để xem biểu đồ tương tác, hoặc mở bảng số liệu gốc bên dưới.",
      legendContent: "Token nội dung thực (mã nguồn & payload tool)",
      legendOverhead: "System prompt, MCP schema, replay lịch sử & thinking",
      bestBadgeSr: "Tốt nhất / thấp nhất hàng",
      worstBadgeSr: "Cao nhất / chậm nhất / lỗi trong hàng",
    },
    page: {
      primaryCta: "Xem biểu đồ tương tác",
      secondaryCta: "Cài đặt RemGraph",
      ctaBannerEyebrow: "TÁI LẬP NGAY TRÊN MÁY BẠN",
      ctaBannerTitle: "Cắt giảm hóa đơn token agent trên chính kho mã của bạn",
      ctaBannerSub:
        "Cài một binary Rust duy nhất, lập chỉ mục cục bộ không gọi LLM và tự so sánh trên phiên agent nhiều turn của đội ngũ.",
      ctaBannerPrimary: "Tải RemGraph",
      ctaBannerSecondary: "Phương pháp benchmark đầy đủ",
      stats: [
        { value: "−61.2%", label: "API token so với grep + read (2.49M LOC)" },
        { value: "−80.9%", label: "Token nội dung thực gửi vào model" },
        { value: "13.7 ms", label: "callers p50 trên TypeScript 424K LOC" },
        { value: "1.09 GiB", label: "RAM cold-index 2.49M LOC (+semantic)" },
      ],
      matrixEyebrow: "MA TRẬN ĐỐI CHIẾU 3 ĐỢT",
      matrixHeading: "Bảng tổng hợp đầy đủ 3 đợt benchmark",
      matrixSub:
        "Toàn bộ số liệu đối chiếu từ JSON gốc trên Apple M4 Pro (12 nhân, 48 GB RAM, macOS 15.7).",
      matrixScrollHint: "← Vuốt ngang bảng để so sánh toàn bộ công cụ →",
      matrixLegendBest: "Tốt nhất / thấp nhất theo hàng",
      matrixLegendWorst: "Cao nhất / chậm nhất / lỗi theo hàng",
      matrixCols: [
        "Chỉ số",
        "RemGraph",
        "no-mcp (rg+read)",
        "CodeGraph TS (v1.6.7)",
        "CodeGraph Rust (v0.57.1)",
        "Jakedismo (1.0.0)",
      ],
      matrixRows: [
        {
          metric: "Monorepo nội bộ 2.49M · Đạt & API token (9 tác vụ)",
          remgraph: { text: "9/9 · 78,281 (−61.2%)", tone: "best" },
          noMcp: { text: "8/9 · 201,603" },
          cgTs: { text: "6/9 · 267,352" },
          cgRust: { text: "9/9 · 444,907", tone: "worst" },
          jakedismo: { text: "N/A (phụ thuộc LLM)" },
        },
        {
          metric: "Monorepo nội bộ 2.49M · Token nội dung thực",
          remgraph: { text: "34,624 (−80.9%)", tone: "best" },
          noMcp: { text: "181,449" },
          cgTs: { text: "238,621" },
          cgRust: { text: "372,504", tone: "worst" },
          jakedismo: { text: "—" },
        },
        {
          metric: "Monorepo nội bộ 2.49M · 3 tác vụ Business Flow",
          remgraph: { text: "23,349 tok (−82.3%)", tone: "best" },
          noMcp: { text: "131,957 tok" },
          cgTs: { text: "198,776 tok" },
          cgRust: { text: "273,563 tok", tone: "worst" },
          jakedismo: { text: "—" },
        },
        {
          metric: "tokio công khai 93K · Đạt & API token (9 tác vụ)",
          remgraph: { text: "9/9 · 63,017 (27.7K nội dung)" },
          noMcp: { text: "9/9 · 52,158 (46.5K nội dung)", tone: "best" },
          cgTs: { text: "9/9 · 80,275" },
          cgRust: { text: "9/9 · 119,669", tone: "worst" },
          jakedismo: { text: "—" },
        },
        {
          metric: "Rà soát mã nguồn đa file (2.49M) · Chất lượng / Token¹",
          remgraph: { text: "9.5/10 · 198,937 (100% đường dẫn)", tone: "best" },
          noMcp: { text: "7.5/10 · 232,881 (88%)" },
          cgTs: { text: "9.5/10 · 319,437 (100%)", tone: "worst" },
          cgRust: { text: "6.5/10 · 206,747", tone: "worst" },
          jakedismo: { text: "—" },
        },
        {
          metric: "Độ trễ callers / impact p50 (TypeScript 424K)",
          remgraph: { text: "13.7 ms / 15.9 ms (11–12 MiB)", tone: "best" },
          noMcp: { text: "—" },
          cgTs: { text: "94.8 ms / 94.7 ms (66 MiB)" },
          cgRust: { text: "125.9 ms / 128.4 ms (173 MiB)", tone: "worst" },
          jakedismo: { text: "Phi tất định (phụ thuộc LLM)" },
        },
        {
          metric: "Cold index · TypeScript 424K (Thời gian · RAM)",
          remgraph: { text: "17.9 s AST / 22.0 s +sem (624 MiB)" },
          noMcp: { text: "N/A" },
          cgTs: { text: "86.0 s (1.84 GiB)" },
          cgRust: { text: "14.8 s AST (507 MiB)", tone: "best" },
          jakedismo: { text: "Quá giờ (>180 s)", tone: "worst" },
        },
        {
          metric: "Cold index · 2.49M LOC (Peak RAM · Thời gian)²",
          remgraph: { text: "1.09 GiB (+sem · 157–195 s)", tone: "best" },
          noMcp: { text: "N/A" },
          cgTs: { text: "5.62 GiB (AST · 60.1 s)", tone: "worst" },
          cgRust: { text: "1.53 GiB (AST · 115.5 s)" },
          jakedismo: { text: "Không hoàn thành", tone: "worst" },
        },
        {
          metric: "Incremental sync · TypeScript 424K (1 / 10 file)",
          remgraph: { text: "60–68 ms / 6.2 s (522 MiB)", tone: "best" },
          noMcp: { text: "N/A" },
          cgTs: { text: "173.7 s / Quá giờ (>180 s)", tone: "worst" },
          cgRust: { text: "185 ms / 19.4 s (1.0 GiB)" },
          jakedismo: { text: "—" },
        },
        {
          metric: "MCP schema (o200k) & Đa worktree",
          remgraph: { text: "1,025 (5 tool) / 1,197 (6 khi có flow) · Layer-Lens +3 MiB" },
          noMcp: { text: "0 tok", tone: "best" },
          cgTs: { text: "465 tok (1 tool) · Không có" },
          cgRust: { text: "1,378 tok (4 tool) · Không có", tone: "worst" },
          jakedismo: { text: "940 tok (4 tool) · Không có" },
        },
      ],
      matrixFootnotes: [
        "¹ Điểm rà soát đa file 9.5/10 (198,937 token) được đo trên RemGraph v0.63 + Terms/Flows/Guard Hooks. Ở lần chạy đơn Đợt 3 (1a13f2e), thời gian chạy tool giảm −51.9% (2.26 s) với ngữ cảnh gọn nhất (91.8K ký tự, 100% đường dẫn đúng), nhưng model bỏ sót file JSON Grafana chưa index qua glob cục bộ (6.5/10).",
        "² Thời gian thực chạy (wall time) khi cold-index 2.49M LOC dao động 157–195 s qua hai lần đo vì RemGraph tạo đủ semantic embedding ngoại tuyến; CodeGraph TS (60.1 s) và CodeGraph Rust (115.5 s) chỉ index AST.",
      ],
    },
    tabs: {
      "monorepo-tokens": {
        label: "Chi phí Token (2.49M LOC)",
        shortLabel: "Token 2.49M",
        title: "Tổng API Token thực tế trên Monorepo nội bộ 2.49M LOC",
        caption:
          "Biểu đồ cột ngang xếp chồng so sánh tổng API token (token nội dung thực và phần overhead cố định) trên 3 bài Code, 3 bài Domain và 3 bài Business Flow. Càng thấp càng tốt.",
        takeaway:
          "RemGraph hoàn thành 9/9 tác vụ với 78.3K API token: thấp hơn 61.2% so với grep+read, 70.7% so với CodeGraph TS và 82.4% so với CodeGraph Rust, đồng thời giảm 80.9% token nội dung.",
        corpus: "Monorepo doanh nghiệp nội bộ (2.49M LOC, 11,842 file, 273K node, 842K cạnh).",
        setup:
          "gemini-4-hydrogen-low, tokenizer o200k_base, sandbox git cách ly kèm PreToolUse hook chặn tool mặc định (0 rò rỉ tool).",
        tradeoff:
          "RemGraph tận dụng Terms + Flows khai báo theo nghiệp vụ; grep+read thuần không tốn MCP schema nhưng vẫn tiêu thụ tổng token gấp 2.58×.",
      },
      "pretraining-trap": {
        label: "Bẫy Repo Pre-train",
        shortLabel: "Bẫy Pre-train",
        title: "Vì sao benchmark trên repo mở phổ biến dễ làm lệch kết quả",
        caption:
          "Biểu đồ độ dốc đối chiếu tổng API token giữa repo công khai tokio (93K LOC, có trong dữ liệu huấn luyện) và monorepo nội bộ 2.49M LOC (hoàn toàn mới với model).",
        takeaway:
          "Khi mã nguồn lớn gấp 27× và không nằm trong trí nhớ model, RemGraph chỉ tăng 1.24× (63.0K → 78.3K, 9/9). Trong khi đó grep+read tăng 3.87× (52.2K → 201.6K, còn 8/9) và CodeGraph TS tụt xuống 6/9 ở mức 267.4K.",
        corpus: "tokio công khai (93K LOC, 9 tác vụ) so với monorepo nội bộ (2.49M LOC, 9 tác vụ).",
        setup:
          "Giữ nguyên harness, model và tokenizer trên cả hai kho mã để chỉ đo tác động của quy mô và mức độ quen thuộc pre-train.",
        tradeoff:
          "Trên tokio công khai, grep+read không tốn MCP schema (52.2K vs 63.0K tổng chưa cache), nhưng RemGraph vẫn đọc ít hơn 40.5% token nội dung thực (27.7K vs 46.5K).",
      },
      "latency-ram": {
        label: "Độ trễ & Peak RAM",
        shortLabel: "Độ trễ & RAM",
        title: "Độ trễ truy vấn xác định (424K LOC) & Peak RAM khi index (2.49M LOC)",
        caption:
          "Độ trễ trung vị (p50) lệnh CLI độc lập trên TypeScript (424K LOC) cùng mức RAM đỉnh (Peak RSS) khi cold-index toàn bộ monorepo 2.49M LOC.",
        takeaway:
          "RemGraph trả lời callers trong 13.7 ms (nhanh hơn CodeGraph Rust 9.2×, CodeGraph TS 6.9×) và index 2.49M LOC kèm semantic embedding ngoại tuyến chỉ tốn 1.09 GiB RAM, chạy gọn trên laptop 16 GB cùng IDE.",
        corpus:
          "microsoft/TypeScript (424K LOC) cho độ trễ CLI; monorepo 2.49M LOC cho Peak RAM cold-index.",
        setup:
          "Mỗi lệnh chạy tiến trình CLI độc lập, đo Peak RSS bằng /usr/bin/time -l trên bản sao APFS riêng (REM_GRAPH_NO_DAEMON=1).",
        tradeoff:
          "CodeGraph TS (60.1 s) và CodeGraph Rust (115.5 s) xong thời gian thực chạy (wall time) nhanh hơn do bỏ qua semantic embedding; RemGraph index cả AST + embedding trong 157–195 s, còn sync tăng dần 10 file chỉ mất 6.2 s so với 19.4 s (CodeGraph Rust) và quá giờ >180 s (CodeGraph TS).",
      },
      "suite-audit": {
        label: "Phân tách & Rà soát",
        shortLabel: "Tác vụ & Audit",
        title: "Chi phí theo nhóm tác vụ & Rà soát đa file (2.49M LOC)",
        caption:
          "Trái: phân tách API token trên 2.49M LOC theo 3 nhóm Code, Domain và Business Flow. Phải: bài rà soát mã nguồn đa file đối chiếu tổng API token và điểm chất lượng thang 10.",
        takeaway:
          "Mức tiết kiệm nới rộng mạnh khi tác vụ xuyên nhiều module: ở nhóm Business Flow, RemGraph chỉ dùng 23.3K token so với 132.0K (no-mcp), 198.8K (CodeGraph TS) và 273.6K (CodeGraph Rust). Ở bài rà soát đa file, RemGraph đồng hạng 9.5/10 với CodeGraph TS nhưng tiết kiệm hơn 37.7% token.",
        corpus:
          "Monorepo nội bộ 2.49M LOC — 9 tác vụ chuyên biệt (Suite B) + bài rà soát đa file thang 10 điểm (Suite C).",
        setup:
          "Sandbox MCP cách ly hoàn toàn ở Suite B; quy trình agent thực tế cho phép đọc file cục bộ ở Suite C.",
        tradeoff:
          "CodeGraph Rust hoàn thành bài rà soát với 206.7K token nhưng chỉ đạt 6.5/10 do nhận định sai; CodeGraph TS đạt 9.5/10 nhưng tiêu tốn tới 319.4K token (178.3K ký tự thô).",
      },
    },
    monorepo: {
      columns: ["Cấu hình", "Đạt", "Tổng API Token", "Token Nội dung", "Ngữ cảnh thô"],
      rows: [
        {
          id: "rg-full",
          label: "RemGraph",
          shortLabel: "RemGraph",
          isPrimary: true,
          passRate: "9/9",
          totalTokens: MONOREPO_NUMS.rgFull.total,
          contentTokens: MONOREPO_NUMS.rgFull.content,
          overheadTokens: MONOREPO_NUMS.rgFull.overhead,
          rawCharsLabel: "87.1K ký tự",
          deltaLabel: "−61.2%",
        },
        {
          id: "no-mcp",
          label: "no-mcp (glob + rg + read)",
          shortLabel: "no-mcp",
          passRate: "8/9",
          totalTokens: MONOREPO_NUMS.noMcp.total,
          contentTokens: MONOREPO_NUMS.noMcp.content,
          overheadTokens: MONOREPO_NUMS.noMcp.overhead,
          rawCharsLabel: "235.0K ký tự",
          deltaLabel: "chuẩn gốc",
        },
        {
          id: "cg-ts",
          label: "CodeGraph TS (v1.6.7)",
          shortLabel: "CodeGraph TS",
          passRate: "6/9",
          totalTokens: MONOREPO_NUMS.cgTs.total,
          contentTokens: MONOREPO_NUMS.cgTs.content,
          overheadTokens: MONOREPO_NUMS.cgTs.overhead,
          rawCharsLabel: "440.1K ký tự",
          deltaLabel: "+32.6%",
        },
        {
          id: "cg-rust",
          label: "CodeGraph Rust (v0.57.1)",
          shortLabel: "CodeGraph Rust",
          passRate: "9/9",
          totalTokens: MONOREPO_NUMS.cgRust.total,
          contentTokens: MONOREPO_NUMS.cgRust.content,
          overheadTokens: MONOREPO_NUMS.cgRust.overhead,
          rawCharsLabel: "584.6K ký tự",
          deltaLabel: "+120.7%",
        },
      ],
    },
    pretraining: {
      publicAxisLabel: "tokio công khai (93K LOC)",
      privateAxisLabel: "Monorepo nội bộ (2.49M LOC)",
      columns: ["Cấu hình", "tokio công khai (93K)", "Monorepo nội bộ (2.49M)", "Hệ số tăng"],
      rows: [
        {
          id: "rg",
          label: "RemGraph",
          shortLabel: "RemGraph",
          isPrimary: true,
          publicTokens: PRETRAINING_NUMS.rgFull.pub,
          publicPass: "9/9",
          privateTokens: PRETRAINING_NUMS.rgFull.priv,
          privatePass: "9/9",
          multiplierLabel: "1.24×",
          note: "Chi phí gần như đi ngang dù code lớn hơn 27×",
        },
        {
          id: "no-mcp",
          label: "no-mcp (rg + read)",
          shortLabel: "no-mcp",
          publicTokens: PRETRAINING_NUMS.noMcp.pub,
          publicPass: "9/9",
          privateTokens: PRETRAINING_NUMS.noMcp.priv,
          privatePass: "8/9",
          multiplierLabel: "3.87×",
          note: "Mất lợi thế nhớ sẵn đường dẫn từ pre-train",
        },
        {
          id: "cg-ts",
          label: "CodeGraph TS (v1.6.7)",
          shortLabel: "CodeGraph TS",
          publicTokens: PRETRAINING_NUMS.cgTs.pub,
          publicPass: "9/9",
          privateTokens: PRETRAINING_NUMS.cgTs.priv,
          privatePass: "6/9",
          multiplierLabel: "3.33×",
          note: "Phình ngữ cảnh + trượt symbol nghiệp vụ",
        },
        {
          id: "cg-rust",
          label: "CodeGraph Rust (v0.57.1)",
          shortLabel: "CodeGraph Rust",
          publicTokens: PRETRAINING_NUMS.cgRust.pub,
          publicPass: "9/9",
          privateTokens: PRETRAINING_NUMS.cgRust.priv,
          privatePass: "9/9",
          multiplierLabel: "3.72×",
          note: "Payload dày qua trung vị 5 vòng gọi",
        },
      ],
      calloutTitle: "Vì sao benchmark trên repo mã nguồn mở nổi tiếng dễ gây ngộ nhận",
      calloutBody:
        "Các mô hình huấn luyện trên GitHub đã quen thuộc với cấu trúc thư mục và tên hàm của tokio, express hay flask. Trên các repo này, ripgrep thuần trông rất rẻ vì agent đoán đúng file ngay lượt đầu mà không tốn schema MCP.",
      calloutPoints: [
        {
          label: "Trí nhớ pre-train che giấu chi phí dò tìm",
          text: "Trên tokio công khai, no-mcp thấp hơn về tổng chưa cache (52.2K vs 63.0K), nhưng thực tế RemGraph đã đọc ít hơn 40.5% token nội dung (27.7K vs 46.5K).",
        },
        {
          label: "Kho mã nội bộ phơi bày giới hạn của grep thuần",
          text: "Sang monorepo nội bộ 2.49M LOC dùng thuật ngữ nghiệp vụ riêng, model không còn đoán được tên file: no-mcp tăng 3.87× lên 201.6K token và vẫn sót kiểm tra liên module (8/9).",
        },
        {
          label: "Đồ thị xác định + Terms giữ chi phí ổn định",
          text: "RemGraph định vị thẳng symbol, caller và luồng nghiệp vụ ngay trên máy, giữ tổng chi phí ở 78.3K token và 9/9 chính xác bất kể kích thước repo.",
        },
      ],
    },
    latencyRam: {
      latencyHeading: "Độ trễ truy vấn p50 (TypeScript · 424K LOC)",
      latencySub: "Tiến trình CLI độc lập mỗi lệnh · càng thấp càng nhanh",
      ramHeading: "Peak RAM khi Cold-Index (Monorepo nội bộ · 2.49M LOC)",
      ramSub: "Peak RSS đo bằng /usr/bin/time -l · càng thấp càng an toàn cho laptop",
      ramTableRowLabel: "Peak RAM cold-index (2.49M LOC)",
      jakedismoNote:
        "Jakedismo (1.0.0) quá giờ (>180 s, sập tiến trình) khi index TypeScript (424K LOC) và bắt buộc gọi LLM ngoài khi truy vấn. Trên hot-path của monorepo 2.49M LOC, RemGraph chạy explore thư mục trong 18.9 ms và đọc node Class#method trong 13.5 ms.",
      armLabels: {
        remgraph: "RemGraph",
        cgTs: "CodeGraph TS (v1.6.7)",
        cgRust: "CodeGraph Rust (v0.57.1)",
      },
      columns: ["Chỉ số", "RemGraph", "CodeGraph TS (v1.6.7)", "CodeGraph Rust (v0.57.1)"],
      latencyRows: [
        { ...LATENCY_BASE[0], tableLabel: "callers p50 (424K LOC)" },
        { ...LATENCY_BASE[1], tableLabel: "impact p50 (424K LOC)" },
        { ...LATENCY_BASE[2], tableLabel: "explore --skeleton (424K LOC)" },
      ],
      ramBars: [
        {
          label: "RemGraph (+100% semantic)",
          shortLabel: "RemGraph (+sem)",
          sub: "AST + SQLite/FTS5 + embedding tĩnh 32 MB",
          tableValue: "1.09 GiB (+semantic)",
          gib: 1.09,
          wallLabel: "157–195 s thực chạy",
          isPrimary: true,
        },
        {
          label: "CodeGraph Rust (chỉ AST)",
          shortLabel: "CodeGraph Rust (AST)",
          sub: "Không có mô hình ngữ nghĩa · không Layer-Lens",
          tableValue: "1.53 GiB (chỉ AST)",
          gib: 1.53,
          wallLabel: "115.5 s thực chạy",
        },
        {
          label: "CodeGraph TS (chỉ AST · Node 22)",
          shortLabel: "CodeGraph TS (AST)",
          sub: "WASM tree-sitter · tốn RAM gấp 5.2×",
          tableValue: "5.62 GiB (chỉ AST)",
          gib: 5.62,
          wallLabel: "60.1 s thực chạy",
        },
      ],
    },
    suiteAudit: {
      suiteHeading: "API Token theo nhóm tác vụ (2.49M LOC)",
      suiteSub: "3 Code · 3 Domain · 3 Business Flow · càng thấp càng tốt",
      suiteBadge: "−82.3% Ở FLOW",
      suiteAria: "Biểu đồ cột nhóm so sánh API token theo 3 nhóm Code, Domain và Business Flow",
      auditHeading: "Rà soát mã nguồn đa file (2.49M LOC)",
      auditSub: "Tổng API token (thanh ngang) + điểm chất lượng kiểm định thang 10",
      auditBadge: "9.5/10 · 198.9K TOK",
      auditAria: "Biểu đồ thanh ngang so sánh API token và điểm chất lượng ở bài rà soát đa file",
      armLabels: {
        remgraph: "RemGraph",
        noMcp: "no-mcp",
        cgTs: "CodeGraph TS",
        cgRust: "CodeGraph Rust",
      },
      categories: [
        { id: "code", label: "Code (3 bài)", ...SUITE_BASE.code },
        { id: "domain", label: "Domain (3 bài)", ...SUITE_BASE.domain },
        { id: "flow", label: "Business Flows (3 bài)", ...SUITE_BASE.flow },
      ],
      auditRows: [
        {
          id: "rg",
          label: "RemGraph (9.5/10)",
          shortLabel: "RemGraph",
          isPrimary: true,
          qualityLabel: "9.5/10",
          ...AUDIT_BASE.rg,
        },
        {
          id: "cg-rust",
          label: "CodeGraph Rust (6.5/10)",
          shortLabel: "CodeGraph Rust",
          qualityLabel: "6.5/10",
          ...AUDIT_BASE.cgRust,
        },
        {
          id: "no-mcp",
          label: "no-mcp (7.5/10)",
          shortLabel: "no-mcp",
          qualityLabel: "7.5/10",
          ...AUDIT_BASE.noMcp,
        },
        {
          id: "cg-ts",
          label: "CodeGraph TS (9.5/10)",
          shortLabel: "CodeGraph TS",
          qualityLabel: "9.5/10",
          ...AUDIT_BASE.cgTs,
        },
      ],
      tableColumns: ["Nhóm đánh giá", "RemGraph", "no-mcp", "CodeGraph TS", "CodeGraph Rust"],
      auditTableRowLabel: "Rà soát đa file (Điểm · API tok)",
      note: "Trên nhóm Business Flow, CodeGraph Rust tiêu tốn gấp 11.7× RemGraph (273.6K vs 23.3K), còn CodeGraph TS trượt 2/3 bài Domain (chỉ đạt 1/3) dù tổng token Domain thấp hơn.",
    },
    anatomy: {
      pill: "KIẾN TRÚC TỐI ƯU TOKEN",
      heading: "AI coding agent lãng phí token ở đâu và RemGraph xử lý thế nào",
      intro:
        "Agent hiếm khi tốn token vào câu trả lời cuối. Phần lớn hóa đơn đến từ 4 điểm rò rỉ cấu trúc lặp lại bên trong vòng lặp gọi tool.",
      tablistLabel: "Các điểm rò rỉ token và giải pháp của RemGraph",
      items: [
        {
          id: "mcp-handshake",
          num: "01",
          tabLabel: "MCP Handshake",
          quoteBefore:
            "Mỗi turn đều gửi lại toàn bộ MCP schema và hướng dẫn, đốt 10–15K token trong phiên 5 turn trước cả khi agent kịp đọc dòng code nào. ",
          quoteHighlight:
            "RemGraph tự ẩn tool flow khi repo chưa dùng và giữ instructions dưới 3 KB — giảm handshake tĩnh từ 3,646 xuống 1,743 token (−52.2%).",
          quoteAfter: "",
          fixTitle: "Ẩn tool động & giữ instructions dưới 3 KB",
          fixCommand: "tools/list: 1,025 tok (5 tool) · instructions 2.7 KB",
          badgeVal: "−52.2%",
          badgeSub: "HANDSHAKE TĨNH",
          cardCategory: "01 · LẶP MỌI TURN",
          cardTitle: "MCP schema & hướng dẫn quá dài",
          cardFooter: "Ẩn tool động · 2.7 KB",
        },
        {
          id: "whole-file-dumps",
          num: "02",
          tabLabel: "Đọc nguyên file",
          quoteBefore:
            "Không có đồ thị mã nguồn, agent grep từ khóa rộng rồi mở cả file 800 dòng, tiêu tốn 181K–373K token nội dung qua 9 tác vụ. ",
          quoteHighlight:
            "RemGraph trả skeleton gọn trước và giới hạn đọc file thô bằng Guard Hooks — cắt giảm 80.9% token nội dung thực gửi vào model.",
          quoteAfter: "",
          fixTitle: "Trả skeleton trước + Guard Hooks cấp dự án",
          fixCommand: "explore --skeleton · maxSnippetLines: 0 · giới hạn 250 dòng",
          badgeVal: "−80.9%",
          badgeSub: "TOKEN NỘI DUNG",
          cardCategory: "02 · 181K–373K TOK",
          cardTitle: "Vòng lặp grep rộng & đọc nguyên file dài",
          cardFooter: "Skeleton gọn + Guard Hooks",
        },
        {
          id: "jargon-flows",
          num: "03",
          tabLabel: "Thuật ngữ & Flow",
          quoteBefore:
            "Spec ghi 'webhook thanh toán' trong khi code đặt settleIncomingHook, khiến agent tốn turn đoán mò hoặc đổ cả danh sách 75 flow (26.2 KB mỗi lần gọi). ",
          quoteHighlight:
            "Terms Gate nâng tỉ lệ trúng cụm từ nghiệp vụ từ 17% → 96%, còn Business Flows lọc theo query nén Turn 1 xuống 258–954 ký tự — giảm 82.3% flow token so với grep+read.",
          quoteAfter: "",
          fixTitle: "Terms Gate + Business Flows lọc theo query",
          fixCommand: "terms.json + rem_graph_flow(query=...)",
          badgeVal: "−82.3%",
          badgeSub: "FLOW TOKENS",
          cardCategory: "03 · 132K–274K TOK",
          cardTitle: "Lệch từ vựng nghiệp vụ & danh sách không lọc",
          cardFooter: "Terms Gate + flow có lọc",
        },
        {
          id: "serial-turns",
          num: "04",
          tabLabel: "Gọi lẻ từng turn",
          quoteBefore:
            "Đọc 4 symbol qua 4 turn rời rạc ép vòng lặp LLM không trạng thái phải gửi lại toàn bộ prompt và kết quả bước trước gấp 4 lần. ",
          quoteHighlight:
            "Một lệnh rem_graph_node gộp ở Turn 2 lấy trọn 2–4 symbol kèm chuỗi caller/callee xác thực — kéo trung vị từ 4–5 turn xuống còn 3.0.",
          quoteAfter: "",
          fixTitle: "Gộp đọc nhiều symbol trong một lần gọi",
          fixCommand: "rem_graph_node(symbols: [file#A, file#B, file#C])",
          badgeVal: "3.0",
          badgeSub: "TRUNG VỊ TURN",
          cardCategory: "04 · REPLAY BẬC HAI",
          cardTitle: "Gọi đọc từng symbol lẻ qua nhiều turn",
          cardFooter: "Đọc gộp batch ở Turn 2",
        },
      ],
    },
    methodology:
      "Mọi số liệu đo bằng bộ harness cục bộ tái lập được (tiktoken o200k_base, /usr/bin/time -l, bản sao APFS độc lập, 18/18 kiểm thử hồi quy đối đầu H2H đều đạt). Độ khớp đồ thị callers với CodeGraph Rust đạt Jaccard 1.000 trên cả 4 kho mã mở.",
    fullReportCta: "Đọc toàn bộ phương pháp benchmark →",
  },

  zh: {
    pill: "三轮横向实测基准",
    heading: "真实代码库节省 61% Agent Token，百万行索引内存低于 1.1 GiB。",
    subheading:
      "在 4 个公开仓与未公开的 249 万行企业私有 Monorepo 上，与 grep+read、CodeGraph TS 和 CodeGraph Rust 横向实测。全部实时任务均在 Apple M4 Pro 的完全隔离 MCP 沙盒中运行，零内置工具泄漏。",
    heroVisual: {
      kicker: "未公开 249 万行私有仓 · 9 项 AGENT 任务",
      winBadge: "−61.2%",
      headline: "比 grep + read 节省 61.2% API Token（9/9 全通过）",
      subline:
        "涵盖 3 项代码任务、3 项领域任务与 3 项业务流任务，模型 gemini-4-hydrogen-low（o200k_base，零工具泄漏）。",
    },
    explorer: {
      pill: "交互式基准数据",
      heading: "从四个核心维度逐项查看真实测量数据",
      tablistLabel: "交互式基准图表",
      toggleTableShow: "查看原始数据表",
      toggleTableHide: "隐藏原始数据表",
      tableRegionLabel: "基准原始数据表",
      scrollHint: "← 左右滑动查看完整图表或数据表 →",
      metaLabels: {
        corpus: "测试代码库",
        setup: "实验环境",
        tradeoff: "如实权衡说明",
      },
    },
    ui: {
      totalLabel: "总计",
      tokUnit: "tok",
      rawContextLabel: "原始上下文",
      passLabel: "通过率",
      peakRssLabel: "峰值 RSS（GiB）",
      qualityLabel: "质量评分",
      verifiedPathsLabel: "路径核验",
      noJsFallback: "请启用 JavaScript 查看交互式图表，或直接展开下方原始数据表。",
      legendContent: "实际内容 Token（源码与工具返回负载）",
      legendOverhead: "System、MCP Schema、历史重放与思考开销",
      bestBadgeSr: "该行最优 / 最低消耗",
      worstBadgeSr: "该行最高消耗 / 最慢 / 失败",
    },
    page: {
      primaryCta: "查看交互式图表",
      secondaryCta: "安装 RemGraph",
      ctaBannerEyebrow: "本机即可复现",
      ctaBannerTitle: "在你的真实代码库上压低 Agent Token 账单",
      ctaBannerSub:
        "安装单个 Rust 原生二进制，零 LLM 调用完成本机索引，直接对比多轮 Agent 会话消耗。",
      ctaBannerPrimary: "下载 RemGraph",
      ctaBannerSecondary: "完整基准测试方法",
      stats: [
        { value: "−61.2%", label: "相比 grep + read 的 API Token 降幅（249 万行）" },
        { value: "−80.9%", label: "送入模型的实际内容 Token 降幅" },
        { value: "13.7 ms", label: "TypeScript 42.4 万行 callers p50" },
        { value: "1.09 GiB", label: "249 万行冷索引峰值内存（+语义）" },
      ],
      matrixEyebrow: "三轮横向实测矩阵",
      matrixHeading: "三轮横向评测完整矩阵",
      matrixSub:
        "全部指标均与 Apple M4 Pro（12 核，48 GB 内存，macOS 15.7）原始 JSON 数据逐项核对。",
      matrixScrollHint: "← 左右滑动表格对比全部工具 →",
      matrixLegendBest: "该行最优 / 最低消耗",
      matrixLegendWorst: "该行最高消耗 / 最慢 / 失败",
      matrixCols: [
        "指标",
        "RemGraph",
        "no-mcp（rg+read）",
        "CodeGraph TS（v1.6.7）",
        "CodeGraph Rust（v0.57.1）",
        "Jakedismo（1.0.0）",
      ],
      matrixRows: [
        {
          metric: "249 万行私有仓 · 通过率与 API Token（9 项任务）",
          remgraph: { text: "9/9 · 78,281（−61.2%）", tone: "best" },
          noMcp: { text: "8/9 · 201,603" },
          cgTs: { text: "6/9 · 267,352" },
          cgRust: { text: "9/9 · 444,907", tone: "worst" },
          jakedismo: { text: "N/A（依赖 LLM）" },
        },
        {
          metric: "249 万行私有仓 · 实际内容 Token",
          remgraph: { text: "34,624（−80.9%）", tone: "best" },
          noMcp: { text: "181,449" },
          cgTs: { text: "238,621" },
          cgRust: { text: "372,504", tone: "worst" },
          jakedismo: { text: "—" },
        },
        {
          metric: "249 万行私有仓 · 3 项业务流任务",
          remgraph: { text: "23,349 tok（−82.3%）", tone: "best" },
          noMcp: { text: "131,957 tok" },
          cgTs: { text: "198,776 tok" },
          cgRust: { text: "273,563 tok", tone: "worst" },
          jakedismo: { text: "—" },
        },
        {
          metric: "公开仓 tokio 9.3 万行 · 通过率与 Token（9 项任务）",
          remgraph: { text: "9/9 · 63,017（27.7K 内容）" },
          noMcp: { text: "9/9 · 52,158（46.5K 内容）", tone: "best" },
          cgTs: { text: "9/9 · 80,275" },
          cgRust: { text: "9/9 · 119,669", tone: "worst" },
          jakedismo: { text: "—" },
        },
        {
          metric: "多文件调研审计（249 万行）· 质量 / Token¹",
          remgraph: { text: "9.5/10 · 198,937（100% 路径）", tone: "best" },
          noMcp: { text: "7.5/10 · 232,881（88%）" },
          cgTs: { text: "9.5/10 · 319,437（100%）", tone: "worst" },
          cgRust: { text: "6.5/10 · 206,747", tone: "worst" },
          jakedismo: { text: "—" },
        },
        {
          metric: "callers / impact p50（TypeScript 42.4 万行）",
          remgraph: { text: "13.7 ms / 15.9 ms（11–12 MiB）", tone: "best" },
          noMcp: { text: "—" },
          cgTs: { text: "94.8 ms / 94.7 ms（66 MiB）" },
          cgRust: { text: "125.9 ms / 128.4 ms（173 MiB）", tone: "worst" },
          jakedismo: { text: "非确定性" },
        },
        {
          metric: "冷索引 · TypeScript 42.4 万行（耗时 · 内存）",
          remgraph: { text: "17.9 s AST / 22.0 s +语义（624 MiB）" },
          noMcp: { text: "N/A" },
          cgTs: { text: "86.0 s（1.84 GiB）" },
          cgRust: { text: "14.8 s 仅 AST（507 MiB）", tone: "best" },
          jakedismo: { text: "超时（>180 s）", tone: "worst" },
        },
        {
          metric: "冷索引 · 249 万行（峰值内存 · 耗时）²",
          remgraph: { text: "1.09 GiB（+语义 · 157–195 s）", tone: "best" },
          noMcp: { text: "N/A" },
          cgTs: { text: "5.62 GiB（仅 AST · 60.1 s）", tone: "worst" },
          cgRust: { text: "1.53 GiB（仅 AST · 115.5 s）" },
          jakedismo: { text: "未完成", tone: "worst" },
        },
        {
          metric: "增量 sync · TypeScript 42.4 万行（1 / 10 文件）",
          remgraph: { text: "60–68 ms / 6.2 s（522 MiB）", tone: "best" },
          noMcp: { text: "N/A" },
          cgTs: { text: "173.7 s / 超时（>180 s）", tone: "worst" },
          cgRust: { text: "185 ms / 19.4 s（1.0 GiB）" },
          jakedismo: { text: "—" },
        },
        {
          metric: "MCP Schema（o200k）与多工作树",
          remgraph: { text: "1,025（5 工具）/ 1,197（含 flow 6 工具）· Layer-Lens +3 MiB" },
          noMcp: { text: "0 tok", tone: "best" },
          cgTs: { text: "465 tok（1 工具）· 不支持" },
          cgRust: { text: "1,378 tok（4 工具）· 不支持", tone: "worst" },
          jakedismo: { text: "940 tok（4 工具）· 不支持" },
        },
      ],
      matrixFootnotes: [
        "¹ 多文件调研审计 9.5/10（198,937 Token）测自 RemGraph v0.63 + Terms/Flows/Guard Hooks。第 3 轮单次试跑（1a13f2e）中，工具执行耗时降 51.9%（2.26 s）且原始上下文最小（91.8K 字符、100% 路径核验），但模型经本地 glob 漏读未建索引的 Grafana JSON 文件（6.5/10）。",
        "² 249 万行私有仓冷索引耗时在两次运行间为 157–195 s，因为 RemGraph 会构建全量离线语义向量；CodeGraph TS（60.1 s）与 CodeGraph Rust（115.5 s）仅构建 AST。",
      ],
    },
    tabs: {
      "monorepo-tokens": {
        label: "Token 成本（249 万行）",
        shortLabel: "249 万行 Token",
        title: "未公开 249 万行私有仓的真实 Agent API Token 消耗",
        caption:
          "水平堆叠条形图对比 3 项代码任务、3 项领域任务与 3 项业务流任务的总 API Token（区分实际内容与固定开销），越低越优。",
        takeaway:
          "RemGraph 以 78.3K API Token 完成 9/9 任务：比 grep+read 省 61.2%，比 CodeGraph TS 省 70.7%，比 CodeGraph Rust 省 82.4%，且实际内容 Token 降低 80.9%。",
        corpus: "未公开企业私有 Monorepo（249 万行，11,842 源码文件，273K 节点，842K 边）。",
        setup:
          "gemini-4-hydrogen-low、o200k_base 分词器、隔离 Git 沙盒 + PreToolUse 全拒绝钩子（零内置工具泄漏）。",
        tradeoff:
          "RemGraph 结合声明式 Terms 与 Flows 进行业务导航；纯 grep+read 零 MCP Schema 开销，但总 Token 仍高出 2.58×。",
      },
      "pretraining-trap": {
        label: "预训练仓库陷阱",
        shortLabel: "预训练陷阱",
        title: "为什么热门开源仓的基准测试容易给出失真结论",
        caption:
          "斜率图对比公开仓 tokio（9.3 万行，存在于预训练语料）与 249 万行私有企业 Monorepo（零预训练记忆）的总 API Token。",
        takeaway:
          "面对大 27 倍的全新私有代码库，RemGraph 仅增长 1.24×（63.0K → 78.3K，9/9）。纯 grep+read 增长 3.87×（52.2K → 201.6K，降至 8/9），CodeGraph TS 跌至 6/9 且消耗 267.4K。",
        corpus: "公开仓 tokio（9.3 万行，9 项任务）对比私有企业仓（249 万行，9 项任务）。",
        setup: "两座仓库使用完全一致的沙盒、模型与分词器，仅变化代码规模与预训练熟悉度。",
        tradeoff:
          "在已记忆的公开 tokio 上，grep+read 零 MCP Schema 开销（未缓存总计 52.2K vs 63.0K），但 RemGraph 的实际内容 Token 仍低 40.5%（27.7K vs 46.5K）。",
      },
      "latency-ram": {
        label: "延迟与峰值内存",
        shortLabel: "延迟与内存",
        title: "确定性查询延迟（42.4 万行）与冷索引峰值内存（249 万行）",
        caption:
          "TypeScript（42.4 万行）冷启动 CLI 查询中位延迟（p50），以及 249 万行私有仓冷全量索引峰值常驻内存（Peak RSS）。",
        takeaway:
          "RemGraph 的 callers 查询仅需 13.7 ms（比 CodeGraph Rust 快 9.2×，比 CodeGraph TS 快 6.9×），在 249 万行仓开启全量离线语义索引时峰值内存仅 1.09 GiB，在 16 GB 笔记本上与 IDE 并行依然宽裕。",
        corpus: "TypeScript（42.4 万行）测 CLI 延迟；249 万行私有仓测冷索引峰值内存。",
        setup:
          "每次调用独立 CLI 进程，并在独立 APFS 克隆上通过 /usr/bin/time -l 测量 Peak RSS（REM_GRAPH_NO_DAEMON=1）。",
        tradeoff:
          "CodeGraph TS（60.1 s）与 CodeGraph Rust（115.5 s）在 249 万行仓冷索引墙钟耗时更快，因为它们不生成语义向量；RemGraph 全量 AST + 语义耗时 157–195 s，但 10 文件增量 sync 仅需 6.2 s（CodeGraph Rust 19.4 s，CodeGraph TS 超时 >180 s）。",
      },
      "suite-audit": {
        label: "分场景与多文件审计",
        shortLabel: "分场景与审计",
        title: "分任务类别 Token 成本与多文件调研审计（249 万行）",
        caption:
          "左图：249 万行私有仓按代码（3 项）、领域（3 项）与业务流（3 项）拆分的 API Token。右图：多文件调研审计的总 API Token 与 10 分制人工核验评分。",
        takeaway:
          "跨模块任务越复杂，优势越明显：业务流任务中 RemGraph 仅用 23.3K Token，对比 no-mcp 132.0K、CodeGraph TS 198.8K 与 CodeGraph Rust 273.6K。多文件调研审计中 RemGraph 与 CodeGraph TS 并列 9.5/10，但少花 37.7% Token。",
        corpus: "249 万行私有仓——9 项定向任务（Suite B）+ 10 分制多文件深度调研审计（Suite C）。",
        setup: "Suite B 采用完全隔离 MCP 沙盒；Suite C 采用常规编码助手工作流（允许本地读文件）。",
        tradeoff:
          "CodeGraph Rust 以 206.7K Token 完成调研但因误判仅得 6.5/10；CodeGraph TS 同样达到 9.5/10，但消耗了 319.4K Token（178.3K 原始字符）。",
      },
    },
    monorepo: {
      columns: ["方案", "通过率", "总 API Token", "内容 Token", "原始上下文"],
      rows: [
        {
          id: "rg-full",
          label: "RemGraph",
          shortLabel: "RemGraph",
          isPrimary: true,
          passRate: "9/9",
          totalTokens: MONOREPO_NUMS.rgFull.total,
          contentTokens: MONOREPO_NUMS.rgFull.content,
          overheadTokens: MONOREPO_NUMS.rgFull.overhead,
          rawCharsLabel: "87.1K 字符",
          deltaLabel: "−61.2%",
        },
        {
          id: "no-mcp",
          label: "no-mcp（glob + rg + read）",
          shortLabel: "no-mcp",
          passRate: "8/9",
          totalTokens: MONOREPO_NUMS.noMcp.total,
          contentTokens: MONOREPO_NUMS.noMcp.content,
          overheadTokens: MONOREPO_NUMS.noMcp.overhead,
          rawCharsLabel: "235.0K 字符",
          deltaLabel: "基准",
        },
        {
          id: "cg-ts",
          label: "CodeGraph TS（v1.6.7）",
          shortLabel: "CodeGraph TS",
          passRate: "6/9",
          totalTokens: MONOREPO_NUMS.cgTs.total,
          contentTokens: MONOREPO_NUMS.cgTs.content,
          overheadTokens: MONOREPO_NUMS.cgTs.overhead,
          rawCharsLabel: "440.1K 字符",
          deltaLabel: "+32.6%",
        },
        {
          id: "cg-rust",
          label: "CodeGraph Rust（v0.57.1）",
          shortLabel: "CodeGraph Rust",
          passRate: "9/9",
          totalTokens: MONOREPO_NUMS.cgRust.total,
          contentTokens: MONOREPO_NUMS.cgRust.content,
          overheadTokens: MONOREPO_NUMS.cgRust.overhead,
          rawCharsLabel: "584.6K 字符",
          deltaLabel: "+120.7%",
        },
      ],
    },
    pretraining: {
      publicAxisLabel: "公开仓 tokio（9.3 万行）",
      privateAxisLabel: "私有 Monorepo（249 万行）",
      columns: ["方案", "公开仓 tokio（9.3 万行）", "私有仓（249 万行）", "增长倍数"],
      rows: [
        {
          id: "rg",
          label: "RemGraph",
          shortLabel: "RemGraph",
          isPrimary: true,
          publicTokens: PRETRAINING_NUMS.rgFull.pub,
          publicPass: "9/9",
          privateTokens: PRETRAINING_NUMS.rgFull.priv,
          privatePass: "9/9",
          multiplierLabel: "1.24×",
          note: "代码量大 27×，Token 几乎持平",
        },
        {
          id: "no-mcp",
          label: "no-mcp（rg + read）",
          shortLabel: "no-mcp",
          publicTokens: PRETRAINING_NUMS.noMcp.pub,
          publicPass: "9/9",
          privateTokens: PRETRAINING_NUMS.noMcp.priv,
          privatePass: "8/9",
          multiplierLabel: "3.87×",
          note: "预训练记忆捷径失效",
        },
        {
          id: "cg-ts",
          label: "CodeGraph TS（v1.6.7）",
          shortLabel: "CodeGraph TS",
          publicTokens: PRETRAINING_NUMS.cgTs.pub,
          publicPass: "9/9",
          privateTokens: PRETRAINING_NUMS.cgTs.priv,
          privatePass: "6/9",
          multiplierLabel: "3.33×",
          note: "上下文膨胀且漏掉领域符号",
        },
        {
          id: "cg-rust",
          label: "CodeGraph Rust（v0.57.1）",
          shortLabel: "CodeGraph Rust",
          publicTokens: PRETRAINING_NUMS.cgRust.pub,
          publicPass: "9/9",
          privateTokens: PRETRAINING_NUMS.cgRust.priv,
          privatePass: "9/9",
          multiplierLabel: "3.72×",
          note: "中位 5 轮反复传输大段文本",
        },
      ],
      calloutTitle: "为什么基于热门开源仓的评测容易产生偏差",
      calloutBody:
        "在 GitHub 上训练过的模型早已记住 tokio 的 sync/broadcast.rs 或 express 路由目录。在这类仓库里，纯 ripgrep 只需一次猜中路径且零 MCP Schema 开销，看起来便宜得不真实。",
      calloutPoints: [
        {
          label: "预训练记忆掩盖了搜索成本",
          text: "在公开 tokio 上，no-mcp 未缓存总计略低（52.2K vs 63.0K），但 RemGraph 的实际内容 Token 已低 40.5%（27.7K vs 46.5K）。",
        },
        {
          label: "私有代码库暴露盲搜短板",
          text: "切到 249 万行且带有专有业务术语的内部 Monorepo 后，模型无法再靠记忆猜路径：no-mcp 增长 3.87× 到 201.6K，仍漏掉跨模块校验（8/9）。",
        },
        {
          label: "确定性图谱 + Terms 保持平稳",
          text: "RemGraph 在本地直接解析符号、调用方与声明式业务流，无论仓库多大，始终稳在 78.3K Token 与 9/9 准确率。",
        },
      ],
    },
    latencyRam: {
      latencyHeading: "查询延迟 p50（TypeScript · 42.4 万行）",
      latencySub: "每次调用独立 CLI 进程 · 越低越快",
      ramHeading: "冷索引峰值内存（私有 Monorepo · 249 万行）",
      ramSub: "由 /usr/bin/time -l 测得 Peak RSS · 越低越适合笔记本",
      ramTableRowLabel: "冷索引峰值内存（249 万行）",
      jakedismoNote:
        "Jakedismo（1.0.0）在索引 TypeScript（42.4 万行）时超时崩溃（>180 s），且查询必须依赖外部 LLM。在 249 万行仓的热点路径上，RemGraph 目录 explore 仅 18.9 ms，Class#method 节点读取仅 13.5 ms。",
      armLabels: {
        remgraph: "RemGraph",
        cgTs: "CodeGraph TS（v1.6.7）",
        cgRust: "CodeGraph Rust（v0.57.1）",
      },
      columns: ["指标", "RemGraph", "CodeGraph TS（v1.6.7）", "CodeGraph Rust（v0.57.1）"],
      latencyRows: [
        { ...LATENCY_BASE[0], tableLabel: "callers p50（42.4 万行）" },
        { ...LATENCY_BASE[1], tableLabel: "impact p50（42.4 万行）" },
        { ...LATENCY_BASE[2], tableLabel: "explore --skeleton（42.4 万行）" },
      ],
      ramBars: [
        {
          label: "RemGraph（+100% 语义）",
          shortLabel: "RemGraph（+语义）",
          sub: "AST + SQLite/FTS5 + 32 MB 静态词向量",
          tableValue: "1.09 GiB（+语义）",
          gib: 1.09,
          wallLabel: "157–195 s 耗时",
          isPrimary: true,
        },
        {
          label: "CodeGraph Rust（仅 AST）",
          shortLabel: "CodeGraph Rust（仅 AST）",
          sub: "无语义模型 · 无 Layer-Lens",
          tableValue: "1.53 GiB（仅 AST）",
          gib: 1.53,
          wallLabel: "115.5 s 耗时",
        },
        {
          label: "CodeGraph TS（仅 AST · Node 22）",
          shortLabel: "CodeGraph TS（仅 AST）",
          sub: "WASM tree-sitter · 内存高出 5.2×",
          tableValue: "5.62 GiB（仅 AST）",
          gib: 5.62,
          wallLabel: "60.1 s 耗时",
        },
      ],
    },
    suiteAudit: {
      suiteHeading: "分任务类别 API Token（249 万行）",
      suiteSub: "3 项代码 · 3 项领域 · 3 项业务流 · 越低越优",
      suiteBadge: "业务流省 82.3%",
      suiteAria: "按代码、领域与业务流三类任务分组的 API Token 柱状图",
      auditHeading: "多文件调研审计（249 万行）",
      auditSub: "总 API Token（条形）+ 10 分制人工核验质量分",
      auditBadge: "9.5/10 · 198.9K TOK",
      auditAria: "多文件调研审计 API Token 与质量评分对比横向条形图",
      armLabels: {
        remgraph: "RemGraph",
        noMcp: "no-mcp",
        cgTs: "CodeGraph TS",
        cgRust: "CodeGraph Rust",
      },
      categories: [
        { id: "code", label: "代码（3 项）", ...SUITE_BASE.code },
        { id: "domain", label: "领域（3 项）", ...SUITE_BASE.domain },
        { id: "flow", label: "业务流（3 项）", ...SUITE_BASE.flow },
      ],
      auditRows: [
        {
          id: "rg",
          label: "RemGraph（9.5/10）",
          shortLabel: "RemGraph",
          isPrimary: true,
          qualityLabel: "9.5/10",
          ...AUDIT_BASE.rg,
        },
        {
          id: "cg-rust",
          label: "CodeGraph Rust（6.5/10）",
          shortLabel: "CodeGraph Rust",
          qualityLabel: "6.5/10",
          ...AUDIT_BASE.cgRust,
        },
        {
          id: "no-mcp",
          label: "no-mcp（7.5/10）",
          shortLabel: "no-mcp",
          qualityLabel: "7.5/10",
          ...AUDIT_BASE.noMcp,
        },
        {
          id: "cg-ts",
          label: "CodeGraph TS（9.5/10）",
          shortLabel: "CodeGraph TS",
          qualityLabel: "9.5/10",
          ...AUDIT_BASE.cgTs,
        },
      ],
      tableColumns: ["评测项", "RemGraph", "no-mcp", "CodeGraph TS", "CodeGraph Rust"],
      auditTableRowLabel: "多文件调研审计（质量 · API tok）",
      note: "业务流任务上，CodeGraph Rust 消耗是 RemGraph 的 11.7 倍（273.6K vs 23.3K）；CodeGraph TS 在领域任务中漏掉 2/3（仅通过 1/3）。",
    },
    anatomy: {
      pill: "TOKEN 效率工程拆解",
      heading: "AI 编码助手把 Token 浪费在哪里，以及 RemGraph 如何逐一止损",
      intro: "编码助手极少在最终回复上烧掉预算，真正的账单来自多轮工具循环里的 4 个结构性漏水点。",
      tablistLabel: "Token 漏水点与 RemGraph 工程机制",
      items: [
        {
          id: "mcp-handshake",
          num: "01",
          tabLabel: "MCP 握手税",
          quoteBefore:
            "每一轮都会重复发送完整的 MCP 工具定义与说明，5 轮会话还没读代码就先烧掉 10–15K Token。",
          quoteHighlight:
            "RemGraph 自动隐藏无流程仓库的 flow 工具并将说明压在 3 KB 以内——静态握手较 v0.62 从 3,646 降至 1,743 Token（−52.2%）。",
          quoteAfter: "",
          fixTitle: "按需隐藏工具 + 严格 <3 KB 指令",
          fixCommand: "tools/list: 1,025 tok（5 工具）· instructions 2.7 KB",
          badgeVal: "−52.2%",
          badgeSub: "静态握手成本",
          cardCategory: "01 · 每轮重复计费",
          cardTitle: "冗长的 MCP Schema 与提示词",
          cardFooter: "按需隐藏 · 2.7 KB 说明",
        },
        {
          id: "whole-file-dumps",
          num: "02",
          tabLabel: "整文件倾倒",
          quoteBefore:
            "缺少代码图谱时，助手宽泛 grep 并整篇读入 800 行文件，9 项任务消耗 181K–373K 内容 Token。 ",
          quoteHighlight:
            "RemGraph 默认先返回紧凑结构骨架，并由 Guard Hooks 限制单次读文件上限——将送入模型的实际内容 Token 削减 80.9%。",
          quoteAfter: "",
          fixTitle: "骨架优先查询 + 项目级守护钩子",
          fixCommand: "explore --skeleton · maxSnippetLines: 0 · 250 行上限",
          badgeVal: "−80.9%",
          badgeSub: "实际内容 TOKEN",
          cardCategory: "02 · 181K–373K TOK",
          cardTitle: "宽泛 ripgrep 扫仓与整文件倾倒",
          cardFooter: "骨架优先 + 守护钩子",
        },
        {
          id: "jargon-flows",
          num: "03",
          tabLabel: "术语与业务流",
          quoteBefore:
            "需求写“支付回调”而代码叫 settleIncomingHook，助手只能靠猜路径或每次拉取 75 条全量流程列表（26.2 KB）。 ",
          quoteHighlight:
            "Terms 网关将已声明业务术语命中率从 17% 提到 96%，按查询过滤将第 1 轮返回压到 258–954 字符——业务流 Token 较 grep+read 降 82.3%。",
          quoteAfter: "",
          fixTitle: "Terms 术语网关 + 按需过滤 Business Flows",
          fixCommand: "terms.json + rem_graph_flow(query=...)",
          badgeVal: "−82.3%",
          badgeSub: "业务流 TOKEN",
          cardCategory: "03 · 132K–274K TOK",
          cardTitle: "业务词与代码名脱节 + 未过滤列表",
          cardFooter: "Terms 网关 + 按查询过滤",
        },
        {
          id: "serial-turns",
          num: "04",
          tabLabel: "多轮串行读取",
          quoteBefore:
            "分 4 轮依次读取 4 个符号，会迫使无状态 LLM 循环把完整提示词与历史输出重算 4 遍。 ",
          quoteHighlight:
            "第 2 轮单次批量调用 rem_graph_node 即可拉取 2–4 个精确符号及调用链——将中位对话轮数从 4–5 轮压缩至 3.0 轮。",
          quoteAfter: "",
          fixTitle: "单次批量图谱节点读取",
          fixCommand: "rem_graph_node(symbols: [file#A, file#B, file#C])",
          badgeVal: "3.0",
          badgeSub: "中位对话轮数",
          cardCategory: "04 · 前缀平方重放",
          cardTitle: "多轮串行读取单个符号",
          cardFooter: "第 2 轮批量节点拉取",
        },
      ],
    },
    methodology:
      "全部数据来自可复现的本地测试套件（tiktoken o200k_base、/usr/bin/time -l、独立 APFS 克隆、18/18 静态 H2H 回归门禁零失败）。callers 图谱与 CodeGraph Rust 在全部 4 个公开仓上 Jaccard 一致度为 1.000。",
    fullReportCta: "阅读完整评测方法 →",
  },
};
