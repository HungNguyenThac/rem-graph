import type { HomeLocale } from "../../data";

const RELEASES_URL = "https://github.com/HungNguyenThac/rem-graph/releases";

export type BlogCategoryId = "all" | "releases" | "architecture" | "benchmarks";

export interface BlogPostItem<C extends string = string> {
  id: string;
  category: C;
  categoryLabel: string;
  date: string;
  readTime: string;
  title: string;
  excerpt: string;
  metric: string;
  img: string;
  imgAlt: string;
  href: string;
  external?: boolean;
  cta: string;
}

export interface BlogHubCopy<C extends string = string> {
  hero: {
    eyebrow: string;
    title: string;
    subtitle: string;
    primaryCta: { label: string; href: string; external?: boolean };
    secondaryCta: { label: string; href: string; external?: boolean };
  };
  featured: {
    badge: string;
    post: BlogPostItem<C>;
  };
  directory: {
    eyebrow: string;
    title: string;
    subtitle: string;
    filterAriaLabel: string;
    countTemplate: string;
    categories: Array<{ id: C; label: string }>;
    posts: BlogPostItem<C>[];
  };
  cta: {
    eyebrow: string;
    title: string;
    subtitle: string;
    primaryCta: { label: string; href: string };
    secondaryCta: { label: string; href: string };
  };
}

export function filterBlogPosts<C extends string>(
  posts: readonly BlogPostItem<C>[],
  category: C,
): BlogPostItem<C>[] {
  if (category === "all") return [...posts];
  return posts.filter((post) => post.category === category);
}

export function countBlogCategory<C extends string>(
  posts: readonly BlogPostItem<C>[],
  category: C,
): number {
  if (category === "all") return posts.length;
  return posts.filter((post) => post.category === category).length;
}

