import type { LocalizedUseCasePage } from "../usecase-types";

const GRAPHRAG_CLI_SAMPLE = `# 1 round-trip deterministic Code GraphRAG (Terms Gate + FTS5 + 32 MB static vec + call graph)
rem-graph explore "how does terminal output strip ansi codes" -p .

# Standalone hybrid semantic locator (compact JSON locations + snippets)
rem-graph semantic "where are ANSI codes stripped" -p . --top-k 5

# Inspect exact 1-hop & multi-hop blast radius from the resolved anchor
rem-graph impact strip_ansi -p . --depth 3`;

const GRAPHRAG_MCP_SAMPLE = `{
  "tool": "rem_graph_explore",
  "arguments": {
    "query": "how does checkout compute tax and discounts",
    "maxFiles": 8
  }
}`;

export const GRAPHRAG_DATA: LocalizedUseCasePage = {
  en: {
    slug: "graphrag",
    hero: {
      eyebrow: "DETERMINISTIC CODE GRAPHRAG",
      title: "One round-trip. Your entire code GraphRAG pipeline.",
      subtitle:
        "Replace blind multi-turn grepping and disconnected vector chunks with Terms Gate, optional 32 MB offline embeddings (potion-code-16M-v2), and deterministic tree-sitter call-graph traversal — 9 ms p50, zero LLM calls, 100% on-device.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Read Benchmark Comparison", href: "/docs/dev/benchmark-comparison" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "graphrag-pipeline",
        alt: "Deterministic Code GraphRAG pipeline combining Terms Gate, SQLite FTS5, 32 MB potion-code-16M-v2 embeddings, and call-graph expansion in one round-trip",
        caption:
          "Terms Gate + hybrid recall locate exact entry anchors; deterministic call-graph expansion returns verbatim source and callers in 9 ms p50.",
      },
    },
    stats: [
      { value: "9 ms p50", label: "Deterministic callers & impact traversal" },
      { value: "17% → 96%", label: "explore hit rate on declared phrases" },
      { value: "32 MB", label: "Offline CPU model (potion-code-16M-v2)" },
      { value: "0 LLM calls", label: "Zero API keys · zero cloud upload" },
    ],
    comparison: {
      eyebrow: "WHY CODE GRAPHRAG",
      title: "Grep & vector-only RAG vs. RemGraph Code GraphRAG",
      description:
        "Codebases are directed call and dependency graphs, not flat prose documents. Treating source files as unlinked text chunks misses callers, wastes context tokens, and breaks on business terminology.",
      theme: "dark",
      left: {
        badge: "GREP / VECTOR-ONLY RAG",
        title: "Fragmented chunks & multi-turn guessing",
        tone: "muted",
        points: [
          "Coding agents burn 6–12 round-trips grepping noisy tokens and guessing filenames.",
          "Vector-only top-K returns isolated snippets without callers, callees, or type hierarchy.",
          "Domain phrases in tickets fail to match opaque internal symbol names (17.3% hit rate).",
          "Requires external embedding APIs, vector servers, or LLM-generated summaries that drift.",
        ],
      },
      right: {
        badge: "REMGRAPH CODE GRAPHRAG",
        title: "Deterministic graph context in 1 round-trip",
        tone: "accent",
        points: [
          "Terms Gate resolves multilingual team vocabulary directly to verified symbols (96.4% hit rate).",
          "Optional 32 MB CPU-only potion-code-16M-v2 pairs with SQLite BM25/FTS5 for entry-anchor recall.",
          "Deterministic call-graph expansion follows exact tree-sitter edges and reads live disk source.",
          "Runs inside one native Rust binary in 9 ms p50 — zero LLM calls, zero external egress.",
        ],
      },
    },
    splits: [
      {
        eyebrow: "STAGE 1 · ENTRY ANCHOR RECALL",
        title: "Terms Gate + FTS5 + 32 MB static embeddings — zero API keys",
        description:
          "RemGraph never asks an LLM to summarize your repository or guess entry files. It combines declared mappings in .rem-graph/terms.json with SQLite BM25/FTS5 lexical scoring and the optional 32 MB MIT-licensed potion-code-16M-v2 static embedding table.",
        bullets: [
          "Lifts explore hit rate on declared domain phrases from 17.3% to 96.4% and puts the declared definition in the semantic top 5 for 85.1% of them (1.2% without the term).",
          "Held-out non-matching queries stay completely untouched (23.7% vs 23.7%) — zero distortion.",
          "Degrades cleanly with REM_GRAPH_NO_MODEL=1 or REM_GRAPH_SEMANTIC=0 to pure Terms Gate + BM25/FTS5 + call graph.",
        ],
        cta: { label: "Explore Terms Gate & Search →", href: "/search" },
        theme: "light",
        visual: {
          kind: "flow",
          diagram: "terms-hybrid",
          alt: "Terms Gate and hybrid search pipeline resolving natural language query to exact symbol anchors and 3-hop blast radius",
          caption:
            "Hybrid recall only locates entry anchors; every downstream edge comes from deterministic tree-sitter extraction.",
        },
      },
      {
        eyebrow: "STAGE 2 · SINGLE ROUND-TRIP TRAVERSAL",
        title: "Expand callers, callees, and live disk source in one call",
        description:
          "Once entry anchors are ranked, rem-graph explore (and rem_graph_explore over MCP) traverses the local SQLite/FTS5 call graph, respects your token budget, and re-reads current source lines straight from disk so line numbers never go stale.",
        bullets: [
          "One CLI command or MCP tool call replaces repeated grep, file-open, and definition-jump loops.",
          "Verbatim disk re-reads guarantee agents never see stale cached chunks after local edits.",
          "Byte-stable extraction means identical repository state always yields identical GraphRAG context.",
        ],
        cta: { label: "Inspect CLI & MCP Tools →", href: "/tools" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            { id: "graphrag-cli", title: "CLI deterministic GraphRAG", code: GRAPHRAG_CLI_SAMPLE },
            { id: "graphrag-mcp", title: "MCP single-call payload", code: GRAPHRAG_MCP_SAMPLE },
          ],
          note: "Every MCP tool shares the exact same query engine and SQLite/FTS5 store as the terminal CLI.",
        },
      },
      {
        eyebrow: "STAGE 3 · MEASURED ACCURACY",
        title: "Reproducible monorepo benchmarks — not synthetic demos",
        description:
          "Measured on a 39,451-file reference monorepo across 84 declared phrases (168 queries) and 60 real commit tasks. Every benchmark script is published in the repository so your team can verify locally. The semantic row is a later run on 13,528 indexed files; expected answers are the declared names, so it shows the mechanism, not accuracy on arbitrary questions.",
        bullets: [
          "9 ms p50 median latency for callers and impact queries on indexed workspaces.",
          "57.7% anchor name recall on 60 unseen commit tasks with zero LLM reranking.",
          "Zero GPU requirement and zero per-token cloud indexing costs.",
        ],
        cta: { label: "Read Full Benchmark Results →", href: "/docs/dev/benchmark-results" },
        theme: "dark",
        visual: {
          kind: "table",
          columns: ["Evaluation Suite", "With Terms Gate", "Without Terms Gate"],
          rows: [
            [
              { text: "Declared phrases: explore hit", strong: true },
              { text: "96.4% (0.964)", strong: true },
              { text: "17.3% (0.173)" },
            ],
            [
              { text: "Declared phrases: definition in semantic top-5", strong: true },
              { text: "85.1% (0.851)", strong: true },
              { text: "1.2% (0.012)" },
            ],
            [
              { text: "Held-out phrases: explore hit" },
              { text: "23.7% (0.237)" },
              { text: "23.7% (0.237)" },
            ],
            [
              { text: "60 commit tasks: anchor recall" },
              { text: "57.7% (0.577)" },
              { text: "57.7% (0.577)" },
            ],
          ],
          note: "Source: docs/benchmark-comparison.md. All queries executed 100% locally on CPU with zero LLM calls.",
        },
      },
    ],
    cards: {
      eyebrow: "GRAPHRAG BUILDING BLOCKS",
      title: "Everything inside one native Rust binary",
      description:
        "No vector database cluster, no background LLM indexer, and no cloud sync daemon.",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "TERMS GATE",
          title: "Domain-aware routing",
          desc: "Map multilingual product phrases in .rem-graph/terms.json straight to exact symbols before graph expansion.",
        },
        {
          tag: "OFFLINE VECTORS",
          title: "32 MB CPU static model",
          desc: "SHA-256 verified potion-code-16M-v2 static embeddings boost natural-language recall completely offline.",
        },
        {
          tag: "CALL GRAPH",
          title: "Exact multi-hop traversal",
          desc: "Follow tree-sitter Calls, Imports, References, and Inheritance edges stored in bundled SQLite/FTS5.",
        },
      ],
    },
    related: {
      eyebrow: "EXPLORE MORE USE CASES",
      title: "Pair Code GraphRAG with project memory and MCP",
      allCta: "Browse all use cases →",
      allHref: "/use-cases",
      items: [
        {
          tag: "AI MEMORY",
          title: "Local Project Memory",
          desc: "Commit Terms and Business Flows straight into Git so every developer and agent shares verified repo knowledge.",
          cta: "Explore AI Memory →",
          href: "/ai-memory",
        },
        {
          tag: "AGENTIC AI",
          title: "Agentic Code Navigation",
          desc: "Wire 15+ coding agents to deterministic MCP tools and branch-isolated Layer-Lens worktrees.",
          cta: "Explore Agentic AI →",
          href: "/agentic-ai",
        },
        {
          tag: "ENGINE",
          title: "RemGraph Engine",
          desc: "Deep dive into the Rust single binary, 38 language extractors, and 70–525 MiB shared daemon.",
          cta: "Explore Engine →",
          href: "/engine",
        },
      ],
    },
    faq: {
      eyebrow: "CODE GRAPHRAG FAQ",
      title: "Common questions about RemGraph GraphRAG",
      items: [
        {
          question: "How is RemGraph Code GraphRAG different from LLM-extracted GraphRAG?",
          answer:
            "LLM-extracted GraphRAG burns tokens parsing prose into probabilistic entity graphs that go stale after every commit. RemGraph builds an exact AST and call graph deterministically with tree-sitter in Rust, uses zero LLM calls, and refreshes incrementally in seconds.",
        },
        {
          question: "Do I have to download the 32 MB potion-code-16M-v2 embedding model?",
          answer:
            "No. The embedding model is optional and only assists natural-language anchor recall in explore and semantic commands. Set REM_GRAPH_NO_MODEL=1 at install or REM_GRAPH_SEMANTIC=0 at runtime to run purely on Terms Gate, SQLite BM25/FTS5, and call-graph traversal.",
        },
        {
          question: "How does RemGraph prevent stale code snippets in agent context?",
          answer:
            "RemGraph stores graph structure and line anchors in SQLite/FTS5 while re-reading verbatim source slices directly from disk at query time, paired with a debounced shared file watcher.",
        },
      ],
    },
    cta: {
      eyebrow: "START IN SECONDS",
      title: "Give your coding agents deterministic Code GraphRAG",
      subtitle:
        "One MIT-licensed Rust binary, bundled SQLite/FTS5, and 32 MB offline embeddings — ready in under two minutes.",
      primaryCta: { label: "Install RemGraph →", href: "/download" },
      secondaryCta: { label: "Read Quick Start", href: "/docs/guide/quick-start" },
    },
  },

  zh: {
    slug: "graphrag",
    hero: {
      eyebrow: "确定性代码 GRAPHRAG",
      title: "一次往返，跑完完整代码 GraphRAG 流水线。",
      subtitle:
        "用 Terms Gate、可选 32 MB 离线静态词向量（potion-code-16M-v2）与确定性 tree-sitter 调用图遍历替代多轮盲目 grep 和碎片化纯向量检索——9 ms p50、零 LLM 调用、100% 本机运行。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "查看实测基准 (English)", href: "/docs/dev/benchmark-comparison" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "graphrag-pipeline",
        alt: "确定性代码 GraphRAG 流水线：将 Terms Gate、SQLite FTS5、32 MB potion-code-16M-v2 词向量与调用图扩展融合在一次往返中",
        caption:
          "Terms Gate 与混合召回负责定位精确入口锚点，随后确定性调用图扩展在 9 ms p50 内返回原文代码与上下游调用链。",
      },
    },
    stats: [
      { value: "9 ms p50", label: "确定性 callers 与 impact 图遍历" },
      { value: "17% → 96%", label: "已声明业务短语 explore 命中率" },
      { value: "32 MB", label: "离线 CPU 模型 (potion-code-16M-v2)" },
      { value: "0 次 LLM", label: "零 API Key · 零代码外传" },
    ],
    comparison: {
      eyebrow: "为什么选择代码 GRAPHRAG",
      title: "传统 grep / 纯向量 RAG 对比 RemGraph 代码 GraphRAG",
      description:
        "代码库是有向调用与依赖图谱，而不是扁平的自然语言文档。把源码切成孤立文本块会丢失调用链、浪费上下文窗口，并在面对业务术语时频频失准。",
      theme: "dark",
      left: {
        badge: "GREP / 纯向量 RAG",
        title: "碎片片段与多轮盲猜",
        tone: "muted",
        points: [
          "编码助手往往耗费 6–12 轮 grep 噪音关键词、逐个猜文件名。",
          "纯向量 Top-K 仅返回孤立代码片段，缺失调用方、被调方与继承层级。",
          "需求中的业务短语难以匹配隐晦的内部符号名（explore 命中率仅 17.3%）。",
          "依赖外部向量 API、独立向量库或 LLM 生成摘要，维护成本高且易漂移。",
        ],
      },
      right: {
        badge: "REMGRAPH 代码 GRAPHRAG",
        title: "单次往返返回确定性图上下文",
        tone: "accent",
        points: [
          "Terms Gate 直接将多语言团队业务词表映射到真实符号（命中率提升至 96.4%）。",
          "可选 32 MB 纯 CPU 模型 potion-code-16M-v2 协同 SQLite BM25/FTS5 完成入口召回。",
          "确定性调用图遍历沿 tree-sitter 真实边扩展，并直接回读磁盘最新原文。",
          "单文件 Rust 原生二进制 9 ms p50 响应——零 LLM 调用、零外网流出。",
        ],
      },
    },
    splits: [
      {
        eyebrow: "阶段 1 · 入口锚点召回",
        title: "Terms Gate + FTS5 + 32 MB 静态词向量——无需任何 API Key",
        description:
          "RemGraph 从不调用 LLM 去总结仓库或猜入口文件，而是将 .rem-graph/terms.json 中的团队声明映射、SQLite BM25/FTS5 词法排序与可选 32 MB MIT 协议静态模型 potion-code-16M-v2 融合在一起。",
        bullets: [
          "在已声明业务短语集上，explore 命中率从 17.3% 跃升至 96.4%，semantic 前 5 条结果包含所声明定义的比例从 1.2% 升至 85.1%。",
          "未声明的保留测试短语结果完全保持一致（23.7% vs 23.7%），绝不扭曲普通查询。",
          "设置 REM_GRAPH_NO_MODEL=1 或 REM_GRAPH_SEMANTIC=0 可无痛退化为纯 Terms Gate + BM25/FTS5 + 调用图。",
        ],
        cta: { label: "深入了解 Terms Gate 与检索 →", href: "/search" },
        theme: "light",
        visual: {
          kind: "flow",
          diagram: "terms-hybrid",
          alt: "Terms Gate 与混合检索流水线：将自然语言查询映射到精确符号锚点并扩展 3 跳影响范围",
          caption: "混合召回仅用于锁定入口锚点；所有下游边关系均来自确定性 tree-sitter 解析。",
        },
      },
      {
        eyebrow: "阶段 2 · 单次往返图扩展",
        title: "一次调用同时拿回调用方、被调方与磁盘最新原文",
        description:
          "入口锚点确定后，rem-graph explore（以及 MCP 的 rem_graph_explore）沿本机 SQLite/FTS5 调用图扩展上下文、按 token 预算裁剪，并直接从磁盘读取最新源码行，杜绝过时行号。",
        bullets: [
          "单次 CLI 命令或 MCP 工具调用即可取代反复 grep、翻文件与跳定义的循环。",
          "查询时实时回读磁盘源码，确保本地修改后编码助手拿到的永远是最新代码。",
          "字节稳定的提取流水线保证相同仓库状态下每次返回完全一致的 GraphRAG 上下文。",
        ],
        cta: { label: "查看 CLI 与 MCP 工具 →", href: "/tools" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            { id: "graphrag-cli-zh", title: "CLI 确定性 GraphRAG", code: GRAPHRAG_CLI_SAMPLE },
            { id: "graphrag-mcp-zh", title: "MCP 单次调用载荷", code: GRAPHRAG_MCP_SAMPLE },
          ],
          note: "所有 MCP 工具与终端 CLI 共享同一套查询引擎和 SQLite/FTS5 存储。",
        },
      },
      {
        eyebrow: "阶段 3 · 可复现实测精度",
        title: "基于真实大仓的公开基准，而非合成演示",
        description:
          "在包含 39,451 个文件的参考 Monorepo 上，对 84 条已声明业务短语（168 次查询）与 60 项真实提交任务进行实测。基准脚本全部开源在仓库内，随时可在本机复现。semantic 一行来自后续测试（13,528 个已索引文件）；标准答案即所声明的符号名，说明机制有效，不代表任意问题的准确率。",
        bullets: [
          "已索引仓库上的 callers 与 impact 查询中位延迟仅 9 ms p50。",
          "60 项未见提交任务在零 LLM 重排条件下达到 57.7% 锚点符号召回率。",
          "无需 GPU，无按 token 计费的云端索引开销。",
        ],
        cta: { label: "查看完整基准数据 (English) →", href: "/docs/dev/benchmark-results" },
        theme: "dark",
        visual: {
          kind: "table",
          columns: ["评测集", "启用 Terms Gate", "未启用 Terms Gate"],
          rows: [
            [
              { text: "已声明短语：explore 命中", strong: true },
              { text: "96.4% (0.964)", strong: true },
              { text: "17.3% (0.173)" },
            ],
            [
              { text: "已声明短语：semantic top-5 包含定义", strong: true },
              { text: "85.1% (0.851)", strong: true },
              { text: "1.2% (0.012)" },
            ],
            [
              { text: "保留短语：explore 命中" },
              { text: "23.7% (0.237)" },
              { text: "23.7% (0.237)" },
            ],
            [
              { text: "60 项提交任务：锚点召回" },
              { text: "57.7% (0.577)" },
              { text: "57.7% (0.577)" },
            ],
          ],
          note: "数据来源：docs/benchmark-comparison.md。全部查询 100% 在本机 CPU 上完成，零 LLM 调用。",
        },
      },
    ],
    cards: {
      eyebrow: "GRAPHRAG 核心组件",
      title: "全部能力收束于单个原生 Rust 二进制",
      description: "无需向量数据库集群，无需后台 LLM 索引任务，无需云端同步服务。",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "TERMS 网关",
          title: "面向业务的确定性路由",
          desc: "通过 .rem-graph/terms.json 在图遍历前将多语言产品短语直接锚定到真实代码符号。",
        },
        {
          tag: "离线词向量",
          title: "32 MB 纯 CPU 静态模型",
          desc: "经 SHA-256 校验的 potion-code-16M-v2 静态词向量完全离线增强自然语言入口召回。",
        },
        {
          tag: "调用图谱",
          title: "精确多跳图遍历",
          desc: "在内置 SQLite/FTS5 上沿 tree-sitter 提取的 Calls、Imports、References 与继承边精准展开。",
        },
      ],
    },
    related: {
      eyebrow: "探索更多场景",
      title: "将代码 GraphRAG 与本机项目记忆和 MCP 结合",
      allCta: "浏览全部应用场景 →",
      allHref: "/use-cases",
      items: [
        {
          tag: "AI 记忆",
          title: "本机项目记忆",
          desc: "将 Terms 词表与 Business Flows 提交到 Git 仓库，让团队与所有助手共享可验证的架构记忆。",
          cta: "查看 AI Memory →",
          href: "/ai-memory",
        },
        {
          tag: "AGENTIC AI",
          title: "MCP 智能体代码导航",
          desc: "为 15+ 编码助手接入确定性 MCP 工具与 Layer-Lens 并行工作树隔离。",
          cta: "查看 Agentic AI →",
          href: "/agentic-ai",
        },
        {
          tag: "核心引擎",
          title: "RemGraph 引擎",
          desc: "深入了解 Rust 单二进制、38 种语言解析器与 70–525 MiB 共享守护进程。",
          cta: "查看引擎架构 →",
          href: "/engine",
        },
      ],
    },
    faq: {
      eyebrow: "代码 GRAPHRAG 常见问题",
      title: "关于 RemGraph GraphRAG 的常见疑问",
      items: [
        {
          question: "RemGraph 代码 GraphRAG 与基于 LLM 抽取的 GraphRAG 有什么区别？",
          answer:
            "基于 LLM 抽取的 GraphRAG 会消耗大量 token 生成概率性的实体图谱，每次提交后都容易过期。RemGraph 用 Rust + tree-sitter 确定性解析 AST 与调用图，零 LLM 调用，几秒内完成增量同步。",
        },
        {
          question: "必须下载 32 MB 的 potion-code-16M-v2 词向量模型吗？",
          answer:
            "不是必须的。该模型仅用于辅助 explore 与 semantic 的自然语言入口召回。安装时设置 REM_GRAPH_NO_MODEL=1 或运行时设置 REM_GRAPH_SEMANTIC=0，即可纯靠 Terms Gate、SQLite BM25/FTS5 与调用图遍历流畅运行。",
        },
        {
          question: "RemGraph 如何避免编码助手拿到过时的代码片段？",
          answer:
            "RemGraph 将图结构与符号行号锚点保存在 SQLite/FTS5 中，而在查询返回时直接从磁盘实时回读源码原文，并配合带防抖机制的本机共享文件监听器保持同步。",
        },
      ],
    },
    cta: {
      eyebrow: "数秒内启动",
      title: "为你的编码助手装上确定性代码 GraphRAG",
      subtitle:
        "MIT 开源单文件 Rust 二进制，内置 SQLite/FTS5 与可选 32 MB 离线模型，两分钟即可上线。",
      primaryCta: { label: "下载安装 RemGraph →", href: "/download" },
      secondaryCta: { label: "阅读快速上手", href: "/docs/guide/quick-start" },
    },
  },

  vi: {
    slug: "graphrag",
    hero: {
      eyebrow: "CODE GRAPHRAG XÁC ĐỊNH",
      title: "Một round-trip. Trọn đường ống Code GraphRAG.",
      subtitle:
        "Thay thế chuỗi grep mò mẫm nhiều lượt và các đoạn vector rời rạc bằng Terms Gate, embedding ngoại tuyến 32 MB (potion-code-16M-v2) và duyệt đồ thị gọi tree-sitter xác định — 9 ms p50, 0 LLM, 100% trên máy.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: {
        label: "Xem đối chiếu benchmark (English)",
        href: "/docs/dev/benchmark-comparison",
      },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "graphrag-pipeline",
        alt: "Đường ống Code GraphRAG xác định kết hợp Terms Gate, SQLite FTS5, embedding 32 MB potion-code-16M-v2 và mở rộng đồ thị gọi trong 1 round-trip",
        caption:
          "Terms Gate + truy hồi lai định vị đúng symbol điểm vào; mở rộng đồ thị gọi xác định trả về mã nguồn nguyên văn và caller trong 9 ms p50.",
      },
    },
    stats: [
      { value: "9 ms p50", label: "Duyệt callers & impact xác định" },
      { value: "17% → 96%", label: "Tỉ lệ trúng explore trên cụm từ khai báo" },
      { value: "32 MB", label: "Mô hình CPU ngoại tuyến (potion-code-16M-v2)" },
      { value: "0 lần LLM", label: "Không API key · không gửi mã ra ngoài" },
    ],
    comparison: {
      eyebrow: "VÌ SAO CHỌN CODE GRAPHRAG",
      title: "Grep & RAG chỉ dùng vector so với RemGraph Code GraphRAG",
      description:
        "Codebase là đồ thị gọi hàm và phụ thuộc có hướng, không phải văn bản phẳng. Băm mã nguồn thành các đoạn rời rạc làm mất caller, đốt cửa sổ ngữ cảnh và trượt liên tục trước thuật ngữ nghiệp vụ.",
      theme: "dark",
      left: {
        badge: "GREP / VECTOR-ONLY RAG",
        title: "Đoạn mã rời rạc & đoán mò nhiều lượt",
        tone: "muted",
        points: [
          "Coding agent tốn 6–12 lượt grep từ khóa nhiễu và đoán tên tệp trong kho mã lớn.",
          "Top-K vector chỉ trả về các đoạn cô lập, thiếu caller, callee và quan hệ kế thừa.",
          "Cụm từ nghiệp vụ trong ticket không khớp tên symbol nội bộ (tỉ lệ trúng chỉ 17.3%).",
          "Phụ thuộc API embedding bên ngoài, vector server hoặc bản tóm tắt LLM nhanh lỗi thời.",
        ],
      },
      right: {
        badge: "REMGRAPH CODE GRAPHRAG",
        title: "Ngữ cảnh đồ thị xác định trong 1 round-trip",
        tone: "accent",
        points: [
          "Terms Gate ánh xạ thẳng từ vựng đội ngũ đa ngôn ngữ tới symbol đã xác thực (96.4%).",
          "Mô hình CPU 32 MB potion-code-16M-v2 kết hợp SQLite BM25/FTS5 để chốt đúng điểm vào.",
          "Mở rộng đồ thị gọi xác định đi theo cạnh tree-sitter thật và đọc trực tiếp mã trên đĩa.",
          "Chạy trọn trong một binary Rust 9 ms p50 — 0 lần gọi LLM, không rò rỉ dữ liệu ra ngoài.",
        ],
      },
    },
    splits: [
      {
        eyebrow: "BƯỚC 1 · ĐỊNH VỊ ĐIỂM VÀO",
        title: "Terms Gate + FTS5 + embedding tĩnh 32 MB — không cần API key",
        description:
          "RemGraph không bao giờ gọi LLM để tóm tắt repo hay đoán tệp. Động cơ kết hợp ánh xạ khai báo trong .rem-graph/terms.json với chấm điểm từ vựng SQLite BM25/FTS5 và bảng embedding tĩnh 32 MB giấy phép MIT potion-code-16M-v2.",
        bullets: [
          "Nâng tỉ lệ trúng explore trên cụm từ khai báo từ 17.3% lên 96.4% và tỉ lệ top-5 của semantic chứa đúng định nghĩa đã khai báo từ 1.2% lên 85.1%.",
          "Các truy vấn ngoài từ điển giữ nguyên độ chính xác (23.7% vs 23.7%), không bị nhiễu.",
          "Hạ cấp sạch với REM_GRAPH_NO_MODEL=1 hoặc REM_GRAPH_SEMANTIC=0 sang thuần Terms Gate + BM25/FTS5 + đồ thị gọi.",
        ],
        cta: { label: "Khám phá Terms Gate & Tìm kiếm →", href: "/search" },
        theme: "light",
        visual: {
          kind: "flow",
          diagram: "terms-hybrid",
          alt: "Đường ống Terms Gate và tìm kiếm lai ánh xạ câu hỏi tự nhiên tới symbol neo và bán kính ảnh hưởng 3 bậc",
          caption:
            "Truy hồi lai chỉ định vị symbol neo; mọi cạnh mở rộng phía sau đều trích xuất xác định từ tree-sitter.",
        },
      },
      {
        eyebrow: "BƯỚC 2 · DUYỆT ĐỒ THỊ 1 ROUND-TRIP",
        title: "Lấy đủ caller, callee và mã nguồn mới nhất trong một lệnh",
        description:
          "Sau khi xếp hạng điểm vào, rem-graph explore (và rem_graph_explore qua MCP) duyệt đồ thị gọi trong SQLite/FTS5 cục bộ, tuân thủ ngân sách token và đọc lại mã nguyên văn trực tiếp từ đĩa để số dòng luôn chính xác.",
        bullets: [
          "Một lệnh CLI hoặc một lời gọi MCP thay thế cả chuỗi grep, mở file và nhảy định nghĩa lặp đi lặp lại.",
          "Đọc lại trực tiếp từ đĩa đảm bảo agent không bao giờ thấy đoạn mã cũ sau khi bạn vừa chỉnh sửa.",
          "Trích xuất ổn định theo byte giúp cùng trạng thái repo luôn trả ra ngữ cảnh GraphRAG đồng nhất.",
        ],
        cta: { label: "Xem bộ công cụ CLI & MCP →", href: "/tools" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "graphrag-cli-vi",
              title: "CLI Code GraphRAG xác định",
              code: GRAPHRAG_CLI_SAMPLE,
            },
            { id: "graphrag-mcp-vi", title: "Gọi 1 lượt qua MCP", code: GRAPHRAG_MCP_SAMPLE },
          ],
          note: "Mọi công cụ MCP dùng chung chính xác động cơ truy vấn và kho SQLite/FTS5 với CLI trên terminal.",
        },
      },
      {
        eyebrow: "BƯỚC 3 · ĐỘ CHÍNH XÁC ĐO ĐẠC THỰC TẾ",
        title: "Benchmark tái lập trên monorepo thật — không dùng demo dựng sẵn",
        description:
          "Đo trên monorepo tham chiếu 39,451 tệp qua 84 cụm từ khai báo (168 truy vấn) và 60 tác vụ commit thực tế. Mọi script benchmark đều công khai trong kho mã để đội ngũ tự kiểm chứng cục bộ. Hàng semantic thuộc lần đo sau trên 13,528 tệp đã index; đáp án là tên đã khai báo, nên nó cho thấy cơ chế, không phải độ chính xác với câu hỏi bất kỳ.",
        bullets: [
          "Độ trễ trung vị 9 ms p50 cho truy vấn callers và impact trên workspace đã lập index.",
          "Đạt 57.7% recall tên symbol neo trên 60 tác vụ commit mới với 0 lượt xếp hạng lại bằng LLM.",
          "Không cần GPU và không phát sinh chi phí lập chỉ mục theo token trên đám mây.",
        ],
        cta: {
          label: "Xem chi tiết kết quả benchmark (English) →",
          href: "/docs/dev/benchmark-results",
        },
        theme: "dark",
        visual: {
          kind: "table",
          columns: ["Bộ đánh giá", "Có Terms Gate", "Không có Terms Gate"],
          rows: [
            [
              { text: "Cụm từ khai báo: explore hit", strong: true },
              { text: "96.4% (0.964)", strong: true },
              { text: "17.3% (0.173)" },
            ],
            [
              { text: "Cụm từ khai báo: semantic top-5 chứa định nghĩa", strong: true },
              { text: "85.1% (0.851)", strong: true },
              { text: "1.2% (0.012)" },
            ],
            [
              { text: "Cụm từ giữ lại: explore hit" },
              { text: "23.7% (0.237)" },
              { text: "23.7% (0.237)" },
            ],
            [
              { text: "60 tác vụ commit: anchor recall" },
              { text: "57.7% (0.577)" },
              { text: "57.7% (0.577)" },
            ],
          ],
          note: "Nguồn: docs/benchmark-comparison.md. Toàn bộ truy vấn chạy 100% trên CPU cục bộ, 0 lần gọi LLM.",
        },
      },
    ],
    cards: {
      eyebrow: "THÀNH PHẦN CỐT LÕI GRAPHRAG",
      title: "Trọn bộ trong một binary Rust duy nhất",
      description:
        "Không cần cụm vector database, không cần nền tảng LLM lập index, không đồng bộ đám mây.",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "TERMS GATE",
          title: "Định tuyến theo từ vựng nghiệp vụ",
          desc: "Ánh xạ cụm từ sản phẩm đa ngôn ngữ trong .rem-graph/terms.json thẳng tới đúng symbol trước khi duyệt đồ thị.",
        },
        {
          tag: "VECTOR NGOẠI TUYẾN",
          title: "Mô hình tĩnh 32 MB chạy CPU",
          desc: "Embedding tĩnh potion-code-16M-v2 kiểm chứng SHA-256 tăng độ trúng cho câu hỏi ngôn ngữ tự nhiên hoàn toàn ngoại tuyến.",
        },
        {
          tag: "ĐỒ THỊ GỌI",
          title: "Mở rộng đa bậc xác định",
          desc: "Truy vết các cạnh Calls, Imports, References và Inheritance từ tree-sitter lưu ngay trong SQLite/FTS5 nhúng.",
        },
      ],
    },
    related: {
      eyebrow: "KHÁM PHÁ THÊM TÌNH HUỐNG",
      title: "Kết hợp Code GraphRAG với bộ nhớ dự án và MCP",
      allCta: "Xem tất cả trường hợp sử dụng →",
      allHref: "/use-cases",
      items: [
        {
          tag: "AI MEMORY",
          title: "Bộ nhớ dự án cục bộ",
          desc: "Lưu Terms và Business Flows ngay trong Git để lập trình viên và agent chia sẻ tri thức đã kiểm chứng.",
          cta: "Khám phá AI Memory →",
          href: "/ai-memory",
        },
        {
          tag: "AGENTIC AI",
          title: "Điều hướng mã cho Agents qua MCP",
          desc: "Kết nối 15+ coding agent tới bộ công cụ MCP xác định và worktree Layer-Lens song song.",
          cta: "Khám phá Agentic AI →",
          href: "/agentic-ai",
        },
        {
          tag: "ENGINE",
          title: "RemGraph Engine",
          desc: "Tìm hiểu sâu binary Rust, 38 trình phân tích ngôn ngữ và daemon dùng chung 70–525 MiB.",
          cta: "Khám phá Engine →",
          href: "/engine",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP VỀ GRAPHRAG",
      title: "Giải đáp về Code GraphRAG của RemGraph",
      items: [
        {
          question: "Code GraphRAG của RemGraph khác gì GraphRAG trích xuất bằng LLM?",
          answer:
            "GraphRAG dùng LLM tốn token để trích xuất đồ thị xác suất từ văn bản và nhanh chóng lệch sau vài commit. RemGraph dựng AST và đồ thị gọi chính xác bằng Rust + tree-sitter, 0 lần gọi LLM và đồng bộ gia tăng trong vài giây.",
        },
        {
          question: "Có bắt buộc tải mô hình embedding 32 MB potion-code-16M-v2 không?",
          answer:
            "Không. Mô hình này là tùy chọn và chỉ hỗ trợ tăng recall ngôn ngữ tự nhiên cho explore và semantic. Truyền REM_GRAPH_NO_MODEL=1 khi cài hoặc REM_GRAPH_SEMANTIC=0 khi chạy để dùng thuần Terms Gate, SQLite BM25/FTS5 và đồ thị gọi.",
        },
        {
          question: "RemGraph tránh trả đoạn mã cũ cho coding agent bằng cách nào?",
          answer:
            "RemGraph lưu cấu trúc đồ thị và mốc dòng trong SQLite/FTS5, còn lúc truy vấn sẽ đọc lại nguyên văn lát cắt mã nguồn trực tiếp từ đĩa, kết hợp watcher chia sẻ có debounce.",
        },
      ],
    },
    cta: {
      eyebrow: "BẮT ĐẦU TRONG VÀI GIÂY",
      title: "Trang bị Code GraphRAG xác định cho coding agent của bạn",
      subtitle:
        "Một binary Rust giấy phép MIT, SQLite/FTS5 nhúng và tùy chọn embedding 32 MB ngoại tuyến — sẵn sàng trong 2 phút.",
      primaryCta: { label: "Cài đặt RemGraph →", href: "/download" },
      secondaryCta: { label: "Đọc Bắt đầu nhanh", href: "/docs/guide/quick-start" },
    },
  },
};
