import type { FlowDiagramKind } from "./primitives/FlowDiagram.vue";

export type HomeLocale = "zh" | "en" | "vi";
export type WorkloadId = "terms-gate" | "business-flows" | "layer-lens" | "local-mcp";

export const REPO_URL = "https://github.com/HungNguyenThac/rem-graph";

export const LOCALE_LINKS: ReadonlyArray<{
  locale: HomeLocale;
  label: string;
  short: string;
  href: string;
}> = [
  { locale: "en", label: "English", short: "EN", href: "/" },
  { locale: "vi", label: "Tiếng Việt", short: "VI", href: "/vi/" },
  { locale: "zh", label: "简体中文", short: "中文", href: "/zh/" },
];

const MARKETING_PATHS = new Set([
  "/download",
  "/engine",
  "/layer-lens",
  "/viewer",
  "/tools",
  "/hooks",
  "/search",
  "/graphrag",
  "/ai-memory",
  "/agentic-ai",
  "/knowledge-graph",
  "/use-cases",
  "/risk-and-dead-code",
  "/architecture-exploration",
  "/execution-flow-tracing",
  "/compare/grep-lsp",
  "/compare/vector-rag",
  "/compare/cloud-indexers",
  "/compare/scip",
  "/ai-platform",
  "/enterprise",
  "/blog",
  "/contact-us",
  "/support",
  "/customer-stories",
  "/benchmarks",
]);

const EN_ONLY_DOC_PATHS = new Set([
  "/docs/reference/cli",
  "/docs/reference/mcp",
  "/docs/reference/ui",
  "/docs/reference/languages",
  "/docs/reference/godot",
  "/docs/reference/troubleshooting",
]);

export function localizePath(href: string, locale: HomeLocale): string {
  const basePath = href.split("#")[0].split("?")[0];
  if (basePath.startsWith("/docs/dev/") || EN_ONLY_DOC_PATHS.has(basePath)) return href;
  if (!href.startsWith("/docs/") && !MARKETING_PATHS.has(basePath)) return href;
  const prefix = locale === "en" ? "" : `/${locale}`;
  return `${prefix}${href}`;
}

export const ECOSYSTEM_ROW_1 = [
  "Claude Code",
  "Cursor",
  "Codex",
  "OpenCode",
  "GitHub Copilot",
  "Zed",
  "MCP stdio / HTTP",
  "Tree-sitter",
  "SQLite + FTS5",
  "Rust Native",
] as const;

export const ECOSYSTEM_ROW_2 = [
  "TypeScript",
  "Rust",
  "Python",
  "Go",
  "Java",
  "C#",
  "C / C++",
  "PHP",
  "Ruby",
  "Swift",
  "Kotlin",
  "Godot / GDScript",
] as const;

export interface NavDropdownItem {
  title: string;
  desc: string;
  href: string;
  badge?: string;
}

export interface NavMegaSection {
  heading?: string;
  items: NavDropdownItem[];
  moreLink?: { label: string; href: string };
}

export interface NavDropdownFooter {
  label?: string;
  links: Array<{ label: string; href: string }>;
}

export interface NavDropdownGroup {
  id: string;
  label: string;
  layout?: "wide" | "compact";
  sections: NavMegaSection[];
  highlight?: NavDropdownItem;
  footer?: NavDropdownFooter;
}

export interface ProductTrioItem {
  icon: string;
  eyebrow: string;
  eyebrowTone: "crimson" | "plum" | "amber";
  title: string;
  badge: string | null;
  description: string;
  cta: string;
  ctaStyle: "outline" | "orange";
  href: string;
}

export interface UseCaseItem {
  num: string;
  icon: string;
  title: string;
  desc: string;
  href: string;
}

export interface CaseStudyItem {
  id: string;
  tab: string;
  quoteBefore: string;
  quoteHighlight: string;
  quoteAfter: string;
  author: string;
  org: string;
  badgeText: string;
  badgeSub: string;
  category: string;
  cardTitle: string;
  href: string;
  ctaLabel?: string;
}

export interface TrendingItem {
  type: string;
  title: string;
  cta: string;
  img?: string;
  diagram?: FlowDiagramKind;
  href: string;
}

export interface FooterColumn {
  heading: string;
  links: Array<{ label: string; href: string }>;
}

export interface WorkloadContent {
  tabLabel: string;
  badge?: string;
  title: string;
  description: string;
  cta: string;
  href: string;
  inputs: string;
  worksWith: string;
  outputs: string;
  diagramLabel: string;
}

export interface InstallSnippet {
  id: string;
  label: string;
  cmd: string;
}

export interface HomeCopy {
  announcementLabel: string;
  announcementLink: string;
  nav: {
    homeAria: string;
    primaryAria: string;
    langAria: string;
    themeLight: string;
    themeDark: string;
    docs: string;
    github: string;
    install: string;
    menuToggleAria: string;
    dropdowns: NavDropdownGroup[];
  };
  hero: {
    pill: string;
    h1Lines: [string, string, string];
    subtitleBefore: string;
    subtitleHighlight: string;
    subtitleAfter: string;
    installCta: string;
    docsCta: string;
    marqueeLabel: string;
  };
  trio: {
    heading: string;
    sub: string;
    items: ProductTrioItem[];
  };
  workloads: {
    pill: string;
    heading: string;
    tablistLabel: string;
    inputsLabel: string;
    worksWithLabel: string;
    outputsLabel: string;
    scrollHint: string;
    worktreeA: string;
    worktreeB: string;
    outsideToggleLabel: string;
    bannerTitle: string;
    bannerDesc: string;
    bannerCta: string;
    metrics: Array<{ value: string; label: string }>;
    items: Record<WorkloadId, WorkloadContent>;
  };
  workflows: {
    pill: string;
    heading: string;
    subLine1: string;
    subLine2: string;
    browseDocs: string;
    readGuide: string;
    items: UseCaseItem[];
    viewerTitle: string;
    viewerDesc: string;
    viewerCta: string;
    compareTitle: string;
    compareDesc: string;
    compareCta: string;
    compareLabel: string;
    compareLinks: Array<{ label: string; href: string }>;
  };
  benchmarks: {
    pill: string;
    heading: string;
    fullLinkLabel: string;
    tablistLabel: string;
    readWalkthrough: string;
    items: CaseStudyItem[];
  };
  developers: {
    pill: string;
    heading: string;
    desc: string;
    installGuideCta: string;
    docsCta: string;
    copyPrefix: string;
    copiedAnnouncement: string;
    snippets: InstallSnippet[];
  };
  deepDives: {
    pill: string;
    heading: string;
    scrollLeftAria: string;
    scrollRightAria: string;
    items: TrendingItem[];
  };
  footer: {
    tagline: string;
    copyright: string;
    privacyLink: string;
    socials: Array<{ label: string; href: string; short: string }>;
    columns: FooterColumn[];
  };
}

const SHARED_INSTALL_CMDS = {
  unix: "curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh",
  windows:
    "irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex",
  cargo: "cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs",
} as const;

