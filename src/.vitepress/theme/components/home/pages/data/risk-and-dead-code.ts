import type { LocalizedUseCasePage } from "../usecase-types";

const RISK_CI_PIPELINE = `# Deterministic CI risk & regression gate (no background daemon)
export REM_GRAPH_NO_DAEMON=1
rem-graph sync .
rem-graph check -p .                                 # fail on import cycles
rem-graph audit --orphans --dangling -p .            # audit orphan Godot resources & dangling refs
rem-graph affected src/pricing.ts -p . --filter 'tests/*'`;

const RISK_BLAST_RADIUS = `# Measure direct and multi-hop blast radius before editing shared symbols
rem-graph impact strip_ansi -p . --depth 3
rem-graph callers applyDiscount -p .`;

export const RISK_DEAD_CODE_DATA: LocalizedUseCasePage = {
  en: {
    slug: "risk-and-dead-code",
    hero: {
      eyebrow: "DEAD-CODE, CYCLES & REGRESSION RISK DETECTION",
      title: "See every ripple before a refactor ships.",
      subtitle:
        "Catch breaking blast radius (9 ms p50), import cycles, unreferenced symbols, and orphan Godot resources deterministically on your machine and in CI — zero LLM calls, zero flaky regex scripts.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Read CLI Reference", href: "/docs/reference/cli" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "risk-dead-code",
        alt: "Static risk detection pipeline analyzing pull request diffs and Godot files through impact, check, audit, and affected to surface blast radius, cycles, and targeted CI tests",
        caption:
          "One local index drives pre-edit blast radius, cycle/dead-code audits, and targeted CI test selection.",
      },
    },
    stats: [
      { value: "9 ms p50", label: "Multi-hop callers & impact latency" },
      { value: "check + audit", label: "Deterministic cycles & Godot resource audit" },
      { value: "affected", label: "Exact test files touched by a PR diff" },
      { value: "Godot Orphans", label: "Static .tscn / .tres / .gd leak detection" },
    ],
    comparison: {
      eyebrow: "WHY GRAPH-BASED RISK DETECTION",
      title: "Blind PR reviews & full-suite CI vs. deterministic graph gates",
      description:
        "Regressions hide two or three call hops away from the edited file. Running ad-hoc grep or blind test suites wastes engineering time while silently accumulating dead code and circular dependencies.",
      theme: "dark",
      left: {
        badge: "GREP & MANUAL REVIEWS",
        title: "Hidden downstream callers & silent code rot",
        tone: "muted",
        points: [
          "Reviewers miss transitive callers 2–3 hops away across packages and helper layers.",
          "Import cycles creep into shared modules until bundlers or builds fail unpredictably.",
          "Dead functions and orphan Godot scenes linger for months because text search finds comments or test stubs.",
          "CI runs every test in the monorepo even when a PR only reaches two test specs.",
        ],
      },
      right: {
        badge: "REMGRAPH STATIC RISK ENGINE",
        title: "Exact blast radius, cycle & dead-code gates in CI",
        tone: "accent",
        points: [
          "rem-graph impact --depth 3 traces multi-hop production and test callers in 9 ms p50.",
          "rem-graph check flags circular imports deterministically before merge.",
          "rem-graph audit flags orphan Godot .tres/.tscn resources & dangling refs, while Viewer Dead Code surfaces unreferenced symbols.",
          "rem-graph affected --filter 'tests/*' isolates the exact test targets impacted by changed files.",
        ],
      },
    },
    splits: [
      {
        eyebrow: "BLAST RADIUS & TARGETED CI TESTS",
        title: "Know which callers and tests a change reaches — in milliseconds",
        description:
          "Before renaming a parameter or changing a return contract, run rem-graph impact to see every direct and transitive caller. In CI, pass modified paths to rem-graph affected --filter 'tests/*' so fast feedback runs only what can actually break.",
        bullets: [
          "Separates production callers from test files clearly across 38 supported language/template extractors.",
          "Works cleanly on parallel git worktrees via Layer-Lens so feature branches inspect their own exact diff.",
          "Runs headless in CI with REM_GRAPH_NO_DAEMON=1 and deterministic exit codes.",
        ],
        cta: { label: "Explore CLI & CI Tools →", href: "/tools" },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            { id: "risk-blast", title: "pre-edit blast radius check", code: RISK_BLAST_RADIUS },
            { id: "risk-ci", title: "deterministic CI risk gate", code: RISK_CI_PIPELINE },
          ],
          note: "All commands run against the same local MVCC SQLite/FTS5 store with zero external services.",
        },
      },
      {
        eyebrow: "DEAD CODE & GODOT ORPHAN AUDIT",
        title: "Inspect unreferenced symbols visually and clean up with confidence",
        description:
          "RemGraph combines graph reachability with language-aware entry-point rules (including TypeScript ambient declare modules and Godot project.godot autoloads/scenes) so dead-code candidates stay high-signal instead of flooding you with false positives.",
        bullets: [
          "Dedicated Dead Code view inside RemGraph Viewer lets you click straight from any candidate to its file and references.",
          "Automatically detects Godot orphan .tres/.tscn resources and dangling [connection signal] handlers when project.godot is present.",
          "Exports deterministic JSON reports via rem-graph audit --orphans --dangling --json and rem-graph check --json for periodic tech-debt cleanup sprints.",
        ],
        cta: { label: "Explore Viewer Dead-Code View →", href: "/viewer" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-dead-light.webp",
          darkSrc: "/screens/viewer-dead-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Dead Code view highlighting unreferenced symbols grouped by file with instant source inspection",
          caption:
            "Viewer Dead Code view: inspect unreferenced symbols directly from the indexed graph on 127.0.0.1.",
        },
      },
      {
        eyebrow: "BRANCH-ISOLATED RISK COMPARISON",
        title: "Compare callers across git branches without cross-branch noise",
        description:
          "When refactoring on a feature branch or reviewing an agent's worktree, Layer-Lens isolates each branch's call graph in a 3.0 MiB MVCC overlay so impact queries reflect the exact branch state.",
        bullets: [
          "Toggle Worktree A (main) vs. Worktree B (feature) to see shifted callers immediately.",
          "Zero risk of stale main-branch edges hiding a newly introduced regression.",
          "8.1 s child-layer init — 980× smaller than duplicating the full database.",
        ],
        cta: { label: "Explore Layer-Lens Isolation →", href: "/layer-lens" },
        theme: "dark",
        visual: {
          kind: "flow",
          diagram: "layer-lens-isolation",
          alt: "Interactive Layer-Lens isolation comparing callers of strip_ansi between Worktree A on main and Worktree B on feature branch",
          caption:
            "Interactive proof: switch branches to inspect isolated blast radius with zero cross-branch leakage.",
        },
      },
    ],
    cards: {
      eyebrow: "STATIC RISK CHECKLIST",
      title: "Four deterministic safeguards in one binary",
      theme: "light",
      cols: 2,
      items: [
        {
          tag: "BLAST RADIUS",
          title: "Multi-hop impact analysis",
          desc: "Trace 1-hop to N-hop callers across files and modules in 9 ms p50 before touching shared APIs.",
        },
        {
          tag: "IMPORT CYCLES",
          title: "rem-graph check in CI",
          desc: "Detect circular module dependencies deterministically across TypeScript, Rust, Python, Go, and more.",
        },
        {
          tag: "DEAD CODE",
          title: "Language-aware reachability",
          desc: "Surface unreferenced functions and classes while respecting ambient exports and framework entry points.",
        },
        {
          tag: "GODOT AUDIT",
          title: "Orphan scenes & broken signals",
          desc: "Audit project.godot autoloads, .tscn/.tres ExtResource links, and signal handlers without opening the editor.",
        },
      ],
    },
    related: {
      eyebrow: "EXPLORE MORE USE CASES",
      title: "Pair risk detection with flow tracing and architecture maps",
      allCta: "Browse all use cases →",
      allHref: "/use-cases",
      items: [
        {
          tag: "FLOW TRACING",
          title: "Execution Flow Tracing",
          desc: "Verify end-to-end [entry] → [logic] → [storage] call chains and inspect resolution confidence hop by hop.",
          cta: "Explore Flow Tracing →",
          href: "/execution-flow-tracing",
        },
        {
          tag: "360° ARCHITECTURE",
          title: "Architecture Exploration",
          desc: "Explore unfamiliar repositories visually with layered Architecture Maps, File Outlines, and saved trails.",
          cta: "Explore Architecture →",
          href: "/architecture-exploration",
        },
        {
          tag: "KNOWLEDGE GRAPH",
          title: "Codebase Knowledge Graph",
          desc: "See how 38 extractors and MVCC SQLite/FTS5 build the underlying deterministic graph.",
          cta: "Explore Knowledge Graph →",
          href: "/knowledge-graph",
        },
      ],
    },
    faq: {
      eyebrow: "RISK & DEAD-CODE FAQ",
      title: "Common questions about static risk detection",
      items: [
        {
          question: "How does rem-graph affected pick CI tests accurately?",
          answer:
            "It resolves symbols defined in your modified files, traverses reverse call and import edges in the MVCC SQLite graph, and filters reachable files with your glob pattern (such as --filter 'tests/*').",
        },
        {
          question:
            "Will Viewer Dead Code or rem-graph audit flag TypeScript ambient declarations or Godot autoloads?",
          answer:
            "RemGraph accounts for TypeScript declare module / declare global exports and parses project.godot [AutoLoad], main_scene, and .tscn/.tres references so framework entry points are modeled accurately.",
        },
        {
          question: "Can we run all risk checks in air-gapped CI without a background daemon?",
          answer:
            "Yes. Set REM_GRAPH_NO_DAEMON=1 and run rem-graph sync, check, audit, flows check, and terms check as fast one-shot CLI commands with zero network access.",
        },
      ],
    },
    cta: {
      eyebrow: "SHIP REFACTORS SAFELY",
      title: "Add deterministic blast-radius and dead-code gates to your repo",
      subtitle:
        "Install one MIT-licensed Rust binary and catch cycles, regressions, and orphan resources before merge.",
      primaryCta: { label: "Install RemGraph →", href: "/download" },
      secondaryCta: { label: "Browse All Use Cases", href: "/use-cases" },
    },
  },

  zh: {
    slug: "risk-and-dead-code",
    hero: {
      eyebrow: "死代码、循环依赖与回归风险检测",
      title: "在重构合并之前，看清每一圈涟漪。",
      subtitle:
        "在本机与 CI 中以确定性方式捕获影响面爆炸半径（9 ms p50）、循环导入、未引用死代码与孤立 Godot 资源——零 LLM 调用、无需脆弱正则脚本。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "阅读 CLI 参考 (English)", href: "/docs/reference/cli" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "risk-dead-code",
        alt: "静态风险检测流水线：将 PR 变更文件与 Godot 资源送入 impact、check、audit 与 affected，输出爆炸半径、循环依赖与精准 CI 测试集",
        caption: "一份本机索引同时驱动改前爆炸半径评估、循环/死代码审计与精准 CI 测试筛选。",
      },
    },
    stats: [
      { value: "9 ms p50", label: "多跳 callers 与 impact 查询延迟" },
      { value: "check + audit", label: "确定性循环依赖与 Godot 资源审计" },
      { value: "affected", label: "精准定位 PR 改动触达的测试文件" },
      { value: "Godot 孤立审计", label: "静态识别 .tscn / .tres / .gd 悬空与孤立资源" },
    ],
    comparison: {
      eyebrow: "为什么采用图谱风险检测",
      title: "盲目人工评审与全量跑测 对比 确定性图谱门禁",
      description:
        "回归缺陷往往潜伏在距改动文件两三跳之外的调用方里。靠临时 grep 或全量测试不仅拖慢研发节奏，还会让死代码和循环依赖悄然堆积。",
      theme: "dark",
      left: {
        badge: "GREP 与人工评审",
        title: "隐藏的下游调用与静默代码腐化",
        tone: "muted",
        points: [
          "代码评审很难肉眼发现跨模块 2–3 跳之外的间接调用方。",
          "循环导入悄悄侵入公共模块，直到打包或编译突发报错。",
          "死函数和孤立 Godot 场景长期残留，因为文本搜索常被注释或测试桩干扰。",
          "即使 PR 只影响两个测试用例，CI 仍不得不跑完整个大仓测试集。",
        ],
      },
      right: {
        badge: "REMGRAPH 静态风险引擎",
        title: "CI 中可复现的爆炸半径、环检测与死代码门禁",
        tone: "accent",
        points: [
          "rem-graph impact --depth 3 在 9 ms p50 内列出生产代码与测试代码的多跳调用方。",
          "rem-graph check 在合并前确定性拦截循环依赖。",
          "rem-graph audit 暴露孤立 Godot .tres/.tscn 资源与悬空引用，浏览器查看器 Dead Code 视图定位未引用符号。",
          "rem-graph affected --filter 'tests/*' 精准圈定受改动文件影响的测试目标。",
        ],
      },
    },
    splits: [
      {
        eyebrow: "爆炸半径与精准 CI 测试",
        title: "毫秒级查清一次修改波及哪些调用方与测试",
        description:
          "修改公共函数签名或返回值前，用 rem-graph impact 一次性掌握全部直接与传递调用方；在 CI 中将改动文件路径传给 rem-graph affected --filter 'tests/*'，只跑真正可能受影响的测试。",
        bullets: [
          "覆盖 38 种语言与模板解析器，清晰区分生产调用方与测试文件。",
          "结合 Layer-Lens 在并行 git worktree 中独立计算当前分支的精确影响面。",
          "通过 REM_GRAPH_NO_DAEMON=1 在无头 CI 环境中单次运行并返回确定性退出码。",
        ],
        cta: { label: "查看 CLI 与 CI 工具 →", href: "/tools" },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            { id: "risk-blast-zh", title: "修改前影响面检查", code: RISK_BLAST_RADIUS },
            { id: "risk-ci-zh", title: "CI 确定性风险门禁", code: RISK_CI_PIPELINE },
          ],
          note: "所有命令直读本机 MVCC SQLite/FTS5 存储，零外部服务依赖。",
        },
      },
      {
        eyebrow: "死代码与 GODOT 孤立资源审计",
        title: "可视化排查未引用符号，放心清理历史包袱",
        description:
          "RemGraph 将图可达性分析与语言级入口规则（含 TypeScript declare module 环境声明以及 Godot project.godot 单例/场景入口）结合，确保死代码候选高信噪比、低误报。",
        bullets: [
          "RemGraph 查看器内置 Dead Code 视图，点击候选符号即可直达源码与引用详情。",
          "检测到 project.godot 时自动审计孤立 .tres/.tscn 资源与悬空信号回调。",
          "支持通过 rem-graph audit --orphans --dangling --json 与 rem-graph check --json 导出确定性 JSON 报告，便于定期技术债清理。",
        ],
        cta: { label: "体验查看器死代码视图 →", href: "/viewer" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-dead-light.webp",
          darkSrc: "/screens/viewer-dead-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器死代码视图：按文件聚合未引用符号并支持即时源码检查",
          caption: "查看器 Dead Code 视图：直接基于本机 127.0.0.1 索引审查未引用符号。",
        },
      },
      {
        eyebrow: "按分支隔离的风险对比",
        title: "跨 Git 分支对比调用方，零跨分支干扰",
        description:
          "在特性分支重构或审查多 Agent 工作树改动时，Layer-Lens 以 3.0 MiB MVCC 增量层隔离每条分支的调用图，确保 impact 查询严格反映目标分支状态。",
        bullets: [
          "切换工作树 A（main）与工作树 B（特性分支），即时查看调用方变化。",
          "杜绝主干旧边掩盖新引入回归风险的隐患。",
          "子层构建仅 8.1 s，体积比复制完整索引小 980 倍。",
        ],
        cta: { label: "深入了解 Layer-Lens 隔离 →", href: "/layer-lens" },
        theme: "dark",
        visual: {
          kind: "flow",
          diagram: "layer-lens-isolation",
          alt: "交互式 Layer-Lens 分支隔离演示：对比 main 与特性分支下 strip_ansi 的调用方",
          caption: "交互验证：切换分支即可查看零污染的独立爆炸半径。",
        },
      },
    ],
    cards: {
      eyebrow: "静态风险防线清单",
      title: "单二进制集成四道确定性安全阀",
      theme: "light",
      cols: 2,
      items: [
        {
          tag: "爆炸半径",
          title: "多跳影响面分析",
          desc: "修改共享 API 前在 9 ms p50 内跨文件追踪 1 跳至 N 跳全部调用方。",
        },
        {
          tag: "循环导入",
          title: "CI 中的 rem-graph check",
          desc: "在 TypeScript、Rust、Python、Go 等多语言仓库中确定性检测模块循环依赖。",
        },
        {
          tag: "死代码",
          title: "理解语言规则的可达性",
          desc: "识别未引用函数与类，同时正确尊重环境声明导出与框架入口点。",
        },
        {
          tag: "GODOT 审计",
          title: "孤立场景与悬空信号",
          desc: "无需打开 Godot 编辑器即可审计 autoload、.tscn/.tres ExtResource 引用与信号处理器。",
        },
      ],
    },
    related: {
      eyebrow: "探索更多场景",
      title: "将风险检测与执行链路追踪和架构地图组合使用",
      allCta: "浏览全部应用场景 →",
      allHref: "/use-cases",
      items: [
        {
          tag: "链路追踪",
          title: "调用图与执行流追踪",
          desc: "核验端到端 [entry] → [logic] → [storage] 调用链，逐跳查看解析置信度。",
          cta: "查看执行流追踪 →",
          href: "/execution-flow-tracing",
        },
        {
          tag: "360° 架构探索",
          title: "全景代码库与依赖探索",
          desc: "通过分层架构地图、文件大纲与保存轨迹快速熟悉大型陌生仓库。",
          cta: "查看架构探索 →",
          href: "/architecture-exploration",
        },
        {
          tag: "知识图谱",
          title: "代码库知识图谱",
          desc: "了解 38 种解析器与 MVCC SQLite/FTS5 如何构建底层确定性图谱。",
          cta: "查看知识图谱 →",
          href: "/knowledge-graph",
        },
      ],
    },
    faq: {
      eyebrow: "风险与死代码常见问题",
      title: "关于静态风险检测的常见疑问",
      items: [
        {
          question: "rem-graph affected 如何精准筛选 CI 测试？",
          answer:
            "它会解析改动文件中定义的符号，在 MVCC SQLite 图谱中反向遍历调用与导入边，并按你传入的 glob 模式（如 --filter 'tests/*'）过滤出受影响的测试文件。",
        },
        {
          question:
            "查看器 Dead Code 或 rem-graph audit 会把 TypeScript 环境声明或 Godot autoload 误判为死代码吗？",
          answer:
            "RemGraph 理解 TypeScript 的 declare module / declare global 导出语义，也会静态解析 project.godot 中的 [AutoLoad]、main_scene 与 .tscn/.tres 引用，确保框架入口得到准确建模。",
        },
        {
          question: "能否在完全离线无守护进程的 CI 里跑完所有检查？",
          answer:
            "可以。设置 REM_GRAPH_NO_DAEMON=1 后依次执行 rem-graph sync、check、audit、flows check 与 terms check 即可，全程零外网访问。",
        },
      ],
    },
    cta: {
      eyebrow: "安全推进每次重构",
      title: "为你的仓库加上确定性爆炸半径与死代码门禁",
      subtitle: "安装单个 MIT 开源 Rust 二进制，在合并前拦截循环依赖、回归风险与孤立资源。",
      primaryCta: { label: "下载安装 RemGraph →", href: "/download" },
      secondaryCta: { label: "浏览全部应用场景", href: "/use-cases" },
    },
  },

  vi: {
    slug: "risk-and-dead-code",
    hero: {
      eyebrow: "PHÁT HIỆN DEAD-CODE, VÒNG IMPORT & RỦI RO HỒI QUY",
      title: "Thấy rõ mọi gợn sóng trước khi bản refactor ra production.",
      subtitle:
        "Bắt sớm vùng ảnh hưởng (9 ms p50), vòng lặp import, symbol chết và tài nguyên Godot mồ côi một cách xác định trên máy lẫn CI — 0 lần gọi LLM, không script regex mong manh.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Đọc tham chiếu CLI (English)", href: "/docs/reference/cli" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "risk-dead-code",
        alt: "Đường ống phát hiện rủi ro tĩnh phân tích PR diff và tệp Godot qua impact, check, audit và affected để xuất vùng ảnh hưởng, vòng import và bộ test CI trúng đích",
        caption:
          "Một index cục bộ vận hành phân tích blast radius trước khi sửa, kiểm toán dead-code/vòng lặp và chọn test CI chính xác.",
      },
    },
    stats: [
      { value: "9 ms p50", label: "Độ trễ callers & impact đa bậc" },
      { value: "check + audit", label: "Kiểm toán vòng import & tài nguyên Godot xác định" },
      { value: "affected", label: "Lọc đúng tệp test chịu ảnh hưởng từ PR diff" },
      { value: "Godot Orphans", label: "Phát hiện rò rỉ .tscn / .tres / .gd tĩnh" },
    ],
    comparison: {
      eyebrow: "VÌ SAO PHÁT HIỆN RỦI RO BẰNG ĐỒ THỊ",
      title: "Review PR cảm tính & chạy toàn bộ CI so với cổng đồ thị xác định",
      description:
        "Lỗi hồi quy thường ẩn cách tệp bạn sửa 2–3 bước gọi hàm. Grep thủ công hay chạy toàn bộ bộ test làm chậm đội ngũ trong khi mã chết và vòng lặp import âm thầm phình to.",
      theme: "dark",
      left: {
        badge: "GREP & REVIEW THỦ CÔNG",
        title: "Caller ẩn ở tuyến dưới & mã nguồn mục dần",
        tone: "muted",
        points: [
          "Người review khó thấy hết caller gián tiếp cách 2–3 bậc qua nhiều module và lớp helper.",
          "Vòng lặp import len lỏi vào module dùng chung cho tới khi bundler hoặc build gãy bất ngờ.",
          "Hàm chết và scene Godot mồ côi tồn tại hàng tháng vì tìm văn bản vướng comment hoặc test stub.",
          "CI phải chạy toàn bộ test trong monorepo dù PR chỉ chạm tới hai tệp spec.",
        ],
      },
      right: {
        badge: "ĐỘNG CƠ RỦI RO TĨNH REMGRAPH",
        title: "Cổng blast radius, vòng lặp & dead-code xác định trong CI",
        tone: "accent",
        points: [
          "rem-graph impact --depth 3 truy vết caller đa bậc cả production lẫn test trong 9 ms p50.",
          "rem-graph check chặn vòng lặp import xác định trước khi merge.",
          "rem-graph audit chỉ rõ tài nguyên Godot .tres/.tscn mồ côi & liên kết gãy, còn Viewer Dead Code liệt kê symbol không có tham chiếu.",
          "rem-graph affected --filter 'tests/*' khoanh đúng bộ test chịu tác động từ các tệp thay đổi.",
        ],
      },
    },
    splits: [
      {
        eyebrow: "BLAST RADIUS & CHỌN TEST CI TRÚNG ĐÍCH",
        title: "Biết chính xác thay đổi chạm tới caller và bài test nào — trong vài mili-giây",
        description:
          "Trước khi đổi tham số hay kiểu trả về, chạy rem-graph impact để xem toàn bộ caller trực tiếp và gián tiếp. Trên CI, truyền danh sách tệp sửa vào rem-graph affected --filter 'tests/*' để chỉ chạy đúng nhóm test có khả năng vỡ.",
        bullets: [
          "Tách rõ caller production và tệp test trên cả 38 trình phân tích ngôn ngữ/template.",
          "Hoạt động mượt trên git worktree song song nhờ Layer-Lens để mỗi nhánh đo đúng diff của riêng nó.",
          "Chạy headless trong CI với REM_GRAPH_NO_DAEMON=1 và mã thoát xác định.",
        ],
        cta: { label: "Khám phá CLI & Công cụ CI →", href: "/tools" },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "risk-blast-vi",
              title: "kiểm tra blast radius trước khi sửa",
              code: RISK_BLAST_RADIUS,
            },
            {
              id: "risk-ci-vi",
              title: "cổng kiểm tra rủi ro xác định trên CI",
              code: RISK_CI_PIPELINE,
            },
          ],
          note: "Mọi lệnh đọc trực tiếp từ kho MVCC SQLite/FTS5 cục bộ, không cần dịch vụ ngoài.",
        },
      },
      {
        eyebrow: "KIỂM TOÁN DEAD CODE & TÀI NGUYÊN GODOT MỒ CÔI",
        title: "Soi symbol không tham chiếu trực quan và dọn dẹp tự tin",
        description:
          "RemGraph kết hợp phân tích khả năng tiếp cận đồ thị với luật điểm vào theo ngôn ngữ (gồm declare module của TypeScript và autoload/scene từ project.godot) để danh sách dead-code sạch nhiễu, ít báo giả.",
        bullets: [
          "Chế độ Dead Code trong RemGraph Viewer cho phép bấm thẳng từ ứng viên tới tệp nguồn và tham chiếu.",
          "Tự phát hiện tài nguyên .tres/.tscn mồ côi và [connection signal] gãy khi có project.godot.",
          "Xuất báo cáo JSON xác định qua rem-graph audit --orphans --dangling --json và rem-graph check --json cho các đợt dọn nợ kỹ thuật định kỳ.",
        ],
        cta: { label: "Khám phá chế độ Dead Code trên Viewer →", href: "/viewer" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-dead-light.webp",
          darkSrc: "/screens/viewer-dead-dark.webp",
          width: 1440,
          height: 900,
          alt: "Chế độ Dead Code trong RemGraph Viewer liệt kê các symbol không có tham chiếu theo tệp kèm xem mã trực tiếp",
          caption:
            "Chế độ Dead Code của Viewer: kiểm tra symbol chưa dùng ngay từ index cục bộ trên 127.0.0.1.",
        },
      },
      {
        eyebrow: "SO SÁNH RỦI RO TÁCH BẠCH THEO NHÁNH",
        title: "So sánh caller giữa các nhánh git không bị nhiễu chéo",
        description:
          "Khi refactor trên nhánh tính năng hoặc review worktree của agent, Layer-Lens tách đồ thị gọi từng nhánh trong lớp phủ MVCC 3.0 MiB để mọi truy vấn impact phản ánh chính xác trạng thái nhánh đó.",
        bullets: [
          "Chuyển giữa Worktree A (main) và Worktree B (feature) để thấy caller dịch chuyển tức thì.",
          "Không còn cảnh cạnh cũ từ main che khuất lỗi hồi quy mới xuất hiện.",
          "Khởi tạo lớp con chỉ 8.1 s — nhỏ hơn 980 lần so với sao chép cả database.",
        ],
        cta: { label: "Khám phá tách nhánh Layer-Lens →", href: "/layer-lens" },
        theme: "dark",
        visual: {
          kind: "flow",
          diagram: "layer-lens-isolation",
          alt: "Minh họa tương tác Layer-Lens so sánh caller của strip_ansi giữa Worktree A trên main và Worktree B trên nhánh tính năng",
          caption: "Kiểm chứng tương tác: đổi nhánh để xem blast radius tách biệt tuyệt đối.",
        },
      },
    ],
    cards: {
      eyebrow: "DANH MỤC PHÒNG THỦ TĨNH",
      title: "Bốn lớp bảo vệ xác định trong một binary duy nhất",
      theme: "light",
      cols: 2,
      items: [
        {
          tag: "BLAST RADIUS",
          title: "Phân tích ảnh hưởng đa bậc",
          desc: "Truy vết caller từ 1 đến N bậc xuyên tệp và module trong 9 ms p50 trước khi chạm API dùng chung.",
        },
        {
          tag: "VÒNG LẶP IMPORT",
          title: "rem-graph check trên CI",
          desc: "Phát hiện phụ thuộc vòng tròn xác định trên TypeScript, Rust, Python, Go và nhiều ngôn ngữ khác.",
        },
        {
          tag: "DEAD CODE",
          title: "Khả năng tiếp cận hiểu ngữ cảnh ngôn ngữ",
          desc: "Tìm hàm và lớp không dùng tới trong khi vẫn tôn trọng ambient export và điểm vào framework.",
        },
        {
          tag: "GODOT AUDIT",
          title: "Scene mồ côi & signal gãy",
          desc: "Kiểm toán autoload trong project.godot, liên kết ExtResource .tscn/.tres và handler signal không cần mở editor.",
        },
      ],
    },
    related: {
      eyebrow: "KHÁM PHÁ THÊM TÌNH HUỐNG",
      title: "Kết hợp phát hiện rủi ro với truy vết luồng và bản đồ kiến trúc",
      allCta: "Xem tất cả trường hợp sử dụng →",
      allHref: "/use-cases",
      items: [
        {
          tag: "TRUY VẾT LUỒNG",
          title: "Truy vết Đồ thị gọi & Luồng thực thi",
          desc: "Kiểm chứng chuỗi gọi [entry] → [logic] → [storage] đầu-cuối và độ tin cậy phân giải từng bước.",
          cta: "Khám phá Truy vết luồng →",
          href: "/execution-flow-tracing",
        },
        {
          tag: "KIẾN TRÚC 360°",
          title: "Khám phá Kiến trúc & Phụ thuộc",
          desc: "Nắm bắt kho mã lạ trực quan qua Bản đồ kiến trúc phân tầng, File Outline và lịch sử trail.",
          cta: "Khám phá Kiến trúc →",
          href: "/architecture-exploration",
        },
        {
          tag: "ĐỒ THỊ TRI THỨC",
          title: "Đồ thị tri thức Codebase",
          desc: "Tìm hiểu cách 38 trình trích xuất và MVCC SQLite/FTS5 xây dựng nền tảng đồ thị xác định.",
          cta: "Khám phá Đồ thị tri thức →",
          href: "/knowledge-graph",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP VỀ RỦI RO & DEAD CODE",
      title: "Giải đáp về phát hiện rủi ro tĩnh",
      items: [
        {
          question: "rem-graph affected chọn đúng tệp test trên CI bằng cách nào?",
          answer:
            "Lệnh phân giải các symbol nằm trong tệp bạn sửa, duyệt ngược cạnh gọi và import trong đồ thị MVCC SQLite rồi lọc các tệp chịu ảnh hưởng theo mẫu glob (như --filter 'tests/*').",
        },
        {
          question:
            "Viewer Dead Code hoặc rem-graph audit có báo nhầm ambient declaration của TypeScript hay autoload Godot không?",
          answer:
            "RemGraph hiểu ngữ nghĩa export của declare module / declare global trong TypeScript và phân tích tĩnh [AutoLoad], main_scene cùng tham chiếu .tscn/.tres của Godot để mô hình hóa đúng điểm vào.",
        },
        {
          question:
            "Có thể chạy toàn bộ kiểm tra rủi ro trong CI air-gapped không cần daemon không?",
          answer:
            "Có. Đặt REM_GRAPH_NO_DAEMON=1 và chạy rem-graph sync, check, audit, flows check, terms check như các lệnh CLI đơn lẻ với 0 kết nối mạng.",
        },
      ],
    },
    cta: {
      eyebrow: "REFACTOR AN TOÀN HƠN",
      title: "Thêm cổng blast-radius và dead-code xác định vào kho mã của bạn",
      subtitle:
        "Cài một binary Rust giấy phép MIT để bắt vòng lặp import, rủi ro hồi quy và tài nguyên mồ côi trước khi merge.",
      primaryCta: { label: "Cài đặt RemGraph →", href: "/download" },
      secondaryCta: { label: "Xem tất cả Use Cases", href: "/use-cases" },
    },
  },
};
