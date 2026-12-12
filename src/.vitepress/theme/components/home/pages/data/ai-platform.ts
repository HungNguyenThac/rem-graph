import type { LocalizedProductPage } from "../product-types";

const AI_PLATFORM_MCP_CLI = `# 1. Index repository & inspect domain term conventions
rem-graph init .
rem-graph terms guide

# 2. Wire MCP for Claude Code, Cursor, Codex, or OpenCode
rem-graph install

# 3. Deterministic agent queries (same graph in CLI & MCP)
rem-graph explore "checkout validation" --max-files 8
rem-graph callers apply_discount --limit 20
rem-graph impact apply_discount --depth 2`;

export const AI_PLATFORM_DATA: LocalizedProductPage = {
  en: {
    slug: "ai-platform",
    hero: {
      eyebrow: "CODE INTELLIGENCE PLATFORM FOR AI TEAMS",
      title: "The deterministic graph engine built for coding agents.",
      subtitle:
        "Give Claude Code, Cursor, Codex, OpenCode, and internal agent runners a single local code intelligence layer: Terms Gate domain grounding (17% → 96% hit rate), 38 tree-sitter extractors, 9 ms p50 graph traversal, and Layer-Lens branch isolation.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Explore Enterprise & Layer-Lens", href: "/enterprise" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "agentic-mcp-worktrees",
        alt: "RemGraph AI Platform architecture connecting multiple coding agents over MCP to one deterministic local SQLite/FTS5 graph",
        caption:
          "One local MCP + CLI graph backend serving 15+ coding agents with deterministic symbols, call edges, terms, and flows.",
      },
    },
    stats: [
      { value: "17% → 96%", label: "First-shot domain hit rate via Terms Gate" },
      { value: "15+ agents", label: "Connected over standard MCP stdio / HTTP" },
      { value: "38 languages", label: "Tree-sitter extractors + Godot audit" },
      { value: "9 ms p50", label: "Local explore latency on SQLite/FTS5" },
    ],
    splits: [
      {
        eyebrow: "GROUNDED AGENT RETRIEVAL",
        title: "Replace blind grep loops with verified code structure",
        description:
          "Coding agents burn context windows running repetitive text searches and reading full files. RemGraph exposes exact symbol definitions, callers, callees, impact radii, and domain terms in compact MCP payloads.",
        bullets: [
          "Terms Gate maps product vocabulary to canonical code symbols before search runs, lifting hit rate from 17% to 96%.",
          "Hybrid BM25/FTS5 plus optional 32 MB offline static embeddings — zero API keys or external embedding endpoints.",
          "1:1 CLI and MCP equivalence means engineers can reproduce and debug any agent query from their terminal.",
          "Structured impact and callers output trims wasted context tokens before edits happen.",
        ],
        cta: { label: "See Deterministic GraphRAG →", href: "/graphrag" },
        theme: "light",
        visual: {
          kind: "flow",
          diagram: "graphrag-pipeline",
          alt: "Deterministic Code GraphRAG pipeline combining Terms Gate, hybrid FTS5 search, and exact graph traversal",
          caption:
            "Terms Gate + FTS5/hybrid retrieval + exact call-graph traversal — 100% local, zero LLM re-ranking.",
        },
      },
      {
        eyebrow: "SHARED PROJECT MEMORY & WORKTREES",
        title: "Persistent git-tracked memory plus branch-isolated execution",
        description:
          "Pair git-tracked Terms and Business Flows with Layer-Lens multi-worktree isolation so multiple autonomous agents can plan, refactor, and verify in parallel without stepping on each other.",
        bullets: [
          "Business Flows document real end-to-end execution chains and validate automatically via rem-graph flows check.",
          "Layer-Lens attaches 3.0 MiB branch overlays in 8.1 s so every agent queries its own branch state.",
          "Browser Viewer gives engineering leads interactive Symbol, Flow, and Architecture maps over the exact same store.",
          "Zero telemetry and zero cloud dependency — safe for proprietary and regulated repositories.",
        ],
        cta: { label: "Explore Local AI Memory →", href: "/ai-memory" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "aip-mcp",
              title: "One-command agent setup & deterministic queries",
              code: AI_PLATFORM_MCP_CLI,
            },
          ],
          note: "Works identically over MCP stdio/HTTP and direct CLI invocation across Linux, macOS, and Windows.",
        },
      },
    ],
    cards: {
      eyebrow: "PLATFORM PILLARS",
      title: "Four capabilities in one local Rust binary",
      description:
        "No Docker Compose stack, no hosted SaaS sync, no separate graph database to administer.",
      theme: "light",
      cols: 2,
      items: [
        {
          tag: "RETRIEVAL",
          title: "Terms Gate + Hybrid Search",
          desc: "Map domain concepts to exact symbols with BM25/FTS5 and optional 32 MB offline static embeddings.",
        },
        {
          tag: "NAVIGATION",
          title: "Deterministic MCP Server",
          desc: "Expose explore, callers, callees, impact, flows, and terms to Claude Code, Cursor, Codex, OpenCode, and more.",
        },
        {
          tag: "ISOLATION",
          title: "Layer-Lens Multi-Worktree",
          desc: "Share one main index and attach 3.0 MiB branch-isolated delta layers in 8.1 s for parallel agent runs.",
        },
        {
          tag: "VERIFICATION",
          title: "CI Business Flow Gates",
          desc: "Verify documented execution flows against live symbols and call graphs on every pull request.",
        },
      ],
    },
    faq: {
      eyebrow: "FAQ",
      title: "AI Platform architecture questions",
      items: [
        {
          question: "Does RemGraph call an LLM to build or query the code graph?",
          answer:
            "No. Extraction uses tree-sitter parsers, storage uses local SQLite/FTS5, and queries are 100% deterministic. Your coding agent brings its own LLM while RemGraph supplies verified structural context.",
        },
        {
          question: "Which AI coding agents and editors work out of the box?",
          answer:
            "RemGraph integrates via MCP stdio/HTTP and CLI hooks with Claude Code, Cursor, Codex, OpenCode, GitHub Copilot, Zed, and any MCP-compatible agent harness.",
        },
        {
          question: "How is RemGraph different from vector-only code RAG?",
          answer:
            "Vector-only RAG splits code into fuzzy text chunks and misses multi-hop call chains. RemGraph indexes exact AST symbols and call/import/type edges so callers and impact queries are deterministic and complete.",
        },
      ],
    },
    cta: {
      eyebrow: "START BUILDING",
      title: "Give every coding agent a verified map of your codebase",
      subtitle:
        "Install in one command, connect via MCP, and scale across branches with Layer-Lens.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Compare with Vector RAG", href: "/compare/vector-rag" },
    },
  },

  zh: {
    slug: "ai-platform",
    hero: {
      eyebrow: "面向 AI 工程团队的代码智能平台",
      title: "专为编码助手打造的确定性代码图谱引擎。",
      subtitle:
        "为 Claude Code、Cursor、Codex、OpenCode 与自研 Agent 平台提供统一的本机代码智能底座：Terms Gate 领域术语网关（17% → 96% 命中率）、38 种 tree-sitter 提取器、9 ms p50 图谱遍历与 Layer-Lens 分支隔离。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "了解团队与 Layer-Lens", href: "/enterprise" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "agentic-mcp-worktrees",
        alt: "RemGraph AI 平台架构图：多个编码助手通过 MCP 连接同一本机确定性 SQLite/FTS5 图谱",
        caption:
          "一套本机 MCP + CLI 图谱后端，为 15+ 编码助手提供确定性的符号、调用边、术语与业务流上下文。",
      },
    },
    stats: [
      { value: "17% → 96%", label: "Terms Gate 带来的首轮领域查询命中率" },
      { value: "15+ 助手", label: "通过标准 MCP stdio / HTTP 无缝接入" },
      { value: "38 种语言", label: "Tree-sitter 提取器与 Godot 专项审计" },
      { value: "9 ms p50", label: "基于 SQLite/FTS5 的本机 explore 延迟" },
    ],
    splits: [
      {
        eyebrow: "可验证的 AGENT 检索层",
        title: "用精确代码结构替代盲目 grep 循环",
        description:
          "编码助手经常在重复文本搜索与整文件读取中耗尽上下文窗口。RemGraph 通过紧凑的 MCP 响应直接返回精确符号定义、调用方、被调用方、影响半径与领域术语。",
        bullets: [
          "Terms Gate 在检索前将业务词汇映射到规范代码符号，使首轮命中率从 17% 提升至 96%。",
          "结合 BM25/FTS5 与可选 32 MB 离线静态向量模型，无需 API Key 或外部向量服务。",
          "CLI 与 MCP 1:1 行为等价，工程师可在终端直接复现与调试任意 Agent 查询。",
          "结构化的 impact 与 callers 输出在修改代码前大幅减少无效 token 消耗。",
        ],
        cta: { label: "查看确定性 GraphRAG →", href: "/graphrag" },
        theme: "light",
        visual: {
          kind: "flow",
          diagram: "graphrag-pipeline",
          alt: "确定性代码 GraphRAG 流水线：Terms Gate + FTS5 混合检索 + 精确调用图遍历",
          caption: "Terms Gate + FTS5 混合检索 + 精确调用图遍历——100% 本机运行，零 LLM 重排开销。",
        },
      },
      {
        eyebrow: "共享项目记忆与多工作树隔离",
        title: "Git 托管的持久记忆与分支隔离并行执行",
        description:
          "将 Git 追踪的 Terms 与 Business Flows 与 Layer-Lens 多工作树隔离结合，让多个自治 Agent 并行规划、重构与验证而互不干扰。",
        bullets: [
          "Business Flows 记录真实端到端执行链路，并可通过 rem-graph flows check 自动校验。",
          "Layer-Lens 在 8.1 s 内挂载 3.0 MiB 分支增量层，确保每个 Agent 只看到当前分支视图。",
          "浏览器查看器基于同一底层存储提供交互式符号、业务流与架构地图。",
          "零遥测、零云端依赖，适用于私有与强合规代码仓。",
        ],
        cta: { label: "了解本机 AI 记忆 →", href: "/ai-memory" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            { id: "aip-mcp", title: "一键接入 Agent 与确定性查询", code: AI_PLATFORM_MCP_CLI },
          ],
          note: "在 Linux、macOS 与 Windows 上通过 MCP stdio/HTTP 或 CLI 直接运行，结果完全一致。",
        },
      },
    ],
    cards: {
      eyebrow: "平台四大支柱",
      title: "单一本机 Rust 二进制集成四项核心能力",
      description: "无需 Docker Compose 集群、无需托管云同步、无需额外运维图数据库。",
      theme: "light",
      cols: 2,
      items: [
        {
          tag: "检索",
          title: "Terms Gate + 混合检索",
          desc: "借助 BM25/FTS5 与可选 32 MB 离线静态向量模型，将领域概念准确映射到源码符号。",
        },
        {
          tag: "导航",
          title: "确定性 MCP 服务",
          desc: "向 Claude Code、Cursor、Codex、OpenCode 等工具暴露 explore、callers、callees、impact、flows 与 terms。",
        },
        {
          tag: "隔离",
          title: "Layer-Lens 多工作树",
          desc: "共享一份主干索引，8.1 s 挂载 3.0 MiB 分支增量层，支撑多 Agent 并行开发。",
        },
        {
          tag: "校验",
          title: "CI 业务流门禁",
          desc: "在每次 Pull Request 中自动核验已记录的业务执行流与实时调用图是否一致。",
        },
      ],
    },
    faq: {
      eyebrow: "常见问题",
      title: "AI 平台架构问答",
      items: [
        {
          question: "RemGraph 构建或查询图谱时会调用 LLM 吗？",
          answer:
            "不会。提取基于 tree-sitter，存储基于本机 SQLite/FTS5，查询 100% 确定性。编码助手使用自身的 LLM，而 RemGraph 提供经过验证的结构化代码上下文。",
        },
        {
          question: "开箱支持哪些 AI 编码助手与编辑器？",
          answer:
            "通过 MCP stdio/HTTP 与 CLI 钩子支持 Claude Code、Cursor、Codex、OpenCode、GitHub Copilot、Zed 以及任意兼容 MCP 的 Agent 框架。",
        },
        {
          question: "RemGraph 与纯向量代码 RAG 有何本质区别？",
          answer:
            "纯向量 RAG 将代码切分为模糊文本块，容易遗漏多跳调用链。RemGraph 索引精确 AST 符号与调用/导入/类型边，使 callers 与 impact 查询完整且可复现。",
        },
      ],
    },
    cta: {
      eyebrow: "立即开始",
      title: "为每个编码助手配备可验证的代码库地图",
      subtitle: "一条命令安装，通过 MCP 接入，并借助 Layer-Lens 扩展至并行分支。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "对比纯向量 RAG", href: "/compare/vector-rag" },
    },
  },

  vi: {
    slug: "ai-platform",
    hero: {
      eyebrow: "NỀN TẢNG CODE INTELLIGENCE CHO ĐỘI NGŨ AI",
      title: "Động cơ đồ thị xác định xây dựng cho coding agent.",
      subtitle:
        "Cung cấp cho Claude Code, Cursor, Codex, OpenCode và hệ thống agent nội bộ một lớp hiểu mã cục bộ duy nhất: Terms Gate (tỉ lệ trúng 17% → 96%), 38 bộ trích xuất tree-sitter, duyệt đồ thị 9 ms p50 và tách nhánh Layer-Lens.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Khám phá Enterprise & Layer-Lens", href: "/enterprise" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "agentic-mcp-worktrees",
        alt: "Kiến trúc nền tảng AI RemGraph kết nối nhiều coding agent qua MCP tới một đồ thị SQLite/FTS5 cục bộ xác định",
        caption:
          "Một backend đồ thị MCP + CLI cục bộ phục vụ 15+ coding agent với symbol, cạnh gọi, terms và flows xác định.",
      },
    },
    stats: [
      { value: "17% → 96%", label: "Tỉ lệ trúng lượt đầu nhờ Terms Gate" },
      { value: "15+ agent", label: "Kết nối qua chuẩn MCP stdio / HTTP" },
      { value: "38 ngôn ngữ", label: "Bộ trích xuất Tree-sitter + kiểm tra Godot" },
      { value: "9 ms p50", label: "Độ trễ explore cục bộ trên SQLite/FTS5" },
    ],
    splits: [
      {
        eyebrow: "TRUY XUẤT CÓ CĂN CỨ CHO AGENT",
        title: "Thay thế vòng lặp grep mù bằng cấu trúc mã đã xác minh",
        description:
          "Coding agent thường đốt cạn cửa sổ ngữ cảnh cho các lần tìm kiếm văn bản lặp lại và đọc cả tệp lớn. RemGraph trả về định nghĩa symbol, callers, callees, phạm vi ảnh hưởng và thuật ngữ miền trong payload MCP gọn nhẹ.",
        bullets: [
          "Terms Gate ánh xạ từ vựng sản phẩm tới symbol mã nguồn trước khi tìm kiếm, nâng tỉ lệ trúng từ 17% lên 96%.",
          "Kết hợp BM25/FTS5 và mô hình nhúng tĩnh 32 MB ngoại tuyến tùy chọn — không cần API key.",
          "Tương đương 1:1 giữa CLI và MCP giúp kỹ sư tái lập và gỡ lỗi mọi truy vấn của agent ngay trên terminal.",
          "Kết quả impact và callers có cấu trúc giúp cắt giảm token thừa trước khi chỉnh sửa mã.",
        ],
        cta: { label: "Xem Deterministic GraphRAG →", href: "/graphrag" },
        theme: "light",
        visual: {
          kind: "flow",
          diagram: "graphrag-pipeline",
          alt: "Quy trình Deterministic Code GraphRAG kết hợp Terms Gate, tìm kiếm FTS5 và duyệt đồ thị gọi chính xác",
          caption:
            "Terms Gate + tìm kiếm FTS5/hybrid + duyệt đồ thị gọi chính xác — 100% cục bộ, không tốn LLM re-ranking.",
        },
      },
      {
        eyebrow: "BỘ NHỚ DỰ ÁN CHUNG & WORKTREE",
        title: "Bộ nhớ lưu trong git kết hợp thực thi tách nhánh",
        description:
          "Kết hợp Terms và Business Flows theo dõi bằng git với cơ chế tách đa worktree Layer-Lens để nhiều agent tự trị cùng lập kế hoạch, tái cấu trúc và kiểm chứng song song mà không giẫm chân nhau.",
        bullets: [
          "Business Flows ghi lại chuỗi thực thi đầu-cuối thực tế và tự động kiểm tra qua rem-graph flows check.",
          "Layer-Lens gắn lớp overlay 3.0 MiB trong 8.1 s giúp mỗi agent truy vấn đúng trạng thái nhánh của mình.",
          "Browser Viewer mang lại bản đồ Symbol, Flow và Kiến trúc trực quan trên cùng kho dữ liệu.",
          "Không telemetry, không phụ thuộc đám mây — an toàn cho kho mã độc quyền và có quy định tuân thủ.",
        ],
        cta: { label: "Khám phá Bộ nhớ AI cục bộ →", href: "/ai-memory" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "aip-mcp",
              title: "Thiết lập agent một lệnh & truy vấn xác định",
              code: AI_PLATFORM_MCP_CLI,
            },
          ],
          note: "Hoạt động đồng nhất qua MCP stdio/HTTP và CLI trực tiếp trên Linux, macOS và Windows.",
        },
      },
    ],
    cards: {
      eyebrow: "TRỤ CỘT NỀN TẢNG",
      title: "Bốn năng lực trong một tệp nhị phân Rust cục bộ",
      description:
        "Không cụm Docker Compose, không đồng bộ SaaS, không cơ sở dữ liệu đồ thị riêng phải vận hành.",
      theme: "light",
      cols: 2,
      items: [
        {
          tag: "TRUY XUẤT",
          title: "Terms Gate + Tìm kiếm lai",
          desc: "Ánh xạ khái niệm miền sang symbol chính xác bằng BM25/FTS5 và mô hình nhúng tĩnh 32 MB ngoại tuyến tùy chọn.",
        },
        {
          tag: "ĐIỀU HƯỚNG",
          title: "Máy chủ MCP xác định",
          desc: "Cung cấp explore, callers, callees, impact, flows và terms cho Claude Code, Cursor, Codex, OpenCode và nhiều agent khác.",
        },
        {
          tag: "CÔ LẬP",
          title: "Layer-Lens đa Worktree",
          desc: "Dùng chung một chỉ mục main và gắn lớp delta tách nhánh 3.0 MiB trong 8.1 s cho các phiên agent song song.",
        },
        {
          tag: "XÁC MINH",
          title: "Cổng CI Business Flow",
          desc: "Xác minh các luồng nghiệp vụ đã tài liệu hóa khớp với symbol và đồ thị gọi thực tế trên từng pull request.",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP",
      title: "Giải đáp về kiến trúc nền tảng AI",
      items: [
        {
          question: "RemGraph có gọi LLM khi xây dựng hoặc truy vấn đồ thị không?",
          answer:
            "Không. Việc trích xuất dùng tree-sitter, lưu trữ bằng SQLite/FTS5 cục bộ và truy vấn xác định 100%. Coding agent dùng LLM của chính nó trong khi RemGraph cấp ngữ cảnh cấu trúc đã kiểm chứng.",
        },
        {
          question: "Những AI coding agent và trình soạn thảo nào được hỗ trợ sẵn?",
          answer:
            "RemGraph tích hợp qua MCP stdio/HTTP và CLI hooks với Claude Code, Cursor, Codex, OpenCode, GitHub Copilot, Zed và bất kỳ harness nào tương thích MCP.",
        },
        {
          question: "RemGraph khác gì với Code RAG chỉ dùng vector?",
          answer:
            "Vector-only RAG cắt mã thành các đoạn văn bản mờ và hay bỏ sót chuỗi gọi nhiều tầng. RemGraph đánh chỉ mục symbol AST và cạnh gọi/import/kiểu chính xác nên callers và impact đầy đủ, xác định.",
        },
      ],
    },
    cta: {
      eyebrow: "BẮT ĐẦU NGAY",
      title: "Trang bị bản đồ mã nguồn đã xác minh cho mọi coding agent",
      subtitle: "Cài đặt bằng một lệnh, kết nối qua MCP và mở rộng đa nhánh với Layer-Lens.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "So sánh với Vector RAG", href: "/compare/vector-rag" },
    },
  },
};