export const HOME_COPY: Record<HomeLocale, HomeCopy> = {
  en: {
    announcementLabel: "Open Source · MIT:",
    announcementLink: "Layer-Lens Multi-Worktree Isolation & Deterministic Terms Gate →",
    nav: {
      homeAria: "RemGraph home",
      primaryAria: "Primary navigation",
      langAria: "Language switcher",
      themeLight: "Switch to light mode",
      themeDark: "Switch to dark mode",
      docs: "Docs",
      github: "GitHub",
      install: "Install",
      menuToggleAria: "Toggle navigation menu",
      dropdowns: [
        {
          id: "product",
          label: "Product",
          layout: "wide",
          sections: [
            {
              heading: "CORE ENGINE",
              items: [
                {
                  title: "RemGraph Engine",
                  desc: "Local Rust + tree-sitter + SQLite/FTS5 code graph",
                  href: "/engine",
                },
                {
                  title: "Layer-Lens",
                  desc: "Branch-isolated 3.0 MiB overlays for parallel worktrees",
                  href: "/layer-lens",
                  badge: "LAYERS",
                },
                {
                  title: "Terms Gate & Search",
                  desc: "17% → 96% hit rate + BM25/FTS5 + 32 MB embeddings",
                  href: "/search",
                  badge: "96% HIT",
                },
                {
                  title: "Business Flows",
                  desc: "Declared multi-step workflows, guardrails & CI checks",
                  href: "/docs/guide/flows",
                  badge: "FLOWS",
                },
              ],
            },
            {
              heading: "AGENTS & INTERFACES",
              items: [
                {
                  title: "CLI & MCP Tools",
                  desc: "12 MCP tools & CLI parity for 15+ coding agents",
                  href: "/tools",
                  badge: "MCP",
                },
                {
                  title: "Agent Guard Hooks",
                  desc: "search-method-guard, large-read-guard & ponytail discipline",
                  href: "/hooks",
                  badge: "HOOKS",
                },
                {
                  title: "RemGraph Viewer",
                  desc: "Local 127.0.0.1 interactive visualizer across 10 views",
                  href: "/viewer",
                  badge: "UI",
                },
                {
                  title: "Download & Install",
                  desc: "SHA-256 verified binaries for macOS, Linux & Windows",
                  href: "/download",
                },
              ],
            },
          ],
          footer: {
            label: "COMPARE REMGRAPH WITH",
            links: [
              { label: "Grep & LSP", href: "/compare/grep-lsp" },
              { label: "Vector RAG", href: "/compare/vector-rag" },
              { label: "Cloud Indexers", href: "/compare/cloud-indexers" },
              { label: "SCIP / LSIF", href: "/compare/scip" },
            ],
          },
        },
        {
          id: "workflows",
          label: "Use cases",
          layout: "wide",
          sections: [
            {
              heading: "AI WORKLOADS",
              items: [
                {
                  title: "Agentic AI (MCP)",
                  desc: "Deterministic MCP tools for 15+ agents & worktrees",
                  href: "/agentic-ai",
                  badge: "MCP",
                },
                {
                  title: "Deterministic Code GraphRAG",
                  desc: "Terms Gate + 32 MB embeddings + 9 ms p50 traversal",
                  href: "/graphrag",
                },
                {
                  title: "Local AI Memory",
                  desc: "Git-tracked Terms & Business Flows with zero egress",
                  href: "/ai-memory",
                  badge: "NEW",
                },
              ],
            },
            {
              heading: "CODE ANALYSIS",
              items: [
                {
                  title: "Execution Flow Tracing",
                  desc: "Declared business flows, observed calls & CI checks",
                  href: "/execution-flow-tracing",
                },
                {
                  title: "Architecture Exploration",
                  desc: "Interactive symbol maps & cross-module dependencies",
                  href: "/architecture-exploration",
                },
                {
                  title: "Risk & Dead Code",
                  desc: "Blast radius, circular deps & orphan Godot assets",
                  href: "/risk-and-dead-code",
                },
              ],
              moreLink: { label: "See all →", href: "/use-cases" },
            },
          ],
          highlight: {
            title: "Codebase Knowledge Graph",
            desc: "38 tree-sitter extractors, MVCC SQLite/FTS5 & Godot resource audit",
            href: "/knowledge-graph",
          },
          footer: {
            links: [{ label: "Case Studies & Benchmarks →", href: "/customer-stories" }],
          },
        },
        {
          id: "enterprise",
          label: "Enterprise",
          layout: "wide",
          sections: [
            {
              heading: "WHAT YOU GET",
              items: [
                {
                  title: "Enterprise Overview",
                  desc: "Flagship Layer-Lens, air-gapped privacy & CI flow gates",
                  href: "/enterprise",
                  badge: "TEAMS",
                },
                {
                  title: "AI Platform",
                  desc: "Deterministic code intelligence layer for 15+ agents",
                  href: "/ai-platform",
                },
              ],
            },
            {
              heading: "PRIVACY & SUPPORT",
              items: [
                {
                  title: "Privacy & Local-First",
                  desc: "Zero telemetry, zero cloud egress, zero LLM calls",
                  href: "/docs/privacy",
                },
                {
                  title: "Support & Diagnostics",
                  desc: "Local --debug-log playbooks, issues & maintainer help",
                  href: "/support",
                },
              ],
            },
          ],
          footer: {
            links: [
              { label: "Install RemGraph →", href: "/download" },
              { label: "Contact us →", href: "/contact-us" },
            ],
          },
        },
        {
          id: "resources",
          label: "Resources",
          layout: "compact",
          sections: [
            {
              items: [
                {
                  title: "Benchmarks & Token Economics",
                  desc: "Interactive results across 2.49M LOC, latency, RAM & multi-file audits",
                  href: "/benchmarks",
                  badge: "NEW",
                },
                {
                  title: "Quick Start",
                  desc: "Index your first repo and run explore in 2 minutes",
                  href: "/docs/guide/quick-start",
                },
                {
                  title: "CLI & MCP Reference",
                  desc: "Complete subcommand, flag, hook & MCP tool inventory",
                  href: "/docs/reference/cli",
                },
                {
                  title: "Benchmarks & Proofs",
                  desc: "Reproducible Click 8.1.7 & 39k-file monorepo measurements",
                  href: "/customer-stories",
                },
                {
                  title: "System Architecture",
                  desc: "Storage layout, daemon & MVCC query pipeline",
                  href: "/docs/dev/architecture",
                },
                {
                  title: "Engineering Blog",
                  desc: "Release notes, architecture deep dives & benchmarks",
                  href: "/blog",
                },
                {
                  title: "FAQ",
                  desc: "Common questions about indexing, hooks & agents",
                  href: "/docs/reference/faq",
                },
              ],
            },
          ],
          footer: {
            links: [{ label: "Contact Maintainers →", href: "/contact-us" }],
          },
        },
      ],
    },
    hero: {
      pill: "HARBOR 0.28.0 BENCHMARKS · 2 MODELS · 6 ARMS →",
      h1Lines: ["The Code Graph", "Engine for AI", "Agents"],
      subtitleBefore:
        "Deterministic codebase intelligence in milliseconds, cutting agent tokens by up to ",
      subtitleHighlight: "61.2% vs no-mcp (−52.6% on Hydrogen High; −58.9% / −59.2% on 2.49M LOC)",
      subtitleAfter:
        " across every branch, in your team's own words. Layer-Lens multi-worktree isolation, Terms, and Flows run 100% locally on your machine with zero data leaving it.",
      installCta: "Install RemGraph",
      docsCta: "Read the docs",
      marqueeLabel: "BUILT FOR 15+ CODING AGENTS & 38 LANGUAGE EXTRACTORS",
    },
    trio: {
      heading: "Index once. Isolate branches. Inspect flows.",
      sub: "One local Rust binary. Three layers built for real engineering teams.",
      items: [
        {
          icon: "/rem-graph-logo.svg",
          eyebrow: "FOR DEVELOPERS & AI AGENTS",
          eyebrowTone: "crimson",
          title: "RemGraph Engine",
          badge: null,
          description:
            "One native Rust binary combining tree-sitter AST extraction, SQLite/FTS5, deterministic graph traversal, and 32 MB offline embeddings.",
          cta: "Explore Engine",
          ctaStyle: "outline",
          href: "/engine",
        },
        {
          icon: "/icons/layer-lens.svg",
          eyebrow: "FOR PARALLEL GIT WORKTREES",
          eyebrowTone: "plum",
          title: "Layer-Lens",
          badge: "LAYERS",
          description:
            "One shared SQLite index on main with 3.0 MiB branch-isolated delta layers per worktree — zero duplication across parallel agents.",
          cta: "Explore Layer-Lens",
          ctaStyle: "outline",
          href: "/layer-lens",
        },
        {
          icon: "/icons/viewer-ui.svg",
          eyebrow: "FOR ARCHITECTURE & FLOW REVIEWS",
          eyebrowTone: "amber",
          title: "RemGraph Viewer",
          badge: "UI",
          description:
            "Interactive browser reader for Symbol call trails, Business Flow strips, dead-code audits, and Architecture Maps.",
          cta: "Explore Viewer",
          ctaStyle: "orange",
          href: "/viewer",
        },
      ],
    },
    workloads: {
      pill: "CODE INTELLIGENCE ENGINE",
      heading: "One local index. Four code workflows.",
      tablistLabel: "RemGraph Core Workflows",
      inputsLabel: "INPUTS",
      worksWithLabel: "WORKS WITH",
      outputsLabel: "OUTPUTS",
      scrollHint: "Swipe horizontally to inspect full diagram →",
      worktreeA: "Worktree A (main)",
      worktreeB: "Worktree B (refactored)",
      outsideToggleLabel: "Show what leaves your machine",
      bannerTitle: "Working across multiple git branches?",
      bannerDesc:
        "Layer-Lens isolates each worktree's callers and impact without re-indexing your codebase.",
      bannerCta: "Explore Layer-Lens",
      metrics: [
        { value: "−61.2%", label: "fewer tokens vs no-mcp (Neon Medium; −52.6% Hydrogen High)" },
        { value: "100%", label: "Recall@10 & 0.00% post-edit drift on both repos" },
        { value: "1.31 GB", label: "2.49M LOC peak RAM · 2.15 s incremental sync" },
        { value: "1,556", label: "MCP schema tokens (6 tools, smallest of 5 MCPs)" },
      ],
      items: {
        "terms-gate": {
          tabLabel: "Terms Gate",
          title: "Terms Gate",
          description:
            "Coding agents guess filenames and grep noisy tokens when asked in business language. RemGraph's Terms Gate maps plain-language project phrases directly to verified code symbols before traversal starts — deterministic, zero LLM calls, and shared across every developer and agent.",
          cta: "Explore Terms Gate & Search",
          href: "/search",
          inputs: "Natural-language business phrases · Project glossary (.rem-graph/terms.json)",
          worksWith: "rem-graph explore · rem-graph terms · rem_graph_explore (MCP)",
          outputs: "Exact symbol anchors · Verbatim source with caller/callee trail",
          diagramLabel:
            "Terms Gate pipeline resolving plain-language prompt through glossary match, FTS5 rank, and symbol anchor to strip_ansi at src/click/_compat.py:485",
        },
        "business-flows": {
          tabLabel: "Business Flows",
          badge: "NEW",
          title: "Business Flows",
          description:
            "Documented architecture rots the moment someone refactors a call chain. Declare multi-step business flows ([entry] → [logic] → [storage]) once and let RemGraph verify every step against the live tree-sitter call graph — surfacing broken or drifted edges immediately.",
          cta: "See Business Flows verification",
          href: "/ai-memory",
          inputs: "Declared flow steps (.rem-graph/flows/*.json) · Live tree-sitter call index",
          worksWith: "rem-graph flows show · rem_graph_flow (MCP) · CI rem-graph check",
          outputs: "Observed call evidence (1 → 2) · Immediate drift detection on refactors",
          diagramLabel:
            "Business Flows verification comparing Worktree A (unstyle to strip_ansi verified) against Worktree B (caller shifted to plain_terminal_text:603)",
        },
        "layer-lens": {
          tabLabel: "Layer-Lens",
          title: "Layer-Lens",
          description:
            "Running parallel git worktrees or multi-agent branches shouldn't duplicate gigabyte indexes. Layer-Lens shares one base SQLite/FTS5 graph and layers lightweight per-branch deltas on top — compare direct callers and blast radius across branches in milliseconds.",
          cta: "Learn about Layer-Lens",
          href: "/layer-lens",
          inputs: "Base branch index (main) · Per-worktree branch deltas · Target symbol",
          worksWith: "rem-graph layers · rem-graph impact --depth 1 · Parallel AI worktrees",
          outputs: "Branch-isolated callers & impact diff · Zero index duplication",
          diagramLabel:
            "Layer-Lens architecture sharing one SQLite/FTS5 base index across parallel git worktrees A and B with isolated impact diff",
        },
        "local-mcp": {
          tabLabel: "Local CLI & MCP",
          title: "Local CLI & MCP",
          description:
            "One local Rust binary parses your repository with tree-sitter into a single SQLite/FTS5 knowledge graph. Developers query it from the terminal via CLI while coding assistants query the exact same graph over MCP — 100% on-device with zero cloud upload or API keys.",
          cta: "Explore CLI & MCP Tools",
          href: "/tools",
          inputs: "Local repository files · CLI queries · MCP tool calls (stdio / HTTP)",
          worksWith: "Claude Code · Codex · Cursor · OpenCode · GitHub Copilot · Zed",
          outputs: "Deterministic code context · 9 ms p50 local queries · 100% air-gapped privacy",
          diagramLabel:
            "Local CLI and MCP architecture showing zero outbound network egress from developer machine",
        },
      },
    },
    workflows: {
      pill: "CODEBASE INTELLIGENCE",
      heading: "Same local graph. Every workflow.",
      subLine1: "The same deterministic SQLite/FTS5 index that powers AI agents",
      subLine2: "also drives terminal impact analysis, flow checks, and architecture maps",
      browseDocs: "Browse all use cases →",
      readGuide: "Explore workflow →",
      items: [
        {
          num: "01",
          icon: "/icons/network.svg",
          title: "Deterministic Code GraphRAG",
          desc: "Pair Terms Gate, 32 MB offline embeddings (potion-code-16M-v2), and call-graph expansion in 1 round-trip at 9 ms p50.",
          href: "/graphrag",
        },
        {
          num: "02",
          icon: "/icons/shield.svg",
          title: "Local Project Memory (Terms)",
          desc: "Commit multilingual domain phrases in .rem-graph/terms.json to lift explore hit rate from 17% to 96% — 100% on-device.",
          href: "/ai-memory",
        },
        {
          num: "03",
          icon: "/icons/route.svg",
          title: "Execution flow tracing",
          desc: "Trace [entry] → [logic] → [storage] call chains with confidence signals and catch drifted edges automatically in CI.",
          href: "/execution-flow-tracing",
        },
        {
          num: "04",
          icon: "/icons/identity.svg",
          title: "Agentic MCP & worktrees",
          desc: "Serve 15+ coding agents via deterministic MCP tools across parallel git worktrees at just 3.0 MiB per Layer-Lens delta.",
          href: "/agentic-ai",
        },
        {
          num: "05",
          icon: "/icons/graph.svg",
          title: "Codebase knowledge graph",
          desc: "Extract symbols, calls, imports, inheritance, and types across 38 language/template extractors into MVCC SQLite/FTS5.",
          href: "/knowledge-graph",
        },
        {
          num: "06",
          icon: "/icons/box.svg",
          title: "Dead code & regression risk",
          desc: "Catch import cycles, blast radius, unreferenced symbols, orphan Godot resources, and exact affected CI tests.",
          href: "/risk-and-dead-code",
        },
      ],
      viewerTitle: "Exploring a large codebase visually?",
      viewerDesc:
        "RemGraph Viewer renders interactive Symbol, Flow, and Architecture Map views straight from your local index.",
      viewerCta: "Explore Viewer",
      compareTitle: "Still grepping large repos with coding agents?",
      compareDesc:
        "Stop burning context windows on blind text search. Compare RemGraph's deterministic local graph against grep/ripgrep & LSP.",
      compareCta: "Compare with grep & LSP →",
      compareLabel: "COMPARE REMGRAPH APPROACH WITH",
      compareLinks: [
        { label: "ripgrep / grep & LSP", href: "/compare/grep-lsp" },
        { label: "Vector-only RAG", href: "/compare/vector-rag" },
        { label: "Cloud Code Indexers", href: "/compare/cloud-indexers" },
        { label: "Sourcegraph / SCIP", href: "/compare/scip" },
      ],
    },
    benchmarks: {
      pill: "VERIFIED AS-BUILT BENCHMARKS",
      heading: "Measured on real repositories, reproducible locally",
      fullLinkLabel: "Full benchmarks & interactive charts →",
      tablistLabel: "Benchmark highlights",
      readWalkthrough: "Read walkthrough →",
      items: [
        {
          id: "competitive-benchmarks",
          tab: "−61.2% Tokens",
          quoteBefore:
            "“Across 12 Harbor 0.28.0 tasks on sculta (Rust) and enterprise-private (2.49M LOC TS), RemGraph passes 12/12 on both models and cuts tokens by ",
          quoteHighlight:
            "−61.2% vs no-mcp on Neon Medium (−59.2% on 2.49M LOC) and −52.6% on Hydrogen High (−58.9% on 2.49M LOC) — the only MCP tool beating no-mcp on both models.",
          quoteAfter: "”",
          author: "Harbor 0.28.0 Competitive Benchmark",
          org: "RemGraph vs GitNexus · CBM · CodeGraph · Serena · no-mcp",
          badgeText: "−61.2%",
          badgeSub: "VS NO-MCP",
          category: "TOKEN ECONOMICS",
          cardTitle: "Benchmarks: Hydrogen High & Neon Medium vs 4 MCP Competitors",
          href: "/benchmarks",
          ctaLabel: "Interactive charts & 12-task breakdown →",
        },
        {
          id: "layer-lens",
          tab: "Layer-Lens",
          quoteBefore:
            "“One physical SQLite store on main powers parallel git worktrees in 8.1 s and ",
          quoteHighlight:
            "3.0 MiB per isolated child layer — 980× smaller than duplicating the index.",
          quoteAfter: "”",
          author: "MVCC Layered Storage",
          org: "RemGraph Benchmarks",
          badgeText: "980×",
          badgeSub: "SMALLER",
          category: "MULTI-WORKTREE STORAGE",
          cardTitle: "Layer-Lens: One Shared Index for Every Git Branch and Parallel Coding Agent",
          href: "/layer-lens",
        },
        {
          id: "terms-gate",
          tab: "Terms Gate",
          quoteBefore:
            "“One-line multilingual domain vocabulary mappings lift rem-graph explore hit rate ",
          quoteHighlight: "from 17% to 96% on declared team phrases — with zero LLM calls.",
          quoteAfter: "”",
          author: "Deterministic Terms Gate",
          org: "Explore Accuracy Suite",
          badgeText: "96%",
          badgeSub: "HIT RATE",
          category: "TEAM VOCABULARY",
          cardTitle: "Terms: Bridging Multilingual Product Language to Exact Code Symbols",
          href: "/search",
        },
        {
          id: "click-walkthrough",
          tab: "9 ms Latency",
          quoteBefore:
            "“Verified end-to-end on Click 8.1.7: callers and impact queries resolve in ",
          quoteHighlight:
            "9 ms p50 and cleanly separate Worktree A (unstyle:591) from Worktree B (plain_terminal_text:603).",
          quoteAfter: "”",
          author: "Reproducible CLI / MCP Proof",
          org: "Click 8.1.7 · 874ca2bc",
          badgeText: "9 ms",
          badgeSub: "P50 LATENCY",
          category: "REPRODUCIBLE PROOF",
          cardTitle: "End-to-End Walkthrough: Terms, Business Flows, and Layer-Lens on Click 8.1.7",
          href: "/customer-stories",
        },
        {
          id: "agent-hooks",
          tab: "Guard Hooks",
          quoteBefore:
            "“Three project-local hooks installed by rem-graph install steer structural grep to MCP, ",
          quoteHighlight:
            "cap file reads at 250 lines / 25,000 chars with auto Markdown outlines, and enforce minimal-diff discipline across 4 clients.",
          quoteAfter: "”",
          author: "Project-Local Agent Guard Hooks",
          org: "Claude Code · Antigravity · Codex · Cursor",
          badgeText: "3",
          badgeSub: "GUARD HOOKS",
          category: "AGENT GUARD HOOKS",
          cardTitle: "Guard Hooks: Keep Coding Agents on the Graph — Not Dumping Whole Files",
          href: "/hooks",
        },
      ],
    },
    developers: {
      pill: "FOR DEVELOPERS",
      heading: "Start in seconds",
      desc: "One SHA-256 verified Rust binary, MIT licensed, free forever. Ships with bundled SQLite, 38 language extractors, optional 32 MB offline embeddings, and native MCP for Claude Code, Cursor, Codex, and OpenCode.",
      installGuideCta: "Install guide",
      docsCta: "Follow docs →",
      copyPrefix: "Copy",
      copiedAnnouncement: "Command copied to clipboard",
      snippets: [
        { id: "unix", label: "Linux / macOS (SHA-256 verified)", cmd: SHARED_INSTALL_CMDS.unix },
        { id: "windows", label: "Windows PowerShell 5.1+", cmd: SHARED_INSTALL_CMDS.windows },
        { id: "cargo", label: "Cargo (from source)", cmd: SHARED_INSTALL_CMDS.cargo },
      ],
    },
    deepDives: {
      pill: "DEEP DIVES & ARCHITECTURE",
      heading: "Explore RemGraph under the hood",
      scrollLeftAria: "Scroll guides left",
      scrollRightAria: "Scroll guides right",
      items: [
        {
          type: "ARCHITECTURE",
          title: "Layer-Lens: One Shared Index Across Parallel Git Worktrees",
          cta: "Read guide",
          diagram: "layer-lens-overview",
          href: "/docs/guide/layer-lens",
        },
        {
          type: "WORKFLOW",
          title: "Business Flows: Keep Every Refactor Inside Verified Call Chains",
          cta: "Read guide",
          diagram: "business-flows",
          href: "/docs/guide/flows",
        },
        {
          type: "GLOSSARY",
          title: "Terms Gate: Lift Explore Hit Rate From 17% to 96% in Your Team's Words",
          cta: "Read guide",
          diagram: "terms-hybrid",
          href: "/docs/guide/terms",
        },
        {
          type: "GUARD HOOKS",
          title: "Agent Guard Hooks: Keep Coding Agents on the Graph — Not Dumping Whole Files",
          cta: "Read guide",
          diagram: "agent-hooks",
          href: "/docs/guide/hooks",
        },
        {
          type: "DAEMON",
          title: "Shared Local Daemon: 70–525 MiB RAM Tuned for Multi-Agent Laptops",
          cta: "Read guide",
          diagram: "engine-daemon",
          href: "/docs/guide/keeping-current",
        },
        {
          type: "VIEWER UI",
          title: "RemGraph Viewer: Inspect Symbols, Flows & Architecture Maps Locally",
          cta: "Explore UI",
          img: "/screens/viewer-map-dark.webp",
          href: "/docs/guide/viewer",
        },
        {
          type: "OVERVIEW",
          title: "CLI & MCP Equivalence: One Deterministic Graph for Humans and Agents",
          cta: "Read guide",
          diagram: "engine-overview",
          href: "/docs/guide/what-is-rem-graph",
        },
      ],
    },
    footer: {
      tagline:
        "Deterministic local codebase graph for developers and coding agents. Zero cloud, zero LLM calls.",
      copyright: "© 2026 RemGraph · MIT License · ",
      privacyLink: "Local-First Privacy",
      socials: [
        { label: "GitHub", href: REPO_URL, short: "GH" },
        { label: "Releases", href: `${REPO_URL}/releases`, short: "REL" },
        { label: "Issues", href: `${REPO_URL}/issues`, short: "ISS" },
        { label: "Docs", href: "/docs/", short: "DOC" },
      ],
      columns: [
        {
          heading: "Product",
          links: [
            { label: "RemGraph Engine", href: "/engine" },
            { label: "Layer-Lens", href: "/layer-lens" },
            { label: "RemGraph Viewer", href: "/viewer" },
            { label: "CLI & MCP Tools", href: "/tools" },
            { label: "Agent Guard Hooks", href: "/hooks" },
            { label: "Terms Gate & Search", href: "/search" },
            { label: "AI Platform", href: "/ai-platform" },
            { label: "Enterprise", href: "/enterprise" },
            { label: "Download & Install", href: "/download" },
          ],
        },
        {
          heading: "Compare",
          links: [
            { label: "vs grep / ripgrep & LSP", href: "/compare/grep-lsp" },
            { label: "vs Vector-only RAG", href: "/compare/vector-rag" },
            { label: "vs Cloud Indexers", href: "/compare/cloud-indexers" },
            { label: "vs Sourcegraph / SCIP", href: "/compare/scip" },
          ],
        },
        {
          heading: "Agents & CLI",
          links: [
            { label: "Agents Guide", href: "/docs/guide/agents" },
            { label: "CLI Reference", href: "/docs/reference/cli" },
            { label: "MCP Reference", href: "/docs/reference/mcp" },
            { label: "Languages", href: "/docs/reference/languages" },
            { label: "Godot Audit", href: "/docs/reference/godot" },
          ],
        },
        {
          heading: "Architecture",
          links: [
            { label: "Docs Home", href: "/docs/" },
            { label: "System Architecture", href: "/docs/dev/architecture" },
            { label: "Data Model", href: "/docs/dev/data-model" },
            { label: "Benchmarks", href: "/docs/dev/benchmark-results" },
            { label: "Troubleshooting", href: "/docs/reference/troubleshooting" },
          ],
        },
        {
          heading: "Resources",
          links: [
            { label: "Engineering Blog", href: "/blog" },
            { label: "Case Studies", href: "/customer-stories" },
            { label: "Quick Start", href: "/docs/guide/quick-start" },
            { label: "FAQ", href: "/docs/reference/faq" },
            { label: "Support", href: "/support" },
            { label: "Privacy", href: "/docs/privacy" },
            { label: "Contact Us", href: "/contact-us" },
          ],
        },
        {
          heading: "Project",
          links: [
            { label: "GitHub Repository", href: REPO_URL },
            { label: "Releases", href: `${REPO_URL}/releases` },
            { label: "Issues", href: `${REPO_URL}/issues` },
            { label: "MIT License", href: `${REPO_URL}/blob/main/LICENSE-MIT` },
          ],
        },
      ],
    },
  },

  zh: {
    announcementLabel: "开源 · MIT 协议：",
    announcementLink: "Layer-Lens 多工作树隔离与确定性术语网关 →",
    nav: {
      homeAria: "RemGraph 首页",
      primaryAria: "主导航",
      langAria: "切换语言",
      themeLight: "切换为浅色模式",
      themeDark: "切换为深色模式",
      docs: "文档",
      github: "GitHub",
      install: "安装",
      menuToggleAria: "切换导航菜单",
      dropdowns: [
        {
          id: "product",
          label: "产品",
          layout: "wide",
          sections: [
            {
              heading: "核心引擎",
              items: [
                {
                  title: "RemGraph 引擎",
                  desc: "本机 Rust + tree-sitter + SQLite/FTS5 代码图谱",
                  href: "/engine",
                },
                {
                  title: "Layer-Lens 分层视图",
                  desc: "按分支隔离的 3.0 MiB 多工作树增量层",
                  href: "/layer-lens",
                  badge: "LAYERS",
                },
                {
                  title: "Terms 网关与混合检索",
                  desc: "17% → 96% 命中率 + BM25/FTS5 + 32 MB 离线模型",
                  href: "/search",
                  badge: "96% HIT",
                },
                {
                  title: "业务流程（Business Flows）",
                  desc: "声明式多步骤流程、架构约束与 CI 漂移校验",
                  href: "/docs/guide/flows",
                  badge: "FLOWS",
                },
              ],
            },
            {
              heading: "编码助手与界面",
              items: [
                {
                  title: "CLI 与 MCP 工具",
                  desc: "12 个 MCP 工具与 CLI 等价支持 15+ 编码助手",
                  href: "/tools",
                  badge: "MCP",
                },
                {
                  title: "Agent 守护钩子",
                  desc: "search-method-guard、large-read-guard 与 ponytail 纪律",
                  href: "/hooks",
                  badge: "HOOKS",
                },
                {
                  title: "RemGraph 浏览器查看器",
                  desc: "127.0.0.1 本机交互式 10 视图代码可视化界面",
                  href: "/viewer",
                  badge: "UI",
                },
                {
                  title: "下载与安装",
                  desc: "macOS、Linux 与 Windows 预编译包（SHA-256 校验）",
                  href: "/download",
                },
              ],
            },
          ],
          footer: {
            label: "横向对比",
            links: [
              { label: "Grep & LSP", href: "/compare/grep-lsp" },
              { label: "Vector RAG", href: "/compare/vector-rag" },
              { label: "云端索引", href: "/compare/cloud-indexers" },
              { label: "SCIP / LSIF", href: "/compare/scip" },
            ],
          },
        },
        {
          id: "workflows",
          label: "应用场景",
          layout: "wide",
          sections: [
            {
              heading: "AI 编码工作负载",
              items: [
                {
                  title: "智能体代码导航 (MCP)",
                  desc: "为 15+ 编码助手与并行工作树提供确定性 MCP",
                  href: "/agentic-ai",
                  badge: "MCP",
                },
                {
                  title: "确定性代码 GraphRAG",
                  desc: "Terms Gate + 32 MB 离线词向量 + 9 ms p50 图遍历",
                  href: "/graphrag",
                },
                {
                  title: "本机项目记忆",
                  desc: "Git 追踪 Terms 与 Business Flows，零外传",
                  href: "/ai-memory",
                  badge: "NEW",
                },
              ],
            },
            {
              heading: "代码架构与分析",
              items: [
                {
                  title: "执行流追踪与 CI 门禁",
                  desc: "业务流声明、实测调用证据与 CI 校验",
                  href: "/execution-flow-tracing",
                },
                {
                  title: "架构探索与映射",
                  desc: "交互式符号视图与跨模块依赖梳理",
                  href: "/architecture-exploration",
                },
                {
                  title: "风险与死代码分析",
                  desc: "影响半径、循环依赖与 Godot 孤立资源审计",
                  href: "/risk-and-dead-code",
                },
              ],
              moreLink: { label: "查看全部 →", href: "/use-cases" },
            },
          ],
          highlight: {
            title: "代码库知识图谱",
            desc: "38 种 tree-sitter 提取器、MVCC SQLite/FTS5 与 Godot 资源审计",
            href: "/knowledge-graph",
          },
          footer: {
            links: [{ label: "实践案例与基准实测 →", href: "/customer-stories" }],
          },
        },
        {
          id: "enterprise",
          label: "企业方案",
          layout: "wide",
          sections: [
            {
              heading: "核心能力",
              items: [
                {
                  title: "企业与团队概览",
                  desc: "旗舰 Layer-Lens、离线零外发隐私与 CI 流程门禁",
                  href: "/enterprise",
                  badge: "TEAMS",
                },
                {
                  title: "AI 智能平台",
                  desc: "面向 15+ AI 编码助手的确定性代码智能底座",
                  href: "/ai-platform",
                },
              ],
            },
            {
              heading: "隐私与支持",
              items: [
                {
                  title: "本机优先与隐私",
                  desc: "零遥测、零云端上传、零 LLM 调用",
                  href: "/docs/privacy",
                },
                {
                  title: "技术支持与诊断",
                  desc: "本机 --debug-log 排障手册与 GitHub 开源支持",
                  href: "/support",
                },
              ],
            },
          ],
          footer: {
            links: [
              { label: "安装 RemGraph →", href: "/download" },
              { label: "联系我们 →", href: "/contact-us" },
            ],
          },
        },
        {
          id: "resources",
          label: "资源",
          layout: "compact",
          sections: [
            {
              items: [
                {
                  title: "基准测试与 Token 经济学",
                  desc: "249 万行私有仓交互式图表、延迟内存与多文件审计对比",
                  href: "/benchmarks",
                  badge: "NEW",
                },
                {
                  title: "快速上手",
                  desc: "两分钟完成首个仓库索引与 explore 查询",
                  href: "/docs/guide/quick-start",
                },
                {
                  title: "CLI 与 MCP 参考 (English)",
                  desc: "子命令、参数、钩子与 MCP 工具完整清单",
                  href: "/docs/reference/cli",
                },
                {
                  title: "基准实测与案例",
                  desc: "Click 8.1.7 与 39k 单仓可复现测量数据",
                  href: "/customer-stories",
                },
                {
                  title: "系统架构 (English)",
                  desc: "存储布局、共享守护进程与 MVCC 查询流水线",
                  href: "/docs/dev/architecture",
                },
                {
                  title: "工程博客",
                  desc: "版本发布说明、架构深潜与可复现基准测试",
                  href: "/blog",
                },
                {
                  title: "常见问题",
                  desc: "关于索引、钩子、分支隔离与编码助手的常见疑问",
                  href: "/docs/reference/faq",
                },
              ],
            },
          ],
          footer: {
            links: [{ label: "联系维护者 →", href: "/contact-us" }],
          },
        },
      ],
    },
    hero: {
      pill: "HARBOR 0.28.0 横向基准 · 双模型 · 6 组方案 →",
      h1Lines: ["面向 AI 编码助手的", "本机确定性", "代码图谱引擎"],
      subtitleBefore: "毫秒级返回确定性代码上下文，相对 no-mcp 最高节省 ",
      subtitleHighlight:
        "61.2% Token（Neon Medium −61.2%、Hydrogen High −52.6%；249 万行仓 −58.9% / −59.2%）",
      subtitleAfter:
        "，跨越每个 Git 分支，理解团队自己的业务术语。内置 Layer-Lens 多工作树隔离、Terms 与 Flows，全部运行在本机，零代码外发。",
      installCta: "安装 RemGraph",
      docsCta: "阅读文档",
      marqueeLabel: "原生支持 15+ 编码助手与 38 种语言解析器",
    },
    trio: {
      heading: "一次索引，分支隔离，链路可验。",
      sub: "一个本机 Rust 二进制文件，为真实工程团队打造的三层能力。",
      items: [
        {
          icon: "/rem-graph-logo.svg",
          eyebrow: "面向开发者与 AI 助手",
          eyebrowTone: "crimson",
          title: "RemGraph 引擎",
          badge: null,
          description:
            "单个 Rust 原生二进制融合 tree-sitter AST 提取、SQLite/FTS5、确定性图遍历与 32 MB 离线词向量。",
          cta: "了解引擎",
          ctaStyle: "outline",
          href: "/engine",
        },
        {
          icon: "/icons/layer-lens.svg",
          eyebrow: "面向并行 GIT 工作树",
          eyebrowTone: "plum",
          title: "Layer-Lens",
          badge: "LAYERS",
          description:
            "主分支共享一份 SQLite 基础索引，每个子工作树仅占 3.0 MiB 分支增量层，并行运行多个助手零冗余。",
          cta: "了解 Layer-Lens",
          ctaStyle: "outline",
          href: "/layer-lens",
        },
        {
          icon: "/icons/viewer-ui.svg",
          eyebrow: "面向架构与流程评审",
          eyebrowTone: "amber",
          title: "RemGraph 查看器",
          badge: "UI",
          description:
            "本机交互式浏览器界面，直读索引呈现符号调用路径、业务流程条带、死代码审计与架构地图。",
          cta: "了解查看器",
          ctaStyle: "orange",
          href: "/viewer",
        },
      ],
    },
    workloads: {
      pill: "代码智能引擎",
      heading: "一份本机索引，驱动四类核心工作流。",
      tablistLabel: "RemGraph 核心工作流",
      inputsLabel: "输入",
      worksWithLabel: "协同工具",
      outputsLabel: "确定性输出",
      scrollHint: "左右滑动查看完整架构图 →",
      worktreeA: "工作树 A (main)",
      worktreeB: "工作树 B (重构分支)",
      outsideToggleLabel: "查看离开本机的数据",
      bannerTitle: "同时在多个 Git 分支上并行开发？",
      bannerDesc: "Layer-Lens 按工作树精准隔离调用方与影响范围，无需重复索引整仓。",
      bannerCta: "了解 Layer-Lens",
      metrics: [
        { value: "−61.2%", label: "较 no-mcp 节省 Token（Neon Medium；Hydrogen High −52.6%）" },
        { value: "100%", label: "双仓 Recall@10 与 0.00% 编辑后漂移" },
        { value: "1.31 GB", label: "249 万行仓峰值内存 · 2.15 s 增量同步" },
        { value: "1,556", label: "MCP Schema Token（6 工具，5 款 MCP 最小）" },
      ],
      items: {
        "terms-gate": {
          tabLabel: "术语网关",
          title: "术语网关 Terms Gate",
          description:
            "当需求使用业务语言描述时，编码助手往往靠猜文件名和盲目 grep 消耗上下文。RemGraph 术语网关在图遍历前先将团队自然语言短语精确映射到真实代码符号——完全确定、零 LLM 调用，且团队与助手共享同一份词表。",
          cta: "了解术语网关与检索",
          href: "/search",
          inputs: "自然语言业务短语 · 项目术语表 (.rem-graph/terms.json)",
          worksWith: "rem-graph explore · rem-graph terms · rem_graph_explore (MCP)",
          outputs: "精确符号锚点 · 原文代码片段与上下游调用链",
          diagramLabel:
            "术语网关流水线：通过术语表匹配、FTS5 排序和符号锚点将业务短语解析到 src/click/_compat.py:485 的 strip_ansi",
        },
        "business-flows": {
          tabLabel: "业务流程",
          badge: "NEW",
          title: "业务流程校验",
          description:
            "重构一旦改动调用链，静态文档立刻过时。只需声明一次 [entry] → [logic] → [storage] 业务流程，RemGraph 就会基于实时 tree-sitter 调用图持续核验每一步边关系，在 CI 中第一时间暴露漂移或断裂。",
          cta: "查看业务流程校验",
          href: "/ai-memory",
          inputs: "声明的流程步骤 (.rem-graph/flows/*.json) · 实时 tree-sitter 调用索引",
          worksWith: "rem-graph flows show · rem_graph_flow (MCP) · CI rem-graph check",
          outputs: "实测调用证据 (1 → 2) · 重构导致的链路漂移告警",
          diagramLabel:
            "业务流程校验对比：工作树 A 中 unstyle 到 strip_ansi 调用边已验证，工作树 B 中直接调用方切换为 plain_terminal_text:603",
        },
        "layer-lens": {
          tabLabel: "Layer-Lens",
          title: "Layer-Lens 多工作树隔离",
          description:
            "并行使用多个 Git worktree 或多 Agent 分支，不应把 GB 级索引复制多份。Layer-Lens 让所有工作树共享主分支 SQLite/FTS5 基础库，仅叠加极小的分支增量层——毫秒级对比不同分支的调用方与影响面。",
          cta: "了解 Layer-Lens",
          href: "/layer-lens",
          inputs: "主分支基础索引 (main) · 每工作树增量层 · 目标符号",
          worksWith: "rem-graph layers · rem-graph impact --depth 1 · 并行 AI 工作树",
          outputs: "分支隔离的调用方与影响面差异 · 零索引复制",
          diagramLabel:
            "Layer-Lens 架构：并行工作树 A 与 B 共享单一 SQLite/FTS5 基础索引并隔离计算 impact 差异",
        },
        "local-mcp": {
          tabLabel: "本机 CLI & MCP",
          title: "本机 CLI 与 MCP 同源引擎",
          description:
            "单个本机 Rust 二进制用 tree-sitter 将代码库构建为 SQLite/FTS5 知识图谱。开发者在终端使用 CLI，编码助手通过 MCP 查询同一份图谱——100% 运行在本机，无需 API Key，不向云端发送任何代码。",
          cta: "了解 CLI 与 MCP 工具",
          href: "/tools",
          inputs: "本机仓库源码 · 终端 CLI 查询 · MCP 工具调用 (stdio / HTTP)",
          worksWith: "Claude Code · Codex · Cursor · OpenCode · GitHub Copilot · Zed",
          outputs: "确定性代码上下文 · 9 ms p50 本机查询 · 100% 离线隐私",
          diagramLabel: "本机 CLI 与 MCP 架构图，展示零外网数据流出的本机安全边界",
        },
      },
    },
    workflows: {
      pill: "代码库确定性智能",
      heading: "同一份本机图谱，支撑全部研发场景。",
      subLine1: "为 AI 编码助手提供精确上下文的同一份 SQLite/FTS5 索引，",
      subLine2: "同样驱动终端影响面分析、流程校验与可视化架构地图",
      browseDocs: "浏览全部应用场景 →",
      readGuide: "查看方案 →",
      items: [
        {
          num: "01",
          icon: "/icons/network.svg",
          title: "确定性代码 GraphRAG",
          desc: "融合 Terms Gate、32 MB 离线词向量（potion-code-16M-v2）与调用图扩展，9 ms p50 单次往返返回原文上下文。",
          href: "/graphrag",
        },
        {
          num: "02",
          icon: "/icons/shield.svg",
          title: "本机项目记忆（Terms）",
          desc: "将多语言业务词表提交至 .rem-graph/terms.json，把 explore 命中率从 17% 提至 96%——100% 本机运行。",
          href: "/ai-memory",
        },
        {
          num: "03",
          icon: "/icons/route.svg",
          title: "调用图与执行流追踪",
          desc: "逐跳追踪 [entry] → [logic] → [storage] 调用链与置信度信号，并在 CI 中自动拦截漂移链路。",
          href: "/execution-flow-tracing",
        },
        {
          num: "04",
          icon: "/icons/identity.svg",
          title: "MCP 智能体与并行工作树",
          desc: "通过确定性 MCP 工具服务 15+ 编码助手，借助 Layer-Lens 以 3.0 MiB 增量隔离并行 Git 工作树。",
          href: "/agentic-ai",
        },
        {
          num: "05",
          icon: "/icons/graph.svg",
          title: "代码库知识图谱",
          desc: "用 38 种语言与模板解析器提取符号、调用、导入、继承与类型，存入 MVCC SQLite/FTS5 图谱。",
          href: "/knowledge-graph",
        },
        {
          num: "06",
          icon: "/icons/box.svg",
          title: "死代码与回归风险检测",
          desc: "一键发现循环依赖、爆炸半径、未引用符号、孤立 Godot 资源以及受 PR 影响的精准测试集。",
          href: "/risk-and-dead-code",
        },
      ],
      viewerTitle: "想以可视化方式浏览大型代码库？",
      viewerDesc: "RemGraph 浏览器查看器直读本机索引，呈现交互式符号调用链、业务流程与架构地图。",
      viewerCta: "体验查看器",
      compareTitle: "还在让编码助手靠 grep 硬扫大仓？",
      compareDesc:
        "别再把上下文窗口浪费在盲目文本搜索上。直接对比 RemGraph 本机确定性图谱与 grep/ripgrep & LSP。",
      compareCta: "对比 grep 与 LSP →",
      compareLabel: "将 REMGRAPH 方案对比",
      compareLinks: [
        { label: "ripgrep / grep & LSP", href: "/compare/grep-lsp" },
        { label: "纯向量 RAG", href: "/compare/vector-rag" },
        { label: "云端代码索引", href: "/compare/cloud-indexers" },
        { label: "Sourcegraph / SCIP", href: "/compare/scip" },
      ],
    },
    benchmarks: {
      pill: "实测可复现基准",
      heading: "来自真实仓库的测量数据，支持本机复现",
      fullLinkLabel: "查看完整基准与交互图表 →",
      tablistLabel: "基准实测亮点",
      readWalkthrough: "查看完整说明 →",
      items: [
        {
          id: "competitive-benchmarks",
          tab: "省 61.2% Token",
          quoteBefore:
            "“在 sculta (Rust) 与 enterprise-private (249 万行 TS) 共 12 项 Harbor 0.28.0 任务上，RemGraph 双模型全部 12/12 通过，Token 较 no-mcp 节省 ",
          quoteHighlight:
            "Neon Medium −61.2%（249 万行仓 −59.2%）、Hydrogen High −52.6%（249 万行仓 −58.9%）——唯一在双模型均跑赢 no-mcp 的 MCP 工具。",
          quoteAfter: "”",
          author: "Harbor 0.28.0 横向基准",
          org: "RemGraph vs GitNexus · CBM · CodeGraph · Serena · no-mcp",
          badgeText: "−61.2%",
          badgeSub: "VS NO-MCP",
          category: "TOKEN 经济学",
          cardTitle: "基准报告：Hydrogen High 与 Neon Medium 对比 4 款 MCP",
          href: "/benchmarks",
          ctaLabel: "查看交互图表与 12 项任务明细 →",
        },
        {
          id: "layer-lens",
          tab: "Layer-Lens",
          quoteBefore: "“主分支上的一份 SQLite 物理索引即可在 8.1 s 内挂载并行工作树，",
          quoteHighlight: "每个隔离增量层仅占 3.0 MiB——比复制整份索引小 980 倍。",
          quoteAfter: "”",
          author: "MVCC 分层存储",
          org: "RemGraph 基准套件",
          badgeText: "980×",
          badgeSub: "体积缩减",
          category: "多工作树存储",
          cardTitle: "Layer-Lens：所有 Git 分支与并行编码助手共享一份基础索引",
          href: "/layer-lens",
        },
        {
          id: "terms-gate",
          tab: "Terms 术语网关",
          quoteBefore: "“一行多语言业务术语映射即可将 rem-graph explore 的命中率",
          quoteHighlight: "从 17% 提升至 96%——全程零 LLM 调用。",
          quoteAfter: "”",
          author: "确定性术语网关",
          org: "Explore 精度验证集",
          badgeText: "96%",
          badgeSub: "命中率",
          category: "团队术语表",
          cardTitle: "Terms：把多语言产品业务短语直接对齐到精确代码符号",
          href: "/search",
        },
        {
          id: "click-walkthrough",
          tab: "9 ms 低延迟",
          quoteBefore: "“在 Click 8.1.7 上端到端复现：callers 与 impact 查询耗时 ",
          quoteHighlight:
            "9 ms p50，并准确区分工作树 A (unstyle:591) 与工作树 B (plain_terminal_text:603)。",
          quoteAfter: "”",
          author: "可复现 CLI / MCP 验证",
          org: "Click 8.1.7 · 874ca2bc",
          badgeText: "9 ms",
          badgeSub: "P50 延迟",
          category: "端到端实证",
          cardTitle: "Click 8.1.7 完整演练：Terms、Business Flows 与 Layer-Lens 实测",
          href: "/customer-stories",
        },
        {
          id: "agent-hooks",
          tab: "守护钩子",
          quoteBefore: "“由 rem-graph install 自动安装的三套项目级钩子将结构化 grep 引导至 MCP，",
          quoteHighlight:
            "在 250 行 / 25,000 字符处拦截整文件读取并附带 Markdown 大纲，同时跨 4 大客户端执行最小改动纪律。",
          quoteAfter: "”",
          author: "项目级 Agent 守护钩子",
          org: "Claude Code · Antigravity · Codex · Cursor",
          badgeText: "3",
          badgeSub: "套守护钩子",
          category: "AGENT 守护钩子",
          cardTitle: "Agent 守护钩子：让编码助手始终沿图谱工作——不再整文件倾倒上下文",
          href: "/hooks",
        },
      ],
    },
    developers: {
      pill: "开发者快速开始",
      heading: "几秒钟即可启动",
      desc: "单个带 SHA-256 校验的 Rust 二进制文件，MIT 开源免费。内置 SQLite、38 种语言解析器、可选 32 MB 离线语义模型，并原生支持 Claude Code、Cursor、Codex 与 OpenCode 的 MCP 协议。",
      installGuideCta: "完整安装指南",
      docsCta: "阅读文档 →",
      copyPrefix: "复制",
      copiedAnnouncement: "命令已复制到剪贴板",
      snippets: [
        { id: "unix", label: "Linux / macOS（自动校验 SHA-256）", cmd: SHARED_INSTALL_CMDS.unix },
        { id: "windows", label: "Windows PowerShell 5.1+", cmd: SHARED_INSTALL_CMDS.windows },
        { id: "cargo", label: "Cargo（从源码编译）", cmd: SHARED_INSTALL_CMDS.cargo },
      ],
    },
    deepDives: {
      pill: "深度指南与架构",
      heading: "深入了解 RemGraph 内部机制",
      scrollLeftAria: "向左滚动指南列表",
      scrollRightAria: "向右滚动指南列表",
      items: [
        {
          type: "架构",
          title: "Layer-Lens：多工作树并行开发共享一份主索引",
          cta: "阅读指南",
          diagram: "layer-lens-overview",
          href: "/docs/guide/layer-lens",
        },
        {
          type: "工作流",
          title: "业务流程 Flows：让每次重构都处于可验证调用链内",
          cta: "阅读指南",
          diagram: "business-flows",
          href: "/docs/guide/flows",
        },
        {
          type: "术语表",
          title: "术语网关 Terms：用团队自己的话把命中率从 17% 提到 96%",
          cta: "阅读指南",
          diagram: "terms-hybrid",
          href: "/docs/guide/terms",
        },
        {
          type: "守护钩子",
          title: "Agent 守护钩子：让编码助手始终沿图谱工作，不再整文件倾倒上下文",
          cta: "阅读指南",
          diagram: "agent-hooks",
          href: "/docs/guide/hooks",
        },
        {
          type: "守护进程",
          title: "本机共享守护进程：70–525 MiB 内存面向多助手笔记本调优",
          cta: "阅读指南",
          diagram: "engine-daemon",
          href: "/docs/guide/keeping-current",
        },
        {
          type: "查看器 UI",
          title: "RemGraph 查看器：本机交互查看符号、流程与架构地图",
          cta: "了解界面",
          img: "/screens/viewer-map-dark.webp",
          href: "/docs/guide/viewer",
        },
        {
          type: "全景总览",
          title: "CLI 与 MCP 行为等价：人机共享同一份确定性图谱",
          cta: "阅读指南",
          diagram: "engine-overview",
          href: "/docs/guide/what-is-rem-graph",
        },
      ],
    },
    footer: {
      tagline: "面向开发者与编码助手的本机确定性代码图谱。零云端、零 LLM 调用。",
      copyright: "© 2026 RemGraph · MIT 协议 · ",
      privacyLink: "本机优先隐私说明",
      socials: [
        { label: "GitHub", href: REPO_URL, short: "GH" },
        { label: "发布版本", href: `${REPO_URL}/releases`, short: "REL" },
        { label: "问题反馈", href: `${REPO_URL}/issues`, short: "ISS" },
        { label: "文档", href: "/docs/", short: "DOC" },
      ],
      columns: [
        {
          heading: "产品",
          links: [
            { label: "RemGraph 引擎", href: "/engine" },
            { label: "Layer-Lens", href: "/layer-lens" },
            { label: "浏览器查看器", href: "/viewer" },
            { label: "CLI 与 MCP 工具", href: "/tools" },
            { label: "Agent 守护钩子", href: "/hooks" },
            { label: "Terms 网关与检索", href: "/search" },
            { label: "AI 智能平台", href: "/ai-platform" },
            { label: "团队与企业方案", href: "/enterprise" },
            { label: "下载与安装", href: "/download" },
          ],
        },
        {
          heading: "方案对比",
          links: [
            { label: "对比 grep / LSP", href: "/compare/grep-lsp" },
            { label: "对比纯向量 RAG", href: "/compare/vector-rag" },
            { label: "对比云端索引", href: "/compare/cloud-indexers" },
            { label: "对比 Sourcegraph / SCIP", href: "/compare/scip" },
          ],
        },
        {
          heading: "助手与 CLI",
          links: [
            { label: "接入编码助手", href: "/docs/guide/agents" },
            { label: "CLI 参考 (English)", href: "/docs/reference/cli" },
            { label: "MCP 参考 (English)", href: "/docs/reference/mcp" },
            { label: "支持语言 (English)", href: "/docs/reference/languages" },
            { label: "Godot 支持 (English)", href: "/docs/reference/godot" },
          ],
        },
        {
          heading: "架构",
          links: [
            { label: "文档目录", href: "/docs/" },
            { label: "系统架构 (English)", href: "/docs/dev/architecture" },
            { label: "数据模型 (English)", href: "/docs/dev/data-model" },
            { label: "基准测试 (English)", href: "/docs/dev/benchmark-results" },
            { label: "故障排查 (English)", href: "/docs/reference/troubleshooting" },
          ],
        },
        {
          heading: "资源",
          links: [
            { label: "工程博客", href: "/blog" },
            { label: "实践案例", href: "/customer-stories" },
            { label: "快速上手", href: "/docs/guide/quick-start" },
            { label: "常见问题", href: "/docs/reference/faq" },
            { label: "技术支持", href: "/support" },
            { label: "隐私说明", href: "/docs/privacy" },
            { label: "联系我们", href: "/contact-us" },
          ],
        },
        {
          heading: "项目",
          links: [
            { label: "GitHub 仓库", href: REPO_URL },
            { label: "Releases", href: `${REPO_URL}/releases` },
            { label: "Issues", href: `${REPO_URL}/issues` },
            { label: "MIT 许可证", href: `${REPO_URL}/blob/main/LICENSE-MIT` },
          ],
        },
      ],
    },
  },

  vi: {
    announcementLabel: "Mã nguồn mở · MIT:",
    announcementLink: "Layer-Lens tách nhánh đa worktree & Terms Gate xác định →",
    nav: {
      homeAria: "Trang chủ RemGraph",
      primaryAria: "Điều hướng chính",
      langAria: "Chuyển ngôn ngữ",
      themeLight: "Chuyển sang giao diện sáng",
      themeDark: "Chuyển sang giao diện tối",
      docs: "Tài liệu",
      github: "GitHub",
      install: "Cài đặt",
      menuToggleAria: "Mở hoặc đóng menu điều hướng",
      dropdowns: [
        {
          id: "product",
          label: "Sản phẩm",
          layout: "wide",
          sections: [
            {
              heading: "ENGINE CỐT LÕI",
              items: [
                {
                  title: "RemGraph Engine",
                  desc: "Đồ thị mã nguồn cục bộ Rust + tree-sitter + SQLite/FTS5",
                  href: "/engine",
                },
                {
                  title: "Layer-Lens",
                  desc: "Lớp delta 3.0 MiB tách nhánh cho nhiều Git worktree",
                  href: "/layer-lens",
                  badge: "LAYERS",
                },
                {
                  title: "Terms Gate & Tìm kiếm",
                  desc: "Tỉ lệ trúng 17% → 96% + BM25/FTS5 + 32 MB offline",
                  href: "/search",
                  badge: "96% HIT",
                },
                {
                  title: "Business Flows",
                  desc: "Khai báo luồng nghiệp vụ nhiều bước, ràng buộc & CI check",
                  href: "/docs/guide/flows",
                  badge: "FLOWS",
                },
              ],
            },
            {
              heading: "AGENT & GIAO DIỆN",
              items: [
                {
                  title: "CLI & Công cụ MCP",
                  desc: "12 tool MCP & CLI tương đương cho 15+ coding agent",
                  href: "/tools",
                  badge: "MCP",
                },
                {
                  title: "Agent Guard Hooks",
                  desc: "search-method-guard, large-read-guard & kỷ luật ponytail",
                  href: "/hooks",
                  badge: "HOOKS",
                },
                {
                  title: "RemGraph Viewer",
                  desc: "Trực quan hóa codebase trên 127.0.0.1 với 10 màn hình",
                  href: "/viewer",
                  badge: "UI",
                },
                {
                  title: "Tải xuống & Cài đặt",
                  desc: "Binary kiểm chứng SHA-256 cho macOS, Linux & Windows",
                  href: "/download",
                },
              ],
            },
          ],
          footer: {
            label: "SO SÁNH REMGRAPH VỚI",
            links: [
              { label: "Grep & LSP", href: "/compare/grep-lsp" },
              { label: "Vector RAG", href: "/compare/vector-rag" },
              { label: "Cloud Indexers", href: "/compare/cloud-indexers" },
              { label: "SCIP / LSIF", href: "/compare/scip" },
            ],
          },
        },
        {
          id: "workflows",
          label: "Ứng dụng",
          layout: "wide",
          sections: [
            {
              heading: "TÁC VỤ AI",
              items: [
                {
                  title: "Agentic AI (MCP)",
                  desc: "Công cụ MCP xác định cho 15+ agent & đa worktree",
                  href: "/agentic-ai",
                  badge: "MCP",
                },
                {
                  title: "Code GraphRAG xác định",
                  desc: "Terms Gate + embedding 32 MB + duyệt đồ thị 9 ms p50",
                  href: "/graphrag",
                },
                {
                  title: "Bộ nhớ dự án cục bộ",
                  desc: "Terms & Business Flows lưu trong Git, không rời máy",
                  href: "/ai-memory",
                  badge: "NEW",
                },
              ],
            },
            {
              heading: "PHÂN TÍCH MÃ NGUỒN",
              items: [
                {
                  title: "Truy vết Luồng thực thi",
                  desc: "Khai báo luồng nghiệp vụ, cạnh gọi & kiểm tra CI",
                  href: "/execution-flow-tracing",
                },
                {
                  title: "Khám phá Kiến trúc",
                  desc: "Bản đồ symbol trực quan & phụ thuộc liên module",
                  href: "/architecture-exploration",
                },
                {
                  title: "Rủi ro & Mã thừa",
                  desc: "Phạm vi ảnh hưởng, phụ thuộc vòng & kiểm tra Godot",
                  href: "/risk-and-dead-code",
                },
              ],
              moreLink: { label: "Xem tất cả →", href: "/use-cases" },
            },
          ],
          highlight: {
            title: "Đồ thị tri thức Codebase",
            desc: "38 ngôn ngữ tree-sitter, MVCC SQLite/FTS5 & kiểm toán tài nguyên Godot",
            href: "/knowledge-graph",
          },
          footer: {
            links: [{ label: "Case Study & Benchmark →", href: "/customer-stories" }],
          },
        },
        {
          id: "enterprise",
          label: "Enterprise",
          layout: "wide",
          sections: [
            {
              heading: "GIÁ TRỊ CỐT LÕI",
              items: [
                {
                  title: "Tổng quan Enterprise",
                  desc: "Flagship Layer-Lens, air-gapped & cổng kiểm tra CI flow",
                  href: "/enterprise",
                  badge: "TEAMS",
                },
                {
                  title: "Nền tảng AI",
                  desc: "Lớp code intelligence xác định cho 15+ coding agent",
                  href: "/ai-platform",
                },
              ],
            },
            {
              heading: "BẢO MẬT & HỖ TRỢ",
              items: [
                {
                  title: "Quyền riêng tư cục bộ",
                  desc: "Không telemetry, không đám mây, không gọi LLM",
                  href: "/docs/privacy",
                },
                {
                  title: "Hỗ trợ & Chẩn đoán",
                  desc: "Lệnh --debug-log cục bộ, issues & kênh bảo trì",
                  href: "/support",
                },
              ],
            },
          ],
          footer: {
            links: [
              { label: "Cài đặt RemGraph →", href: "/download" },
              { label: "Liên hệ →", href: "/contact-us" },
            ],
          },
        },
        {
          id: "resources",
          label: "Tài nguyên",
          layout: "compact",
          sections: [
            {
              items: [
                {
                  title: "Benchmark & Tối ưu Token",
                  desc: "Biểu đồ tương tác trên 2.49M LOC, độ trễ, RAM & rà soát đa file",
                  href: "/benchmarks",
                  badge: "NEW",
                },
                {
                  title: "Bắt đầu nhanh",
                  desc: "Lập index dự án đầu tiên và chạy explore trong 2 phút",
                  href: "/docs/guide/quick-start",
                },
                {
                  title: "Tham chiếu CLI & MCP (English)",
                  desc: "Danh mục lệnh con, cờ, hook & tool MCP đầy đủ",
                  href: "/docs/reference/cli",
                },
                {
                  title: "Benchmark & Kiểm chứng",
                  desc: "Số liệu tái lập trên Click 8.1.7 & monorepo 39k file",
                  href: "/customer-stories",
                },
                {
                  title: "Kiến trúc hệ thống (English)",
                  desc: "Bố cục lưu trữ, daemon & luồng truy vấn MVCC",
                  href: "/docs/dev/architecture",
                },
                {
                  title: "Blog kỹ thuật",
                  desc: "Ghi chú phát hành, kiến trúc & benchmark tái lập",
                  href: "/blog",
                },
                {
                  title: "Câu hỏi thường gặp",
                  desc: "Giải đáp về lập index, hook và tích hợp coding agent",
                  href: "/docs/reference/faq",
                },
              ],
            },
          ],
          footer: {
            links: [{ label: "Liên hệ nhóm bảo trì →", href: "/contact-us" }],
          },
        },
      ],
    },
    hero: {
      pill: "BENCHMARK HARBOR 0.28.0 · 2 MODEL · 6 ARM →",
      h1Lines: ["Động cơ đồ thị", "mã nguồn cho", "AI Agents"],
      subtitleBefore: "Hiểu codebase chính xác trong vài mili-giây, tiết kiệm tới ",
      subtitleHighlight:
        "61,2% token vs no-mcp (−52,6% trên Hydrogen High; −58,9% / −59,2% trên 2.49M LOC)",
      subtitleAfter:
        " trên từng nhánh git, bằng đúng từ vựng của đội ngũ. Layer-Lens tách nhánh đa worktree, Terms và Flows chạy 100% trên máy bạn, không gửi dữ liệu ra ngoài.",
      installCta: "Cài đặt RemGraph",
      docsCta: "Đọc tài liệu",
      marqueeLabel: "TÍCH HỢP 15+ CODING AGENTS & 38 TRÌNH PHÂN TÍCH NGÔN NGỮ",
    },
    trio: {
      heading: "Index một lần. Tách nhánh sạch. Kiểm chứng luồng.",
      sub: "Một binary Rust chạy trên máy. Ba lớp năng lực cho đội ngũ kỹ thuật thực chiến.",
      items: [
        {
          icon: "/rem-graph-logo.svg",
          eyebrow: "CHO LẬP TRÌNH VIÊN & AI AGENTS",
          eyebrowTone: "crimson",
          title: "RemGraph Engine",
          badge: null,
          description:
            "Một binary Rust gốc kết hợp trích xuất AST tree-sitter, SQLite/FTS5, duyệt đồ thị xác định và mô hình embedding 32 MB ngoại tuyến.",
          cta: "Khám phá Engine",
          ctaStyle: "outline",
          href: "/engine",
        },
        {
          icon: "/icons/layer-lens.svg",
          eyebrow: "CHO GIT WORKTREE SONG SONG",
          eyebrowTone: "plum",
          title: "Layer-Lens",
          badge: "LAYERS",
          description:
            "Một index SQLite dùng chung trên main kèm lớp delta tách nhánh chỉ 3.0 MiB mỗi worktree — không nhân bản dữ liệu khi chạy nhiều agent.",
          cta: "Khám phá Layer-Lens",
          ctaStyle: "outline",
          href: "/layer-lens",
        },
        {
          icon: "/icons/viewer-ui.svg",
          eyebrow: "CHO REVIEW KIẾN TRÚC & LUỒNG",
          eyebrowTone: "amber",
          title: "RemGraph Viewer",
          badge: "UI",
          description:
            "Trình xem trực quan trên trình duyệt cho chuỗi gọi Symbol, dải Business Flow, kiểm tra dead-code và Bản đồ kiến trúc.",
          cta: "Khám phá Viewer",
          ctaStyle: "orange",
          href: "/viewer",
        },
      ],
    },
    workloads: {
      pill: "ĐỘNG CƠ HIỂU MÃ NGUỒN",
      heading: "Một index cục bộ. Bốn luồng làm việc cốt lõi.",
      tablistLabel: "Các luồng làm việc cốt lõi của RemGraph",
      inputsLabel: "ĐẦU VÀO",
      worksWithLabel: "HOẠT ĐỘNG CÙNG",
      outputsLabel: "ĐẦU RA",
      scrollHint: "Vuốt ngang để xem toàn bộ sơ đồ →",
      worktreeA: "Worktree A (main)",
      worktreeB: "Worktree B (đã refactor)",
      outsideToggleLabel: "Xem dữ liệu rời khỏi máy của bạn",
      bannerTitle: "Đang làm việc đồng thời trên nhiều nhánh git?",
      bannerDesc:
        "Layer-Lens tách biệt caller và vùng ảnh hưởng cho từng worktree mà không cần lập lại index toàn kho mã.",
      bannerCta: "Khám phá Layer-Lens",
      metrics: [
        { value: "−61,2%", label: "ít token hơn no-mcp (Neon Medium; Hydrogen High −52,6%)" },
        { value: "100%", label: "Recall@10 & 0,00% post-edit drift cả 2 repo" },
        { value: "1,31 GB", label: "Peak RAM 2.49M LOC · 2,15s incremental sync" },
        { value: "1,556", label: "token MCP schema (6 tools, gọn nhất 5 MCP)" },
      ],
      items: {
        "terms-gate": {
          tabLabel: "Terms Gate",
          title: "Terms Gate",
          description:
            "Khi nhận câu hỏi bằng ngôn ngữ nghiệp vụ, coding agent thường đoán tên file và grep tràn lan. Terms Gate của RemGraph ánh xạ thẳng cụm từ dự án tới đúng symbol trước khi duyệt đồ thị — hoàn toàn xác định, không gọi LLM và dùng chung cho cả người lẫn agent.",
          cta: "Khám phá Terms Gate & Tìm kiếm",
          href: "/search",
          inputs: "Cụm từ nghiệp vụ tự nhiên · Từ điển dự án (.rem-graph/terms.json)",
          worksWith: "rem-graph explore · rem-graph terms · rem_graph_explore (MCP)",
          outputs: "Neo symbol chính xác · Mã nguồn nguyên văn kèm chuỗi caller/callee",
          diagramLabel:
            "Đường ống Terms Gate phân giải truy vấn tự nhiên qua khớp từ điển, xếp hạng FTS5 và neo symbol tới strip_ansi tại src/click/_compat.py:485",
        },
        "business-flows": {
          tabLabel: "Business Flows",
          badge: "NEW",
          title: "Business Flows",
          description:
            "Tài liệu kiến trúc lỗi thời ngay khi có người refactor chuỗi gọi hàm. Khai báo luồng nghiệp vụ nhiều bước ([entry] → [logic] → [storage]) một lần để RemGraph đối chiếu liên tục với đồ thị tree-sitter thực tế — phát hiện cạnh gọi bị lệch ngay trong CI.",
          cta: "Xem cách kiểm chứng Business Flows",
          href: "/ai-memory",
          inputs: "Các bước luồng khai báo (.rem-graph/flows/*.json) · Đồ thị gọi tree-sitter",
          worksWith: "rem-graph flows show · rem_graph_flow (MCP) · CI rem-graph check",
          outputs: "Bằng chứng gọi hàm quan sát (1 → 2) · Cảnh báo lệch luồng khi refactor",
          diagramLabel:
            "Kiểm chứng Business Flows so sánh Worktree A (unstyle gọi strip_ansi hợp lệ) với Worktree B (caller đổi sang plain_terminal_text:603)",
        },
        "layer-lens": {
          tabLabel: "Layer-Lens",
          title: "Layer-Lens",
          description:
            "Chạy nhiều git worktree song song hoặc nhiều nhánh AI agent không nên nhân bản hàng gigabyte index. Layer-Lens chia sẻ một đồ thị SQLite/FTS5 nền và xếp chồng lớp delta nhẹ cho từng nhánh — so sánh caller trực tiếp và vùng ảnh hưởng trong vài mili-giây.",
          cta: "Tìm hiểu về Layer-Lens",
          href: "/layer-lens",
          inputs: "Index nhánh gốc (main) · Delta riêng theo worktree · Symbol đích",
          worksWith: "rem-graph layers · rem-graph impact --depth 1 · Worktree AI song song",
          outputs: "Khác biệt caller & impact tách theo nhánh · Không nhân bản index",
          diagramLabel:
            "Kiến trúc Layer-Lens chia sẻ một cơ sở dữ liệu SQLite/FTS5 cho Worktree A và B với kết quả impact tách biệt",
        },
        "local-mcp": {
          tabLabel: "CLI & MCP cục bộ",
          title: "CLI & MCP cục bộ",
          description:
            "Một binary Rust chạy trên máy phân tích toàn bộ kho mã bằng tree-sitter thành đồ thị SQLite/FTS5 thống nhất. Lập trình viên truy vấn qua CLI còn trợ lý AI truy vấn cùng đồ thị qua MCP — 100% cục bộ, không tải mã lên đám mây, không cần API key.",
          cta: "Khám phá CLI & Công cụ MCP",
          href: "/tools",
          inputs: "Tệp mã nguồn cục bộ · Lệnh CLI · Lời gọi công cụ MCP (stdio / HTTP)",
          worksWith: "Claude Code · Codex · Cursor · OpenCode · GitHub Copilot · Zed",
          outputs: "Ngữ cảnh mã xác định · Truy vấn cục bộ 9 ms p50 · 100% riêng tư ngoại tuyến",
          diagramLabel:
            "Kiến trúc CLI và MCP cục bộ thể hiện ranh giới mạng không gửi dữ liệu ra ngoài máy",
        },
      },
    },
    workflows: {
      pill: "TRÍ TUỆ CODEBASE XÁC ĐỊNH",
      heading: "Một đồ thị cục bộ. Mọi quy trình kỹ thuật.",
      subLine1: "Chính chỉ mục SQLite/FTS5 xác định cấp ngữ cảnh cho AI agents",
      subLine2: "cũng vận hành phân tích impact từ terminal, kiểm tra luồng và bản đồ kiến trúc",
      browseDocs: "Xem tất cả trường hợp sử dụng →",
      readGuide: "Khám phá luồng →",
      items: [
        {
          num: "01",
          icon: "/icons/network.svg",
          title: "Code GraphRAG xác định",
          desc: "Kết hợp Terms Gate, embedding ngoại tuyến 32 MB (potion-code-16M-v2) và duyệt đồ thị gọi trong 1 round-trip ở 9 ms p50.",
          href: "/graphrag",
        },
        {
          num: "02",
          icon: "/icons/shield.svg",
          title: "Bộ nhớ dự án cục bộ (Terms)",
          desc: "Lưu cụm từ nghiệp vụ đa ngôn ngữ trong .rem-graph/terms.json để nâng tỉ lệ trúng explore từ 17% lên 96% — 100% trên máy.",
          href: "/ai-memory",
        },
        {
          num: "03",
          icon: "/icons/route.svg",
          title: "Truy vết luồng thực thi",
          desc: "Truy vết chuỗi gọi [entry] → [logic] → [storage] kèm độ tin cậy và tự động bắt cạnh lệch ngay trên CI.",
          href: "/execution-flow-tracing",
        },
        {
          num: "04",
          icon: "/icons/identity.svg",
          title: "Điều hướng MCP & đa worktree",
          desc: "Phục vụ 15+ coding agent qua công cụ MCP xác định trên các git worktree song song với chỉ 3.0 MiB mỗi lớp Layer-Lens.",
          href: "/agentic-ai",
        },
        {
          num: "05",
          icon: "/icons/graph.svg",
          title: "Đồ thị tri thức Codebase",
          desc: "Trích xuất symbols, calls, imports, inheritance và types trên 38 ngôn ngữ/template vào MVCC SQLite/FTS5.",
          href: "/knowledge-graph",
        },
        {
          num: "06",
          icon: "/icons/box.svg",
          title: "Dead code & rủi ro hồi quy",
          desc: "Bắt vòng lặp import, blast radius, symbol chết, tài nguyên Godot mồ côi và lọc đúng test CI chịu tác động.",
          href: "/risk-and-dead-code",
        },
      ],
      viewerTitle: "Muốn khám phá kho mã lớn trực quan?",
      viewerDesc:
        "RemGraph Viewer hiển thị trực tiếp chế độ xem Symbol, Business Flow và Bản đồ kiến trúc từ index trên máy.",
      viewerCta: "Khám phá Viewer",
      compareTitle: "Vẫn để coding agent grep mò mẫm trên repo lớn?",
      compareDesc:
        "Đừng đốt cửa sổ ngữ cảnh vào tìm kiếm văn bản mù quáng. Đối chiếu trực diện RemGraph với grep/ripgrep & LSP.",
      compareCta: "So sánh với grep & LSP →",
      compareLabel: "SO SÁNH CÁCH TIẾP CẬN CỦA REMGRAPH VỚI",
      compareLinks: [
        { label: "ripgrep / grep & LSP", href: "/compare/grep-lsp" },
        { label: "RAG chỉ dùng vector", href: "/compare/vector-rag" },
        { label: "Công cụ index đám mây", href: "/compare/cloud-indexers" },
        { label: "Sourcegraph / SCIP", href: "/compare/scip" },
      ],
    },
    benchmarks: {
      pill: "BENCHMARK THỰC TẾ ĐÃ KIỂM CHỨNG",
      heading: "Đo trên kho mã thật, tự tái lập ngay trên máy bạn",
      fullLinkLabel: "Xem toàn bộ benchmark & biểu đồ →",
      tablistLabel: "Điểm nổi bật benchmark",
      readWalkthrough: "Đọc hướng dẫn chi tiết →",
      items: [
        {
          id: "competitive-benchmarks",
          tab: "−61,2% Token",
          quoteBefore:
            "“Trên 12 bài toán Harbor 0.28.0 ở sculta (Rust) và enterprise-private (2.49M LOC TS), RemGraph đạt 12/12 trên cả 2 model và tiết kiệm ",
          quoteHighlight:
            "−61,2% token vs no-mcp trên Neon Medium (−59,2% trên 2.49M LOC) và −52,6% trên Hydrogen High (−58,9% trên 2.49M LOC) — công cụ MCP duy nhất vượt no-mcp ở cả 2 model.",
          quoteAfter: "”",
          author: "Benchmark Cạnh Tranh Harbor 0.28.0",
          org: "RemGraph vs GitNexus · CBM · CodeGraph · Serena · no-mcp",
          badgeText: "−61,2%",
          badgeSub: "VS NO-MCP",
          category: "TỐI ƯU TOKEN",
          cardTitle: "Benchmark: Hydrogen High & Neon Medium vs 4 Đối thủ MCP",
          href: "/benchmarks",
          ctaLabel: "Xem biểu đồ tương tác & 12 bài toán →",
        },
        {
          id: "layer-lens",
          tab: "Layer-Lens",
          quoteBefore:
            "“Một kho lưu trữ SQLite duy nhất trên main cấp dữ liệu cho worktree song song trong 8.1 s và ",
          quoteHighlight:
            "3.0 MiB cho mỗi lớp con tách biệt — nhỏ hơn 980 lần so với nhân bản toàn bộ index.",
          quoteAfter: "”",
          author: "Lưu trữ phân lớp MVCC",
          org: "RemGraph Benchmarks",
          badgeText: "980×",
          badgeSub: "NHỎ HƠN",
          category: "LƯU TRỮ ĐA WORKTREE",
          cardTitle: "Layer-Lens: Một index dùng chung cho mọi nhánh Git và coding agent song song",
          href: "/layer-lens",
        },
        {
          id: "terms-gate",
          tab: "Terms Gate",
          quoteBefore: "“Ánh xạ từ vựng nghiệp vụ một dòng nâng tỉ lệ trúng của rem-graph explore ",
          quoteHighlight:
            "từ 17% lên 96% trên các cụm từ đội ngũ khai báo — hoàn toàn không gọi LLM.",
          quoteAfter: "”",
          author: "Cổng thuật ngữ xác định",
          org: "Bộ kiểm thử độ chính xác Explore",
          badgeText: "96%",
          badgeSub: "TỈ LỆ TRÚNG",
          category: "TỪ ĐIỂN ĐỘI NGŨ",
          cardTitle: "Terms: Nối ngôn ngữ sản phẩm đa ngôn ngữ thẳng tới symbol mã nguồn",
          href: "/search",
        },
        {
          id: "click-walkthrough",
          tab: "Độ trễ 9 ms",
          quoteBefore:
            "“Kiểm chứng đầu-cuối trên Click 8.1.7: truy vấn callers và impact hoàn tất trong ",
          quoteHighlight:
            "9 ms p50 và tách rõ Worktree A (unstyle:591) khỏi Worktree B (plain_terminal_text:603).",
          quoteAfter: "”",
          author: "Bằng chứng CLI / MCP tái lập được",
          org: "Click 8.1.7 · 874ca2bc",
          badgeText: "9 ms",
          badgeSub: "ĐỘ TRỄ P50",
          category: "KIỂM CHỨNG TÁI LẬP",
          cardTitle: "Hướng dẫn thực tế: Terms, Business Flows và Layer-Lens trên Click 8.1.7",
          href: "/customer-stories",
        },
        {
          id: "agent-hooks",
          tab: "Guard Hooks",
          quoteBefore:
            "“Ba hook cấp dự án do rem-graph install cài sẵn điều hướng grep cấu trúc sang MCP, ",
          quoteHighlight:
            "giới hạn đọc file ở ngưỡng 250 dòng / 25.000 ký tự kèm mục lục Markdown và giữ kỷ luật diff tối giản trên 4 client.",
          quoteAfter: "”",
          author: "Agent Guard Hooks cấp dự án",
          org: "Claude Code · Antigravity · Codex · Cursor",
          badgeText: "3",
          badgeSub: "GUARD HOOKS",
          category: "AGENT GUARD HOOKS",
          cardTitle: "Guard Hooks: Giữ coding agent đi trên đồ thị — không đổ cả file vào ngữ cảnh",
          href: "/hooks",
        },
      ],
    },
    developers: {
      pill: "CHO LẬP TRÌNH VIÊN",
      heading: "Bắt đầu trong vài giây",
      desc: "Một binary Rust kiểm chứng SHA-256, giấy phép MIT, miễn phí mãi mãi. Đi kèm SQLite nhúng, 38 trình phân tích ngôn ngữ, tùy chọn embedding 32 MB ngoại tuyến và MCP gốc cho Claude Code, Cursor, Codex, OpenCode.",
      installGuideCta: "Hướng dẫn cài đặt",
      docsCta: "Đọc tài liệu →",
      copyPrefix: "Sao chép",
      copiedAnnouncement: "Đã sao chép lệnh vào bộ nhớ tạm",
      snippets: [
        { id: "unix", label: "Linux / macOS (kiểm SHA-256)", cmd: SHARED_INSTALL_CMDS.unix },
        { id: "windows", label: "Windows PowerShell 5.1+", cmd: SHARED_INSTALL_CMDS.windows },
        { id: "cargo", label: "Cargo (từ mã nguồn)", cmd: SHARED_INSTALL_CMDS.cargo },
      ],
    },
    deepDives: {
      pill: "CHUYÊN SÂU & KIẾN TRÚC",
      heading: "Khám phá bên trong RemGraph",
      scrollLeftAria: "Cuộn danh sách hướng dẫn sang trái",
      scrollRightAria: "Cuộn danh sách hướng dẫn sang phải",
      items: [
        {
          type: "KIẾN TRÚC",
          title: "Layer-Lens: Một index dùng chung cho nhiều Git worktree song song",
          cta: "Đọc hướng dẫn",
          diagram: "layer-lens-overview",
          href: "/docs/guide/layer-lens",
        },
        {
          type: "QUY TRÌNH",
          title: "Business Flows: Giữ mọi lần refactor trong chuỗi gọi đã kiểm chứng",
          cta: "Đọc hướng dẫn",
          diagram: "business-flows",
          href: "/docs/guide/flows",
        },
        {
          type: "TỪ ĐIỂN",
          title: "Terms Gate: Nâng tỉ lệ trúng explore từ 17% lên 96% bằng từ vựng dự án",
          cta: "Đọc hướng dẫn",
          diagram: "terms-hybrid",
          href: "/docs/guide/terms",
        },
        {
          type: "GUARD HOOKS",
          title:
            "Guard Hooks cho Agent: Giữ coding agent đi trên đồ thị — không đổ cả file vào ngữ cảnh",
          cta: "Đọc hướng dẫn",
          diagram: "agent-hooks",
          href: "/docs/guide/hooks",
        },
        {
          type: "DAEMON",
          title: "Daemon cục bộ dùng chung: 70–525 MiB RAM tối ưu cho máy đa agent",
          cta: "Đọc hướng dẫn",
          diagram: "engine-daemon",
          href: "/docs/guide/keeping-current",
        },
        {
          type: "VIEWER UI",
          title: "RemGraph Viewer: Xem Symbol, Flow & Bản đồ kiến trúc ngay trên máy",
          cta: "Khám phá UI",
          img: "/screens/viewer-map-dark.webp",
          href: "/docs/guide/viewer",
        },
        {
          type: "TỔNG QUAN",
          title: "Tương đương CLI & MCP: Một đồ thị xác định cho người và AI agent",
          cta: "Đọc hướng dẫn",
          diagram: "engine-overview",
          href: "/docs/guide/what-is-rem-graph",
        },
      ],
    },
    footer: {
      tagline:
        "Đồ thị mã nguồn cục bộ xác định cho lập trình viên và coding agent. Không đám mây, không gọi LLM.",
      copyright: "© 2026 RemGraph · Giấy phép MIT · ",
      privacyLink: "Quyền riêng tư cục bộ",
      socials: [
        { label: "GitHub", href: REPO_URL, short: "GH" },
        { label: "Phát hành", href: `${REPO_URL}/releases`, short: "REL" },
        { label: "Báo lỗi", href: `${REPO_URL}/issues`, short: "ISS" },
        { label: "Tài liệu", href: "/docs/", short: "DOC" },
      ],
      columns: [
        {
          heading: "Sản phẩm",
          links: [
            { label: "RemGraph Engine", href: "/engine" },
            { label: "Layer-Lens", href: "/layer-lens" },
            { label: "RemGraph Viewer", href: "/viewer" },
            { label: "CLI & Công cụ MCP", href: "/tools" },
            { label: "Agent Guard Hooks", href: "/hooks" },
            { label: "Terms Gate & Tìm kiếm", href: "/search" },
            { label: "Nền tảng AI", href: "/ai-platform" },
            { label: "Enterprise", href: "/enterprise" },
            { label: "Tải xuống & Cài đặt", href: "/download" },
          ],
        },
        {
          heading: "So sánh",
          links: [
            { label: "vs grep / LSP", href: "/compare/grep-lsp" },
            { label: "vs Vector-only RAG", href: "/compare/vector-rag" },
            { label: "vs Cloud Indexers", href: "/compare/cloud-indexers" },
            { label: "vs Sourcegraph / SCIP", href: "/compare/scip" },
          ],
        },
        {
          heading: "Agents & CLI",
          links: [
            { label: "Hướng dẫn Agents", href: "/docs/guide/agents" },
            { label: "Tham chiếu CLI (English)", href: "/docs/reference/cli" },
            { label: "Tham chiếu MCP (English)", href: "/docs/reference/mcp" },
            { label: "Ngôn ngữ (English)", href: "/docs/reference/languages" },
            { label: "Kiểm tra Godot (English)", href: "/docs/reference/godot" },
          ],
        },
        {
          heading: "Kiến trúc",
          links: [
            { label: "Mục lục tài liệu", href: "/docs/" },
            { label: "Kiến trúc hệ thống (English)", href: "/docs/dev/architecture" },
            { label: "Mô hình dữ liệu (English)", href: "/docs/dev/data-model" },
            { label: "Benchmark (English)", href: "/docs/dev/benchmark-results" },
            { label: "Xử lý sự cố (English)", href: "/docs/reference/troubleshooting" },
          ],
        },
        {
          heading: "Tài nguyên",
          links: [
            { label: "Blog kỹ thuật", href: "/blog" },
            { label: "Case Study", href: "/customer-stories" },
            { label: "Bắt đầu nhanh", href: "/docs/guide/quick-start" },
            { label: "Câu hỏi thường gặp", href: "/docs/reference/faq" },
            { label: "Hỗ trợ", href: "/support" },
            { label: "Quyền riêng tư", href: "/docs/privacy" },
            { label: "Liên hệ", href: "/contact-us" },
          ],
        },
        {
          heading: "Dự án",
          links: [
            { label: "Kho GitHub", href: REPO_URL },
            { label: "Releases", href: `${REPO_URL}/releases` },
            { label: "Issues", href: `${REPO_URL}/issues` },
            { label: "Giấy phép MIT", href: `${REPO_URL}/blob/main/LICENSE-MIT` },
          ],
        },
      ],
    },
  },
};
