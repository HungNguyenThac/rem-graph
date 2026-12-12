import type { LocalizedProductPage } from "../product-types";

const TOOLS_QUICK_SETUP = `# Auto-configure MCP across installed coding agents
rem-graph install --yes

# Install the embedded agent usage skill
rem-graph skill install

# Or run streamable-HTTP MCP locally (127.0.0.1:8111)
rem-graph serve --http --detach`;

const TOOLS_MCP_JSON = `{
  "mcpServers": {
    "rem-graph": {
      "command": "rem-graph",
      "args": ["serve", "--mcp"]
    }
  }
}`;

const TOOLS_CI_CMD = `export REM_GRAPH_NO_DAEMON=1
rem-graph sync .
rem-graph check -p .
rem-graph flows check -p .
rem-graph terms check -p .
rem-graph affected src/pricing.ts -p . --filter 'tests/*'`;

const AGENT_PILLS = [
  "Claude Code",
  "Cursor",
  "Codex CLI",
  "OpenCode",
  "Zed",
  "GitHub Copilot (VS Code)",
  "GitHub Copilot CLI",
  "JetBrains IDEs",
  "Gemini CLI",
  "Antigravity IDE",
  "Kiro",
  "Trae",
  "Qoder",
  "Zuno",
  "Hermes Agent",
];

