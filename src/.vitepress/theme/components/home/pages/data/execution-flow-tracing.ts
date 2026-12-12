import type { LocalizedUseCasePage } from "../usecase-types";

const TRACE_CLI_SAMPLE = `# Inspect direct callers, callees, and declared business execution flows
rem-graph callers strip_ansi -p .
rem-graph callees unstyle -p .
rem-graph flows show plain-output -p .`;

const TRACE_WORKTREE_DIFF = `# Compare execution callers between main and a refactored worktree (Layer-Lens)
rem-graph impact strip_ansi -p ../repo-main --depth 1
rem-graph impact strip_ansi -p ../wt-refactor --depth 1

# Verify every declared flow step in CI
REM_GRAPH_NO_DAEMON=1 rem-graph flows check -p .`;

export const EXECUTION_FLOW_TRACING_DATA: LocalizedUseCasePage = {
  en: {
    slug: "execution-flow-tracing",
    hero: {
      eyebrow: "CALL-GRAPH & EXECUTION FLOW TRACING",
      title: "Trace every call path — with confidence signals and branch diffs.",
      subtitle:
        "Follow exact [entry] → [logic] → [storage] execution trails across your codebase, inspect resolution confidence (resolved vs. unresolved/dynamic dispatch), and diff caller shifts across parallel git worktrees in 9 ms p50.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Read Quick Start Walkthrough", href: "/docs/guide/quick-start" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "execution-flow-trace",
        alt: "Execution flow tracing pipeline from entry symbols and flows/*.json through confidence-aware call-graph tracer outputting verified trails, dynamic dispatch flags, and worktree diffs",
        caption:
          "Confidence-aware call-graph tracing pairs verified edges with honest unresolved/dynamic dispatch signals and Layer-Lens branch diffs.",
      },
    },
    stats: [
      { value: "9 ms p50", label: "Callers, callees & flow verification" },
      { value: "Honest Edges", label: "Explicit resolved_refs vs. unresolved_refs" },
      { value: "3.0 MiB", label: "Layer-Lens delta to diff refactored flows" },
      { value: "CLI + MCP + UI", label: "One trace model across every surface" },
    ],
    comparison: {
      eyebrow: "WHY CONFIDENCE-AWARE TRACING",
      title: "Guessed AI call traces vs. deterministic confidence-aware tracing",
      description:
        "LLMs hallucinate call paths across interfaces, while naive static tools silently drop or fabricate edges on dynamic dispatch. RemGraph separates verified tree-sitter edges from explicit dynamic/unresolved sites.",
      theme: "dark",
      left: {
        badge: "LLM GUESSING & NAIVE TOOLS",
        title: "Hallucinated hops & hidden dynamic dispatch",
        tone: "muted",
        points: [
          "Coding agents infer plausible-looking call sequences from function names that never execute.",
          "Trait/interface dispatch with multiple implementations is silently flattened or guessed.",
          "Comparing how a refactor changes callers between main and a feature branch requires rebuilding indexes.",
          "Declared sequence diagrams rot with zero automated check against real code.",
        ],
      },
      right: {
        badge: "REMGRAPH FLOW TRACING",
        title: "Verified call evidence, honesty signals & branch diffs",
        tone: "accent",
        points: [
          "Every hop is backed by exact tree-sitter AST extraction and SQLite resolved_refs provenance.",
          "Unresolved references and multi-implementation dynamic dispatch sites are flagged explicitly.",
          "Declared flows/*.json specs surface observed call evidence (1 → 2 → 3) via flows show and gate missing/ambiguous steps in CI with flows check.",
          "Layer-Lens compares Worktree A (main) vs. Worktree B (refactored) in milliseconds without copying indexes.",
        ],
      },
    },
    splits: [
      {
        eyebrow: "VISUAL FLOW STRIPS & HOP CONFIDENCE",
        title: "Inspect how A reaches B — hop by hop with resolution confidence",
        description:
          "Open any declared business flow or A → B path in RemGraph Viewer to read the complete execution strip alongside verbatim source. Every edge carries resolution confidence so you know instantly where static dispatch ends and dynamic dispatch begins.",
        bullets: [
          "Highlights observed call evidence between consecutive flow steps ([entry] → [logic] → [storage]).",
          "Flags trait or interface calls with multiple implementations rather than pretending a single target.",
          "Accessible both visually in Viewer and programmatically via rem-graph flows show / rem_graph_flow.",
        ],
        cta: { label: "Explore Viewer Flow Inspector →", href: "/viewer" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-flow-light.webp",
          darkSrc: "/screens/viewer-flow-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Flow view displaying end-to-end call steps with edge confidence and source context",
          caption:
            "Viewer Flow view: inspect multi-step execution chains with live edge evidence and confidence tags.",
        },
      },
      {
        eyebrow: "LIVE FLOW DRIFT VERIFICATION",
        title: "Catch shifted callers the moment a refactor drifts from spec",
        description:
          "As verified on Click 8.1.7, when a refactor moves a call from unstyle:591 to plain_terminal_text:603, rem-graph callers and flows show surface the shifted caller and observed call evidence immediately, while rem-graph flows check fails CI whenever a declared step goes missing or becomes ambiguous.",
        bullets: [
          "Toggle main (Verified) vs. refactor (Drift) to inspect live edge verification and CI exit codes.",
          "Pair with rem-graph callers and rem-graph callees to trace upstream and downstream neighbors.",
          "Works identically over MCP (rem_graph_flow, rem_graph_callers) for AI coding agents.",
        ],
        cta: { label: "Explore Local Project Memory →", href: "/ai-memory" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "business-flows",
          alt: "Interactive Business Flows verification comparing verified main call edge against a drifted refactor branch in CI",
          caption:
            "Interactive proof: switch between main (Verified) and refactor (Drift) to see live flow verification.",
        },
      },
      {
        eyebrow: "CROSS-BRANCH CALL DIFFING",
        title: "Trace and compare execution paths across parallel git worktrees",
        description:
          "Run rem-graph callers, callees, and impact independently on main and on active feature worktrees. Layer-Lens evaluates each worktree's 3.0 MiB MVCC overlay over the shared base store with zero cross-branch leakage.",
        bullets: [
          "Verify that refactors preserve intended callers before opening a pull request.",
          "Schema v13 tracks resolved_refs and unresolved_refs cleanly per layer.",
          "Zero LLM calls and deterministic output across CLI, MCP, and Viewer.",
        ],
        cta: { label: "Read Data Model & Edge Provenance →", href: "/docs/dev/data-model" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            { id: "trace-cli", title: "trace callers, callees & flows", code: TRACE_CLI_SAMPLE },
            {
              id: "trace-diff",
              title: "diff worktrees & verify flows in CI",
              code: TRACE_WORKTREE_DIFF,
            },
          ],
        },
      },
    ],
    cards: {
      eyebrow: "TRACING GUARANTEES",
      title: "Honest static tracing built for real engineering teams",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "RESOLVED_REFS",
          title: "Provenance on every edge",
          desc: "Every resolved call and reference edge records how tree-sitter and type/import rules bound it.",
        },
        {
          tag: "UNRESOLVED_REFS",
          title: "Zero silent fabrication",
          desc: "Dynamic dispatch, reflection, or untyped receiver sites remain explicitly visible as honesty signals.",
        },
        {
          tag: "LAYER-LENS DIFF",
          title: "Branch-isolated trace checks",
          desc: "Compare main vs. refactor callers side-by-side at 3.0 MiB per worktree without duplicating indexes.",
        },
      ],
    },
    related: {
      eyebrow: "EXPLORE MORE USE CASES",
      title: "Connect execution tracing with project memory and risk gates",
      allCta: "Browse all use cases →",
      allHref: "/use-cases",
      items: [
        {
          tag: "AI MEMORY",
          title: "Local Project Memory",
          desc: "Commit Terms and Business Flows into Git so humans and agents share live-verified specs.",
          cta: "Explore AI Memory →",
          href: "/ai-memory",
        },
        {
          tag: "RISK & DEAD CODE",
          title: "Risk & Dead-Code Detection",
          desc: "Gate pull requests on blast radius, import cycles, dead symbols, and targeted CI tests.",
          cta: "Explore Risk Detection →",
          href: "/risk-and-dead-code",
        },
        {
          tag: "AGENTIC AI",
          title: "Agentic Code Navigation",
          desc: "Give 15+ coding agents rem_graph_flow and rem_graph_callers over local MCP.",
          cta: "Explore Agentic AI →",
          href: "/agentic-ai",
        },
      ],
    },
    faq: {
      eyebrow: "EXECUTION TRACING FAQ",
      title: "Questions about call-graph tracing & edge confidence",
      items: [
        {
          question: "How does RemGraph handle dynamic dispatch or interface calls?",
          answer:
            "When a call targets a trait or interface with multiple implementations, or an untyped dynamic receiver, RemGraph flags the ambiguity explicitly and preserves unresolved_refs rather than silently inventing a wrong edge.",
        },
        {
          question: "Can coding agents trace business flows automatically?",
          answer:
            "Yes. Agents call rem_graph_flow over MCP to read declared steps and observed call evidence, and rem_graph_callers (plus optional rem_graph_callees via REM_GRAPH_MCP_TOOLS) to expand upstream and downstream hops in 9 ms p50.",
        },
        {
          question: "How do I compare a flow before and after a refactor?",
          answer:
            "Keep main indexed as the root Layer-Lens store and initialize your refactor worktree with rem-graph init <wt> --parent <main-repo>. Running impact, callers, or flows show on each path yields isolated, branch-exact traces.",
        },
      ],
    },
    cta: {
      eyebrow: "VERIFY EVERY EXECUTION PATH",
      title: "Turn call chains into live-verified, branch-aware traces",
      subtitle:
        "Install RemGraph to trace callers, audit dynamic dispatch honestly, and guard business flows in CI.",
      primaryCta: { label: "Install RemGraph →", href: "/download" },
      secondaryCta: { label: "Browse All Use Cases", href: "/use-cases" },
    },
  },

  zh: {
    slug: "execution-flow-tracing",
    hero: {
      eyebrow: "调用图与执行流追踪",
      title: "逐跳追踪每条调用路径——附带置信度信号与分支对比。",
      subtitle:
        "在代码库中精准追踪 [entry] → [logic] → [storage] 端到端执行链路，明晰解析置信度（区分已解析边与未解析/动态分发），并在 9 ms p50 内跨并行 Git 工作树对比调用方变化。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "阅读快速上手演练", href: "/docs/guide/quick-start" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "execution-flow-trace",
        alt: "执行流追踪流水线：入口符号与 flows/*.json 经由带置信度的调用图追踪器输出已验证链路、动态分发标记与多工作树分支差异",
        caption:
          "带置信度的调用图追踪将已验证边、诚实的未解析/动态分发信号与 Layer-Lens 分支差异结合在一起。",
      },
    },
    stats: [
      { value: "9 ms p50", label: "callers、callees 与流程核验延迟" },
      { value: "诚实边模型", label: "清晰区分 resolved_refs 与 unresolved_refs" },
      { value: "3.0 MiB", label: "对比重构流程的 Layer-Lens 增量层" },
      { value: "CLI + MCP + UI", label: "全端共享同一套追踪模型" },
    ],
    comparison: {
      eyebrow: "为什么需要带置信度的追踪",
      title: "LLM 猜想调用链 对比 确定性带置信度追踪",
      description:
        "LLM 容易隔着接口凭函数名编造调用顺序，而粗糙的静态工具面对动态分发往往静默丢边或错连。RemGraph 严格区分 tree-sitter 验证边与显式动态/未解析点。",
      theme: "dark",
      left: {
        badge: "LLM 猜测与粗糙脚本",
        title: "幻觉跳步与隐蔽的动态分发盲区",
        tone: "muted",
        points: [
          "编码助手仅凭函数名臆测看似合理的调用链，实际代码从未这样执行。",
          "多实现的 Trait/接口调用被悄悄拍平或错猜成单一实现。",
          "想对比 main 与重构分支的调用方变化，往往不得不重新索引整仓。",
          "手写时序图无法对照真实代码做自动校验，很快沦为陈旧文档。",
        ],
      },
      right: {
        badge: "REMGRAPH 执行流追踪",
        title: "实测调用证据、诚实信号与分支级差异对比",
        tone: "accent",
        points: [
          "每一跳均有 tree-sitter AST 与 SQLite resolved_refs 来源证据支撑。",
          "未解析引用与多实现动态分发位点会被显式标出，绝不默默伪造。",
          "声明的 flows/*.json 规约通过 flows show 呈现观测调用证据（1 → 2 → 3），并用 flows check 在 CI 中拦截缺失或歧义步骤。",
          "Layer-Lens 毫秒级对比工作树 A（main）与工作树 B（重构分支），无需复制索引。",
        ],
      },
    },
    splits: [
      {
        eyebrow: "可视化流程条带与逐跳置信度",
        title: "逐跳看清 A 如何到达 B，以及每条边的解析置信度",
        description:
          "在 RemGraph 查看器中打开任意已声明业务流程或 A → B 路径，对照源码原文阅读完整执行条带。每条边都带有解析置信度，静态调用与动态分发边界一目了然。",
        bullets: [
          "直观标注相邻流程步骤（[entry] → [logic] → [storage]）之间的实测调用证据。",
          "遇到拥有多个实现的 Trait 或接口调用时显式告警，而非假装只有单一目标。",
          "同时支持查看器可视化与 CLI / MCP（rem-graph flows show / rem_graph_flow）读取。",
        ],
        cta: { label: "体验查看器流程检查器 →", href: "/viewer" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-flow-light.webp",
          darkSrc: "/screens/viewer-flow-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器流程视图：展示端到端调用步骤、边置信度与源码上下文",
          caption: "查看器 Flow 视图：结合实时边证据与置信度标签审查多步执行链路。",
        },
      },
      {
        eyebrow: "实时流程漂移核验",
        title: "重构刚偏离规约，第一时间捕获调用方偏移",
        description:
          "正如 Click 8.1.7 实测演练所示：当重构把调用点从 unstyle:591 移到 plain_terminal_text:603 时，rem-graph callers 与 flows show 会立刻呈现调用方偏移与实测调用证据，而 rem-graph flows check 在声明步骤缺失或出现歧义时直接阻断 CI。",
        bullets: [
          "切换上方 main（已校验）与重构分支（漂移），查看实时边校验与 CI 退出码。",
          "配合 rem-graph callers 与 rem-graph callees 自由展开上下游邻接节点。",
          "编码助手通过 MCP（rem_graph_flow、rem_graph_callers）获取完全一致的结果。",
        ],
        cta: { label: "深入了解本机项目记忆 →", href: "/ai-memory" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "business-flows",
          alt: "交互式业务流程校验：对比 main 已验证边与重构分支漂移在 CI 中的表现",
          caption: "交互实证：切换 main（已校验）与重构分支（漂移）查看实时流程校验。",
        },
      },
      {
        eyebrow: "跨分支调用差异对比",
        title: "跨并行 Git 工作树追踪并对比执行路径",
        description:
          "在 main 与特性工作树上独立运行 rem-graph callers、callees 与 impact。Layer-Lens 在共享基础库之上叠加 3.0 MiB MVCC 增量层，保证每条分支的追踪结果零污染。",
        bullets: [
          "提 PR 前确认重构后的调用方变化符合预期。",
          "Schema v13 按层独立追踪 resolved_refs 与 unresolved_refs。",
          "零 LLM 调用，CLI、MCP 与查看器三端输出完全一致。",
        ],
        cta: { label: "阅读数据模型与边溯源 (English) →", href: "/docs/dev/data-model" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            { id: "trace-cli-zh", title: "追踪 callers、callees 与 flows", code: TRACE_CLI_SAMPLE },
            {
              id: "trace-diff-zh",
              title: "对比工作树并在 CI 中校验流程",
              code: TRACE_WORKTREE_DIFF,
            },
          ],
        },
      },
    ],
    cards: {
      eyebrow: "追踪质量保障",
      title: "为真实工程团队打造的诚实静态追踪",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "RESOLVED_REFS",
          title: "每条边皆可溯源",
          desc: "每条已解析的调用与引用边都记录了 tree-sitter 与类型/导入规则的绑定依据。",
        },
        {
          tag: "UNRESOLVED_REFS",
          title: "拒绝静默编造",
          desc: "动态分发、反射或无类型接收者位点作为诚实信号显式保留，不误导工程师。",
        },
        {
          tag: "LAYER-LENS 对比",
          title: "按分支隔离的链路核查",
          desc: "以每工作树 3.0 MiB 成本并排对比 main 与重构分支调用方，无需复制索引。",
        },
      ],
    },
    related: {
      eyebrow: "探索更多场景",
      title: "将执行流追踪与项目记忆和风险门禁联动",
      allCta: "浏览全部应用场景 →",
      allHref: "/use-cases",
      items: [
        {
          tag: "AI 记忆",
          title: "本机项目记忆",
          desc: "把 Terms 与 Business Flows 提交进 Git，让人与助手共享实时可验证规约。",
          cta: "查看 AI Memory →",
          href: "/ai-memory",
        },
        {
          tag: "风险与死代码",
          title: "死代码与回归风险检测",
          desc: "在 PR 合并前把关爆炸半径、循环导入、死符号与精准 CI 测试。",
          cta: "查看风险检测 →",
          href: "/risk-and-dead-code",
        },
        {
          tag: "AGENTIC AI",
          title: "MCP 智能体代码导航",
          desc: "通过本机 MCP 向 15+ 编码助手开放 rem_graph_flow 与 rem_graph_callers。",
          cta: "查看 Agentic AI →",
          href: "/agentic-ai",
        },
      ],
    },
    faq: {
      eyebrow: "执行流追踪常见问题",
      title: "关于调用图追踪与边置信度的疑问",
      items: [
        {
          question: "RemGraph 如何处理动态分发或接口调用？",
          answer:
            "当调用指向拥有多个实现的 Trait/接口或无静态类型的动态接收者时，RemGraph 会显式标出歧义并保留 unresolved_refs，绝不静默伪造错误调用边。",
        },
        {
          question: "编码助手能自动追踪业务流程吗？",
          answer:
            "可以。助手通过 MCP 调用 rem_graph_flow 获取已声明步骤与实测调用证据，并用 rem_graph_callers（以及可通过 REM_GRAPH_MCP_TOOLS 启用的 rem_graph_callees）在 9 ms p50 内扩展上下游链路。",
        },
        {
          question: "如何对比重构前后的执行调用链？",
          answer:
            "将 main 保持为 Layer-Lens 根索引，并用 rem-graph init <wt> --parent <main-repo> 初始化重构工作树，随后在两个路径分别运行 impact、callers 或 flows show 即可得到完全隔离的精准对比。",
        },
      ],
    },
    cta: {
      eyebrow: "验证每一条执行路径",
      title: "让调用链成为实时可验、按分支隔离的工程资产",
      subtitle: "安装 RemGraph，追踪调用方、诚实审视动态分发并在 CI 中守卫关键业务流程。",
      primaryCta: { label: "下载安装 RemGraph →", href: "/download" },
      secondaryCta: { label: "浏览全部应用场景", href: "/use-cases" },
    },
  },

  vi: {
    slug: "execution-flow-tracing",
    hero: {
      eyebrow: "TRUY VẾT ĐỒ THỊ GỌI & LUỒNG THỰC THI",
      title: "Truy vết mọi đường gọi — kèm tín hiệu độ tin cậy và đối chiếu nhánh.",
      subtitle:
        "Lần theo chính xác chuỗi thực thi [entry] → [logic] → [storage] xuyên codebase, kiểm tra độ tin cậy phân giải (resolved so với unresolved/dynamic dispatch) và so sánh dịch chuyển caller giữa các git worktree song song trong 9 ms p50.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Đọc hướng dẫn thực tế", href: "/docs/guide/quick-start" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "execution-flow-trace",
        alt: "Đường ống truy vết luồng thực thi từ symbol đầu vào và flows/*.json qua bộ truy vết đồ thị gọi có độ tin cậy, xuất chuỗi đã kiểm chứng, cờ dynamic dispatch và khác biệt worktree",
        caption:
          "Truy vết đồ thị gọi có độ tin cậy kết hợp cạnh đã xác thực, tín hiệu trung thực cho dynamic dispatch và đối chiếu nhánh Layer-Lens.",
      },
    },
    stats: [
      { value: "9 ms p50", label: "Độ trễ callers, callees & kiểm chứng flow" },
      { value: "Cạnh trung thực", label: "Phân tách rõ resolved_refs & unresolved_refs" },
      { value: "3.0 MiB", label: "Lớp delta Layer-Lens để đối chiếu bản refactor" },
      { value: "CLI + MCP + UI", label: "Một mô hình truy vết cho mọi công cụ" },
    ],
    comparison: {
      eyebrow: "VÌ SAO CẦN TRUY VẾT CÓ ĐỘ TIN CẬY",
      title: "Chuỗi gọi do LLM đoán so với truy vết xác định có độ tin cậy",
      description:
        "LLM dễ bịa đường gọi xuyên qua interface, còn công cụ tĩnh sơ sài thường âm thầm bỏ qua hoặc đoán sai dynamic dispatch. RemGraph tách bạch cạnh tree-sitter đã xác thực khỏi các điểm động/chưa phân giải.",
      theme: "dark",
      left: {
        badge: "LLM ĐOÁN & CÔNG CỤ SƠ SÀI",
        title: "Bước nhảy ảo giác & điểm mù dynamic dispatch",
        tone: "muted",
        points: [
          "Coding agent suy diễn chuỗi gọi nghe hợp lý từ tên hàm nhưng thực tế không hề chạy qua.",
          "Lời gọi trait/interface có nhiều bản cài đặt bị san phẳng hoặc đoán bừa thành một đích.",
          "So sánh caller giữa main và nhánh refactor đòi hỏi phải lập lại index toàn kho mã.",
          "Sơ đồ tuần tự viết tay nhanh chóng sai lệch vì không có cổng tự kiểm tra với mã thật.",
        ],
      },
      right: {
        badge: "TRUY VẾT LUỒNG REMGRAPH",
        title: "Bằng chứng gọi xác thực, tín hiệu trung thực & diff nhánh",
        tone: "accent",
        points: [
          "Mỗi bước nhảy được hậu thuẫn bởi tree-sitter AST chính xác và nguồn gốc resolved_refs trong SQLite.",
          "Tham chiếu chưa phân giải và điểm dynamic dispatch đa cài đặt được đánh dấu minh bạch.",
          "Đặc tả flows/*.json hiển thị bằng chứng gọi quan sát (1 → 2 → 3) qua flows show và chặn bước bị thiếu/mơ hồ trên CI bằng flows check.",
          "Layer-Lens so sánh Worktree A (main) và Worktree B (refactor) trong vài mili-giây không sao chép index.",
        ],
      },
    },
    splits: [
      {
        eyebrow: "DẢI LUỒNG TRỰC QUAN & ĐỘ TIN CẬY TỪNG BƯỚC",
        title: "Xem rõ A đi tới B như thế nào — từng bước kèm độ tin cậy phân giải",
        description:
          "Mở bất kỳ luồng nghiệp vụ khai báo hay đường đi A → B nào trong RemGraph Viewer để đọc trọn dải thực thi cạnh mã nguồn nguyên văn. Mỗi cạnh đều gắn độ tin cậy để bạn biết chính xác đâu là lời gọi tĩnh và đâu là dynamic dispatch.",
        bullets: [
          "Nổi bật bằng chứng gọi quan sát giữa các bước liên tiếp ([entry] → [logic] → [storage]).",
          "Cảnh báo rõ lời gọi trait/interface có nhiều bản cài đặt thay vì giả vờ chỉ có một đích.",
          "Dùng đồng nhất trên Viewer trực quan lẫn CLI / MCP (rem-graph flows show / rem_graph_flow).",
        ],
        cta: { label: "Khám phá bộ soi Flow trên Viewer →", href: "/viewer" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-flow-light.webp",
          darkSrc: "/screens/viewer-flow-dark.webp",
          width: 1440,
          height: 900,
          alt: "Chế độ Flow của RemGraph Viewer hiển thị các bước gọi đầu-cuối kèm độ tin cậy cạnh và ngữ cảnh mã nguồn",
          caption:
            "Chế độ Flow của Viewer: kiểm tra chuỗi thực thi nhiều bước với bằng chứng cạnh sống và nhãn độ tin cậy.",
        },
      },
      {
        eyebrow: "KIỂM CHỨNG LỆCH LUỒNG TRỰC TIẾP",
        title: "Bắt ngay caller dịch chuyển khi bản refactor trôi khỏi đặc tả",
        description:
          "Như đã kiểm chứng trên Click 8.1.7, khi bản refactor chuyển lời gọi từ unstyle:591 sang plain_terminal_text:603, rem-graph callers và flows show lập tức chỉ rõ caller dịch chuyển cùng bằng chứng gọi quan sát, còn rem-graph flows check chặn CI khi bước khai báo bị thiếu hoặc mơ hồ.",
        bullets: [
          "Chuyển qua lại main (Hợp lệ) và refactor (Lệch) để xem kiểm chứng cạnh trực tiếp và mã thoát CI.",
          "Kết hợp rem-graph callers và rem-graph callees để mở rộng nhanh thượng nguồn và hạ nguồn.",
          "Hoạt động y hệt qua MCP (rem_graph_flow, rem_graph_callers) cho các coding agent.",
        ],
        cta: { label: "Khám phá Bộ nhớ dự án cục bộ →", href: "/ai-memory" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "business-flows",
          alt: "Minh họa tương tác kiểm chứng Business Flows so sánh cạnh hợp lệ trên main với nhánh refactor bị trôi trong CI",
          caption:
            "Kiểm chứng tương tác: đổi giữa main (Hợp lệ) và refactor (Lệch) để xem cổng kiểm tra luồng.",
        },
      },
      {
        eyebrow: "ĐỐI CHIẾU ĐƯỜNG GỌI LIÊN NHÁNH",
        title: "Truy vết và so sánh đường thực thi trên nhiều git worktree song song",
        description:
          "Chạy rem-graph callers, callees và impact độc lập trên main lẫn worktree tính năng. Layer-Lens tính toán lớp phủ MVCC 3.0 MiB của mỗi worktree trên kho nền dùng chung với 0 rò rỉ giữa các nhánh.",
        bullets: [
          "Kiểm chứng bản refactor giữ đúng caller mong muốn trước khi mở pull request.",
          "Schema v13 theo dõi sạch resolved_refs và unresolved_refs theo từng lớp.",
          "0 lần gọi LLM và đầu ra nhất quán tuyệt đối giữa CLI, MCP và Viewer.",
        ],
        cta: {
          label: "Đọc Mô hình dữ liệu & Nguồn gốc cạnh (English) →",
          href: "/docs/dev/data-model",
        },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "trace-cli-vi",
              title: "truy vết callers, callees & flows",
              code: TRACE_CLI_SAMPLE,
            },
            {
              id: "trace-diff-vi",
              title: "đối chiếu worktree & kiểm tra flow trên CI",
              code: TRACE_WORKTREE_DIFF,
            },
          ],
        },
      },
    ],
    cards: {
      eyebrow: "CAM KẾT TRUY VẾT",
      title: "Truy vết tĩnh trung thực dành cho đội ngũ kỹ thuật thực chiến",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "RESOLVED_REFS",
          title: "Truy nguồn trên từng cạnh",
          desc: "Mỗi cạnh gọi và tham chiếu đã phân giải đều lưu cách tree-sitter cùng luật kiểu/import ràng buộc nó.",
        },
        {
          tag: "UNRESOLVED_REFS",
          title: "Không bao giờ tự bịa cạnh",
          desc: "Điểm dynamic dispatch, reflection hay receiver không kiểu luôn hiện rõ như tín hiệu trung thực.",
        },
        {
          tag: "LAYER-LENS DIFF",
          title: "Đối chiếu tách biệt theo nhánh",
          desc: "So sánh caller giữa main và bản refactor song song với 3.0 MiB mỗi worktree không nhân bản index.",
        },
      ],
    },
    related: {
      eyebrow: "KHÁM PHÁ THÊM TÌNH HUỐNG",
      title: "Kết nối truy vết luồng với bộ nhớ dự án và cổng kiểm soát rủi ro",
      allCta: "Xem tất cả trường hợp sử dụng →",
      allHref: "/use-cases",
      items: [
        {
          tag: "AI MEMORY",
          title: "Bộ nhớ dự án cục bộ",
          desc: "Commit Terms và Business Flows vào Git để người và agent chia sẻ đặc tả luôn khớp mã thật.",
          cta: "Khám phá AI Memory →",
          href: "/ai-memory",
        },
        {
          tag: "RỦI RO & DEAD CODE",
          title: "Phát hiện Rủi ro & Dead-Code",
          desc: "Chặn PR theo blast radius, vòng import, symbol chết và bộ test CI trúng đích.",
          cta: "Khám phá Phát hiện rủi ro →",
          href: "/risk-and-dead-code",
        },
        {
          tag: "AGENTIC AI",
          title: "Điều hướng mã cho Agents",
          desc: "Cung cấp rem_graph_flow và rem_graph_callers cho 15+ coding agent qua MCP cục bộ.",
          cta: "Khám phá Agentic AI →",
          href: "/agentic-ai",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP VỀ TRUY VẾT LUỒNG",
      title: "Giải đáp về truy vết đồ thị gọi & độ tin cậy cạnh",
      items: [
        {
          question: "RemGraph xử lý dynamic dispatch hay lời gọi interface như thế nào?",
          answer:
            "Khi lời gọi nhắm vào trait/interface có nhiều bản cài đặt hoặc receiver động chưa có kiểu tĩnh, RemGraph đánh dấu rõ sự mơ hồ và giữ nguyên unresolved_refs thay vì âm thầm tạo cạnh sai.",
        },
        {
          question: "Coding agent có thể tự động truy vết luồng nghiệp vụ không?",
          answer:
            "Có. Agent gọi rem_graph_flow qua MCP để đọc các bước khai báo cùng bằng chứng gọi quan sát, và gọi rem_graph_callers (cùng rem_graph_callees tùy chọn qua REM_GRAPH_MCP_TOOLS) để mở rộng thượng/hạ nguồn trong 9 ms p50.",
        },
        {
          question: "Làm sao so sánh một luồng trước và sau khi refactor?",
          answer:
            "Giữ main làm kho gốc Layer-Lens và khởi tạo worktree refactor bằng rem-graph init <wt> --parent <main-repo>. Chạy impact, callers hoặc flows show trên từng đường dẫn sẽ trả về kết quả tách biệt tuyệt đối.",
        },
      ],
    },
    cta: {
      eyebrow: "KIỂM CHỨNG MỌI ĐƯỜNG THỰC THI",
      title: "Biến chuỗi gọi hàm thành dấu vết sống kiểm chứng được theo từng nhánh",
      subtitle:
        "Cài đặt RemGraph để truy vết caller, soi dynamic dispatch trung thực và bảo vệ luồng nghiệp vụ trên CI.",
      primaryCta: { label: "Cài đặt RemGraph →", href: "/download" },
      secondaryCta: { label: "Xem tất cả Use Cases", href: "/use-cases" },
    },
  },
};
