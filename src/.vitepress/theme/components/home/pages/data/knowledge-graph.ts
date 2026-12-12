import type { LocalizedUseCasePage } from "../usecase-types";

const KG_CLI_SAMPLE = `# Index a polyglot repo or Godot project into MVCC SQLite/FTS5
rem-graph index .

# Inspect exact callers, callees, type hierarchy, and import cycles
rem-graph callers apply_status_effect -p .
rem-graph impact AuthService -p . --depth 3
rem-graph check -p .`;

const KG_GODOT_SAMPLE = `# Godot static analysis activates automatically when project.godot is present
rem-graph index /path/to/godot-game
rem-graph callers GameState -p /path/to/godot-game
rem-graph audit --orphans --dangling -p /path/to/godot-game # surface orphan resources & dangling refs`;

export const KNOWLEDGE_GRAPH_DATA: LocalizedUseCasePage = {
  en: {
    slug: "knowledge-graph",
    hero: {
      eyebrow: "CODEBASE KNOWLEDGE GRAPH",
      title: "Your codebase has relationships. Make every symbol queryable.",
      subtitle:
        "Turn polyglot repositories into a deterministic MVCC SQLite/FTS5 knowledge graph powered by 38 language & template extractors — modeling symbols, calls, imports, inheritance, types, and static Godot resources with zero LLM calls.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "View Supported Languages", href: "/docs/reference/languages" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "knowledge-graph-extract",
        alt: "Codebase Knowledge Graph extraction pipeline from 38 language/template extractors and Godot project files into MVCC SQLite/FTS5 feeding callers, impact, audits, and Viewer Map",
        caption:
          "38 language & template extractors + Godot static analysis write byte-stable symbols and edges into one MVCC SQLite/FTS5 store.",
      },
    },
    stats: [
      { value: "38 Extractors", label: "29 Tier-1 languages + embedded templates" },
      { value: "Schema v13", label: "MVCC layered SQLite/FTS5 (l_* physical tables)" },
      { value: "9 ms p50", label: "Multi-hop callers, impact & dead-code queries" },
      { value: "Godot Audit", label: "Static project.godot, .tscn, .tres & .gd graph" },
    ],
    comparison: {
      eyebrow: "WHY A STRUCTURAL CODE GRAPH",
      title: "Flat file trees & regex search vs. Codebase Knowledge Graph",
      description:
        "Directories tell you where files live, not how symbols call, import, implement, or depend on one another. RemGraph extracts typed structural relationships deterministically across your entire stack.",
      theme: "dark",
      left: {
        badge: "FLAT TEXT & REGEX",
        title: "No call edges, no inheritance, no static audits",
        tone: "muted",
        points: [
          "Text search returns comments, string literals, and unrelated symbols sharing the same name.",
          "Cross-language stacks (TS + Python + Rust + templates + Godot scenes) fracture across separate IDE plugins.",
          "Finding unreferenced code, import cycles, or dangling scene links requires fragile ad-hoc scripts.",
          "Heavy language servers consume gigabytes of RAM and break when run headless in CI.",
        ],
      },
      right: {
        badge: "REMGRAPH KNOWLEDGE GRAPH",
        title: "One byte-stable SQLite/FTS5 graph across 38 extractors",
        tone: "accent",
        points: [
          "Tree-sitter AST + custom embedded extractors model Symbols, Calls, Imports, Inheritance, Types & References.",
          "MVCC layered SQLite/FTS5 (Schema v13) powers instant branch-isolated views via per-connection TEMP lenses.",
          "Built-in dead-code, import-cycle, and Godot resource/scene reference audits run locally and in CI.",
          "Zero LLM calls, zero compilation required, and byte-stable output across every run.",
        ],
      },
    },
    splits: [
      {
        eyebrow: "38 LANGUAGE & TEMPLATE EXTRACTORS",
        title: "Full symbol & edge extraction across polyglot repositories",
        description:
          "RemGraph ships 38 code and template language IDs (29 Tier-1 full symbol extractors plus embedded template extractors) and 3 additional Godot project/resource formats inside a single native Rust binary — no compilers or language servers required.",
        bullets: [
          "TypeScript/TSX, JavaScript/JSX, Rust, Python, Go, Java, C#, C/C++, PHP, Ruby, Swift, Kotlin, Dart, Scala, GDScript, Vue, Svelte, Astro, Razor, Liquid, MyBatis XML, and more.",
          "Extracts functions, classes, structs, traits, interfaces, methods, constants, variables, calls, imports, inheritance, and receiver-typed member references.",
          "Preserves unresolved references explicitly with provenance so the graph stays honest about dynamic dispatch.",
        ],
        pills: [
          "TypeScript",
          "Rust",
          "Python",
          "Go",
          "Java",
          "C#",
          "C/C++",
          "Vue / Svelte",
          "GDScript / Godot",
        ],
        cta: { label: "Read Supported Languages Matrix →", href: "/docs/reference/languages" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Graph Entity / Edge", "Extracted Signals", "Primary Queries"],
          rows: [
            [
              { text: "Symbols", strong: true },
              { text: "Functions, classes, structs, methods, traits, constants" },
              { code: "search · node" },
            ],
            [
              { text: "Calls & References", strong: true },
              { text: "Direct calls, receiver-typed methods, value/type refs" },
              { code: "callers · callees · impact" },
            ],
            [
              { text: "Imports & Cycles", strong: true },
              { text: "Relative/alias module edges (tsconfig/jsconfig aware)" },
              { code: "check · affected" },
            ],
            [
              { text: "Inheritance & Types", strong: true },
              { text: "Extends, implements, return types, trait hierarchies" },
              { code: "node · Viewer Hierarchy" },
            ],
            [
              { text: "Godot Resources", strong: true },
              { text: "Autoloads, .tscn nodes/signals, .tres ExtResource" },
              { code: "audit · callers · impact" },
            ],
          ],
          note: "Deterministic tree-sitter parsing with byte-stable output — zero AI guessing during extraction.",
        },
      },
      {
        eyebrow: "MVCC SQLITE / FTS5 ARCHITECTURE",
        title: "One bundled database powering CLI, MCP, Viewer, and Layer-Lens",
        description:
          "Under the hood, Schema v13 stores every graph table as an MVCC physical layer table (l_nodes, l_edges, l_files, l_unresolved_refs, l_resolved_refs) with rid, layer, born, and died columns — giving every branch a zero-copy TEMP lens view and instant FTS5 full-text search.",
        bullets: [
          "WAL-mode SQLite allows concurrent read-only queries from CLI, MCP agents, and RemGraph Viewer.",
          "Incremental sync checks file size/mtime → sha256 so only modified files re-parse.",
          "Visualized directly as a dependency-layered Architecture Map in RemGraph Viewer.",
        ],
        cta: { label: "Inspect SQLite/FTS5 Data Model →", href: "/docs/dev/data-model" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-map-light.webp",
          darkSrc: "/screens/viewer-map-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Architecture Map rendering dependency layers and cross-module relationships from the local SQLite/FTS5 knowledge graph",
          caption:
            "RemGraph Viewer Architecture Map built directly over the local MVCC SQLite/FTS5 knowledge graph.",
        },
      },
      {
        eyebrow: "GODOT STATIC RESOURCE AUDIT",
        title: "Audit Godot scenes, autoloads, signals & orphan resources statically",
        description:
          "When project.godot is present at the repository root, RemGraph automatically activates static Godot analysis across project.godot, .tscn, .tres, and .gd files — no Godot editor or engine runtime needed.",
        bullets: [
          "Maps [AutoLoad] singletons to backing scripts, [Input] actions, scene [node] hierarchies, and [connection signal] handler methods.",
          "Traces GDScript dynamic patterns with literal targets: sig.connect, emit_signal, $NodePath, %UniqueName, and call_deferred.",
          "Surfaces unreferenced scripts, orphan .tres/.tscn resources, and dangling scene handler references deterministically.",
        ],
        cta: { label: "Read Godot Static Analysis Docs →", href: "/docs/reference/godot" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "kg-cli-polyglot",
              title: "index & query polyglot knowledge graph",
              code: KG_CLI_SAMPLE,
            },
            {
              id: "kg-cli-godot",
              title: "static Godot resource & scene audit",
              code: KG_GODOT_SAMPLE,
            },
          ],
          note: "Excludes .godot/ and addons/ by default (configurable in .rem-graph/config.toml).",
        },
      },
    ],
    cards: {
      eyebrow: "EVERYTHING FROM ONE LOCAL INDEX",
      title: "Built for deep static analysis without server overhead",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "BYTE-STABLE",
          title: "Deterministic extraction",
          desc: "Same repository state always emits the exact same nodes, edges, and resolution confidence — reproducible on every machine.",
        },
        {
          tag: "MVCC LAYERS",
          title: "Per-branch TEMP lenses",
          desc: "Physical l_* tables with born/died epochs let parallel worktrees query isolated graphs without copying the database.",
        },
        {
          tag: "HONESTY SIGNALS",
          title: "Explicit unresolved edges",
          desc: "Unresolved references and dynamic dispatch sites stay visible in the graph instead of silently inventing wrong edges.",
        },
      ],
    },
    related: {
      eyebrow: "EXPLORE MORE USE CASES",
      title: "Put your Codebase Knowledge Graph to work",
      allCta: "Browse all use cases →",
      allHref: "/use-cases",
      items: [
        {
          tag: "GRAPHRAG",
          title: "Deterministic Code GraphRAG",
          desc: "Pair the knowledge graph with Terms Gate and 32 MB offline embeddings for 1-round-trip AI context.",
          cta: "Explore GraphRAG →",
          href: "/graphrag",
        },
        {
          tag: "AI MEMORY",
          title: "Local Project Memory",
          desc: "Layer Git-tracked Terms and Business Flows over the graph to prevent architecture drift in CI.",
          cta: "Explore AI Memory →",
          href: "/ai-memory",
        },
        {
          tag: "AGENTIC AI",
          title: "Agentic Code Navigation",
          desc: "Serve the knowledge graph to 15+ coding agents over MCP with Layer-Lens worktree isolation.",
          cta: "Explore Agentic AI →",
          href: "/agentic-ai",
        },
      ],
    },
    faq: {
      eyebrow: "KNOWLEDGE GRAPH FAQ",
      title: "Questions about language extraction, SQLite MVCC & Godot",
      items: [
        {
          question:
            "Does RemGraph need compilers or language servers installed to build the graph?",
          answer:
            "No. All 38 language/template extractors and the Godot static parser are compiled directly into the single RemGraph Rust binary via tree-sitter and embedded extractors.",
        },
        {
          question: "How big is the SQLite/FTS5 index and can multiple processes read it safely?",
          answer:
            "RemGraph runs SQLite in WAL mode with Schema v13 MVCC layered tables. Readers open snapshot transactions safely while a single shared daemon (70–525 MiB RAM) handles incremental file-save syncs.",
        },
        {
          question: "What does Godot resource audit catch without opening the Godot editor?",
          answer:
            "It parses project.godot, .tscn, .tres, and .gd statically to map autoloads, scene instances, ExtResource bindings, signal connections, and literal dynamic calls — surfacing orphan resources and broken handler references in seconds.",
        },
      ],
    },
    cta: {
      eyebrow: "INDEX ONCE. QUERY EVERYWHERE.",
      title: "Build your local Codebase Knowledge Graph in one command",
      subtitle:
        "38 language & template extractors, MVCC SQLite/FTS5, and Godot static audits inside one MIT-licensed Rust binary.",
      primaryCta: { label: "Install RemGraph →", href: "/download" },
      secondaryCta: { label: "Browse All Use Cases", href: "/use-cases" },
    },
  },

  zh: {
    slug: "knowledge-graph",
    hero: {
      eyebrow: "代码库知识图谱",
      title: "代码天然充满关联，让每个符号都可精确查询。",
      subtitle:
        "用 38 种语言与模板解析器将多语言仓库构建为确定性 MVCC SQLite/FTS5 知识图谱——完整刻画符号、调用、导入、继承、类型与 Godot 静态资源，全程零 LLM 调用。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "查看支持语言清单 (English)", href: "/docs/reference/languages" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "knowledge-graph-extract",
        alt: "代码库知识图谱提取流水线：38 种语言/模板解析器与 Godot 静态分析写入 MVCC SQLite/FTS5，服务调用方查询、死代码审计与查看器架构图",
        caption:
          "38 种语言与模板解析器及 Godot 静态分析将字节稳定的符号与边写入同一 MVCC SQLite/FTS5 存储。",
      },
    },
    stats: [
      { value: "38 解析器", label: "29 种 Tier-1 完整符号提取 + 嵌入式模板" },
      { value: "Schema v13", label: "MVCC 分层 SQLite/FTS5（l_* 物理表）" },
      { value: "9 ms p50", label: "多跳 callers、impact 与死代码查询" },
      { value: "Godot 审计", label: "静态解析 project.godot、.tscn、.tres 与 .gd" },
    ],
    comparison: {
      eyebrow: "为什么构建结构化代码图谱",
      title: "扁平目录与正则搜索 对比 代码库知识图谱",
      description:
        "目录树只能告诉你文件放在哪里，却看不出符号之间如何调用、导入、继承或依赖。RemGraph 在整个技术栈上确定性提取带类型的结构关系。",
      theme: "dark",
      left: {
        badge: "扁平文本与正则",
        title: "缺乏调用边、继承链与静态审计能力",
        tone: "muted",
        points: [
          "文本搜索混杂大量注释、字符串字面量和同名无关符号。",
          "跨语言项目（TS + Python + Rust + 模板 + Godot 场景）割裂在多个 IDE 插件之间。",
          "排查未引用代码、循环导入或悬空场景引用只能靠脆弱的一次性脚本。",
          "重量级语言服务器动辄占用数 GB 内存，在 CI 无头环境中难以运行。",
        ],
      },
      right: {
        badge: "REMGRAPH 代码库知识图谱",
        title: "覆盖 38 种解析器的字节稳定 SQLite/FTS5 图谱",
        tone: "accent",
        points: [
          "Tree-sitter AST 与嵌入式提取器统一建模 Symbols、Calls、Imports、Inheritance、Types 与 References。",
          "MVCC 分层 SQLite/FTS5（Schema v13）通过每连接 TEMP 视图提供零拷贝分支隔离查询。",
          "开箱内置死代码、循环依赖与 Godot 孤立资源/悬空信号引用审计，本机与 CI 通用。",
          "零 LLM 调用、无需编译项目，每次运行保持字节级稳定输出。",
        ],
      },
    },
    splits: [
      {
        eyebrow: "38 种语言与模板解析器",
        title: "多语言仓库的完整符号与关系边提取",
        description:
          "RemGraph 在单个原生 Rust 二进制中内置 38 种代码与模板语言 ID（含 29 种 Tier-1 完整符号提取器与嵌入式模板解析器）以及 3 种 Godot 工程/资源格式——无需安装各语言编译器或 LSP。",
        bullets: [
          "覆盖 TypeScript/TSX、JavaScript/JSX、Rust、Python、Go、Java、C#、C/C++、PHP、Ruby、Swift、Kotlin、Dart、Scala、GDScript、Vue、Svelte、Astro 等。",
          "精确提取函数、类、结构体、Trait、接口、方法、常量、变量、调用、导入、继承与基于接收者类型的成员引用。",
          "显式保留未解析引用及其来源证据，面对动态分发保持诚实而不瞎猜错误边。",
        ],
        pills: [
          "TypeScript",
          "Rust",
          "Python",
          "Go",
          "Java",
          "C#",
          "C/C++",
          "Vue / Svelte",
          "GDScript / Godot",
        ],
        cta: { label: "查看完整支持语言矩阵 (English) →", href: "/docs/reference/languages" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["图谱节点 / 边", "提取信号", "核心查询"],
          rows: [
            [
              { text: "符号 (Symbols)", strong: true },
              { text: "函数、类、结构体、方法、Trait、常量" },
              { code: "search · node" },
            ],
            [
              { text: "调用与引用 (Calls)", strong: true },
              { text: "直接调用、类型推断方法调用、值/类型引用" },
              { code: "callers · callees · impact" },
            ],
            [
              { text: "导入与环 (Imports)", strong: true },
              { text: "相对路径与 tsconfig/jsconfig 别名解析" },
              { code: "check · affected" },
            ],
            [
              { text: "继承与类型", strong: true },
              { text: "extends、implements、返回类型、Trait 层级" },
              { code: "node · Viewer Hierarchy" },
            ],
            [
              { text: "Godot 资源", strong: true },
              { text: "Autoload、.tscn 节点/信号、.tres ExtResource" },
              { code: "audit · callers · impact" },
            ],
          ],
          note: "基于 tree-sitter 确定性解析，输出字节稳定——提取阶段零 AI 猜测。",
        },
      },
      {
        eyebrow: "MVCC SQLITE / FTS5 存储架构",
        title: "一份内置数据库，统一驱动 CLI、MCP、查看器与 Layer-Lens",
        description:
          "底层 Schema v13 将全部图谱表存储为带 rid、layer、born、died 列的 MVCC 物理分层表（l_nodes、l_edges、l_files 等），让每个分支通过每连接 TEMP 透镜视图享有零拷贝隔离与极速 FTS5 全文检索。",
        bullets: [
          "SQLite WAL 模式支持 CLI、多个 MCP 编码助手与浏览器查看器并发只读查询。",
          "增量同步先查文件 size/mtime 再核 sha256，仅重解析真正修改过的文件。",
          "在 RemGraph 查看器中可直接渲染为按依赖分层的交互式架构地图。",
        ],
        cta: { label: "深入阅读 SQLite/FTS5 数据模型 (English) →", href: "/docs/dev/data-model" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-map-light.webp",
          darkSrc: "/screens/viewer-map-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器架构地图：直接基于本机 SQLite/FTS5 知识图谱呈现模块依赖层级",
          caption: "RemGraph 查看器架构地图直接读取本机 MVCC SQLite/FTS5 代码知识图谱。",
        },
      },
      {
        eyebrow: "GODOT 静态资源与场景审计",
        title: "无需启动引擎，静态审计 Godot 场景、单例、信号与孤立资源",
        description:
          "当仓库根目录检测到 project.godot 时，RemGraph 自动开启对 project.godot、.tscn、.tres 与 .gd 的静态图谱分析——无需打开 Godot 编辑器或编译运行。",
        bullets: [
          "自动关联 [AutoLoad] 单例与脚本、[Input] 动作、场景 [node] 层级与 [connection signal] 回调方法。",
          "静态识别 GDScript 字面量动态调用：sig.connect、emit_signal、$NodePath、%UniqueName 与 call_deferred。",
          "一键暴露未引用脚本、孤立 .tres/.tscn 资源以及悬空场景信号引用。",
        ],
        cta: { label: "阅读 Godot 静态分析文档 (English) →", href: "/docs/reference/godot" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "kg-cli-polyglot-zh",
              title: "构建并查询多语言代码知识图谱",
              code: KG_CLI_SAMPLE,
            },
            { id: "kg-cli-godot-zh", title: "Godot 静态资源与场景审计", code: KG_GODOT_SAMPLE },
          ],
          note: "默认忽略 .godot/ 与 addons/（可在 .rem-graph/config.toml 中按需调整）。",
        },
      },
    ],
    cards: {
      eyebrow: "同一份本机索引支撑全链路",
      title: "零服务端运维成本的深度静态图谱分析",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "字节稳定",
          title: "完全确定性提取",
          desc: "相同仓库状态在任何机器上都产出完全一致的节点、边与置信度，杜绝随机漂移。",
        },
        {
          tag: "MVCC 分层",
          title: "按分支隔离的 TEMP 视图",
          desc: "基于 born/died 纪元的 l_* 物理表让多工作树零拷贝查询独立图谱。",
        },
        {
          tag: "诚实信号",
          title: "显式记录未解析边",
          desc: "未解析引用与动态分发显式可见，绝不静默伪造错误的调用关系。",
        },
      ],
    },
    related: {
      eyebrow: "探索更多场景",
      title: "把代码库知识图谱应用到研发全流程",
      allCta: "浏览全部应用场景 →",
      allHref: "/use-cases",
      items: [
        {
          tag: "GRAPHRAG",
          title: "确定性代码 GraphRAG",
          desc: "将知识图谱与 Terms Gate 及 32 MB 离线词向量结合，单次往返输出精准 AI 上下文。",
          cta: "查看 GraphRAG →",
          href: "/graphrag",
        },
        {
          tag: "AI 记忆",
          title: "本机项目记忆",
          desc: "在图谱之上叠加 Git 追踪的 Terms 与 Business Flows，在 CI 中阻断架构漂移。",
          cta: "查看 AI Memory →",
          href: "/ai-memory",
        },
        {
          tag: "AGENTIC AI",
          title: "MCP 智能体代码导航",
          desc: "通过 MCP 与 Layer-Lens 将知识图谱开放给 15+ 编码助手并行使用。",
          cta: "查看 Agentic AI →",
          href: "/agentic-ai",
        },
      ],
    },
    faq: {
      eyebrow: "代码知识图谱常见问题",
      title: "关于多语言解析、MVCC SQLite 与 Godot 审计的疑问",
      items: [
        {
          question: "构建知识图谱需要本机安装各语言编译器或 LSP 吗？",
          answer:
            "不需要。全部 38 种语言/模板提取器与 Godot 静态解析器已通过 tree-sitter 与嵌入式提取器直接编译进单个 RemGraph Rust 二进制中。",
        },
        {
          question: "SQLite/FTS5 索引支持多进程并发读取吗？",
          answer:
            "支持。RemGraph 采用 SQLite WAL 模式配合 Schema v13 MVCC 分层表，CLI、多个 MCP 客户端与浏览器查看器可安全并发只读，由单个共享守护进程（70–525 MiB 内存）负责增量写入。",
        },
        {
          question: "不开 Godot 编辑器能审计出哪些问题？",
          answer:
            "RemGraph 静态解析 project.godot、.tscn、.tres 与 .gd，构建单例、场景实例化、ExtResource 绑定、信号回调与字面量动态调用图谱，秒级定位孤立资源与悬空回调引用。",
        },
      ],
    },
    cta: {
      eyebrow: "一次索引，全域可查",
      title: "一条命令构建你的本机代码库知识图谱",
      subtitle:
        "38 种语言与模板解析器、MVCC SQLite/FTS5 与 Godot 静态审计，尽在一个 MIT 开源 Rust 二进制中。",
      primaryCta: { label: "下载安装 RemGraph →", href: "/download" },
      secondaryCta: { label: "浏览全部应用场景", href: "/use-cases" },
    },
  },

  vi: {
    slug: "knowledge-graph",
    hero: {
      eyebrow: "ĐỒ THỊ TRI THỨC CODEBASE",
      title: "Codebase của bạn là mạng quan hệ. Hãy truy vấn mọi symbol chính xác.",
      subtitle:
        "Biến kho mã đa ngôn ngữ thành đồ thị tri thức MVCC SQLite/FTS5 xác định với 38 trình trích xuất ngôn ngữ & template — lập mô hình symbols, calls, imports, inheritance, types và kiểm toán tài nguyên Godot tĩnh với 0 lần gọi LLM.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: {
        label: "Xem danh sách ngôn ngữ (English)",
        href: "/docs/reference/languages",
      },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "knowledge-graph-extract",
        alt: "Đường ống trích xuất Đồ thị tri thức Codebase từ 38 trình phân tích ngôn ngữ/template và tệp Godot vào MVCC SQLite/FTS5 phục vụ callers, impact, kiểm toán và Bản đồ Viewer",
        caption:
          "38 trình phân tích ngôn ngữ & template cùng phân tích tĩnh Godot ghi symbol và cạnh ổn định theo byte vào một kho MVCC SQLite/FTS5.",
      },
    },
    stats: [
      { value: "38 Extractors", label: "29 ngôn ngữ Tier-1 đầy đủ + template nhúng" },
      { value: "Schema v13", label: "MVCC SQLite/FTS5 phân lớp (bảng vật lý l_*)" },
      { value: "9 ms p50", label: "Truy vấn callers, impact & dead-code đa bậc" },
      { value: "Godot Audit", label: "Đồ thị tĩnh project.godot, .tscn, .tres & .gd" },
    ],
    comparison: {
      eyebrow: "VÌ SAO CẦN ĐỒ THỊ MÃ CẤU TRÚC",
      title: "Cây thư mục phẳng & regex so với Đồ thị tri thức Codebase",
      description:
        "Thư mục chỉ cho biết tệp nằm ở đâu, không cho thấy symbol gọi, import, kế thừa hay phụ thuộc nhau ra sao. RemGraph trích xuất quan hệ cấu trúc có kiểu một cách xác định trên toàn bộ tech stack.",
      theme: "dark",
      left: {
        badge: "TÌM VĂN BẢN & REGEX",
        title: "Thiếu cạnh gọi, thiếu kế thừa, không kiểm toán tĩnh",
        tone: "muted",
        points: [
          "Tìm kiếm văn bản lẫn lộn comment, chuỗi ký tự và các symbol trùng tên không liên quan.",
          "Kho mã đa ngôn ngữ (TS + Python + Rust + template + scene Godot) bị chia cắt giữa nhiều plugin IDE.",
          "Tìm mã chết, vòng lặp import hay liên kết scene gãy phải dựa vào script tự viết dễ hỏng.",
          "Language server nặng ngốn hàng GB RAM và khó vận hành headless trong CI.",
        ],
      },
      right: {
        badge: "ĐỒ THỊ TRI THỨC REMGRAPH",
        title: "Một đồ thị SQLite/FTS5 ổn định theo byte cho 38 ngôn ngữ",
        tone: "accent",
        points: [
          "Tree-sitter AST + bộ trích xuất nhúng lập mô hình Symbols, Calls, Imports, Inheritance, Types & References.",
          "MVCC SQLite/FTS5 (Schema v13) cấp góc nhìn tách nhánh zero-copy qua TEMP lens trên mỗi kết nối.",
          "Tích hợp sẵn kiểm toán dead-code, vòng lặp import và tài nguyên/scene Godot cục bộ lẫn trên CI.",
          "0 lần gọi LLM, không cần biên dịch dự án và đầu ra ổn định theo byte qua mọi lần chạy.",
        ],
      },
    },
    splits: [
      {
        eyebrow: "38 TRÌNH TRÍCH XUẤT NGÔN NGỮ & TEMPLATE",
        title: "Trích xuất đầy đủ symbol và cạnh cho kho mã đa ngôn ngữ",
        description:
          "RemGraph tích hợp sẵn 38 mã ngôn ngữ code và template (29 trình trích xuất Tier-1 đầy đủ cộng bộ trích xuất template nhúng) cùng 3 định dạng dự án/tài nguyên Godot ngay trong một binary Rust — không cần cài compiler hay language server.",
        bullets: [
          "Hỗ trợ TypeScript/TSX, JavaScript/JSX, Rust, Python, Go, Java, C#, C/C++, PHP, Ruby, Swift, Kotlin, Dart, Scala, GDScript, Vue, Svelte, Astro, Razor, Liquid, MyBatis XML và nhiều ngôn ngữ khác.",
          "Trích xuất hàm, lớp, struct, trait, interface, phương thức, hằng số, biến, cạnh gọi, import, kế thừa và tham chiếu thành viên theo kiểu receiver.",
          "Ghi nhận rõ ràng tham chiếu chưa phân giải kèm nguồn gốc để đồ thị luôn trung thực trước dynamic dispatch.",
        ],
        pills: [
          "TypeScript",
          "Rust",
          "Python",
          "Go",
          "Java",
          "C#",
          "C/C++",
          "Vue / Svelte",
          "GDScript / Godot",
        ],
        cta: {
          label: "Xem ma trận ngôn ngữ hỗ trợ (English) →",
          href: "/docs/reference/languages",
        },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Thực thể / Cạnh đồ thị", "Tín hiệu trích xuất", "Truy vấn chính"],
          rows: [
            [
              { text: "Symbols", strong: true },
              { text: "Hàm, lớp, struct, phương thức, trait, hằng số" },
              { code: "search · node" },
            ],
            [
              { text: "Calls & References", strong: true },
              { text: "Lời gọi trực tiếp, phương thức theo kiểu, tham chiếu giá trị/kiểu" },
              { code: "callers · callees · impact" },
            ],
            [
              { text: "Imports & Cycles", strong: true },
              { text: "Cạnh module tương đối & alias (hiểu tsconfig/jsconfig)" },
              { code: "check · affected" },
            ],
            [
              { text: "Inheritance & Types", strong: true },
              { text: "Extends, implements, kiểu trả về, phân cấp trait" },
              { code: "node · Viewer Hierarchy" },
            ],
            [
              { text: "Tài nguyên Godot", strong: true },
              { text: "Autoload, node/signal .tscn, ExtResource .tres" },
              { code: "audit · callers · impact" },
            ],
          ],
          note: "Phân tích tree-sitter xác định, ổn định theo byte — không đoán bằng AI khi trích xuất.",
        },
      },
      {
        eyebrow: "KIẾN TRÚC MVCC SQLITE / FTS5",
        title: "Một cơ sở dữ liệu nhúng phục vụ CLI, MCP, Viewer và Layer-Lens",
        description:
          "Bên dưới, Schema v13 lưu mọi bảng đồ thị dưới dạng bảng vật lý phân lớp MVCC (l_nodes, l_edges, l_files, l_unresolved_refs, l_resolved_refs) với các cột rid, layer, born, died — trao cho mỗi nhánh góc nhìn TEMP lens không sao chép và tìm kiếm toàn văn FTS5 tức thì.",
        bullets: [
          "Chế độ SQLite WAL cho phép CLI, nhiều MCP agent và RemGraph Viewer đọc đồng thời an toàn.",
          "Đồng bộ gia tăng kiểm tra size/mtime → sha256 để chỉ phân tích lại đúng tệp thay đổi.",
          "Hiển thị trực tiếp thành Bản đồ kiến trúc phân tầng phụ thuộc trong RemGraph Viewer.",
        ],
        cta: {
          label: "Xem chi tiết Mô hình dữ liệu SQLite/FTS5 (English) →",
          href: "/docs/dev/data-model",
        },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-map-light.webp",
          darkSrc: "/screens/viewer-map-dark.webp",
          width: 1440,
          height: 900,
          alt: "Bản đồ kiến trúc RemGraph Viewer hiển thị các tầng phụ thuộc và liên kết module từ đồ thị SQLite/FTS5 cục bộ",
          caption:
            "Bản đồ kiến trúc RemGraph Viewer đọc trực tiếp từ đồ thị tri thức MVCC SQLite/FTS5 cục bộ.",
        },
      },
      {
        eyebrow: "KIỂM TOÁN TÀI NGUYÊN GODOT TĨNH",
        title: "Kiểm toán scene, autoload, signal và tài nguyên mồ côi Godot không cần mở engine",
        description:
          "Khi thư mục gốc có project.godot, RemGraph tự động kích hoạt phân tích tĩnh Godot cho project.godot, .tscn, .tres và .gd — không cần chạy Godot editor hay runtime.",
        bullets: [
          "Ánh xạ singleton [AutoLoad] tới script, [Input] action, cây [node] trong scene và hàm xử lý [connection signal].",
          "Truy vết mẫu động GDScript có đích literal: sig.connect, emit_signal, $NodePath, %UniqueName và call_deferred.",
          "Phát hiện xác định script không có tham chiếu, tài nguyên .tres/.tscn mồ côi và liên kết handler bị gãy.",
        ],
        cta: {
          label: "Đọc tài liệu phân tích tĩnh Godot (English) →",
          href: "/docs/reference/godot",
        },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "kg-cli-polyglot-vi",
              title: "lập index & truy vấn đồ thị đa ngôn ngữ",
              code: KG_CLI_SAMPLE,
            },
            {
              id: "kg-cli-godot-vi",
              title: "kiểm toán tài nguyên & scene Godot tĩnh",
              code: KG_GODOT_SAMPLE,
            },
          ],
          note: "Mặc định bỏ qua .godot/ và addons/ (có thể tùy chỉnh trong .rem-graph/config.toml).",
        },
      },
    ],
    cards: {
      eyebrow: "MỌI NĂNG LỰC TỪ MỘT INDEX CỤC BỘ",
      title: "Phân tích tĩnh chuyên sâu không cần vận hành máy chủ",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "ỔN ĐỊNH THEO BYTE",
          title: "Trích xuất xác định tuyệt đối",
          desc: "Cùng trạng thái repo luôn tạo ra đúng một tập node, cạnh và độ tin cậy — tái lập y hệt trên mọi máy.",
        },
        {
          tag: "PHÂN LỚP MVCC",
          title: "TEMP lens tách bạch theo nhánh",
          desc: "Bảng vật lý l_* với epoch born/died cho phép nhiều worktree truy vấn đồ thị riêng mà không sao chép database.",
        },
        {
          tag: "TÍN HIỆU TRUNG THỰC",
          title: "Hiển thị rõ cạnh chưa phân giải",
          desc: "Tham chiếu chưa phân giải và điểm dynamic dispatch được giữ minh bạch thay vì tự bịa cạnh sai.",
        },
      ],
    },
    related: {
      eyebrow: "KHÁM PHÁ THÊM TÌNH HUỐNG",
      title: "Đưa Đồ thị tri thức Codebase vào quy trình hằng ngày",
      allCta: "Xem tất cả trường hợp sử dụng →",
      allHref: "/use-cases",
      items: [
        {
          tag: "GRAPHRAG",
          title: "Code GraphRAG xác định",
          desc: "Kết hợp đồ thị tri thức với Terms Gate và embedding 32 MB ngoại tuyến để lấy ngữ cảnh AI trong 1 round-trip.",
          cta: "Khám phá GraphRAG →",
          href: "/graphrag",
        },
        {
          tag: "AI MEMORY",
          title: "Bộ nhớ dự án cục bộ",
          desc: "Chồng Terms và Business Flows lưu trong Git lên đồ thị để chặn trôi kiến trúc ngay trên CI.",
          cta: "Khám phá AI Memory →",
          href: "/ai-memory",
        },
        {
          tag: "AGENTIC AI",
          title: "Điều hướng mã cho Agents",
          desc: "Phục vụ đồ thị tri thức cho 15+ coding agent qua MCP kèm tách nhánh Layer-Lens.",
          cta: "Khám phá Agentic AI →",
          href: "/agentic-ai",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP VỀ ĐỒ THỊ TRI THỨC",
      title: "Giải đáp về trích xuất ngôn ngữ, MVCC SQLite & Godot",
      items: [
        {
          question: "RemGraph có cần cài trình biên dịch hay language server để dựng đồ thị không?",
          answer:
            "Không. Toàn bộ 38 trình phân tích ngôn ngữ/template và bộ phân tích tĩnh Godot được biên dịch sẵn trong binary Rust duy nhất của RemGraph qua tree-sitter và bộ trích xuất nhúng.",
        },
        {
          question:
            "Nhiều tiến trình có thể đọc đồng thời cơ sở dữ liệu SQLite/FTS5 an toàn không?",
          answer:
            "Có. RemGraph chạy SQLite ở chế độ WAL với bảng phân lớp MVCC Schema v13. Tiến trình đọc mở giao dịch snapshot an toàn trong khi một daemon dùng chung (70–525 MiB RAM) đồng bộ gia tăng khi lưu tệp.",
        },
        {
          question: "Kiểm toán tài nguyên Godot phát hiện được gì mà không cần mở Godot editor?",
          answer:
            "RemGraph phân tích tĩnh project.godot, .tscn, .tres và .gd để lập bản đồ autoload, instance scene, liên kết ExtResource, kết nối signal và các lệnh gọi động literal — tìm ngay tài nguyên mồ côi và handler bị gãy.",
        },
      ],
    },
    cta: {
      eyebrow: "INDEX MỘT LẦN. TRUY VẤN MỌI NƠI.",
      title: "Dựng Đồ thị tri thức Codebase cục bộ chỉ với một lệnh",
      subtitle:
        "38 trình phân tích ngôn ngữ & template, MVCC SQLite/FTS5 và kiểm toán Godot tĩnh trong một binary Rust giấy phép MIT.",
      primaryCta: { label: "Cài đặt RemGraph →", href: "/download" },
      secondaryCta: { label: "Xem tất cả Use Cases", href: "/use-cases" },
    },
  },
};
