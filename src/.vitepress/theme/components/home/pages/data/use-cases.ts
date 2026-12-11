import type { HomeLocale } from "../data";
import type { ProductCta } from "../product-types";

export type UseCaseCategoryId =
  | "all"
  | "ai-agents"
  | "architecture"
  | "multi-worktree"
  | "ci-audits";

export interface UseCaseHubCard {
  id: string;
  num: string;
  icon: string;
  badge: string;
  title: string;
  desc: string;
  metric: string;
  categories: Exclude<UseCaseCategoryId, "all">[];
  cta: string;
  href: string;
}

export interface UseCasesHubCopy {
  hero: {
    eyebrow: string;
    title: string;
    subtitle: string;
    primaryCta: ProductCta;
    secondaryCta: ProductCta;
    diagramAlt: string;
    diagramCaption: string;
  };
  stats: Array<{ value: string; label: string }>;
  directory: {
    eyebrow: string;
    title: string;
    subtitle: string;
    filterAriaLabel: string;
    countTemplate: string;
    categories: Array<{ id: UseCaseCategoryId; label: string }>;
    cards: UseCaseHubCard[];
  };
  cta: {
    eyebrow: string;
    title: string;
    subtitle: string;
    primaryCta: ProductCta;
    secondaryCta: ProductCta;
  };
}

