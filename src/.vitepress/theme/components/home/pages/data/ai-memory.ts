import type { LocalizedUseCasePage } from "../usecase-types";

const TERMS_MEMORY_SAMPLE = `{
  "terms": {
    "ansi escape stripping": ["strip_ansi", "unstyle"],
    "terminal color removal": ["strip_ansi"],
    "checkout total": ["checkout", "applyDiscount", "tax"]
  }
}`;

const FLOWS_MEMORY_SAMPLE = `{
  "id": "plain-output",
  "title": "Plain terminal output",
  "description": "Strip ANSI escape sequences before plain terminal rendering.",
  "steps": [
    { "role": "entry", "symbol": "unstyle" },
    { "role": "logic", "symbol": "strip_ansi" }
  ]
}`;

const MEMORY_CI_SAMPLE = `# Verify project memory against the live tree-sitter index in CI
export REM_GRAPH_NO_DAEMON=1
rem-graph sync .
rem-graph terms check -p .                   # fails if a mapped symbol is missing or phrases collide
rem-graph flows check -p . --dir docs/flows  # fails if any declared step is missing or ambiguous`;

export const AI_MEMORY_DATA: LocalizedUseCasePage = {
  en: {
    slug: "ai-memory",
    hero: {
      eyebrow: "LOCAL PROJECT MEMORY · TERMS & FLOWS",
      title: "Your project memory. Inside your repo. Verified on every commit.",
      subtitle:
        "Store domain vocabulary (.rem-graph/terms.json lifting explore hit rate from 17% to 96%) and architectural call chains (.rem-graph/flows/*.json) directly in Git — PR-reviewable, CI-checked against live code, and 100% zero-egress on-device.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Read Quick Start Guide", href: "/docs/guide/quick-start" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "ai-memory-repo",
        alt: "Local Project Memory architecture where git-tracked terms.json and flows/*.json feed RemGraph MVCC SQLite/FTS5 index for explore, CI drift gates, and 15+ MCP agents with zero egress",
        caption:
          "Project memory lives in plain JSON inside Git and runs 100% on-device — zero external memory cloud.",
      },
    },
    stats: [
      { value: "17% → 96%", label: "explore hit rate with .rem-graph/terms.json" },
      { value: "Live CI Gate", label: "flows check catches drifted call chains" },
      { value: "0 bytes out", label: "100% on-device · zero cloud memory sync" },
      { value: "Git-native", label: "Versioned, diffed & reviewed in every PR" },
    ],
    comparison: {
      eyebrow: "WHY REPO-NATIVE MEMORY",
      title: "Ephemeral chat memory vs. RemGraph Local Project Memory",
      description:
        "Cloud agent memory stores unverified prose notes that rot as soon as someone renames a function. RemGraph anchors every piece of memory to real symbols and live call-graph edges inside your repository.",
      theme: "dark",
      left: {
        badge: "EPHEMERAL / CLOUD AGENT MEMORY",
        title: "Unverified prose trapped in private sessions",
        tone: "muted",
        points: [
          "Every developer and coding agent re-explains domain vocabulary in chat prompts.",
          "Markdown docs and cloud memory notes silently drift whenever code is refactored.",
          "Locked to one vendor's chat history — cannot be reviewed in pull requests or run in CI.",
          "Ships internal architecture notes to third-party servers outside your air-gapped boundary.",
        ],
      },
      right: {
        badge: "REMGRAPH LOCAL PROJECT MEMORY",
        title: "Deterministic, Git-tracked & CI-verified memory",
        tone: "accent",
        points: [
          "Declared in plain .rem-graph/terms.json and .rem-graph/flows/*.json files right in Git.",
          "Every coding agent (Claude Code, Cursor, Codex, OpenCode, Zed) reads the exact same memory via MCP.",
          "rem-graph terms check and flows check exit non-zero in CI if declared symbols go missing or become ambiguous.",
          "100% on-device inside bundled SQLite/FTS5 — zero telemetry, zero cloud accounts, zero egress.",
        ],
      },
    },
    splits: [
      {
        eyebrow: "MEMORY LAYER 1 · TERMS GLOSSARY",
        title: "Commit your team's vocabulary once — lift explore hit rate 17% → 96%",
        description:
          "Product specs use business terms while source files hold terse identifiers. Putting one-line mappings in .rem-graph/terms.json teaches both human teammates and every MCP agent the exact symbols behind your team's words — supporting multilingual and diacritic-tolerant phrases with zero LLM calls.",
        bullets: [
          "Measured across 84 declared phrases: explore hit rate rises from 17.3% to 96.4%.",
          "Unambiguous term labels surface automatically when reading any symbol via rem-graph node or rem_graph_node.",
          "Checked deterministically with rem-graph terms check -p . so stale mappings never accumulate.",
        ],
        cta: { label: "Explore Terms Gate & Search →", href: "/search" },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "memory-terms-json",
              title: "docs/rem-graph-terms.json (terms.json)",
              code: TERMS_MEMORY_SAMPLE,
            },
            {
              id: "memory-flows-json",
              title: "docs/flows/plain-output.json",
              code: FLOWS_MEMORY_SAMPLE,
            },
          ],
          note: "Plain JSON files travel with branches, worktrees, and pull requests (configure [terms] file / [flows] dir in config.toml or pass --dir in CI).",
        },
      },
      {
        eyebrow: "MEMORY LAYER 2 · BUSINESS FLOWS",
        title: "Stop architecture drift before it merges",
        description:
          "Declare critical multi-step execution chains ([entry] → [logic] → [storage]) in .rem-graph/flows/*.json. RemGraph continuously checks every declared hop against the live tree-sitter call graph and flags shifted callers or broken links immediately.",
        bullets: [
          "Toggle between main (verified) and refactor (drifted) to see live edge verification on Click 8.1.7.",
          "Agents call rem_graph_flow to understand end-to-end responsibilities without reading dozens of files.",
          "Inspect visual flow strips interactively in RemGraph Viewer right from your local index.",
        ],
        cta: { label: "Explore Viewer Flow Strips →", href: "/viewer" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "business-flows",
          alt: "Interactive Business Flows verification comparing verified main call edge against a drifted refactor branch in CI",
          caption:
            "Interactive proof: switch between main (Verified) and refactor (Drift) to see live flow checking.",
        },
      },
      {
        eyebrow: "ZERO-EGRESS PRIVACY & CI GOVERNANCE",
        title: "100% on-device memory with deterministic CI gates",
        description:
          "Because project memory is validated locally against .rem-graph/rem-graph.db using tree-sitter and bundled SQLite, sensitive repositories stay completely air-gapped while CI enforces structural truth on every pull request.",
        bullets: [
          "REM_GRAPH_NO_DAEMON=1 runs cleanly as a one-shot step in GitHub Actions, GitLab CI, or air-gapped runners.",
          "Zero outbound network requests, zero API keys, and zero external SaaS storage required.",
          "Branch-aware through Layer-Lens: feature branches validate their own flow edits without polluting main.",
        ],
        cta: { label: "Read Privacy & Local-First Guarantee →", href: "/docs/privacy" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "memory-ci-gate",
              title: "deterministic CI memory verification",
              code: MEMORY_CI_SAMPLE,
            },
          ],
          note: "Combine terms check, flows check, and import-cycle check in one fast CI job.",
        },
      },
    ],
    cards: {
      eyebrow: "WHY TEAMS STANDARDIZE ON REPO MEMORY",
      title: "Shared memory across humans, agents, and branches",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "TERMS.JSON",
          title: "Multilingual & diacritic-tolerant",
          desc: "Write business phrases in English, Vietnamese, Chinese, or mixed team jargon — matched deterministically without LLMs.",
        },
        {
          tag: "FLOWS/*.JSON",
          title: "Executable architecture specs",
          desc: "Every declared flow step resolves to real indexed symbols and observed call evidence across refactors.",
        },
        {
          tag: "ZERO EGRESS",
          title: "Air-gapped by design",
          desc: "Nothing leaves the developer machine or CI runner. No cloud accounts, telemetry, or hidden vector uploads.",
        },
      ],
    },
    related: {
      eyebrow: "EXPLORE MORE USE CASES",
      title: "Connect Local Project Memory to GraphRAG and MCP Agents",
      allCta: "Browse all use cases →",
      allHref: "/use-cases",
      items: [
        {
          tag: "GRAPHRAG",
          title: "Deterministic Code GraphRAG",
          desc: "Combine Terms Gate, 32 MB offline embeddings, and 9 ms p50 call-graph traversal in one round-trip.",
          cta: "Explore GraphRAG →",
          href: "/graphrag",
        },
        {
          tag: "AGENTIC AI",
          title: "Agentic Code Navigation",
          desc: "Expose Terms, Flows, and callers to 15+ coding agents over local stdio/HTTP MCP.",
          cta: "Explore Agentic AI →",
          href: "/agentic-ai",
        },
        {
          tag: "LAYER-LENS",
          title: "Layer-Lens Multi-Worktree",
          desc: "Validate branch-specific memory and refactors across parallel git worktrees at 3.0 MiB per layer.",
          cta: "Explore Layer-Lens →",
          href: "/layer-lens",
        },
      ],
    },
    faq: {
      eyebrow: "PROJECT MEMORY FAQ",
      title: "Questions about Terms, Flows & local-first memory",
      items: [
        {
          question: "Should we commit terms.json and flows/*.json to Git?",
          answer:
            "Yes. Keep the generated .rem-graph/ index directory gitignored, commit your JSON files in the repo (for example docs/rem-graph-terms.json and docs/flows/*.json), and point config.toml ([terms] file / [flows] dir) or CI --dir at them so every developer and agent shares the exact same verified memory.",
        },
        {
          question: "Does Local Project Memory work across different coding agents?",
          answer:
            "Yes. Because Terms and Flows are stored in the repo and served by the local RemGraph binary, Claude Code, Cursor, Codex, OpenCode, Zed, and CLI users all receive identical verified context.",
        },
        {
          question:
            "What happens when someone renames a symbol referenced in terms.json or flows/*.json?",
          answer:
            "Running rem-graph terms check -p . and rem-graph flows check -p . immediately flags the missing symbol or shifted edge with a non-zero exit code so the PR author updates the mapping alongside the refactor.",
        },
      ],
    },
    cta: {
      eyebrow: "COMMIT MEMORY WITH CODE",
      title: "Stop re-explaining your codebase to every new agent session",
      subtitle:
        "Add .rem-graph/terms.json and .rem-graph/flows/*.json to your repository and verify them locally in seconds.",
      primaryCta: { label: "Install RemGraph →", href: "/download" },
      secondaryCta: { label: "Explore Viewer UI", href: "/viewer" },
    },
  },

  zh: {
    slug: "ai-memory",
    hero: {
      eyebrow: "本机项目记忆 · TERMS 与 FLOWS",
      title: "你的项目记忆，就在仓库里，每次提交自动核验。",
      subtitle:
        "将业务词表（.rem-graph/terms.json 将 explore 命中率从 17% 提至 96%）与核心业务调用链（.rem-graph/flows/*.json）直接提交进 Git——可在 PR 中评审、在 CI 中对齐实时代码，100% 本机零外传。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "阅读快速上手", href: "/docs/guide/quick-start" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "ai-memory-repo",
        alt: "本机项目记忆架构：Git 追踪的 terms.json 与 flows/*.json 注入 RemGraph MVCC SQLite/FTS5 索引，零外传服务 explore、CI 漂移门禁与 15+ MCP 编码助手",
        caption: "项目记忆以纯文本 JSON 随代码版本化，100% 本机运行——零云端记忆服务。",
      },
    },
    stats: [
      { value: "17% → 96%", label: "启用 .rem-graph/terms.json 后 explore 命中率" },
      { value: "实时 CI 门禁", label: "flows check 自动捕获漂移调用链" },
      { value: "0 字节外传", label: "100% 本机运行 · 零云端同步" },
      { value: "Git 原生", label: "随 PR 评审、随分支切换与演进" },
    ],
    comparison: {
      eyebrow: "为什么选择仓库原生记忆",
      title: "临时对话记忆 对比 RemGraph 本机项目记忆",
      description:
        "云端助手记忆保存的是未经核验的散文笔记，函数一改名就会过时。RemGraph 把每条记忆锚定到仓库中的真实符号与实时调用边。",
      theme: "dark",
      left: {
        badge: "临时对话 / 云端记忆",
        title: "困在个人会话里、无法核验的散文笔记",
        tone: "muted",
        points: [
          "每位开发者和每次新会话都要在提示词里反复解释项目业务术语。",
          "Markdown 文档和云端笔记一旦遇到重构就会静默漂移、误导助手。",
          "绑定在单一厂商的聊天记录中，无法走 PR 评审，也无法在 CI 中校验。",
          "把内部架构知识上传到第三方服务器，破坏离线与内网安全边界。",
        ],
      },
      right: {
        badge: "REMGRAPH 本机项目记忆",
        title: "确定性、Git 版本化、CI 持续校验",
        tone: "accent",
        points: [
          "直接保存在仓库的 .rem-graph/terms.json 与 .rem-graph/flows/*.json 中。",
          "Claude Code、Cursor、Codex、OpenCode、Zed 通过 MCP 共享同一份权威项目记忆。",
          "CI 中运行 rem-graph terms check 与 flows check，声明的符号缺失或产生歧义立即返回非零退出码。",
          "100% 运行在本机内置 SQLite/FTS5 中——零遥测、零云端账号、零数据流出。",
        ],
      },
    },
    splits: [
      {
        eyebrow: "记忆层 1 · TERMS 业务术语表",
        title: "提交一次团队词表，把 explore 命中率从 17% 提到 96%",
        description:
          "产品需求说的是业务短语，源码里是缩写或抽象符号名。只需在 .rem-graph/terms.json 写下一行映射，团队成员与所有 MCP 编码助手就能立刻命中准确符号——原生支持多语言和拼写容错，零 LLM 调用。",
        bullets: [
          "在 84 条已声明短语实测中，explore 命中率从 17.3% 跃升至 96.4%。",
          "使用 rem-graph node 或 rem_graph_node 查看符号时，会自动附带无歧义的业务术语标签。",
          "通过 rem-graph terms check -p . 进行确定性检查，彻底杜绝僵尸映射。",
        ],
        cta: { label: "查看 Terms Gate 与检索 →", href: "/search" },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "memory-terms-json-zh",
              title: "docs/rem-graph-terms.json (terms.json)",
              code: TERMS_MEMORY_SAMPLE,
            },
            {
              id: "memory-flows-json-zh",
              title: "docs/flows/plain-output.json",
              code: FLOWS_MEMORY_SAMPLE,
            },
          ],
          note: "纯 JSON 文件像源码一样随 Git 分支、工作树和 Pull Request 同步流转（在 config.toml 配置 [terms] file / [flows] dir 或在 CI 传入 --dir）。",
        },
      },
      {
        eyebrow: "记忆层 2 · BUSINESS FLOWS 业务流程",
        title: "在合并之前拦截架构漂移",
        description:
          "在 .rem-graph/flows/*.json 中声明关键多步执行链（[entry] → [logic] → [storage]）。RemGraph 会基于实时 tree-sitter 调用图持续核验每一步边关系，一旦重构改动了调用方或断链便立即告警。",
        bullets: [
          "切换上方 main（已校验）与重构分支（漂移），直观查看 Click 8.1.7 实测边核验。",
          "编码助手调用 rem_graph_flow 即可理解端到端职责，无需翻阅数十个文件。",
          "可在 RemGraph 查看器中直接以交互条带形式浏览每条业务流程。",
        ],
        cta: { label: "体验查看器流程视图 →", href: "/viewer" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "business-flows",
          alt: "交互式业务流程校验：对比 main 分支已验证边与重构分支漂移在 CI 中的告警",
          caption: "交互演示：切换 main（已校验）与重构分支（漂移），查看实时调用链门禁。",
        },
      },
      {
        eyebrow: "零外传隐私与 CI 治理",
        title: "100% 本机校验，直接接入 CI 确定性门禁",
        description:
          "因为项目记忆完全依赖本机 tree-sitter 与内置 SQLite 对齐 .rem-graph/rem-graph.db，敏感仓库无需联网即可在每条 PR 上强制守住架构与术语一致性。",
        bullets: [
          "设置 REM_GRAPH_NO_DAEMON=1 即可在 GitHub Actions、GitLab CI 或离线内网 Runner 单次执行。",
          "零外网请求、零 API Key、零外部 SaaS 存储依赖。",
          "结合 Layer-Lens 按分支隔离：特性分支可独立校验改动，绝不污染 main 分支。",
        ],
        cta: { label: "查看本机优先与隐私说明 →", href: "/docs/privacy" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            { id: "memory-ci-gate-zh", title: "CI 确定性项目记忆校验", code: MEMORY_CI_SAMPLE },
          ],
          note: "在单个极速 CI 任务中同时完成 terms check、flows check 与循环依赖检查。",
        },
      },
    ],
    cards: {
      eyebrow: "为什么工程团队沉淀仓库原生记忆",
      title: "人、编码助手与多分支共享同一份记忆",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "TERMS.JSON",
          title: "多语言与拼写容错",
          desc: "支持中文、英文、越南语及团队混合黑话，无需 LLM 即可确定性对齐到精确符号。",
        },
        {
          tag: "FLOWS/*.JSON",
          title: "可执行架构规约",
          desc: "每个声明的流程步骤都绑定到真实索引符号与可观测调用证据，重构不再静默偏离。",
        },
        {
          tag: "零外传",
          title: "天生适配离线环境",
          desc: "没有任何代码或记忆离开本机或 CI Runner，无云账号、无遥测、无隐藏上传。",
        },
      ],
    },
    related: {
      eyebrow: "探索更多场景",
      title: "将本机项目记忆与代码 GraphRAG 和 MCP 助手联动",
      allCta: "浏览全部应用场景 →",
      allHref: "/use-cases",
      items: [
        {
          tag: "GRAPHRAG",
          title: "确定性代码 GraphRAG",
          desc: "单次往返融合 Terms Gate、32 MB 离线词向量与 9 ms p50 调用图扩展。",
          cta: "查看 GraphRAG →",
          href: "/graphrag",
        },
        {
          tag: "AGENTIC AI",
          title: "MCP 智能体代码导航",
          desc: "通过本机 stdio/HTTP MCP 向 15+ 编码助手开放 Terms、Flows 与调用方查询。",
          cta: "查看 Agentic AI →",
          href: "/agentic-ai",
        },
        {
          tag: "LAYER-LENS",
          title: "Layer-Lens 多工作树隔离",
          desc: "以每层 3.0 MiB 的增量成本在并行 Git 工作树中独立校验分支记忆与重构。",
          cta: "查看 Layer-Lens →",
          href: "/layer-lens",
        },
      ],
    },
    faq: {
      eyebrow: "项目记忆常见问题",
      title: "关于 Terms、Flows 与本机记忆的常见疑问",
      items: [
        {
          question: "应该把 terms.json 与 flows/*.json 提交到 Git 吗？",
          answer:
            "是的。把生成的 .rem-graph/ 索引目录保持在 .gitignore 中，将 JSON 记忆文件提交在仓库目录（如 docs/rem-graph-terms.json 与 docs/flows/*.json），并通过 config.toml（[terms] file / [flows] dir）或 CI 的 --dir 指向它们即可全员共享。",
        },
        {
          question: "不同编码助手之间可以共享同一份项目记忆吗？",
          answer:
            "可以。因为 Terms 与 Flows 保存在仓库内并由本机 RemGraph 二进制统一提供服务，Claude Code、Cursor、Codex、OpenCode、Zed 以及终端 CLI 用户拿到的结果完全一致。",
        },
        {
          question: "重构重命名了 terms.json 或 flows/*.json 引用的符号会怎样？",
          answer:
            "运行 rem-graph terms check -p . 与 rem-graph flows check -p . 会立即返回非零退出码并精确定位失效符号或偏移边，促使 PR 作者同步更新映射。",
        },
      ],
    },
    cta: {
      eyebrow: "让记忆随代码同行",
      title: "不再在每次新对话里重复解释整个代码库",
      subtitle:
        "在仓库中加入 .rem-graph/terms.json 与 .rem-graph/flows/*.json，几秒内完成本机校验。",
      primaryCta: { label: "下载安装 RemGraph →", href: "/download" },
      secondaryCta: { label: "体验浏览器查看器", href: "/viewer" },
    },
  },

  vi: {
    slug: "ai-memory",
    hero: {
      eyebrow: "BỘ NHỚ DỰ ÁN CỤC BỘ · TERMS & FLOWS",
      title: "Bộ nhớ dự án của bạn. Nằm ngay trong repo. Kiểm chứng trên từng commit.",
      subtitle:
        "Lưu từ điển nghiệp vụ (.rem-graph/terms.json nâng tỉ lệ trúng explore từ 17% lên 96%) và chuỗi gọi kiến trúc (.rem-graph/flows/*.json) trực tiếp trong Git — review ngay trên PR, kiểm tra tự động trong CI và 100% zero-egress trên máy.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Đọc hướng dẫn Bắt đầu nhanh", href: "/docs/guide/quick-start" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "ai-memory-repo",
        alt: "Kiến trúc Bộ nhớ dự án cục bộ: tệp terms.json và flows/*.json trong Git cấp dữ liệu cho index MVCC SQLite/FTS5 phục vụ explore, cổng CI và 15+ MCP agent không gửi dữ liệu ra ngoài",
        caption:
          "Bộ nhớ dự án lưu bằng JSON thuần ngay trong Git và chạy 100% trên máy — không đám mây bộ nhớ bên ngoài.",
      },
    },
    stats: [
      { value: "17% → 96%", label: "Tỉ lệ trúng explore với .rem-graph/terms.json" },
      { value: "Cổng CI trực tiếp", label: "flows check bắt ngay chuỗi gọi bị trôi" },
      { value: "0 byte ra ngoài", label: "100% trên máy · không đồng bộ đám mây" },
      { value: "Chuẩn Git", label: "Quản lý phiên bản & review trong từng PR" },
    ],
    comparison: {
      eyebrow: "VÌ SAO CHỌN BỘ NHỚ TRONG REPO",
      title: "Bộ nhớ chat tạm thời so với Bộ nhớ dự án cục bộ của RemGraph",
      description:
        "Bộ nhớ agent trên đám mây chỉ lưu ghi chú văn bản không được kiểm chứng và hỏng ngay khi ai đó đổi tên hàm. RemGraph neo mọi mẩu bộ nhớ vào symbol thật và cạnh gọi thực tế ngay trong kho mã.",
      theme: "dark",
      left: {
        badge: "BỘ NHỚ CHAT / ĐÁM MÂY",
        title: "Ghi chú không kiểm chứng bị nhốt trong phiên riêng",
        tone: "muted",
        points: [
          "Mỗi lập trình viên và mỗi phiên agent mới lại phải giải thích lại thuật ngữ dự án.",
          "Tài liệu Markdown và ghi chú đám mây âm thầm lệch chuẩn sau mỗi đợt refactor.",
          "Khóa chặt vào lịch sử chat của một nhà cung cấp — không thể review trong PR hay chạy CI.",
          "Gửi ghi chú kiến trúc nội bộ lên máy chủ bên thứ ba ngoài ranh giới bảo mật.",
        ],
      },
      right: {
        badge: "BỘ NHỚ DỰ ÁN CỤC BỘ REMGRAPH",
        title: "Xác định, lưu trong Git & kiểm chứng tự động trên CI",
        tone: "accent",
        points: [
          "Khai báo bằng tệp thuần .rem-graph/terms.json và .rem-graph/flows/*.json ngay trong Git.",
          "Mọi coding agent (Claude Code, Cursor, Codex, OpenCode, Zed) đọc chung một bộ nhớ qua MCP.",
          "rem-graph terms check và flows check trả mã lỗi khác 0 trong CI nếu symbol khai báo bị thiếu hoặc mơ hồ.",
          "100% trên máy trong SQLite/FTS5 nhúng — không telemetry, không tài khoản đám mây, zero-egress.",
        ],
      },
    },
    splits: [
      {
        eyebrow: "LỚP BỘ NHỚ 1 · TỪ ĐIỂN TERMS",
        title: "Commit từ vựng đội ngũ một lần — nâng tỉ lệ trúng explore 17% → 96%",
        description:
          "Ticket sản phẩm dùng ngôn ngữ nghiệp vụ trong khi mã nguồn chứa tên symbol viết tắt. Chỉ cần khai báo ánh xạ một dòng trong .rem-graph/terms.json để cả đồng đội lẫn mọi MCP agent chạm thẳng vào đúng symbol — hỗ trợ đa ngôn ngữ, chịu sai dấu, 0 lần gọi LLM.",
        bullets: [
          "Đo thực tế trên 84 cụm từ khai báo: tỉ lệ trúng explore tăng từ 17.3% lên 96.4%.",
          "Nhãn thuật ngữ rõ ràng tự động hiển thị khi đọc symbol bằng rem-graph node hoặc rem_graph_node.",
          "Kiểm chứng xác định bằng rem-graph terms check -p . để ánh xạ cũ không bao giờ tích tụ.",
        ],
        cta: { label: "Khám phá Terms Gate & Tìm kiếm →", href: "/search" },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "memory-terms-json-vi",
              title: "docs/rem-graph-terms.json (terms.json)",
              code: TERMS_MEMORY_SAMPLE,
            },
            {
              id: "memory-flows-json-vi",
              title: "docs/flows/plain-output.json",
              code: FLOWS_MEMORY_SAMPLE,
            },
          ],
          note: "Các tệp JSON thuần đi theo nhánh, worktree và pull request hệt như mã nguồn (cấu hình [terms] file / [flows] dir trong config.toml hoặc truyền --dir trong CI).",
        },
      },
      {
        eyebrow: "LỚP BỘ NHỚ 2 · BUSINESS FLOWS",
        title: "Chặn trôi kiến trúc trước khi kịp merge",
        description:
          "Khai báo các chuỗi thực thi trọng yếu nhiều bước ([entry] → [logic] → [storage]) trong .rem-graph/flows/*.json. RemGraph liên tục đối chiếu từng bước với đồ thị gọi tree-sitter thực tế và báo ngay khi caller đổi hoặc liên kết gãy.",
        bullets: [
          "Chuyển qua lại giữa main (Hợp lệ) và refactor (Lệch) để xem kiểm chứng cạnh trực tiếp trên Click 8.1.7.",
          "Agent gọi rem_graph_flow để nắm rõ trách nhiệm đầu-cuối mà không phải mở hàng chục tệp.",
          "Xem trực quan dải luồng nghiệp vụ trong RemGraph Viewer từ chính index cục bộ.",
        ],
        cta: { label: "Khám phá dải Flow trong Viewer →", href: "/viewer" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "business-flows",
          alt: "Kiểm chứng Business Flows tương tác so sánh cạnh hợp lệ trên main với nhánh refactor bị trôi trong CI",
          caption:
            "Minh họa tương tác: chuyển đổi giữa main (Hợp lệ) và refactor (Lệch) để xem cổng kiểm tra luồng.",
        },
      },
      {
        eyebrow: "RIÊNG TƯ ZERO-EGRESS & QUẢN TRỊ CI",
        title: "100% trên máy với cổng kiểm tra CI xác định",
        description:
          "Vì bộ nhớ dự án được xác thực cục bộ trên .rem-graph/rem-graph.db bằng tree-sitter và SQLite nhúng, kho mã nhạy cảm hoàn toàn chạy được trong môi trường air-gapped mà CI vẫn siết chặt kỷ luật kiến trúc trên mọi PR.",
        bullets: [
          "REM_GRAPH_NO_DAEMON=1 chạy gọn một lần trong GitHub Actions, GitLab CI hoặc runner nội bộ không internet.",
          "Không gọi mạng ra ngoài, không cần API key và không lưu trữ trên SaaS bên ngoài.",
          "Tách bạch theo nhánh nhờ Layer-Lens: nhánh tính năng kiểm tra thay đổi luồng riêng mà không ảnh hưởng main.",
        ],
        cta: { label: "Đọc cam kết Quyền riêng tư cục bộ →", href: "/docs/privacy" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "memory-ci-gate-vi",
              title: "kiểm chứng bộ nhớ dự án trong CI",
              code: MEMORY_CI_SAMPLE,
            },
          ],
          note: "Gộp terms check, flows check và kiểm tra vòng lặp import trong một bước CI siêu nhanh.",
        },
      },
    ],
    cards: {
      eyebrow: "VÌ SAO ĐỘI NGŨ CHUẨN HÓA BỘ NHỚ TRONG REPO",
      title: "Một bộ nhớ dùng chung cho người, agent và mọi nhánh",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "TERMS.JSON",
          title: "Đa ngôn ngữ & chịu sai dấu",
          desc: "Viết cụm từ nghiệp vụ bằng tiếng Việt, tiếng Anh, tiếng Trung hoặc thuật ngữ nội bộ — khớp xác định không cần LLM.",
        },
        {
          tag: "FLOWS/*.JSON",
          title: "Đặc tả kiến trúc kiểm chứng được",
          desc: "Mọi bước luồng khai báo đều trỏ tới symbol thật trong index và bằng chứng gọi hàm quan sát qua mỗi lần refactor.",
        },
        {
          tag: "ZERO EGRESS",
          title: "Riêng tư tuyệt đối từ thiết kế",
          desc: "Không một byte nào rời khỏi máy lập trình viên hay CI runner. Không tài khoản đám mây, không telemetry.",
        },
      ],
    },
    related: {
      eyebrow: "KHÁM PHÁ THÊM TÌNH HUỐNG",
      title: "Kết nối Bộ nhớ dự án với Code GraphRAG và MCP Agents",
      allCta: "Xem tất cả trường hợp sử dụng →",
      allHref: "/use-cases",
      items: [
        {
          tag: "GRAPHRAG",
          title: "Code GraphRAG xác định",
          desc: "Kết hợp Terms Gate, embedding ngoại tuyến 32 MB và duyệt đồ thị gọi 9 ms p50 trong 1 round-trip.",
          cta: "Khám phá GraphRAG →",
          href: "/graphrag",
        },
        {
          tag: "AGENTIC AI",
          title: "Điều hướng mã cho Agents qua MCP",
          desc: "Cung cấp Terms, Flows và callers cho 15+ coding agent qua MCP stdio/HTTP cục bộ.",
          cta: "Khám phá Agentic AI →",
          href: "/agentic-ai",
        },
        {
          tag: "LAYER-LENS",
          title: "Layer-Lens đa Worktree",
          desc: "Kiểm chứng bộ nhớ và refactor tách biệt trên nhiều git worktree song song chỉ 3.0 MiB mỗi lớp.",
          cta: "Khám phá Layer-Lens →",
          href: "/layer-lens",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP VỀ BỘ NHỚ DỰ ÁN",
      title: "Giải đáp về Terms, Flows và bộ nhớ cục bộ",
      items: [
        {
          question: "Có nên commit terms.json và flows/*.json lên Git không?",
          answer:
            "Có. Giữ thư mục chỉ mục .rem-graph/ trong .gitignore, commit các tệp JSON vào kho mã (ví dụ docs/rem-graph-terms.json và docs/flows/*.json) rồi trỏ config.toml ([terms] file / [flows] dir) hoặc cờ --dir trong CI tới đó để cả đội và agent dùng chung.",
        },
        {
          question: "Bộ nhớ dự án cục bộ có dùng chung giữa các coding agent khác nhau không?",
          answer:
            "Có. Vì Terms và Flows nằm trong kho mã và được phục vụ bởi cùng binary RemGraph cục bộ, Claude Code, Cursor, Codex, OpenCode, Zed và người dùng CLI đều nhận cùng một ngữ cảnh đã xác thực.",
        },
        {
          question:
            "Chuyện gì xảy ra khi có người đổi tên symbol đang được tham chiếu trong terms.json hoặc flows/*.json?",
          answer:
            "Lệnh rem-graph terms check -p . và rem-graph flows check -p . lập tức báo lỗi mã thoát khác 0, chỉ rõ symbol bị thiếu hoặc cạnh bị lệch để tác giả PR cập nhật ngay cùng bản refactor.",
        },
      ],
    },
    cta: {
      eyebrow: "LƯU BỘ NHỚ CÙNG MÃ NGUỒN",
      title: "Ngừng giải thích lại codebase cho từng phiên agent mới",
      subtitle:
        "Thêm .rem-graph/terms.json và .rem-graph/flows/*.json vào kho mã và kiểm chứng cục bộ trong vài giây.",
      primaryCta: { label: "Cài đặt RemGraph →", href: "/download" },
      secondaryCta: { label: "Khám phá Viewer UI", href: "/viewer" },
    },
  },
};
