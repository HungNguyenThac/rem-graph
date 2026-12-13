import type { LocalizedProductPage } from "../product-types";

const VIEWER_LAUNCH_CMD = `REM_GRAPH_UI=1 rem-graph ui                # current indexed project (127.0.0.1:4747)
REM_GRAPH_UI=1 rem-graph ui ~/code/my-app  # another indexed project
REM_GRAPH_UI=1 rem-graph ui --no-open      # print URL without opening browser
REM_GRAPH_UI=1 rem-graph ui --read-only    # refuse all writes (trails, flows, terms)`;

export const VIEWER_DATA: LocalizedProductPage = {
  en: {
    slug: "viewer",
    hero: {
      eyebrow: "REMGRAPH VIEWER UI · PREVIEW · LOCAL LOOPBACK",
      title: "Visualize your codebase directly from its local index.",
      subtitle:
        "Launch the embedded browser viewer over .rem-graph/ with REM_GRAPH_UI=1 rem-graph ui. Inspect Symbol callers/callees, trace call paths, manage Business Flows, Query Terms, Layer-Lens, dependency-layered Architecture Maps, and Dead Code locally on 127.0.0.1.",
      primaryCta: { label: "Download RemGraph", href: "/download" },
      secondaryCta: { label: "Read Viewer Guide", href: "/docs/guide/viewer" },
      theme: "light",
      visual: {
        kind: "image",
        lightSrc: "/screens/viewer-home-light.webp",
        darkSrc: "/screens/viewer-home-dark.webp",
        width: 1440,
        height: 900,
        alt: "RemGraph Viewer start page showing index composition, saved trails, most depended-on symbols, entry points, and files by language",
        caption:
          "Start view: index composition, saved trails, high-fan-in symbols, entry points, and language breakdown.",
      },
    },
    stats: [
      {
        value: "10 views",
        label: "Start, Symbol, File, Flow, Map, Business flows, Terms, Layers, Dead code, Trails",
      },
      { value: "127.0.0.1", label: "Loopback-only server with Host/Origin checks" },
      { value: "Ctrl+K / ⌘K", label: "Instant symbol, file, or A → B path search" },
      { value: "SVG & PNG", label: "Export architecture maps straight from the UI" },
    ],
    splits: [
      {
        eyebrow: "SYMBOL & TYPE HIERARCHY",
        title: "Callers on the left, verbatim source in the center, callees on the right",
        description:
          "Every call site is marked in the gutter and linked directly to its target. Check 3-hop blast radius (production and test files) and follow type hierarchies for classes, interfaces, and traits without losing your trail.",
        bullets: [
          "Trail bar records every step you clicked and can be saved locally under .rem-graph/ui/trails/.",
          "Dynamic dispatch through traits or interfaces with multiple implementations is flagged explicitly.",
          "Click any file to open the File Outline with incoming/outgoing symbol counts and imports.",
        ],
        cta: { label: "Open Viewer Reference →", href: "/docs/reference/ui" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-symbol-light.webp",
          darkSrc: "/screens/viewer-symbol-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Symbol view showing callers on the left, annotated source in the middle, and callees on the right",
          caption:
            "Symbol view: callers, live annotated source, callees, and 3-hop blast radius in one screen.",
        },
      },
      {
        eyebrow: "FLOW & CALL-PATH INSPECTOR",
        title: "Trace how A reaches B — hop by hop with resolution confidence",
        description:
          'Ask "how does checkout reach tax" in the command palette and step through every hop opened at the exact call line, backed by a table showing resolution confidence for every edge.',
        bullets: [
          "Each hop card opens straight to the calling line in verbatim source.",
          "Clearly explains when no static call chain exists (callbacks, runtime registration, or reflection).",
          "Matches the exact graph facts served to coding agents over CLI and MCP.",
        ],
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-flow-light.webp",
          darkSrc: "/screens/viewer-flow-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Flow view showing hop-by-hop call path cards opened at each calling line plus edge confidence table",
          caption:
            "Flow view: step-by-step call path from CLI entry point to the shared engine with edge confidence.",
        },
      },
      {
        eyebrow: "ARCHITECTURE MAP",
        title: "Dependency-layered module maps ready for design reviews",
        description:
          "Groups files into modules and layers them strictly by dependency direction — entry points on top, foundations at the bottom — with edge thickness reflecting call, import, and type weight.",
        bullets: [
          "Pick any subfolder and grouping depth on the right panel to zoom from workspace crates down to packages.",
          "One-click Copy image and Download SVG for PR descriptions, ADRs, and onboarding docs.",
          "Automatically follows light and dark mode with responsive mobile tab navigation below 600 px.",
        ],
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-map-light.webp",
          darkSrc: "/screens/viewer-map-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Architecture Map laying out workspace modules by dependency layer with symbol and file counts",
          caption:
            "Architecture Map: modules layered above their dependencies with Copy image and Download SVG export.",
        },
      },
      {
        eyebrow: "BUSINESS FLOWS (#/flows)",
        title: "Inspect and edit declared multi-step workflows in the browser",
        description:
          "Static call graphs stop at event buses, job queues, UI screens, and E2E tests. The Business Flows view reads .rem-graph/flows/<id>.json live, verifies every step against the current index, and lets teams maintain workflow specs directly alongside code.",
        bullets: [
          "Checks every step's resolution status (ok, moved, ambiguous, or missing) and marks which transitions have observed static calls versus declared via handoffs.",
          "Create, edit, and delete flows in place with symbol search autocomplete and optimistic revision checks (HTTP 409 on disk conflicts) — disabled automatically under --read-only.",
          "Uses the exact same JSON declarations that rem_graph_explore, rem_graph_node, and rem-graph flows check enforce in agent sessions and CI.",
        ],
        cta: { label: "Read Business Flows Guide →", href: "/docs/guide/flows" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "business-flows",
          alt: "Interactive Business Flows diagram comparing verified steps on main against a drifted refactor branch",
          caption:
            "Business Flows: verify declared steps against the live index and catch drift before merge.",
        },
      },
      {
        eyebrow: "QUERY TERMS (#/terms)",
        title: "Keep domain vocabulary aligned with real symbols — zero LLM calls",
        description:
          "Tickets and specs speak your team's domain language while source files hold internal identifiers. The Query Terms screen exposes .rem-graph/terms.json (or [terms] file) with broken entries sorted first so vocabulary never silently drifts.",
        bullets: [
          "Filter by phrase or symbol name, inspect normalization clashes, and jump straight to each mapped symbol or the Business Flows running through it.",
          "Edit phrases, update target symbols, and reorder row priority right in the browser (earlier rows win on equal-length matches), protected by revision checks and --read-only.",
          "Directly powers Terms Gate, lifting explore hit rate from 17% to 96% on declared team phrases.",
        ],
        cta: { label: "Read Project Terms Guide →", href: "/docs/guide/terms" },
        theme: "light",
        visual: {
          kind: "flow",
          diagram: "terms-hybrid",
          alt: "Terms Gate pipeline mapping declared domain phrases in terms.json straight to indexed code symbols",
          caption:
            "Query Terms: maintain project phrases that lift explore and semantic hit rate without external LLMs.",
        },
      },
      {
        eyebrow: "LAYER-LENS (#/layers)",
        title: "See the active worktree lens and per-branch file diffs at a glance",
        description:
          "When parallel Git worktrees share one root SQLite index via rem-graph init --parent, the Layers view shows the exact lens chain the viewer is reading through, parent epoch pins, and whether any branch is due for re-anchoring.",
        bullets: [
          "Displays the active lens breadcrumb (root@pin → child) and full branch hierarchy with epoch, own-file count, and parent drift notices.",
          "Expand any child branch layer to inspect added (+), modified (~), and deleted (−) files against its parent and jump straight into File view.",
          "Shares one physical index on main with ~3.0 MiB per isolated worktree layer while keeping branch queries strictly isolated.",
        ],
        cta: { label: "Read Layer-Lens Guide →", href: "/docs/guide/layer-lens" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "layer-lens-isolation",
          alt: "Interactive Layer-Lens diagram comparing Worktree A on main with isolated Worktree B delta layer",
          caption:
            "Layer-Lens: inspect the active viewer lens, parent pins, and per-branch file deltas without duplicating the index.",
        },
      },
      {
        eyebrow: "DEAD CODE AUDIT & SAFE LOOPBACK LAUNCH",
        title: "Spot unreferenced symbols with transparent exclusions",
        description:
          "Dead code lists symbols nothing in the index reaches, largest first, alongside an explicit exclusion panel showing why exported APIs, test files, and component markup hooks were kept out.",
        bullets: [
          "Read-only over your index: never rebuilds or mutates .rem-graph/rem-graph.db.",
          "Binds strictly to 127.0.0.1 (port 4747 or next free port across 4747–4766) and rejects foreign Host/Origin headers.",
          "Pass --read-only when sharing screens to disable all writes (trails, Business flows, and Query terms).",
        ],
        theme: "dark",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-dead-light.webp",
          darkSrc: "/screens/viewer-dead-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Dead Code view listing unreferenced symbols alongside the exclusion breakdown panel",
          caption:
            "Dead Code view: unreferenced symbols ranked by size with transparent exclusion reasons.",
        },
      },
    ],
    cards: {
      eyebrow: "LAUNCH LOCALLY",
      title: "Preview flag & zero-config loopback startup",
      description:
        "Index once with rem-graph init ., then open the embedded Svelte viewer whenever you want visual exploration.",
      theme: "surface",
      cols: 2,
      items: [
        {
          tag: "COMMAND",
          title: "REM_GRAPH_UI=1 rem-graph ui",
          desc: "Starts the embedded UI on 127.0.0.1:4747 (or next free port). Add --no-open to print the URL or --read-only to disable all writes (trails, flows, and terms).",
        },
        {
          tag: "SECURITY BOUNDARY",
          title: "Local loopback only",
          desc: "Never listens on 0.0.0.0, validates Host and Origin headers on every request, and opens only indexed files inside your project root.",
        },
      ],
    },
    faq: {
      eyebrow: "VIEWER FAQ",
      title: "Questions about the browser viewer",
      items: [
        {
          question: "Why does the viewer require REM_GRAPH_UI=1?",
          answer:
            "The browser viewer is currently in Preview. Gating it behind REM_GRAPH_UI=1 keeps the default CLI surface focused while letting teams opt in to visual Symbol, Flow, Map, and Dead Code views today.",
        },
        {
          question: "Does the viewer send my code to an external server?",
          answer:
            "Never. The entire Svelte bundle is embedded inside the rem-graph binary and served from 127.0.0.1 directly off your local SQLite index.",
        },
        {
          question: "What does the viewer write to disk?",
          answer:
            "Nothing unless you explicitly save a code-reading trail (.rem-graph/ui/trails/), a Business flow (.rem-graph/flows/<id>.json), or Query terms (terms.json). Passing --read-only disables all three writes.",
        },
      ],
    },
    cta: {
      eyebrow: "EXPLORE VISUALLY",
      title: "Install RemGraph and open your repository map",
      subtitle:
        "Run rem-graph init . followed by REM_GRAPH_UI=1 rem-graph ui to inspect Symbols, Flows, and Architecture Maps locally.",
      primaryCta: { label: "Download RemGraph →", href: "/download" },
      secondaryCta: { label: "Explore CLI & MCP Tools", href: "/tools" },
    },
  },

  zh: {
    slug: "viewer",
    hero: {
      eyebrow: "REMGRAPH 浏览器查看器 · 预览 · 本机回环",
      title: "基于本机索引，直接可视化你的代码库结构。",
      subtitle:
        "运行 REM_GRAPH_UI=1 rem-graph ui 即可在 127.0.0.1 启动内嵌浏览器查看器，直观查看符号调用关系、调用路径、Business Flows、Query Terms、Layer-Lens、分层架构地图与死代码审计。",
      primaryCta: { label: "下载安装 RemGraph", href: "/download" },
      secondaryCta: { label: "阅读查看器指南", href: "/docs/guide/viewer" },
      theme: "light",
      visual: {
        kind: "image",
        lightSrc: "/screens/viewer-home-light.webp",
        darkSrc: "/screens/viewer-home-dark.webp",
        width: 1440,
        height: 900,
        alt: "RemGraph 查看器起始页：展示索引构成、已保存路径、高频被依赖符号、程序入口与各语言文件分布",
        caption: "起始页：一览索引构成、已保存阅读轨迹、高频核心符号、入口点与语言统计。",
      },
    },
    stats: [
      {
        value: "10 个视图",
        label: "Start、Symbol、File、Flow、Map、Business flows、Terms、Layers、Dead code、Trails",
      },
      { value: "127.0.0.1", label: "仅监听本机回环并校验 Host/Origin" },
      { value: "Ctrl+K / ⌘K", label: "秒搜符号、文件或 A → B 调用路径" },
      { value: "SVG & PNG", label: "一键复制图片或导出架构矢量图" },
    ],
    splits: [
      {
        eyebrow: "符号与类型继承视图",
        title: "左看调用方、中看原文源码、右看被调用方",
        description:
          "中间栏呈现带调用标记的真实源码，左侧按文件聚合 callers，右侧列出 callees，下方实时统计 3 跳爆炸半径（区分生产代码与测试文件）。",
        bullets: [
          "顶部轨迹栏记录你的阅读跳转路径，可保存至 .rem-graph/ui/trails/ 复盘。",
          "对类、接口或 Trait 自动展示上下游继承树，并标出多实现动态分发点。",
          "点击任意文件即可切换到文件大纲视图，查看入度/出度与导入依赖。",
        ],
        cta: { label: "查看查看器参考 (English) →", href: "/docs/reference/ui" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-symbol-light.webp",
          darkSrc: "/screens/viewer-symbol-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器符号视图：左栏调用方、中栏带调用标记源码、右栏被调用函数",
          caption: "符号视图：同屏查看调用方、源码行号、被调用方与 3 跳影响面。",
        },
      },
      {
        eyebrow: "调用路径与流程视图",
        title: "逐跳追踪 A 如何到达 B，每条边附带消解置信度",
        description:
          "在命令面板直接输入“how does checkout reach tax”，每跳以卡片展开到确切调用行，下方表格列出每一步调用的来源位置与置信度。",
        bullets: [
          "每张跳转卡片精准定位到发起下一跳调用的源码行。",
          "若不存在静态调用链，明确提示可能原因（回调、动态注册或反射）。",
          "与 CLI 和 MCP 返回给编码助手的图谱事实完全一致。",
        ],
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-flow-light.webp",
          darkSrc: "/screens/viewer-flow-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器流程视图：展示多跳调用卡片与每跳置信度明细表",
          caption: "流程视图：从 CLI 入口到核心引擎的逐跳源码路径与边置信度。",
        },
      },
      {
        eyebrow: "分层架构地图",
        title: "按依赖层级自动排布模块，评审与入职即开即用",
        description:
          "将目录文件聚合为模块并按依赖关系分层——入口在上、底层基础设施在下，连线粗细直接映射跨模块调用、导入与类型引用数量。",
        bullets: [
          "右侧面板可随时切换目标子目录与分组深度，从 workspace 下钻到具体包。",
          "支持一键 Copy image 与 Download SVG，直接贴入 PR 描述与架构文档。",
          "自动跟随系统明暗主题，600 px 以下自动切换移动端标签栏。",
        ],
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-map-light.webp",
          darkSrc: "/screens/viewer-map-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器架构地图：按依赖层级排列各模块并标注符号与文件数量",
          caption: "架构地图：自动按依赖方向分层，支持一键复制图片与导出 SVG。",
        },
      },
      {
        eyebrow: "业务流程（BUSINESS FLOWS · #/flows）",
        title: "在浏览器中直接核验与维护多步骤业务流程",
        description:
          "静态调用图会在事件总线、异步队列、UI 页面与端到端测试处中断。Business Flows 视图直读 .rem-graph/flows/<id>.json，实时核验每一步在当前索引中的解析状态，并支持直接在页面上新增和编辑。",
        bullets: [
          "逐步骤标注 ok、moved、ambiguous 或 missing，并区分索引已证实的静态调用与声明式 via 跨边界交接。",
          "支持符号搜索自动补全与乐观版本冲突保护（磁盘并行修改时返回 HTTP 409），传入 --read-only 时自动禁用编辑。",
          "与 rem_graph_explore、rem_graph_node 以及 CI 中的 rem-graph flows check 共用同一份 JSON 声明。",
        ],
        cta: { label: "阅读业务流程指南 →", href: "/docs/guide/flows" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "business-flows",
          alt: "交互式 Business Flows 示意图：对比 main 分支已验证步骤与重构分支的漂移检测",
          caption: "Business Flows：对照实时索引校验业务流程步骤，在合并前发现符号漂移。",
        },
      },
      {
        eyebrow: "项目术语表（QUERY TERMS · #/terms）",
        title: "让团队业务用语始终对齐真实符号——全程零 LLM 调用",
        description:
          "需求工单和文档使用业务术语，源码里则是内部标识符。Query Terms 视图直观展示 .rem-graph/terms.json（或 [terms] file），并将缺失或冲突条目排在最前，防止术语表悄然失效。",
        bullets: [
          "支持按短语或符号名过滤，高亮归一化冲突组，并一键跳转至对应符号视图或途经的 Business Flows。",
          "可直接在浏览器增删短语、修改目标符号与调整行顺序（等长匹配时靠前的行优先），受版本冲突校验与 --read-only 保护。",
          "直接驱动 Terms Gate，在已声明团队短语上将 explore 命中率从 17% 提升至 96%。",
        ],
        cta: { label: "阅读项目术语表指南 →", href: "/docs/guide/terms" },
        theme: "light",
        visual: {
          kind: "flow",
          diagram: "terms-hybrid",
          alt: "Terms Gate 流程图：将 terms.json 中的业务短语确定性映射到代码索引符号",
          caption: "Query Terms：维护项目业务短语映射，无需外部 LLM 即可显著提升检索命中率。",
        },
      },
      {
        eyebrow: "多分支工作树（LAYER-LENS · #/layers）",
        title: "一眼看清当前查看器透镜链与各分支增量变更",
        description:
          "当多个 Git worktree 通过 rem-graph init --parent 共享同一份 main 根索引时，Layers 视图清晰呈现当前读取的透镜链路、父分支 epoch 钉选版本，以及哪些分支需要重新锚定（re-anchor）。",
        bullets: [
          "顶部展示当前透镜链（root@pin → child），下方以树状列出各分支层的 epoch、自有文件数与落后父层的漂移提示。",
          "展开任意子分支层即可查看相对父层的新增（+）、修改（~）与删除（−）文件清单，并一键跳入文件视图。",
          "所有分支共用一份主索引，每个隔离子层仅约 3.0 MiB，保持跨分支查询彻底隔离。",
        ],
        cta: { label: "阅读 Layer-Lens 指南 →", href: "/docs/guide/layer-lens" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "layer-lens-isolation",
          alt: "交互式 Layer-Lens 示意图：对比 main 工作树 A 与隔离特性工作树 B 的调用差异",
          caption: "Layer-Lens：查看当前透镜链、父层钉选与分支级文件差异，无需复制整份索引。",
        },
      },
      {
        eyebrow: "死代码审计与本机安全边界",
        title: "发现零静态引用符号，同时透明说明排除项",
        description:
          "按代码体量从大到小列出图谱中无入边可达的符号，并在右侧明确列出为何排除导出 API、测试文件及模板组件入口。",
        bullets: [
          "对索引完全只读：不会重建或修改 .rem-graph/rem-graph.db。",
          "仅绑定 127.0.0.1（默认 4747 端口，占用时在 4747–4766 顺延），拒绝非法 Host/Origin 请求。",
          "演示或只读评审时可加 --read-only，禁止全部写入（轨迹、Business flows 与 Query terms）。",
        ],
        theme: "dark",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-dead-light.webp",
          darkSrc: "/screens/viewer-dead-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器死代码视图：列出未引用符号并在右侧解释排除原因",
          caption: "死代码视图：按体量排序无静态引用符号，右侧透明列出排除规则。",
        },
      },
    ],
    cards: {
      eyebrow: "本机启动方式",
      title: "预览开关与零配置回环访问",
      description: "用 rem-graph init . 建好索引后，随时拉起内嵌在二进制中的 Svelte 界面。",
      theme: "surface",
      cols: 2,
      items: [
        {
          tag: "启动命令",
          title: "REM_GRAPH_UI=1 rem-graph ui",
          desc: "默认在 127.0.0.1:4747 启动（端口占用自动顺延）；支持 --no-open 仅打印地址，--read-only 禁止全部写入（轨迹、flows 与 terms）。",
        },
        {
          tag: "安全边界",
          title: "严格本机回环隔离",
          desc: "绝不监听 0.0.0.0，每次请求校验 Host 与 Origin，且仅允许读取项目索引内的受控源码文件。",
        },
      ],
    },
    faq: {
      eyebrow: "查看器常见问题",
      title: "关于预览界面与数据安全",
      items: [
        {
          question: "为什么需要设置 REM_GRAPH_UI=1 才能打开？",
          answer:
            "浏览器查看器目前处于 Preview 阶段。通过环境变量显式开启既保持默认 CLI 简洁，又方便需要可视化代码导航的团队即刻体验。",
        },
        {
          question: "查看器会把代码发送到外部服务器吗？",
          answer:
            "绝不会。整个 Svelte 前端资源已静态嵌入 rem-graph 二进制内部，仅在 127.0.0.1 直读本机 SQLite 索引。",
        },
        {
          question: "打开查看器会修改项目文件吗？",
          answer:
            "不会修改源码或索引；仅在你主动保存时写入阅读轨迹（.rem-graph/ui/trails/）、Business flows（.rem-graph/flows/<id>.json）或 Query terms（terms.json），加上 --read-only 后三类写入全部禁用。",
        },
      ],
    },
    cta: {
      eyebrow: "可视化探索代码库",
      title: "安装 RemGraph，打开你的项目架构地图",
      subtitle:
        "执行 rem-graph init . 与 REM_GRAPH_UI=1 rem-graph ui，在本机浏览器直读符号、流程与架构图。",
      primaryCta: { label: "前往安装页面 →", href: "/download" },
      secondaryCta: { label: "了解 CLI 与 MCP 工具", href: "/tools" },
    },
  },

  vi: {
    slug: "viewer",
    hero: {
      eyebrow: "REMGRAPH VIEWER · PREVIEW · CHỈ CHẠY CỤC BỘ",
      title: "Trực quan hóa codebase ngay từ index trên máy.",
      subtitle:
        "Mở giao diện web nhúng sẵn trên .rem-graph/ bằng lệnh REM_GRAPH_UI=1 rem-graph ui. Xem callers/callees của symbol, lần theo call path, quản lý Business Flows, Query Terms, Layer-Lens, bản đồ module và dead code ngay tại 127.0.0.1.",
      primaryCta: { label: "Tải xuống RemGraph", href: "/download" },
      secondaryCta: { label: "Đọc hướng dẫn Viewer", href: "/docs/guide/viewer" },
      theme: "light",
      visual: {
        kind: "image",
        lightSrc: "/screens/viewer-home-light.webp",
        darkSrc: "/screens/viewer-home-dark.webp",
        width: 1440,
        height: 900,
        alt: "Màn hình Start của RemGraph Viewer hiển thị thống kê index, symbol được phụ thuộc nhiều nhất, điểm vào, Business Flows, Query Terms, Layer-Lens, trail đã lưu và ngôn ngữ",
        caption:
          "Màn hình Start: tổng quan index, symbol cốt lõi, entry points, Business Flows, Query Terms, Layer-Lens và trail đã lưu.",
      },
    },
    stats: [
      {
        value: "10 màn hình",
        label: "Start, Symbol, File, Flow, Map, Business flows, Terms, Layers, Dead code, Trails",
      },
      { value: "127.0.0.1", label: "Chỉ lắng nghe loopback, kiểm tra Host và Origin" },
      { value: "Ctrl+K / ⌘K", label: "Tìm nhanh symbol, file hoặc đường gọi A → B" },
      { value: "SVG & PNG", label: "Sao chép ảnh hoặc tải SVG bản đồ kiến trúc" },
    ],
    splits: [
      {
        eyebrow: "SYMBOL & PHÂN CẤP KIỂU",
        title: "Callers bên trái, mã nguồn ở giữa, callees bên phải",
        description:
          "Từng điểm gọi hàm được đánh dấu ngay ở lề code và nối thẳng sang cột callees. Bạn thấy ngay phạm vi ảnh hưởng 3 bước gọi (tách riêng file production và test) cùng cây kế thừa class, interface, trait mà không mất mạch đọc.",
        bullets: [
          "Thanh trail ghi lại từng symbol bạn vừa đi qua và cho phép lưu vào .rem-graph/ui/trails/ để mở lại sau.",
          "Đánh dấu rõ các lệnh gọi đa hình qua trait hoặc interface có nhiều bản cài đặt.",
          "Nhấn vào bất kỳ file nào để xem dàn ý symbol, số liên kết vào/ra và danh sách import.",
        ],
        cta: { label: "Xem tài liệu tham chiếu Viewer (English) →", href: "/docs/reference/ui" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-symbol-light.webp",
          darkSrc: "/screens/viewer-symbol-dark.webp",
          width: 1440,
          height: 900,
          alt: "Màn hình Symbol trong RemGraph Viewer: callers bên trái, mã nguồn đánh dấu điểm gọi ở giữa và callees bên phải",
          caption:
            "Màn hình Symbol: callers, mã nguồn gốc, callees và phạm vi ảnh hưởng 3 bước gọi trên cùng một khung nhìn.",
        },
      },
      {
        eyebrow: "FLOW · TRUY VẾT CALL PATH",
        title: "Lần theo đường đi từ A tới B qua từng bước gọi kèm độ tin cậy",
        description:
          'Gõ "how does checkout reach tax" trong thanh tìm kiếm để mở chuỗi thẻ từ đầu tới cuối, mỗi bước nhảy đúng tới dòng lệnh gọi tiếp theo kèm bảng mức độ tin cậy của từng liên kết.',
        bullets: [
          "Mỗi bước mở sẵn đúng dòng code gọi sang bước kế tiếp, không phải cuộn tìm thủ công.",
          "Nêu rõ khi không có chuỗi gọi tĩnh (do callback, đăng ký lúc chạy hoặc reflection).",
          "Dùng chung engine đồ thị với CLI và MCP nên kết quả khớp hệt những gì agent nhận được.",
        ],
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-flow-light.webp",
          darkSrc: "/screens/viewer-flow-dark.webp",
          width: 1440,
          height: 900,
          alt: "Màn hình Flow của RemGraph Viewer hiển thị chuỗi bước gọi mở đúng dòng code kèm bảng độ tin cậy",
          caption:
            "Màn hình Flow: chuỗi gọi từ lệnh CLI tới engine lõi kèm bảng độ tin cậy cho từng cạnh.",
        },
      },
      {
        eyebrow: "ARCHITECTURE MAP",
        title: "Bản đồ module phân tầng theo chiều phụ thuộc cho review thiết kế",
        description:
          "Gom file thành module rồi xếp tầng theo hướng phụ thuộc: lớp gọi nằm trên, nền tảng nằm dưới. Độ dày đường nối thể hiện số lượng lời gọi, import và tham chiếu kiểu giữa hai module.",
        bullets: [
          "Chọn thư mục con và độ sâu gom nhóm ở bảng bên phải để soi từ cấp crate xuống từng gói nhỏ.",
          "Dùng Copy image hoặc Download SVG để dán thẳng vào mô tả PR, ADR hoặc tài liệu onboarding.",
          "Tự đồng bộ giao diện sáng/tối và chuyển sang thanh tab gọn trên màn hình dưới 600 px.",
        ],
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-map-light.webp",
          darkSrc: "/screens/viewer-map-dark.webp",
          width: 1440,
          height: 900,
          alt: "Architecture Map trong RemGraph Viewer xếp tầng các module theo chiều phụ thuộc kèm số symbol và file",
          caption:
            "Architecture Map: module xếp tầng theo phụ thuộc, hỗ trợ Copy image và Download SVG.",
        },
      },
      {
        eyebrow: "BUSINESS FLOWS (#/flows)",
        title: "Kiểm tra và chỉnh sửa luồng nghiệp vụ nhiều bước ngay trên trình duyệt",
        description:
          "Đồ thị gọi tĩnh dừng lại ở event bus, hàng đợi job, màn hình UI và E2E test. Màn hình Business Flows đọc trực tiếp .rem-graph/flows/<id>.json, đối chiếu từng bước với index hiện tại và cho phép cập nhật ngay trong giao diện.",
        bullets: [
          "Báo rõ trạng thái từng bước (ok, moved, ambiguous, missing) và phân biệt lời gọi tĩnh quan sát được với liên kết khai báo qua via.",
          "Tạo, sửa và xóa flow ngay trên trình duyệt kèm gợi ý tên symbol và kiểm tra xung đột phiên bản (HTTP 409); tự khóa chỉnh sửa khi chạy --read-only.",
          "Dùng chung bộ tệp JSON mà rem_graph_explore, rem_graph_node và rem-graph flows check dùng cho agent và CI.",
        ],
        cta: { label: "Đọc hướng dẫn Business Flows →", href: "/docs/guide/flows" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "business-flows",
          alt: "Sơ đồ tương tác Business Flows so sánh các bước hợp lệ trên main với nhánh refactor bị lệch",
          caption:
            "Business Flows: đối chiếu từng bước nghiệp vụ với index thực tế và phát hiện lệch tên trước khi merge.",
        },
      },
      {
        eyebrow: "QUERY TERMS (#/terms)",
        title: "Giữ từ điển nghiệp vụ khớp đúng symbol thật — không gọi LLM",
        description:
          "Ticket và tài liệu sản phẩm dùng ngôn ngữ nghiệp vụ, còn mã nguồn dùng tên hàm nội bộ. Màn hình Query Terms hiển thị bảng ánh xạ từ .rem-graph/terms.json (hoặc [terms] file), đẩy mục lỗi lên đầu để sửa kịp thời.",
        bullets: [
          "Lọc nhanh theo cụm từ hoặc tên symbol, báo rõ các nhóm cụm từ trùng chuẩn hóa, và nhảy thẳng sang màn hình Symbol hoặc Business Flows liên quan.",
          "Sửa cụm từ, thêm symbol đích và đổi thứ tự ưu tiên ngay trên trình duyệt (hai cụm từ cùng độ dài thì dòng trên thắng), có kiểm tra xung đột revision và khóa theo --read-only.",
          "Nuôi trực tiếp Terms Gate, nâng tỉ lệ trúng của explore từ 17% lên 96% trên các cụm từ đội ngũ khai báo.",
        ],
        cta: { label: "Đọc hướng dẫn Project Terms →", href: "/docs/guide/terms" },
        theme: "light",
        visual: {
          kind: "flow",
          diagram: "terms-hybrid",
          alt: "Sơ đồ Terms Gate ánh xạ cụm từ nghiệp vụ trong terms.json thẳng tới symbol mã nguồn",
          caption:
            "Query Terms: quản lý từ vựng dự án giúp explore và semantic tìm trúng symbol mà không cần LLM.",
        },
      },
      {
        eyebrow: "LAYER-LENS (#/layers)",
        title: "Theo dõi lens đang xem và thay đổi file riêng của từng nhánh worktree",
        description:
          "Khi nhiều Git worktree dùng chung một root index trên main qua rem-graph init --parent, màn hình Layers hiển thị rõ chuỗi lens mà viewer đang đọc, mốc epoch gắn với nhánh cha và cảnh báo khi cần re-anchor.",
        bullets: [
          "Hiển thị chuỗi lens đang hoạt động (root@pin → child) cùng cây các layer kèm số epoch, số file riêng và độ trễ so với nhánh cha.",
          "Mở rộng bất kỳ layer nhánh con nào để xem đúng danh sách file thêm (+), sửa (~), xóa (−) so với cha và bấm nhảy thẳng vào màn hình File.",
          "Dùng chung một SQLite index trên main với khoảng 3.0 MiB cho mỗi layer worktree, giữ truy vấn tách bạch hoàn toàn giữa các nhánh.",
        ],
        cta: { label: "Đọc hướng dẫn Layer-Lens →", href: "/docs/guide/layer-lens" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "layer-lens-isolation",
          alt: "Sơ đồ tương tác Layer-Lens so sánh Worktree A trên main với lớp delta cô lập của Worktree B",
          caption:
            "Layer-Lens: kiểm tra chuỗi lens, mốc pin với nhánh cha và danh sách file thay đổi theo từng worktree.",
        },
      },
      {
        eyebrow: "DEAD CODE & RANH GIỚI BẢO MẬT CỤC BỘ",
        title: "Tìm symbol không có tham chiếu kèm danh sách loại trừ rõ ràng",
        description:
          "Liệt kê các symbol không có cạnh tĩnh trỏ tới (ưu tiên hàm lớn lên đầu), đồng thời tách riêng bảng giải thích lý do các API export, file test và component UI được giữ lại.",
        bullets: [
          "Không sửa hay dựng lại .rem-graph/rem-graph.db; chỉ đọc từ index bạn đã tạo.",
          "Chỉ gắn vào 127.0.0.1 (cổng 4747 hoặc cổng trống kế tiếp trong dải 4747–4766), chặn mọi request sai Host/Origin.",
          "Thêm --read-only khi chia sẻ màn hình để khóa toàn bộ thao tác lưu trail, Business flows và Query terms.",
        ],
        theme: "dark",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-dead-light.webp",
          darkSrc: "/screens/viewer-dead-dark.webp",
          width: 1440,
          height: 900,
          alt: "Màn hình Dead Code trong RemGraph Viewer liệt kê symbol không có tham chiếu tĩnh và cột giải thích các mục được loại trừ",
          caption:
            "Màn hình Dead Code: xếp hạng symbol không tham chiếu kèm cột giải thích từng quy tắc loại trừ.",
        },
      },
    ],
    cards: {
      eyebrow: "CHẠY TRÊN MÁY BẠN",
      title: "Bật bằng biến môi trường, không cần cấu hình thêm",
      description:
        "Chỉ cần lập index một lần bằng rem-graph init ., sau đó mở giao diện web nhúng sẵn bất cứ khi nào cần xem đồ thị trực quan.",
      theme: "surface",
      cols: 2,
      items: [
        {
          tag: "LỆNH CHẠY",
          title: "REM_GRAPH_UI=1 rem-graph ui",
          desc: "Mở server tại 127.0.0.1:4747 (tự chọn cổng trống kế tiếp nếu bận). Dùng --no-open để chỉ in URL, hoặc --read-only để khóa mọi thao tác ghi.",
        },
        {
          tag: "AN TOÀN MẠNG",
          title: "Chỉ lắng nghe trên 127.0.0.1",
          desc: "Không bind 0.0.0.0, kiểm tra Host và Origin ở mọi request, và chỉ đọc các file đã lập index trong thư mục dự án.",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP",
      title: "Giải đáp về RemGraph Viewer",
      items: [
        {
          question: "Vì sao phải đặt biến môi trường REM_GRAPH_UI=1 mới mở được Viewer?",
          answer:
            "Viewer hiện đang ở trạng thái Preview. Bật qua REM_GRAPH_UI=1 giúp bộ lệnh CLI mặc định gọn gàng, trong khi những ai cần xem trực quan Symbol, Flow, Map, Business Flows, Terms, Layers và Dead Code vẫn mở dùng ngay được.",
        },
        {
          question: "Viewer có gửi mã nguồn ra máy chủ bên ngoài không?",
          answer:
            "Không. Toàn bộ giao diện web được nhúng sẵn trong file binary rem-graph, chạy cục bộ tại 127.0.0.1 và đọc thẳng từ SQLite trên máy bạn.",
        },
        {
          question: "Viewer có ghi file nào vào dự án không?",
          answer:
            "Không sửa mã nguồn và không sửa index. Viewer chỉ ghi khi bạn chủ động lưu một trong ba loại dữ liệu: trail đọc mã (.rem-graph/ui/trails/), Business flows (.rem-graph/flows/<id>.json) hoặc Query terms (terms.json). Chạy kèm --read-only sẽ khóa cả ba.",
        },
      ],
    },
    cta: {
      eyebrow: "MỞ BẢN ĐỒ MÃ NGUỒN",
      title: "Cài RemGraph và xem cấu trúc dự án trên trình duyệt",
      subtitle:
        "Chạy rem-graph init . rồi REM_GRAPH_UI=1 rem-graph ui để kiểm tra Symbol, Flow, Business Flows và Architecture Map ngay trên máy.",
      primaryCta: { label: "Tải xuống RemGraph →", href: "/download" },
      secondaryCta: { label: "Xem công cụ CLI & MCP", href: "/tools" },
    },
  },
};
