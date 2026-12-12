import type { LocalizedComparePage } from "../compare-types";

const STEP_1_CMD =
  "curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh\nrem-graph init .";

const STEP_2_CMD =
  'rem-graph terms guide\nrem-graph semantic "retry backoff policy" -p .\nrem-graph explore "retry backoff policy" -p .';

const STEP_3_CMD = "rem-graph install --target=claude,cursor --yes\nrem-graph flows check -p .";

const HYBRID_SNIPPET =
  'rem-graph explore "strip ANSI color" -p .\n# 1) Terms Gate exact match (17% -> 96%)\n# 2) BM25/FTS5 + optional 32 MB offline embeddings\n# 3) Deterministic call-graph expansion (9 ms p50)';

export const COMPARE_VECTOR_RAG_DATA: LocalizedComparePage = {
  en: {
    slug: "compare/vector-rag",
    hero: {
      eyebrow: "REMGRAPH VS VECTOR-ONLY CODE RAG",
      title: "Vectors find similar text. Code needs verified call edges.",
      subtitle:
        "Chunk-and-embed RAG pipelines split functions mid-body, guess nearest neighbors by cosine distance, and miss indirect callers. RemGraph pairs deterministic Terms Gate (17% → 96%), optional 32 MB offline embeddings, and an exact tree-sitter SQLite/FTS5 call graph in 9 ms p50 with 0 LLM calls.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Jump to comparison matrix", href: "#comparison-matrix" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "compare-vector-rag",
        alt: "Animated comparison flow contrasting chunked cosine-similarity Vector-only RAG against RemGraph deterministic Terms Gate, 32 MB offline embeddings, and exact call-graph expansion at 9 ms p50",
        caption:
          "Probabilistic text chunks vs deterministic GraphRAG with exact AST call edges (9 ms p50 · 0 LLM).",
      },
    },
    stats: [
      { value: "17% → 96%", label: "Explore hit rate via Terms Gate" },
      { value: "32 MB", label: "Optional offline model (potion-code-16M-v2)" },
      { value: "9 ms p50", label: "Deterministic callers & impact latency" },
      { value: "0 LLM", label: "Zero embedding API keys or token fees" },
    ],
    matrix: {
      eyebrow: "HEAD-TO-HEAD TECHNICAL MATRIX",
      title: "RemGraph vs Vector-only Code RAG",
      description:
        "Why similarity search alone fails structural code tasks — and how RemGraph combines semantic discovery with deterministic graph traversal.",
      scrollHint: "Swipe horizontally to inspect the full comparison matrix →",
      criterionColLabel: "Criterion",
      remgraphColLabel: "RemGraph (Graph + Hybrid)",
      alternativeColLabel: "Vector-only Code RAG",
      rows: [
        {
          criterion: "Multi-hop callers & impact",
          criterionHint: "Tracing transitive dependencies across files",
          remgraph: {
            status: "yes",
            summary: "Exact AST call/import graph in 9 ms p50",
            detail:
              "Traverses verified incoming and outgoing edges across 38 extractors with callers, callees, and impact --depth N — never guessing from text similarity.",
          },
          alternative: {
            status: "no",
            summary: "No structural call edges",
            detail:
              "Cosine top-k returns lexically similar snippets (helpers, tests, mocks) while missing indirect callers that do not share the same keywords.",
          },
        },
        {
          criterion: "Branch / Worktree isolation",
          criterionHint: "Switching git branches or parallel agent worktrees",
          remgraph: {
            status: "yes",
            summary: "Layer-Lens: 8.1 s / 3.0 MiB delta",
            detail:
              "One shared main SQLite/FTS5 index serves every parallel git worktree with isolated MVCC branch deltas (980× smaller than cloning).",
          },
          alternative: {
            status: "no",
            summary: "Stale chunks or costly re-embedding",
            detail:
              "Vector databases typically index one default branch; isolating feature worktrees requires duplicating vector collections and re-embedding files.",
          },
        },
        {
          criterion: "Business vocabulary (Terms Gate)",
          criterionHint: "Deterministic mapping from domain phrases to symbols",
          remgraph: {
            status: "yes",
            summary: "Git-tracked Terms lift hit rate 17% → 96%",
            detail:
              "Team-maintained .rem-graph/terms.json guarantees exact anchor resolution for domain phrases before hybrid ranking even runs.",
          },
          alternative: {
            status: "partial",
            summary: "Probabilistic embedding approximation",
            detail:
              "General embedding models often confuse internal product jargon with generic library names, returning inconsistent top-k hits across runs.",
          },
        },
        {
          criterion: "Flow drift verification",
          criterionHint: "CI verification of multi-step execution chains",
          remgraph: {
            status: "yes",
            summary: "Built-in flows show & flows check CI gate",
            detail:
              "Surface observed call evidence across declared [entry] → [logic] → [storage] flows with flows show, and gate missing or ambiguous steps in CI with flows check.",
          },
          alternative: {
            status: "no",
            summary: "Cannot prove or disprove call chains",
            detail:
              "Vector stores have no concept of directed execution edges or structural verification gates.",
          },
        },
        {
          criterion: "Offline / local-first privacy",
          criterionHint: "Zero API keys, zero source upload",
          remgraph: {
            status: "yes",
            summary: "100% local · 32 MB offline model · 0 LLM",
            detail:
              "Optional semantic search runs potion-code-16M-v2 locally on CPU with zero outbound HTTP requests or third-party embedding APIs.",
          },
          alternative: {
            status: "partial",
            summary: "Often requires cloud embedding APIs or GPU",
            detail:
              "Hosted embedding pipelines transmit source chunks externally; self-hosted neural models add heavy GPU/RAM operational overhead.",
          },
        },
        {
          criterion: "Token cost for coding agents",
          criterionHint: "Signal-to-noise ratio of retrieved code context",
          remgraph: {
            status: "yes",
            summary: "Exact symbol spans + verified call trail",
            detail:
              "Returns clean function/class boundaries and concrete callers instead of redundant overlapping text windows.",
          },
          alternative: {
            status: "no",
            summary: "Overlapping chunks & noisy top-k dumps",
            detail:
              "Fixed-size chunking slices functions in half and pads context windows with look-alike boilerplate.",
          },
        },
        {
          criterion: "Cold start & RAM footprint",
          criterionHint: "Running continuously on developer laptops",
          remgraph: {
            status: "yes",
            summary: "Single binary · 70–525 MiB daemon RAM",
            detail:
              "No Docker vector DB container, no Python virtualenv, and no GPU requirement — just one MIT Rust binary over SQLite/FTS5.",
          },
          alternative: {
            status: "no",
            summary: "Separate vector DB + embedding server",
            detail:
              "Requires orchestrating a vector database, chunking workers, and an embedding runtime on every developer machine or CI runner.",
          },
        },
      ],
      footnote:
        "Verified AS-BUILT RemGraph measurements: 17% → 96% Terms Gate hit rate, 9 ms p50 callers/impact, 8.1 s / 3.0 MiB Layer-Lens delta, 32 MB offline static model, 70–525 MiB daemon RAM.",
    },
    splits: [
      {
        eyebrow: "SEMANTIC ENTRY + DETERMINISTIC GRAPH",
        title: "Use offline vectors for discovery, never for guessing architecture.",
        description:
          "RemGraph includes optional local semantic search (rem-graph semantic / rem_graph_semantic) powered by a 32 MB CPU model (potion-code-16M-v2). Semantic similarity helps locate an unfamiliar starting point — then the deterministic tree-sitter call graph takes over so every caller and blast-radius hop is 100% real.",
        bullets: [
          "Terms Gate resolves known team vocabulary first (17% → 96% hit rate).",
          "BM25/FTS5 + 32 MB offline static embeddings handle open-ended phrasing without cloud APIs.",
          "Graph traversal expands verified AST edges instead of stuffing 20 approximate chunks into the prompt.",
        ],
        pills: ["Terms Gate", "BM25 / FTS5", "32 MB Offline Model", "Exact AST Edges"],
        cta: { label: "Explore Deterministic GraphRAG →", href: "/graphrag" },
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "hybrid-flow",
              title: "Three-stage deterministic GraphRAG pipeline",
              code: HYBRID_SNIPPET,
            },
          ],
          note: "Zero external embedding APIs, zero GPU dependencies, and reproducible results across every teammate's machine.",
        },
      },
    ],
    adoption: {
      eyebrow: "3-STEP ADOPTION",
      title: "Replace fragile chunked RAG with local GraphRAG in 3 steps",
      description:
        "Drop the Docker vector stack and external embedding keys. Index once into SQLite/FTS5 and serve every agent locally.",
      theme: "dark",
      steps: [
        {
          num: "STEP 01",
          title: "Install RemGraph & build the local graph",
          description:
            "Install the single Rust binary and parse all 38 supported languages into .rem-graph/ with zero containers.",
          codeTitle: "Install & init",
          code: STEP_1_CMD,
        },
        {
          num: "STEP 02",
          title: "Seed Terms & test hybrid explore",
          description:
            "Add domain phrases in .rem-graph/terms.json and compare semantic + graph-expanded retrieval locally.",
          codeTitle: "Terms & hybrid query",
          code: STEP_2_CMD,
        },
        {
          num: "STEP 03",
          title: "Connect MCP & enable flow checks",
          description:
            "Wire RemGraph MCP tools into Claude Code, Cursor, Codex, or OpenCode and validate business flows in CI.",
          codeTitle: "Wire MCP & CI flows",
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
          title: "RemGraph vs Cloud Code Indexers",
          desc: "Compare remote multi-tenant upload and sync lag against 100% air-gapped local indexing and Layer-Lens.",
          cta: "Read comparison →",
          href: "/compare/cloud-indexers",
        },
        {
          tag: "COMPARE",
          title: "RemGraph vs Sourcegraph / SCIP",
          desc: "See how zero-build tree-sitter + Layer-Lens compares with CI-compiled .scip snapshot pipelines.",
          cta: "Read comparison →",
          href: "/compare/scip",
        },
      ],
    },
    faq: {
      eyebrow: "FAQ",
      title: "Questions about GraphRAG vs Vector-only Code RAG",
      items: [
        {
          question: "Does RemGraph support semantic search at all?",
          answer:
            "Yes. RemGraph pairs BM25/FTS5 and Terms Gate with an optional 32 MB offline static embedding model (potion-code-16M-v2) exposed via rem-graph semantic and rem_graph_semantic. The difference is that semantic search only locates entry anchors — callers, callees, and blast radius always come from the verified AST call graph.",
        },
        {
          question: "Why does pure vector RAG miss callers during refactoring?",
          answer:
            "Because callers frequently use different variable names, wrap calls in middleware, or live in separate modules with different vocabulary. Vector similarity only measures textual closeness, not actual call/import edges in the AST.",
        },
        {
          question: "Do I need a GPU or vector database container to run RemGraph?",
          answer:
            "No. RemGraph ships as one standalone MIT Rust binary using bundled SQLite/FTS5 and runs the optional 32 MB static embedding model directly on CPU within the 70–525 MiB daemon memory envelope.",
        },
        {
          question: "How does RemGraph keep results deterministic across teammates?",
          answer:
            "Terms (.rem-graph/terms.json) and Flows are plain JSON committed to Git, and AST extraction + FTS5 + graph traversal are 100% deterministic with 0 LLM calls. Every teammate and CI job gets the exact same graph answer for the same commit.",
        },
      ],
    },
    cta: {
      eyebrow: "DETERMINISTIC GRAPHRAG",
      title: "Upgrade your agents from approximate text chunks to verified code graphs.",
      subtitle:
        "Install RemGraph in seconds — 100% local, MIT licensed, zero external embedding APIs.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Explore GraphRAG workflow", href: "/graphrag" },
    },
  },

  zh: {
    slug: "compare/vector-rag",
    hero: {
      eyebrow: "REMGRAPH 对比纯向量 CODE RAG",
      title: "向量擅长找相似文本，但代码重构需要真实调用边。",
      subtitle:
        "按块切分再做向量检索的 RAG 常把函数拦腰截断，靠余弦距离猜测近邻，极易遗漏间接调用方。RemGraph 将确定性 Terms Gate（17% → 96%）、可选 32 MB 离线词向量与 tree-sitter SQLite/FTS5 调用图融为一体，9 ms p50 返回准确上下文，0 次 LLM 调用。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "查看完整对比矩阵", href: "#comparison-matrix" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "compare-vector-rag",
        alt: "动态对比流程图：上方为纯向量 Code RAG 切块与余弦近似检索遗漏调用边，下方为 RemGraph 结合 Terms Gate、32 MB 离线词向量与真实 AST 调用图 9 ms p50 精确扩展",
        caption: "概率切块相似度检索对比确定性 GraphRAG 真实 AST 调用链（9 ms p50 · 0 LLM）。",
      },
    },
    stats: [
      { value: "17% → 96%", label: "Terms Gate 带来的 explore 命中率" },
      { value: "32 MB", label: "可选离线词向量模型（potion-code-16M-v2）" },
      { value: "9 ms p50", label: "确定性 callers 与 impact 延迟" },
      { value: "0 LLM", label: "零外部 Embedding API 密钥与费用" },
    ],
    matrix: {
      eyebrow: "核心能力逐项对比",
      title: "RemGraph 对比纯向量 Code RAG",
      description:
        "剖析为何仅靠语义相似度无法胜任代码影响面分析，以及 RemGraph 如何以图谱结构兜底。",
      scrollHint: "左右滑动查看完整对比矩阵 →",
      criterionColLabel: "对比维度",
      remgraphColLabel: "RemGraph（图谱 + 混合检索）",
      alternativeColLabel: "纯向量 Code RAG",
      rows: [
        {
          criterion: "多跳 callers 与影响面分析",
          criterionHint: "跨文件追踪传递依赖与爆炸半径",
          remgraph: {
            status: "yes",
            summary: "9 ms p50 真实 AST 调用/导入图",
            detail:
              "基于 38 种解析器提取的确定性边关系执行 callers、callees 与 impact --depth N，不靠文本相似度猜测。",
          },
          alternative: {
            status: "no",
            summary: "缺少结构化调用边",
            detail:
              "余弦 Top-K 只会召回措辞接近的片段（注释、测试或相似工具函数），漏掉命名不同的间接调用方。",
          },
        },
        {
          criterion: "分支与 Git Worktree 隔离",
          criterionHint: "切换分支或并行多工作树开发",
          remgraph: {
            status: "yes",
            summary: "Layer-Lens：8.1 s / 3.0 MiB 增量层",
            detail:
              "主分支单一 SQLite/FTS5 索引支撑全部并行工作树，MVCC 增量层比整库复制小 980 倍。",
          },
          alternative: {
            status: "no",
            summary: "切片过期或整分支重复向量化",
            detail:
              "向量库通常只索引主分支；隔离特性分支需要复制向量集合并重新调用 Embedding 计算。",
          },
        },
        {
          criterion: "业务术语表（Terms Gate）",
          criterionHint: "把团队业务短语稳定映射到代码符号",
          remgraph: {
            status: "yes",
            summary: "Git 追踪 Terms 将命中率从 17% 提至 96%",
            detail:
              "团队维护 .rem-graph/terms.json，在混合排序前直接把领域短语锁定到真实符号锚点。",
          },
          alternative: {
            status: "partial",
            summary: "依赖通用向量的概率近似",
            detail:
              "通用语义模型难以准确理解内部专有业务黑话，同义短语在不同提交间召回结果不稳定。",
          },
        },
        {
          criterion: "业务流程漂移校验",
          criterionHint: "CI 自动核验多步执行链",
          remgraph: {
            status: "yes",
            summary: "内置 flows show 证据与 flows check 门禁",
            detail:
              "通过 flows show 查看声明的 [entry] → [logic] → [storage] 流程实测调用证据，并在 CI 用 flows check 拦截缺失或歧义步骤。",
          },
          alternative: {
            status: "no",
            summary: "无法证明或证伪调用链",
            detail: "纯向量库没有有向调用边模型，无法作为架构门禁运行在 CI 中。",
          },
        },
        {
          criterion: "离线与本机优先隐私",
          criterionHint: "零 API Key、零源码外传",
          remgraph: {
            status: "yes",
            summary: "100% 本机 · 32 MB 离线模型 · 0 LLM",
            detail:
              "可选语义检索在本地 CPU 运行 potion-code-16M-v2，零外网请求、零第三方接口依赖。",
          },
          alternative: {
            status: "partial",
            summary: "常依赖云端 Embedding API 或本地 GPU",
            detail:
              "调用云端向量接口会导致源码片段外发；自托管神经网络模型则显著提高 GPU 与内存运维成本。",
          },
        },
        {
          criterion: "编码助手 Token 消耗",
          criterionHint: "召回上下文的信噪比",
          remgraph: {
            status: "yes",
            summary: "精确符号边界 + 验证过的调用路径",
            detail: "按完整函数/类边界返回原文与上下游调用链，避免把大段重叠切片塞入提示词。",
          },
          alternative: {
            status: "no",
            summary: "重叠切片与噪声 Top-K 堆砌",
            detail: "定长切块常截断函数上下文，并夹杂大量长相接近但无关的样板代码。",
          },
        },
        {
          criterion: "冷启动与内存占用",
          criterionHint: "开发机常驻与单机轻量部署",
          remgraph: {
            status: "yes",
            summary: "单二进制 · 70–525 MiB 守护进程内存",
            detail:
              "无需 Docker 向量库容器、无需 Python 环境与 GPU，一个 MIT Rust 二进制直连 SQLite/FTS5。",
          },
          alternative: {
            status: "no",
            summary: "独立向量数据库 + 向量推理服务",
            detail: "每台开发机或 CI 节点都需要维护向量数据库、切块流水线与 Embedding 推理进程。",
          },
        },
      ],
      footnote:
        "以上 RemGraph 数据均为 AS-BUILT 实测值：17% → 96% Terms Gate 命中率、9 ms p50 callers/impact、8.1 s / 3.0 MiB Layer-Lens 增量层、32 MB 离线静态模型、70–525 MiB 守护进程内存。",
    },
    splits: [
      {
        eyebrow: "语义定位 + 确定性图谱扩展",
        title: "用离线词向量辅助找入口，绝不用它猜测架构依赖。",
        description:
          "RemGraph 内置可选本机语义检索（rem-graph semantic / rem_graph_semantic），由 32 MB CPU 静态词向量（potion-code-16M-v2）驱动。当你不熟悉代码命名时用语义找入口，一旦命中符号便交由确定性 tree-sitter 调用图展开，确保每一跳 caller 与影响面都真实可验。",
        bullets: [
          "Terms Gate 优先解析团队已声明的业务词表（17% → 96% 命中率）。",
          "BM25/FTS5 + 32 MB 离线静态词向量承接开放式自然语言描述，无需云端 API。",
          "通过 AST 边精准展开上下游，避免把 20 段近似文本块硬塞进代理窗口。",
        ],
        pills: ["Terms Gate", "BM25 / FTS5", "32 MB 离线模型", "真实 AST 调用边"],
        cta: { label: "了解确定性代码 GraphRAG →", href: "/graphrag" },
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "hybrid-flow",
              title: "三段式确定性 GraphRAG 检索流水线",
              code: HYBRID_SNIPPET,
            },
          ],
          note: "无需外部 Embedding API、无需 GPU，团队任何成员在同一提交下得到完全一致的结果。",
        },
      },
    ],
    adoption: {
      eyebrow: "三步接入",
      title: "3 步用本机 GraphRAG 替代脆弱的切片向量方案",
      description:
        "卸掉 Docker 向量库与外部 API Key，一份本机 SQLite/FTS5 索引即可服务全部编码助手。",
      theme: "dark",
      steps: [
        {
          num: "步骤 01",
          title: "安装 RemGraph 并构建本机图谱",
          description: "安装单个 Rust 二进制并在 .rem-graph/ 下解析 38 种语言，零容器依赖。",
          codeTitle: "安装与初始化",
          code: STEP_1_CMD,
        },
        {
          num: "步骤 02",
          title: "补充 Terms 并体验混合检索",
          description: "在 .rem-graph/terms.json 中记录业务短语，现场对比语义检索与图谱展开效果。",
          codeTitle: "Terms 与混合查询",
          code: STEP_2_CMD,
        },
        {
          num: "步骤 03",
          title: "接入 MCP 并开启流程校验",
          description:
            "为 Claude Code、Cursor、Codex、OpenCode 写入 MCP 配置并在 CI 中启用 flows check。",
          codeTitle: "接入 MCP 与 CI 流程校验",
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
          title: "RemGraph 对比云端代码索引",
          desc: "对比源码上传、多租户同步延迟与 100% 离线本机图谱及 Layer-Lens 分支隔离。",
          cta: "查看对比 →",
          href: "/compare/cloud-indexers",
        },
        {
          tag: "方案对比",
          title: "RemGraph 对比 Sourcegraph / SCIP",
          desc: "看零编译 tree-sitter + Layer-Lens 如何对比依赖 CI 编译导出的 .scip 快照体系。",
          cta: "查看对比 →",
          href: "/compare/scip",
        },
      ],
    },
    faq: {
      eyebrow: "常见问题",
      title: "关于确定性 GraphRAG 与纯向量 RAG 的疑问",
      items: [
        {
          question: "RemGraph 本身支持语义搜索吗？",
          answer:
            "支持。RemGraph 将 BM25/FTS5、Terms Gate 与可选的 32 MB 离线静态词向量模型（potion-code-16M-v2）结合，通过 rem-graph semantic 与 rem_graph_semantic 提供语义检索；不同之处在于向量只负责找入口，真正的 callers、callees 与影响面一律来自真实 AST 调用图。",
        },
        {
          question: "为什么纯向量 RAG 在重构时容易漏掉调用方？",
          answer:
            "因为调用方往往位于不同模块、使用不同变量名或经由中间层封装。向量相似度只能衡量文本表面是否接近，无法感知代码里的真实调用与导入边。",
        },
        {
          question: "运行 RemGraph 需要 GPU 或 Docker 向量数据库吗？",
          answer:
            "完全不需要。RemGraph 是单个 MIT 开源 Rust 二进制，内置 SQLite/FTS5，连可选 32 MB 词向量模型也直接在本地 CPU 运行，守护进程内存稳定在 70–525 MiB。",
        },
        {
          question: "如何保证不同成员和 CI 得到完全一致的检索结果？",
          answer:
            "Terms（.rem-graph/terms.json）与 Flows 都是随仓库提交的纯 JSON，AST 提取、FTS5 与图遍历全程 0 LLM、100% 确定性，同一提交下任何机器输出一致。",
        },
      ],
    },
    cta: {
      eyebrow: "确定性代码 GRAPHRAG",
      title: "把编码助手从近似文本切片升级到可验证代码图谱。",
      subtitle: "几秒钟安装 RemGraph——100% 本机、MIT 开源、零外部向量 API。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "查看 GraphRAG 方案", href: "/graphrag" },
    },
  },

  vi: {
    slug: "compare/vector-rag",
    hero: {
      eyebrow: "REMGRAPH SO VỚI RAG CHỈ DÙNG VECTOR",
      title: "Vector tìm đoạn văn bản gần giống. Refactor cần cạnh gọi hàm có thật.",
      subtitle:
        "Các đường ống RAG cắt khúc và nhúng vector thường cắt ngang thân hàm, đoán láng giềng gần nhất bằng cosine và bỏ sót caller gián tiếp. RemGraph kết hợp Terms Gate xác định (17% → 96%), embedding ngoại tuyến 32 MB tùy chọn và đồ thị gọi AST SQLite/FTS5 trong 9 ms p50 với 0 lần gọi LLM.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Xem bảng so sánh chi tiết", href: "#comparison-matrix" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "compare-vector-rag",
        alt: "Sơ đồ động đối chiếu RAG chỉ dùng vector cắt khúc theo độ tương đồng cosine với RemGraph GraphRAG kết hợp Terms Gate, embedding 32 MB ngoại tuyến và đồ thị gọi AST 9 ms p50",
        caption:
          "Cắt khúc xác suất theo cosine so với GraphRAG xác định dùng cạnh gọi AST có thật (9 ms p50 · 0 LLM).",
      },
    },
    stats: [
      { value: "17% → 96%", label: "Tỉ lệ trúng explore nhờ Terms Gate" },
      { value: "32 MB", label: "Mô hình ngoại tuyến tùy chọn (potion-code-16M-v2)" },
      { value: "9 ms p50", label: "Độ trễ callers & impact xác định" },
      { value: "0 LLM", label: "Không API key embedding · không phí token" },
    ],
    matrix: {
      eyebrow: "MA TRẬN ĐỐI CHIẾU KỸ THUẬT",
      title: "RemGraph vs Vector-only Code RAG",
      description:
        "Vì sao tìm kiếm độ tương đồng văn bản đơn thuần thất bại ở bài toán cấu trúc mã — và cách RemGraph kết hợp tìm kiếm ngữ nghĩa với đồ thị xác định.",
      scrollHint: "Vuốt ngang để xem đầy đủ bảng so sánh →",
      criterionColLabel: "Tiêu chí",
      remgraphColLabel: "RemGraph (Đồ thị + Lai)",
      alternativeColLabel: "RAG chỉ dùng vector",
      rows: [
        {
          criterion: "Callers & impact nhiều bước",
          criterionHint: "Truy vết phụ thuộc bắc cầu xuyên file",
          remgraph: {
            status: "yes",
            summary: "Đồ thị gọi/import AST chính xác 9 ms p50",
            detail:
              "Duyệt cạnh vào/ra đã xác thực trên 38 trình trích xuất qua callers, callees và impact --depth N — không đoán từ độ giống văn bản.",
          },
          alternative: {
            status: "no",
            summary: "Không có cạnh gọi cấu trúc",
            detail:
              "Cosine top-k trả về các đoạn có từ ngữ gần nhau (comment, mock, test) nhưng bỏ sót caller gián tiếp khác tên gọi.",
          },
        },
        {
          criterion: "Tách nhánh / Git Worktree",
          criterionHint: "Chuyển nhánh git hoặc chạy nhiều worktree song song",
          remgraph: {
            status: "yes",
            summary: "Layer-Lens: delta 8.1 s / 3.0 MiB",
            detail:
              "Một index SQLite/FTS5 dùng chung trên main phục vụ mọi worktree song song với lớp delta MVCC nhỏ hơn 980× so với nhân bản.",
          },
          alternative: {
            status: "no",
            summary: "Chunk lỗi thời hoặc phải re-embed toàn nhánh",
            detail:
              "Cơ sở dữ liệu vector thường chỉ lập index nhánh mặc định; tách worktree đòi hỏi nhân bản collection và chạy lại embedding.",
          },
        },
        {
          criterion: "Từ vựng nghiệp vụ (Terms Gate)",
          criterionHint: "Ánh xạ xác định cụm từ đội ngũ tới symbol",
          remgraph: {
            status: "yes",
            summary: "Terms lưu Git nâng tỉ lệ trúng 17% → 96%",
            detail:
              "Tệp .rem-graph/terms.json do đội ngũ duy trì khóa chính xác symbol neo cho cụm từ nghiệp vụ trước khi xếp hạng lai.",
          },
          alternative: {
            status: "partial",
            summary: "Xấp xỉ xác suất qua embedding",
            detail:
              "Mô hình nhúng phổ quát dễ nhầm thuật ngữ nghiệp vụ nội bộ với tên thư viện phổ thông, trả top-k thiếu ổn định.",
          },
        },
        {
          criterion: "Kiểm chứng lệch luồng (Flow drift)",
          criterionHint: "Kiểm tra chuỗi thực thi nhiều bước trên CI",
          remgraph: {
            status: "yes",
            summary: "Tích hợp flows show & cổng CI flows check",
            detail:
              "Hiển thị bằng chứng gọi thực tế giữa các bước [entry] → [logic] → [storage] bằng flows show và chặn bước thiếu hoặc nhập nhằng trong CI với flows check.",
          },
          alternative: {
            status: "no",
            summary: "Không thể chứng minh hay bác bỏ chuỗi gọi",
            detail:
              "Kho vector không có khái niệm cạnh gọi có hướng hay cổng kiểm chứng kiến trúc.",
          },
        },
        {
          criterion: "Quyền riêng tư cục bộ / ngoại tuyến",
          criterionHint: "Không API key, không gửi mã lên đám mây",
          remgraph: {
            status: "yes",
            summary: "100% cục bộ · mô hình 32 MB · 0 LLM",
            detail:
              "Tìm kiếm ngữ nghĩa tùy chọn chạy potion-code-16M-v2 trực tiếp trên CPU cục bộ, không gọi HTTP ra ngoài.",
          },
          alternative: {
            status: "partial",
            summary: "Thường cần API embedding đám mây hoặc GPU",
            detail:
              "Dùng API đám mây buộc phải gửi mã nguồn ra ngoài; tự vận hành mô hình neural lại tốn GPU và RAM đáng kể.",
          },
        },
        {
          criterion: "Chi phí token cho coding agents",
          criterionHint: "Tỉ lệ tín hiệu / nhiễu trong ngữ cảnh trả về",
          remgraph: {
            status: "yes",
            summary: "Ranh giới symbol chính xác + chuỗi gọi thật",
            detail:
              "Trả trọn vẹn định nghĩa hàm/lớp và caller đã xác thực thay vì nhồi nhiều cửa sổ văn bản chồng lấp.",
          },
          alternative: {
            status: "no",
            summary: "Đoạn cắt chồng lấp & top-k nhiều nhiễu",
            detail:
              "Cắt theo độ dài cố định dễ xén đứt thân hàm và làm phình cửa sổ prompt bằng mã lặp tương tự.",
          },
        },
        {
          criterion: "Khởi động lạnh & mức RAM",
          criterionHint: "Chạy thường trực trên laptop lập trình viên",
          remgraph: {
            status: "yes",
            summary: "Một binary · daemon 70–525 MiB RAM",
            detail:
              "Không cần container Docker vector DB, không cần môi trường Python hay GPU — chỉ một binary Rust MIT dùng SQLite/FTS5.",
          },
          alternative: {
            status: "no",
            summary: "Cần máy chủ vector DB + dịch vụ embedding riêng",
            detail:
              "Phải vận hành thêm cơ sở dữ liệu vector, worker cắt chunk và máy chủ embedding trên máy dev hoặc runner CI.",
          },
        },
      ],
      footnote:
        "Số đo AS-BUILT của RemGraph: tỉ lệ trúng Terms Gate 17% → 96%, callers/impact 9 ms p50, delta Layer-Lens 8.1 s / 3.0 MiB, mô hình tĩnh ngoại tuyến 32 MB, RAM daemon 70–525 MiB.",
    },
    splits: [
      {
        eyebrow: "NGỮ NGHĨA TÌM NEO + ĐỒ THỊ XÁC ĐỊNH",
        title: "Dùng vector ngoại tuyến để tìm điểm bắt đầu, không bao giờ để đoán kiến trúc.",
        description:
          "RemGraph tích hợp sẵn tìm kiếm ngữ nghĩa cục bộ tùy chọn (rem-graph semantic / rem_graph_semantic) dùng mô hình CPU 32 MB (potion-code-16M-v2). Vector giúp định vị điểm khởi đầu khi bạn chưa biết tên hàm — sau đó đồ thị gọi tree-sitter tiếp quản để mọi bước caller và blast radius đều 100% có thật.",
        bullets: [
          "Terms Gate giải cụm từ đội ngũ trước tiên (nâng tỉ lệ trúng từ 17% lên 96%).",
          "BM25/FTS5 + embedding tĩnh ngoại tuyến 32 MB xử lý câu hỏi tự nhiên không cần API đám mây.",
          "Duyệt cạnh AST xác thực thay vì nhồi 20 chunk xấp xỉ vào prompt của coding agent.",
        ],
        pills: ["Terms Gate", "BM25 / FTS5", "Mô hình 32 MB ngoại tuyến", "Cạnh AST xác thực"],
        cta: { label: "Khám phá Code GraphRAG xác định →", href: "/graphrag" },
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "hybrid-flow",
              title: "Đường ống Code GraphRAG xác định 3 chặng",
              code: HYBRID_SNIPPET,
            },
          ],
          note: "Không API embedding ngoài, không yêu cầu GPU và tái lập cùng một kết quả trên mọi máy trong đội ngũ.",
        },
      },
    ],
    adoption: {
      eyebrow: "ÁP DỤNG TRONG 3 BƯỚC",
      title: "Thay RAG cắt khúc mong manh bằng GraphRAG cục bộ trong 3 bước",
      description:
        "Bỏ stack Docker vector DB và API key ngoài. Lập index một lần vào SQLite/FTS5 để cấp ngữ cảnh cho mọi agent.",
      theme: "dark",
      steps: [
        {
          num: "BƯỚC 01",
          title: "Cài RemGraph & tạo đồ thị cục bộ",
          description:
            "Cài một binary Rust duy nhất và phân tích 38 ngôn ngữ vào .rem-graph/ không cần container.",
          codeTitle: "Cài đặt & khởi tạo",
          code: STEP_1_CMD,
        },
        {
          num: "BƯỚC 02",
          title: "Nạp Terms & thử tìm kiếm lai",
          description:
            "Thêm cụm từ nghiệp vụ vào .rem-graph/terms.json và so sánh trực tiếp tìm kiếm ngữ nghĩa + mở rộng đồ thị.",
          codeTitle: "Terms & truy vấn lai",
          code: STEP_2_CMD,
        },
        {
          num: "BƯỚC 03",
          title: "Gắn MCP & bật kiểm tra luồng CI",
          description:
            "Kết nối công cụ MCP cho Claude Code, Cursor, Codex hoặc OpenCode và chạy flows check trong CI.",
          codeTitle: "Gắn MCP & flows CI",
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
          title: "RemGraph vs Cloud Code Indexers",
          desc: "So sánh tải mã lên đám mây và độ trễ đồng bộ với index air-gapped 100% cục bộ + Layer-Lens.",
          cta: "Đọc so sánh →",
          href: "/compare/cloud-indexers",
        },
        {
          tag: "SO SÁNH",
          title: "RemGraph vs Sourcegraph / SCIP",
          desc: "Xem tree-sitter không cần build + Layer-Lens khác biệt thế nào với đường ống dump .scip trên CI.",
          cta: "Đọc so sánh →",
          href: "/compare/scip",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP",
      title: "Thắc mắc về GraphRAG xác định so với Vector-only RAG",
      items: [
        {
          question: "RemGraph có hỗ trợ tìm kiếm ngữ nghĩa không?",
          answer:
            "Có. RemGraph kết hợp BM25/FTS5 và Terms Gate với mô hình embedding tĩnh ngoại tuyến 32 MB tùy chọn (potion-code-16M-v2) qua rem-graph semantic và rem_graph_semantic. Điểm khác biệt là vector chỉ dùng để tìm symbol neo, còn callers, callees và impact luôn lấy từ đồ thị AST xác thực.",
        },
        {
          question: "Vì sao RAG chỉ dùng vector hay bỏ sót caller khi refactor?",
          answer:
            "Vì caller thường đặt tên biến khác, đi qua lớp trung gian hoặc nằm ở module có từ vựng khác hẳn. Độ tương đồng vector chỉ đo sự giống nhau bề mặt văn bản chứ không biết cạnh gọi/import thực tế trong AST.",
        },
        {
          question: "Chạy RemGraph có cần GPU hay container vector DB không?",
          answer:
            "Không. RemGraph là một binary Rust MIT độc lập dùng SQLite/FTS5 tích hợp, chạy cả mô hình tĩnh 32 MB trực tiếp trên CPU trong mức RAM daemon 70–525 MiB.",
        },
        {
          question: "Làm sao đảm bảo đồng đội và CI nhận kết quả giống hệt nhau?",
          answer:
            "Terms (.rem-graph/terms.json) và Flows là tệp JSON lưu trong Git, còn trích xuất AST, FTS5 và duyệt đồ thị hoàn toàn xác định với 0 lần gọi LLM nên mọi máy cho kết quả giống nhau trên cùng commit.",
        },
      ],
    },
    cta: {
      eyebrow: "CODE GRAPHRAG XÁC ĐỊNH",
      title: "Nâng cấp coding agent từ đoạn cắt xấp xỉ lên đồ thị mã có kiểm chứng.",
      subtitle:
        "Cài đặt RemGraph trong vài giây — 100% cục bộ, giấy phép MIT, không cần API embedding ngoài.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Khám phá luồng GraphRAG", href: "/graphrag" },
    },
  },
};
