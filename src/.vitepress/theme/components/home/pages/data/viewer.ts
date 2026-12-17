import type { LocalizedProductPage } from "../product-types";

export const VIEWER_DATA: LocalizedProductPage = {
  en: {
    slug: "viewer",
    hero: {
      eyebrow: "REMGRAPH VIEWER UI · PREVIEW · 100% LOCAL LOOPBACK",
      title: "See how your codebase actually connects — before you change a line.",
      subtitle:
        "Launch the embedded Svelte viewer over .rem-graph/ with REM_GRAPH_UI=1 rem-graph ui. Inspect callers, callees, 5-hop call paths, 83-flow business maps, Query Terms, dependency-layered Architecture Maps, and Dead Code on 127.0.0.1 — with zero cloud uploads.",
      primaryCta: { label: "Install RemGraph Free", href: "/download" },
      secondaryCta: { label: "Read Viewer Guide", href: "/docs/guide/viewer" },
      theme: "light",
      visual: {
        kind: "image",
        lightSrc: "/screens/viewer-home-light.webp",
        darkSrc: "/screens/viewer-home-dark.webp",
        width: 1440,
        height: 900,
        alt: "RemGraph Viewer start view indexing a 12,455-file, 282,129-symbol monorepo with 919,349 edges, top depended-on symbols, NestJS and React routes, 83 Business Flows, and 302 Query Terms",
        caption:
          "Start view on a 12,455-file monorepo: 282,129 symbols, 919,349 edges, top hubs, framework routes, 83 Business Flows, and 302 Query Terms.",
      },
    },
    stats: [
      {
        value: "10 views",
        label: "Start, Symbol, File, Flow, Map, Business flows, Terms, Layers, Dead code, Trails",
      },
      { value: "127.0.0.1", label: "Loopback-only server — your source code never leaves disk" },
      {
        value: "Ctrl+K / ⌘K",
        label: "Jump to any symbol, file, or A → B call path in milliseconds",
      },
      { value: "SVG & PNG", label: "Copy or export Architecture Maps straight into PRs and ADRs" },
    ],
    splits: [
      {
        eyebrow: "SYMBOL VIEW · CALLERS, SOURCE & BLAST RADIUS",
        title: "Callers on the left, live source in the center, callees wired on the right",
        description:
          "Stop opening twelve tabs to figure out what breaks if you edit one method. RemGraph wires every call line straight to its target, surfaces Business Flows and Query Terms that pass through it, and computes 3-hop blast radius split across production and test files.",
        bullets: [
          "Every call site is wired in the gutter directly to its callee card — click to step forward without losing context.",
          "Trail bar records every hop you read and saves reusable reading paths under .rem-graph/ui/trails/.",
          "Flags dynamic dispatch through traits and interfaces with multiple implementations so hidden callers never surprise you.",
        ],
        cta: { label: "Open Viewer Reference →", href: "/docs/reference/ui" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-symbol-light.webp",
          darkSrc: "/screens/viewer-symbol-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Symbol view of AccessRequestService::create showing 6 callers on the left, live source with call-site wires in the center, 23 callees on the right, linked Business Flows and Query Terms, and 3-hop blast radius",
          caption:
            "Symbol view: callers, call-site wires, callees, linked Business Flows/Terms, and 3-hop blast radius on one screen.",
        },
      },
      {
        eyebrow: "FLOW INSPECTOR · MULTI-HOP CALL PATHS",
        title: "Trace how A reaches B — opened at the exact calling line with confidence",
        description:
          'Ask "how does createAccessRequest reach activeMembership" in the command palette. RemGraph unfolds every hop as a source card pinned to the exact call line, paired with an edge-by-edge confidence table.',
        bullets: [
          "Each card opens straight to the calling line — zero manual scrolling through 1,000-line services.",
          "Tells you plainly when no static chain exists (callbacks, runtime DI registration, or reflection).",
          "Backed by the exact same graph engine as CLI and MCP, so humans and coding agents see identical facts.",
        ],
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-flow-light.webp",
          darkSrc: "/screens/viewer-flow-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Flow view tracing a 5-hop NestJS call path from AccessControlController::createAccessRequest to activeMembership with source cards and edge confidence scores",
          caption:
            "Flow view: 5-hop NestJS call path from HTTP controller to authorization check, with per-edge resolution confidence.",
        },
      },
      {
        eyebrow: "ARCHITECTURE MAP · WHOLE-REPO DEPENDENCY LAYERS",
        title: "Turn 12,000 files into a dependency-layered map ready for design reviews",
        description:
          "Hand-drawn architecture diagrams go stale the day you merge. RemGraph derives layers straight from your index — entry points on top, shared foundations below — with curve thickness showing real call, import, and type volume.",
        bullets: [
          "Zoom from whole-repository views down to any subfolder and grouping depth (1, 2, or 3 folders deep) in one click.",
          "Click any module to isolate its incoming and outgoing links and inspect the exact symbol pairs crossing the boundary.",
          "One-click Copy image and Download SVG for PR descriptions, ADRs, and onboarding docs.",
        ],
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-map-light.webp",
          darkSrc: "/screens/viewer-map-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Architecture Map laying out 12,455 files across apps, packages, scripts, and infrastructure at 2 folders deep by dependency direction",
          caption:
            "Architecture Map: 12,455-file monorepo layered 2 folders deep by real dependency direction, with SVG and PNG export.",
        },
      },
      {
        eyebrow: "TYPE HIERARCHY · INHERITANCE & BLAST RADIUS",
        title: "See every subclass and implementation before touching a base class",
        description:
          "Editing a shared base class or interface in a large monorepo is risky when implementations live across a dozen services. Type Hierarchy lists every subtype and calculates exact direct and 3-hop blast radius across production and test files.",
        bullets: [
          "Maps deep inheritance trees (e.g., 72 concrete Kafka consumers extending one base class) in a single expandable view.",
          "Shows member-level incoming and outgoing call counts right below the hierarchy tree.",
          "Pairs with File Outline to audit imports, dependents, and symbol density per file.",
        ],
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-hierarchy-light.webp",
          darkSrc: "/screens/viewer-hierarchy-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Type Hierarchy for ApiKafkaConsumerService showing 72 subclasses, 71 direct callers, 943 symbols within 3 hops, and 136 production files affected",
          caption:
            "Type Hierarchy: ApiKafkaConsumerService with 72 subclasses, 49 members, and a 943-symbol 3-hop blast radius.",
        },
      },
      {
        eyebrow: "BUSINESS FLOWS (#/flows)",
        title: "Verify multi-step product workflows across UI, API, and async workers",
        description:
          "Static call graphs stop at HTTP boundaries, Kafka topics, Temporal workflows, and React panels. Business Flows reads .rem-graph/flows/<id>.json live, verifies every step against your current index, and flags drifted symbols before merge.",
        bullets: [
          "Checks every step (ok, moved, ambiguous, missing) and marks which handoffs have observed static calls versus declared boundaries.",
          "Create, edit, and delete flows in place with symbol autocomplete and optimistic revision locks (HTTP 409 on disk conflicts) — disabled under --read-only.",
          "Reads the exact JSON specs enforced by rem_graph_explore, rem_graph_node, and rem-graph flows check in CI.",
        ],
        cta: { label: "Read Business Flows Guide →", href: "/docs/guide/flows" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-flows-light.webp",
          darkSrc: "/screens/viewer-flows-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Business Flows screen displaying 83 verified workflows including a 40-step widget regeneration flow with UI, entry, and logic step verification",
          caption:
            "Business Flows: 83 verified product workflows showing UI → controller → service steps and static vs. declared handoffs.",
        },
      },
      {
        eyebrow: "QUERY TERMS (#/terms)",
        title: "Map team domain language to real code symbols — zero LLM calls",
        description:
          "Product specs talk about 'permission check' and 'audit log'; source files hold PolicyGuard.canActivate and OwnerDecisionEngine. Query Terms surfaces .rem-graph/terms.json with broken or ambiguous entries pinned to the top so search never drifts.",
        bullets: [
          "Filter 300+ phrases instantly, spot ambiguous or moved targets, and jump straight to the mapped symbol or Business Flow.",
          "Edit phrases, update target symbols, and adjust match priority in the browser with revision safety and --read-only protection.",
          "Powers Terms Gate deterministically — lifting agent explore hit rate from 17% to 96% on declared team vocabulary.",
        ],
        cta: { label: "Read Project Terms Guide →", href: "/docs/guide/terms" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-terms-light.webp",
          darkSrc: "/screens/viewer-terms-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Query Terms view listing 302 domain phrases sorted with ambiguous entries first, linked to target symbols and Business Flows",
          caption:
            "Query Terms: 302 team phrases sorted broken-first, showing exact symbol mappings and linked Business Flows.",
        },
      },
      {
        eyebrow: "LAYER-LENS (#/layers)",
        title: "Inspect worktree lenses and per-branch file diffs without duplicating indexes",
        description:
          "When parallel Git worktrees share one root SQLite index via rem-graph init --parent, Layers shows the exact lens chain the viewer reads through, parent epoch pins, and which branches need re-anchoring.",
        bullets: [
          "Displays the active lens breadcrumb (root@pin → child) with epoch, own-file count, and parent drift notices.",
          "Expand any child branch layer to inspect added (+), modified (~), and deleted (−) files and jump into File view.",
          "Shares one root index on main with ~3.0 MiB per isolated worktree layer while keeping branch queries strictly separated.",
        ],
        cta: { label: "Read Layer-Lens Guide →", href: "/docs/guide/layer-lens" },
        theme: "light",
        visual: {
          kind: "flow",
          diagram: "layer-lens-isolation",
          alt: "Interactive Layer-Lens diagram comparing Worktree A on main with isolated Worktree B delta layer",
          caption:
            "Layer-Lens: inspect the active viewer lens, parent pins, and per-branch file deltas without duplicating the index.",
        },
      },
      {
        eyebrow: "DEAD CODE AUDIT & LOOPBACK SECURITY",
        title: "Cut dead code with confidence — see why every excluded symbol was kept",
        description:
          "Dead code ranks unreferenced internal symbols largest-first (211 candidates across 99 files here) while an explicit right-hand breakdown explains why 17,609 exported APIs, test helpers, overrides, and decorated handlers were safely left out.",
        bullets: [
          "Strictly read-only over your index: never rebuilds or mutates .rem-graph/rem-graph.db.",
          "Binds only to 127.0.0.1 (port 4747, or next free port across 4747–4766) and rejects foreign Host/Origin headers.",
          "Pass --read-only when screen-sharing to disable all disk writes (trails, Business Flows, and Query Terms).",
        ],
        reverse: true,
        theme: "dark",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-dead-light.webp",
          darkSrc: "/screens/viewer-dead-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Dead Code view listing 211 unreferenced symbols ranked by line count alongside a transparent breakdown of 17,820 excluded symbols",
          caption:
            "Dead Code view: 211 unreferenced internal symbols ranked by size, paired with a full breakdown of 17,609 safe exclusions.",
        },
      },
    ],
    cards: {
      eyebrow: "ZERO-CONFIG LOCAL LAUNCH",
      title: "One command to open your repository in the browser",
      description:
        "Index once with rem-graph init ., then start the embedded Svelte viewer whenever you need visual architecture, flow, or dead-code inspection.",
      theme: "surface",
      cols: 2,
      items: [
        {
          tag: "COMMAND",
          title: "REM_GRAPH_UI=1 rem-graph ui",
          desc: "Starts the embedded UI on 127.0.0.1:4747 (or next free port). Add --no-open to print the URL or --read-only to lock all writes (trails, flows, and terms).",
        },
        {
          tag: "SECURITY BOUNDARY",
          title: "100% local loopback — zero data leak",
          desc: "Never listens on 0.0.0.0, validates Host and Origin on every request, and reads only indexed files inside your project root.",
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
            "The browser viewer is currently in Preview. Gating it behind REM_GRAPH_UI=1 keeps the default CLI surface focused while letting teams opt in to visual Symbol, Flow, Architecture Map, Business Flows, Query Terms, Layer-Lens, and Dead Code views today.",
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
      eyebrow: "EXPLORE YOUR CODEBASE VISUALLY",
      title: "Install RemGraph and open your architecture map in 60 seconds",
      subtitle:
        "Run rem-graph init . followed by REM_GRAPH_UI=1 rem-graph ui — free, local on 127.0.0.1, no account or cloud upload required.",
      primaryCta: { label: "Install RemGraph Free →", href: "/download" },
      secondaryCta: { label: "Explore CLI & MCP Tools", href: "/tools" },
    },
  },

  zh: {
    slug: "viewer",
    hero: {
      eyebrow: "REMGRAPH 浏览器查看器 · 预览 · 100% 本机回环",
      title: "改代码前，先看清整个代码库的真实调用与依赖。",
      subtitle:
        "运行 REM_GRAPH_UI=1 rem-graph ui 在 127.0.0.1 启动内嵌 Svelte 查看器：直读 .rem-graph/ 索引，实时浏览符号调用链、多跳调用路径、83 条业务流程、302 个领域术语、分层架构地图与死代码审计——源码全程不出本机。",
      primaryCta: { label: "免费安装 RemGraph", href: "/download" },
      secondaryCta: { label: "阅读查看器指南", href: "/docs/guide/viewer" },
      theme: "light",
      visual: {
        kind: "image",
        lightSrc: "/screens/viewer-home-light.webp",
        darkSrc: "/screens/viewer-home-dark.webp",
        width: 1440,
        height: 900,
        alt: "RemGraph 查看器起始页：展示 12,455 个文件、282,129 个符号、919,349 条边、核心高频依赖符号、NestJS/React 路由、83 条 Business Flows 与 302 条 Query Terms",
        caption:
          "真实 12,455 文件单仓起始页：282,129 个符号、919,349 条边、核心枢纽符号、框架路由、83 条业务流程与 302 个查询术语。",
      },
    },
    stats: [
      {
        value: "10 个视图",
        label: "Start、Symbol、File、Flow、Map、Business flows、Terms、Layers、Dead code、Trails",
      },
      { value: "127.0.0.1", label: "仅监听本机回环，代码绝不离开本机磁盘" },
      { value: "Ctrl+K / ⌘K", label: "毫秒级检索任意符号、文件或 A → B 调用路径" },
      { value: "SVG & PNG", label: "一键复制图片或导出架构矢量图直贴 PR 与 ADR" },
    ],
    splits: [
      {
        eyebrow: "符号视图 · 调用方、源码与影响面",
        title: "左看调用方、中看原文源码、右看连线直达的被调用方",
        description:
          "不必再为确认一次改动的影响范围而打开十几个标签页。中间栏将每个调用行直接连线到右侧 callee 卡片，同时标出途经该符号的 Business Flows、Query Terms 与 3 跳爆炸半径（区分生产与测试文件）。",
        bullets: [
          "源码行号边栏直接连线到右侧目标符号，顺着调用链跳转不丢上下文。",
          "顶部轨迹栏记录每一步阅读路径，可保存至 .rem-graph/ui/trails/ 复盘。",
          "明确标出通过 Trait 或多实现接口触发的动态分发点，避免漏改隐藏调用方。",
        ],
        cta: { label: "查看查看器参考 (English) →", href: "/docs/reference/ui" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-symbol-light.webp",
          darkSrc: "/screens/viewer-symbol-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器符号视图：展示 AccessRequestService::create 的 6 个调用方、带调用连线的原文源码、23 个被调用方、关联业务流程与 3 跳爆炸半径",
          caption: "符号视图：同屏呈现调用方、源码连线、被调用方、关联业务流程与 3 跳影响面。",
        },
      },
      {
        eyebrow: "调用路径视图 · 逐跳源码追踪",
        title: "逐跳看清 A 如何到达 B，每步直开调用行并标注置信度",
        description:
          "在命令面板直接输入“how does createAccessRequest reach activeMembership”，系统把每一跳展开为定位到确切调用行的源码卡片，并在下方列出每条边的解析置信度。",
        bullets: [
          "每张卡片精准停在发起下一跳调用的那一行，告别在千行文件里手动翻找。",
          "若不存在静态调用链，清晰提示回调、运行时依赖注入或反射边界。",
          "与 CLI 和 MCP 共用同一图谱引擎，团队成员与编码助手看到完全一致的事实。",
        ],
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-flow-light.webp",
          darkSrc: "/screens/viewer-flow-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器流程视图：展示从 AccessControlController::createAccessRequest 到 activeMembership 的 5 跳 NestJS 调用链与边置信度明细",
          caption: "流程视图：从 HTTP 控制器到鉴权校验的 5 跳 NestJS 调用链及逐边置信度。",
        },
      },
      {
        eyebrow: "分层架构地图 · 全仓真实依赖视图",
        title: "把 12,000+ 文件自动排布为按依赖分层的架构地图",
        description:
          "手绘架构图一合并代码就过时。RemGraph 直接从本地索引推导模块层级——入口在上、底层基础设施在下，连线粗细真实映射跨模块调用、导入与类型引用体量。",
        bullets: [
          "右侧随时切换全仓或任意子目录与 1/2/3 层分组深度，一键下钻到具体服务。",
          "点击任意模块即可隔离其上下游连线，查看跨边界的具体符号对。",
          "支持一键 Copy image 与 Download SVG，直接贴入 PR 描述、ADR 与入职文档。",
        ],
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-map-light.webp",
          darkSrc: "/screens/viewer-map-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器架构地图：按 2 层目录深度展示 12,455 文件单仓跨 apps、packages、scripts 与 infrastructure 的依赖分层",
          caption: "架构地图：12,455 文件单仓 2 层目录真实依赖拓扑，支持一键复制 PNG 与导出 SVG。",
        },
      },
      {
        eyebrow: "类型继承树 · 修改基类前先看清影响面",
        title: "改动共享基类或接口前，一眼看清全部子类与 3 跳影响范围",
        description:
          "在多服务单仓里修改公共基类风险极高。Type Hierarchy 自动聚合全部子类与实现类，并同步计算直接调用方及 3 跳内波及的生产与测试文件数量。",
        bullets: [
          "单屏呈现深层继承树（例如单个 Kafka 消费基类下的 72 个具体子类）。",
          "继承树下方紧邻成员级入度/出度统计，快速定位高频重写方法。",
          "配合 File Outline 视图，一键审视任意文件的导入、被依赖关系与符号密度。",
        ],
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-hierarchy-light.webp",
          darkSrc: "/screens/viewer-hierarchy-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器类型继承视图：展示 ApiKafkaConsumerService 的 72 个子类、71 个直接调用方、943 个 3 跳影响符号与 136 个生产文件",
          caption:
            "类型继承视图：ApiKafkaConsumerService 下的 72 个子类、49 个成员与 943 符号影响面。",
        },
      },
      {
        eyebrow: "业务流程（BUSINESS FLOWS · #/flows）",
        title: "跨 UI、API 与异步队列核验多步骤业务流程",
        description:
          "静态调用图会在 HTTP 边界、Kafka 主题、Temporal 工作流与前端面板处中断。Business Flows 直读 .rem-graph/flows/<id>.json，实时对照索引验证每一步，合并前就能发现符号漂移。",
        bullets: [
          "逐步骤标注 ok、moved、ambiguous 或 missing，并区分索引证实的静态调用与声明式跨边界交接。",
          "浏览器内直接新增/编辑流程，支持符号补全与乐观版本锁（冲突返回 HTTP 409），--read-only 自动只读。",
          "与 rem_graph_explore、rem_graph_node 及 CI 中的 rem-graph flows check 共用同一份 JSON 声明。",
        ],
        cta: { label: "阅读业务流程指南 →", href: "/docs/guide/flows" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-flows-light.webp",
          darkSrc: "/screens/viewer-flows-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器 Business Flows 视图：展示 83 条已验证业务流程及 40 步组件重新生成流程的 UI、入口与逻辑步骤校验",
          caption:
            "Business Flows：83 条已核验业务流程，直观呈现 UI → 控制器 → 服务的静态调用与声明式交接。",
        },
      },
      {
        eyebrow: "项目术语表（QUERY TERMS · #/terms）",
        title: "让团队业务用语精准映射到真实符号——全程零 LLM 调用",
        description:
          "需求文档说“permission check”和“audit log”，代码里却是 PolicyGuard.canActivate 与 OwnerDecisionEngine。Query Terms 直连 .rem-graph/terms.json，将异常或歧义条目置顶，避免检索悄悄失效。",
        bullets: [
          "即时过滤 300+ 领域短语，快速发现歧义或缺失符号，一键跳转对应符号与业务流程。",
          "在浏览器直接维护短语映射与匹配优先级，受版本冲突校验与 --read-only 保护。",
          "确定性驱动 Terms Gate，将团队声明短语的 explore 命中率从 17% 提升至 96%。",
        ],
        cta: { label: "阅读项目术语表指南 →", href: "/docs/guide/terms" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-terms-light.webp",
          darkSrc: "/screens/viewer-terms-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器 Query Terms 视图：展示 302 个按异常优先排序的业务短语、目标符号映射与关联业务流程",
          caption:
            "Query Terms：302 个团队短语按异常优先排序，直观展示符号映射与关联 Business Flows。",
        },
      },
      {
        eyebrow: "多分支工作树（LAYER-LENS · #/layers）",
        title: "一眼看清当前透镜链与各分支增量变更，无需复制索引",
        description:
          "当多个 Git worktree 通过 rem-graph init --parent 共享同一份 main 根索引时，Layers 视图清晰呈现透镜链路、父分支 epoch 钉选版本，以及哪些分支需要重新锚定（re-anchor）。",
        bullets: [
          "顶部展示当前透镜链（root@pin → child），列出各分支层的 epoch、自有文件数与落后提示。",
          "展开任意子分支层即可查看相对父层的新增（+）、修改（~）与删除（−）文件清单并一键跳入文件视图。",
          "所有分支共享一份主索引，每个隔离子层仅约 3.0 MiB，保持跨分支查询彻底隔离。",
        ],
        cta: { label: "阅读 Layer-Lens 指南 →", href: "/docs/guide/layer-lens" },
        theme: "light",
        visual: {
          kind: "flow",
          diagram: "layer-lens-isolation",
          alt: "交互式 Layer-Lens 示意图：对比 main 工作树 A 与隔离特性工作树 B 的调用差异",
          caption: "Layer-Lens：查看当前透镜链、父层钉选与分支级文件差异，无需复制整份索引。",
        },
      },
      {
        eyebrow: "死代码审计与本机安全边界",
        title: "安心清理死代码——每条排除规则都透明可查",
        description:
          "按体量从大到小列出无静态引用的内部符号（本仓检出 99 个文件内 211 个候选），右侧面板同时透明列出为何安全排除了 17,609 个导出 API、测试文件、重写方法与框架装饰器入口。",
        bullets: [
          "对索引完全只读：不会重建或修改 .rem-graph/rem-graph.db。",
          "仅绑定 127.0.0.1（默认 4747 端口，占用时在 4747–4766 顺延），拒绝非法 Host/Origin 请求。",
          "演示或共享屏幕时加上 --read-only，禁止全部写入（轨迹、Business flows 与 Query terms）。",
        ],
        reverse: true,
        theme: "dark",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-dead-light.webp",
          darkSrc: "/screens/viewer-dead-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器死代码视图：按行数列出 211 个未引用符号，并在右侧透明说明 17,820 个未引用符号中 17,609 个的排除原因",
          caption:
            "死代码视图：211 个内部未引用符号按体量排序，右侧完整展示 17,609 项安全排除依据。",
        },
      },
    ],
    cards: {
      eyebrow: "零配置本机启动",
      title: "一条命令在浏览器打开你的代码库地图",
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
          title: "100% 本机回环 · 零数据外泄",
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
      title: "60 秒安装 RemGraph，打开你的项目架构地图",
      subtitle:
        "执行 rem-graph init . 与 REM_GRAPH_UI=1 rem-graph ui——免费运行在 127.0.0.1，无需账号，源码绝不上传。",
      primaryCta: { label: "免费安装 RemGraph →", href: "/download" },
      secondaryCta: { label: "了解 CLI 与 MCP 工具", href: "/tools" },
    },
  },

  vi: {
    slug: "viewer",
    hero: {
      eyebrow: "REMGRAPH VIEWER · PREVIEW · 100% CỤC BỘ TRÊN 127.0.0.1",
      title: "Nhìn rõ toàn bộ mối nối trong codebase — trước khi sửa một dòng code.",
      subtitle:
        "Mở giao diện Svelte nhúng sẵn trên .rem-graph/ bằng REM_GRAPH_UI=1 rem-graph ui. Soi callers/callees, lần theo call path 5 bước, kiểm tra 83 Business Flows, 302 Query Terms, bản đồ kiến trúc phân tầng và Dead Code ngay tại 127.0.0.1 — mã nguồn không rời khỏi máy.",
      primaryCta: { label: "Cài đặt RemGraph miễn phí", href: "/download" },
      secondaryCta: { label: "Đọc hướng dẫn Viewer", href: "/docs/guide/viewer" },
      theme: "light",
      visual: {
        kind: "image",
        lightSrc: "/screens/viewer-home-light.webp",
        darkSrc: "/screens/viewer-home-dark.webp",
        width: 1440,
        height: 900,
        alt: "Màn hình Start của RemGraph Viewer trên monorepo 12.455 file, 282.129 symbol, 919.349 cạnh, hiển thị top symbol phụ thuộc, route NestJS và React, 83 Business Flows và 302 Query Terms",
        caption:
          "Màn hình Start trên monorepo thực tế 12.455 file: 282.129 symbol, 919.349 cạnh, top hub, route framework, 83 Business Flows và 302 Query Terms.",
      },
    },
    stats: [
      {
        value: "10 màn hình",
        label: "Start, Symbol, File, Flow, Map, Business flows, Terms, Layers, Dead code, Trails",
      },
      { value: "127.0.0.1", label: "Chỉ chạy loopback cục bộ — không bao giờ gửi code ra ngoài" },
      {
        value: "Ctrl+K / ⌘K",
        label: "Nhảy tới bất kỳ symbol, file hay đường gọi A → B trong tích tắc",
      },
      {
        value: "SVG & PNG",
        label: "Sao chép ảnh hoặc tải SVG bản đồ kiến trúc dán thẳng vào PR & ADR",
      },
    ],
    splits: [
      {
        eyebrow: "SYMBOL VIEW · CALLERS, MÃ NGUỒN & BLAST RADIUS",
        title: "Callers bên trái, mã nguồn ở giữa, callees nối dây thẳng sang bên phải",
        description:
          "Không cần mở hàng chục tab để đoán xem sửa một hàm sẽ làm vỡ chỗ nào. RemGraph nối từng dòng gọi hàm thẳng tới thẻ callee, hiện các Business Flows và Query Terms đi qua symbol đó, kèm phạm vi ảnh hưởng 3 bước gọi tách riêng file production và test.",
        bullets: [
          "Từng điểm gọi được nối dây trực tiếp từ lề code sang cột callees — bấm để lần sâu mà không mất mạch đọc.",
          "Thanh trail ghi lại từng bước bạn vừa đi qua và lưu thành lộ trình đọc mã tại .rem-graph/ui/trails/.",
          "Đánh dấu rõ các lời gọi đa hình qua trait/interface có nhiều bản cài đặt để không bỏ sót caller ẩn.",
        ],
        cta: { label: "Xem tài liệu tham chiếu Viewer (English) →", href: "/docs/reference/ui" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-symbol-light.webp",
          darkSrc: "/screens/viewer-symbol-dark.webp",
          width: 1440,
          height: 900,
          alt: "Màn hình Symbol của AccessRequestService::create hiển thị 6 callers bên trái, mã nguồn nối dây tới 23 callees bên phải, Business Flows, Query Terms và phạm vi ảnh hưởng 3 bước gọi",
          caption:
            "Màn hình Symbol: callers, đường nối điểm gọi, callees, Business Flows/Terms liên quan và blast radius 3 bước trên một màn hình.",
        },
      },
      {
        eyebrow: "FLOW INSPECTOR · TRUY VẾT CALL PATH ĐA BƯỚC",
        title: "Lần theo đường đi từ A tới B — mở đúng dòng gọi kèm độ tin cậy",
        description:
          'Gõ "how does createAccessRequest reach activeMembership" trong thanh tìm kiếm. RemGraph trải toàn bộ chuỗi gọi thành từng thẻ mã nguồn mở đúng dòng gọi tiếp theo, kèm bảng độ tin cậy của từng cạnh.',
        bullets: [
          "Mỗi bước mở sẵn đúng dòng lệnh gọi sang bước kế tiếp — không cần cuộn tìm trong file hàng nghìn dòng.",
          "Báo rõ khi không có chuỗi gọi tĩnh (do callback, DI lúc chạy hoặc reflection).",
          "Dùng chung engine đồ thị với CLI và MCP nên kết quả khớp hệt những gì AI coding agent đọc được.",
        ],
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-flow-light.webp",
          darkSrc: "/screens/viewer-flow-dark.webp",
          width: 1440,
          height: 900,
          alt: "Màn hình Flow truy vết chuỗi gọi NestJS 5 bước từ AccessControlController::createAccessRequest tới activeMembership kèm thẻ code và bảng độ tin cậy từng cạnh",
          caption:
            "Màn hình Flow: chuỗi gọi NestJS 5 bước từ HTTP controller xuống tầng kiểm tra quyền kèm độ tin cậy từng cạnh.",
        },
      },
      {
        eyebrow: "ARCHITECTURE MAP · BẢN ĐỒ PHỤ THUỘC TOÀN REPO",
        title: "Biến 12.000+ file thành bản đồ module phân tầng sẵn sàng cho review thiết kế",
        description:
          "Sơ đồ kiến trúc vẽ tay cũ đi ngay ngày merge code. RemGraph tự dựng các tầng module trực tiếp từ index — điểm vào nằm trên, nền tảng nằm dưới — độ dày đường cong phản ánh đúng lưu lượng lời gọi, import và tham chiếu kiểu.",
        bullets: [
          "Phóng từ toàn bộ repository xuống bất kỳ thư mục con nào với độ sâu gom nhóm 1, 2 hoặc 3 cấp chỉ bằng một cú bấm.",
          "Nhấn vào bất kỳ module nào để cô lập các liên kết vào/ra và soi từng cặp symbol vượt ranh giới module.",
          "Một chạm Copy image hoặc Download SVG để dán thẳng vào mô tả PR, ADR và tài liệu onboarding.",
        ],
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-map-light.webp",
          darkSrc: "/screens/viewer-map-dark.webp",
          width: 1440,
          height: 900,
          alt: "Architecture Map phân tầng 12.455 file trên toàn bộ repository ở độ sâu 2 thư mục giữa apps, packages, scripts và infrastructure",
          caption:
            "Architecture Map: toàn bộ monorepo 12.455 file xếp tầng ở độ sâu 2 thư mục theo hướng phụ thuộc thực tế, xuất SVG và PNG.",
        },
      },
      {
        eyebrow: "TYPE HIERARCHY · CÂY KẾ THỪA & PHẠM VI ẢNH HƯỞNG",
        title: "Soi toàn bộ lớp con và bản cài đặt trước khi chạm vào base class",
        description:
          "Sửa một base class hay interface dùng chung trong monorepo rất dễ gây lỗi dây chuyền. Type Hierarchy liệt kê đầy đủ mọi lớp kế thừa và tính ngay phạm vi ảnh hưởng trực tiếp lẫn 3 bước gọi trên cả file production và test.",
        bullets: [
          "Hiển thị trọn cây kế thừa lớn (ví dụ 72 Kafka consumer kế thừa từ một lớp nền) trong một khung nhìn gọn gàng.",
          "Hiện thống kê số lời gọi vào/ra của từng thành viên ngay dưới cây kế thừa.",
          "Kết hợp với File Outline để rà soát nhanh import, file phụ thuộc và mật độ symbol trong từng file.",
        ],
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-hierarchy-light.webp",
          darkSrc: "/screens/viewer-hierarchy-dark.webp",
          width: 1440,
          height: 900,
          alt: "Màn hình Type Hierarchy của ApiKafkaConsumerService hiển thị 72 lớp con, 71 caller trực tiếp, 943 symbol trong phạm vi 3 bước gọi và 136 file production bị ảnh hưởng",
          caption:
            "Type Hierarchy: ApiKafkaConsumerService với 72 lớp con, 49 thành viên và phạm vi ảnh hưởng 943 symbol trong 3 bước gọi.",
        },
      },
      {
        eyebrow: "BUSINESS FLOWS (#/flows)",
        title: "Đối chiếu luồng nghiệp vụ xuyên suốt UI, API và worker bất đồng bộ",
        description:
          "Đồ thị gọi tĩnh dừng lại ở ranh giới HTTP, Kafka topic, Temporal workflow hay màn hình React. Business Flows đọc trực tiếp .rem-graph/flows/<id>.json, kiểm tra từng bước với index hiện tại và cảnh báo sớm khi symbol bị đổi tên trước lúc merge.",
        bullets: [
          "Báo rõ trạng thái từng bước (ok, moved, ambiguous, missing) và phân biệt lời gọi tĩnh quan sát được với liên kết khai báo qua via.",
          "Tạo, sửa và xóa flow ngay trên trình duyệt kèm gợi ý tên symbol và khóa xung đột phiên bản (HTTP 409); tự khóa khi chạy --read-only.",
          "Dùng chung bộ tệp JSON mà rem_graph_explore, rem_graph_node và rem-graph flows check thực thi trong agent và CI.",
        ],
        cta: { label: "Đọc hướng dẫn Business Flows →", href: "/docs/guide/flows" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-flows-light.webp",
          darkSrc: "/screens/viewer-flows-dark.webp",
          width: 1440,
          height: 900,
          alt: "Màn hình Business Flows hiển thị 83 luồng nghiệp vụ đã kiểm chứng cùng luồng widget-regeneration 40 bước có gắn nhãn ui, entry, logic và trạng thái ok",
          caption:
            "Business Flows: 83 luồng nghiệp vụ đã kiểm chứng, hiện rõ chuỗi bước UI → controller → service cùng lời gọi tĩnh và ranh giới khai báo.",
        },
      },
      {
        eyebrow: "QUERY TERMS (#/terms)",
        title: "Ánh xạ thuật ngữ nghiệp vụ thẳng tới symbol thật — không gọi LLM",
        description:
          "Ticket sản phẩm nói về 'permission check' và 'audit log', còn mã nguồn là PolicyGuard.canActivate hay OwnerDecisionEngine. Query Terms mở bảng .rem-graph/terms.json và đẩy mục lỗi hoặc nhập nhằng lên đầu để sửa kịp thời.",
        bullets: [
          "Lọc tức thì hơn 300 cụm từ nghiệp vụ, phát hiện mục nhập nhằng và nhảy thẳng sang màn hình Symbol hoặc Business Flows liên quan.",
          "Sửa cụm từ, cập nhật symbol đích và sắp xếp ưu tiên ngay trên trình duyệt, có kiểm tra xung đột revision và khóa theo --read-only.",
          "Nuôi trực tiếp Terms Gate một cách xác định, nâng tỉ lệ trúng của explore từ 17% lên 96% trên từ vựng đội ngũ khai báo.",
        ],
        cta: { label: "Đọc hướng dẫn Project Terms →", href: "/docs/guide/terms" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-terms-light.webp",
          darkSrc: "/screens/viewer-terms-dark.webp",
          width: 1440,
          height: 900,
          alt: "Màn hình Query Terms hiển thị 302 cụm từ nghiệp vụ sắp xếp mục cần xử lý lên đầu kèm symbol đích và Business Flows liên quan",
          caption:
            "Query Terms: 302 cụm từ của đội ngũ xếp mục lỗi lên đầu, gắn trực tiếp tới symbol mã nguồn và Business Flows.",
        },
      },
      {
        eyebrow: "LAYER-LENS (#/layers)",
        title: "Theo dõi lens worktree và thay đổi file từng nhánh mà không nhân bản index",
        description:
          "Khi nhiều Git worktree dùng chung một root SQLite index trên main qua rem-graph init --parent, màn hình Layers hiện rõ chuỗi lens đang đọc, mốc epoch gắn với nhánh cha và cảnh báo khi cần re-anchor.",
        bullets: [
          "Hiển thị chuỗi lens đang hoạt động (root@pin → child) kèm số epoch, số file riêng và độ trễ so với nhánh cha.",
          "Mở rộng bất kỳ layer nhánh con nào để xem đúng danh sách file thêm (+), sửa (~), xóa (−) và nhảy thẳng vào màn hình File.",
          "Dùng chung một SQLite index trên main với khoảng 3.0 MiB cho mỗi layer worktree, giữ truy vấn tách bạch hoàn toàn giữa các nhánh.",
        ],
        cta: { label: "Đọc hướng dẫn Layer-Lens →", href: "/docs/guide/layer-lens" },
        theme: "light",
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
        title: "Dọn dead code tự tin — thấy rõ lý do từng symbol được giữ lại",
        description:
          "Dead code xếp hạng các symbol nội bộ không có tham chiếu từ lớn tới nhỏ (211 ứng viên trên 99 file ở đây), đồng thời bảng bên phải giải thích minh bạch vì sao 17.609 API export, file test, hàm override và handler có decorator được loại trừ an toàn.",
        bullets: [
          "Chỉ đọc từ index bạn đã tạo: không bao giờ sửa hay dựng lại .rem-graph/rem-graph.db.",
          "Chỉ lắng nghe trên 127.0.0.1 (cổng 4747 hoặc cổng trống kế tiếp trong dải 4747–4766), chặn mọi request sai Host/Origin.",
          "Thêm --read-only khi chia sẻ màn hình để khóa toàn bộ thao tác lưu trail, Business flows và Query terms.",
        ],
        reverse: true,
        theme: "dark",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-dead-light.webp",
          darkSrc: "/screens/viewer-dead-dark.webp",
          width: 1440,
          height: 900,
          alt: "Màn hình Dead Code liệt kê 211 symbol không có tham chiếu xếp theo số dòng kèm bảng phân tích minh bạch 17.820 symbol được loại trừ",
          caption:
            "Màn hình Dead Code: 211 symbol nội bộ không có tham chiếu xếp theo kích thước, kèm phân tích đầy đủ 17.609 mục loại trừ an toàn.",
        },
      },
    ],
    cards: {
      eyebrow: "CHẠY CỤC BỘ KHÔNG CẦN CẤU HÌNH",
      title: "Một câu lệnh để mở bản đồ dự án trên trình duyệt",
      description:
        "Lập index một lần bằng rem-graph init ., sau đó mở giao diện Svelte nhúng sẵn bất cứ khi nào cần soi kiến trúc, call path hay dead code.",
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
          title: "100% loopback 127.0.0.1 — không rò rỉ dữ liệu",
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
      eyebrow: "KHÁM PHÁ CODEBASE TRỰC QUAN",
      title: "Cài RemGraph và mở bản đồ kiến trúc trong 60 giây",
      subtitle:
        "Chạy rem-graph init . rồi REM_GRAPH_UI=1 rem-graph ui — miễn phí, chạy cục bộ trên 127.0.0.1, không cần tài khoản hay tải code lên cloud.",
      primaryCta: { label: "Cài đặt RemGraph miễn phí →", href: "/download" },
      secondaryCta: { label: "Xem công cụ CLI & MCP", href: "/tools" },
    },
  },
};
