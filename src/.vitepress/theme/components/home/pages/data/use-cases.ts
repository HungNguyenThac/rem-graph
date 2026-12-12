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

export function filterUseCaseCards(
  cards: ReadonlyArray<UseCaseHubCard>,
  category: UseCaseCategoryId,
): UseCaseHubCard[] {
  if (category === "all") return [...cards];
  return cards.filter((card) => card.categories.includes(category));
}

export function countUseCaseCategory(
  cards: ReadonlyArray<UseCaseHubCard>,
  category: UseCaseCategoryId,
): number {
  return filterUseCaseCards(cards, category).length;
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
      diagramAlt:
        "RemGraph Codebase Knowledge Graph powering AI Agents, Architecture analysis, Multi-Worktree Layer-Lens, and CI & Godot Audits",
      diagramCaption:
        "38 language extractors + MVCC SQLite/FTS5 drive every use case from one local Rust binary.",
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
      subtitle:
        "Select a category to narrow down the workflows that fit your team and jump straight into each detailed architecture guide.",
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
          desc: "Commit domain vocabulary (.rem-graph/terms.json) and live-verified business flows (.rem-graph/flows/*.json) straight into Git with zero cloud egress.",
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
          id: "risk-and-dead-code",
          num: "05",
          icon: "/icons/box.svg",
          badge: "CI & AUDITS",
          title: "Dead-Code, Cycles & Regression Risk",
          desc: "Catch multi-hop blast radius, import cycles, unreferenced symbols, orphan Godot resources, and exact affected CI test targets.",
          metric: "impact · check · audit",
          categories: ["ci-audits"],
          cta: "Explore Risk Detection →",
          href: "/risk-and-dead-code",
        },
        {
          id: "architecture-exploration",
          num: "06",
          icon: "/icons/viewer-ui.svg",
          badge: "360° ARCHITECTURE",
          title: "360° Codebase & Dependency Exploration",
          desc: "Explore unfamiliar polyglot repos locally on 127.0.0.1 with Architecture Maps, Type Hierarchies, File Outlines, and saved trails.",
          metric: "7 local UI views",
          categories: ["architecture"],
          cta: "Explore Architecture →",
          href: "/architecture-exploration",
        },
        {
          id: "execution-flow-tracing",
          num: "07",
          icon: "/icons/route.svg",
          badge: "FLOW TRACING",
          title: "Call-Graph & Execution Flow Tracing",
          desc: "Trace [entry] → [logic] → [storage] call chains hop by hop with resolved vs. unresolved confidence signals and Layer-Lens branch diffs.",
          metric: "Honest edge confidence",
          categories: ["architecture", "multi-worktree", "ci-audits"],
          cta: "Explore Flow Tracing →",
          href: "/execution-flow-tracing",
        },
        {
          id: "layer-lens",
          num: "08",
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
          num: "09",
          icon: "/icons/shield.svg",
          badge: "HYBRID SEARCH",
          title: "Terms Gate & Offline Semantic Search",
          desc: "Resolve multilingual product phrases deterministically with BM25/FTS5 and optional CPU-only static embeddings — zero API keys required.",
          metric: "4% → 71% top-5",
          categories: ["ai-agents", "architecture"],
          cta: "Explore Terms & Search →",
          href: "/search",
        },
      ],
    },
    cta: {
      eyebrow: "ONE BINARY. EVERY WORKFLOW.",
      title: "Index your repository once and unlock every use case",
      subtitle:
        "MIT-licensed native Rust binary with bundled SQLite/FTS5, 38 extractors, Layer-Lens, and MCP — ready in under two minutes.",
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
      diagramAlt:
        "RemGraph 代码库知识图谱统一赋能 AI 编码助手、架构分析、多工作树 Layer-Lens 与 CI 审计",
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
          desc: "将业务词表（.rem-graph/terms.json）与实时可验业务流程（.rem-graph/flows/*.json）存入 Git，100% 本机零外传。",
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
          id: "risk-and-dead-code",
          num: "05",
          icon: "/icons/box.svg",
          badge: "CI 与审计",
          title: "死代码、循环依赖与回归风险检测",
          desc: "毫秒级评估多跳爆炸半径，拦截循环导入、未引用符号、孤立 Godot 资源并精准圈定受 PR 影响的 CI 测试集。",
          metric: "impact · check · audit",
          categories: ["ci-audits"],
          cta: "查看风险检测 →",
          href: "/risk-and-dead-code",
        },
        {
          id: "architecture-exploration",
          num: "06",
          icon: "/icons/viewer-ui.svg",
          badge: "360° 架构探索",
          title: "360° 代码库架构与依赖探索",
          desc: "在本机 127.0.0.1 通过分层架构地图、类型继承树、文件大纲与保存轨迹快速掌握大型多语言仓库。",
          metric: "7 个本机 UI 视图",
          categories: ["architecture"],
          cta: "查看架构探索 →",
          href: "/architecture-exploration",
        },
        {
          id: "execution-flow-tracing",
          num: "07",
          icon: "/icons/route.svg",
          badge: "链路追踪",
          title: "调用图与执行流追踪",
          desc: "逐跳追踪 [entry] → [logic] → [storage] 调用链，透明区分已解析边与动态分发，并跨工作树对比调用差异。",
          metric: "诚实边置信度",
          categories: ["architecture", "multi-worktree", "ci-audits"],
          cta: "查看执行流追踪 →",
          href: "/execution-flow-tracing",
        },
        {
          id: "layer-lens",
          num: "08",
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
          num: "09",
          icon: "/icons/shield.svg",
          badge: "混合检索",
          title: "Terms Gate 与离线语义检索",
          desc: "用多语言术语网关、BM25/FTS5 与可选纯 CPU 静态词向量精准锚定业务短语，无需任何 API Key。",
          metric: "4% → 71% top-5",
          categories: ["ai-agents", "architecture"],
          cta: "查看 Terms 与检索 →",
          href: "/search",
        },
      ],
    },
    cta: {
      eyebrow: "单二进制覆盖全场景",
      title: "一次索引你的仓库，解锁全部研发工作流",
      subtitle:
        "MIT 开源原生 Rust 二进制，内置 SQLite/FTS5、38 种解析器、Layer-Lens 与 MCP，两分钟即可上手。",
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
      diagramAlt:
        "Đồ thị tri thức Codebase RemGraph phục vụ AI Agents, phân tích Kiến trúc, Layer-Lens Đa Worktree và Kiểm toán CI & Godot",
      diagramCaption:
        "38 trình phân tích ngôn ngữ + MVCC SQLite/FTS5 vận hành mọi tình huống từ một binary Rust cục bộ.",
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
      subtitle:
        "Chọn danh mục phù hợp với đội ngũ của bạn và đi thẳng tới trang kiến trúc chi tiết cho từng bài toán.",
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
          desc: "Lưu từ điển nghiệp vụ (.rem-graph/terms.json) và luồng nghiệp vụ kiểm chứng trực tiếp (.rem-graph/flows/*.json) ngay trong Git, zero-egress.",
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
          id: "risk-and-dead-code",
          num: "05",
          icon: "/icons/box.svg",
          badge: "CI & KIỂM TOÁN",
          title: "Phát hiện Dead-Code, Vòng Import & Rủi ro hồi quy",
          desc: "Bắt sớm vùng ảnh hưởng đa bậc, vòng lặp import, symbol chết, tài nguyên Godot mồ côi và lọc đúng bộ test CI chịu tác động.",
          metric: "impact · check · audit",
          categories: ["ci-audits"],
          cta: "Khám phá Phát hiện rủi ro →",
          href: "/risk-and-dead-code",
        },
        {
          id: "architecture-exploration",
          num: "06",
          icon: "/icons/viewer-ui.svg",
          badge: "KIẾN TRÚC 360°",
          title: "Khám phá Kiến trúc & Phụ thuộc 360°",
          desc: "Nắm bắt kho mã đa ngôn ngữ cục bộ trên 127.0.0.1 với Bản đồ kiến trúc phân tầng, Cây kế thừa kiểu, File Outline và saved trails.",
          metric: "7 chế độ xem cục bộ",
          categories: ["architecture"],
          cta: "Khám phá Kiến trúc →",
          href: "/architecture-exploration",
        },
        {
          id: "execution-flow-tracing",
          num: "07",
          icon: "/icons/route.svg",
          badge: "TRUY VẾT LUỒNG",
          title: "Truy vết Đồ thị gọi & Luồng thực thi",
          desc: "Lần theo chuỗi gọi [entry] → [logic] → [storage] từng bước kèm tín hiệu độ tin cậy resolved/unresolved và đối chiếu nhánh Layer-Lens.",
          metric: "Độ tin cậy cạnh trung thực",
          categories: ["architecture", "multi-worktree", "ci-audits"],
          cta: "Khám phá Truy vết luồng →",
          href: "/execution-flow-tracing",
        },
        {
          id: "layer-lens",
          num: "08",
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
          num: "09",
          icon: "/icons/shield.svg",
          badge: "TÌM KIẾM LAI",
          title: "Terms Gate & Tìm kiếm ngữ nghĩa ngoại tuyến",
          desc: "Phân giải cụm từ sản phẩm đa ngôn ngữ xác định bằng BM25/FTS5 và embedding tĩnh chạy thuần CPU — không cần API key.",
          metric: "4% → 71% top-5",
          categories: ["ai-agents", "architecture"],
          cta: "Khám phá Terms & Tìm kiếm →",
          href: "/search",
        },
      ],
    },
    cta: {
      eyebrow: "MỘT BINARY. MỌI QUY TRÌNH.",
      title: "Index kho mã một lần và mở khóa mọi trường hợp sử dụng",
      subtitle:
        "Binary Rust mã nguồn mở MIT kèm SQLite/FTS5, 38 trình phân tích, Layer-Lens và MCP — sẵn sàng trong 2 phút.",
      primaryCta: { label: "Cài đặt RemGraph →", href: "/download" },
      secondaryCta: { label: "Khám phá RemGraph Engine", href: "/engine" },
    },
  },
};