export const USE_CASES_HUB_DATA: Record<HomeLocale, UseCasesHubCopy> = {
  en: {
    hero: {
      eyebrow: "REMGRAPH USE CASES HUB",
      title: "One local code graph. Every engineering & AI workflow.",
      subtitle:
        "Filter by workload to explore how teams use RemGraph for deterministic Code GraphRAG, Git-native project memory, 15+ MCP coding agents, multi-worktree isolation, and static CI & Godot audits.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Read Quick Start", href: "/docs/guide/quick-start" },
      diagramAlt: "RemGraph Codebase Knowledge Graph powering AI Agents, Architecture analysis, Multi-Worktree Layer-Lens, and CI & Godot Audits",
      diagramCaption: "38 language extractors + MVCC SQLite/FTS5 drive every use case from one local Rust binary.",
    },
    stats: [
      { value: "9 ms p50", label: "Callers & impact latency" },
      { value: "17% → 96%", label: "explore hit rate with Terms" },
      { value: "3.0 MiB", label: "Isolated Layer-Lens worktree delta" },
      { value: "38 Extractors", label: "100% local · 0 LLM calls" },
    ],
    directory: {
      eyebrow: "FILTER BY WORKFLOW",
      title: "Explore deterministic codebase workflows",
      subtitle: "Select a category to narrow down the workflows that fit your team and jump straight into each detailed architecture guide.",
      filterAriaLabel: "Filter use cases by category",
      countTemplate: "Showing {count} of {total} workflows",
      categories: [
        { id: "all", label: "All" },
        { id: "ai-agents", label: "AI Agents" },
        { id: "architecture", label: "Architecture" },
        { id: "multi-worktree", label: "Multi-Worktree" },
        { id: "ci-audits", label: "CI & Audits" },
      ],
      cards: [
        {
          id: "graphrag",
          num: "01",
          icon: "/icons/network.svg",
          badge: "AI AGENTS",
          title: "Deterministic Code GraphRAG",
          desc: "Pair Terms Gate, 32 MB offline embeddings (potion-code-16M-v2), and call-graph expansion to deliver verbatim code context in 1 round-trip.",
          metric: "9 ms p50 · 0 LLM",
          categories: ["ai-agents"],
          cta: "Explore GraphRAG →",
          href: "/graphrag",
        },
        {
          id: "ai-memory",
          num: "02",
          icon: "/icons/route.svg",
          badge: "PROJECT MEMORY",
          title: "Local Project Memory (Terms & Flows)",
          desc: "Commit domain vocabulary (.rem-graph/terms.toml) and live-verified business flows (.rem-graph/flows/*.toml) straight into Git with zero cloud egress.",
          metric: "17% → 96% hit rate",
          categories: ["ai-agents", "architecture", "ci-audits"],
          cta: "Explore AI Memory →",
          href: "/ai-memory",
        },
        {
          id: "agentic-ai",
          num: "03",
          icon: "/icons/identity.svg",
          badge: "MCP AGENTS",
          title: "Agentic Code Navigation via MCP",
          desc: "Connect 15+ coding agents to rem_graph_explore, rem_graph_node, rem_graph_flow, and rem_graph_callers across parallel Layer-Lens worktrees.",
          metric: "15+ Coding Agents",
          categories: ["ai-agents", "multi-worktree"],
          cta: "Explore Agentic AI →",
          href: "/agentic-ai",
        },
        {
          id: "knowledge-graph",
          num: "04",
          icon: "/icons/graph.svg",
          badge: "KNOWLEDGE GRAPH",
          title: "Codebase Knowledge Graph & Godot Audit",
          desc: "Extract symbols, calls, imports, inheritance, types, and static Godot scene/resource links across 38 extractors into MVCC SQLite/FTS5.",
          metric: "38 Extractors · v13",
          categories: ["architecture", "ci-audits"],
          cta: "Explore Knowledge Graph →",
          href: "/knowledge-graph",
        },
        {
          id: "layer-lens",
          num: "05",
          icon: "/icons/layer-lens.svg",
          badge: "MULTI-WORKTREE",
          title: "Branch-Isolated Multi-Worktree Overlays",
          desc: "Share one SQLite/FTS5 index on main across parallel git worktrees and agent branches at 3.0 MiB and 8.1 s per child layer.",
          metric: "980× smaller delta",
          categories: ["multi-worktree", "ai-agents"],
          cta: "Explore Layer-Lens →",
          href: "/layer-lens",
        },
        {
          id: "terms-search",
          num: "06",
          icon: "/icons/shield.svg",
          badge: "HYBRID SEARCH",
          title: "Terms Gate & Offline Semantic Search",
          desc: "Resolve multilingual product phrases deterministically with BM25/FTS5 and optional CPU-only static embeddings — zero API keys required.",
          metric: "4% → 71% top-5",
          categories: ["ai-agents", "architecture"],
          cta: "Explore Terms & Search →",
          href: "/search",
        },
        {
          id: "viewer-reviews",
          num: "07",
          icon: "/icons/viewer-ui.svg",
          badge: "VISUAL REVIEWS",
          title: "Interactive Architecture & Flow Reviews",
          desc: "Inspect Symbol call trails, Business Flow strips, Dead Code candidates, and dependency-layered Architecture Maps locally on 127.0.0.1.",
          metric: "7 local UI views",
          categories: ["architecture"],
          cta: "Explore Viewer UI →",
          href: "/viewer",
        },
        {
          id: "ci-gates",
          num: "08",
          icon: "/icons/box.svg",
          badge: "CI & AUDITS",
          title: "CI Drift, Import-Cycle & Blast-Radius Gates",
          desc: "Run REM_GRAPH_NO_DAEMON=1 in CI to verify terms, flows, import cycles, and test targets affected by a pull request in seconds.",
          metric: "Deterministic exit 0/1",
          categories: ["ci-audits"],
          cta: "Explore CLI & MCP Tools →",
          href: "/tools",
        },
      ],
    },
    cta: {
      eyebrow: "ONE BINARY. EVERY WORKFLOW.",
      title: "Index your repository once and unlock every use case",
      subtitle: "MIT-licensed native Rust binary with bundled SQLite/FTS5, 38 extractors, Layer-Lens, and MCP — ready in under two minutes.",
      primaryCta: { label: "Install RemGraph →", href: "/download" },
      secondaryCta: { label: "Explore RemGraph Engine", href: "/engine" },
    },
  },

  zh: {
    hero: {
      eyebrow: "REMGRAPH 应用场景中心",
      title: "一份本机代码图谱，驱动全部研发与 AI 工作流。",
      subtitle:
        "按类别筛选，深入了解工程团队如何使用 RemGraph 实现确定性代码 GraphRAG、Git 原生项目记忆、15+ MCP 编码助手导航、多工作树隔离以及静态 CI 与 Godot 审计。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "阅读快速上手", href: "/docs/guide/quick-start" },
      diagramAlt: "RemGraph 代码库知识图谱统一赋能 AI 编码助手、架构分析、多工作树 Layer-Lens 与 CI 审计",
      diagramCaption: "38 种语言解析器 + MVCC SQLite/FTS5，由单个本机 Rust 二进制驱动全部场景。",
    },
    stats: [
      { value: "9 ms p50", label: "callers 与 impact 查询延迟" },
      { value: "17% → 96%", label: "启用 Terms 后 explore 命中率" },
      { value: "3.0 MiB", label: "单个隔离 Layer-Lens 工作树增量" },
      { value: "38 解析器", label: "100% 本机运行 · 零 LLM 调用" },
    ],
    directory: {
      eyebrow: "按场景类别筛选",
      title: "探索确定性代码智能工作流",
      subtitle: "选择分类快速定位适合你团队的工作流，直达对应深度架构方案页。",
      filterAriaLabel: "按分类筛选应用场景",
      countTemplate: "当前显示 {count} / {total} 个应用场景",
      categories: [
        { id: "all", label: "全部" },
        { id: "ai-agents", label: "AI 编码助手" },
        { id: "architecture", label: "架构分析" },
        { id: "multi-worktree", label: "多工作树" },
        { id: "ci-audits", label: "CI 与审计" },
      ],
      cards: [
        {
          id: "graphrag",
          num: "01",
          icon: "/icons/network.svg",
          badge: "AI 编码助手",
          title: "确定性代码 GraphRAG",
          desc: "融合 Terms Gate、32 MB 离线词向量（potion-code-16M-v2）与调用图扩展，单次往返返回原文代码上下文。",
          metric: "9 ms p50 · 0 LLM",
          categories: ["ai-agents"],
          cta: "查看 GraphRAG →",
          href: "/graphrag",
        },
        {
          id: "ai-memory",
          num: "02",
          icon: "/icons/route.svg",
          badge: "项目记忆",
          title: "本机项目记忆（Terms 与 Flows）",
          desc: "将业务词表（.rem-graph/terms.toml）与实时可验业务流程（.rem-graph/flows/*.toml）存入 Git，100% 本机零外传。",
          metric: "17% → 96% 命中率",
          categories: ["ai-agents", "architecture", "ci-audits"],
          cta: "查看 AI Memory →",
          href: "/ai-memory",
        },
        {
          id: "agentic-ai",
          num: "03",
          icon: "/icons/identity.svg",
          badge: "MCP 助手",
          title: "基于 MCP 的智能体代码导航",
          desc: "为 15+ 编码助手接入 rem_graph_explore、rem_graph_node、rem_graph_flow 与 rem_graph_callers，并支持并行工作树隔离。",
          metric: "15+ 编码助手",
          categories: ["ai-agents", "multi-worktree"],
          cta: "查看 Agentic AI →",
          href: "/agentic-ai",
        },
        {
          id: "knowledge-graph",
          num: "04",
          icon: "/icons/graph.svg",
          badge: "知识图谱",
          title: "代码库知识图谱与 Godot 审计",
          desc: "用 38 种解析器提取符号、调用、导入、继承、类型与 Godot 静态场景/资源引用，存入 MVCC SQLite/FTS5。",
          metric: "38 解析器 · v13",
          categories: ["architecture", "ci-audits"],
          cta: "查看知识图谱 →",
          href: "/knowledge-graph",
        },
        {
          id: "layer-lens",
          num: "05",
          icon: "/icons/layer-lens.svg",
          badge: "多工作树",
          title: "分支隔离的多工作树增量层",
          desc: "并行 Git worktree 与多 Agent 分支共享 main 基础索引，每个子层仅 3.0 MiB、8.1 s 即可建立。",
          metric: "体积缩减 980×",
          categories: ["multi-worktree", "ai-agents"],
          cta: "查看 Layer-Lens →",
          href: "/layer-lens",
        },
        {
          id: "terms-search",
          num: "06",
          icon: "/icons/shield.svg",
          badge: "混合检索",
          title: "Terms Gate 与离线语义检索",
          desc: "用多语言术语网关、BM25/FTS5 与可选纯 CPU 静态词向量精准锚定业务短语，无需任何 API Key。",
          metric: "4% → 71% top-5",
          categories: ["ai-agents", "architecture"],
          cta: "查看 Terms 与检索 →",
          href: "/search",
        },
        {
          id: "viewer-reviews",
          num: "07",
          icon: "/icons/viewer-ui.svg",
          badge: "可视化评审",
          title: "交互式架构与流程评审",
          desc: "在本机 127.0.0.1 上直读索引，交互式浏览符号调用轨迹、业务流程条带、死代码与依赖分层架构地图。",
          metric: "7 个本机 UI 视图",
          categories: ["architecture"],
          cta: "体验浏览器查看器 →",
          href: "/viewer",
        },
        {
          id: "ci-gates",
          num: "08",
          icon: "/icons/box.svg",
          badge: "CI 与审计",
          title: "CI 流程漂移、循环依赖与影响面门禁",
          desc: "在 CI 中以 REM_GRAPH_NO_DAEMON=1 秒级校验 terms、flows、循环导入并精准筛选受 PR 影响的测试集。",
          metric: "确定性退出码 0/1",
          categories: ["ci-audits"],
          cta: "查看 CLI 与 MCP 工具 →",
          href: "/tools",
        },
      ],
    },
    cta: {
      eyebrow: "单二进制覆盖全场景",
      title: "一次索引你的仓库，解锁全部研发工作流",
      subtitle: "MIT 开源原生 Rust 二进制，内置 SQLite/FTS5、38 种解析器、Layer-Lens 与 MCP，两分钟即可上手。",
      primaryCta: { label: "下载安装 RemGraph →", href: "/download" },
      secondaryCta: { label: "了解 RemGraph 引擎", href: "/engine" },
    },
  },

  vi: {
    hero: {
      eyebrow: "TRUNG TÂM TÌNH HUỐNG SỬ DỤNG REMGRAPH",
      title: "Một đồ thị mã cục bộ. Mọi quy trình kỹ thuật & AI.",
      subtitle:
        "Lọc theo danh mục để khám phá cách các đội ngũ ứng dụng RemGraph cho Code GraphRAG xác định, bộ nhớ dự án ngay trong Git, 15+ coding agent qua MCP, đa worktree tách nhánh và kiểm toán CI & Godot tĩnh.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Đọc Bắt đầu nhanh", href: "/docs/guide/quick-start" },
      diagramAlt: "Đồ thị tri thức Codebase RemGraph phục vụ AI Agents, phân tích Kiến trúc, Layer-Lens Đa Worktree và Kiểm toán CI & Godot",
      diagramCaption: "38 trình phân tích ngôn ngữ + MVCC SQLite/FTS5 vận hành mọi tình huống từ một binary Rust cục bộ.",
    },
    stats: [
      { value: "9 ms p50", label: "Độ trễ callers & impact" },
      { value: "17% → 96%", label: "Tỉ lệ trúng explore với Terms" },
      { value: "3.0 MiB", label: "Delta tách biệt mỗi worktree Layer-Lens" },
      { value: "38 Extractors", label: "100% cục bộ · 0 lần gọi LLM" },
    ],
    directory: {
      eyebrow: "LỌC THEO LUỒNG LÀM VIỆC",
      title: "Khám phá các tình huống hiểu codebase xác định",
      subtitle: "Chọn danh mục phù hợp với đội ngũ của bạn và đi thẳng tới trang kiến trúc chi tiết cho từng bài toán.",
      filterAriaLabel: "Lọc trường hợp sử dụng theo danh mục",
      countTemplate: "Đang hiển thị {count} / {total} tình huống",
      categories: [
        { id: "all", label: "Tất cả" },
        { id: "ai-agents", label: "AI Agents" },
        { id: "architecture", label: "Kiến trúc" },
        { id: "multi-worktree", label: "Đa Worktree" },
        { id: "ci-audits", label: "CI & Kiểm toán" },
      ],
      cards: [
        {
          id: "graphrag",
          num: "01",
          icon: "/icons/network.svg",
          badge: "AI AGENTS",
          title: "Code GraphRAG xác định",
          desc: "Kết hợp Terms Gate, embedding ngoại tuyến 32 MB (potion-code-16M-v2) và mở rộng đồ thị gọi để trả ngữ cảnh mã nguyên văn trong 1 round-trip.",
          metric: "9 ms p50 · 0 LLM",
          categories: ["ai-agents"],
          cta: "Khám phá GraphRAG →",
          href: "/graphrag",
        },
        {
          id: "ai-memory",
          num: "02",
          icon: "/icons/route.svg",
          badge: "BỘ NHỚ DỰ ÁN",
          title: "Bộ nhớ dự án cục bộ (Terms & Flows)",
          desc: "Lưu từ điển nghiệp vụ (.rem-graph/terms.toml) và luồng nghiệp vụ kiểm chứng trực tiếp (.rem-graph/flows/*.toml) ngay trong Git, zero-egress.",
          metric: "Tỉ lệ trúng 17% → 96%",
          categories: ["ai-agents", "architecture", "ci-audits"],
          cta: "Khám phá AI Memory →",
          href: "/ai-memory",
        },
        {
          id: "agentic-ai",
          num: "03",
          icon: "/icons/identity.svg",
          badge: "MCP AGENTS",
          title: "Điều hướng mã cho Agents qua MCP",
          desc: "Kết nối 15+ coding agent tới rem_graph_explore, rem_graph_node, rem_graph_flow và rem_graph_callers trên các worktree Layer-Lens song song.",
          metric: "15+ Coding Agents",
          categories: ["ai-agents", "multi-worktree"],
          cta: "Khám phá Agentic AI →",
          href: "/agentic-ai",
        },
        {
          id: "knowledge-graph",
          num: "04",
          icon: "/icons/graph.svg",
          badge: "ĐỒ THỊ TRI THỨC",
          title: "Đồ thị tri thức Codebase & Kiểm toán Godot",
          desc: "Trích xuất symbols, calls, imports, inheritance, types và liên kết scene/tài nguyên Godot tĩnh trên 38 ngôn ngữ vào MVCC SQLite/FTS5.",
          metric: "38 Extractors · v13",
          categories: ["architecture", "ci-audits"],
          cta: "Khám phá Knowledge Graph →",
          href: "/knowledge-graph",
        },
        {
          id: "layer-lens",
          num: "05",
          icon: "/icons/layer-lens.svg",
          badge: "ĐA WORKTREE",
          title: "Lớp phủ tách nhánh đa Worktree",
          desc: "Dùng chung một index SQLite/FTS5 trên main cho nhiều git worktree và nhánh agent song song với chỉ 3.0 MiB và 8.1 s mỗi lớp con.",
          metric: "Nhỏ hơn 980×",
          categories: ["multi-worktree", "ai-agents"],
          cta: "Khám phá Layer-Lens →",
          href: "/layer-lens",
        },
        {
          id: "terms-search",
          num: "06",
          icon: "/icons/shield.svg",
          badge: "TÌM KIẾM LAI",
          title: "Terms Gate & Tìm kiếm ngữ nghĩa ngoại tuyến",
          desc: "Phân giải cụm từ sản phẩm đa ngôn ngữ xác định bằng BM25/FTS5 và embedding tĩnh chạy thuần CPU — không cần API key.",
          metric: "4% → 71% top-5",
          categories: ["ai-agents", "architecture"],
          cta: "Khám phá Terms & Tìm kiếm →",
          href: "/search",
        },
        {
          id: "viewer-reviews",
          num: "07",
          icon: "/icons/viewer-ui.svg",
          badge: "REVIEW TRỰC QUAN",
          title: "Review Kiến trúc & Luồng tương tác",
          desc: "Duyệt chuỗi gọi Symbol, dải Business Flow, ứng viên Dead Code và Bản đồ kiến trúc phân tầng ngay trên 127.0.0.1.",
          metric: "7 chế độ xem cục bộ",
          categories: ["architecture"],
          cta: "Khám phá Viewer UI →",
          href: "/viewer",
        },
        {
          id: "ci-gates",
          num: "08",
          icon: "/icons/box.svg",
          badge: "CI & KIỂM TOÁN",
          title: "Cổng CI chống trôi luồng, vòng import & vùng ảnh hưởng",
          desc: "Chạy REM_GRAPH_NO_DAEMON=1 trong CI để kiểm tra terms, flows, vòng lặp import và lọc đúng bộ test bị ảnh hưởng bởi PR trong vài giây.",
          metric: "Mã thoát 0/1 xác định",
          categories: ["ci-audits"],
          cta: "Khám phá CLI & MCP →",
          href: "/tools",
        },
      ],
    },
    cta: {
      eyebrow: "MỘT BINARY. MỌI QUY TRÌNH.",
      title: "Index kho mã một lần và mở khóa mọi trường hợp sử dụng",
      subtitle: "Binary Rust mã nguồn mở MIT kèm SQLite/FTS5, 38 trình phân tích, Layer-Lens và MCP — sẵn sàng trong 2 phút.",
      primaryCta: { label: "Cài đặt RemGraph →", href: "/download" },
      secondaryCta: { label: "Khám phá RemGraph Engine", href: "/engine" },
    },
  },
};
