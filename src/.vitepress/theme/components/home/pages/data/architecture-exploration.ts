import type { LocalizedUseCasePage } from "../usecase-types";

const ARCH_VIEWER_CMD = `# Launch RemGraph Viewer straight over your local index (loopback 127.0.0.1:4747)
REM_GRAPH_UI=1 rem-graph ui

# Open another indexed repository in read-only mode (refuses saving trails)
REM_GRAPH_UI=1 rem-graph ui ~/code/monorepo --read-only`;

const ARCH_CLI_EXPLORE = `# Survey files, high-level structure, and symbol relationships from terminal
rem-graph files -p .
rem-graph search AuthService -p .
rem-graph node AuthService -p .`;

export const ARCHITECTURE_EXPLORATION_DATA: LocalizedUseCasePage = {
  en: {
    slug: "architecture-exploration",
    hero: {
      eyebrow: "360° CODEBASE & DEPENDENCY EXPLORATION",
      title: "Understand any unfamiliar codebase in minutes — visually.",
      subtitle:
        "Inspect polyglot repositories across 38 extractors with RemGraph Viewer: dependency-layered Architecture Maps, Type Hierarchies, File Outlines, instant Ctrl+K A → B path search, and saved investigation trails on 127.0.0.1.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Explore RemGraph Viewer", href: "/viewer" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "architecture-explore",
        alt: "360-degree architecture exploration pipeline from 38 language extractors into RemGraph Viewer 7 local views outputting SVG/PNG maps and saved trails",
        caption:
          "RemGraph Viewer runs locally on 127.0.0.1:4747 with 7 interactive views and zero cloud upload.",
      },
    },
    stats: [
      { value: "7 Views", label: "Start, Symbol, Hierarchy, File, Flow, Map, Dead" },
      { value: "38 Extractors", label: "Polyglot repos unified in one graph" },
      { value: "Ctrl+K / ⌘K", label: "Instant symbol, file & A → B path finder" },
      { value: "SVG & PNG", label: "Export architecture maps straight from UI" },
    ],
    comparison: {
      eyebrow: "WHY 360° VISUAL EXPLORATION",
      title: "Stale wiki diagrams & tab chaos vs. live local Architecture Maps",
      description:
        "New engineers spend weeks clicking Go-to-Definition across dozens of tabs while hand-drawn architecture diagrams go stale the week they are published. RemGraph renders your real dependency structure live from SQLite/FTS5.",
      theme: "dark",
      left: {
        badge: "WIKI DIAGRAMS & TAB CHAOS",
        title: "Outdated boxes & lost mental context",
        tone: "muted",
        points: [
          "Hand-drawn Lucidchart or Mermaid diagrams drift as soon as modules split or rename.",
          "Jumping across 30 editor tabs loses the trail of how an entry point reaches storage.",
          "Type hierarchies and cross-file fan-in hotspots stay invisible in a flat file tree.",
          "Cloud code-visualization tools require uploading proprietary source code off-machine.",
        ],
      },
      right: {
        badge: "REMGRAPH 360° EXPLORATION",
        title: "Live, loopback-only maps & shareable trails",
        tone: "accent",
        points: [
          "Architecture Map lays out real dependency layers directly from the local tree-sitter index.",
          "Start view highlights index composition, entry points, and highest fan-in hubs automatically.",
          "Save investigation trails locally under .rem-graph/ui/trails/ and export maps as SVG or PNG.",
          "Runs strictly on 127.0.0.1 with Host/Origin checks — zero telemetry, zero external upload.",
        ],
      },
    },
    splits: [
      {
        eyebrow: "TYPE HIERARCHIES & FILE OUTLINES",
        title: "Navigate classes, traits, interfaces, and module coupling cleanly",
        description:
          "Switch seamlessly between Symbol call trails, Type Hierarchy trees, and File Outlines showing incoming/outgoing symbol counts and module imports — all backed by deterministic tree-sitter extraction.",
        bullets: [
          "Inspect extends, implements, and trait implementations without waiting for a heavy language server.",
          "File Outline reveals high-coupling files and exact symbol-level incoming/outgoing dependencies.",
          "Press Ctrl+K / ⌘K to jump to any symbol, file, or compute the shortest call path from A → B.",
        ],
        cta: { label: "Read Viewer Reference →", href: "/docs/reference/ui" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-hierarchy-light.webp",
          darkSrc: "/screens/viewer-hierarchy-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Type Hierarchy view mapping class, interface, and trait inheritance alongside verbatim source code",
          caption:
            "Type Hierarchy view: follow inheritance trees and implementations without losing your navigation trail.",
        },
      },
      {
        eyebrow: "FILE-LEVEL DEPENDENCY LENS",
        title: "Audit module boundaries and onboarding hotspots at a glance",
        description:
          "During architecture reviews or onboarding sessions, open any file in File Outline to inspect every defined symbol, incoming caller count, and outgoing import edge — then step straight into the layered Architecture Map.",
        bullets: [
          "Spots god-modules and unintended cross-layer imports immediately.",
          "Trail bar records every click so engineers can retrace or save onboarding walkthroughs.",
          "Export clean SVG or PNG diagrams directly for RFCs and architecture decision records.",
        ],
        cta: { label: "Open Viewer Guide →", href: "/docs/guide/viewer" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-file-light.webp",
          darkSrc: "/screens/viewer-file-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer File Outline view displaying symbols, incoming/outgoing edge counts, and module imports",
          caption:
            "File Outline view: inspect symbol-level fan-in, fan-out, and module imports in one screen.",
        },
      },
      {
        eyebrow: "ONE COMMAND ON LOCAL LOOPBACK",
        title: "Launch locally in seconds — same graph for browser and CLI",
        description:
          "RemGraph Viewer reads the exact same .rem-graph/rem-graph.db that powers your terminal CLI and MCP coding agents. No Docker containers, no hosted portals, and optional --read-only mode for shared demos.",
        bullets: [
          "Bound strictly to 127.0.0.1:4747 with Host and Origin validation.",
          "Pair visual exploration with CLI queries (rem-graph files, search, node) or MCP explore.",
          "Updates live as the shared local daemon re-indexes saved files.",
        ],
        cta: { label: "Explore RemGraph Engine →", href: "/engine" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "arch-viewer-launch",
              title: "launch local RemGraph Viewer",
              code: ARCH_VIEWER_CMD,
            },
            {
              id: "arch-cli-survey",
              title: "survey codebase from terminal",
              code: ARCH_CLI_EXPLORE,
            },
          ],
        },
      },
    ],
    cards: {
      eyebrow: "BUILT FOR ONBOARDING & RFC REVIEWS",
      title: "Turn unfamiliar repositories into clear mental models",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "START VIEW",
          title: "Instant repo orientation",
          desc: "See language composition, high-fan-in hubs, entry points, and saved trails the moment you open a project.",
        },
        {
          tag: "SAVED TRAILS",
          title: "Repeatable walkthroughs",
          desc: "Capture multi-step code investigations under .rem-graph/ui/trails/ to share onboarding paths with teammates.",
        },
        {
          tag: "MAP EXPORT",
          title: "Always-current RFC diagrams",
          desc: "Export dependency-layered Architecture Maps to SVG or PNG straight from live indexed code.",
        },
      ],
    },
    related: {
      eyebrow: "EXPLORE MORE USE CASES",
      title: "Combine visual architecture exploration with deep graph tools",
      allCta: "Browse all use cases →",
      allHref: "/use-cases",
      items: [
        {
          tag: "KNOWLEDGE GRAPH",
          title: "Codebase Knowledge Graph",
          desc: "Explore all 38 extractors, MVCC SQLite/FTS5 Schema v13, and Godot static resource analysis.",
          cta: "Explore Knowledge Graph →",
          href: "/knowledge-graph",
        },
        {
          tag: "FLOW TRACING",
          title: "Execution Flow Tracing",
          desc: "Trace exact call chains hop by hop with resolution confidence and branch diffing.",
          cta: "Explore Flow Tracing →",
          href: "/execution-flow-tracing",
        },
        {
          tag: "RISK & DEAD CODE",
          title: "Risk & Dead-Code Detection",
          desc: "Catch import cycles, blast radius, and unreferenced symbols in CI before merge.",
          cta: "Explore Risk Detection →",
          href: "/risk-and-dead-code",
        },
      ],
    },
    faq: {
      eyebrow: "ARCHITECTURE EXPLORATION FAQ",
      title: "Questions about 360° visual exploration & Viewer",
      items: [
        {
          question: "Does RemGraph Viewer send any code or telemetry over the network?",
          answer:
            "Never. REM_GRAPH_UI=1 rem-graph ui serves a local Svelte UI bound to 127.0.0.1:4747 with strict Host and Origin checks. Everything stays on your machine.",
        },
        {
          question: "How do I find how module A reaches module B in a large repo?",
          answer:
            "Press Ctrl+K (or ⌘K) in RemGraph Viewer and enter an A → B path query. RemGraph computes the deterministic call/dependency path straight from SQLite/FTS5 and opens it as an inspectable trail.",
        },
        {
          question: "Can I use saved trails for team onboarding?",
          answer:
            "Yes. Trails are saved as plain JSON files under .rem-graph/ui/trails/ — you can share or selectively un-ignore trail files alongside your Git-tracked terms.json and flows/*.json (while keeping rem-graph.db gitignored).",
        },
      ],
    },
    cta: {
      eyebrow: "SEE THE WHOLE GRAPH",
      title: "Explore your repository's architecture locally in seconds",
      subtitle:
        "Index once with RemGraph and launch the 7-view interactive Viewer straight on 127.0.0.1.",
      primaryCta: { label: "Install RemGraph →", href: "/download" },
      secondaryCta: { label: "Explore Viewer UI", href: "/viewer" },
    },
  },

  zh: {
    slug: "architecture-exploration",
    hero: {
      eyebrow: "360° 全景代码库与依赖探索",
      title: "几分钟内以可视化方式读懂任何陌生大型代码库。",
      subtitle:
        "借助 RemGraph 查看器在 38 种解析器构建的统一图谱上进行全景探索：依赖分层架构地图、类型继承树、文件大纲、Ctrl+K A → B 路径查找与可保存的调查轨迹，100% 运行在 127.0.0.1。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "体验浏览器查看器", href: "/viewer" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "architecture-explore",
        alt: "360 度全景架构探索流水线：38 种语言解析器驱动 RemGraph 查看器 7 个本机视图，导出 SVG/PNG 架构图并保存探索轨迹",
        caption: "RemGraph 查看器运行于本机 127.0.0.1:4747，提供 7 个交互视图且零云端上传。",
      },
    },
    stats: [
      { value: "7 个视图", label: "Start、Symbol、Hierarchy、File、Flow、Map、Dead" },
      { value: "38 解析器", label: "多语言大仓统一归入同一图谱" },
      { value: "Ctrl+K / ⌘K", label: "即时查找符号、文件与 A → B 调用路径" },
      { value: "SVG & PNG", label: "直接从界面导出架构分层图" },
    ],
    comparison: {
      eyebrow: "为什么需要 360° 可视化探索",
      title: "过时的 Wiki 架构图与满屏标签页 对比 实时本机架构地图",
      description:
        "新成员往往要花数周在几十个编辑器标签页间反复跳转定义，而手绘架构图一发布就开始过时。RemGraph 直接基于实时 SQLite/FTS5 索引渲染真实依赖结构。",
      theme: "dark",
      left: {
        badge: "手绘文档与标签页迷宫",
        title: "图文脱节与心智上下文丢失",
        tone: "muted",
        points: [
          "手绘架构图在模块拆分或重命名后立刻失效。",
          "在 30 个编辑器标签页间来回跳转，很快忘记入口是如何一路调用到存储层的。",
          "扁平目录树看不出类型继承关系与高扇入核心热点模块。",
          "云端可视化平台要求把私有源码上传至外部服务器。",
        ],
      },
      right: {
        badge: "REMGRAPH 360° 全景探索",
        title: "纯本机回环的实时地图与可复用探索轨迹",
        tone: "accent",
        points: [
          "Architecture Map 直接按真实 tree-sitter 依赖自动排布分层结构。",
          "Start 首页自动汇总语言分布、入口点与高扇入核心符号。",
          "探索轨迹可保存至 .rem-graph/ui/trails/，架构地图支持一键导出 SVG 或 PNG。",
          "严格绑定 127.0.0.1 并校验 Host/Origin——零遥测、零源码外传。",
        ],
      },
    },
    splits: [
      {
        eyebrow: "类型层级与文件大纲",
        title: "清晰审视类、Trait、接口继承与模块耦合度",
        description:
          "在符号调用轨迹、类型继承树与文件大纲之间顺滑切换，一眼看清每个文件的入边/出边符号数与模块导入关系——全部由确定性 tree-sitter 提取驱动。",
        bullets: [
          "无需启动笨重的 LSP 即可展开 extends、implements 与 Trait 实现层级。",
          "File Outline 直接暴露高耦合文件与符号粒度的入度/出度依赖。",
          "按下 Ctrl+K / ⌘K 秒级定位任意符号、文件或计算 A → B 最短路径。",
        ],
        cta: { label: "阅读查看器参考文档 (English) →", href: "/docs/reference/ui" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-hierarchy-light.webp",
          darkSrc: "/screens/viewer-hierarchy-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器类型层级视图：对照原文源码呈现类、接口与 Trait 继承关系",
          caption: "Type Hierarchy 视图：沿着继承树与实现类一路查看而不丢失当前浏览轨迹。",
        },
      },
      {
        eyebrow: "文件级依赖透视",
        title: "一眼识别模块边界与新人上手热点",
        description:
          "在架构评审或新人 Onboarding 期间，打开任意文件的 File Outline 即可查看全部定义符号、被调用计数与导入边，并一键切入分层架构地图。",
        bullets: [
          "迅速发现“上帝模块”与意外的跨层反向依赖。",
          "顶部 Trail 栏自动记录每一步点击，方便回溯或保存为新人导览轨迹。",
          "直接导出清晰 SVG / PNG 图表用于 RFC 与架构决策文档（ADR）。",
        ],
        cta: { label: "阅读查看器指南 →", href: "/docs/guide/viewer" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-file-light.webp",
          darkSrc: "/screens/viewer-file-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器文件大纲视图：展示文件内符号、入边/出边计数与模块导入",
          caption: "File Outline 视图：同屏洞察符号级扇入、扇出与模块导入关系。",
        },
      },
      {
        eyebrow: "本机回环一键启动",
        title: "数秒内本机启动——浏览器、CLI 与 MCP 共享同一图谱",
        description:
          "RemGraph 查看器直接读取驱动终端 CLI 与 MCP 编码助手的同一份 .rem-graph/rem-graph.db，无需 Docker 或托管服务，还支持 --read-only 只读演示模式。",
        bullets: [
          "默认仅监听 127.0.0.1:4747 并执行严格 Host/Origin 校验。",
          "可视化探索可随时配合 CLI（rem-graph files、search、node）与 MCP explore 使用。",
          "随共享本机守护进程增量同步文件保存而实时刷新。",
        ],
        cta: { label: "了解 RemGraph 引擎 →", href: "/engine" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "arch-viewer-launch-zh",
              title: "启动本机 RemGraph 查看器",
              code: ARCH_VIEWER_CMD,
            },
            { id: "arch-cli-survey-zh", title: "在终端快速摸排代码库", code: ARCH_CLI_EXPLORE },
          ],
        },
      },
    ],
    cards: {
      eyebrow: "为新人上手与架构评审打造",
      title: "把陌生大型仓库转化为清晰心智模型",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "START 首页",
          title: "开箱即得的仓库全景",
          desc: "打开项目即呈现语言构成、高扇入核心符号、入口点与历史保存轨迹。",
        },
        {
          tag: "保存轨迹",
          title: "可复用的代码导览",
          desc: "将多步排查路径保存至 .rem-graph/ui/trails/，团队成员一键复现理解链路。",
        },
        {
          tag: "地图导出",
          title: "永不过时的 RFC 图表",
          desc: "直接从实时索引导出按依赖分层的 SVG 或 PNG 架构图。",
        },
      ],
    },
    related: {
      eyebrow: "探索更多场景",
      title: "将全景架构探索与深度图谱工具结合",
      allCta: "浏览全部应用场景 →",
      allHref: "/use-cases",
      items: [
        {
          tag: "知识图谱",
          title: "代码库知识图谱",
          desc: "深入了解 38 种解析器、MVCC SQLite/FTS5 Schema v13 与 Godot 静态分析。",
          cta: "查看知识图谱 →",
          href: "/knowledge-graph",
        },
        {
          tag: "链路追踪",
          title: "调用图与执行流追踪",
          desc: "逐跳追踪真实调用链、查看解析置信度与多工作树分支差异。",
          cta: "查看执行流追踪 →",
          href: "/execution-flow-tracing",
        },
        {
          tag: "风险与死代码",
          title: "死代码与回归风险检测",
          desc: "在 CI 中自动捕获循环导入、爆炸半径与未引用符号。",
          cta: "查看风险检测 →",
          href: "/risk-and-dead-code",
        },
      ],
    },
    faq: {
      eyebrow: "架构探索常见问题",
      title: "关于 360° 可视化探索与查看器的疑问",
      items: [
        {
          question: "RemGraph 查看器会向网络发送代码或遥测数据吗？",
          answer:
            "绝不会。REM_GRAPH_UI=1 rem-graph ui 仅在 127.0.0.1:4747 上提供本机 Svelte 界面并执行严格的 Host 与 Origin 校验，一切数据留在本地。",
        },
        {
          question: "如何在大型仓库里快速查出模块 A 是怎么调用到模块 B 的？",
          answer:
            "在查看器中按 Ctrl+K（或 ⌘K）输入 A → B 路径查询，RemGraph 会直接从 SQLite/FTS5 计算确定性调用/依赖路径并展开为可交互轨迹。",
        },
        {
          question: "保存的轨迹可以用于团队新人 Onboarding 吗？",
          answer:
            "可以。轨迹以纯 JSON 保存于 .rem-graph/ui/trails/ 下，可按需分享或单独取消忽略，与仓库中版本化的 terms.json、flows/*.json 配合使用（同时保持 rem-graph.db 在 .gitignore 中）。",
        },
      ],
    },
    cta: {
      eyebrow: "一览全局架构",
      title: "几秒内在本机交互式探索整个代码库架构",
      subtitle: "使用 RemGraph 一次索引，立即在 127.0.0.1 打开 7 视图交互查看器。",
      primaryCta: { label: "下载安装 RemGraph →", href: "/download" },
      secondaryCta: { label: "了解浏览器查看器", href: "/viewer" },
    },
  },

  vi: {
    slug: "architecture-exploration",
    hero: {
      eyebrow: "KHÁM PHÁ KIẾN TRÚC & PHỤ THUỘC 360°",
      title: "Hiểu bất kỳ kho mã lạ nào chỉ trong vài phút — bằng trực quan.",
      subtitle:
        "Khám phá kho mã đa ngôn ngữ trên 38 trình trích xuất với RemGraph Viewer: Bản đồ kiến trúc phân tầng phụ thuộc, Cây kế thừa kiểu, File Outline, tìm đường đi A → B bằng Ctrl+K và lưu lịch sử điều tra ngay trên 127.0.0.1.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Khám phá RemGraph Viewer", href: "/viewer" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "architecture-explore",
        alt: "Đường ống khám phá kiến trúc 360 độ từ 38 trình trích xuất ngôn ngữ vào 7 chế độ xem cục bộ của RemGraph Viewer, xuất bản đồ SVG/PNG và lưu lịch sử trail",
        caption:
          "RemGraph Viewer chạy cục bộ trên 127.0.0.1:4747 với 7 chế độ xem tương tác, không gửi mã lên đám mây.",
      },
    },
    stats: [
      { value: "7 Chế độ xem", label: "Start, Symbol, Hierarchy, File, Flow, Map, Dead" },
      { value: "38 Extractors", label: "Kho mã đa ngôn ngữ hợp nhất trong 1 đồ thị" },
      { value: "Ctrl+K / ⌘K", label: "Tìm nhanh symbol, tệp & đường đi A → B" },
      { value: "SVG & PNG", label: "Xuất bản đồ kiến trúc trực tiếp từ UI" },
    ],
    comparison: {
      eyebrow: "VÌ SAO CẦN KHÁM PHÁ TRỰC QUAN 360°",
      title: "Sơ đồ wiki lỗi thời & hàng chục tab mở so với Bản đồ kiến trúc trực tiếp",
      description:
        "Lập trình viên mới thường mất hàng tuần bấm Go-to-Definition qua hàng chục tab trong khi sơ đồ vẽ tay đã cũ ngay tuần đầu. RemGraph dựng trực tiếp cấu trúc phụ thuộc thật từ SQLite/FTS5.",
      theme: "dark",
      left: {
        badge: "SƠ ĐỒ WIKI & MÊ CUNG TAB",
        title: "Hộp vẽ lỗi thời & mất mạch tư duy",
        tone: "muted",
        points: [
          "Sơ đồ vẽ tay bằng Lucidchart hay Mermaid sai lệch ngay khi tách hoặc đổi tên module.",
          "Nhảy qua 30 tab trình soạn thảo dễ quên mất điểm đầu đi thế nào tới tầng lưu trữ.",
          "Cây kế thừa kiểu và các nút thắt fan-in cao bị ẩn hoàn toàn trong cây thư mục phẳng.",
          "Công cụ trực quan hóa đám mây buộc phải đẩy mã nguồn nội bộ ra khỏi máy.",
        ],
      },
      right: {
        badge: "KHÁM PHÁ 360° CÙNG REMGRAPH",
        title: "Bản đồ trực tiếp trên loopback & lịch sử trail lưu được",
        tone: "accent",
        points: [
          "Architecture Map tự động xếp tầng phụ thuộc thực tế từ index tree-sitter cục bộ.",
          "Màn hình Start tự nổi bật cơ cấu ngôn ngữ, điểm vào và các hub fan-in cao nhất.",
          "Lưu lịch sử điều tra tại .rem-graph/ui/trails/ và xuất bản đồ ra SVG hoặc PNG.",
          "Chỉ chạy trên 127.0.0.1 kèm kiểm tra Host/Origin — không telemetry, không tải mã lên.",
        ],
      },
    },
    splits: [
      {
        eyebrow: "CÂY KẾ THỪA KIỂU & FILE OUTLINE",
        title: "Duyệt class, trait, interface và độ phụ thuộc module rõ ràng",
        description:
          "Chuyển mượt giữa chuỗi gọi Symbol, Cây kế thừa kiểu và File Outline hiển thị số cạnh vào/ra cùng danh sách import — hoàn toàn dựa trên trích xuất tree-sitter xác định.",
        bullets: [
          "Xem extends, implements và các bản cài đặt trait mà không phải chờ language server nặng nề.",
          "File Outline chỉ rõ các tệp bị phụ thuộc chéo dày đặc ở mức từng symbol.",
          "Nhấn Ctrl+K / ⌘K để nhảy tới mọi symbol, tệp hoặc tính đường gọi ngắn nhất A → B.",
        ],
        cta: { label: "Đọc tham chiếu Viewer (English) →", href: "/docs/reference/ui" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-hierarchy-light.webp",
          darkSrc: "/screens/viewer-hierarchy-dark.webp",
          width: 1440,
          height: 900,
          alt: "Chế độ Type Hierarchy của RemGraph Viewer hiển thị kế thừa lớp, interface và trait cạnh mã nguồn nguyên văn",
          caption:
            "Chế độ Type Hierarchy: lần theo cây kế thừa và bản cài đặt mà không mất dấu hành trình.",
        },
      },
      {
        eyebrow: "LĂNG KÍNH PHỤ THUỘC MỨC TỆP",
        title: "Soát ranh giới module và điểm nóng onboarding trong nháy mắt",
        description:
          "Trong buổi review kiến trúc hay onboarding thành viên mới, mở File Outline của bất kỳ tệp nào để thấy đủ symbol định nghĩa, số caller gọi vào và cạnh import đi ra — rồi bước thẳng sang Bản đồ kiến trúc phân tầng.",
        bullets: [
          "Phát hiện ngay god-module và các cạnh import ngược tầng không mong muốn.",
          "Thanh Trail ghi lại từng bước bấm để xem lại hoặc lưu thành bài dẫn nhập onboarding.",
          "Xuất sơ đồ SVG hoặc PNG sắc nét cho tài liệu RFC và ADR.",
        ],
        cta: { label: "Đọc hướng dẫn Viewer →", href: "/docs/guide/viewer" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-file-light.webp",
          darkSrc: "/screens/viewer-file-dark.webp",
          width: 1440,
          height: 900,
          alt: "Chế độ File Outline của RemGraph Viewer hiển thị danh sách symbol, số cạnh vào/ra và import module",
          caption:
            "Chế độ File Outline: nhìn rõ fan-in, fan-out mức symbol và import module trên một màn hình.",
        },
      },
      {
        eyebrow: "MỘT LỆNH TRÊN LOOPBACK CỤC BỘ",
        title: "Khởi chạy cục bộ trong vài giây — dùng chung đồ thị với CLI và MCP",
        description:
          "RemGraph Viewer đọc thẳng tệp .rem-graph/rem-graph.db đang phục vụ CLI trên terminal và các coding agent MCP. Không cần Docker, không cổng đám mây, có sẵn --read-only cho buổi trình bày.",
        bullets: [
          "Gắn chặt vào 127.0.0.1:4747 kèm xác thực Host và Origin.",
          "Kết hợp linh hoạt giữa khám phá trực quan với CLI (rem-graph files, search, node) và MCP explore.",
          "Tự cập nhật khi daemon cục bộ dùng chung lập lại index sau lúc lưu tệp.",
        ],
        cta: { label: "Khám phá RemGraph Engine →", href: "/engine" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "arch-viewer-launch-vi",
              title: "khởi chạy RemGraph Viewer cục bộ",
              code: ARCH_VIEWER_CMD,
            },
            {
              id: "arch-cli-survey-vi",
              title: "khảo sát kho mã từ terminal",
              code: ARCH_CLI_EXPLORE,
            },
          ],
        },
      },
    ],
    cards: {
      eyebrow: "THIẾT KẾ CHO ONBOARDING & REVIEW RFC",
      title: "Biến kho mã xa lạ thành bản đồ tư duy rõ ràng",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "START VIEW",
          title: "Định hướng kho mã tức thì",
          desc: "Thấy ngay cơ cấu ngôn ngữ, hub fan-in cao, điểm vào chính và các trail đã lưu khi vừa mở dự án.",
        },
        {
          tag: "SAVED TRAILS",
          title: "Hành trình điều tra tái sử dụng",
          desc: "Lưu chuỗi điều tra nhiều bước tại .rem-graph/ui/trails/ để chia sẻ lộ trình đọc mã cho đồng đội.",
        },
        {
          tag: "XUẤT BẢN ĐỒ",
          title: "Sơ đồ RFC luôn khớp thực tế",
          desc: "Xuất Bản đồ kiến trúc phân tầng phụ thuộc sang SVG hoặc PNG trực tiếp từ mã nguồn đã lập index.",
        },
      ],
    },
    related: {
      eyebrow: "KHÁM PHÁ THÊM TÌNH HUỐNG",
      title: "Kết hợp khám phá kiến trúc trực quan với công cụ đồ thị chuyên sâu",
      allCta: "Xem tất cả trường hợp sử dụng →",
      allHref: "/use-cases",
      items: [
        {
          tag: "ĐỒ THỊ TRI THỨC",
          title: "Đồ thị tri thức Codebase",
          desc: "Tìm hiểu đủ 38 trình trích xuất, MVCC SQLite/FTS5 Schema v13 và phân tích Godot tĩnh.",
          cta: "Khám phá Đồ thị tri thức →",
          href: "/knowledge-graph",
        },
        {
          tag: "TRUY VẾT LUỒNG",
          title: "Truy vết Đồ thị gọi & Luồng thực thi",
          desc: "Lần theo chuỗi gọi từng bước kèm độ tin cậy phân giải và đối chiếu nhánh.",
          cta: "Khám phá Truy vết luồng →",
          href: "/execution-flow-tracing",
        },
        {
          tag: "RỦI RO & DEAD CODE",
          title: "Phát hiện Rủi ro & Dead-Code",
          desc: "Chặn vòng lặp import, blast radius và symbol không dùng tới ngay trên CI.",
          cta: "Khám phá Phát hiện rủi ro →",
          href: "/risk-and-dead-code",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP VỀ KHÁM PHÁ KIẾN TRÚC",
      title: "Giải đáp về khám phá trực quan 360° & Viewer",
      items: [
        {
          question: "RemGraph Viewer có gửi mã nguồn hay telemetry ra mạng không?",
          answer:
            "Không bao giờ. REM_GRAPH_UI=1 rem-graph ui chạy giao diện Svelte cục bộ trên 127.0.0.1:4747 với kiểm tra Host và Origin nghiêm ngặt. Mọi dữ liệu ở nguyên trên máy bạn.",
        },
        {
          question: "Làm sao tìm xem module A đi tới module B bằng cách nào trong repo lớn?",
          answer:
            "Nhấn Ctrl+K (hoặc ⌘K) trong RemGraph Viewer và nhập truy vấn đường đi A → B. RemGraph tính đường gọi/phụ thuộc xác định thẳng từ SQLite/FTS5 và mở thành trail tương tác.",
        },
        {
          question: "Có thể dùng saved trails cho tài liệu onboarding đội ngũ không?",
          answer:
            "Có. Các trail được lưu dưới dạng tệp JSON thuần trong .rem-graph/ui/trails/ — bạn có thể chia sẻ hoặc bỏ ignore riêng các tệp trail song song với terms.json và flows/*.json trong Git (trong khi vẫn giữ rem-graph.db trong .gitignore).",
        },
      ],
    },
    cta: {
      eyebrow: "NHÌN TRỌN ĐỒ THỊ",
      title: "Khám phá kiến trúc kho mã cục bộ chỉ trong vài giây",
      subtitle:
        "Lập index một lần với RemGraph và mở ngay Viewer 7 chế độ xem tương tác trên 127.0.0.1.",
      primaryCta: { label: "Cài đặt RemGraph →", href: "/download" },
      secondaryCta: { label: "Khám phá Viewer UI", href: "/viewer" },
    },
  },
};
