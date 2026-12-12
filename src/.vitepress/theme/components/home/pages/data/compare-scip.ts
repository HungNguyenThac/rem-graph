import type { LocalizedComparePage } from "../compare-types";

const STEP_1_CMD =
  "curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh\nrem-graph init .";

const STEP_2_CMD = "rem-graph sync .\nrem-graph terms check -p .\nrem-graph flows check -p .";

const STEP_3_CMD =
  "rem-graph install --target=claude,cursor --yes\nREM_GRAPH_NO_DAEMON=1 rem-graph check -p .";

const ZERO_BUILD_SNIPPET =
  "# No scip-typescript, scip-go, or scip-rust build steps required\nrem-graph init .                  # 38 tree-sitter extractors in 1 binary\nrem-graph impact strip_ansi -p . --depth 3   # 9 ms p50 on live edits";

export const COMPARE_SCIP_DATA: LocalizedComparePage = {
  en: {
    slug: "compare/scip",
    hero: {
      eyebrow: "REMGRAPH VS SOURCEGRAPH / SCIP",
      title: "Zero-build live local graph — without CI .scip pipelines.",
      subtitle:
        "Sourcegraph and SCIP shine at org-wide cross-repo web search powered by compiler-grade CI index dumps. RemGraph is built for the inner dev & coding-agent loop: zero build steps across 38 extractors, dirty-worktree Layer-Lens deltas in 8.1 s / 3.0 MiB, Terms Gate (17% → 96%), and 9 ms p50 local MCP.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Jump to comparison matrix", href: "#comparison-matrix" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "compare-scip",
        alt: "Animated comparison flow contrasting Sourcegraph and CI-compiled SCIP batch snapshots against RemGraph zero-build tree-sitter extraction, dirty-edit sync, and Layer-Lens 8.1 s / 3.0 MiB deltas",
        caption:
          "CI compiler .scip snapshot pipelines vs zero-build live local RemGraph graph (8.1 s / 3.0 MiB · 9 ms p50).",
      },
    },
    stats: [
      { value: "38 Extractors", label: "Zero compiler setup · 1 Rust binary" },
      { value: "8.1 s / 3.0 MiB", label: "Live worktree Layer-Lens delta" },
      { value: "9 ms p50", label: "Local callers & impact query latency" },
      { value: "70–525 MiB", label: "Laptop daemon RAM · no server cluster" },
    ],
    matrix: {
      eyebrow: "HEAD-TO-HEAD TECHNICAL MATRIX",
      title: "RemGraph vs Sourcegraph / SCIP",
      description:
        "Comparing inner-loop local graph intelligence for developers and AI agents against CI-generated SCIP indexes and hosted code-search servers.",
      scrollHint: "Swipe horizontally to inspect the full comparison matrix →",
      criterionColLabel: "Criterion",
      remgraphColLabel: "RemGraph (Zero-Build Local)",
      alternativeColLabel: "Sourcegraph / SCIP",
      rows: [
        {
          criterion: "Multi-hop callers & impact",
          criterionHint: "Live local traversal vs committed compiler dumps",
          remgraph: {
            status: "yes",
            summary: "9 ms p50 over live AST graph + honest flags",
            detail:
              "Runs callers, callees, impact --depth N, and affected immediately on dirty edits across 38 extractors, separating resolved hops from dynamic dispatch.",
          },
          alternative: {
            status: "partial",
            summary: "Compiler-accurate on pushed CI snapshots",
            detail:
              "SCIP indexers deliver compiler-grade symbol resolution per supported language, but require running full language builds and uploading .scip snapshots.",
          },
        },
        {
          criterion: "Branch / Worktree isolation",
          criterionHint: "Multi-agent parallel git worktrees on localhost",
          remgraph: {
            status: "yes",
            summary: "Layer-Lens: 8.1 s / 3.0 MiB child delta",
            detail:
              "Shares one local main SQLite/FTS5 store across every git worktree with isolated MVCC branch deltas (980× smaller than cloning).",
          },
          alternative: {
            status: "no",
            summary: "Per-commit batch snapshots",
            detail:
              "SCIP artifacts are emitted per built commit in CI; keeping live local dirty worktrees isolated requires re-running compiler indexers locally.",
          },
        },
        {
          criterion: "Business vocabulary (Terms Gate)",
          criterionHint: "Mapping team language directly to code anchors",
          remgraph: {
            status: "yes",
            summary: "17% → 96% hit rate via .rem-graph/terms.json",
            detail:
              "Deterministic git-tracked glossary resolves product phrases straight to verified symbols before graph traversal — 0 LLM calls.",
          },
          alternative: {
            status: "no",
            summary: "Code symbol & regex search only",
            detail:
              "SCIP stores syntax/type occurrences and definitions, with no built-in project business-vocabulary gate.",
          },
        },
        {
          criterion: "Flow drift verification",
          criterionHint: "Tracking declared [entry] → [logic] → [storage] flows",
          remgraph: {
            status: "yes",
            summary: "Native flows show / check / touched",
            detail:
              "Declare business flows once: inspect observed call evidence via flows show, track impacted flows with touched, and gate missing or ambiguous steps in CI via flows check.",
          },
          alternative: {
            status: "no",
            summary: "No declared business-flow verifier",
            detail:
              "Provides cross-reference navigation in the web UI rather than declarative multi-step business-flow drift checks.",
          },
        },
        {
          criterion: "Offline / local-first privacy",
          criterionHint: "Air-gapped developer laptop & CI execution",
          remgraph: {
            status: "yes",
            summary: "100% local · single MIT binary · 0 server",
            detail:
              "Zero infrastructure to host, zero external telemetry, works offline with bundled SQLite/FTS5 and optional 32 MB static embeddings.",
          },
          alternative: {
            status: "partial",
            summary: "Self-hostable server stack or SaaS",
            detail:
              "Requires hosting Sourcegraph services (or cloud subscription) plus maintaining per-language SCIP indexer jobs in CI.",
          },
        },
        {
          criterion: "Token cost for coding agents",
          criterionHint: "Native deterministic MCP tools for 15+ agents",
          remgraph: {
            status: "yes",
            summary: "1-shot local CLI/MCP parity at 9 ms p50",
            detail:
              "Built specifically for Claude Code, Cursor, Codex, and OpenCode with compact verbatim symbol trails and blast-radius summaries.",
          },
          alternative: {
            status: "partial",
            summary: "Web/IDE search first, heavier agent wiring",
            detail:
              "Requires server connectivity and API tokens; results reflect the last indexed commit rather than the agent's live uncommitted edits.",
          },
        },
        {
          criterion: "Cold start & RAM footprint",
          criterionHint: "Setup complexity across polyglot monorepos",
          remgraph: {
            status: "yes",
            summary: "Zero-build · 70–525 MiB daemon RAM",
            detail:
              "One Rust binary covers 38 language/template extractors (including Godot .tscn/.tres/.gd) with zero language SDKs required.",
          },
          alternative: {
            status: "no",
            summary: "Per-language SCIP indexers + server ops",
            detail:
              "Each language needs its own SCIP tool (scip-typescript, scip-go, scip-java, etc.), matching compiler toolchain, and server storage.",
          },
        },
      ],
      footnote:
        "RemGraph AS-BUILT measurements: 38 extractors in one binary, 8.1 s / 3.0 MiB Layer-Lens worktree delta, 9 ms p50 callers/impact, 17% → 96% Terms Gate hit rate, 70–525 MiB daemon RAM.",
    },
    splits: [
      {
        eyebrow: "INNER LOOP VS ORG-WIDE SEARCH",
        title: "Zero-build inner-loop speed when your repo won't even compile yet.",
        description:
          "During active refactoring or multi-agent coding sessions, your working tree is mid-edit and often does not compile cleanly. Compiler-backed SCIP indexers stall until the build goes green. RemGraph's error-tolerant tree-sitter parser indexes partial edits in milliseconds so agents keep accurate callers and impact while code is in flight.",
        bullets: [
          "Pairs naturally with org-wide Sourcegraph: keep Sourcegraph for cross-org repo search, use RemGraph locally for live worktrees, Terms Gate, Business Flows, and MCP.",
          "Zero per-language build configuration — clone any polyglot repo and run rem-graph init . immediately.",
          "First-class support for template and engine ecosystems (Vue, Svelte, Godot scenes/resources) alongside 38 extractors.",
        ],
        pills: ["Error-Tolerant AST", "Zero Build Needed", "Live Dirty Sync", "Godot & Templates"],
        cta: { label: "Explore Knowledge Graph →", href: "/knowledge-graph" },
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "zero-build",
              title: "Index any polyglot repo without compiler setup",
              code: ZERO_BUILD_SNIPPET,
            },
          ],
          note: "Works even while files are mid-refactor before typechecks or builds succeed.",
        },
      },
    ],
    adoption: {
      eyebrow: "3-STEP ADOPTION",
      title: "Add live local graph intelligence in 3 minutes — no CI dump required",
      description:
        "Skip per-language SCIP toolchains and server clusters. Index locally, check Terms & Flows, and attach MCP.",
      theme: "dark",
      steps: [
        {
          num: "STEP 01",
          title: "Install single binary & run rem-graph init .",
          description:
            "Parse all 38 supported languages straight into SQLite/FTS5 with zero compiler or Docker setup.",
          codeTitle: "Install & index",
          code: STEP_1_CMD,
        },
        {
          num: "STEP 02",
          title: "Sync live edits & verify Terms / Flows",
          description:
            "Keep the local graph synced on dirty edits and validate project terms and declared business flows.",
          codeTitle: "Sync & verify",
          code: STEP_2_CMD,
        },
        {
          num: "STEP 03",
          title: "Wire MCP agents & offline CI checks",
          description:
            "Connect Claude Code, Cursor, Codex, or OpenCode locally and run cycle/flow checks in CI without a server.",
          codeTitle: "MCP & CI gate",
          code: STEP_3_CMD,
        },
      ],
    },
    related: {
      eyebrow: "OTHER COMPARISONS",
      title: "Compare RemGraph with other code-intelligence approaches",
      items: [
        {
          tag: "COMPARE",
          title: "RemGraph vs grep/ripgrep & LSP",
          desc: "Contrast multi-round text search and heavy multi-LSP cold starts against 9 ms p50 1-shot graph queries.",
          cta: "Read comparison →",
          href: "/compare/grep-lsp",
        },
        {
          tag: "COMPARE",
          title: "RemGraph vs Vector-only Code RAG",
          desc: "See why verified AST call edges + Terms Gate outperform chunk-and-embed cosine guesses.",
          cta: "Read comparison →",
          href: "/compare/vector-rag",
        },
        {
          tag: "COMPARE",
          title: "RemGraph vs Cloud Code Indexers",
          desc: "Compare remote multi-tenant upload and sync lag against 100% air-gapped local indexing and Layer-Lens.",
          cta: "Read comparison →",
          href: "/compare/cloud-indexers",
        },
      ],
    },
    faq: {
      eyebrow: "FAQ",
      title: "Questions about RemGraph vs Sourcegraph / SCIP",
      items: [
        {
          question: "When should I still use Sourcegraph / SCIP alongside RemGraph?",
          answer:
            "Sourcegraph and SCIP are great for browser-based search across hundreds of committed repositories in a large enterprise and compiler-exact cross-repo jump-to-definition. RemGraph focuses on the local inner loop: live uncommitted edits, parallel git worktrees (8.1 s / 3.0 MiB), Terms Gate, Business Flows, and fast local MCP for coding agents.",
        },
        {
          question: "How accurate is tree-sitter AST extraction compared to compiler-backed SCIP?",
          answer:
            "Tree-sitter trades full compiler type inference for zero-build speed across 38 languages and resilience on half-edited code. RemGraph keeps static resolution honest by separating resolved call edges from unresolved dynamic references instead of fabricating edges.",
        },
        {
          question:
            "Do I have to configure per-language indexers for a TypeScript + Rust + Python monorepo?",
          answer:
            "No. All 38 language and template extractors are compiled into the single RemGraph Rust binary, so one rem-graph init . command indexes the entire polyglot repository.",
        },
        {
          question: "Can RemGraph export the graph if we want offline analysis?",
          answer:
            "Yes. rem-graph export outputs the full code graph as NetworkX node-link JSON locally without needing any external server.",
        },
      ],
    },
    cta: {
      eyebrow: "ZERO-BUILD · LOCAL-FIRST",
      title: "Get 9 ms p50 local graph intelligence without maintaining CI .scip pipelines.",
      subtitle: "One MIT Rust binary, 38 extractors, 8.1 s / 3.0 MiB Layer-Lens worktrees.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Read Quick Start", href: "/docs/guide/quick-start" },
    },
  },

  zh: {
    slug: "compare/scip",
    hero: {
      eyebrow: "REMGRAPH 对比 SOURCEGRAPH / SCIP",
      title: "零编译实时本机图谱——无需维护 CI .scip 导出流水线。",
      subtitle:
        "Sourcegraph 与 SCIP 擅长基于 CI 编译器快照的跨组织网页搜索。RemGraph 面向本地高频开发与 AI 编码内循环：单二进制 38 种解析器零编译即用、8.1 s / 3.0 MiB 实时工作树 Layer-Lens、Terms Gate（17% → 96%）与 9 ms p50 本机 MCP。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "查看完整对比矩阵", href: "#comparison-matrix" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "compare-scip",
        alt: "动态对比流程图：上方为 Sourcegraph 与 CI 编译生成 .scip 批量快照，下方为 RemGraph 零编译 38 种 tree-sitter 提取器、脏改动实时同步与 8.1 s / 3.0 MiB Layer-Lens",
        caption:
          "CI 编译导出 .scip 快照体系对比零编译实时本机 RemGraph 图谱（8.1 s / 3.0 MiB · 9 ms p50）。",
      },
    },
    stats: [
      { value: "38 解析器", label: "零编译器配置 · 单 Rust 二进制" },
      { value: "8.1 s / 3.0 MiB", label: "实时工作树 Layer-Lens 增量层" },
      { value: "9 ms p50", label: "本机 callers 与 impact 查询延迟" },
      { value: "70–525 MiB", label: "开发机守护进程内存 · 无需集群" },
    ],
    matrix: {
      eyebrow: "核心能力逐项对比",
      title: "RemGraph 对比 Sourcegraph / SCIP",
      description:
        "对照面向本地开发与 AI 代理内循环的零编译本机图谱与面向已提交快照的 CI SCIP 索引体系。",
      scrollHint: "左右滑动查看完整对比矩阵 →",
      criterionColLabel: "对比维度",
      remgraphColLabel: "RemGraph（零编译本机）",
      alternativeColLabel: "Sourcegraph / SCIP",
      rows: [
        {
          criterion: "多跳 callers 与影响面分析",
          criterionHint: "本地实时脏改动遍历对比已提交编译快照",
          remgraph: {
            status: "yes",
            summary: "实时 AST 图谱 9 ms p50 + 显式动态标记",
            detail:
              "覆盖 38 种解析器，在未提交改动上即刻执行 callers、callees、impact --depth N 与 affected，静态边与动态派发清晰分离。",
          },
          alternative: {
            status: "partial",
            summary: "已推送 CI 快照具备编译器级精度",
            detail:
              "SCIP 索引在支持的语言上可提供编译器级符号解析，但必须完整跑通各语言构建并上传 .scip 快照。",
          },
        },
        {
          criterion: "分支与 Git Worktree 隔离",
          criterionHint: "本机并行多工作树与多 Agent 分支",
          remgraph: {
            status: "yes",
            summary: "Layer-Lens：8.1 s / 3.0 MiB 子增量层",
            detail:
              "主分支共享一份 SQLite/FTS5 基础索引，每个本地工作树叠加隔离 MVCC 增量层（小 980 倍）。",
          },
          alternative: {
            status: "no",
            summary: "按提交批次生成静态快照",
            detail:
              "SCIP 产物按 CI 提交构建产出；要在多个本地脏工作树间实时隔离，必须在本地反复运行各语言编译索引器。",
          },
        },
        {
          criterion: "业务术语表（Terms Gate）",
          criterionHint: "将业务语言直接锚定到代码符号",
          remgraph: {
            status: "yes",
            summary: ".rem-graph/terms.json 将命中率从 17% 提至 96%",
            detail:
              "纳入 Git 的确定性术语网关在图遍历前把业务短语直接映射到精确符号——0 次 LLM 调用。",
          },
          alternative: {
            status: "no",
            summary: "仅面向代码符号与正则搜索",
            detail: "SCIP 记录语法与类型出现位置，不包含团队业务术语映射网关。",
          },
        },
        {
          criterion: "业务流程漂移校验",
          criterionHint: "持续核验 [entry] → [logic] → [storage] 链路",
          remgraph: {
            status: "yes",
            summary: "原生支持 flows show / check / touched",
            detail:
              "声明一次多步业务流程：用 flows show 查看实测调用证据、touched 定位受影响流程，并在 CI 中用 flows check 拦截缺失或歧义步骤。",
          },
          alternative: {
            status: "no",
            summary: "无声明式业务流程漂移校验器",
            detail: "侧重网页端交叉引用跳转，不提供声明式多步业务流程架构门禁。",
          },
        },
        {
          criterion: "离线与本机优先隐私",
          criterionHint: "开发机离线与内网 CI 零依赖运行",
          remgraph: {
            status: "yes",
            summary: "100% 本机 · 单个 MIT 二进制 · 零服务端",
            detail:
              "无需部署服务器、零遥测，内置 SQLite/FTS5 与可选 32 MB 离线词向量模型，断网照常工作。",
          },
          alternative: {
            status: "partial",
            summary: "需托管服务端栈或订阅 SaaS",
            detail:
              "需要维护 Sourcegraph 服务端集群（或云端订阅），并在 CI 流水线中维护各语言 SCIP 任务。",
          },
        },
        {
          criterion: "编码助手 Token 消耗",
          criterionHint: "面向 15+ 编码助手的原生确定性 MCP",
          remgraph: {
            status: "yes",
            summary: "本机 CLI/MCP 同源 9 ms p50 一次命中",
            detail:
              "专为 Claude Code、Cursor、Codex、OpenCode 优化，返回紧凑原文符号与精准影响面。",
          },
          alternative: {
            status: "partial",
            summary: "偏网页/IDE 浏览，代理接入较重",
            detail:
              "需要连接远端服务与 API 令牌，且读到的通常是上次 CI 索引提交而非助手正在修改的本地文件。",
          },
        },
        {
          criterion: "冷启动与内存占用",
          criterionHint: "多语言大仓接入门槛",
          remgraph: {
            status: "yes",
            summary: "零编译 · 70–525 MiB 守护进程内存",
            detail:
              "单个 Rust 二进制覆盖 38 种语言与模板提取器（含 Godot .tscn/.tres/.gd），无需安装各语言 SDK。",
          },
          alternative: {
            status: "no",
            summary: "按语言维护 SCIP 索引器 + 服务端运维",
            detail:
              "每种语言都需单独配置对应 SCIP 工具（scip-typescript、scip-go、scip-java 等）、匹配编译器及服务端存储。",
          },
        },
      ],
      footnote:
        "RemGraph AS-BUILT 实测值：单二进制 38 解析器、8.1 s / 3.0 MiB Layer-Lens 工作树增量、9 ms p50 callers/impact、17% → 96% Terms 命中率、70–525 MiB 守护进程内存。",
    },
    splits: [
      {
        eyebrow: "本地内循环对比全组织检索",
        title: "即便代码改到一半尚未通过编译，本机图谱依然毫秒级可用。",
        description:
          "在高频重构或多 Agent 协作期间，本地工作区往往处于半修改、暂时无法编过的状态。依赖编译器的 SCIP 流水线必须等构建变绿才能刷新索引；而 RemGraph 基于容错 tree-sitter 解析器，在毫秒级同步半成品改动，让开发者与助手随时掌握准确调用方与影响面。",
        bullets: [
          "可与全组织 Sourcegraph 互补：跨数百仓库查代码继续用 Sourcegraph，单仓本地工作树、Terms、Flows 与 MCP 交给 RemGraph。",
          "零语言构建配置：拉下多语言仓直接执行 rem-graph init . 即可开始查询。",
          "原生覆盖 Vue、Svelte、Godot 场景资源等 38 种语言与模板提取器。",
        ],
        pills: ["容错 AST 解析", "零编译步骤", "脏改动实时同步", "Godot 与前端模板"],
        cta: { label: "了解代码库知识图谱 →", href: "/knowledge-graph" },
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "zero-build",
              title: "无需配置编译器即可索引任意多语言仓库",
              code: ZERO_BUILD_SNIPPET,
            },
          ],
          note: "在类型检查或整仓编译尚未通过的半重构状态下同样正常工作。",
        },
      },
    ],
    adoption: {
      eyebrow: "三步接入",
      title: "3 分钟获得实时本机代码图谱——无需搭建 CI .scip 流水线",
      description:
        "省去逐语言配置 SCIP 与维护集群的麻烦：本机一键索引、校验 Terms/Flows 并接入 MCP。",
      theme: "dark",
      steps: [
        {
          num: "步骤 01",
          title: "安装单二进制并执行 rem-graph init .",
          description: "零编译器、零 Docker，直接把 38 种语言提取进本机 SQLite/FTS5 图谱。",
          codeTitle: "安装与索引",
          code: STEP_1_CMD,
        },
        {
          num: "步骤 02",
          title: "同步本地改动并校验 Terms / Flows",
          description: "随时在未提交工作区执行增量同步，并校验项目术语与声明的业务流程。",
          codeTitle: "同步与校验",
          code: STEP_2_CMD,
        },
        {
          num: "步骤 03",
          title: "接入 MCP 助手与无服务端 CI 门禁",
          description:
            "本机接入 Claude Code、Cursor、Codex、OpenCode，并在 CI 中离线执行循环依赖与流程校验。",
          codeTitle: "MCP 与 CI 门禁",
          code: STEP_3_CMD,
        },
      ],
    },
    related: {
      eyebrow: "其他方案对比",
      title: "继续对比 RemGraph 与其他代码检索工具",
      items: [
        {
          tag: "方案对比",
          title: "RemGraph 对比 grep/ripgrep 与 LSP",
          desc: "对比多轮文本搜索、多语言 LSP 冷启动与 RemGraph 9 ms p50 单次确定性图查询。",
          cta: "查看对比 →",
          href: "/compare/grep-lsp",
        },
        {
          tag: "方案对比",
          title: "RemGraph 对比纯向量 Code RAG",
          desc: "看确定性 AST 调用边 + Terms Gate 为何全面胜过按块余弦近似检索。",
          cta: "查看对比 →",
          href: "/compare/vector-rag",
        },
        {
          tag: "方案对比",
          title: "RemGraph 对比云端代码索引",
          desc: "对比源码上传、多租户同步延迟与 100% 离线本机图谱及 Layer-Lens 分支隔离。",
          cta: "查看对比 →",
          href: "/compare/cloud-indexers",
        },
      ],
    },
    faq: {
      eyebrow: "常见问题",
      title: "关于 RemGraph 与 Sourcegraph / SCIP 的疑问",
      items: [
        {
          question: "什么场景下适合把 Sourcegraph / SCIP 与 RemGraph 配合使用？",
          answer:
            "跨数百个已提交仓库的组织级网页检索与编译器精确跨仓跳转适合用 Sourcegraph / SCIP；而单仓本地开发内循环——未提交改动、并行 Git worktree（8.1 s / 3.0 MiB）、Terms Gate、Business Flows 与低延迟本机 MCP——交给 RemGraph 效率最高。",
        },
        {
          question: "tree-sitter AST 提取与编译器级 SCIP 相比精度如何？",
          answer:
            "tree-sitter 以零编译速度和容错能力覆盖 38 种语言，即使代码尚未编译通过也可即时索引；同时 RemGraph 将已解析静态调用边与未解析动态引用分开存储，保证静态结果诚实透明。",
        },
        {
          question: "TypeScript + Rust + Python 混合大仓需要逐语言配置索引器吗？",
          answer:
            "不需要。全部 38 种语言与模板提取器已内置在单个 RemGraph Rust 二进制中，一条 rem-graph init . 即可完成全仓建图。",
        },
        {
          question: "RemGraph 支持导出图谱用于离线分析吗？",
          answer:
            "支持。执行 rem-graph export 即可在本机导出标准 NetworkX node-link JSON 图谱，无需任何外部服务器。",
        },
      ],
    },
    cta: {
      eyebrow: "零编译 · 本机优先",
      title: "无需维护 CI .scip 流水线，即刻拥有 9 ms p50 本机代码图谱。",
      subtitle: "单个 MIT Rust 二进制、38 种解析器、8.1 s / 3.0 MiB Layer-Lens 工作树隔离。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "阅读快速上手", href: "/docs/guide/quick-start" },
    },
  },

  vi: {
    slug: "compare/scip",
    hero: {
      eyebrow: "REMGRAPH SO VỚI SOURCEGRAPH / SCIP",
      title: "Đồ thị cục bộ sống động không cần build — bỏ qua đường ống .scip trên CI.",
      subtitle:
        "Sourcegraph và SCIP mạnh ở tìm kiếm web xuyên hàng trăm repo dựa trên bản dump từ trình biên dịch trong CI. RemGraph được thiết kế cho vòng lặp lập trình & coding agent tại máy: không cần build trên 38 trình trích xuất, delta Layer-Lens 8.1 s / 3.0 MiB trên worktree đang sửa dở, Terms Gate (17% → 96%) và MCP cục bộ 9 ms p50.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Xem bảng so sánh chi tiết", href: "#comparison-matrix" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "compare-scip",
        alt: "Sơ đồ động đối chiếu Sourcegraph và quy trình biên dịch .scip theo lô trên CI với RemGraph tree-sitter không cần build, đồng bộ chỉnh sửa trực tiếp và delta Layer-Lens 8.1 s / 3.0 MiB",
        caption:
          "Đường ống dump .scip theo lô trên CI so với đồ thị cục bộ không cần build của RemGraph (8.1 s / 3.0 MiB · 9 ms p50).",
      },
    },
    stats: [
      { value: "38 Trình trích xuất", label: "Không cần compiler · 1 binary Rust" },
      { value: "8.1 s / 3.0 MiB", label: "Lớp delta Layer-Lens cho worktree trực tiếp" },
      { value: "9 ms p50", label: "Độ trễ callers & impact cục bộ" },
      { value: "70–525 MiB", label: "RAM daemon laptop · không cần cụm server" },
    ],
    matrix: {
      eyebrow: "MA TRẬN ĐỐI CHIẾU KỸ THUẬT",
      title: "RemGraph vs Sourcegraph / SCIP",
      description:
        "So sánh đồ thị mã cục bộ phục vụ vòng lặp lập trình và AI agent với chỉ mục SCIP sinh bởi CI cùng máy chủ tìm kiếm mã.",
      scrollHint: "Vuốt ngang để xem đầy đủ bảng so sánh →",
      criterionColLabel: "Tiêu chí",
      remgraphColLabel: "RemGraph (Cục bộ không build)",
      alternativeColLabel: "Sourcegraph / SCIP",
      rows: [
        {
          criterion: "Callers & impact nhiều bước",
          criterionHint: "Duyệt trực tiếp mã đang sửa so với snapshot đã commit",
          remgraph: {
            status: "yes",
            summary: "9 ms p50 trên AST trực tiếp + cờ động minh bạch",
            detail:
              "Chạy callers, callees, impact --depth N và affected ngay trên chỉnh sửa chưa commit ở 38 trình trích xuất, tách bạch cạnh tĩnh và gọi động.",
          },
          alternative: {
            status: "partial",
            summary: "Chính xác mức compiler trên snapshot đã push",
            detail:
              "Trình index SCIP đạt độ phân giải symbol mức trình biên dịch nhưng đòi hỏi build đầy đủ từng ngôn ngữ và tải tệp .scip lên máy chủ.",
          },
        },
        {
          criterion: "Tách nhánh / Git Worktree",
          criterionHint: "Nhiều git worktree song song cho agent trên máy",
          remgraph: {
            status: "yes",
            summary: "Layer-Lens: lớp con 8.1 s / 3.0 MiB",
            detail:
              "Dùng chung một kho SQLite/FTS5 trên main cho mọi git worktree với lớp delta MVCC tách nhánh (nhỏ hơn 980× so với nhân bản).",
          },
          alternative: {
            status: "no",
            summary: "Bản chụp theo lô từng commit",
            detail:
              "Tệp SCIP được xuất theo từng commit biên dịch trên CI; muốn tách worktree đang sửa dở buộc phải chạy lại trình biên dịch cục bộ.",
          },
        },
        {
          criterion: "Từ vựng nghiệp vụ (Terms Gate)",
          criterionHint: "Ánh xạ trực tiếp ngôn ngữ đội ngũ tới symbol neo",
          remgraph: {
            status: "yes",
            summary: "17% → 96% tỉ lệ trúng qua .rem-graph/terms.json",
            detail:
              "Từ điển lưu trong Git giải quyết cụm từ sản phẩm thẳng tới symbol xác thực trước khi duyệt đồ thị — 0 LLM.",
          },
          alternative: {
            status: "no",
            summary: "Chỉ tìm kiếm symbol mã & regex",
            detail:
              "SCIP lưu định nghĩa và vị trí xuất hiện cú pháp/kiểu, không có cổng từ vựng nghiệp vụ dự án.",
          },
        },
        {
          criterion: "Kiểm chứng lệch luồng (Flow drift)",
          criterionHint: "Theo dõi chuỗi [entry] → [logic] → [storage] đã khai báo",
          remgraph: {
            status: "yes",
            summary: "Hỗ trợ gốc flows show / check / touched",
            detail:
              "Khai báo luồng nghiệp vụ một lần: xem bằng chứng gọi thực tế bằng flows show, tìm luồng bị ảnh hưởng với touched và chặn bước thiếu/nhập nhằng trong CI qua flows check.",
          },
          alternative: {
            status: "no",
            summary: "Không có trình kiểm chứng luồng nghiệp vụ",
            detail:
              "Tập trung điều hướng tham chiếu chéo trên giao diện web thay vì kiểm tra lệch luồng nghiệp vụ nhiều bước.",
          },
        },
        {
          criterion: "Quyền riêng tư cục bộ / ngoại tuyến",
          criterionHint: "Chạy trên máy lập trình viên & CI air-gapped",
          remgraph: {
            status: "yes",
            summary: "100% cục bộ · 1 binary MIT · 0 máy chủ",
            detail:
              "Không hạ tầng phải vận hành, không telemetry, chạy ngoại tuyến với SQLite/FTS5 nhúng và embedding tĩnh 32 MB tùy chọn.",
          },
          alternative: {
            status: "partial",
            summary: "Cần tự host cụm server hoặc thuê SaaS",
            detail:
              "Phải vận hành hệ thống máy chủ Sourcegraph (hoặc mua gói cloud) cùng các job tạo chỉ mục SCIP theo từng ngôn ngữ trên CI.",
          },
        },
        {
          criterion: "Chi phí token cho coding agents",
          criterionHint: "Công cụ MCP xác định gốc cho 15+ coding agent",
          remgraph: {
            status: "yes",
            summary: "Tương đương CLI/MCP 1-shot cục bộ 9 ms p50",
            detail:
              "Thiết kế riêng cho Claude Code, Cursor, Codex và OpenCode với chuỗi symbol nguyên văn gọn và tóm tắt vùng ảnh hưởng.",
          },
          alternative: {
            status: "partial",
            summary: "Ưu tiên tìm kiếm web/IDE, kết nối agent nặng hơn",
            detail:
              "Cần kết nối máy chủ và API token; kết quả thường phản ánh commit đã index gần nhất thay vì file agent đang sửa.",
          },
        },
        {
          criterion: "Khởi động lạnh & mức RAM",
          criterionHint: "Độ phức tạp thiết lập trên monorepo đa ngôn ngữ",
          remgraph: {
            status: "yes",
            summary: "Không cần build · daemon 70–525 MiB RAM",
            detail:
              "Một binary Rust bao phủ 38 trình trích xuất ngôn ngữ/template (gồm cả Godot .tscn/.tres/.gd), không cần cài SDK riêng.",
          },
          alternative: {
            status: "no",
            summary: "Trình index SCIP riêng từng ngôn ngữ + vận hành server",
            detail:
              "Mỗi ngôn ngữ cần công cụ SCIP riêng (scip-typescript, scip-go, scip-java...), đúng phiên bản compiler và lưu trữ máy chủ.",
          },
        },
      ],
      footnote:
        "Số đo AS-BUILT của RemGraph: 38 trình trích xuất trong 1 binary, delta Layer-Lens 8.1 s / 3.0 MiB, callers/impact 9 ms p50, tỉ lệ trúng Terms Gate 17% → 96%, RAM daemon 70–525 MiB.",
    },
    splits: [
      {
        eyebrow: "VÒNG LẶP NỘI BỘ SO VỚI TÌM KIẾM TOÀN TỔ CHỨC",
        title: "Tốc độ tức thì ngay cả khi kho mã đang sửa dở chưa biên dịch được.",
        description:
          "Trong phiên refactor hoặc chạy nhiều coding agent, working tree thường đang chỉnh sửa nửa chừng và chưa thể biên dịch sạch. Các trình index SCIP phụ thuộc compiler sẽ bị tắc cho tới khi build xanh. Bộ phân tích tree-sitter chịu lỗi của RemGraph lập index cả mã đang sửa trong vài mili-giây để agent luôn nắm rõ callers và vùng ảnh hưởng.",
        bullets: [
          "Kết hợp tự nhiên với Sourcegraph toàn công ty: giữ Sourcegraph để tìm xuyên hàng trăm repo, dùng RemGraph cục bộ cho worktree sống động, Terms Gate, Flows và MCP.",
          "Không cấu hình build theo ngôn ngữ — clone bất kỳ repo đa ngôn ngữ nào và chạy ngay rem-graph init .",
          "Hỗ trợ hạng nhất hệ sinh thái template và game engine (Vue, Svelte, scene/tài nguyên Godot) cùng 38 trình trích xuất.",
        ],
        pills: [
          "AST chịu lỗi cú pháp",
          "Không cần build",
          "Đồng bộ mã đang sửa",
          "Godot & Templates",
        ],
        cta: { label: "Khám phá Đồ thị tri thức →", href: "/knowledge-graph" },
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "zero-build",
              title: "Lập index repo đa ngôn ngữ không cần thiết lập compiler",
              code: ZERO_BUILD_SNIPPET,
            },
          ],
          note: "Vẫn hoạt động chính xác ngay khi file đang refactor dở trước khi typecheck hay build hoàn tất.",
        },
      },
    ],
    adoption: {
      eyebrow: "ÁP DỤNG TRONG 3 BƯỚC",
      title: "Thêm đồ thị mã cục bộ trong 3 phút — không cần đường ống CI .scip",
      description:
        "Bỏ qua toolchain SCIP từng ngôn ngữ và cụm máy chủ. Lập index tại chỗ, kiểm tra Terms/Flows và gắn MCP.",
      theme: "dark",
      steps: [
        {
          num: "BƯỚC 01",
          title: "Cài một binary & chạy rem-graph init .",
          description:
            "Phân tích toàn bộ 38 ngôn ngữ vào SQLite/FTS5 không cần cài compiler hay Docker.",
          codeTitle: "Cài đặt & lập index",
          code: STEP_1_CMD,
        },
        {
          num: "BƯỚC 02",
          title: "Đồng bộ chỉnh sửa & kiểm tra Terms / Flows",
          description:
            "Giữ đồ thị khớp với thay đổi chưa commit và xác thực từ điển dự án cùng các luồng nghiệp vụ.",
          codeTitle: "Đồng bộ & xác thực",
          code: STEP_2_CMD,
        },
        {
          num: "BƯỚC 03",
          title: "Nối agent MCP & chạy cổng kiểm tra CI ngoại tuyến",
          description:
            "Kết nối Claude Code, Cursor, Codex, OpenCode tại máy và chạy kiểm tra vòng lặp/luồng trên CI không cần server.",
          codeTitle: "MCP & cổng CI",
          code: STEP_3_CMD,
        },
      ],
    },
    related: {
      eyebrow: "SO SÁNH KHÁC",
      title: "Đối chiếu RemGraph với các hướng tiếp cận khác",
      items: [
        {
          tag: "SO SÁNH",
          title: "RemGraph vs grep/ripgrep & LSP",
          desc: "So sánh vòng lặp grep và khởi động LSP nặng nề với truy vấn đồ thị 1-shot 9 ms p50.",
          cta: "Đọc so sánh →",
          href: "/compare/grep-lsp",
        },
        {
          tag: "SO SÁNH",
          title: "RemGraph vs Vector-only Code RAG",
          desc: "Xem vì sao cạnh gọi AST xác thực + Terms Gate vượt trội hơn dự đoán cosine cắt khúc.",
          cta: "Đọc so sánh →",
          href: "/compare/vector-rag",
        },
        {
          tag: "SO SÁNH",
          title: "RemGraph vs Cloud Code Indexers",
          desc: "So sánh tải mã lên đám mây và độ trễ đồng bộ với index air-gapped 100% cục bộ + Layer-Lens.",
          cta: "Đọc so sánh →",
          href: "/compare/cloud-indexers",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP",
      title: "Thắc mắc về RemGraph so với Sourcegraph / SCIP",
      items: [
        {
          question: "Khi nào vẫn nên dùng Sourcegraph / SCIP song song với RemGraph?",
          answer:
            "Sourcegraph và SCIP rất phù hợp cho tìm kiếm trên trình duyệt xuyên hàng trăm kho mã đã commit và nhảy định nghĩa mức compiler giữa nhiều repo. RemGraph tập trung vào vòng lặp lập trình cục bộ: sửa đổi chưa commit, git worktree song song (8.1 s / 3.0 MiB), Terms Gate, Business Flows và MCP tốc độ cao cho coding agent.",
        },
        {
          question: "Độ chính xác trích xuất AST tree-sitter so với SCIP dùng compiler thế nào?",
          answer:
            "Tree-sitter đánh đổi suy luận kiểu đầy đủ của trình biên dịch lấy tốc độ không cần build trên 38 ngôn ngữ và khả năng phân tích mã đang sửa dở. RemGraph giữ độ phân giải tĩnh trung thực bằng cách tách cạnh gọi đã phân giải khỏi tham chiếu động chưa xác định thay vì bịa cạnh.",
        },
        {
          question:
            "Monorepo gồm TypeScript + Rust + Python có phải cấu hình trình index cho từng ngôn ngữ không?",
          answer:
            "Không. Toàn bộ 38 trình trích xuất ngôn ngữ và template đã được biên dịch sẵn trong một binary Rust RemGraph duy nhất, chỉ cần một lệnh rem-graph init .",
        },
        {
          question: "RemGraph có xuất được đồ thị để phân tích ngoại tuyến không?",
          answer:
            "Có. Lệnh rem-graph export xuất toàn bộ đồ thị mã nguồn dưới định dạng NetworkX node-link JSON ngay trên máy mà không cần máy chủ ngoài.",
        },
      ],
    },
    cta: {
      eyebrow: "KHÔNG CẦN BUILD · CỤC BỘ TRƯỚC TIÊN",
      title: "Sở hữu đồ thị mã cục bộ 9 ms p50 mà không phải duy trì đường ống CI .scip.",
      subtitle:
        "Một binary Rust MIT, 38 trình trích xuất, Layer-Lens 8.1 s / 3.0 MiB cho mỗi worktree.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Đọc Bắt đầu nhanh", href: "/docs/guide/quick-start" },
    },
  },
};
