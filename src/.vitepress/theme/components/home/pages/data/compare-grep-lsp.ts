import type { LocalizedComparePage } from "../compare-types";

const STEP_1_CMD =
  "curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh\nrem-graph init .";

const STEP_2_CMD = "rem-graph terms guide\nrem-graph terms check -p .\nrem-graph flows check -p .";

const STEP_3_CMD =
  "rem-graph install --target=claude,cursor --yes --init\n# Or auto-detect installed clients in one project-local step:\nrem-graph install --target=auto --yes --init";

const CLI_PARITY_SNIPPET =
  'rem-graph explore "strip ANSI color" -p .\nrem-graph callers strip_ansi -p .\nrem-graph impact strip_ansi -p . --depth 3';

export const COMPARE_GREP_LSP_DATA: LocalizedComparePage = {
  en: {
    slug: "compare/grep-lsp",
    hero: {
      eyebrow: "REMGRAPH VS GREP / RIPGREP & LSP",
      title: "Stop burning agent tokens on blind grep loops.",
      subtitle:
        "ripgrep excels at literal text matching and LSP powers in-editor type checking. RemGraph fills the missing deterministic graph layer: 1-shot multi-hop callers and impact in 9 ms p50, 3.0 MiB branch-isolated worktree overlays, and a Terms Gate that lifts explore hit rate from 17% to 96%.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Jump to comparison matrix", href: "#comparison-matrix" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "compare-grep-lsp",
        alt: "Animated comparison flow contrasting multi-round grep and LSP cold-start loops against RemGraph 1-shot deterministic Terms Gate and MVCC call-graph retrieval at 9 ms p50",
        caption:
          "Blind multi-round grep/LSP context burn vs RemGraph 1-shot deterministic retrieval (9 ms p50 · 0 LLM).",
      },
    },
    stats: [
      { value: "9 ms p50", label: "Callers & impact traversal latency" },
      { value: "17% → 96%", label: "Explore hit rate with Terms Gate" },
      { value: "8.1 s / 3.0 MiB", label: "Layer-Lens isolated worktree delta" },
      { value: "70–525 MiB", label: "Shared local daemon RAM · 0 LLM" },
    ],
    matrix: {
      eyebrow: "HEAD-TO-HEAD TECHNICAL MATRIX",
      title: "RemGraph vs grep/ripgrep & LSP",
      description:
        "Evaluated across the seven structural constraints that break coding agents and multi-branch workflows in medium-to-large repositories.",
      scrollHint: "Swipe horizontally to inspect the full comparison matrix →",
      criterionColLabel: "Criterion",
      remgraphColLabel: "RemGraph (Local Graph)",
      alternativeColLabel: "grep / ripgrep & LSP",
      rows: [
        {
          criterion: "Multi-hop callers & impact",
          criterionHint: "Transitive blast radius before refactoring",
          remgraph: {
            status: "yes",
            summary: "1-shot transitive graph in 9 ms p50",
            detail:
              "Pre-indexed tree-sitter AST + SQLite/FTS5 edges answer callers, callees, impact --depth N, and affected files in one deterministic query.",
          },
          alternative: {
            status: "partial",
            summary: "Multi-round grep or single-hop LSP",
            detail:
              "ripgrep matches raw text strings (comments, tests, shadowed names). LSP resolves 1-hop references per language server after project build/warmup.",
          },
        },
        {
          criterion: "Branch / Worktree isolation",
          criterionHint: "Parallel git worktrees & multi-agent branches",
          remgraph: {
            status: "yes",
            summary: "Layer-Lens: 8.1 s / 3.0 MiB delta",
            detail:
              "One shared main SQLite index serves every child worktree via MVCC delta layers (980× smaller than duplicating the index), isolating callers per branch.",
          },
          alternative: {
            status: "no",
            summary: "Full re-scan or separate LSP process",
            detail:
              "grep scans every worktree copy from scratch; running one LSP server per worktree multiplies RAM and compile warmup across branches.",
          },
        },
        {
          criterion: "Business vocabulary (Terms Gate)",
          criterionHint: "Mapping team phrases to code symbols",
          remgraph: {
            status: "yes",
            summary: "17% → 96% explore hit rate, 0 LLM",
            detail:
              "Git-tracked .rem-graph/terms.json maps multilingual domain phrases directly to verified symbols before graph traversal begins.",
          },
          alternative: {
            status: "no",
            summary: "Literal identifier matching only",
            detail:
              "Neither ripgrep nor LSP knows product terminology when code identifiers diverge from domain language, forcing agents to guess keywords.",
          },
        },
        {
          criterion: "Flow drift verification",
          criterionHint: "Detecting broken [entry] → [logic] → [storage] chains",
          remgraph: {
            status: "yes",
            summary: "Built-in flows show & flows check CI gate",
            detail:
              "Inspect observed call evidence between declared [entry] → [logic] → [storage] steps with flows show, and fail CI on missing or ambiguous steps with rem-graph flows check -p ..",
          },
          alternative: {
            status: "no",
            summary: "No architectural flow contract",
            detail:
              "Text search and editor LSP servers validate syntax and types per file, not cross-module business execution chains over time.",
          },
        },
        {
          criterion: "Offline / local-first privacy",
          criterionHint: "Zero cloud upload, zero telemetry",
          remgraph: {
            status: "yes",
            summary: "100% local · 0 LLM · air-gapped",
            detail:
              "Single MIT Rust binary with bundled SQLite/FTS5 and optional 32 MB offline embeddings (potion-code-16M-v2). Nothing leaves your machine.",
          },
          alternative: {
            status: "yes",
            summary: "100% local execution",
            detail:
              "ripgrep and local language servers also run fully offline without external API dependencies.",
          },
        },
        {
          criterion: "Token cost for coding agents",
          criterionHint: "Context window consumed to locate code",
          remgraph: {
            status: "yes",
            summary: "Compact 1-shot verbatim symbol trail",
            detail:
              "rem_graph_explore and rem_graph_impact return exact symbol spans and verified caller/callee chains in one MCP round-trip instead of dumping raw search hits.",
          },
          alternative: {
            status: "no",
            summary: "5–15 tool loops & noisy file dumps",
            detail:
              "Agents repeatedly run grep, open large files to filter false positives, and re-grep callers — inflating prompt tokens and latency.",
          },
        },
        {
          criterion: "Cold start & RAM footprint",
          criterionHint: "Multi-language monorepos on laptops",
          remgraph: {
            status: "yes",
            summary: "70–525 MiB shared daemon · 38 extractors",
            detail:
              "One Rust binary parses 38 language/template extractors into a single SQLite store with bounded daemon memory — no per-language runtime toolchain required.",
          },
          alternative: {
            status: "partial",
            summary: "Instant grep · heavy multi-LSP RAM",
            detail:
              "ripgrep uses negligible RAM, but running rust-analyzer, tsserver, pyright, and gopls together across polyglot repos consumes gigabytes and slow cold starts.",
          },
        },
      ],
      footnote:
        "All RemGraph figures are AS-BUILT measurements: 9 ms p50 callers/impact, 8.1 s / 3.0 MiB Layer-Lens child layer, 17% → 96% Terms Gate hit rate, 70–525 MiB shared daemon RAM, 0 LLM calls.",
    },
    splits: [
      {
        eyebrow: "COMPLEMENTARY BY DESIGN",
        title: "Keep ripgrep for exact strings and LSP for typing — add RemGraph for structure.",
        description:
          "RemGraph does not ask you to uninstall ripgrep or disable your IDE language server. Use ripgrep when you already know an exact literal string or regex, use LSP for live compiler diagnostics as you type, and hand multi-hop architecture, blast radius, and coding-agent context to RemGraph.",
        bullets: [
          "Same deterministic engine serves terminal CLI and 15+ MCP coding agents with identical output.",
          "Explicit honesty on dynamic dispatch: static call hops live in resolved tables while dynamic boundaries stay visibly flagged.",
          "Works immediately on polyglot repositories without installing SDKs or waiting for compiler builds.",
        ],
        pills: ["38 Extractors", "CLI + MCP Parity", "9 ms p50", "0 LLM Calls"],
        cta: { label: "Explore RemGraph Engine →", href: "/engine" },
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "cli-parity",
              title: "One deterministic query replaces 5+ grep loops",
              code: CLI_PARITY_SNIPPET,
            },
          ],
          note: "Every CLI command mirrors its MCP tool counterpart (rem_graph_explore, rem_graph_callers, rem_graph_impact).",
        },
      },
    ],
    adoption: {
      eyebrow: "3-STEP ADOPTION",
      title: "Add RemGraph alongside grep & LSP in 3 minutes",
      description:
        "Zero cloud accounts, zero build-system rewrites, and zero lock-in. Index once locally, encode key domain terms, and attach MCP to your coding agents.",
      theme: "dark",
      steps: [
        {
          num: "STEP 01",
          title: "Install binary & initialize local index",
          description:
            "Install the SHA-256 verified Rust binary and build the local SQLite/FTS5 code graph inside .rem-graph/.",
          codeTitle: "Install & index",
          code: STEP_1_CMD,
        },
        {
          num: "STEP 02",
          title: "Add Terms & verify Business Flows",
          description:
            "Commit team vocabulary in .rem-graph/terms.json (lifting hit rate from 17% to 96%) and verify declared call chains.",
          codeTitle: "Terms & flows check",
          code: STEP_2_CMD,
        },
        {
          num: "STEP 03",
          title: "Attach MCP to your coding agents",
          description:
            "Register RemGraph automatically for Claude Code, Cursor, Codex, OpenCode, and other MCP-compatible agents.",
          codeTitle: "Wire MCP agents",
          code: STEP_3_CMD,
        },
      ],
    },
    related: {
      eyebrow: "OTHER COMPARISONS",
      title: "Compare RemGraph with other code-intelligence approaches",
      items: [
        {
          tag: "COMPARE",
          title: "RemGraph vs Vector-only Code RAG",
          desc: "See why verified AST call edges + Terms Gate outperform chunk-and-embed cosine guesses.",
          cta: "Read comparison →",
          href: "/compare/vector-rag",
        },
        {
          tag: "COMPARE",
          title: "RemGraph vs Cloud Code Indexers",
          desc: "Compare remote multi-tenant upload and sync lag against 100% air-gapped local indexing and Layer-Lens.",
          cta: "Read comparison →",
          href: "/compare/cloud-indexers",
        },
        {
          tag: "COMPARE",
          title: "RemGraph vs Sourcegraph / SCIP",
          desc: "See how zero-build tree-sitter + Layer-Lens compares with CI-compiled .scip snapshot pipelines.",
          cta: "Read comparison →",
          href: "/compare/scip",
        },
      ],
    },
    faq: {
      eyebrow: "FAQ",
      title: "Common questions when moving from grep & LSP",
      items: [
        {
          question: "Does RemGraph replace ripgrep or my editor's LSP?",
          answer:
            "No — they solve different layers. Keep ripgrep for exact literal/regex searches and keep LSP for in-editor autocomplete and compiler type errors. Add RemGraph when humans or coding agents need fast cross-file callers, transitive blast radius, multi-worktree isolation, or business-vocabulary lookup.",
        },
        {
          question: "Why not just expose an LSP bridge over MCP to my coding agent?",
          answer:
            "LSP bridges inherit cold-start compilation times, require per-language toolchains, struggle across parallel git worktrees (one heavy server process per worktree), and still lack a business vocabulary layer or flow drift verification. RemGraph parses 38 languages locally into one SQLite/FTS5 graph and serves 1-shot queries in 9 ms p50.",
        },
        {
          question: "How does RemGraph handle dynamic languages where static calls are ambiguous?",
          answer:
            "RemGraph stays honest rather than fabricating edges: verified static call hops are stored separately from unresolved dynamic references, so both CLI and MCP clearly surface dynamic dispatch boundaries instead of silently hiding them.",
        },
        {
          question: "Does RemGraph send any code or queries to an LLM or cloud server?",
          answer:
            "Never. RemGraph runs 100% locally with 0 LLM calls and zero outbound telemetry. Even optional semantic search uses a bundled 32 MB offline static embedding model (potion-code-16M-v2) on CPU.",
        },
      ],
    },
    cta: {
      eyebrow: "TRY IT ON YOUR REPO",
      title: "Measure 1-shot graph retrieval against grep on your own codebase.",
      subtitle:
        "Install one MIT-licensed Rust binary, run rem-graph init ., and compare a real callers or explore query in under two minutes.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Read Quick Start", href: "/docs/guide/quick-start" },
    },
  },

  zh: {
    slug: "compare/grep-lsp",
    hero: {
      eyebrow: "REMGRAPH 对比 GREP / RIPGREP 与 LSP",
      title: "别再让编码助手在盲目 grep 循环里白烧上下文。",
      subtitle:
        "ripgrep 擅长字面文本匹配，LSP 擅长编辑器内实时类型检查。RemGraph 补齐缺失的本机确定性代码图谱层：9 ms p50 单次返回多跳 callers/impact、3.0 MiB 分支隔离工作树增量层，以及把 explore 命中率从 17% 提至 96% 的 Terms Gate。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "查看完整对比矩阵", href: "#comparison-matrix" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "compare-grep-lsp",
        alt: "动态对比流程图：上方为 grep 多轮盲搜与 LSP 冷启动循环消耗 Token，下方为 RemGraph 通过 Terms Gate 与 MVCC 调用图 9 ms p50 一次命中上下文",
        caption:
          "多轮盲目 grep/LSP 试错对比 RemGraph 一次命中确定性图谱（9 ms p50 · 0 次 LLM 调用）。",
      },
    },
    stats: [
      { value: "9 ms p50", label: "callers 与 impact 图遍历延迟" },
      { value: "17% → 96%", label: "启用 Terms Gate 后 explore 命中率" },
      { value: "8.1 s / 3.0 MiB", label: "Layer-Lens 单工作树隔离增量层" },
      { value: "70–525 MiB", label: "本机共享守护进程内存 · 0 LLM" },
    ],
    matrix: {
      eyebrow: "核心能力逐项对比",
      title: "RemGraph 对比 grep/ripgrep 与 LSP",
      description: "围绕中大型仓库与多分支 AI 编码中最容易踩坑的 7 项工程指标进行直接对照。",
      scrollHint: "左右滑动查看完整对比矩阵 →",
      criterionColLabel: "对比维度",
      remgraphColLabel: "RemGraph（本机代码图谱）",
      alternativeColLabel: "grep / ripgrep 与 LSP",
      rows: [
        {
          criterion: "多跳 callers 与影响面分析",
          criterionHint: "重构前的传递性爆炸半径评估",
          remgraph: {
            status: "yes",
            summary: "9 ms p50 单次返回多跳图谱",
            detail:
              "预构建 tree-sitter AST + SQLite/FTS5 调用边，一条命令直接给出 callers、callees、impact --depth N 与受影响文件。",
          },
          alternative: {
            status: "partial",
            summary: "多轮 grep 拼接或单跳 LSP",
            detail:
              "ripgrep 只能匹配纯文本（混杂注释、测试与同名符号）；LSP 需先加载语言服务器并预热，通常一次只展开单跳引用。",
          },
        },
        {
          criterion: "分支与 Git Worktree 隔离",
          criterionHint: "多分支并行开发与多 Agent 工作树",
          remgraph: {
            status: "yes",
            summary: "Layer-Lens：8.1 s / 3.0 MiB 增量层",
            detail:
              "主分支共享单一 SQLite 索引，每个子工作树叠加极小 MVCC 增量层（比整库复制小 980 倍），精准隔离不同分支调用方。",
          },
          alternative: {
            status: "no",
            summary: "全量重复扫描或启动多套 LSP 进程",
            detail:
              "grep 在每个 worktree 重复全盘扫文件；为每个工作树单开 LSP 服务器会让内存与编译预热成倍膨胀。",
          },
        },
        {
          criterion: "业务术语表（Terms Gate）",
          criterionHint: "用团队自然语言短语直达代码符号",
          remgraph: {
            status: "yes",
            summary: "explore 命中率 17% → 96%，0 LLM",
            detail:
              "纳入 Git 管理的 .rem-graph/terms.json 在图遍历前将多语言业务短语直接锚定到真实符号，确定且团队共享。",
          },
          alternative: {
            status: "no",
            summary: "仅支持字面标识符匹配",
            detail:
              "当业务说法与代码命名不一致时，ripgrep 与 LSP 都无法理解领域词表，编码助手只能反复猜关键词。",
          },
        },
        {
          criterion: "业务流程漂移校验",
          criterionHint: "验证 [entry] → [logic] → [storage] 链路",
          remgraph: {
            status: "yes",
            summary: "内置 flows show 证据与 flows check CI 门禁",
            detail:
              "通过 flows show 查看声明的多步业务流程各环节实测调用证据，并用 rem-graph flows check -p . 在 CI 中拦截缺失或歧义步骤。",
          },
          alternative: {
            status: "no",
            summary: "无跨模块流程契约校验",
            detail:
              "文本搜索与编辑器 LSP 关注单文件语法和类型，无法持续校验跨模块业务执行链是否发生漂移。",
          },
        },
        {
          criterion: "离线与本机优先隐私",
          criterionHint: "零云端上传、零遥测、支持内网隔离",
          remgraph: {
            status: "yes",
            summary: "100% 本机运行 · 0 LLM · 零外传",
            detail:
              "单个 MIT 开源 Rust 二进制内置 SQLite/FTS5 与可选 32 MB 离线词向量（potion-code-16M-v2），源码永不离开本机。",
          },
          alternative: {
            status: "yes",
            summary: "100% 本机执行",
            detail: "ripgrep 与本机语言服务器同样完全离线运行，不依赖外部云端 API。",
          },
        },
        {
          criterion: "编码助手 Token 消耗",
          criterionHint: "定位上下文消耗的窗口预算",
          remgraph: {
            status: "yes",
            summary: "1-shot 返回精简原文与调用链",
            detail:
              "rem_graph_explore 与 rem_graph_impact 在一次 MCP 往返中返回精确符号片段与上下游路径，避免大段噪声输出。",
          },
          alternative: {
            status: "no",
            summary: "5–15 轮试错调用与整文件灌入",
            detail:
              "编码助手需反复 grep、打开整文件过滤误报再二次追踪调用方，显著拉高提示词 Token 与等待时间。",
          },
        },
        {
          criterion: "冷启动与内存占用",
          criterionHint: "多语言仓库在开发机上的长期开销",
          remgraph: {
            status: "yes",
            summary: "70–525 MiB 共享守护进程 · 38 解析器",
            detail:
              "单二进制覆盖 38 种语言/模板提取器并写入统一 SQLite 图谱，无需预先安装各语言编译工具链。",
          },
          alternative: {
            status: "partial",
            summary: "grep 极轻 · 多套 LSP 内存高昂",
            detail:
              "ripgrep 几乎不占内存，但在多语言仓同时拉起 rust-analyzer、tsserver、pyright 与 gopls 往往消耗数 GB 内存且冷启动缓慢。",
          },
        },
      ],
      footnote:
        "以上 RemGraph 指标均为 AS-BUILT 实测值：9 ms p50 callers/impact、8.1 s / 3.0 MiB Layer-Lens 子层、17% → 96% Terms 命中率、70–525 MiB 守护进程内存、0 LLM 调用。",
    },
    splits: [
      {
        eyebrow: "互补而非强制替代",
        title: "保留 ripgrep 查精确字符串、LSP 做编辑补全——把图谱结构交给 RemGraph。",
        description:
          "采用 RemGraph 无需卸载 ripgrep 或关闭 IDE 的 LSP。当你已知精确正则时继续用 ripgrep，写代码时继续用 LSP 检查类型，而跨文件多跳影响面、多工作树隔离和 AI 助手 MCP 上下文统一交给 RemGraph。",
        bullets: [
          "终端 CLI 与 15+ MCP 编码助手共享同一确定性引擎与一致输出。",
          "如实暴露动态派发边界：静态确认边与未解析动态引用分层存储，绝不伪造调用关系。",
          "无需配置编译器或语言运行时，拉下多语言仓库即可立刻索引查询。",
        ],
        pills: ["38 种解析器", "CLI + MCP 同源", "9 ms p50", "0 LLM 调用"],
        cta: { label: "深入了解 RemGraph 引擎 →", href: "/engine" },
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "cli-parity",
              title: "一条确定性图谱命令替代 5+ 轮盲目 grep",
              code: CLI_PARITY_SNIPPET,
            },
          ],
          note: "每条 CLI 命令均与对应 MCP 工具（rem_graph_explore、rem_graph_callers、rem_graph_impact）行为等价。",
        },
      },
    ],
    adoption: {
      eyebrow: "三步接入",
      title: "3 分钟为现有 grep & LSP 工作流叠加上 RemGraph",
      description:
        "无需云端账号、无需改造构建脚本。本机索引一次，补齐关键术语表并自动写入编码助手 MCP 配置。",
      theme: "dark",
      steps: [
        {
          num: "步骤 01",
          title: "安装二进制并初始化本机索引",
          description:
            "安装带 SHA-256 校验的 Rust 二进制，在项目目录生成 .rem-graph/ SQLite/FTS5 代码图谱。",
          codeTitle: "安装与初始化",
          code: STEP_1_CMD,
        },
        {
          num: "步骤 02",
          title: "配置 Terms 术语表与 Flows 校验",
          description:
            "将团队业务短语提交至 .rem-graph/terms.json（命中率 17% → 96%），并持续校验核心流程链路。",
          codeTitle: "术语与流程校验",
          code: STEP_2_CMD,
        },
        {
          num: "步骤 03",
          title: "一键接入编码助手 MCP",
          description: "自动写入 Claude Code、Cursor、Codex、OpenCode 等 MCP 助手配置，立即生效。",
          codeTitle: "写入 MCP 配置",
          code: STEP_3_CMD,
        },
      ],
    },
    related: {
      eyebrow: "其他方案对比",
      title: "继续对比 RemGraph 与其他代码检索工具",
      items: [
        {
          tag: "方案对比",
          title: "RemGraph 对比纯向量 Code RAG",
          desc: "看确定性 AST 调用边 + Terms Gate 为何全面胜过按块余弦近似检索。",
          cta: "查看对比 →",
          href: "/compare/vector-rag",
        },
        {
          tag: "方案对比",
          title: "RemGraph 对比云端代码索引",
          desc: "对比源码上传、多租户同步延迟与 100% 离线本机图谱及 Layer-Lens 分支隔离。",
          cta: "查看对比 →",
          href: "/compare/cloud-indexers",
        },
        {
          tag: "方案对比",
          title: "RemGraph 对比 Sourcegraph / SCIP",
          desc: "看零编译 tree-sitter + Layer-Lens 如何对比依赖 CI 编译导出的 .scip 快照体系。",
          cta: "查看对比 →",
          href: "/compare/scip",
        },
      ],
    },
    faq: {
      eyebrow: "常见问题",
      title: "从 grep 与 LSP 升级的常见疑问",
      items: [
        {
          question: "RemGraph 会完全替代 ripgrep 或编辑器里的 LSP 吗？",
          answer:
            "不会，三者职责互补。精确字面/正则搜索继续用 ripgrep，写代码时的自动补全和编译错误检查继续用 LSP；而跨文件多跳 callers/impact、并行工作树隔离、团队业务术语检索以及 AI 助手 MCP 上下文则交给 RemGraph。",
        },
        {
          question: "为什么不直接把 LSP 通过 MCP 桥接给编码助手？",
          answer:
            "LSP 桥接仍受限于语言工具链安装与冷启动编译耗时，在多工作树并行场景下需要重复拉起多个高内存语言服务器，且不具备业务术语网关（Terms Gate）与业务流程漂移检测能力。RemGraph 单个本机二进制即覆盖 38 种语言并以 9 ms p50 返回确定性图谱结果。",
        },
        {
          question: "面对动态语言的动态派发，RemGraph 如何保证结果诚实可信？",
          answer:
            "RemGraph 绝不臆造调用边：静态已解析调用关系与未解析的动态引用分开存储，CLI 与 MCP 都会显式标记动态边界，方便人与助手准确判断风险。",
        },
        {
          question: "RemGraph 会把代码或查询上传到云端或调用 LLM 吗？",
          answer:
            "完全不会。RemGraph 100% 本机运行、0 LLM 调用、零遥测上报；即便开启可选语义检索，也只在本地 CPU 运行 32 MB 离线静态词向量模型（potion-code-16M-v2）。",
        },
      ],
    },
    cta: {
      eyebrow: "在你的仓库实测",
      title: "用自己的代码库对比一次 1-shot 图谱查询与盲目 grep。",
      subtitle:
        "安装单个 MIT 协议 Rust 二进制，运行 rem-graph init .，两分钟内亲测 callers 与 explore 差异。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "阅读快速上手", href: "/docs/guide/quick-start" },
    },
  },

  vi: {
    slug: "compare/grep-lsp",
    hero: {
      eyebrow: "REMGRAPH SO VỚI GREP / RIPGREP & LSP",
      title: "Ngừng đốt token của coding agent vào các vòng grep mò mẫm.",
      subtitle:
        "ripgrep rất nhanh khi khớp chuỗi nguyên văn và LSP xuất sắc cho kiểm tra kiểu trong IDE. RemGraph lấp đầy lớp đồ thị xác định còn thiếu: truy vấn callers/impact nhiều bước 1-shot trong 9 ms p50, lớp worktree tách nhánh 3.0 MiB và Terms Gate nâng tỉ lệ trúng explore từ 17% lên 96%.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Xem bảng so sánh chi tiết", href: "#comparison-matrix" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "compare-grep-lsp",
        alt: "Sơ đồ động đối chiếu vòng lặp grep/LSP tốn token với luồng truy vấn 1-shot xác định của RemGraph qua Terms Gate và đồ thị MVCC trong 9 ms p50",
        caption:
          "Vòng lặp grep/LSP đốt ngữ cảnh so với truy vấn đồ thị xác định 1-shot của RemGraph (9 ms p50 · 0 LLM).",
      },
    },
    stats: [
      { value: "9 ms p50", label: "Độ trễ duyệt callers & impact" },
      { value: "17% → 96%", label: "Tỉ lệ trúng explore với Terms Gate" },
      { value: "8.1 s / 3.0 MiB", label: "Lớp delta Layer-Lens cho mỗi worktree" },
      { value: "70–525 MiB", label: "RAM daemon cục bộ dùng chung · 0 LLM" },
    ],
    matrix: {
      eyebrow: "MA TRẬN ĐỐI CHIẾU KỸ THUẬT",
      title: "RemGraph vs grep/ripgrep & LSP",
      description:
        "So sánh trực diện 7 tiêu chí cấu trúc quyết định hiệu quả của coding agent và quy trình nhiều nhánh trên repo lớn.",
      scrollHint: "Vuốt ngang để xem đầy đủ bảng so sánh →",
      criterionColLabel: "Tiêu chí",
      remgraphColLabel: "RemGraph (Đồ thị cục bộ)",
      alternativeColLabel: "grep / ripgrep & LSP",
      rows: [
        {
          criterion: "Callers & impact nhiều bước",
          criterionHint: "Đo vùng ảnh hưởng bắc cầu trước khi refactor",
          remgraph: {
            status: "yes",
            summary: "Đồ thị nhiều bước 1-shot trong 9 ms p50",
            detail:
              "Index AST tree-sitter + SQLite/FTS5 trả về callers, callees, impact --depth N và danh sách file chịu ảnh hưởng trong một lệnh xác định.",
          },
          alternative: {
            status: "partial",
            summary: "Grep lặp nhiều vòng hoặc LSP 1 bước",
            detail:
              "ripgrep khớp văn bản thô (lẫn comment, test, tên trùng). LSP giải tham chiếu 1 bước theo từng language server sau khi khởi động và build dự án.",
          },
        },
        {
          criterion: "Tách nhánh / Git Worktree",
          criterionHint: "Chạy nhiều git worktree & agent song song",
          remgraph: {
            status: "yes",
            summary: "Layer-Lens: delta 8.1 s / 3.0 MiB",
            detail:
              "Một index SQLite dùng chung trên main phục vụ mọi worktree con qua lớp delta MVCC (nhỏ hơn 980× so với nhân bản index), tách bạch caller theo từng nhánh.",
          },
          alternative: {
            status: "no",
            summary: "Quét lại toàn bộ hoặc mở nhiều tiến trình LSP",
            detail:
              "grep quét lại từng bản sao worktree từ đầu; chạy mỗi nhánh một tiến trình LSP làm nhân đôi RAM và thời gian khởi động biên dịch.",
          },
        },
        {
          criterion: "Từ vựng nghiệp vụ (Terms Gate)",
          criterionHint: "Ánh xạ cụm từ đội ngũ tới đúng symbol mã",
          remgraph: {
            status: "yes",
            summary: "Nâng tỉ lệ trúng 17% → 96%, 0 LLM",
            detail:
              "Tệp .rem-graph/terms.json lưu trong Git ánh xạ thẳng cụm từ nghiệp vụ đa ngôn ngữ tới symbol xác thực trước khi duyệt đồ thị.",
          },
          alternative: {
            status: "no",
            summary: "Chỉ khớp chuỗi định danh nguyên văn",
            detail:
              "Cả ripgrep lẫn LSP đều không hiểu thuật ngữ sản phẩm khi tên hàm/lớp khác cách gọi nghiệp vụ, buộc agent phải đoán mò từ khóa.",
          },
        },
        {
          criterion: "Kiểm chứng lệch luồng (Flow drift)",
          criterionHint: "Phát hiện gãy chuỗi [entry] → [logic] → [storage]",
          remgraph: {
            status: "yes",
            summary: "Tích hợp flows show & cổng CI flows check",
            detail:
              "Xem bằng chứng cạnh gọi thực tế giữa các bước đã khai báo qua flows show, và chặn bước bị thiếu hoặc nhập nhằng trong CI bằng rem-graph flows check -p ..",
          },
          alternative: {
            status: "no",
            summary: "Không có hợp đồng luồng kiến trúc",
            detail:
              "Tìm kiếm văn bản và LSP chỉ kiểm tra cú pháp/kiểu cục bộ, không theo dõi tính toàn vẹn của chuỗi thực thi nghiệp vụ xuyên module.",
          },
        },
        {
          criterion: "Quyền riêng tư cục bộ / ngoại tuyến",
          criterionHint: "Không đám mây, không telemetry, chạy air-gapped",
          remgraph: {
            status: "yes",
            summary: "100% cục bộ · 0 LLM · không gửi mã ra ngoài",
            detail:
              "Một binary Rust MIT tích hợp SQLite/FTS5 và mô hình embedding ngoại tuyến 32 MB tùy chọn (potion-code-16M-v2). Dữ liệu không rời khỏi máy.",
          },
          alternative: {
            status: "yes",
            summary: "100% chạy trên máy",
            detail:
              "ripgrep và các language server cục bộ cũng chạy ngoại tuyến hoàn toàn không cần API ngoài.",
          },
        },
        {
          criterion: "Chi phí token cho coding agents",
          criterionHint: "Lượng cửa sổ ngữ cảnh tiêu hao để tìm mã",
          remgraph: {
            status: "yes",
            summary: "Trả về đoạn mã & chuỗi gọi gọn trong 1 lượt",
            detail:
              "rem_graph_explore và rem_graph_impact trả đúng symbol nguyên văn cùng caller/callee đã kiểm chứng trong 1 round-trip MCP thay vì đổ kết quả thô.",
          },
          alternative: {
            status: "no",
            summary: "5–15 vòng gọi tool & đổ tràn file nhiễu",
            detail:
              "Agent phải grep lặp lại, mở hàng loạt file để lọc nhiễu rồi grep tiếp caller — làm tăng mạnh số token và độ trễ.",
          },
        },
        {
          criterion: "Khởi động lạnh & mức RAM",
          criterionHint: "Kho mã đa ngôn ngữ trên máy lập trình viên",
          remgraph: {
            status: "yes",
            summary: "Daemon dùng chung 70–525 MiB · 38 ngôn ngữ",
            detail:
              "Một binary Rust phân tích 38 trình trích xuất ngôn ngữ/template vào cùng kho SQLite có giới hạn RAM, không cần cài toolchain riêng.",
          },
          alternative: {
            status: "partial",
            summary: "grep rất nhẹ · nhiều LSP tốn hàng GB RAM",
            detail:
              "ripgrep tốn rất ít RAM, nhưng bật đồng thời rust-analyzer, tsserver, pyright và gopls trên repo đa ngôn ngữ tiêu tốn nhiều GB RAM và khởi động chậm.",
          },
        },
      ],
      footnote:
        "Mọi thông số RemGraph đều là số đo thực tế AS-BUILT: 9 ms p50 callers/impact, 8.1 s / 3.0 MiB lớp con Layer-Lens, 17% → 96% tỉ lệ trúng Terms, 70–525 MiB RAM daemon, 0 lần gọi LLM.",
    },
    splits: [
      {
        eyebrow: "BỔ TRỢ ĐÚNG LỚP",
        title: "Giữ ripgrep cho chuỗi nguyên văn, LSP cho IDE — thêm RemGraph cho cấu trúc đồ thị.",
        description:
          "RemGraph không yêu cầu bạn gỡ ripgrep hay tắt LSP trong trình soạn thảo. Hãy dùng ripgrep khi đã biết chính xác chuỗi/regex, dùng LSP để báo lỗi kiểu khi gõ mã, và giao bài toán duyệt nhiều bước, vùng ảnh hưởng đa worktree cùng ngữ cảnh MCP của agent cho RemGraph.",
        bullets: [
          "Cùng một động cơ xác định phục vụ CLI terminal và 15+ coding agent qua MCP với đầu ra tương đương.",
          "Minh bạch ranh giới gọi động: cạnh tĩnh đã phân giải tách riêng với tham chiếu động chưa xác định.",
          "Chạy ngay trên kho mã đa ngôn ngữ mà không cần cài SDK hay chờ biên dịch toàn dự án.",
        ],
        pills: ["38 Trình trích xuất", "Tương đương CLI + MCP", "9 ms p50", "0 LLM"],
        cta: { label: "Khám phá RemGraph Engine →", href: "/engine" },
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "cli-parity",
              title: "Một truy vấn đồ thị xác định thay thế 5+ vòng grep",
              code: CLI_PARITY_SNIPPET,
            },
          ],
          note: "Mỗi lệnh CLI đều tương đương hành vi với công cụ MCP tương ứng (rem_graph_explore, rem_graph_callers, rem_graph_impact).",
        },
      },
    ],
    adoption: {
      eyebrow: "ÁP DỤNG TRONG 3 BƯỚC",
      title: "Gắn RemGraph song song với grep & LSP trong 3 phút",
      description:
        "Không cần tài khoản đám mây, không sửa hệ thống build. Lập index cục bộ một lần, thêm thuật ngữ dự án và kết nối MCP cho coding agent.",
      theme: "dark",
      steps: [
        {
          num: "BƯỚC 01",
          title: "Cài binary & lập index cục bộ",
          description:
            "Cài binary Rust kiểm chứng SHA-256 và tạo đồ thị SQLite/FTS5 cục bộ trong thư mục .rem-graph/.",
          codeTitle: "Cài đặt & lập index",
          code: STEP_1_CMD,
        },
        {
          num: "BƯỚC 02",
          title: "Khai báo Terms & kiểm tra Business Flows",
          description:
            "Lưu từ điển nghiệp vụ trong .rem-graph/terms.json (nâng tỉ lệ trúng 17% → 96%) và kiểm chứng chuỗi gọi.",
          codeTitle: "Kiểm tra Terms & Flows",
          code: STEP_2_CMD,
        },
        {
          num: "BƯỚC 03",
          title: "Gắn MCP vào các coding agent",
          description:
            "Tự động cấu hình RemGraph MCP cho Claude Code, Cursor, Codex, OpenCode và các agent hỗ trợ MCP.",
          codeTitle: "Cấu hình MCP",
          code: STEP_3_CMD,
        },
      ],
    },
    related: {
      eyebrow: "SO SÁNH KHÁC",
      title: "Đối chiếu RemGraph với các hướng tiếp cận khác",
      items: [
        {
          tag: "SO SÁNH",
          title: "RemGraph vs Vector-only Code RAG",
          desc: "Xem vì sao cạnh gọi AST xác thực + Terms Gate vượt trội hơn dự đoán cosine cắt khúc.",
          cta: "Đọc so sánh →",
          href: "/compare/vector-rag",
        },
        {
          tag: "SO SÁNH",
          title: "RemGraph vs Cloud Code Indexers",
          desc: "So sánh tải mã lên đám mây và độ trễ đồng bộ với index air-gapped 100% cục bộ + Layer-Lens.",
          cta: "Đọc so sánh →",
          href: "/compare/cloud-indexers",
        },
        {
          tag: "SO SÁNH",
          title: "RemGraph vs Sourcegraph / SCIP",
          desc: "Xem tree-sitter không cần build + Layer-Lens khác biệt thế nào với đường ống dump .scip trên CI.",
          cta: "Đọc so sánh →",
          href: "/compare/scip",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP",
      title: "Giải đáp khi kết hợp RemGraph cùng grep & LSP",
      items: [
        {
          question: "RemGraph có thay thế hoàn toàn ripgrep hay LSP trong IDE không?",
          answer:
            "Không — mỗi công cụ phụ trách đúng lớp của mình. Giữ ripgrep để tìm chuỗi/regex nguyên văn và giữ LSP để gợi ý mã, bắt lỗi kiểu khi lập trình; dùng RemGraph khi người hoặc coding agent cần callers/impact nhiều bước, tách nhánh worktree, Terms Gate và ngữ cảnh MCP gọn nhẹ.",
        },
        {
          question: "Vì sao không bọc trực tiếp LSP qua MCP cho coding agent?",
          answer:
            "Cầu nối LSP vẫn vướng thời gian khởi động biên dịch, yêu cầu toolchain riêng cho từng ngôn ngữ, tốn nhiều RAM khi mở song song nhiều git worktree và không có Terms Gate hay kiểm tra lệch Business Flows. RemGraph dùng một binary duy nhất cho 38 ngôn ngữ và phản hồi trong 9 ms p50.",
        },
        {
          question: "RemGraph xử lý gọi hàm động trong ngôn ngữ động như thế nào?",
          answer:
            "RemGraph ưu tiên sự trung thực thay vì bịa cạnh gọi: các bước gọi tĩnh đã xác nhận được tách rõ khỏi tham chiếu động chưa phân giải để cả CLI và MCP báo rõ ranh giới gọi động.",
        },
        {
          question: "RemGraph có gửi mã nguồn hay truy vấn lên đám mây hoặc gọi LLM không?",
          answer:
            "Tuyệt đối không. RemGraph chạy 100% trên máy với 0 lần gọi LLM và không thu thập telemetry. Ngay cả tìm kiếm ngữ nghĩa tùy chọn cũng dùng mô hình tĩnh ngoại tuyến 32 MB (potion-code-16M-v2) chạy trực tiếp trên CPU.",
        },
      ],
    },
    cta: {
      eyebrow: "THỬ NGAY TRÊN REPO CỦA BẠN",
      title: "Đo trực tiếp truy vấn đồ thị 1-shot so với grep trên chính codebase của bạn.",
      subtitle:
        "Cài một binary Rust giấy phép MIT, chạy rem-graph init . và so sánh lệnh callers hoặc explore thực tế trong chưa đầy 2 phút.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Đọc Bắt đầu nhanh", href: "/docs/guide/quick-start" },
    },
  },
};