export const TOOLS_DATA: LocalizedProductPage = {
  en: {
    slug: "tools",
    hero: {
      eyebrow: "CLI & MCP SERVER · 15+ CODING AGENTS",
      title: "One deterministic graph for your terminal and every AI agent.",
      subtitle:
        "Run explore, impact, callers, flows, terms, and check in the shell — and serve the exact same engine over stdio or streamable-HTTP MCP to Claude Code, Cursor, Codex CLI, OpenCode, Zed, and GitHub Copilot.",
      primaryCta: { label: "Download RemGraph", href: "/download" },
      secondaryCta: { label: "Read Agents Guide", href: "/docs/guide/agents" },
      theme: "dark",
      visual: {
        kind: "code",
        blocks: [
          {
            id: "tools-hero-setup",
            title: "auto-wire 15+ agents & HTTP MCP",
            code: TOOLS_QUICK_SETUP,
          },
        ],
        note: "rem-graph install --yes updates only the rem-graph entry and leaves your other MCP servers untouched.",
      },
    },
    stats: [
      { value: "15+ agents", label: "Auto-configured via rem-graph install" },
      { value: "12 MCP tools", label: "6 shown by default · customizable list" },
      { value: "stdio + HTTP", label: "Built on rmcp 3.12 · read-only hints" },
      { value: "100% parity", label: "CLI output matches MCP tool responses" },
    ],
    splits: [
      {
        eyebrow: "EXACT CLI ↔ MCP PARITY",
        title: "Verify in your terminal exactly what your coding agent receives",
        description:
          "Every MCP tool runs the same deterministic Rust query engine as its CLI counterpart. Debug agent context directly with rem-graph explore or automate scripts with --json.",
        bullets: [
          "6 core tools advertised by default (explore, node, search, callers, semantic, flow) so agent tool lists stay lean; all 12 remain callable or configurable via REM_GRAPH_MCP_TOOLS.",
          "Every MCP tool is marked read-only so compliant clients execute graph lookups without nagging confirmation prompts.",
          "Zero guessing between multiple indexed repos: automatic find-up resolution or explicit projectPath parameter.",
        ],
        cta: { label: "Read Full CLI & MCP Reference →", href: "/docs/reference/mcp" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Question", "MCP Tool", "CLI Command"],
          rows: [
            [
              { text: "How does this area work?" },
              { code: "rem_graph_explore" },
              { code: 'rem-graph explore "<q>" -p .' },
            ],
            [
              { text: "Show symbol or file source" },
              { code: "rem_graph_node" },
              { code: "rem-graph node <name> -p ." },
            ],
            [
              { text: "Who calls it?" },
              { code: "rem_graph_callers" },
              { code: "rem-graph callers <name> -p ." },
            ],
            [
              { text: "What does changing it reach?" },
              { code: "rem_graph_impact" },
              { code: "rem-graph impact <name> -p ." },
            ],
            [
              { text: "Verify declared business flow" },
              { code: "rem_graph_flow" },
              { code: "rem-graph flows show <id> -p ." },
            ],
            [
              { text: "Locate code by meaning" },
              { code: "rem_graph_semantic" },
              { code: 'rem-graph semantic "<q>" -p .' },
            ],
            [
              { text: "Detect import cycles" },
              { code: "rem_graph_check" },
              { code: "rem-graph check -p ." },
            ],
          ],
          note: "All query commands also support -j / --json for machine-readable pipelines.",
        },
      },
      {
        eyebrow: "15+ CODING AGENTS & EDITORS",
        title: "Stdio or streamable HTTP — strictly project-local setup",
        description:
          "Wire up every supported agent in one command, inspect config snippets with --print-config before writing, or run a detached streamable-HTTP server on 127.0.0.1:8111 for SSH and remote workflows.",
        pills: AGENT_PILLS,
        cta: { label: "Read Agent Setup Guide →", href: "/docs/guide/agents" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            { id: "tools-mcp-json", title: "manual stdio mcpServers config", code: TOOLS_MCP_JSON },
          ],
          note: 'Pass --target=claude,cursor --yes --init to write project-local MCP, hooks, and skill, or add "-p", "/abs/path" to pin one repo.',
        },
      },
      {
        eyebrow: "BUSINESS FLOWS & CI GATES",
        title: "Catch drifted call chains, circular imports, and affected tests in CI",
        description:
          "Run foreground graph checks in GitHub Actions or local hooks with REM_GRAPH_NO_DAEMON=1: verify declared Business Flows, validate .rem-graph/terms.json, detect import cycles, and list only tests reachable from changed files.",
        bullets: [
          "rem-graph flows check verifies every declared [entry] → [logic] → [storage] call chain against the live tree-sitter graph.",
          "rem-graph terms check fails CI if a mapped symbol is renamed or deleted.",
          "rem-graph affected <files...> --filter 'tests/*' outputs only the tests a change can transitively reach.",
          "rem-graph audit detects orphan Godot resources and dangling scene references.",
        ],
        cta: { label: "Read CLI Reference →", href: "/docs/reference/cli" },
        theme: "light",
        visual: {
          kind: "flow",
          diagram: "business-flows",
          alt: "RemGraph Business Flows verification comparing declared call chains against observed live tree-sitter edges",
          caption:
            "Business Flows verify declared architecture chains against live call-graph evidence on every refactor.",
        },
      },
    ],
    cards: {
      eyebrow: "CI & AUTOMATION SNIPPET",
      title: "Drop-in foreground checks for any pipeline",
      description:
        "Disable the background daemon in CI with REM_GRAPH_NO_DAEMON=1 and run deterministic graph gates.",
      theme: "dark",
      cols: 2,
      items: [
        {
          tag: "FOREGROUND CI",
          title: "REM_GRAPH_NO_DAEMON=1",
          desc: "Runs init, sync, check, flows check, terms check, and affected synchronously with zero background processes.",
        },
        {
          tag: "AGENT SKILL",
          title: "rem-graph skill install / update",
          desc: "Installs concise tool-usage guidance into your agents' skill directories so they reach for explore and impact before blind grep.",
        },
      ],
    },
    faq: {
      eyebrow: "CLI & MCP FAQ",
      title: "Common agent & transport questions",
      items: [
        {
          question: "Which MCP protocol versions does RemGraph support?",
          answer:
            "Built on rmcp 3.12, RemGraph negotiates 2024-11-05, 2025-03-26, 2025-06-18, and 2025-11-25 via initialize, plus stateless 2026-07-28 requests over both stdio and streamable HTTP.",
        },
        {
          question: "How do I expose more tools like impact or check to my agent?",
          answer:
            "Set REM_GRAPH_MCP_TOOLS (for example REM_GRAPH_MCP_TOOLS=explore,node,search,callers,semantic,flow,impact,check) to customize the advertised tool list.",
        },
        {
          question: "Can I use RemGraph over SSH or remote containers?",
          answer:
            "Yes. Run rem-graph serve --http --detach (listens on 127.0.0.1:8111 by default) and manage instances with rem-graph http list and rem-graph http stop.",
        },
      ],
    },
    cta: {
      eyebrow: "CONNECT YOUR AGENTS",
      title: "Give every coding assistant deterministic graph context",
      subtitle:
        "Install RemGraph, index once, and run rem-graph install --yes to wire up Claude Code, Cursor, Codex, OpenCode, and more.",
      primaryCta: { label: "Download RemGraph →", href: "/download" },
      secondaryCta: { label: "Explore Terms Gate & Search", href: "/search" },
    },
  },

  zh: {
    slug: "tools",
    hero: {
      eyebrow: "CLI 与 MCP 工具 · 支持 15+ 编码助手",
      title: "终端 CLI 与 AI 编码助手共享同一确定性引擎。",
      subtitle:
        "在终端使用 explore、impact、callers、flows、terms 与 check，同时通过原生 stdio / streamable-HTTP MCP 接入 Claude Code、Cursor、Codex CLI、OpenCode、Zed 与 GitHub Copilot。",
      primaryCta: { label: "下载安装 RemGraph", href: "/download" },
      secondaryCta: { label: "阅读接入助手指南", href: "/docs/guide/agents" },
      theme: "dark",
      visual: {
        kind: "code",
        blocks: [
          {
            id: "tools-hero-setup",
            title: "一键配置 15+ 助手与 HTTP MCP",
            code: TOOLS_QUICK_SETUP,
          },
        ],
        note: "rem-graph install --yes 仅写入或更新 rem-graph 条目，不会改动你的其他 MCP 服务配置。",
      },
    },
    stats: [
      { value: "15+ 助手", label: "rem-graph install 一键自动写入配置" },
      { value: "12 个工具", label: "默认暴露 6 个核心工具 · 支持自定义列表" },
      { value: "stdio + HTTP", label: "基于 rmcp 3.12 · 全部标记只读提示" },
      { value: "100% 等价", label: "CLI 输出与 MCP 工具返回完全一致" },
    ],
    splits: [
      {
        eyebrow: "CLI 与 MCP 行为完全等价",
        title: "你在终端看到的，就是编码助手收到的上下文",
        description:
          "每个 MCP 工具都与对应 CLI 子命令共用同一 Rust 图引擎。你可以随时在命令行运行 rem-graph explore 复现助手看到的内容，或加 --json 接入脚本。",
        bullets: [
          "默认向助手暴露 6 个高频工具（explore、node、search、callers、semantic、flow）保持上下文精简，其余工具仍可调用或通过 REM_GRAPH_MCP_TOOLS 自定义。",
          "所有 MCP 工具均声明只读属性，符合规范的客户端无需反复弹窗确认。",
          "多仓库不猜测：支持按工作目录自动向上查找，或每次调用显式传入 projectPath。",
        ],
        cta: { label: "查看完整 MCP 参考 (English) →", href: "/docs/reference/mcp" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["常见工程问题", "MCP 工具", "等价 CLI 命令"],
          rows: [
            [
              { text: "这块业务逻辑如何运作？" },
              { code: "rem_graph_explore" },
              { code: 'rem-graph explore "<q>" -p .' },
            ],
            [
              { text: "查看某符号或文件源码" },
              { code: "rem_graph_node" },
              { code: "rem-graph node <name> -p ." },
            ],
            [
              { text: "谁调用了它？" },
              { code: "rem_graph_callers" },
              { code: "rem-graph callers <name> -p ." },
            ],
            [
              { text: "修改它会影响哪些文件？" },
              { code: "rem_graph_impact" },
              { code: "rem-graph impact <name> -p ." },
            ],
            [
              { text: "核验已声明业务流程" },
              { code: "rem_graph_flow" },
              { code: "rem-graph flows show <id> -p ." },
            ],
            [
              { text: "按语义定位代码位置" },
              { code: "rem_graph_semantic" },
              { code: 'rem-graph semantic "<q>" -p .' },
            ],
            [
              { text: "检查循环导入依赖" },
              { code: "rem_graph_check" },
              { code: "rem-graph check -p ." },
            ],
          ],
          note: "所有查询命令均支持 -j / --json 输出结构化数据。",
        },
      },
      {
        eyebrow: "15+ 编码助手与编辑器",
        title: "支持 stdio 与 streamable HTTP，严格项目本地配置",
        description:
          "一条命令写入已检测到的全部助手配置，也可先用 --print-config 预览，或在远程 SSH 场景启动 127.0.0.1:8111 后台 HTTP MCP 服务。",
        pills: AGENT_PILLS,
        cta: { label: "阅读助手接入文档 →", href: "/docs/guide/agents" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            { id: "tools-mcp-json", title: "手动 stdio mcpServers 配置", code: TOOLS_MCP_JSON },
          ],
          note: '加 --target=claude,cursor --yes --init 即可写入项目级 MCP、钩子与 Skill；在 args 中加 "-p", "/abs/path" 可锁定单仓库。',
        },
      },
      {
        eyebrow: "业务流程与 CI 自动化门禁",
        title: "在 CI 中自动捕获调用链漂移、循环依赖与受影响测试",
        description:
          "设置 REM_GRAPH_NO_DAEMON=1 即可在流水线前台运行确定性图谱门禁：核验业务流程链路、校验术语表符号存在性、检查循环依赖并筛选改动触达的测试文件。",
        bullets: [
          "rem-graph flows check 对照实时 tree-sitter 调用图核验每条 [entry] → [logic] → [storage] 业务链路。",
          "rem-graph terms check 在映射符号被重命名或删除时立刻让 CI 失败告警。",
          "rem-graph affected <files...> --filter 'tests/*' 精准列出改动可传递触达的测试集。",
          "rem-graph audit 可审计 Godot 孤立资源与悬空场景引用。",
        ],
        cta: { label: "查看 CLI 参考 (English) →", href: "/docs/reference/cli" },
        theme: "light",
        visual: {
          kind: "flow",
          diagram: "business-flows",
          alt: "RemGraph 业务流程校验示意图：对比声明的调用链与实时 tree-sitter 调用边证据",
          caption: "业务流程 Flows 在每次重构时对照实时调用图持续校验关键业务路径。",
        },
      },
    ],
    cards: {
      eyebrow: "CI 与自动化最佳实践",
      title: "一行环境变量切换纯前台门禁模式",
      description: "在 CI 中关闭守护进程并结合内置 Skill，让人与编码助手采用统一工作流。",
      theme: "dark",
      cols: 2,
      items: [
        {
          tag: "前台 CI 模式",
          title: "REM_GRAPH_NO_DAEMON=1",
          desc: "同步执行 init、sync、check、flows check、terms check 与 affected，不残留后台进程。",
        },
        {
          tag: "内置 Agent Skill",
          title: "rem-graph skill install / update",
          desc: "将精炼的工具使用规范安装到助手目录，引导其优先调用 explore 与 impact 而非盲目 grep。",
        },
      ],
    },
    faq: {
      eyebrow: "CLI 与 MCP 常见问题",
      title: "关于协议版本与远程开发",
      items: [
        {
          question: "支持哪些 MCP 协议版本？",
          answer:
            "基于 rmcp 3.12，支持 initialize 协商 2024-11-05、2025-03-26、2025-06-18、2025-11-25，以及无状态 2026-07-28 协议，同时覆盖 stdio 与 streamable HTTP。",
        },
        {
          question: "如何把 impact 或 check 也展示在助手默认工具列表里？",
          answer:
            "设置环境变量 REM_GRAPH_MCP_TOOLS（例如 REM_GRAPH_MCP_TOOLS=explore,node,search,callers,semantic,flow,impact,check）即可自定义列表。",
        },
        {
          question: "支持 SSH 远程开发或容器内接入吗？",
          answer:
            "支持。运行 rem-graph serve --http --detach（默认监听 127.0.0.1:8111），并用 rem-graph http list / stop 管理后台实例。",
        },
      ],
    },
    cta: {
      eyebrow: "接入你的编码助手",
      title: "为每款 AI 编码助手提供确定性代码上下文",
      subtitle:
        "安装 RemGraph 并运行 rem-graph install --yes，立刻连通 Claude Code、Cursor、Codex、OpenCode 等工具。",
      primaryCta: { label: "前往安装页面 →", href: "/download" },
      secondaryCta: { label: "了解 Terms 网关与混合检索", href: "/search" },
    },
  },

  vi: {
    slug: "tools",
    hero: {
      eyebrow: "CÔNG CỤ CLI & MCP · 15+ CODING AGENTS",
      title: "Một đồ thị xác định cho cả terminal và mọi trợ lý AI.",
      subtitle:
        "Chạy explore, impact, callers, flows, terms và check ngay trên shell — đồng thời phục vụ chính engine đó qua MCP stdio hoặc streamable-HTTP cho Claude Code, Cursor, Codex CLI, OpenCode, Zed và GitHub Copilot.",
      primaryCta: { label: "Tải xuống RemGraph", href: "/download" },
      secondaryCta: { label: "Đọc hướng dẫn Agents", href: "/docs/guide/agents" },
      theme: "dark",
      visual: {
        kind: "code",
        blocks: [
          {
            id: "tools-hero-setup",
            title: "tự cấu hình 15+ agent & HTTP MCP",
            code: TOOLS_QUICK_SETUP,
          },
        ],
        note: "rem-graph install --yes chỉ cập nhật mục rem-graph và giữ nguyên toàn bộ MCP server khác của bạn.",
      },
    },
    stats: [
      { value: "15+ agent", label: "Tự cấu hình qua rem-graph install" },
      { value: "12 công cụ MCP", label: "Mặc định hiện 6 công cụ · tùy chỉnh được" },
      { value: "stdio + HTTP", label: "Xây trên rmcp 3.12 · gợi ý chỉ đọc" },
      { value: "100% tương đương", label: "Đầu ra CLI khớp y hệt MCP tool" },
    ],
    splits: [
      {
        eyebrow: "TƯƠNG ĐƯƠNG TUYỆT ĐỐI CLI ↔ MCP",
        title: "Kiểm chứng ngay ở terminal đúng những gì coding agent nhận được",
        description:
          "Mỗi công cụ MCP dùng chung chính xác engine truy vấn Rust với lệnh CLI tương ứng. Bạn có thể chạy rem-graph explore để kiểm tra ngữ cảnh của agent hoặc thêm --json cho script.",
        bullets: [
          "Mặc định quảng bá 6 công cụ cốt lõi (explore, node, search, callers, semantic, flow) để gọn ngữ cảnh; cả 12 công cụ đều gọi được hoặc tùy chỉnh qua REM_GRAPH_MCP_TOOLS.",
          "Mọi công cụ MCP đều gắn cờ read-only nên client tuân chuẩn không làm phiền bằng hộp thoại xác nhận.",
          "Không bao giờ đoán bừa giữa nhiều repo đã index: tự tìm ngược từ thư mục hiện tại hoặc nhận tham số projectPath.",
        ],
        cta: { label: "Xem Tham chiếu MCP (English) →", href: "/docs/reference/mcp" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Câu hỏi kỹ thuật", "Công cụ MCP", "Lệnh CLI tương đương"],
          rows: [
            [
              { text: "Khu vực này hoạt động thế nào?" },
              { code: "rem_graph_explore" },
              { code: 'rem-graph explore "<q>" -p .' },
            ],
            [
              { text: "Xem mã nguồn symbol hoặc tệp" },
              { code: "rem_graph_node" },
              { code: "rem-graph node <name> -p ." },
            ],
            [
              { text: "Ai đang gọi hàm này?" },
              { code: "rem_graph_callers" },
              { code: "rem-graph callers <name> -p ." },
            ],
            [
              { text: "Sửa hàm này ảnh hưởng tới đâu?" },
              { code: "rem_graph_impact" },
              { code: "rem-graph impact <name> -p ." },
            ],
            [
              { text: "Đối chiếu luồng nghiệp vụ" },
              { code: "rem_graph_flow" },
              { code: "rem-graph flows show <id> -p ." },
            ],
            [
              { text: "Tìm mã theo ý nghĩa" },
              { code: "rem_graph_semantic" },
              { code: 'rem-graph semantic "<q>" -p .' },
            ],
            [
              { text: "Phát hiện vòng lặp import" },
              { code: "rem_graph_check" },
              { code: "rem-graph check -p ." },
            ],
          ],
          note: "Mọi lệnh truy vấn đều hỗ trợ -j / --json cho tự động hóa.",
        },
      },
      {
        eyebrow: "15+ CODING AGENTS & TRÌNH SOẠN THẢO",
        title: "Stdio hoặc streamable HTTP — cấu hình hoàn toàn ở cấp dự án",
        description:
          "Kết nối toàn bộ agent chỉ bằng một lệnh, xem trước cấu hình bằng --print-config hoặc bật máy chủ HTTP chạy nền trên 127.0.0.1:8111 cho phát triển từ xa qua SSH.",
        pills: AGENT_PILLS,
        cta: { label: "Đọc hướng dẫn kết nối Agents →", href: "/docs/guide/agents" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "tools-mcp-json",
              title: "cấu hình stdio mcpServers thủ công",
              code: TOOLS_MCP_JSON,
            },
          ],
          note: 'Dùng --target=claude,cursor --yes --init để ghi MCP, hooks và skill cấp dự án, hoặc thêm "-p", "/abs/path" để cố định một repo.',
        },
      },
      {
        eyebrow: "BUSINESS FLOWS & CỔNG KIỂM TRA CI",
        title: "Bắt lỗi lệch chuỗi gọi hàm, vòng lặp import và lọc test bị ảnh hưởng trong CI",
        description:
          "Đặt REM_GRAPH_NO_DAEMON=1 để chạy kiểm tra đồ thị ở foreground trên CI: đối chiếu Business Flows, kiểm tra .rem-graph/terms.json, phát hiện chu trình import và chỉ chạy những test bị chạm tới.",
        bullets: [
          "rem-graph flows check đối chiếu từng luồng [entry] → [logic] → [storage] khai báo với đồ thị gọi tree-sitter thực tế.",
          "rem-graph terms check báo lỗi CI ngay khi symbol được ánh xạ bị đổi tên hoặc xóa.",
          "rem-graph affected <files...> --filter 'tests/*' xuất đúng danh sách tệp test chịu ảnh hưởng truyền dẫn.",
          "rem-graph audit phát hiện tài nguyên Godot mồ côi và liên kết scene gãy.",
        ],
        cta: { label: "Xem Tham chiếu CLI (English) →", href: "/docs/reference/cli" },
        theme: "light",
        visual: {
          kind: "flow",
          diagram: "business-flows",
          alt: "Kiểm chứng Business Flows của RemGraph đối chiếu chuỗi gọi khai báo với các cạnh tree-sitter thực tế",
          caption:
            "Business Flows liên tục xác minh chuỗi kiến trúc đã khai báo sau mỗi lần refactor.",
        },
      },
    ],
    cards: {
      eyebrow: "MẪU CHẠY CI & AGENT SKILL",
      title: "Chốt kiểm tra foreground gọn nhẹ cho mọi pipeline",
      description:
        "Tắt daemon trong CI với REM_GRAPH_NO_DAEMON=1 và cài agent skill để đội ngũ và AI dùng chung quy trình.",
      theme: "dark",
      cols: 2,
      items: [
        {
          tag: "CI FOREGROUND",
          title: "REM_GRAPH_NO_DAEMON=1",
          desc: "Chạy đồng bộ init, sync, check, flows check, terms check và affected mà không mở tiến trình nền.",
        },
        {
          tag: "AGENT SKILL",
          title: "rem-graph skill install / update",
          desc: "Cài hướng dẫn sử dụng ngắn gọn vào thư mục skill của agent để ưu tiên explore và impact thay vì grep mù.",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI VỀ CLI & MCP",
      title: "Giải đáp về giao thức & triển khai",
      items: [
        {
          question: "RemGraph hỗ trợ những phiên bản giao thức MCP nào?",
          answer:
            "Xây dựng trên rmcp 3.12, RemGraph tự thương lượng 2024-11-05, 2025-03-26, 2025-06-18, 2025-11-25 qua initialize, cùng chế độ stateless 2026-07-28 trên cả stdio lẫn streamable HTTP.",
        },
        {
          question: "Làm sao để hiện thêm công cụ như impact hoặc check cho agent?",
          answer:
            "Đặt biến môi trường REM_GRAPH_MCP_TOOLS (ví dụ REM_GRAPH_MCP_TOOLS=explore,node,search,callers,semantic,flow,impact,check) để chọn danh sách hiển thị.",
        },
        {
          question: "Có dùng được RemGraph khi lập trình từ xa qua SSH không?",
          answer:
            "Có. Khởi chạy rem-graph serve --http --detach (mặc định tại 127.0.0.1:8111) và quản lý bằng rem-graph http list / rem-graph http stop.",
        },
      ],
    },
    cta: {
      eyebrow: "KẾT NỐI AGENT NGAY",
      title: "Cấp ngữ cảnh đồ thị xác định cho mọi trợ lý lập trình",
      subtitle:
        "Cài RemGraph, lập index một lần và chạy rem-graph install --yes cho Claude Code, Cursor, Codex, OpenCode.",
      primaryCta: { label: "Tải xuống RemGraph →", href: "/download" },
      secondaryCta: { label: "Khám phá Terms Gate & Tìm kiếm lai", href: "/search" },
    },
  },
};