export const BLOG_HUB_DATA: Record<HomeLocale, BlogHubCopy> = {
  en: {
    hero: {
      eyebrow: "REMGRAPH ENGINEERING BLOG",
      title: "Release notes, architecture deep dives, and reproducible benchmarks.",
      subtitle:
        "How RemGraph indexes multi-language repositories into deterministic local SQLite/FTS5 graphs, isolates parallel agent worktrees with Layer-Lens, and grounds coding agents with Terms Gate.",
      primaryCta: { label: "GitHub Releases", href: RELEASES_URL, external: true },
      secondaryCta: { label: "Read Benchmark Evidence", href: "/docs/dev/benchmark-results" },
    },
    featured: {
      badge: "FEATURED · ARCHITECTURE & BENCHMARKS",
      post: {
        id: "layer-lens-monorepo-isolation",
        category: "benchmarks",
        categoryLabel: "Benchmarks",
        date: "2026-12",
        readTime: "6 min read",
        title: "Layer-Lens: 3.0 MiB Branch Overlays (980× Smaller) on a 39,451-File Monorepo",
        excerpt:
          "How MVCC layered SQLite/FTS5 storage lets parallel git worktrees and AI coding agents share one 2,949 MiB main index while attaching isolated branch deltas in 8.1 s.",
        metric: "8.1 s · 3.0 MiB · 980×",
        img: "/rem-graph-layer-lens-dark.webp",
        imgAlt: "Layer-Lens multi-worktree isolation architecture diagram",
        href: "/layer-lens",
        cta: "Read Layer-Lens Deep Dive →",
      },
    },
    directory: {
      eyebrow: "ENGINEERING NOTES",
      title: "Browse by topic",
      subtitle:
        "Every article links directly to AS-BUILT architecture references, CLI/MCP specs, or reproducible benchmark tables.",
      filterAriaLabel: "Filter articles by category",
      countTemplate: "Showing {count} of {total} notes",
      categories: [
        { id: "all", label: "All notes" },
        { id: "releases", label: "Releases" },
        { id: "architecture", label: "Architecture" },
        { id: "benchmarks", label: "Benchmarks" },
      ],
      posts: [
        {
          id: "terms-gate-benchmark",
          category: "benchmarks",
          categoryLabel: "Benchmarks",
          date: "2026-12",
          readTime: "5 min read",
          title: "Terms Gate Evaluation: Lifting First-Shot Domain Hit Rate from 17% to 96%",
          excerpt:
            "Why fuzzy code embeddings struggle with product vocabulary and how git-tracked Terms Gate maps domain queries directly to verified code symbols.",
          metric: "17% → 96% hit rate",
          img: "/rem-graph-terms-dark.webp",
          imgAlt: "RemGraph Terms Gate domain mapping diagram",
          href: "/search",
          cta: "Inspect Terms Gate →",
        },
        {
          id: "mvcc-sqlite-data-model",
          category: "architecture",
          categoryLabel: "Architecture",
          date: "2026-12",
          readTime: "7 min read",
          title: "Inside RemGraph's Local SQLite/FTS5 Graph & MVCC Layered Data Model",
          excerpt:
            "Nodes, call/import/type edges, WAL concurrency, and why a single local SQLite database delivers 9 ms p50 explore latency with zero server ops.",
          metric: "9 ms p50 explore",
          img: "/rem-graph-daemon-dark.webp",
          imgAlt: "RemGraph local daemon and SQLite/FTS5 storage architecture",
          href: "/docs/dev/data-model",
          cta: "Read Data Model →",
        },
        {
          id: "business-flows-ci-gates",
          category: "architecture",
          categoryLabel: "Architecture",
          date: "2026-11",
          readTime: "5 min read",
          title: "Deterministic Business Flows: Catching Call-Chain Drift in CI",
          excerpt:
            "Store declared business flows in git, inspect observed call evidence with rem-graph flows show, and fail CI on missing or ambiguous step symbols with rem-graph flows check.",
          metric: "Zero-network CI gate",
          img: "/rem-graph-flows-dark.webp",
          imgAlt: "RemGraph Business Flows verification diagram",
          href: "/execution-flow-tracing",
          cta: "Explore Flow Tracing →",
        },
        {
          id: "release-prebuilt-archives",
          category: "releases",
          categoryLabel: "Releases",
          date: "2026-11",
          readTime: "4 min read",
          title:
            "SHA-256 Verified Release Archives, Cross-Platform Installers & 32 MB Offline Model",
          excerpt:
            "One-line curl/PowerShell installs, locked Cargo builds, and optional 32 MB static embeddings cached locally for air-gapped teams.",
          metric: "Linux · macOS · Windows",
          img: "/rem-graph-overview-dark.webp",
          imgAlt: "RemGraph local architecture overview",
          href: "/download",
          cta: "View Install Guide →",
        },
        {
          id: "benchmark-comparison-study",
          category: "benchmarks",
          categoryLabel: "Benchmarks",
          date: "2026-11",
          readTime: "6 min read",
          title: "Benchmarking RemGraph: Indexing Throughput, RSS Footprint & Query Latency",
          excerpt:
            "Measured timings across Click 8.1.7 and a 39,451-file monorepo covering full index, incremental sync, callers p50, and Layer-Lens child deltas.",
          metric: "10 ms p50 callers",
          img: "/rem-graph-layer-lens-dark.webp",
          imgAlt: "RemGraph benchmark comparison visual",
          href: "/docs/dev/benchmark-comparison",
          cta: "Open Benchmark Tables →",
        },
        {
          id: "cli-mcp-equivalence",
          category: "releases",
          categoryLabel: "Releases",
          date: "2026-10",
          readTime: "4 min read",
          title: "1:1 CLI & MCP Equivalence for 15+ Coding Agents",
          excerpt:
            "How RemGraph exposes identical deterministic tools over terminal CLI and MCP stdio/HTTP so humans and agents always inspect the same graph.",
          metric: "15+ MCP agents",
          img: "/rem-graph-overview-dark.webp",
          imgAlt: "RemGraph CLI and MCP equivalence diagram",
          href: "/tools",
          cta: "See CLI & MCP Tools →",
        },
      ],
    },
    cta: {
      eyebrow: "TRY IT ON YOUR REPO",
      title: "Reproduce these benchmarks on your own codebase",
      subtitle: "Single MIT binary, zero cloud accounts, deterministic local indexing in seconds.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Contact Maintainers", href: "/contact-us" },
    },
  },

  zh: {
    hero: {
      eyebrow: "REMGRAPH 工程博客",
      title: "版本发布说明、架构深潜与可复现基准测试。",
      subtitle:
        "深入拆解 RemGraph 如何将多语言仓库索引为确定性本机 SQLite/FTS5 图谱，如何用 Layer-Lens 隔离多 Agent 工作树，以及 Terms Gate 如何为编码助手提供精准锚点。",
      primaryCta: { label: "GitHub Releases", href: RELEASES_URL, external: true },
      secondaryCta: { label: "查看基准测试数据", href: "/docs/dev/benchmark-results" },
    },
    featured: {
      badge: "精选 · 架构与基准测试",
      post: {
        id: "layer-lens-monorepo-isolation",
        category: "benchmarks",
        categoryLabel: "基准测试",
        date: "2026-12",
        readTime: "约 6 分钟",
        title: "Layer-Lens：39,451 文件单仓上的 3.0 MiB 分支增量层（缩小 980×）",
        excerpt:
          "解析 MVCC 分层 SQLite/FTS5 存储如何让并行 git worktree 与 AI 编码助手共享一份 2,949 MiB 主干索引，并在 8.1 s 内挂载分支隔离增量层。",
        metric: "8.1 s · 3.0 MiB · 980×",
        img: "/rem-graph-layer-lens-dark.webp",
        imgAlt: "Layer-Lens 多工作树隔离架构图",
        href: "/layer-lens",
        cta: "阅读 Layer-Lens 详解 →",
      },
    },
    directory: {
      eyebrow: "工程手记",
      title: "按主题筛选",
      subtitle: "每篇文章均直接关联 AS-BUILT 架构文档、CLI/MCP 规范或可复现基准测试表。",
      filterAriaLabel: "按分类筛选文章",
      countTemplate: "当前显示 {count} / {total} 篇",
      categories: [
        { id: "all", label: "全部" },
        { id: "releases", label: "版本发布" },
        { id: "architecture", label: "系统架构" },
        { id: "benchmarks", label: "基准测试" },
      ],
      posts: [
        {
          id: "terms-gate-benchmark",
          category: "benchmarks",
          categoryLabel: "基准测试",
          date: "2026-12",
          readTime: "约 5 分钟",
          title: "Terms Gate 评测：将领域查询首轮命中率从 17% 提升至 96%",
          excerpt:
            "为什么纯向量分块难以理解业务术语，以及 Git 托管的 Terms Gate 如何将产品词汇直接映射到精确代码符号。",
          metric: "17% → 96% 命中率",
          img: "/rem-graph-terms-dark.webp",
          imgAlt: "RemGraph Terms Gate 术语映射图",
          href: "/search",
          cta: "查看 Terms Gate →",
        },
        {
          id: "mvcc-sqlite-data-model",
          category: "architecture",
          categoryLabel: "系统架构",
          date: "2026-12",
          readTime: "约 7 分钟",
          title: "深入 RemGraph 本机 SQLite/FTS5 图谱与 MVCC 分层数据模型",
          excerpt:
            "符号节点、调用/导入/类型边、WAL 并发读写，以及单一本机 SQLite 文件如何在零运维下实现 9 ms p50 查询延迟。",
          metric: "9 ms p50 explore",
          img: "/rem-graph-daemon-dark.webp",
          imgAlt: "RemGraph 本机守护进程与 SQLite/FTS5 存储架构",
          href: "/docs/dev/data-model",
          cta: "阅读数据模型 →",
        },
        {
          id: "business-flows-ci-gates",
          category: "architecture",
          categoryLabel: "系统架构",
          date: "2026-11",
          readTime: "约 5 分钟",
          title: "确定性业务流：在 CI 中拦截关键调用链漂移",
          excerpt:
            "将核心业务流声明纳入 Git 管理，通过 rem-graph flows show 查看步骤间的实测调用证据，并在每次 PR 用 rem-graph flows check 拦截缺失或歧义步骤。",
          metric: "零网络 CI 门禁",
          img: "/rem-graph-flows-dark.webp",
          imgAlt: "RemGraph 业务流校验示意图",
          href: "/execution-flow-tracing",
          cta: "查看执行流追踪 →",
        },
        {
          id: "release-prebuilt-archives",
          category: "releases",
          categoryLabel: "版本发布",
          date: "2026-11",
          readTime: "约 4 分钟",
          title: "SHA-256 校验发行包、跨平台一键安装脚本与 32 MB 离线向量模型",
          excerpt:
            "支持 curl/PowerShell 一键安装、Cargo 锁定版本编译，以及面向离线内网团队的可选 32 MB 本机静态向量缓存。",
          metric: "Linux · macOS · Windows",
          img: "/rem-graph-overview-dark.webp",
          imgAlt: "RemGraph 本机架构总览图",
          href: "/download",
          cta: "查看安装指南 →",
        },
        {
          id: "benchmark-comparison-study",
          category: "benchmarks",
          categoryLabel: "基准测试",
          date: "2026-11",
          readTime: "约 6 分钟",
          title: "RemGraph 基准测试：索引吞吐、RSS 内存与查询延迟实测",
          excerpt:
            "基于 Click 8.1.7 与 39,451 文件单仓的实测数据，覆盖全量建库、增量同步、callers p50 与 Layer-Lens 子层增量。",
          metric: "10 ms p50 callers",
          img: "/rem-graph-layer-lens-dark.webp",
          imgAlt: "RemGraph 基准对比图",
          href: "/docs/dev/benchmark-comparison",
          cta: "查看基准对比表 →",
        },
        {
          id: "cli-mcp-equivalence",
          category: "releases",
          categoryLabel: "版本发布",
          date: "2026-10",
          readTime: "约 4 分钟",
          title: "面向 15+ 编码助手的 CLI 与 MCP 1:1 行为等价设计",
          excerpt:
            "RemGraph 如何通过终端 CLI 与 MCP stdio/HTTP 暴露完全一致的确定性工具集，让开发者与 AI 助手看到同一份图谱。",
          metric: "15+ MCP 助手",
          img: "/rem-graph-overview-dark.webp",
          imgAlt: "RemGraph CLI 与 MCP 等价架构图",
          href: "/tools",
          cta: "查看 CLI 与 MCP 工具 →",
        },
      ],
    },
    cta: {
      eyebrow: "在你的仓库上实测",
      title: "用你自己的代码库复现这些基准数据",
      subtitle: "单一 MIT 二进制，无需云端账号，几秒内完成本机确定性索引。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "联系维护者", href: "/contact-us" },
    },
  },

  vi: {
    hero: {
      eyebrow: "BLOG KỸ THUẬT REMGRAPH",
      title: "Ghi chú phát hành, phân tích kiến trúc và benchmark tái lập.",
      subtitle:
        "Cách RemGraph lập chỉ mục kho mã đa ngôn ngữ thành đồ thị SQLite/FTS5 cục bộ xác định, tách nhánh đa worktree bằng Layer-Lens và neo ngữ cảnh cho coding agent qua Terms Gate.",
      primaryCta: { label: "GitHub Releases", href: RELEASES_URL, external: true },
      secondaryCta: { label: "Xem kết quả Benchmark", href: "/docs/dev/benchmark-results" },
    },
    featured: {
      badge: "NỔI BẬT · KIẾN TRÚC & BENCHMARK",
      post: {
        id: "layer-lens-monorepo-isolation",
        category: "benchmarks",
        categoryLabel: "Benchmark",
        date: "2026-12",
        readTime: "6 phút đọc",
        title: "Layer-Lens: Lớp Delta 3.0 MiB (Nhỏ Hơn 980×) trên Monorepo 39,451 Tệp",
        excerpt:
          "Cách lưu trữ phân tầng MVCC SQLite/FTS5 cho phép nhiều git worktree và AI agent dùng chung một chỉ mục main 2,949 MiB và gắn nhánh con trong 8.1 s.",
        metric: "8.1 s · 3.0 MiB · 980×",
        img: "/rem-graph-layer-lens-dark.webp",
        imgAlt: "Sơ đồ kiến trúc tách nhánh đa worktree Layer-Lens",
        href: "/layer-lens",
        cta: "Đọc phân tích Layer-Lens →",
      },
    },
    directory: {
      eyebrow: "BÀI VIẾT KỸ THUẬT",
      title: "Lọc theo chủ đề",
      subtitle:
        "Mỗi bài viết dẫn trực tiếp tới tài liệu kiến trúc AS-BUILT, tham chiếu CLI/MCP hoặc bảng benchmark tái lập.",
      filterAriaLabel: "Lọc bài viết theo danh mục",
      countTemplate: "Đang hiển thị {count} / {total} bài",
      categories: [
        { id: "all", label: "Tất cả" },
        { id: "releases", label: "Phát hành" },
        { id: "architecture", label: "Kiến trúc" },
        { id: "benchmarks", label: "Benchmark" },
      ],
      posts: [
        {
          id: "terms-gate-benchmark",
          category: "benchmarks",
          categoryLabel: "Benchmark",
          date: "2026-12",
          readTime: "5 phút đọc",
          title: "Đánh giá Terms Gate: Nâng tỉ lệ trúng lượt đầu từ 17% lên 96%",
          excerpt:
            "Vì sao code embedding thuần dễ trượt với từ vựng sản phẩm và cách Terms Gate lưu trong git ánh xạ thẳng sang symbol mã nguồn.",
          metric: "17% → 96% tỉ lệ trúng",
          img: "/rem-graph-terms-dark.webp",
          imgAlt: "Sơ đồ ánh xạ thuật ngữ Terms Gate của RemGraph",
          href: "/search",
          cta: "Xem Terms Gate →",
        },
        {
          id: "mvcc-sqlite-data-model",
          category: "architecture",
          categoryLabel: "Kiến trúc",
          date: "2026-12",
          readTime: "7 phút đọc",
          title: "Bên trong đồ thị SQLite/FTS5 cục bộ & Mô hình dữ liệu phân tầng MVCC",
          excerpt:
            "Node, cạnh gọi/import/kiểu, đọc ghi đồng thời WAL và lý do một tệp SQLite duy nhất đạt độ trễ explore 9 ms p50 không cần vận hành server.",
          metric: "9 ms p50 explore",
          img: "/rem-graph-daemon-dark.webp",
          imgAlt: "Kiến trúc daemon cục bộ và lưu trữ SQLite/FTS5 của RemGraph",
          href: "/docs/dev/data-model",
          cta: "Đọc mô hình dữ liệu →",
        },
        {
          id: "business-flows-ci-gates",
          category: "architecture",
          categoryLabel: "Kiến trúc",
          date: "2026-11",
          readTime: "5 phút đọc",
          title: "Business Flows xác định: Chặn lệch chuỗi gọi nghiệp vụ ngay trong CI",
          excerpt:
            "Lưu các luồng nghiệp vụ đã khai báo trong git, xem bằng chứng cạnh gọi thực tế bằng rem-graph flows show và chặn bước thiếu hoặc nhập nhằng trên mỗi PR với rem-graph flows check.",
          metric: "Cổng CI không mạng",
          img: "/rem-graph-flows-dark.webp",
          imgAlt: "Sơ đồ xác minh Business Flows của RemGraph",
          href: "/execution-flow-tracing",
          cta: "Xem truy vết luồng →",
        },
        {
          id: "release-prebuilt-archives",
          category: "releases",
          categoryLabel: "Phát hành",
          date: "2026-11",
          readTime: "4 phút đọc",
          title: "Gói phát hành kiểm tra SHA-256, cài đặt đa nền tảng & mô hình ngoại tuyến 32 MB",
          excerpt:
            "Cài đặt một lệnh qua curl/PowerShell, biên dịch Cargo có lockfile và bộ nhớ đệm mô hình nhúng tĩnh 32 MB cho môi trường air-gapped.",
          metric: "Linux · macOS · Windows",
          img: "/rem-graph-overview-dark.webp",
          imgAlt: "Tổng quan kiến trúc cục bộ RemGraph",
          href: "/download",
          cta: "Xem hướng dẫn cài đặt →",
        },
        {
          id: "benchmark-comparison-study",
          category: "benchmarks",
          categoryLabel: "Benchmark",
          date: "2026-11",
          readTime: "6 phút đọc",
          title: "Benchmark RemGraph: Tốc độ lập chỉ mục, bộ nhớ RSS & độ trễ truy vấn",
          excerpt:
            "Số liệu đo trên Click 8.1.7 và monorepo 39,451 tệp gồm lập chỉ mục đầy đủ, đồng bộ tăng dần, callers p50 và lớp con Layer-Lens.",
          metric: "10 ms p50 callers",
          img: "/rem-graph-layer-lens-dark.webp",
          imgAlt: "Biểu đồ so sánh benchmark RemGraph",
          href: "/docs/dev/benchmark-comparison",
          cta: "Mở bảng Benchmark →",
        },
        {
          id: "cli-mcp-equivalence",
          category: "releases",
          categoryLabel: "Phát hành",
          date: "2026-10",
          readTime: "4 phút đọc",
          title: "Tương đương 1:1 giữa CLI & MCP cho 15+ Coding Agent",
          excerpt:
            "Cách RemGraph cung cấp bộ công cụ xác định đồng nhất qua terminal CLI và MCP stdio/HTTP để người và AI luôn xem cùng một đồ thị.",
          metric: "15+ MCP agent",
          img: "/rem-graph-overview-dark.webp",
          imgAlt: "Sơ đồ tương đương CLI và MCP của RemGraph",
          href: "/tools",
          cta: "Xem công cụ CLI & MCP →",
        },
      ],
    },
    cta: {
      eyebrow: "THỬ TRÊN KHO MÃ CỦA BẠN",
      title: "Tự kiểm chứng các số liệu này trên codebase của bạn",
      subtitle:
        "Một tệp nhị phân MIT duy nhất, không cần tài khoản đám mây, lập chỉ mục cục bộ trong vài giây.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Liên hệ nhóm bảo trì", href: "/contact-us" },
    },
  },
};
