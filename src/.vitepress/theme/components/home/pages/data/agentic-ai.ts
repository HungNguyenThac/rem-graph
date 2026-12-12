import type { LocalizedUseCasePage } from "../usecase-types";

const AGENT_AUTO_SETUP = `# Auto-register RemGraph MCP across installed coding agents & install the agent skill
rem-graph install --yes --init
rem-graph skill install

# Or start streamable-HTTP MCP for remote SSH / HTTP-native editors
rem-graph serve --http --detach   # listens on 127.0.0.1:8111`;

const AGENT_MCP_JSON = `{
  "mcpServers": {
    "rem-graph": {
      "command": "rem-graph",
      "args": ["serve", "--mcp"]
    }
  }
}`;

const WORKTREE_MULTI_AGENT = `# Create isolated parallel git worktrees sharing ONE main SQLite index (3.0 MiB delta each)
git worktree add ../wt-agent-a -b ticket/auth-refactor
git worktree add ../wt-agent-b -b ticket/billing-fix

# Each agent queries its own branch view with zero cross-branch leakage
rem-graph init ../wt-agent-a --parent .
rem-graph init ../wt-agent-b --parent .`;

export const AGENTIC_AI_DATA: LocalizedUseCasePage = {
  en: {
    slug: "agentic-ai",
    hero: {
      eyebrow: "AGENTIC CODE NAVIGATION VIA MCP",
      title: "Coding agents that navigate graphs. Not blind grep loops.",
      subtitle:
        "Equip 15+ coding agents with deterministic MCP tools (rem_graph_explore, rem_graph_node, rem_graph_flow, rem_graph_callers) backed by one shared local daemon and Layer-Lens parallel git worktrees.",
      primaryCta: { label: "Install & Register MCP", href: "/download" },
      secondaryCta: { label: "Read Agents Integration Guide", href: "/docs/guide/agents" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "agentic-mcp-worktrees",
        alt: "15+ coding agents connecting over MCP to rem_graph_explore, rem_graph_node, rem_graph_flow, and rem_graph_callers backed by Layer-Lens parallel git worktrees",
        caption:
          "One local MCP server powers 15+ coding agents across isolated parallel worktrees at 9 ms p50.",
      },
    },
    stats: [
      { value: "15+ Agents", label: "Auto-configured via rem-graph install --yes" },
      { value: "9 ms p50", label: "MCP callers, node & impact latency" },
      { value: "3.0 MiB", label: "Layer-Lens delta per parallel agent worktree" },
      { value: "Read-only", label: "MCP read-only hints · zero confirm prompts" },
    ],
    comparison: {
      eyebrow: "WHY AGENTIC MCP NAVIGATION",
      title: "Blind file-search loops vs. deterministic MCP graph tools",
      description:
        "Autonomous coding agents fail when they guess file names, miss indirect callers, or step on each other's branch indexes. RemGraph gives every agent exact structural tools and isolated branch lenses.",
      theme: "dark",
      left: {
        badge: "BLIND AGENT GREPPING",
        title: "High token burn & cross-branch collisions",
        tone: "muted",
        points: [
          "Agents spend half their context window running grep, ls, and reading full files to find one caller.",
          "Renames break unvisited call sites because text search misses aliased or cross-file references.",
          "Parallel agents on git worktrees either duplicate gigabyte indexes or overwrite a shared cache.",
          "Every editor requires custom glue scripts and fragile prompt hacks to understand project layout.",
        ],
      },
      right: {
        badge: "REMGRAPH MCP + LAYER-LENS",
        title: "Deterministic graph tools for multi-agent workflows",
        tone: "accent",
        points: [
          "Four core MCP tools (explore, node, flow, callers) return exact symbol source and call trails in 1 trip.",
          "Read-only MCP tool hints let agents inspect call graphs seamlessly without approval fatigue.",
          "Layer-Lens shares one main SQLite index across parallel worktrees at just 3.0 MiB per branch (980× smaller).",
          "One shared local daemon (70–525 MiB RAM) serves Claude Code, Cursor, Codex, OpenCode & Zed together.",
        ],
      },
    },
    splits: [
      {
        eyebrow: "DETERMINISTIC MCP TOOL SURFACE",
        title: "Purpose-built tools for how coding agents plan and edit",
        description:
          "RemGraph advertises a focused, read-only MCP tool set over stdio (rem-graph serve --mcp) and streamable HTTP (rem-graph serve --http). Every tool mirrors the exact CLI command so humans and agents share identical structural evidence.",
        bullets: [
          "rem_graph_explore — plain-language GraphRAG context via Terms Gate + hybrid recall + call graph.",
          "rem_graph_node — inspect verbatim source, signature, term labels, and direct edges for a symbol or file.",
          "rem_graph_flow & rem_graph_callers — verify declared business flows and trace exact callers before refactoring.",
          "Custom tool surface via REM_GRAPH_MCP_TOOLS (including impact, callees, check, status, files, export).",
        ],
        cta: { label: "Read Full MCP Reference →", href: "/docs/reference/mcp" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Agent Goal", "MCP Tool", "CLI Equivalent"],
          rows: [
            [
              { text: "Understand a feature area", strong: true },
              { code: "rem_graph_explore" },
              { code: "rem-graph explore" },
            ],
            [
              { text: "Read symbol / file & edges", strong: true },
              { code: "rem_graph_node" },
              { code: "rem-graph node" },
            ],
            [
              { text: "Verify end-to-end flow", strong: true },
              { code: "rem_graph_flow" },
              { code: "rem-graph flows show" },
            ],
            [
              { text: "Trace callers before edits", strong: true },
              { code: "rem_graph_callers" },
              { code: "rem-graph callers" },
            ],
            [
              { text: "Blast radius / semantic", strong: true },
              { code: "rem_graph_impact / semantic" },
              { code: "rem-graph impact / semantic" },
            ],
          ],
          note: "Negotiates MCP protocol revisions 2024-11-05 through 2026-07-28 (built on rmcp 3.12).",
        },
      },
      {
        eyebrow: "MULTI-AGENT PARALLEL WORKTREES",
        title: "Run parallel coding agents without duplicating gigabyte indexes",
        description:
          "Modern agentic workflows spawn multiple git worktrees to tackle tickets concurrently. Layer-Lens shares a single SQLite/FTS5 store on main and stacks a 3.0 MiB branch-isolated MVCC delta per worktree — zero cross-branch leakage.",
        bullets: [
          "8.1 s incremental child-layer init vs full re-indexing; 980× smaller than duplicating the base index.",
          "Switch between Worktree A (main) and Worktree B (feature) to inspect completely isolated callers for strip_ansi.",
          "Supports nested chains (main → buffer → ticket) via rem-graph init --parent.",
        ],
        cta: { label: "Deep Dive into Layer-Lens →", href: "/layer-lens" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "layer-lens-isolation",
          alt: "Interactive Layer-Lens multi-worktree isolation comparing Worktree A on main against Worktree B on feature branch with zero cross-branch leakage",
          caption:
            "Interactive proof: toggle Worktree A vs. Worktree B — each agent sees only its branch's callers.",
        },
      },
      {
        eyebrow: "ONE-COMMAND AGENT SETUP",
        title: "Auto-register 15+ coding agents & install the RemGraph skill",
        description:
          "Run rem-graph install --yes to detect installed editors and write non-destructive MCP entries automatically. Add rem-graph skill install so agents know exactly when to call explore, node, flow, and callers.",
        bullets: [
          "Supported agents: Claude Code, Cursor, Codex CLI, opencode, Hermes Agent, Gemini CLI, Antigravity IDE, Kiro, Trae, Qoder, Zed, Zuno, VS Code, GitHub Copilot CLI & JetBrains IDEs.",
          "Auto-resolves the active workspace via cwd find-up, single indexed child, or MCP roots — never guesses between multiple repos.",
          "Pairs with one shared local daemon (70–525 MiB RAM) that auto-exits when idle.",
        ],
        pills: [
          "Claude Code",
          "Cursor",
          "Codex CLI",
          "OpenCode",
          "Zed",
          "GitHub Copilot",
          "Antigravity IDE",
          "Gemini CLI",
        ],
        cta: { label: "Explore CLI & MCP Tools →", href: "/tools" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            { id: "agentic-setup", title: "auto-wire agents & skill", code: AGENT_AUTO_SETUP },
            { id: "agentic-mcp-json", title: "manual MCP stdio config", code: AGENT_MCP_JSON },
            {
              id: "agentic-worktrees",
              title: "parallel multi-agent worktrees",
              code: WORKTREE_MULTI_AGENT,
            },
          ],
        },
      },
    ],
    cards: {
      eyebrow: "BUILT FOR AUTONOMOUS ENGINEERING",
      title: "Why agentic teams run RemGraph locally",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "ZERO FRICTION",
          title: "Read-only MCP tool hints",
          desc: "Every MCP tool declares read-only annotations so agents query graphs autonomously without constant permission popups.",
        },
        {
          tag: "SHARED DAEMON",
          title: "70–525 MiB across all editors",
          desc: "Claude Code, Cursor, and terminal CLI share a single debounced watcher process per repo — no duplicated CPU or RAM.",
        },
        {
          tag: "AGENT SKILL",
          title: "Built-in tool guidance",
          desc: "rem-graph skill install teaches agents when to run explore, flow, node, and callers before editing shared code.",
        },
      ],
    },
    related: {
      eyebrow: "EXPLORE MORE USE CASES",
      title: "Strengthen your agent stack with GraphRAG and Repo Memory",
      allCta: "Browse all use cases →",
      allHref: "/use-cases",
      items: [
        {
          tag: "GRAPHRAG",
          title: "Deterministic Code GraphRAG",
          desc: "Replace blind grep loops with Terms Gate + 32 MB offline embeddings + 9 ms p50 graph traversal.",
          cta: "Explore GraphRAG →",
          href: "/graphrag",
        },
        {
          tag: "AI MEMORY",
          title: "Local Project Memory",
          desc: "Commit Terms and Business Flows into Git so every agent session starts with verified domain knowledge.",
          cta: "Explore AI Memory →",
          href: "/ai-memory",
        },
        {
          tag: "LAYER-LENS",
          title: "Layer-Lens Multi-Worktree",
          desc: "Inspect how MVCC layered SQLite storage isolates concurrent agent branches at 3.0 MiB each.",
          cta: "Explore Layer-Lens →",
          href: "/layer-lens",
        },
      ],
    },
    faq: {
      eyebrow: "AGENTIC MCP FAQ",
      title: "Questions about MCP agents & parallel worktrees",
      items: [
        {
          question: "Which coding agents are supported out of the box?",
          answer:
            "RemGraph auto-configures 15+ agents and editors: Claude Code, Cursor, Codex CLI, opencode, Hermes Agent, Gemini CLI, Antigravity IDE, Kiro, Trae, Qoder, Zed, Zuno, VS Code (GitHub Copilot), GitHub Copilot CLI, and JetBrains IDEs (GitHub Copilot). Any standard MCP client can also run rem-graph serve --mcp.",
        },
        {
          question: "Can multiple agents run on different git worktrees at the same time?",
          answer:
            "Yes. Initialize each worktree with rem-graph init <worktree> --parent <main-repo>. Layer-Lens stores only the 3.0 MiB branch delta in the shared MVCC SQLite database and isolates every agent's callers, impact, and flow queries cleanly.",
        },
        {
          question: "How does RemGraph work over remote SSH or headless workspaces?",
          answer:
            "Use streamable-HTTP transport with rem-graph serve --http --detach (default 127.0.0.1:8111), or run stdio MCP directly inside the remote host where the repository lives.",
        },
      ],
    },
    cta: {
      eyebrow: "READY FOR 15+ AGENTS",
      title: "Give every coding agent deterministic graph navigation",
      subtitle:
        "Install RemGraph, run rem-graph install --yes, and stop burning context windows on blind grep loops.",
      primaryCta: { label: "Install RemGraph →", href: "/download" },
      secondaryCta: { label: "Read Agents Guide", href: "/docs/guide/agents" },
    },
  },

  zh: {
    slug: "agentic-ai",
    hero: {
      eyebrow: "基于 MCP 的智能体代码导航",
      title: "让编码助手沿图谱规划，不再盲目 grep 循环。",
      subtitle:
        "通过标准 MCP 协议为 15+ 编码助手提供确定性代码导航工具（rem_graph_explore、rem_graph_node、rem_graph_flow、rem_graph_callers），底层由共享本机守护进程与 Layer-Lens 并行工作树驱动。",
      primaryCta: { label: "安装并接入 MCP", href: "/download" },
      secondaryCta: { label: "阅读编码助手指南", href: "/docs/guide/agents" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "agentic-mcp-worktrees",
        alt: "15+ 编码助手通过 MCP 调用 rem_graph_explore、rem_graph_node、rem_graph_flow 与 rem_graph_callers，并由 Layer-Lens 并行工作树隔离分支",
        caption: "单个本机 MCP 服务以 9 ms p50 驱动 15+ 编码助手在多工作树上并行导航。",
      },
    },
    stats: [
      { value: "15+ 助手", label: "rem-graph install --yes 一键自动配置" },
      { value: "9 ms p50", label: "MCP callers、node 与 impact 响应延迟" },
      { value: "3.0 MiB", label: "每个并行 Agent 工作树的 Layer-Lens 增量" },
      { value: "只读提示", label: "标准 MCP read-only 标记，免频繁确认" },
    ],
    comparison: {
      eyebrow: "为什么需要智能体 MCP 导航",
      title: "盲目文件搜索循环 对比 确定性 MCP 图谱工具",
      description:
        "当自主编码助手靠猜文件名、漏掉间接调用方或在并行分支间互相污染索引时，修改就会失控。RemGraph 为每个助手提供精准结构工具与独立分支视图。",
      theme: "dark",
      left: {
        badge: "盲目 GREP 循环",
        title: "高 token 消耗与多分支索引冲突",
        tone: "muted",
        points: [
          "助手把一半上下文窗口花在反复 grep、ls 和整文件读取上，只为找到一处调用方。",
          "文本搜索极易漏掉跨文件引用或别名调用，导致重构遗留编译或运行错误。",
          "并行 Agent 使用多个 git worktree 时，要么复制 GB 级索引，要么互相覆盖缓存。",
          "不同编辑器各自拼凑提示词与脚本，团队难以统一代码库导航质量。",
        ],
      },
      right: {
        badge: "REMGRAPH MCP + LAYER-LENS",
        title: "面向多 Agent 工作流的确定性图谱工具",
        tone: "accent",
        points: [
          "四大核心工具（explore、node、flow、callers）单次往返返回原文源码与完整调用轨迹。",
          "全套 MCP 工具声明只读提示（read-only），编码助手可自动查询无需反复弹窗确认。",
          "Layer-Lens 让并行工作树共享主干 SQLite 索引，每条分支仅增 3.0 MiB（缩减 980×）。",
          "单个共享本机守护进程（70–525 MiB RAM）同时服务 Claude Code、Cursor、Codex、OpenCode 与 Zed。",
        ],
      },
    },
    splits: [
      {
        eyebrow: "确定性 MCP 工具面",
        title: "贴合编码助手规划与修改节奏的专用工具",
        description:
          "RemGraph 通过 stdio（rem-graph serve --mcp）与流式 HTTP（rem-graph serve --http）暴露精炼的只读 MCP 工具集。每个工具都与终端 CLI 行为等价，确保人与助手共享同一份结构证据。",
        bullets: [
          "rem_graph_explore — 结合 Terms Gate、混合召回与调用图扩展的一次性 GraphRAG 上下文。",
          "rem_graph_node — 读取符号或文件的最新磁盘原文、签名、业务术语标签与直接关联边。",
          "rem_graph_flow 与 rem_graph_callers — 核验声明的业务链路并在重构前精确追踪全部调用方。",
          "支持通过 REM_GRAPH_MCP_TOOLS 自定义工具列表（涵盖 impact、callees、check、status、files、export）。",
        ],
        cta: { label: "阅读完整 MCP 参考 (English) →", href: "/docs/reference/mcp" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["助手任务", "MCP 工具", "等价 CLI 命令"],
          rows: [
            [
              { text: "理解某一功能模块", strong: true },
              { code: "rem_graph_explore" },
              { code: "rem-graph explore" },
            ],
            [
              { text: "查看符号/文件与边", strong: true },
              { code: "rem_graph_node" },
              { code: "rem-graph node" },
            ],
            [
              { text: "核验端到端业务流程", strong: true },
              { code: "rem_graph_flow" },
              { code: "rem-graph flows show" },
            ],
            [
              { text: "修改前追踪调用方", strong: true },
              { code: "rem_graph_callers" },
              { code: "rem-graph callers" },
            ],
            [
              { text: "影响面 / 语义定位", strong: true },
              { code: "rem_graph_impact / semantic" },
              { code: "rem-graph impact / semantic" },
            ],
          ],
          note: "基于 rmcp 3.12 自动协商 2024-11-05 至 2026-07-28 各版 MCP 协议。",
        },
      },
      {
        eyebrow: "多智能体并行工作树",
        title: "并行运行多个编码助手，无需复制 GB 级索引",
        description:
          "现代多 Agent 开发会为不同任务同时拉起多个 git worktree。Layer-Lens 在 main 分支共享一份 SQLite/FTS5 基础库，并为每个工作树叠加 3.0 MiB 的分支隔离 MVCC 增量层——零跨分支污染。",
        bullets: [
          "子工作树初始化仅需 8.1 s，体积比复制整份索引小 980 倍。",
          "切换上方工作树 A（main）与工作树 B（特性分支），查看 strip_ansi 完全隔离的调用方结果。",
          "通过 rem-graph init --parent 支持多层嵌套链路（main → buffer → ticket）。",
        ],
        cta: { label: "深入了解 Layer-Lens →", href: "/layer-lens" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "layer-lens-isolation",
          alt: "交互式 Layer-Lens 多工作树隔离演示：对比 main 工作树 A 与特性分支工作树 B 的调用方结果",
          caption: "交互实证：切换工作树 A 与工作树 B，每个编码助手只看到所属分支的真实调用方。",
        },
      },
      {
        eyebrow: "一条命令完成接入",
        title: "自动注册 15+ 编码助手并安装 RemGraph Skill",
        description:
          "运行 rem-graph install --yes 自动识别本机已安装的编辑器与助手并无损写入 MCP 配置；配合 rem-graph skill install 引导助手在恰当时机调用 explore、node、flow 与 callers。",
        bullets: [
          "支持 Claude Code、Cursor、Codex CLI、opencode、Hermes Agent、Gemini CLI、Antigravity IDE、Kiro、Trae、Qoder、Zed、Zuno、VS Code、GitHub Copilot CLI 与 JetBrains IDEs。",
          "自动按当前目录向上查找、唯一子项目或 MCP roots 解析工作区，绝不在多仓库间盲猜。",
          "多个客户端共用一个本机守护进程（70–525 MiB 内存），空闲时自动退出。",
        ],
        pills: [
          "Claude Code",
          "Cursor",
          "Codex CLI",
          "OpenCode",
          "Zed",
          "GitHub Copilot",
          "Antigravity IDE",
          "Gemini CLI",
        ],
        cta: { label: "查看 CLI 与 MCP 工具 →", href: "/tools" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            { id: "agentic-setup-zh", title: "自动接入助手与 Skill", code: AGENT_AUTO_SETUP },
            { id: "agentic-mcp-json-zh", title: "手动 MCP stdio 配置", code: AGENT_MCP_JSON },
            {
              id: "agentic-worktrees-zh",
              title: "并行多 Agent 工作树",
              code: WORKTREE_MULTI_AGENT,
            },
          ],
        },
      },
    ],
    cards: {
      eyebrow: "为自主工程协作打造",
      title: "为什么多 Agent 团队在本地运行 RemGraph",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "零打扰",
          title: "MCP 只读注解",
          desc: "全部工具声明只读属性，遵循 MCP 规范的助手可无缝调用图谱工具而无需频繁请求确认。",
        },
        {
          tag: "共享守护进程",
          title: "全编辑器共享 70–525 MiB",
          desc: "Claude Code、Cursor 与终端 CLI 共享同一个防抖文件监听进程，避免重复占用内存与 CPU。",
        },
        {
          tag: "内置 SKILL",
          title: "标准化助手调用指南",
          desc: "rem-graph skill install 为助手写入精炼指令，在修改共享符号前自动先查 callers 与 flow。",
        },
      ],
    },
    related: {
      eyebrow: "探索更多场景",
      title: "结合代码 GraphRAG 与仓库记忆完善智能体栈",
      allCta: "浏览全部应用场景 →",
      allHref: "/use-cases",
      items: [
        {
          tag: "GRAPHRAG",
          title: "确定性代码 GraphRAG",
          desc: "以 Terms Gate + 32 MB 离线词向量 + 9 ms p50 图遍历取代盲目 grep 循环。",
          cta: "查看 GraphRAG →",
          href: "/graphrag",
        },
        {
          tag: "AI 记忆",
          title: "本机项目记忆",
          desc: "将 Terms 与 Business Flows 提交至 Git，让每次新会话开箱即拥有可验证领域知识。",
          cta: "查看 AI Memory →",
          href: "/ai-memory",
        },
        {
          tag: "LAYER-LENS",
          title: "Layer-Lens 多工作树隔离",
          desc: "深入了解 MVCC 分层 SQLite 存储如何以 3.0 MiB 隔离并行助手分支。",
          cta: "查看 Layer-Lens →",
          href: "/layer-lens",
        },
      ],
    },
    faq: {
      eyebrow: "智能体 MCP 常见问题",
      title: "关于 MCP 编码助手与并行工作树的常见疑问",
      items: [
        {
          question: "开箱即支持哪些编码助手与编辑器？",
          answer:
            "RemGraph 自动配置 15+ 助手与编辑器：Claude Code、Cursor、Codex CLI、opencode、Hermes Agent、Gemini CLI、Antigravity IDE、Kiro、Trae、Qoder、Zed、Zuno、VS Code（GitHub Copilot）、GitHub Copilot CLI 与 JetBrains IDEs。任何标准 MCP 客户端也可直接启动 rem-graph serve --mcp。",
        },
        {
          question: "可以让多个助手同时在不同的 git worktree 上工作吗？",
          answer:
            "可以。对每个工作树运行 rem-graph init <worktree> --parent <main-repo>，Layer-Lens 会在共享 MVCC SQLite 库中仅写入 3.0 MiB 增量层，彻底隔离各助手的 callers、impact 与 flows 查询。",
        },
        {
          question: "远程 SSH 或无头服务器环境如何使用 RemGraph MCP？",
          answer:
            "可使用流式 HTTP 传输（rem-graph serve --http --detach，默认监听 127.0.0.1:8111），或直接在代码所在的远程主机上运行 stdio MCP 服务。",
        },
      ],
    },
    cta: {
      eyebrow: "即刻接入 15+ 编码助手",
      title: "为每位编码助手配上确定性代码图谱导航",
      subtitle: "安装 RemGraph 并执行 rem-graph install --yes，告别在盲目 grep 中白白耗尽上下文。",
      primaryCta: { label: "下载安装 RemGraph →", href: "/download" },
      secondaryCta: { label: "阅读助手接入指南", href: "/docs/guide/agents" },
    },
  },

  vi: {
    slug: "agentic-ai",
    hero: {
      eyebrow: "ĐIỀU HƯỚNG MÃ CHO AGENTS QUA MCP",
      title: "Coding agents đi theo đồ thị. Không còn vòng lặp grep mù.",
      subtitle:
        "Trang bị cho 15+ coding agent bộ công cụ MCP xác định (rem_graph_explore, rem_graph_node, rem_graph_flow, rem_graph_callers) vận hành trên một daemon cục bộ dùng chung và git worktree song song Layer-Lens.",
      primaryCta: { label: "Cài đặt & đăng ký MCP", href: "/download" },
      secondaryCta: { label: "Đọc hướng dẫn tích hợp Agents", href: "/docs/guide/agents" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "agentic-mcp-worktrees",
        alt: "15+ coding agent kết nối qua MCP tới rem_graph_explore, rem_graph_node, rem_graph_flow và rem_graph_callers trên nền git worktree song song Layer-Lens",
        caption:
          "Một máy chủ MCP cục bộ phục vụ 15+ coding agent trên các worktree tách biệt ở độ trễ 9 ms p50.",
      },
    },
    stats: [
      { value: "15+ Agents", label: "Tự cấu hình bằng rem-graph install --yes" },
      { value: "9 ms p50", label: "Độ trễ MCP callers, node & impact" },
      { value: "3.0 MiB", label: "Lớp delta Layer-Lens cho mỗi worktree song song" },
      { value: "Chỉ đọc", label: "Đánh dấu MCP read-only · không làm phiền xác nhận" },
    ],
    comparison: {
      eyebrow: "VÌ SAO CẦN ĐIỀU HƯỚNG MCP XÁC ĐỊNH",
      title: "Vòng lặp tìm tệp mù so với bộ công cụ đồ thị MCP xác định",
      description:
        "Coding agent tự chủ dễ hỏng việc khi đoán tên file, bỏ sót caller gián tiếp hoặc ghi đè index giữa các nhánh. RemGraph cung cấp công cụ cấu trúc chính xác cùng lăng kính tách biệt cho từng nhánh.",
      theme: "dark",
      left: {
        badge: "AGENT GREP MÙ QUÁNG",
        title: "Đốt token ngữ cảnh & xung đột giữa các nhánh",
        tone: "muted",
        points: [
          "Agent tiêu tốn nửa cửa sổ ngữ cảnh để chạy grep, ls và đọc nguyên file chỉ để tìm một caller.",
          "Đổi tên hàm bỏ sót chỗ gọi vì tìm kiếm văn bản trượt các tham chiếu qua alias hoặc liên tệp.",
          "Nhiều agent chạy song song trên git worktree phải nhân bản index hàng gigabyte hoặc giẫm cache nhau.",
          "Mỗi trình soạn thảo cần script chắp vá và mẹo prompt riêng để hiểu cấu trúc dự án.",
        ],
      },
      right: {
        badge: "REMGRAPH MCP + LAYER-LENS",
        title: "Công cụ đồ thị xác định cho luồng đa agent",
        tone: "accent",
        points: [
          "Bốn công cụ cốt lõi (explore, node, flow, callers) trả về mã nguồn nguyên văn và chuỗi gọi trong 1 lượt.",
          "Gợi ý MCP read-only cho phép agent tra cứu đồ thị mượt mà không phải hỏi xác nhận liên tục.",
          "Layer-Lens dùng chung một index SQLite main cho các worktree song song với chỉ 3.0 MiB mỗi nhánh (nhỏ hơn 980×).",
          "Một daemon cục bộ dùng chung (70–525 MiB RAM) phục vụ đồng thời Claude Code, Cursor, Codex, OpenCode & Zed.",
        ],
      },
    },
    splits: [
      {
        eyebrow: "BỀ MẶT CÔNG CỤ MCP XÁC ĐỊNH",
        title: "Thiết kế đúng theo nhịp lập kế hoạch và chỉnh sửa của agent",
        description:
          "RemGraph cung cấp tập công cụ MCP chỉ đọc tinh gọn qua stdio (rem-graph serve --mcp) và streamable HTTP (rem-graph serve --http). Mọi công cụ tương đương 1-1 với CLI để người và agent chia sẻ chung một nguồn sự thật.",
        bullets: [
          "rem_graph_explore — ngữ cảnh GraphRAG từ câu hỏi tự nhiên qua Terms Gate + truy hồi lai + đồ thị gọi.",
          "rem_graph_node — đọc mã nguồn nguyên văn trên đĩa, chữ ký, nhãn thuật ngữ và các cạnh trực tiếp của symbol hoặc tệp.",
          "rem_graph_flow & rem_graph_callers — kiểm chứng luồng nghiệp vụ khai báo và truy vết đủ caller trước khi refactor.",
          "Tùy biến danh sách công cụ qua REM_GRAPH_MCP_TOOLS (gồm impact, callees, check, status, files, export).",
        ],
        cta: { label: "Đọc tham chiếu MCP đầy đủ (English) →", href: "/docs/reference/mcp" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Mục tiêu của Agent", "Công cụ MCP", "Lệnh CLI tương đương"],
          rows: [
            [
              { text: "Hiểu một khu vực tính năng", strong: true },
              { code: "rem_graph_explore" },
              { code: "rem-graph explore" },
            ],
            [
              { text: "Xem symbol / tệp & cạnh", strong: true },
              { code: "rem_graph_node" },
              { code: "rem-graph node" },
            ],
            [
              { text: "Kiểm chứng luồng đầu-cuối", strong: true },
              { code: "rem_graph_flow" },
              { code: "rem-graph flows show" },
            ],
            [
              { text: "Truy vết caller trước khi sửa", strong: true },
              { code: "rem_graph_callers" },
              { code: "rem-graph callers" },
            ],
            [
              { text: "Vùng ảnh hưởng / ngữ nghĩa", strong: true },
              { code: "rem_graph_impact / semantic" },
              { code: "rem-graph impact / semantic" },
            ],
          ],
          note: "Tự động thương lượng chuẩn MCP từ 2024-11-05 đến 2026-07-28 (xây trên rmcp 3.12).",
        },
      },
      {
        eyebrow: "WORKTREE SONG SONG CHO ĐA AGENT",
        title: "Chạy nhiều coding agent song song mà không nhân bản index hàng GB",
        description:
          "Quy trình đa agent hiện đại tạo nhiều git worktree để giải quyết nhiều ticket cùng lúc. Layer-Lens chia sẻ một kho SQLite/FTS5 duy nhất trên main và chồng lớp delta MVCC tách nhánh chỉ 3.0 MiB cho mỗi worktree — 0 rò rỉ giữa các nhánh.",
        bullets: [
          "Khởi tạo lớp con trong 8.1 s thay vì lập lại toàn bộ index; nhỏ hơn 980 lần so với nhân bản index gốc.",
          "Chuyển giữa Worktree A (main) và Worktree B (feature) để thấy danh sách caller của strip_ansi tách biệt hoàn toàn.",
          "Hỗ trợ chuỗi lớp lồng nhau (main → buffer → ticket) qua rem-graph init --parent.",
        ],
        cta: { label: "Tìm hiểu sâu Layer-Lens →", href: "/layer-lens" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "layer-lens-isolation",
          alt: "Minh họa tương tác Layer-Lens tách biệt Worktree A trên main và Worktree B trên nhánh tính năng không rò rỉ",
          caption:
            "Kiểm chứng tương tác: đổi Worktree A và Worktree B — mỗi agent chỉ thấy caller thuộc đúng nhánh của mình.",
        },
      },
      {
        eyebrow: "THIẾT LẬP TRONG MỘT LỆNH",
        title: "Tự động đăng ký 15+ coding agent & cài đặt RemGraph Skill",
        description:
          "Chạy rem-graph install --yes để tự phát hiện các trình soạn thảo và ghi cấu hình MCP an toàn mà không đụng server khác. Thêm rem-graph skill install để agent biết chính xác khi nào gọi explore, node, flow và callers.",
        bullets: [
          "Hỗ trợ: Claude Code, Cursor, Codex CLI, opencode, Hermes Agent, Gemini CLI, Antigravity IDE, Kiro, Trae, Qoder, Zed, Zuno, VS Code, GitHub Copilot CLI & JetBrains IDEs.",
          "Tự phân giải workspace đang mở qua tìm ngược cwd, thư mục con đã index duy nhất hoặc MCP roots — không bao giờ đoán bừa giữa nhiều repo.",
          "Kết hợp một daemon cục bộ dùng chung (70–525 MiB RAM) tự tắt khi nhàn rỗi.",
        ],
        pills: [
          "Claude Code",
          "Cursor",
          "Codex CLI",
          "OpenCode",
          "Zed",
          "GitHub Copilot",
          "Antigravity IDE",
          "Gemini CLI",
        ],
        cta: { label: "Khám phá CLI & Công cụ MCP →", href: "/tools" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            { id: "agentic-setup-vi", title: "tự nối agent & skill", code: AGENT_AUTO_SETUP },
            {
              id: "agentic-mcp-json-vi",
              title: "cấu hình MCP stdio thủ công",
              code: AGENT_MCP_JSON,
            },
            {
              id: "agentic-worktrees-vi",
              title: "worktree song song cho đa agent",
              code: WORKTREE_MULTI_AGENT,
            },
          ],
        },
      },
    ],
    cards: {
      eyebrow: "THIẾT KẾ CHO KỸ THUẬT TỰ CHỦ",
      title: "Vì sao các đội ngũ đa agent chạy RemGraph cục bộ",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "KHÔNG GIÁN ĐOẠN",
          title: "Gợi ý công cụ MCP chỉ đọc",
          desc: "Mọi công cụ MCP đều đánh dấu read-only để agent tra cứu đồ thị tự động không gây phiền bởi hộp thoại cấp quyền.",
        },
        {
          tag: "DAEMON DÙNG CHUNG",
          title: "70–525 MiB cho mọi editor",
          desc: "Claude Code, Cursor và terminal CLI dùng chung một tiến trình theo dõi tệp có debounce trên mỗi repo — không nhân đôi RAM hay CPU.",
        },
        {
          tag: "AGENT SKILL",
          title: "Hướng dẫn gọi công cụ cài sẵn",
          desc: "rem-graph skill install chỉ rõ cho agent thời điểm chạy explore, flow, node và callers trước khi sửa mã dùng chung.",
        },
      ],
    },
    related: {
      eyebrow: "KHÁM PHÁ THÊM TÌNH HUỐNG",
      title: "Hoàn thiện hệ sinh thái agent với GraphRAG và Bộ nhớ dự án",
      allCta: "Xem tất cả trường hợp sử dụng →",
      allHref: "/use-cases",
      items: [
        {
          tag: "GRAPHRAG",
          title: "Code GraphRAG xác định",
          desc: "Thay vòng lặp grep mù bằng Terms Gate + embedding ngoại tuyến 32 MB + duyệt đồ thị 9 ms p50.",
          cta: "Khám phá GraphRAG →",
          href: "/graphrag",
        },
        {
          tag: "AI MEMORY",
          title: "Bộ nhớ dự án cục bộ",
          desc: "Commit Terms và Business Flows vào Git để mọi phiên agent mới đều có sẵn tri thức nghiệp vụ đã xác thực.",
          cta: "Khám phá AI Memory →",
          href: "/ai-memory",
        },
        {
          tag: "LAYER-LENS",
          title: "Layer-Lens đa Worktree",
          desc: "Tìm hiểu cách lưu trữ phân lớp MVCC trên SQLite tách biệt nhánh của các agent song song chỉ 3.0 MiB.",
          cta: "Khám phá Layer-Lens →",
          href: "/layer-lens",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP VỀ AGENTIC MCP",
      title: "Giải đáp về coding agent MCP & worktree song song",
      items: [
        {
          question: "Những coding agent nào được hỗ trợ sẵn?",
          answer:
            "RemGraph tự cấu hình 15+ agent và trình soạn thảo: Claude Code, Cursor, Codex CLI, opencode, Hermes Agent, Gemini CLI, Antigravity IDE, Kiro, Trae, Qoder, Zed, Zuno, VS Code (GitHub Copilot), GitHub Copilot CLI và JetBrains IDEs. Mọi MCP client chuẩn cũng có thể chạy rem-graph serve --mcp.",
        },
        {
          question: "Có thể chạy nhiều agent cùng lúc trên các git worktree khác nhau không?",
          answer:
            "Có. Khởi tạo từng worktree với rem-graph init <worktree> --parent <main-repo>. Layer-Lens chỉ ghi lớp delta 3.0 MiB vào kho SQLite MVCC dùng chung và tách biệt sạch truy vấn callers, impact và flow của từng agent.",
        },
        {
          question: "RemGraph hoạt động thế nào trên máy chủ SSH từ xa?",
          answer:
            "Dùng truyền tải streamable-HTTP với rem-graph serve --http --detach (mặc định 127.0.0.1:8111), hoặc chạy trực tiếp stdio MCP trên chính máy chủ từ xa chứa kho mã.",
        },
      ],
    },
    cta: {
      eyebrow: "SẴN SÀNG CHO 15+ AGENTS",
      title: "Trao cho mọi coding agent khả năng điều hướng đồ thị xác định",
      subtitle:
        "Cài đặt RemGraph, chạy rem-graph install --yes và chấm dứt cảnh đốt cửa sổ ngữ cảnh vào grep mù.",
      primaryCta: { label: "Cài đặt RemGraph →", href: "/download" },
      secondaryCta: { label: "Đọc hướng dẫn Agents", href: "/docs/guide/agents" },
    },
  },
};
